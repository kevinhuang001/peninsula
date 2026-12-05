use super::*;
#[test]
fn process_sort_is_independent_of_worker_lifecycle() {
    let mut e = PerformanceExtension::default();
    assert!(e.snapshots.is_none());
    let output = e.on_action(
        peninsula_contracts::Action::Select("process-memory".into()),
        std::time::Instant::now(),
    );
    assert!(e.sort_memory);
    assert_eq!(output.invalidated, vec![ExtensionId::builtin(ID)]);
}
