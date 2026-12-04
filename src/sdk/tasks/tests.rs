use super::TaskScope;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;

#[test]
fn shutdown_cancels_and_joins_extension_tasks() {
    let scope = TaskScope::default();
    let finished = Arc::new(AtomicBool::new(false));
    let task_finished = finished.clone();
    scope
        .spawn("sdk-test", move |cancel| {
            while !cancel.is_cancelled() {
                std::thread::park_timeout(Duration::from_millis(10));
            }
            task_finished.store(true, Ordering::Release);
        })
        .unwrap();
    assert!(scope.shutdown());
    assert!(finished.load(Ordering::Acquire));
    assert!(scope.token().is_cancelled());
}
