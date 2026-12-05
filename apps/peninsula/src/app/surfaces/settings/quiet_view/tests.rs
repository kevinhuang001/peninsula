use super::period_label;
use crate::app::surfaces::settings::quiet_hours::QuietPeriod;

#[test]
fn period_summary_uses_capsule_weekday_and_time_labels() {
    assert_eq!(period_label(QuietPeriod::default()), "工作日  22:00–07:00");
    assert_eq!(
        period_label(QuietPeriod {
            days: 0b0110_0000,
            ..QuietPeriod::default()
        }),
        "周末  22:00–07:00"
    );
}
