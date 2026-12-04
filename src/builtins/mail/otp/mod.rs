//! One-time-code (OTP / verification code) and magic-link detection.
//!
//! A scored pipeline, pure and synchronous so it can run on
//! every incoming message:
//! 1. Normalize: Arabic-Indic / full-width digits to ASCII, zero-width
//!    characters dropped, exotic spaces to plain spaces.
//! 2. WebOTP origin-bound line (`@example.com #123456`) wins outright.
//! 3. Gate: the mail must name a code (multilingual), or say "verify/sign in"
//!    and visibly emphasize a token in its HTML.
//! 4. Score every 4-8 character candidate (digits, `123 456`, `123-456`,
//!    `G-123456`, mixed uppercase alphanumerics) on shape, keyword proximity,
//!    layout (own line, after a colon, subject line, bold/big/monospace HTML),
//!    sender and expiry wording; subtract for dates, times, phones, money,
//!    URLs, e-mail addresses, years and order/tracking/promo context. Weights
//!    are tuned against Pulse Mail's labeled OTP corpus.
//! 5. No code: look for a one-click sign-in / verification link.
//!
//! A wrong "Copy code" button is worse than none, so the thresholds are high.

mod candidates;
use candidates::best_code;
use candidates::best_link;

// Adapted from Abdallah Saber’s Pulse Mail OTP detector.
// The upstream MIT notice is included in THIRD_PARTY_NOTICES.md.
mod html;
mod lexicon;

use lexicon::*;
use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;

/// Only the first part of a body is scanned; codes live near the top.
const MAX_SCAN_CHARS: usize = 6000;
/// HTML scanned for emphasis and links.
const MAX_HTML_SCAN: usize = 300 * 1024;
/// Lowest confidence Pulse Mail stores for later presentation.
pub const STORE_THRESHOLD: i32 = 50;
/// Links need more evidence than codes (a wrong "Open" is worse).
pub const LINK_THRESHOLD: i32 = 65;
/// Lowest confidence that may add a copy-code action to a Peninsula mail alert.
pub const TOAST_THRESHOLD: i32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Code,
    Link,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Detection {
    pub kind: Kind,
    /// Normalized code (separators removed) or the link URL.
    pub value: String,
    /// 0-100.
    pub confidence: i32,
    /// "Expires in N minutes", when the mail says so.
    pub expires_min: Option<u32>,
}

/// What the detector looks at. `html` and `from` are optional extras.
#[derive(Debug, Clone, Copy, Default)]
pub struct Input<'a> {
    pub subject: &'a str,
    pub text: &'a str,
    pub html: Option<&'a str>,
    pub from: &'a str,
    /// Gmail put it in Promotions.
    pub promotional: bool,
}

/// Best code or link at or above [`STORE_THRESHOLD`], if any.
pub fn detect(input: &Input) -> Option<Detection> {
    let subject = normalize(input.subject);
    let body: String = normalize(input.text).chars().take(MAX_SCAN_CHARS).collect();
    let text = format!("{subject}\n{body}");
    let expires_min = expiry_minutes(&text);

    if let Some(c) = WEBOTP.captures_iter(&text).last() {
        return Some(Detection {
            kind: Kind::Code,
            value: c[2].to_string(),
            confidence: 95,
            expires_min,
        });
    }

    let html_head = input.html.map(|h| head(h, MAX_HTML_SCAN));
    let emphasized = html_head.map(html::emphasized).unwrap_or_default();
    let strong: Vec<(usize, usize)> = STRONG
        .find_iter(&text)
        .map(|m| (m.start(), m.end()))
        .collect();
    let weak: Vec<(usize, usize)> = WEAK
        .find_iter(&text)
        .map(|m| (m.start(), m.end()))
        .collect();
    let promo: Vec<(usize, usize)> = PROMO
        .find_iter(&text)
        .map(|m| (m.start(), m.end()))
        .collect();
    let negative: Vec<(usize, usize)> = NEGATIVE
        .find_iter(&text)
        .map(|m| (m.start(), m.end()))
        .collect();
    let blocked: Vec<(usize, usize)> = NOT_CODE_SPANS
        .find_iter(&text)
        .map(|m| (m.start(), m.end()))
        .collect();

    let gated = !strong.is_empty() || (!weak.is_empty() && !emphasized.is_empty());
    let code = if gated {
        best_code(&Ctx {
            text: &text,
            subject_end: subject.len(),
            strong: &strong,
            weak: &weak,
            negative: &negative,
            promo: &promo,
            blocked: &blocked,
            emphasized: &emphasized,
            security_sender: SECURITY_SENDER.is_match(input.from),
            promotional: input.promotional,
            expiry: expires_min.is_some(),
        })
    } else {
        None
    };
    if let Some((confidence, value)) = code.filter(|(s, _)| *s >= STORE_THRESHOLD) {
        return Some(Detection {
            kind: Kind::Code,
            value,
            confidence,
            expires_min,
        });
    }
    if input.promotional {
        return None;
    }
    best_link(html_head, &subject, &text, &weak, &strong)
        .filter(|(s, _)| *s >= LINK_THRESHOLD)
        .map(|(confidence, value)| Detection {
            kind: Kind::Link,
            value,
            confidence,
            expires_min,
        })
}

