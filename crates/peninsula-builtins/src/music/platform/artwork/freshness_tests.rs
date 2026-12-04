use super::*;
#[test]
fn slow_artwork_loader_never_blocks_media_observation() {
    let mut cache = Cache::default();
    let tasks = peninsula_sdk::execution::tasks::TaskScope::default();
    let (release, wait) = std::sync::mpsc::channel();
    let start = Instant::now();
    assert!(cache
        .get(&tasks, "slow", move |_| {
            let _ = wait.recv_timeout(Duration::from_secs(2));
            None
        })
        .is_none());
    assert!(start.elapsed() < Duration::from_millis(200));
    release.send(()).unwrap();
    assert!(tasks.shutdown());
}
