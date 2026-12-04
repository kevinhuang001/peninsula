use super::*;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
#[test]
fn cancelling_wakes_sleep_and_joins_worker() {
    let count = Arc::new(AtomicUsize::new(0));
    let counter = count.clone();
    let worker = Worker::spawn("test", Duration::from_secs(60), move || {
        counter.fetch_add(1, Ordering::SeqCst)
    });
    worker.updates.recv_timeout(Duration::from_secs(1)).unwrap();
    let before = std::time::Instant::now();
    drop(worker);
    assert!(before.elapsed() < Duration::from_secs(1));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}
