use super::rate;

#[test]
fn calculates_bytes_per_second_from_counter_delta() {
    assert_eq!(rate(100, 600, 2.0), 250.0);
}

#[test]
fn handles_counter_reset_and_invalid_elapsed_time() {
    assert_eq!(rate(600, 10, 1.0), 0.0);
    assert_eq!(rate(10, 20, 0.0), 0.0);
}
