use super::{Direction, TrackpadSwipe};
use eframe::egui::vec2;

#[test]
fn consecutive_native_swipes_turn_pages_even_during_momentum() {
    use super::ScrollPhase::*;
    let mut swipe = TrackpadSwipe::default();
    assert_eq!(swipe.phased(Began, vec2(-20.0, 0.0), true), None);
    assert_eq!(
        swipe.phased(Changed, vec2(-20.0, 0.0), true),
        Some(Direction::Next)
    );
    assert_eq!(swipe.phased(Changed, vec2(-100.0, 0.0), true), None);
    assert_eq!(swipe.phased(Ended, vec2(0.0, 0.0), true), None);
    assert_eq!(swipe.phased(Momentum, vec2(-70.0, 0.0), true), None);
    assert_eq!(
        swipe.phased(Began, vec2(-40.0, 0.0), true),
        Some(Direction::Next)
    );
    assert_eq!(swipe.phased(Momentum, vec2(60.0, 0.0), true), None);
    assert_eq!(swipe.phased(Began, vec2(2.0, 40.0), true), None);
    assert_eq!(swipe.phased(Changed, vec2(100.0, 0.0), true), None);
}

#[test]
fn horizontal_trackpad_samples_accumulate_and_switch_only_once_per_gesture() {
    let mut swipe = TrackpadSwipe::default();
    assert_eq!(swipe.update(vec2(12.0, 0.0), 1.0, true), None);
    assert_eq!(swipe.update(vec2(12.0, 1.0), 1.03, true), None);
    assert_eq!(
        swipe.update(vec2(15.0, 0.0), 1.06, true),
        Some(Direction::Previous)
    );
    assert_eq!(swipe.update(vec2(100.0, 0.0), 1.09, true), None);
    assert_eq!(
        swipe.update(vec2(-40.0, 0.0), 1.6, true),
        Some(Direction::Next)
    );
}

#[test]
fn vertical_or_outside_scroll_cannot_change_widgets() {
    let mut swipe = TrackpadSwipe::default();
    assert_eq!(swipe.update(vec2(12.0, 60.0), 0.0, true), None);
    assert_eq!(swipe.update(vec2(100.0, 0.0), 0.1, false), None);
    assert_eq!(swipe.update(vec2(5.0, 0.0), 0.2, true), None);
}

#[test]
fn opposite_swipes_can_switch_back_even_while_scroll_events_continue() {
    let mut swipe = TrackpadSwipe::default();
    assert_eq!(
        swipe.update(vec2(40.0, 0.0), 1.0, true),
        Some(Direction::Previous)
    );
    assert_eq!(swipe.update(vec2(8.0, 0.0), 1.04, true), None);
    assert_eq!(swipe.update(vec2(-15.0, 0.0), 1.08, true), None);
    assert_eq!(
        swipe.update(vec2(-25.0, 0.0), 1.12, true),
        Some(Direction::Next)
    );
    assert_eq!(swipe.update(vec2(-50.0, 0.0), 1.16, true), None);
    assert_eq!(
        swipe.update(vec2(40.0, 0.0), 1.2, true),
        Some(Direction::Previous)
    );
}
