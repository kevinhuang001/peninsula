use super::{derive, Severity};
use crate::builtins::weather::model::{
    CurrentWeather, DailyForecast, HourlyForecast, Location, Snapshot,
};

fn snapshot() -> Snapshot {
    Snapshot {
        location: Location {
            name: "上海".into(),
            ..Location::default()
        },
        timezone: "Asia/Shanghai".into(),
        utc_offset: None,
        updated_at: "2026-11-17T17:45".into(),
        current: CurrentWeather {
            weather_code: 3,
            visibility: 10_000.0,
            wind_gusts: 10.0,
            ..CurrentWeather::default()
        },
        daily: vec![DailyForecast {
            date: "2026-11-17".into(),
            high: 20.0,
            low: 10.0,
            sunrise: "06:18".into(),
            sunset: "16:57".into(),
            uv_max: 2.0,
            ..DailyForecast::default()
        }],
        hourly: (0..24)
            .map(|hour| HourlyForecast {
                time: format!("2026-11-17T{:02}:00", hour.min(23)),
                temperature: Some(15.0),
                rainfall: 0.0,
                wind_gusts: 10.0,
                visibility: 10_000.0,
                weather_code: Some(3),
                ..HourlyForecast::default()
            })
            .collect(),
    }
}

#[test]
fn calm_weather_produces_no_alerts() {
    assert!(derive(&snapshot()).is_empty());
}

#[test]
fn heavy_rain_and_wind_upgrade_to_urgent_alerts() {
    let mut snapshot = snapshot();
    for hour in &mut snapshot.hourly {
        hour.rainfall = 9.0;
        hour.wind_gusts = 80.0;
    }
    let alerts = derive(&snapshot);
    let rain = alerts.iter().find(|alert| alert.kind == "rain").unwrap();
    assert_eq!(rain.severity, Severity::Orange);
    assert!(rain.title.contains("暴雨风险"));
    assert!(rain.body.contains("上海"));
    let wind = alerts.iter().find(|alert| alert.kind == "wind").unwrap();
    assert_eq!(wind.severity, Severity::Orange);
    assert_eq!(alerts[0].severity, Severity::Orange);
}

#[test]
fn cold_temperatures_alone_do_not_generate_risk_notices() {
    let mut snapshot = snapshot();
    snapshot.current.temperature = -20.0;
    snapshot.current.apparent_temperature = -26.0;
    snapshot.daily[0].high = -19.0;
    snapshot.daily[0].low = -32.0;
    assert!(derive(&snapshot).is_empty());
}

#[test]
fn heat_fog_and_uv_thresholds_become_notices() {
    let mut snapshot = snapshot();
    snapshot.daily[0].high = 41.0;
    snapshot.daily[0].uv_max = 9.0;
    snapshot.current.visibility = 450.0;
    for hour in &mut snapshot.hourly {
        hour.visibility = 450.0;
    }
    let alerts = derive(&snapshot);
    assert_eq!(
        alerts
            .iter()
            .find(|alert| alert.kind == "heat")
            .unwrap()
            .severity,
        Severity::Red
    );
    assert_eq!(
        alerts
            .iter()
            .find(|alert| alert.kind == "fog")
            .unwrap()
            .severity,
        Severity::Orange
    );
    assert_eq!(
        alerts
            .iter()
            .find(|alert| alert.kind == "uv")
            .unwrap()
            .severity,
        Severity::Yellow
    );
}
