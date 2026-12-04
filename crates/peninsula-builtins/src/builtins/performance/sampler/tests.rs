use crate::builtins::format::format_speed;

#[test]
fn speed_uses_readable_si_units() {
    assert_eq!(format_speed(800.0), "800 B/s");
    assert_eq!(format_speed(1_500.0), "2 KB/s");
    assert_eq!(format_speed(1_260_000.0), "1.3 MB/s");
}

#[test]
fn speed_does_not_display_negative_rates() {
    assert_eq!(format_speed(-1.0), "0 B/s");
}
