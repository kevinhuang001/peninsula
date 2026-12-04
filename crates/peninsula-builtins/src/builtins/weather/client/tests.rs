use super::{forecast_url, parse_cities, parse_ip_location};
use crate::builtins::weather::model::Location;

#[test]
fn ip_location_is_parsed_and_requires_a_success_flag() {
    let body = r#"{
        "success": true,
        "city": "香港",
        "region": "香港",
        "country": "Hong Kong",
        "latitude": 22.2783,
        "longitude": 114.1747
    }"#;
    let location = parse_ip_location(body).unwrap();
    assert_eq!(location.name, "香港");
    assert_eq!(location.country, "Hong Kong");
    assert!((location.latitude - 22.2783).abs() < 0.0001);
    assert!(parse_ip_location(r#"{"success": false}"#).is_err());
}

#[test]
fn geocoding_results_are_parsed_and_incomplete_entries_are_skipped() {
    let body = r#"{
        "results": [
            {"name": "上海", "admin1": "上海市", "country": "中国", "latitude": 31.22, "longitude": 121.46},
            {"name": "", "latitude": 0.0, "longitude": 0.0},
            {"name": "Invalid", "latitude": 200.0, "longitude": 0.0}
        ]
    }"#;
    let cities = parse_cities(body).unwrap();
    assert_eq!(cities.len(), 1);
    assert_eq!(cities[0].name, "上海");
    assert_eq!(cities[0].detail(), "上海市, 中国");
    assert!(parse_cities("{}").unwrap().is_empty());
}

#[test]
fn forecast_url_requests_every_field_the_weather_views_need() {
    let location = Location {
        name: "上海".into(),
        latitude: 31.22,
        longitude: 121.46,
        ..Location::default()
    };
    let url = forecast_url(&location);
    let url = url::Url::parse(&url).unwrap();
    let hourly = url
        .query_pairs()
        .find(|(key, _)| key == "hourly")
        .unwrap()
        .1;
    assert!(hourly.split(',').any(|field| field == "is_day"));
    for field in [
        "apparent_temperature",
        "sunrise",
        "sunset",
        "uv_index_max",
        "wind_gusts_10m",
        "precipitation_probability_max",
        "forecast_days=7",
    ] {
        assert!(url.as_str().contains(field), "missing {field}");
    }
}
