use super::IslandState;

#[test]
fn island_starts_collapsed_and_expands_after_hover_intent() {
    let mut state = IslandState::default();
    assert!(!state.expanded);
    assert!(!state.observe_hover(false, 1.0));
    assert!(!state.observe_hover(true, 0.1));
    assert!(!state.expanded);
    assert!(state.observe_hover(true, 0.1));
    assert!(state.expanded);
    assert_eq!(state.width.target_value(), 244.0);
    assert_eq!(state.height.target_value(), 1.0);
}

#[test]
fn download_completion_opens_the_island_without_hover() {
    let mut state = IslandState::default();
    state.show_notification();
    assert!(state.expanded);
    assert_eq!(state.width.target_value(), 320.0);
    assert_eq!(state.height.target_value(), 1.0);
    assert!(!state.observe_hover(true, 0.2));
    assert!(state.expanded);
}

#[test]
fn pinned_island_stays_expanded_until_unpinned() {
    let mut state = IslandState::default();
    state.observe_hover(true, 0.2);
    state.toggle_pin();
    assert!(state.is_pinned());
    assert!(!state.observe_hover(false, 1.0));
    assert!(state.expanded);
    state.toggle_pin();
    assert!(!state.is_pinned());
    assert!(!state.observe_hover(false, 0.15));
    assert!(state.observe_hover(false, 0.15));
    assert!(!state.expanded);
}

#[test]
fn moving_from_capsule_to_panel_keeps_it_open_during_leave_grace() {
    let mut state = IslandState::default();
    state.observe_hover(true, 0.2);
    assert!(state.expanded);
    assert!(!state.observe_hover(false, 0.15));
    assert!(state.expanded);
    assert!(!state.observe_hover(true, 0.01));
    assert!(state.expanded);
    assert!(!state.observe_hover(false, 0.15));
    assert!(state.observe_hover(false, 0.15));
    assert!(!state.expanded);
    assert_eq!(state.width.target_value(), 114.0);
    assert_eq!(state.height.target_value(), 0.0);
}

#[test]
fn shrinking_page_stays_open_longer_when_the_pointer_falls_outside() {
    let mut state = IslandState::default();
    state.observe_hover(true, 0.2);
    state.defer_collapse_after_shrink();
    assert!(!state.observe_hover(true, 0.15));
    assert!(!state.observe_hover(false, 0.8));
    assert!(state.expanded);
    assert!(state.observe_hover(false, 0.3));
    assert!(!state.expanded);
}

#[test]
fn returning_to_the_smaller_page_restores_the_normal_leave_delay() {
    let mut state = IslandState::default();
    state.observe_hover(true, 0.2);
    state.defer_collapse_after_shrink();
    assert!(!state.observe_hover(false, 0.15));
    assert!(!state.observe_hover(true, 0.05));
    assert!(state.observe_hover(false, 0.3));
}

#[test]
fn opening_state_advances_smoothly_between_endpoints() {
    let mut state = IslandState::default();
    state.observe_hover(true, 0.2);
    let mut previous = 0.0;
    let mut middle = 0.0;
    for frame in 0..120 {
        let (_, progress) = state.advance(1.0 / 60.0);
        assert!(
            progress >= previous - 0.02,
            "spring should move continuously"
        );
        if frame == 8 {
            middle = progress;
        }
        previous = progress;
    }
    assert!((0.2..0.95).contains(&middle));
    assert!(!state.animating());
}

#[test]
fn changing_metric_width_during_expansion_does_not_retarget_the_spring() {
    let mut state = IslandState::default();
    state.set_expanded_width(300.0);
    state.observe_hover(true, 0.2);
    state.advance(1.0 / 60.0);
    let target = state.width.target_value();
    state.set_expanded_width(350.0);
    assert_eq!(state.width.target_value(), target);
    assert_eq!(target, 300.0);
}

#[test]
fn switching_to_and_from_settings_retargets_the_expanded_capsule_width() {
    let mut state = IslandState::default();
    state.observe_hover(true, 0.2);
    state.retarget_expanded_width(1080.0);
    assert_eq!(state.width.target_value(), 1080.0);
    state.retarget_expanded_width(400.0);
    assert_eq!(state.width.target_value(), 400.0);
    state.retarget_expanded_width(300.0);
    assert_eq!(state.width.target_value(), 300.0);
}

#[test]
fn capsule_content_width_is_used_again_after_closing() {
    let mut state = IslandState::default();
    state.set_capsule_width(240.0);
    state.observe_hover(true, 0.2);
    state.observe_hover(false, 0.3);
    assert_eq!(state.width.target_value(), 240.0);
}

#[test]
fn a_settled_close_returns_the_capsule_to_capsule_bounds() {
    let mut state = IslandState::default();
    state.observe_hover(true, 0.2);
    for _ in 0..120 {
        state.advance(1.0 / 60.0);
    }
    state.observe_hover(false, 0.3);
    let (width, progress) = (0..120).map(|_| state.advance(1.0 / 60.0)).last().unwrap();
    assert!(!state.animating());
    assert!(!state.expanded);
    assert!(progress <= 0.002);
    assert!((width - 114.0).abs() < 0.1);
}

#[test]
fn closing_a_notification_collapses_without_reopening_the_widget_under_the_pointer() {
    let mut state = IslandState::default();
    state.show_notification();
    state.close_notification();
    assert!(!state.expanded);
    assert!(state.hides_widget());
    assert!(!state.observe_hover(true, 1.0));
    assert!(state.hides_widget());
    state.observe_hover(false, 0.01);
    assert!(state.observe_hover(true, 0.2));
    assert!(!state.hides_widget());
}
