#[cfg(target_os = "macos")]
use super::parse_gpu_utilization;

#[test]
#[cfg(target_os = "macos")]
fn parses_macos_accelerator_statistics() {
    let sample =
        r#""PerformanceStatistics" = {"Device Utilization %"=24,"Renderer Utilization %"=21}"#;
    assert_eq!(parse_gpu_utilization(sample), Some(24.0));
}

#[test]
#[cfg(target_os = "macos")]
fn rejects_missing_or_out_of_range_gpu_values() {
    assert_eq!(parse_gpu_utilization("no accelerator"), None);
    assert_eq!(parse_gpu_utilization(r#""Device Utilization %"=140"#), None);
}

#[test]
fn parses_gpu_percentage_from_windows_driver_output() {
    assert_eq!(super::parse_percent("37\r\n"), Some(37.0));
    assert_eq!(super::parse_percent("N/A"), None);
    assert_eq!(super::parse_percent("101"), None);
}
