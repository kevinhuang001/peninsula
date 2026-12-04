use super::Spring;

#[test]
fn opening_spring_overshoots_gently_then_settles() {
    let mut spring = Spring::new(0.0);
    spring.target(1.0);
    let mut peak: f32 = 0.0;
    for _ in 0..120 {
        spring.step(1.0 / 60.0);
        peak = peak.max(spring.value);
    }
    assert!(peak > 1.0 && peak < 1.08, "peak={peak}");
    assert!(spring.settled());
}

#[test]
fn reversing_mid_transition_keeps_position_and_converges() {
    let mut spring = Spring::new(0.0);
    spring.target(1.0);
    for _ in 0..10 {
        spring.step(1.0 / 60.0);
    }
    let before = spring.value;
    spring.target(0.0);
    assert_eq!(spring.value, before);
    for _ in 0..120 {
        spring.step(1.0 / 60.0);
    }
    assert!(spring.settled());
    assert!(spring.value.abs() < 0.002);
}
