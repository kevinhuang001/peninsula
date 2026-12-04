use super::*;
#[test]
fn descriptor_has_independent_widget_capsule_and_notification_controls() {
    let d = CalendarExtension::default().descriptor();
    assert_eq!(d.contributions.len(), 4);
    assert!(d
        .contributions
        .iter()
        .any(|entry| entry.id.as_str() == "builtin.calendar/time"
            && entry.kind == ContributionKind::Capsule));
    assert_eq!(d.contributions[3].kind, ContributionKind::Notification);
    assert_eq!(d.contributions[3].settings.len(), 3);
    assert_eq!(d.settings.len(), 5);
    assert!(d.settings.iter().any(|field| field.key == "country"));
    assert!(d.settings.iter().any(|field| field.key == "region"));
}
#[test]
fn festival_reminder_fires_on_local_clock_the_day_before_and_deduplicates() {
    use chrono::TimeZone;
    let mut calendar = CalendarExtension::default();
    calendar
        .reminder_settings
        .insert("when".into(), SettingValue::Enum("前一天".into()));
    calendar
        .reminder_settings
        .insert("hour".into(), SettingValue::Integer(18));
    calendar
        .reminder_settings
        .insert("minute".into(), SettingValue::Integer(30));
    calendar.settings = CalendarSettings::default();
    // 2026-02-16 10:30 UTC is 18:30 in China, one day before 春节.
    let now = Utc
        .with_ymd_and_hms(2026, 2, 16, 10, 30, 0)
        .single()
        .unwrap();
    let alerts = calendar.check_due(now);
    assert!(alerts.iter().any(|alert| alert.title.contains("春节")));
    assert!(calendar.check_due(now).is_empty());
    assert!(calendar
        .check_due(now + chrono::Duration::minutes(1))
        .is_empty());
}

#[test]
fn mode_and_time_are_independent_of_calendar_navigation() {
    let mut calendar = CalendarExtension::default();
    calendar
        .reminder_settings
        .insert("when".into(), SettingValue::Enum("前一天".into()));
    calendar
        .reminder_settings
        .insert("hour".into(), SettingValue::Integer(18));
    calendar
        .reminder_settings
        .insert("minute".into(), SettingValue::Integer(30));
    calendar.on_action(Action::Custom("calendar:next".into()), Instant::now());
    assert!(calendar.remind_mode());
    assert_eq!(calendar.reminder_hour_minute(), (18, 30));
}
