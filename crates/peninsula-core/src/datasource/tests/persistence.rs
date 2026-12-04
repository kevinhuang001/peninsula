use super::*;

#[test]
fn instance_settings_and_alert_time_survive_changes_and_restart() {
    let root = tempfile::tempdir().unwrap();
    {
        let mut manager = DataSourceManager::open(root.path());
        manager.import(definition(), false).unwrap();
        manager
            .prepare_alert("open-meteo-shanghai-temperature", "alert-test", 1_000_000)
            .unwrap();
        manager
            .alert_accepted("open-meteo-shanghai-temperature", "alert-test", 1_000_000)
            .unwrap();
        manager
            .set_refresh_interval("open-meteo-shanghai-temperature", Duration::from_secs(120))
            .unwrap();
        assert!(manager
            .set_refresh_interval("open-meteo-shanghai-temperature", Duration::from_secs(20))
            .is_err());
        manager
            .set_input(
                "open-meteo-shanghai-temperature",
                "alert_threshold",
                Value::from(8),
            )
            .unwrap();
        manager
            .set_enabled("open-meteo-shanghai-temperature", false)
            .unwrap();
        manager
            .set_enabled("open-meteo-shanghai-temperature", true)
            .unwrap();
        let mut updated = definition();
        updated.description = "重新导入后的描述".into();
        manager.import(updated, false).unwrap();
    }
    let manager = DataSourceManager::open(root.path());
    let source = manager.snapshots().remove(0);
    assert_eq!(source.refresh_interval_ms, 120_000);
    let alert = manager
        .contributions()
        .into_iter()
        .find(|entry| entry.kind == peninsula_contracts::ContributionKind::Notification)
        .unwrap();
    assert_eq!(
        alert.settings[0].default,
        Some(peninsula_contracts::SettingValue::Duration(
            DEFAULT_MIN_ALERT_INTERVAL_MS
        ))
    );
    assert_eq!(source.last_alert_ms, Some(1_000_000));
    assert!(!alert.default_enabled);
    assert!(source.enabled);
}

#[test]
fn interrupted_alert_commit_recovers_only_from_its_matching_history_entry() {
    let root = tempfile::tempdir().unwrap();
    let source_id = "open-meteo-shanghai-temperature";
    let notification_id = "alert-900000";
    {
        let mut manager = DataSourceManager::open(root.path());
        manager.import(definition(), false).unwrap();
        manager
            .prepare_alert(source_id, notification_id, 900_000)
            .unwrap();
    }
    let mut manager = DataSourceManager::open(root.path());
    let history = BTreeSet::from([peninsula_contracts::NotificationKey {
        source_extension_id: super::notification_id(source_id).unwrap(),
        notification_id: notification_id.into(),
    }]);
    manager.reconcile_alert_history(&history).unwrap();
    assert_eq!(manager.snapshots()[0].last_alert_ms, Some(900_000));

    manager.delete(source_id).unwrap();
    manager.import(definition(), false).unwrap();
    manager.reconcile_alert_history(&history).unwrap();
    assert_eq!(manager.snapshots()[0].last_alert_ms, None);
}

#[test]
fn malformed_storage_is_reported_and_never_overwritten() {
    let root = tempfile::tempdir().unwrap();
    let storage = root.path().join("data-sources/instances.json");
    fs::create_dir_all(storage.parent().unwrap()).unwrap();
    fs::write(&storage, b"not json").unwrap();
    let mut manager = DataSourceManager::open(root.path());
    assert!(manager.import(definition(), false).is_err());
    assert_eq!(fs::read(storage).unwrap(), b"not json");
}

#[test]
fn ignored_old_definition_is_preserved_without_blocking_a_new_import() {
    let root = tempfile::tempdir().unwrap();
    let definitions = root.path().join("data-sources/definitions");
    fs::create_dir_all(&definitions).unwrap();
    let old_file = definitions.join("old-source.pds.json");
    fs::write(
        &old_file,
        br#"{"schema":"peninsula.datasource/v1","request":{"interval":"5m"}}"#,
    )
    .unwrap();
    let old_bytes = fs::read(&old_file).unwrap();
    let mut manager = DataSourceManager::open(root.path());
    assert!(manager.storage_error().is_some());
    manager.import(definition(), false).unwrap();
    manager
        .set_refresh_interval("open-meteo-shanghai-temperature", Duration::from_secs(120))
        .unwrap();
    assert_eq!(fs::read(old_file).unwrap(), old_bytes);
    assert_eq!(manager.snapshots().len(), 1);
}
