use super::*;
#[test]
fn spring_festival_overrides_the_lunar_day() {
    let locale = CalendarSettings::default();
    let d = NaiveDate::from_ymd_opt(2026, 2, 17).unwrap();
    assert_eq!(day_subtitle(d, &locale).as_deref(), Some("春节"));
    let weekday = NaiveDate::from_ymd_opt(2026, 2, 20).unwrap();
    assert_ne!(day_subtitle(weekday, &locale).as_deref(), Some("春节"));
}
#[test]
fn international_holidays_come_from_holidays_rs() {
    let locale = CalendarSettings {
        country: "US".into(),
        region: "US-NY".into(),
        show_lunar: false,
    };
    let d = NaiveDate::from_ymd_opt(2026, 7, 3).unwrap();
    assert!(!festivals(d, &locale).is_empty());
    assert_eq!(chinese_lunar_label(d).is_some(), true);
    assert_eq!(
        day_subtitle(NaiveDate::from_ymd_opt(2026, 7, 8).unwrap(), &locale),
        None
    );
}