struct Ctx<'a> {
    text: &'a str,
    subject_end: usize,
    strong: &'a [(usize, usize)],
    weak: &'a [(usize, usize)],
    negative: &'a [(usize, usize)],
    promo: &'a [(usize, usize)],
    blocked: &'a [(usize, usize)],
    emphasized: &'a std::collections::HashSet<String>,
    security_sender: bool,
    promotional: bool,
    expiry: bool,
}

/// First `max` bytes of `s`, cut at a char boundary.
fn head(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut i = max;
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    &s[..i]
}

fn has_long_token(url: &str) -> bool {
    url.split(['/', '?', '&', '=', '#']).any(|p| {
        p.len() >= 16
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
    }) && url.matches('.').count() < 12
}

fn expiry_minutes(text: &str) -> Option<u32> {
    let c = EXPIRY.captures(text)?;
    let (n, unit) = match (c.get(1), c.get(2), c.get(3), c.get(4)) {
        (Some(n), Some(u), _, _) | (_, _, Some(n), Some(u)) => {
            (n.as_str(), u.as_str().to_lowercase())
        }
        _ => return None,
    };
    let n: u32 = n.parse().ok()?;
    let mins = if unit.starts_with('h') || unit.starts_with("st") || unit.starts_with("ساع") {
        n * 60
    } else if unit.starts_with("sec") || unit.starts_with("ثان") {
        n.div_ceil(60)
    } else {
        n
    };
    (1..=48 * 60).contains(&mins).then_some(mins)
}

/// Map Arabic-Indic, Eastern Arabic-Indic and full-width digits to ASCII,
/// drop zero-width characters and turn unusual spaces into plain spaces.
pub(crate) fn normalize(s: &str) -> String {
    s.chars()
        .filter_map(|c| match c {
            '\u{0660}'..='\u{0669}' => Some(char::from(b'0' + (c as u32 - 0x0660) as u8)),
            '\u{06F0}'..='\u{06F9}' => Some(char::from(b'0' + (c as u32 - 0x06F0) as u8)),
            '\u{FF10}'..='\u{FF19}' => Some(char::from(b'0' + (c as u32 - 0xFF10) as u8)),
            '\u{200B}'..='\u{200F}'
            | '\u{2060}'
            | '\u{FEFF}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}' => None,
            '\u{00A0}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}' => {
                Some(' ')
            }
            _ => Some(c),
        })
        .collect()
}

/// Characters between the nearest keyword ending before `idx` and `idx`.
fn nearest_before(text: &str, spans: &[(usize, usize)], idx: usize) -> Option<usize> {
    spans
        .iter()
        .filter(|&&(_, e)| e <= idx)
        .map(|&(_, e)| text[e..idx].chars().count())
        .min()
}

fn nearest_after(text: &str, spans: &[(usize, usize)], idx: usize) -> Option<usize> {
    spans
        .iter()
        .filter(|&&(s, _)| s >= idx && s <= text.len())
        .map(|&(s, _)| text[idx..s].chars().count())
        .min()
}

/// Start of the closest strong keyword ending before `idx`.
fn strong_start_before(spans: &[(usize, usize)], idx: usize) -> Option<usize> {
    spans
        .iter()
        .filter(|&&(_, e)| e <= idx)
        .max_by_key(|&&(_, e)| e)
        .map(|&(s, _)| s)
}

fn strong_end_before(spans: &[(usize, usize)], idx: usize) -> Option<usize> {
    spans
        .iter()
        .filter(|&&(_, e)| e <= idx)
        .map(|&(_, e)| e)
        .max()
}

/// Only linking words between the keyword and the code ("code is", "رمز التحقق الخاص بك هو").
fn filler_only(between: &str) -> bool {
    const FILLER: &[&str] = &[
        "is",
        "was",
        "your",
        "the",
        "below",
        "here",
        "it",
        "lautet",
        "ist",
        "est",
        "es",
        "de",
        "for",
        "to",
        "use",
        "verification",
        "security",
        "login",
        "sign-in",
        "one-time",
        "vérification",
        "verificación",
        "هو",
        "هي",
        "الخاص",
        "الخاصة",
        "بك",
        "التفعيل",
        "التحقق",
        "الدخول",
    ];
    let words: Vec<&str> = between
        .split(|c: char| {
            c.is_whitespace() || matches!(c, ':' | '：' | ',' | '،' | '[' | '(' | '"' | '«')
        })
        .filter(|w| !w.is_empty())
        .collect();
    words.len() <= 6
        && words
            .iter()
            .all(|w| FILLER.contains(&w.to_lowercase().as_str()))
}

