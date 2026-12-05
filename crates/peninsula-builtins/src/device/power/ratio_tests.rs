use super::ratio_to_percent;
#[test]
fn converts_valid_battery_ratios_to_percent() {
    assert_eq!(ratio_to_percent(0.584), Some(58));
    assert_eq!(ratio_to_percent(1.0), Some(100));
}
#[test]
fn rejects_unavailable_or_invalid_battery_ratios() {
    assert_eq!(ratio_to_percent(-0.1), None);
    assert_eq!(ratio_to_percent(1.1), None);
    assert_eq!(ratio_to_percent(f32::NAN), None);
}
