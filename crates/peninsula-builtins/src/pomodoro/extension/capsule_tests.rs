use super::*;

#[test]
fn capsule_is_hidden_until_start_and_after_reset() {
    let mut extension = PomodoroExtension::default();
    let now = Instant::now();
    assert_eq!(
        extension.capsule_views()[0].visibility,
        CapsuleVisibility::Hidden
    );
    let output = extension.on_action(Action::Toggle, now);
    assert!(output
        .invalidated
        .contains(&ExtensionId::builtin(WIDGET_ID)));
    assert_eq!(
        extension.capsule_views()[0].visibility,
        CapsuleVisibility::Visible
    );
    extension.on_action(Action::Toggle, now);
    assert_eq!(
        extension.capsule_views()[0].visibility,
        CapsuleVisibility::Visible
    );
    extension.on_action(Action::Reset, now);
    assert_eq!(
        extension.capsule_views()[0].visibility,
        CapsuleVisibility::Hidden
    );
}
