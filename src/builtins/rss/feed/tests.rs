use super::*;

pub(super) fn sample(count: usize) -> Feed {
    let articles: Vec<_> = (0..count)
        .rev()
        .map(|index| Article {
            id: index.to_string(),
            title: format!("Article {index}"),
            link: Some(format!("https://example.com/{index}")),
            body: "<p>Body</p>".into(),
            html: true,
            date: String::new(),
            timestamp: Some(index as i64),
        })
        .collect();
    Feed {
        url: "https://example.com/rss".into(),
        title: "Example".into(),
        seen_ids: articles.iter().map(|article| article.id.clone()).collect(),
        articles,
        initialized: true,
        read_ids: BTreeSet::new(),
    }
}

#[test]
fn initial_ten_are_unread_and_refresh_adds_only_new_items_without_losing_read_state() {
    let mut initial = sample(0);
    initial.initialized = false;
    let (mut baseline, notifications) = initial.merge(sample(15));
    assert!(notifications.is_empty());
    assert_eq!(baseline.articles.len(), 10);
    assert_eq!(baseline.articles[0].id, "14");
    assert_eq!(baseline.articles[9].id, "5");
    assert_eq!(baseline.unread_count(), 10);
    baseline.read_ids.insert("14".into());
    let (unchanged, notifications) = baseline.merge(sample(15));
    assert!(notifications.is_empty());
    assert_eq!(unchanged.articles.len(), 10);
    let (updated, notifications) = unchanged.merge(sample(16));
    assert_eq!(
        notifications
            .iter()
            .map(|article| article.id.as_str())
            .collect::<Vec<_>>(),
        ["15"]
    );
    assert_eq!(updated.articles.len(), 11);
    assert!(updated.read_ids.contains("14"));
    assert_eq!(updated.unread_count(), 10);
    let restored: Feed = serde_json::from_str(&serde_json::to_string(&updated).unwrap()).unwrap();
    let (restored, notifications) = restored.merge(sample(16));
    assert!(notifications.is_empty());
    assert!(restored.read_ids.contains("14"));
}

#[test]
fn timestamps_determine_the_latest_ten_even_when_the_feed_lists_oldest_first() {
    let items = (1..=15).map(|day| format!(
        "<item><guid>{day}</guid><title>Article {day}</title><pubDate>{day:02} Nov 2026 00:00:00 +0000</pubDate></item>"
    )).collect::<String>();
    let xml = format!("<rss version=\"2.0\"><channel><title>Example</title><link>https://example.com</link><description>Test</description>{items}</channel></rss>");
    let parsed = parse(xml.as_bytes(), "https://example.com/rss").unwrap();
    let mut initial = sample(0);
    initial.initialized = false;
    let (baseline, notifications) = initial.merge(parsed);
    assert!(notifications.is_empty());
    assert_eq!(baseline.articles[0].id, "15");
    assert_eq!(baseline.articles[9].id, "6");
}

#[test]
fn rss_html_and_atom_plain_text_are_distinguished_and_scripts_are_removed() {
    let rss = br#"<rss version="2.0" xmlns:content="http://purl.org/rss/1.0/modules/content/"><channel><title>Example</title><link>https://example.com/</link><description>RSS</description><item><guid>first</guid><title>HTML article</title><link>https://example.com/read</link><content:encoded><![CDATA[<h2>Heading</h2><p>Hello <strong>world</strong></p><script>alert(1)</script>]]></content:encoded></item></channel></rss>"#;
    let parsed = parse(rss, "https://example.com/rss").unwrap();
    let article = &parsed.articles[0];
    assert!(article.html);
    assert!(article_html(article, "Example").contains("<strong>world</strong>"));
    assert!(!article.body.contains("script"));
    let atom = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Atom</title><id>https://example.com/</id><updated>2026-11-19T00:00:00Z</updated><entry><id>text</id><title>Plain</title><content type="text">2 &lt; 3 &amp; 4</content><link href="/post"/></entry></feed>"#;
    let parsed = parse(atom, "https://example.com/atom").unwrap();
    let article = &parsed.articles[0];
    assert!(!article.html);
    assert!(article_html(article, "Atom").contains("2 &lt; 3 &amp; 4"));
    assert_eq!(article.link.as_deref(), Some("https://example.com/post"));
}

#[test]
fn subscription_urls_require_http_and_normalize_duplicate_fragments() {
    assert_eq!(
        normalize_url(" https://example.com/rss#section ").unwrap(),
        "https://example.com/rss"
    );
    assert!(normalize_url("file:///etc/passwd").is_err());
    assert!(normalize_url("javascript:alert(1)").is_err());
    assert!(parse(b"<html>Not a feed</html>", "https://example.com").is_err());
}