/// Digits glued into a hyphenated or dotted name ("third-pen-350207",
/// "425711-j5", "v2.48213"): project ids, versions, file names.
fn in_identifier(text: &str, start: usize, end: usize) -> bool {
    let mut before = text[..start].chars().rev();
    let mut after = text[end..].chars();
    let glue = |c: Option<char>| matches!(c, Some('-' | '_' | '.'));
    let alnum = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    (glue(before.next()) && alnum(before.next())) || (glue(after.next()) && alnum(after.next()))
}

/// Copyright / address / unsubscribe footer lines.
fn footer_line(text: &str, start: usize, end: usize) -> bool {
    let ls = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let le = text[end..].find('\n').map_or(text.len(), |i| end + i);
    let line = text[ls..le].to_lowercase();
    line.contains('©')
        || line.contains("(c)")
        || line.contains("all rights reserved")
        || line.contains("unsubscribe")
}

fn own_line(text: &str, start: usize, end: usize) -> bool {
    let ls = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let le = text[end..].find('\n').map_or(text.len(), |i| end + i);
    let before = text[ls..start].trim();
    let after = text[end..le].trim().trim_end_matches(['.', '!']);
    (before.is_empty() || before.ends_with(':')) && after.is_empty()
}

/// Decimals, money, percentages, times, `#` refs, and digit groups.
fn numeric_context(text: &str, start: usize, end: usize) -> bool {
    let prev: Vec<char> = text[..start].chars().rev().take(6).collect();
    let next: Vec<char> = text[end..].chars().take(3).collect();
    let p0 = prev.first().copied();
    let p1 = prev.get(1).copied();
    let n0 = next.first().copied();
    let n1 = next.get(1).copied();
    let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    if matches!(n0, Some('.' | ',' | ':')) && digit(n1) {
        return true;
    }
    if matches!(p0, Some('.' | ',' | ':')) && digit(p1) {
        return true;
    }
    if matches!(n0, Some('%')) || (n0 == Some(' ') && n1 == Some('%')) {
        return true;
    }
    if prev
        .iter()
        .take(2)
        .any(|c| matches!(c, '$' | '€' | '£' | '¥' | '₹' | '+' | '#' | '№'))
    {
        return true;
    }
    if (p0 == Some(' ') && digit(p1)) || (n0 == Some(' ') && digit(n1)) {
        return true;
    }
    const UNITS: &[&str] = &[
        "egp", "usd", "eur", "sar", "aed", "gbp", "kwd", "le", "ج.م", "جنيه", "ريال", "درهم", "mb",
        "gb", "kb", "px", "pts", "points", "miles", "km", "kg",
    ];
    let clean = |w: &str| {
        w.trim_matches(|c: char| !c.is_alphanumeric() && c != '.')
            .to_lowercase()
    };
    let prev_word = text[..start]
        .split_whitespace()
        .last()
        .map(clean)
        .unwrap_or_default();
    let next_word = text[end..]
        .split_whitespace()
        .next()
        .map(clean)
        .unwrap_or_default();
    UNITS.contains(&prev_word.as_str()) || UNITS.contains(&next_word.as_str())
}

fn in_url_or_email(text: &str, start: usize, end: usize) -> bool {
    let tok_start = text[..start]
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace())
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(0);
    let tok_end = text[end..]
        .find(char::is_whitespace)
        .map(|i| end + i)
        .unwrap_or(text.len());
    let tok = &text[tok_start..tok_end];
    tok.contains("://")
        || tok.contains("www.")
        || tok.contains('=')
        || tok.contains('/')
        || tok.contains('@')
}

/// Very small HTML-to-text conversion, good enough for OTP scanning and
/// search indexing. Drops `<style>`/`<script>`/`<head>`, turns block tags into
/// newlines and decodes the common entities.
pub fn html_to_text(html: &str) -> String {
    static DROP: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?is)<(?:style|script|head|title)\b.*?</(?:style|script|head|title)\s*>|<!--.*?-->",
        )
        .unwrap()
    });
    static BLOCK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)<(?:br|/p|/div|/tr|/li|/h[1-6]|/td|/table)\b[^>]*>").unwrap()
    });
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<[^>]*>").unwrap());
    static NUMERIC: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"&#(x?)([0-9a-fA-F]+);").unwrap());
    static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t\u{00A0}]+").unwrap());
    static NEWLINES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n\s*\n+").unwrap());

    let s = DROP.replace_all(html, " ");
    let s = BLOCK.replace_all(&s, "\n");
    let s = TAG.replace_all(&s, " ");
    let s = NUMERIC.replace_all(&s, |c: &regex::Captures| {
        let radix = if c[1].is_empty() { 10 } else { 16 };
        u32::from_str_radix(&c[2], radix)
            .ok()
            .and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_default()
    });
    let s = s
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
    let s = SPACES.replace_all(&s, " ");
    let s = NEWLINES.replace_all(&s, "\n\n");
    s.trim().to_string()
}
