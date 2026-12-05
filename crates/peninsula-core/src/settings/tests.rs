use super::*;
use crate::extensions::registry::ExtensionRegistry;
use peninsula_contracts::{ContributionKind, SettingSchema, SettingValue as V};

fn descriptor(version: u32, key: &str) -> ExtensionDescriptor {
    let contribution = peninsula_contracts::ContributionDescriptor::builtin(
        "test.settings/widget",
        ContributionKind::Widget,
        "Test",
        "",
        true,
        0,
    );
    ExtensionDescriptor::builtin("test.settings", "Test", "", vec![contribution]).with_settings(
        version,
        vec![
            SettingSchema::new(key, V::Integer(1000), "Interval").range(250.0, 10_000.0),
            SettingSchema {
                reload_policy: ReloadPolicy::Restart,
                ..SettingSchema::new("startup_mode", V::Boolean(false), "Startup mode")
            },
            SettingSchema {
                options: vec!["capsule".into(), "detailed".into()],
                reload_policy: ReloadPolicy::Reload,
                ..SettingSchema::new("mode", V::Enum("capsule".into()), "Appearance")
            },
        ],
    )
}

#[test]
fn seeds_once_validates_atomically_and_reloads_all_policies() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let descriptor = descriptor(1, "interval");
    let mut host = SettingsStore::open(path.clone());
    let values = host.load(&descriptor).unwrap();
    assert_eq!(values["mode"], V::Enum("capsule".into()));
    assert_eq!(values["interval"], V::Integer(1000));
    let before = fs::read(&path).unwrap();
    assert!(host
        .update(
            &descriptor,
            [
                ("interval".into(), V::Integer(249)),
                ("startup_mode".into(), V::Boolean(true))
            ]
            .into()
        )
        .is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(host.values(&descriptor).unwrap(), &values);
    assert_eq!(
        host.update(
            &descriptor,
            [
                ("interval".into(), V::Integer(2000)),
                ("startup_mode".into(), V::Boolean(true)),
                ("mode".into(), V::Enum("detailed".into())),
            ]
            .into()
        )
        .unwrap(),
        [
            ("interval".into(), ReloadPolicy::Live),
            ("startup_mode".into(), ReloadPolicy::Restart),
            ("mode".into(), ReloadPolicy::Reload),
        ]
    );
    let values = SettingsStore::open(path).load(&descriptor).unwrap();
    assert_eq!(values["interval"], V::Integer(2000));
    assert_eq!(values["mode"], V::Enum("detailed".into()));
    assert_eq!(values["startup_mode"], V::Boolean(true));
}

#[test]
fn older_records_use_current_defaults_until_edited_and_newer_records_are_protected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let mut host = SettingsStore::open(path.clone());
    let old = descriptor(1, "interval");
    let current = descriptor(2, "refresh_interval");
    host.update(&old, [("interval".into(), V::Integer(2500))].into())
        .unwrap();
    let original = fs::read(&path).unwrap();

    assert_eq!(
        host.load(&current).unwrap()["refresh_interval"],
        V::Integer(1000)
    );
    assert!(host.values(&current).is_none());
    assert!(host
        .update(&current, SettingsStore::defaults(&current))
        .unwrap()
        .is_empty());
    assert_eq!(fs::read(&path).unwrap(), original);

    host.update(
        &current,
        [("refresh_interval".into(), V::Integer(3000))].into(),
    )
    .unwrap();
    let saved = fs::read(&path).unwrap();
    assert_eq!(
        host.values(&current).unwrap()["refresh_interval"],
        V::Integer(3000)
    );
    assert!(host.load(&old).is_err());
    assert!(host.update(&old, Settings::new()).is_err());
    assert_eq!(fs::read(path).unwrap(), saved);
}

#[test]
fn unreadable_file_is_never_overwritten_and_bad_defaults_fail_registration() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, b"{damaged").unwrap();
    let mut host = SettingsStore::open(path.clone());
    let mut descriptor = descriptor(1, "interval");
    assert!(host.load(&descriptor).is_err());
    assert_eq!(fs::read(path).unwrap(), b"{damaged");
    descriptor.settings[0].default = Some(V::Float(f64::NAN));
    assert!(ExtensionRegistry::default().register(descriptor).is_err());
}
#[test]
fn first_dynamic_contribution_edit_seeds_a_valid_record_atomically() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("contribution-settings.json");
    let entry = peninsula_contracts::ContributionDescriptor::builtin(
        "test.market/assets/stock/TEST/price-alert",
        ContributionKind::Notification,
        "TEST Price Alert",
        "bell",
        false,
        0,
    )
    .with_settings(
        1,
        vec![
            SettingSchema::new("threshold", V::Float(0.0), "Target"),
            SettingSchema {
                options: vec!["above".into(), "below".into()],
                ..SettingSchema::new("condition", V::Enum("above".into()), "Condition")
            },
        ],
    );
    let mut store = SettingsStore::open(path.clone());
    // A schema-invalid edit must not leave a half-initialized record.
    assert!(store
        .update(&entry, [("unknown".into(), V::Boolean(true)),].into())
        .is_err());
    assert!(store.values(&entry).is_none());
    assert!(!path.exists());

    store
        .update(&entry, [("threshold".into(), V::Float(150.5))].into())
        .unwrap();
    assert_eq!(
        store.values(&entry).unwrap().get("threshold"),
        Some(&V::Float(150.5)),
    );
    assert_eq!(
        store.values(&entry).unwrap().get("condition"),
        Some(&V::Enum("above".into())),
    );
    let stored = SettingsStore::open(path).load(&entry).unwrap();
    assert_eq!(stored["threshold"], V::Float(150.5));
}
