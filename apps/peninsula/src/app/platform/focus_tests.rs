#[test]
fn only_pointer_entry_requests_focus_never_idle_or_exit() {
    let mut focus = super::HoverFocus::default();
    for inside in [false, false, false] {
        assert!(!focus.entered(inside));
    }
    assert!(focus.entered(true));
    assert!(!focus.entered(true));
    assert!(!focus.entered(false));
    assert!(!focus.entered(false));
    assert!(focus.entered(true));
}
