use super::{QuietHours, QuietPeriod, MAX_QUIET_PERIODS};
use time::Weekday;

fn period(days: u8, start: u16, end: u16) -> QuietPeriod {
    QuietPeriod {
        enabled: true,
        days,
        start_minute: start,
        end_minute: end,
    }
}

#[test]
fn multiple_periods_match_independently_across_weekdays() {
    let mut quiet = QuietHours::default();
    quiet.add_period(period(0b0001_1111, 22 * 60, 7 * 60));
    quiet.add_period(period(0b0010_0000, 12 * 60, 14 * 60));
    assert!(quiet.is_active_at(Weekday::Monday, 23 * 60));
    assert!(quiet.is_active_at(Weekday::Saturday, 13 * 60));
    assert!(!quiet.is_active_at(Weekday::Saturday, 15 * 60));
    assert!(!quiet.is_active_at(Weekday::Sunday, 13 * 60));
}

#[test]
fn schedule_add_edit_remove_and_capacity_are_bounded() {
    let mut quiet = QuietHours::default();
    for _ in 0..MAX_QUIET_PERIODS {
        assert!(quiet.add_period(QuietPeriod::default()));
    }
    assert!(!quiet.add_period(QuietPeriod::default()));
    assert!(quiet.update_period(1, period(0x7f, 480, 1020)));
    assert_eq!(quiet.period(1).unwrap().start_minute, 480);
    assert!(quiet.remove_period(1));
    assert_eq!(quiet.periods().len(), MAX_QUIET_PERIODS - 1);
    assert!(!quiet.remove_period(MAX_QUIET_PERIODS));
}

#[test]
fn period_days_and_times_are_clamped_to_valid_values() {
    let mut quiet = QuietHours::default();
    quiet.add_period(period(0xff, 2000, 2001));
    let period = quiet.period(0).unwrap();
    assert_eq!(period.days, 0x7f);
    assert_eq!(period.start_minute, 1439);
    assert_eq!(period.end_minute, 1439);
}

#[test]
fn manual_mode_and_scheduled_bypass_are_separate() {
    let mut quiet = QuietHours::default();
    let mut bypassed = false;
    quiet.toggle_manual(false, &mut bypassed);
    assert!(quiet.manual_enabled);
    quiet.toggle_manual(true, &mut bypassed);
    assert!(!quiet.manual_enabled);
    assert!(bypassed);
    quiet.toggle_manual(true, &mut bypassed);
    assert!(quiet.manual_enabled);
}
