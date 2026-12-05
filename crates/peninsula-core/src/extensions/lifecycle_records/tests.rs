use super::{ExtensionId, ExtensionLifecycleRecord, LifecycleManager};
use peninsula_sdk::HostContext;
use std::time::Instant;

#[test]
fn lifecycle_records_and_extension_configuration_persist() {
    let root = std::env::temp_dir().join(format!("peninsula-lifecycle-{}", std::process::id()));
    let id = ExtensionId::builtin("builtin.test/lifecycle");
    let mut manager = LifecycleManager::load(Some(root.join("state.tsv")));
    manager
        .set(
            id.clone(),
            ExtensionLifecycleRecord {
                version: "1.2.3".into(),
                enabled: true,
                initialized: true,
                last_result: "on_start:ok".into(),
                last_failure: None,
            },
        )
        .unwrap();
    let loaded = LifecycleManager::load(Some(root.join("state.tsv")));
    assert_eq!(loaded.record(&id).unwrap().version, "1.2.3");
    assert!(loaded.record(&id).unwrap().initialized);

    let host = HostContext::new(root.clone(), root.join("config"));
    let context = host.unscoped();
    context.schedule_at("test", Instant::now());
    context.cancel_task("old");
    let (scheduled, canceled) = host.drain_tasks();
    assert_eq!(scheduled[0].0, "test");
    assert_eq!(canceled, vec!["old".to_owned()]);
    let _ = std::fs::remove_dir_all(root);
}
