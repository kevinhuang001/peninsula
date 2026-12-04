use super::*;
#[test]
fn six_week_grid_starts_on_monday_and_never_bleeds_across_months() {
    let grid = month_dates(NaiveDate::from_ymd_opt(2026, 11, 22).unwrap());
    assert_eq!(grid.len(), 42);
    assert_eq!(grid.iter().flatten().count(), 30);
    assert_eq!(grid.iter().flatten().next().unwrap().day(), 1);
}
#[test]
fn visible_month_grid_fills_adjacent_dates_and_uses_only_needed_weeks() {
    let november = visible_grid_dates(NaiveDate::from_ymd_opt(2026, 11, 1).unwrap());
    assert_eq!(november.len(), 42);
    assert_eq!(november[0].0.day(), 26);
    assert!(!november[0].1);
    assert_eq!(
        november[6],
        (NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(), true)
    );
    assert_eq!(november.iter().filter(|(_, current)| *current).count(), 30);
    let february = visible_grid_dates(NaiveDate::from_ymd_opt(2027, 2, 1).unwrap());
    assert_eq!(february.len(), 28);
    assert!(february.iter().all(|(_, current)| *current));
}
#[test]
fn regions_select_dst_aware_timezones_without_changing_country() {
    let mut preferences = CalendarSettings {
        country: "US".into(),
        region: "US-CA".into(),
        show_lunar: false,
    };
    assert_eq!(preferences.timezone().name(), "America/Los_Angeles");
    preferences.country = "CN".into();
    assert_eq!(preferences.timezone().name(), "Asia/Shanghai");
}
