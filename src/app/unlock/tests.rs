use super::*;

#[test]
fn unlock_interactions_have_precedence_and_do_not_expose_password() {
    let now = Instant::now();
    let mut view = UnlockView {
        last_edit: Some(now),
        ..UnlockView::default()
    };
    assert_eq!(view.mascot_state(false, now), UnlockMascotState::Idle);
    assert_eq!(view.mascot_state(true, now), UnlockMascotState::Typing);
    assert_eq!(
        view.mascot_state(true, now + TYPING_TIMEOUT),
        UnlockMascotState::Attentive
    );
    view.failed = Some(now);
    assert_eq!(view.mascot_state(true, now), UnlockMascotState::Failed);
    let (_sender, receiver) = mpsc::channel();
    view.task = Some(receiver);
    assert!(view.visible(false));
    assert_eq!(view.mascot_state(true, now), UnlockMascotState::Verifying);
    view.task = None;
    assert!(!view.visible(false));
}

#[test]
fn handoff_uses_the_unlock_and_capsule_endpoints_and_respects_off_policy() {
    let now = Instant::now();
    let view = UnlockView {
        success_at: Some(now),
        ..UnlockView::default()
    };
    let start = view.handoff(now, MotionPolicy::Full).unwrap();
    assert_eq!(start.width(190.0), WIDTH);
    assert_eq!(start.items_opacity(), 0.0);
    assert_eq!(start.status_opacity(), 1.0);
    let middle = view
        .handoff(now + Duration::from_millis(220), MotionPolicy::Full)
        .unwrap();
    assert!(middle.width(190.0) < WIDTH && middle.width(190.0) > 190.0);
    assert!(middle.items_opacity() > 0.0 && middle.status_opacity() > 0.0);
    let end = view
        .handoff(now + Duration::from_millis(440), MotionPolicy::Full)
        .unwrap();
    assert!(end.finished());
    assert_eq!(end.width(190.0), 190.0);
    let off = view.handoff(now, MotionPolicy::Off).unwrap();
    assert!(off.finished());
    assert_eq!(off.width(190.0), 190.0);
}
