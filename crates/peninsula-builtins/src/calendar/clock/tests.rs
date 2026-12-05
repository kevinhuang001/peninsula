use super::*;
#[test]
fn analog_hands_follow_extension_time() {
    assert!(clock_angles(3, 0)[0].abs() < 0.00001);
    let svg = clock_svg(12, 30);
    assert!(svg.starts_with("inline:<svg"));
    assert_eq!(svg.matches("<path ").count(), 2);
}
