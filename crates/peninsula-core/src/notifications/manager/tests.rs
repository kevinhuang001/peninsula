use super::NotificationManager;
use peninsula_contracts::{
    ExtensionId, Notification, NotificationAction, NotificationPriority, NotificationStatus,
};
use std::time::{Duration, Instant, SystemTime};

fn item(id: &str) -> Notification {
    Notification {
        source_id: ExtensionId::builtin("builtin.test/notifications"),
        id: id.into(),
        title: format!("Notification {id}"),
        body: "body".into(),
        icon: None,
        priority: NotificationPriority::Normal,
        actions: vec![NotificationAction {
            id: "open".into(),
            label: "Open".into(),
            data: None,
        }],
        created_at: SystemTime::now(),
    }
}

#[test]
fn disabling_a_source_rejects_new_items_and_removes_popups_without_losing_history() {
    let mut manager = NotificationManager::default();
    let first = item("first");
    let key = first.key();
    assert!(manager.publish_if_enabled(first, |_| true));
    manager.retain_alert_sources(|_| false);
    assert!(!manager.update(Instant::now(), true, false));
    assert_eq!(manager.status(&key), Some(NotificationStatus::Pending));
    assert!(!manager.publish_if_enabled(item("late"), |_| false));
    assert_eq!(manager.pending_count(), 1);
}

#[test]
fn close_and_timeout_only_change_presentation_state() {
    let now = Instant::now();
    let mut manager = NotificationManager::default();
    let notification = item("one");
    let key = notification.key();
    manager.publish(notification);
    assert!(manager.update(now, true, false));
    manager.dismiss_alert();
    assert_eq!(manager.pending_count(), 1);
    assert!(!manager.update(now + Duration::from_secs(9), true, false));
    assert!(manager.show_again(&key, now + Duration::from_secs(10)));
    assert_eq!(manager.pending_count(), 1);
}

#[test]
fn action_acknowledgement_and_clear_all_remove_pending_queue_entries() {
    let now = Instant::now();
    let mut manager = NotificationManager::default();
    manager.publish(item("one"));
    manager.publish(item("two"));
    assert!(manager.update(now, true, false));
    assert_eq!(manager.acknowledge_all(), 2);
    assert_eq!(manager.pending_count(), 0);
    assert!(!manager.update(now + Duration::from_secs(20), true, false));
    assert_eq!(manager.pending_count(), 0);
    assert!(manager
        .store
        .get(&item("one").key())
        .is_some_and(|record| record.status == NotificationStatus::Acknowledged));
}

#[test]
fn duplicate_publication_is_ignored_and_quiet_mode_preserves_queue() {
    let now = Instant::now();
    let mut manager = NotificationManager::default();
    let notification = item("same");
    manager.publish(notification.clone());
    assert!(!manager.publish(notification));
    assert!(!manager.update(now, true, true));
    assert_eq!(manager.pending_count(), 1);
    assert!(manager.update(now + Duration::from_secs(1), true, false));
    manager.suppress_alert();
    assert_eq!(manager.pending_count(), 1);
    assert!(manager.update(now + Duration::from_secs(2), true, false));
}

#[test]
fn single_acknowledgement_removes_the_current_alert_and_its_queued_duplicate() {
    let now = Instant::now();
    let mut manager = NotificationManager::default();
    let first = item("first");
    let first_key = first.key();
    manager.publish(first.clone());
    manager.publish(item("second"));
    assert_eq!(
        manager.status(&first_key),
        Some(NotificationStatus::Pending)
    );
    assert!(manager.update(now, true, false));
    manager.record_action(
        first_key.clone(),
        NotificationAction {
            id: "open".into(),
            label: "Open".into(),
            data: None,
        },
    );
    assert!(manager.acknowledge(&first_key));
    assert_eq!(manager.current(), None);
    assert_eq!(
        manager.status(&first_key),
        Some(NotificationStatus::Acknowledged)
    );
    assert_eq!(manager.action_log().len(), 1);
    assert!(manager.update(now + Duration::from_secs(1), true, false));
    assert_eq!(
        manager
            .current()
            .map(|notification| notification.id.as_str()),
        Some("second")
    );
    assert_eq!(manager.pending_count(), 1);
}

#[test]
fn failed_persistence_does_not_accept_a_notification() {
    let root = tempfile::tempdir().unwrap();
    let blocked_parent = root.path().join("not-a-directory");
    std::fs::write(&blocked_parent, b"x").unwrap();
    let mut manager = NotificationManager::open(blocked_parent.join("notifications.json"));
    assert!(manager.try_publish(item("not-saved")).is_err());
    assert_eq!(manager.pending_count(), 0);
}
