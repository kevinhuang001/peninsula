use super::*;

pub(super) fn best_code(c: &Ctx) -> Option<(i32, String)> {
    let text = c.text;
    let mut best: Option<(i32, String)> = None;
    for caps in CANDIDATE.captures_iter(text) {
        let whole = caps.get(0).unwrap();
        let raw = caps.get(1).unwrap().as_str();
        let (start, end) = (whole.start(), whole.end());
        let code: String = raw.chars().filter(char::is_ascii_alphanumeric).collect();
        let digits_only = code.bytes().all(|b| b.is_ascii_digit());
        let has_sep = raw.len() != code.len();

        if c.blocked.iter().any(|&(s, e)| s < end && start < e)
            || footer_line(text, start, end)
            || in_identifier(text, start, end)
        {
            continue;
        }
        let mut score = if digits_only {
            match (code.len(), has_sep) {
                (6, false) => 30,
                (6, true) => 28,
                (8, true) => 22,
                (5, _) => 20,
                (4, _) => 16,
                (7 | 8, _) => 18,
                _ => continue,
            }
        } else {
            let has_digit = code.bytes().any(|b| b.is_ascii_digit());
            let has_alpha = code.bytes().any(|b| b.is_ascii_alphabetic());
            if !(has_digit && has_alpha) || code.len() < 5 {
                continue;
            }
            if code.len() == 6 {
                20
            } else {
                14
            }
        };

        // Keyword proximity, in characters.
        let d_strong_before = nearest_before(text, c.strong, start);
        let d_strong_after = nearest_after(text, c.strong, end);
        let d_weak_before = nearest_before(text, c.weak, start);
        let mut kw = 0;
        // Short numbers need the keyword closer.
        let near = if digits_only && code.len() <= 5 {
            40
        } else {
            80
        };
        match d_strong_before {
            Some(d) if d <= near => kw = 40,
            Some(d) if d <= 250 => kw = 22,
            _ => {}
        }
        if d_strong_after.is_some_and(|d| d <= 40) {
            kw = kw.max(28);
        }
        if kw == 0 && d_weak_before.is_some_and(|d| d <= 60) {
            kw = 15;
        }
        if kw == 0 && !digits_only {
            continue; // mixed tokens need a keyword
        }
        score += kw;

        // Layout.
        let prev_char = text[..start].trim_end_matches([' ', '\t']).chars().last();
        let colon = matches!(prev_char, Some(':' | '：' | '-' | '–'));
        let alone = own_line(text, start, end);
        let emph = c.emphasized.contains(&code);
        let direct = strong_end_before(c.strong, start)
            .is_some_and(|kw_end| filler_only(&text[kw_end..start]));
        // Mixed tokens ("F7K2Q") must be presented as a code, not sit in prose
        // like product names ("MI325X", "RTX4090").
        if !(digits_only || colon || alone || emph || direct || start < c.subject_end) {
            continue;
        }
        // A short number loosely near "code" ("code with 4821 examples") is weak evidence.
        if digits_only && code.len() <= 5 && kw == 40 && !(colon || alone || emph || direct) {
            score -= 25;
        }
        if direct {
            score += 5;
        }
        if colon {
            score += 10;
        }
        if alone {
            score += 15;
        }
        if start < c.subject_end {
            score += 15;
        }
        if emph {
            score += 25;
        }
        if c.security_sender {
            score += 5;
        }
        if c.expiry {
            score += 5;
        }

        // Penalties.
        if digits_only && code.len() == 4 && YEAR.is_match(&code) {
            score -= 35;
        }
        // Order/tracking/phone words that label the number, or the keyword
        // itself ("promo code", "postal code", "booking confirmation code").
        let d_neg_before = nearest_before(text, c.negative, start).filter(|d| *d <= 25);
        let line_end = text[end..].find('\n').map_or(text.len(), |i| end + i);
        let d_neg_after = nearest_after(&text[..line_end], c.negative, end).filter(|d| *d <= 20);
        let neg_labels = d_neg_before.is_some_and(|n| d_strong_before.is_none_or(|s| n < s));
        let neg_follows = d_neg_after.is_some_and(|n| {
            d_strong_before.is_none_or(|s| s > 30) && d_strong_after.is_none_or(|s| n < s)
        });
        let neg_names_keyword = d_strong_before.is_some_and(|d| d <= 80)
            && strong_start_before(c.strong, start)
                .and_then(|kw| nearest_before(text, c.negative, kw))
                .is_some_and(|d| d <= 25);
        if neg_labels || neg_follows || neg_names_keyword {
            score -= 60;
        }
        let promo_near = nearest_before(text, c.promo, start).is_some_and(|d| d <= 40)
            || nearest_after(text, c.promo, end).is_some_and(|d| d <= 40);
        if promo_near {
            score -= 60;
        }
        if numeric_context(text, start, end) {
            score -= 50;
        }
        if in_url_or_email(text, start, end) {
            score -= 60;
        }
        if c.promotional {
            score -= 35;
        }

        let score = score.clamp(0, 100);
        #[cfg(test)]
        if std::env::var_os("OTP_DEBUG").is_some() {
            eprintln!("  cand {code:>9} score {score}");
        }
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, code));
        }
    }
    best
}

pub(super) fn best_link(
    html: Option<&str>,
    subject: &str,
    text: &str,
    weak: &[(usize, usize)],
    strong: &[(usize, usize)],
) -> Option<(i32, String)> {
    static URL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"https?://[^\s<>"')\]]+"#).unwrap());
    let mut links = html.map(html::links).unwrap_or_default();
    if links.is_empty() {
        // Plain-text mail: the words before the URL on its line act as anchor text.
        links = URL
            .find_iter(text)
            .map(|m| {
                let ls = text[..m.start()].rfind('\n').map_or(0, |i| i + 1);
                (m.as_str().to_string(), text[ls..m.start()].to_string())
            })
            .collect();
    }
    let subject_talks = LINK_TEXT.is_match(subject);
    let mail_talks = LINK_TEXT.is_match(text) || !weak.is_empty();
    let mut best: Option<(i32, String)> = None;
    for (url, anchor) in links {
        if url.len() > 2000 || LINK_EXCLUDE.is_match(&url) || LINK_EXCLUDE.is_match(&anchor) {
            continue;
        }
        let mut score = 0;
        if LINK_URL_HINT.is_match(&url) {
            score += 30;
        }
        if has_long_token(&url) {
            score += 15;
        }
        if LINK_TEXT.is_match(&anchor) {
            score += 25;
        }
        if LINK_STRONG.is_match(&anchor) {
            score += 10;
        }
        if mail_talks {
            score += 10;
        }
        if subject_talks {
            score += 10;
        }
        if !strong.is_empty() {
            score -= 10; // talks about a code we couldn't find: don't guess a link
        }
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, url));
        }
    }
    best
}
