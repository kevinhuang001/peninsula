use super::*;
use crate::builtins::weather::model::{CurrentWeather, DailyForecast, HourlyForecast};

fn snapshot() -> Snapshot {
    Snapshot {
        location: Location {
            name: "上海".into(),
            admin: "上海市".into(),
            country: "中国".into(),
            latitude: 31.22,
            longitude: 121.46,
        },
        timezone: "Asia/Shanghai".into(),
        utc_offset: None,
        updated_at: "2026-11-17T17:45".into(),
        current: CurrentWeather {
            temperature: 14.9,
            apparent_temperature: 13.8,
            humidity: 71,
            precipitation_probability: 20,
            weather_code: 3,
            is_day: false,
            cloud_cover: 89,
            wind_speed: 6.8,
            wind_gusts: 14.8,
            wind_direction: 358,
            uv_index: 0.0,
            visibility: 22_320.0,
            ..CurrentWeather::default()
        },
        daily: vec![DailyForecast {
            date: "2026-11-17".into(),
            weather_code: 3,
            high: 18.2,
            low: 11.1,
            sunrise: "06:18".into(),
            sunset: "16:57".into(),
            uv_max: 2.4,
            ..DailyForecast::default()
        }],
        hourly: vec![HourlyForecast {
            time: "2026-11-17T18:00".into(),
            temperature: Some(14.6),
            weather_code: Some(2),
            is_day: Some(false),
            ..HourlyForecast::default()
        }],
    }
}

#[test]
fn refresh_button_tracks_pending_weather_requests() {
    let mut extension = WeatherExtension::for_test(Some(snapshot()), vec![], None);
    let describe = |extension: &WeatherExtension| serde_json::to_string(&extension.root()).unwrap();
    assert!(describe(&extension).contains("立即刷新"));
    let (sender, receiver) = mpsc::channel();
    extension.pending = Some(receiver);
    let pending = describe(&extension);
    assert!(pending.contains("刷新中…"));
    assert!(pending.contains("\"enabled\":false"));
    let now = Instant::now();
    assert!(extension
        .on_action(Action::Advance, now)
        .invalidated
        .is_empty());
    sender.send(Ok(snapshot())).unwrap();
    assert!(extension
        .on_contribution_update(
            &crate::sdk::HostContext::new(Default::default(), Default::default()).unscoped(),
            &ExtensionId::builtin(SERVICE_ID),
            now
        )
        .invalidated
        .contains(&ExtensionId::builtin(WIDGET_ID)));
    assert!(describe(&extension).contains("立即刷新"));
}

#[test]
fn descriptors_register_a_widget_a_capsule_item_and_an_alert_source() {
    let descriptors = descriptors();
    assert_eq!(descriptors.len(), 4);
    assert!(descriptors.iter().any(|descriptor| {
        descriptor.id.as_str() == WIDGET_ID && descriptor.kind == ContributionKind::Widget
    }));
    assert!(descriptors.iter().any(|descriptor| {
        descriptor.id.as_str() == CAPSULE_ID && descriptor.kind == ContributionKind::Capsule
    }));
    assert!(descriptors.iter().any(|descriptor| {
        descriptor.id.as_str() == ALERTS_ID && descriptor.kind == ContributionKind::Notification
    }));
    assert_eq!(lookup_shape(&descriptors, WIDGET_ID), Some(WIDGET_SIZE));
}

fn lookup_shape(descriptors: &[ContributionDescriptor], id: &str) -> Option<[f32; 2]> {
    descriptors
        .iter()
        .find(|descriptor| descriptor.id.as_str() == id)
        .map(|descriptor| descriptor.size_hint)
}

#[test]
fn capsule_view_uses_a_weather_icon_and_the_temperature_text() {
    let extension = WeatherExtension::for_test(Some(snapshot()), Vec::new(), None);
    let views = extension.capsule_views();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].id.as_str(), CAPSULE_ID);
    let Node::Capsule(capsule) = &views[0].content.kind else {
        panic!("weather capsule");
    };
    assert!(matches!(&capsule.leading.kind, Node::Image { asset } if asset == "meteo/overcast"));
    assert!(matches!(&capsule.content.kind, Node::Text { text, .. } if text == "15°"));
    assert!(views[0]
        .tooltip
        .as_deref()
        .is_some_and(|tooltip| tooltip.contains("体感 14°")));
}

#[test]
fn widget_contains_current_feels_like_sun_times_stats_and_seven_day_chart() {
    let extension = WeatherExtension::for_test(Some(snapshot()), Vec::new(), None);
    let view = extension
        .widget_view(&crate::contracts::ExtensionId::builtin(WIDGET_ID))
        .unwrap();
    let tree = serde_json::to_string(&view.root).unwrap();
    for visible in [
        "上海",
        "体感温度",
        "14°",
        "今日最高",
        "今日最低",
        "日出",
        "06:18",
        "日落",
        "16:57",
        "未来 5 小时",
        "LineChart",
        "18:00",
        "meteo/partly-cloudy-night",
        "RangeChart",
    ] {
        assert!(tree.contains(visible), "missing {visible}");
    }
    for removed in ["日照时长", "气压", "能见度"] {
        assert!(!tree.contains(removed), "unexpected {removed}");
    }
}

#[test]
fn risk_notices_only_repeat_when_the_forecast_worsens() {
    let mut extension = WeatherExtension::new(WeatherPreferences::default());
    let mut data = snapshot();
    let now = Instant::now();
    let mut output = ExtensionOutput::default();
    extension.apply_snapshot(data.clone(), now, &mut output);
    assert!(output.notifications.is_empty());
    data.current.wind_gusts = 90.0;
    extension.apply_snapshot(data.clone(), now, &mut output);
    assert_eq!(output.notifications.len(), 1);
    assert!(output.notifications[0].body.contains("Open-Meteo"));
    extension.apply_snapshot(data.clone(), now, &mut output);
    assert_eq!(output.notifications.len(), 1);
    data.current.wind_gusts = 130.0;
    extension.apply_snapshot(data, now, &mut output);
    assert_eq!(output.notifications.len(), 2);
    assert_ne!(output.notifications[0].id, output.notifications[1].id);
    assert_eq!(
        extension.capsule_views()[0].content.style.normal.foreground,
        Some(ColorSpec::Warning)
    );
}

#[test]
fn editing_refresh_minutes_reschedules_the_next_forecast() {
    let mut extension = WeatherExtension::new(WeatherPreferences::default());
    let fetched = Instant::now();
    extension.apply_snapshot(snapshot(), fetched, &mut ExtensionOutput::default());
    assert_eq!(extension.next_refresh, fetched + Duration::from_secs(600));
    let preferences = WeatherPreferences {
        refresh_minutes: 45,
        ..extension.preferences.clone()
    };
    extension.set_preferences(&preferences);
    assert_eq!(extension.next_refresh, fetched + Duration::from_secs(2700));
}

#[test]
fn weather_preferences_are_applied_without_coupling_the_host_to_weather_data() {
    let mut extension = WeatherExtension::new(WeatherPreferences::default());
    let mut preferences = WeatherPreferences::default();
    preferences.location = Some(crate::builtins::weather::preferences::WeatherLocation::new(
        "上海", 31.22, 121.46,
    ));
    preferences.auto_locate = false;
    extension.set_preferences(&preferences);
    assert_eq!(extension.preferences, preferences);
    let Node::Column(..) = extension.root().kind else {
        panic!("loading state should render as a column");
    };
}
