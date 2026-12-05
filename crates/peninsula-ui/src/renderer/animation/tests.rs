use super::*;

fn clock(pass: u64, time: f64) -> Clock {
    Clock { pass, time }
}

#[test]
fn reverse_timeline_holds_during_delay_and_gap_then_stops() {
    let timing = Timing {
        duration: 1.0,
        delay: 0.25,
        gap: 0.25,
        repeat: Repeat::Reverse(Some(2)),
    };
    let delayed = timing.sample(0.125);
    assert_eq!((delayed.at, delayed.wake), (0.0, Some(0.125)));
    assert_eq!(timing.sample(0.75).at, 0.5);
    let gap = timing.sample(1.375);
    assert_eq!((gap.at, gap.wake), (1.0, Some(0.125)));
    let reverse = timing.sample(1.75);
    assert_eq!((reverse.at, reverse.backward), (0.75, true));
    let finished = timing.sample(2.5);
    assert_eq!((finished.at, finished.wake), (0.0, None));
}

#[test]
fn state_pauses_on_hidden_passes_and_resumes_from_the_same_position() {
    let mut state = State::default();
    let trigger = |current: &str| Trigger::State {
        current: current.into(),
        active: "playing".into(),
        paused: Some("paused".into()),
    };
    for (pass, time, current, elapsed) in [
        (1, 2.0, "playing", 0.0),
        (2, 2.25, "playing", 0.25),
        (8, 84.0, "playing", 0.25),
        (9, 84.25, "paused", 0.5),
        (10, 89.0, "paused", 0.5),
        (11, 92.0, "playing", 0.5),
        (12, 92.25, "playing", 0.75),
        (13, 92.5, "stopped", 0.0),
    ] {
        state.step(clock(pass, time), &trigger(current), Playback::Running);
        assert_eq!(state.elapsed, elapsed, "{current} at pass {pass}");
    }
}

#[test]
fn on_change_plays_from_the_start_without_animating_the_initial_value() {
    let mut state = State::default();
    let first = Trigger::OnChange("downloading".into());
    let next = Trigger::OnChange("complete".into());
    assert_eq!(
        state.step(clock(1, 0.0), &first, Playback::Running).1,
        Playback::Stopped
    );
    assert_eq!(
        state.step(clock(2, 0.5), &next, Playback::Running).1,
        Playback::Running
    );
    assert_eq!(state.elapsed, 0.0);
    state.step(clock(3, 0.75), &next, Playback::Running);
    assert_eq!(state.elapsed, 0.25);
    state.step(clock(4, 1.0), &first, Playback::Running);
    assert_eq!(state.elapsed, 0.0);
}

#[test]
fn progress_retargets_from_the_current_interpolated_value() {
    let mut state = State::default();
    let spec = |value| ValueTransition {
        property: MotionProperty::Progress,
        value,
        duration_ms: 1000,
        easing: Easing::Linear,
    };
    assert_eq!(
        state.transition(spec(0.25), 0.0, Playback::Running),
        (0.25, false)
    );
    assert_eq!(
        state.transition(spec(0.75), 0.0, Playback::Running),
        (0.25, true)
    );
    assert_eq!(
        state.transition(spec(1.0), 0.5, Playback::Running),
        (0.5, true)
    );
    assert_eq!(
        state.transition(spec(1.0), 0.5, Playback::Running),
        (0.75, true)
    );
    assert_eq!(
        state.transition(spec(1.0), 1.0, Playback::Running),
        (1.0, false)
    );
}

#[test]
fn keyframes_allow_unsorted_times_and_per_segment_easing() {
    let frames = [
        Keyframe {
            at_ms: 100,
            value: 10.0,
            easing: None,
        },
        Keyframe {
            at_ms: 0,
            value: 0.0,
            easing: Some(Easing::EaseIn),
        },
    ];
    assert_eq!(
        keyframes(&frames, 50.0, Easing::Linear),
        Some((0.0, 10.0, 0.25))
    );
    assert!((ease(Easing::CubicBezier([0.5, 0.5, 0.75, 0.75]), 0.6) - 0.6).abs() < 0.001);
}
