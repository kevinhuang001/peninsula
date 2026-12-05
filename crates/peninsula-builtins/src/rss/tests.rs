use super::*;
use std::{io::Write, path::PathBuf, thread};

fn incoming(count: usize) -> Feed {
    let items = (0..count).rev().map(|index| format!(
        "<item><guid>{index}</guid><title>Article {index}</title><link>https://example.com/{index}</link><description>Content</description></item>"
    )).collect::<String>();
    let xml = format!("<rss version=\"2.0\"><channel><title>Example</title><link>https://example.com</link><description>Test</description>{items}</channel></rss>");
    feed::parse(xml.as_bytes(), "https://example.com/rss").unwrap()
}

fn with_empty_feed(directory: PathBuf) -> RssExtension {
    let mut feed = incoming(0);
    feed.initialized = false;
    RssExtension {
        selected: Some(feed.url.clone()),
        feeds: vec![feed],
        storage: Some(StorageArea::from_root(
            peninsula_sdk::storage::AreaKind::Data,
            directory,
        )),
        ..Default::default()
    }
}

#[test]
fn new_articles_publish_one_notification_with_a_view_action_and_do_not_repeat() {
    let root = tempfile::tempdir().unwrap();
    let mut extension = with_empty_feed(root.path().to_owned());
    assert!(extension.receive_feed(0, incoming(15)).unwrap().is_none());
    assert_eq!(extension.feeds[0].unread_count(), 10);
    let notification = extension.receive_feed(0, incoming(17)).unwrap().unwrap();
    assert!(extension.handles_notification(&notification.source_id));
    assert!(notification.title.contains("2 篇新文章"));
    assert_eq!(notification.actions[0].label, "查看");
    let target: ReaderTarget =
        serde_json::from_str(notification.actions[0].data.as_deref().unwrap()).unwrap();
    assert_eq!(target.article.id, "16");
    assert_eq!(target.url, extension.feeds[0].url);
    assert!(extension.receive_feed(0, incoming(17)).unwrap().is_none());
    extension.feeds = extension
        .storage
        .as_ref()
        .unwrap()
        .read_json("subscriptions.json")
        .unwrap()
        .unwrap();
    assert!(extension.receive_feed(0, incoming(17)).unwrap().is_none());
}

#[test]
fn read_and_unread_buttons_persist_state_and_resolve_the_matching_update() {
    let root = tempfile::tempdir().unwrap();
    let mut extension = with_empty_feed(root.path().to_owned());
    extension.receive_feed(0, incoming(1)).unwrap();
    let notification = extension.receive_feed(0, incoming(2)).unwrap().unwrap();
    let output = extension.on_action(Action::Custom("read:1".into()), Instant::now());
    assert_eq!(output.resolved_notifications, [notification.key()]);
    assert_eq!(extension.feeds[0].unread_count(), 1);
    let stored: Vec<Feed> = extension
        .storage
        .as_ref()
        .unwrap()
        .read_json("subscriptions.json")
        .unwrap()
        .unwrap();
    assert!(stored[0].read_ids.contains("1"));
    extension.on_action(Action::Custom("read:1".into()), Instant::now());
    assert_eq!(extension.feeds[0].unread_count(), 2);
    assert!(!extension.feeds[0].read_ids.contains("1"));
}

#[test]
fn failed_cache_writes_keep_the_previous_baseline_so_the_update_can_retry() {
    let directory = tempfile::tempdir().unwrap();
    let mut extension = with_empty_feed(directory.path().to_owned());
    extension.receive_feed(0, incoming(2)).unwrap();
    let invalid_directory = tempfile::NamedTempFile::new().unwrap();
    extension.storage = Some(StorageArea::from_root(
        peninsula_sdk::storage::AreaKind::Data,
        invalid_directory.path(),
    ));
    assert!(extension.receive_feed(0, incoming(3)).is_err());
    assert_eq!(extension.feeds[0].articles.len(), 2);
    assert!(!extension.feeds[0].seen_ids.contains("2"));
    extension.storage = Some(StorageArea::from_root(
        peninsula_sdk::storage::AreaKind::Data,
        directory.path(),
    ));
    assert!(extension.receive_feed(0, incoming(3)).unwrap().is_some());
}

#[test]
fn adding_refreshing_restoring_and_unsubscribing_work_through_extension_actions() {
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
    };

    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/feed.xml", server.local_addr().unwrap());
    let serving = thread::spawn(move || {
        let (mut socket, _) = server.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(&socket);
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                break;
            }
        }
        let body = r#"<rss version="2.0"><channel><title>Local feed</title><link>https://example.com</link><description>Test</description><item><guid>one</guid><title>Saved article</title><description><![CDATA[<p>Rendered <b>HTML</b></p>]]></description></item></channel></rss>"#;
        write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/rss+xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    });
    let root = tempfile::tempdir().unwrap();
    let ctx = peninsula_sdk::HostContext::new(root.path().join("data"), root.path().join("config"))
        .unscoped();
    let mut extension = RssExtension::default();
    extension.on_start(&ctx).unwrap();
    extension
        .on_contribution_start(&ctx, &ExtensionId::builtin(SERVICE_ID))
        .unwrap();
    extension.on_action(
        Action::SetText {
            key: "rss-url".into(),
            value: address.clone(),
        },
        Instant::now(),
    );
    extension.on_action(Action::Custom("subscribe".into()), Instant::now());
    assert!(extension.error.is_none());
    assert_eq!(extension.feeds.len(), 1);
    assert!(extension.pending.contains(&address));
    // A duplicate submission selects the existing subscription.
    extension.draft = format!("{address}#duplicate");
    extension.on_action(Action::Custom("subscribe".into()), Instant::now());
    assert_eq!(extension.feeds.len(), 1);
    let deadline = Instant::now() + Duration::from_secs(8);
    while extension.feeds[0].articles.is_empty() {
        extension.on_contribution_update(&ctx, &ExtensionId::builtin(SERVICE_ID), Instant::now());
        assert!(
            Instant::now() < deadline,
            "feed did not load: {:?}",
            extension.errors
        );
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(extension.feeds[0].title, "Local feed");
    assert!(extension.feeds[0].articles[0].html);
    assert!(extension.pending.is_empty());
    extension.on_stop(&ctx).unwrap();
    serving.join().unwrap();

    let mut restored = RssExtension::default();
    restored.on_start(&ctx).unwrap();
    assert_eq!(restored.feeds[0].url, address);
    assert_eq!(restored.feeds[0].articles[0].title, "Saved article");
    restored.on_action(Action::Custom("unsubscribe".into()), Instant::now());
    assert!(restored.feeds.is_empty());
    assert!(restored.selected.is_none());
    restored.on_stop(&ctx).unwrap();
    restored.on_start(&ctx).unwrap();
    assert!(restored.feeds.is_empty());
}
