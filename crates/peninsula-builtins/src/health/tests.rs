use super::*;

fn context(root: &std::path::Path) -> peninsula_sdk::HostContext {
    peninsula_sdk::HostContext::new(root.join("data"), root.join("config"))
}

#[test]
fn drinking_updates_volume_and_only_resets_the_water_timer() {
    let mut health = HealthExtension::default();
    let start = SystemTime::now();
    health.state = SavedState::new(start);
    let now = start + Duration::from_secs(600);
    health.record(WATER, now);
    assert_eq!(health.state.water_today(now), 100);
    assert_eq!(
        health.state.reminders[WATER].next_due(health.intervals[WATER]),
        now + Duration::from_secs(1800)
    );
    assert_eq!(health.state.reminders[STAND].last_action, start);
    health.record(STAND, now);
    assert_eq!(health.state.reminders[STAND].last_action, now);
    assert_eq!(health.state.water_today(now), 100);
}

#[test]
fn goal_suppresses_water_notifications_and_midnight_restores_them() {
    let start = next_midnight(SystemTime::now()) + Duration::from_secs(3600);
    let mut health = HealthExtension {
        state: SavedState::new(start),
        daily_goal_ml: 200,
        ..HealthExtension::default()
    };
    health.record(WATER, start);
    health.record(WATER, start);
    let output = health.remind(start + Duration::from_secs(3600), Instant::now());
    assert!(health.goal_met(start));
    assert_eq!(output.notifications.len(), 1);
    assert_eq!(output.notifications[0].actions[0].id, "stand");
    assert!(!output
        .schedule
        .iter()
        .any(|task| task.task_id == TASKS[WATER]));
    assert!(output.cancel_tasks.contains(&TASKS[WATER].into()));
    assert!(output
        .schedule
        .iter()
        .any(|task| task.task_id == MIDNIGHT_TASK));
    let tomorrow = next_midnight(start) + Duration::from_secs(1);
    health.remind(tomorrow, Instant::now());
    assert_eq!(health.state.water_today(tomorrow), 0);
    assert!(!health.goal_met(tomorrow));
    assert!(health
        .schedule(tomorrow, Instant::now())
        .schedule
        .iter()
        .any(|task| task.task_id == TASKS[WATER]));
}

#[test]
fn state_survives_restart_and_settings_change_relative_to_the_last_action() {
    let root = tempfile::tempdir().unwrap();
    let host = context(root.path());
    let ctx = host.unscoped();
    let mut health = HealthExtension::default();
    health.on_start(&ctx).unwrap();
    health.record(WATER, SystemTime::now());
    let last = health.state.reminders[WATER].last_action;
    health.on_stop(&ctx).unwrap();
    let mut restored = HealthExtension::default();
    restored.on_start(&ctx).unwrap();
    assert_eq!(restored.state.water_ml, 100);
    assert_eq!(restored.state.reminders[WATER].last_action, last);
    let output = restored.on_settings_changed(
        &ctx,
        &ExtensionId::builtin(ID),
        &[
            ("daily_goal_ml".into(), SettingValue::Integer(100)),
            ("sip_ml".into(), SettingValue::Integer(250)),
            ("water_minutes".into(), SettingValue::Integer(15)),
        ]
        .into(),
        ReloadPolicy::Live,
    );
    assert_eq!(
        restored.state.reminders[WATER].next_due(restored.intervals[WATER]),
        last + Duration::from_secs(900)
    );
    assert!(!output
        .schedule
        .iter()
        .any(|task| task.task_id == TASKS[WATER]));
    restored.record(WATER, SystemTime::now());
    assert_eq!(restored.state.water_ml, 350);
}

#[test]
fn notification_buttons_record_actions_and_replace_the_scheduled_deadlines() {
    let root = tempfile::tempdir().unwrap();
    let host = context(root.path());
    let ctx = host.unscoped();
    let mut health = HealthExtension::default();
    health.on_start(&ctx).unwrap();
    let id = ExtensionId::builtin(NOTIFICATION_ID);
    health.on_contribution_start(&ctx, &id).unwrap();
    host.drain_tasks();
    let notification = health.notification(WATER, SystemTime::now());
    health
        .on_notification_action(&notification, &notification.actions[0])
        .unwrap();
    assert_eq!(health.state.water_ml, health.sip_ml);
    let (scheduled, canceled) = host.drain_tasks();
    assert!(scheduled.iter().any(|(id, _)| id == SYNC_TASK));
    assert!(!canceled.contains(&TASKS[WATER].into()));
    let output =
        health.on_contribution_event(&ctx, &id, &Event::Custom(SYNC_TASK.into()), Instant::now());
    assert!(output
        .schedule
        .iter()
        .any(|task| task.task_id == TASKS[WATER]));
}

#[test]
fn reaching_the_goal_resolves_an_already_queued_water_reminder() {
    let now = SystemTime::now();
    let mut health = HealthExtension::default();
    health.daily_goal_ml = health.sip_ml;
    health.state.reminders[WATER] = Reminder::new(now - health.intervals[WATER]);
    let reminder = health.remind(now, Instant::now()).notifications.remove(0);
    health.record(WATER, now);
    let output = health.schedule(now, Instant::now());
    assert_eq!(output.resolved_notifications, [reminder.key()]);
    assert!(!output
        .schedule
        .iter()
        .any(|task| task.task_id == TASKS[WATER]));
}
