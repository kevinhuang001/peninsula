use super::*;
#[test]
fn stopped_timer_is_restored_paused_and_auto_start_uses_a_new_deadline() {
    let root = tempfile::tempdir().unwrap();
    let ctx =
        peninsula_sdk::HostContext::new(root.path().into(), root.path().join("config")).unscoped();
    let mut extension = PomodoroExtension::default();
    extension.on_start(&ctx).unwrap();
    extension.on_action(Action::Toggle, Instant::now());
    extension.on_stop(&ctx).unwrap();
    let mut restored = PomodoroExtension::default();
    restored.on_start(&ctx).unwrap();
    assert!(!restored.timer.running);
    assert!(restored.timer.remaining_at(Instant::now()) <= 25.0 * 60.0);
    restored.auto_start = true;
    let now = Instant::now();
    restored.on_action(Action::Toggle, now);
    let deadline = restored.timer.deadline().unwrap();
    let output = restored.on_event(&Event::Custom(TIMER_TASK.into()), deadline);
    assert!(restored.timer.running);
    assert_eq!(restored.timer.phase, Phase::Break);
    assert_eq!(output.schedule.len(), 1);
    assert_eq!(output.notifications.len(), 1);
}
