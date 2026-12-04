use super::{ExtensionId, NotificationKey};

#[test]
fn stable_key_round_trips_and_scopes_local_ids_by_extension() {
    let first = NotificationKey {
        source_extension_id: ExtensionId::builtin("builtin.downloads/notifications"),
        notification_id: "download:42".into(),
    };
    let second = NotificationKey {
        source_extension_id: ExtensionId::builtin("builtin.pomodoro/notifications"),
        notification_id: "download:42".into(),
    };
    assert_ne!(first, second);
    assert_eq!(
        NotificationKey::from_stable_id(&first.stable_id()),
        Some(first)
    );
}
