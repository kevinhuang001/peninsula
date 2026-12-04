use super::{
    parse_snapshot, time_hm, uv_level, weather_description, weather_icon, wind_direction,
    wind_level, HourlyForecast, Location, Snapshot,
};
use time::{Date, Month, UtcOffset};

fn location() -> Location {
    Location {
        name: "上海".into(),
        admin: "上海市".into(),
        country: "中国".into(),
        latitude: 31.22,
        longitude: 121.46,
    }
}

#[test]
fn forecast_json_is_parsed_into_rich_current_daily_and_hourly_data() {
    let json = r#"{
        "timezone": "Asia/Shanghai",
        "current": {
            "time": "2026-11-17T17:45",
            "temperature_2m": 14.9,
            "relative_humidity_2m": 71,
            "apparent_temperature": 13.8,
            "is_day": 0,
            "precipitation": 0.0,
            "weather_code": 3,
            "cloud_cover": 89,
            "wind_speed_10m": 6.8,
            "wind_direction_10m": 358,
            "wind_gusts_10m": 14.8,
            "uv_index": 0.0,
            "visibility": 22320.0
        },
        "daily": {
            "time": ["2026-11-17", "2026-11-18"],
            "weather_code": [3, 61],
            "temperature_2m_max": [18.2, 16.5],
            "temperature_2m_min": [11.1, 10.2],
            "apparent_temperature_max": [17.4, 15.5],
            "apparent_temperature_min": [10.0, 9.1],
            "sunrise": ["2026-11-17T06:18", "2026-11-18T06:19"],
            "sunset": ["2026-11-17T16:57", "2026-11-18T16:56"],
            "uv_index_max": [2.4, 3.0],
            "precipitation_sum": [0.0, 4.2],
            "precipitation_probability_max": [10, 75],
            "wind_speed_10m_max": [14.0, 22.0],
            "wind_gusts_10m_max": [26.0, 38.0],
            "wind_direction_10m_dominant": [350, 20],
            "snowfall_sum": [0.0, 0.0]
        },
        "hourly": {
            "time": ["2026-11-17T17:00", "2026-11-17T18:00", "2026-11-17T19:00"],
            "temperature_2m": [15.1, 14.6, null],
            "apparent_temperature": [14.0, 13.5, 13.1],
            "precipitation_probability": [10, 20, 30],
            "precipitation": [0.0, 0.1, 0.2],
            "weather_code": [3, 2, null],
            "is_day": [0, 0, 0],
            "wind_speed_10m": [7.0, 7.5, 8.0],
            "wind_gusts_10m": [15.0, 16.0, 17.0],
            "uv_index": [0.0, 0.0, 0.0],
            "visibility": [22000.0, 21000.0, 18000.0]
        }
    }"#;
    let snapshot = parse_snapshot(json, location()).unwrap();
    assert_eq!(snapshot.location.name, "上海");
    assert_eq!(snapshot.location.label(), "上海 · 上海市");
    assert_eq!(snapshot.timezone, "Asia/Shanghai");
    assert_eq!(snapshot.updated_hm(), "17:45");
    assert_eq!(snapshot.current.temperature, 14.9);
    assert_eq!(snapshot.current.apparent_temperature, 13.8);
    assert_eq!(snapshot.current.precipitation_probability, 20);
    assert_eq!(snapshot.current.humidity, 71);
    assert!(!snapshot.current.is_day);
    assert_eq!(snapshot.icon(), "meteo/overcast");
    assert_eq!(snapshot.daily[0].high, 18.2);
    assert_eq!(snapshot.daily[0].sunrise, "06:18");
    assert_eq!(snapshot.daily[0].sunset, "16:57");
    assert_eq!(snapshot.day_labels(), ["今天", "明天"]);
    assert_eq!(snapshot.hourly_from_now(1)[0].temperature, Some(14.6));
    assert_eq!(
        snapshot.hourly_icon(&snapshot.hourly[1]),
        "meteo/partly-cloudy-night"
    );
    assert_eq!(snapshot.hourly[2].temperature, None);
    assert_eq!(
        snapshot.hourly_icon(&snapshot.hourly[2]),
        "meteo/not-available"
    );
}

#[test]
fn hourly_chart_uses_the_forecast_city_clock_and_crosses_midnight() {
    let snapshot = Snapshot {
        updated_at: "2026-11-17T21:45".into(),
        utc_offset: Some(UtcOffset::from_hms(8, 0, 0).unwrap()),
        hourly: [
            "2026-11-17T22:00",
            "2026-11-17T23:00",
            "2026-11-18T00:00",
            "2026-11-18T01:00",
            "2026-11-18T02:00",
            "2026-11-18T03:00",
            "2026-11-18T04:00",
        ]
        .into_iter()
        .map(|time| HourlyForecast {
            time: time.into(),
            ..Default::default()
        })
        .collect(),
        ..Default::default()
    };
    let now = Date::from_calendar_date(2026, Month::November, 17)
        .unwrap()
        .with_hms(14, 0, 0)
        .unwrap()
        .assume_utc();
    let labels: Vec<_> = snapshot
        .upcoming_hours(now, 5)
        .iter()
        .map(|hour| time_hm(&hour.time))
        .collect();
    assert_eq!(labels, ["23:00", "00:00", "01:00", "02:00", "03:00"]);
}

#[test]
fn weather_codes_have_chinese_descriptions_and_day_night_icons() {
    assert_eq!(weather_description(0), "晴");
    assert_eq!(weather_description(95), "雷暴");
    assert_eq!(weather_description(65), "大雨");
    assert_eq!(weather_icon(0, true), "meteo/clear-day");
    assert_eq!(weather_icon(0, false), "meteo/clear-night");
    assert_eq!(weather_icon(2, true), "meteo/partly-cloudy-day");
    assert_eq!(weather_icon(2, false), "meteo/partly-cloudy-night");
    assert_eq!(weather_icon(61, true), "meteo/rain");
    assert_eq!(weather_icon(75, true), "meteo/snow");
    assert_eq!(weather_icon(95, true), "meteo/thunderstorms");
}

#[test]
fn units_and_clock_labels_are_human_readable() {
    assert_eq!(time_hm("2026-11-17T06:18"), "06:18");
    assert_eq!(time_hm("06:18"), "06:18");
    assert_eq!(uv_level(0.0), "低");
    assert_eq!(uv_level(9.0), "很高");
    assert_eq!(wind_direction(0), "北");
    assert_eq!(wind_direction(135), "东南");
    assert_eq!(wind_direction(225), "西南");
    assert_eq!(wind_level(6.8), 2);
    assert_eq!(wind_level(70.0), 8);
}
