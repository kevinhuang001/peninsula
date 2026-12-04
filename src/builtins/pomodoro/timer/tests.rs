use super::{Phase, Pomodoro};
use std::time::{Duration, Instant};

#[test]
fn timer_starts_paused_with_focus_defaults() {
    let timer = Pomodoro::default();
    assert_eq!(timer.phase, Phase::Focus);
    assert_eq!(timer.remaining_at(Instant::now()), 25.0 * 60.0);
    assert!(!timer.running);
}

#[test]
fn countdown_uses_deadline_and_pause_captures_remaining_time() {
    let start = Instant::now();
    let mut timer = Pomodoro::default();
    timer.toggle_at(start);
    assert_eq!(
        timer.remaining_at(start + Duration::from_secs(12)),
        25.0 * 60.0 - 12.0
    );
    timer.toggle_at(start + Duration::from_secs(12));
    assert_eq!(
        timer.remaining_at(start + Duration::from_secs(30)),
        25.0 * 60.0 - 12.0
    );
    assert!(!timer.running);
}

#[test]
fn timer_deadline_switches_to_a_running_break_and_keeps_the_cycle() {
    let start = Instant::now();
    let mut timer = Pomodoro {
        remaining_seconds: 0.1,
        ..Pomodoro::default()
    };
    timer.toggle_at(start);
    assert!(!timer.update(start + Duration::from_millis(99)));
    assert!(timer.update(start + Duration::from_millis(101)));
    assert_eq!(timer.phase, Phase::Break);
    assert_eq!(
        timer.remaining_at(start + Duration::from_millis(101)),
        5.0 * 60.0
    );
    assert!(timer.running);
    assert!(timer.update(start + Duration::from_secs(5 * 60 + 102)));
    assert_eq!(timer.phase, Phase::Focus);
}

#[test]
fn reset_cancels_deadline_and_selecting_a_phase_resets_that_phase() {
    let start = Instant::now();
    let mut timer = Pomodoro::default();
    timer.toggle_at(start);
    timer.reset();
    assert!(!timer.update(start + Duration::from_secs(100)));
    timer.toggle_at(start + Duration::from_secs(100));
    timer.select_phase(Phase::Break);
    assert_eq!(timer.phase, Phase::Break);
    assert_eq!(timer.remaining_at(start), 5.0 * 60.0);
    assert!(!timer.running);
}

#[test]
fn configured_durations_apply_to_both_phases_and_reset_the_active_timer() {
    let mut timer = Pomodoro::default();
    timer.set_durations(50, 10);
    assert_eq!(timer.remaining_at(Instant::now()), 50.0 * 60.0);
    timer.select_phase(Phase::Break);
    assert_eq!(timer.remaining_at(Instant::now()), 10.0 * 60.0);
    assert!(!timer.set_durations(50, 10));
}
