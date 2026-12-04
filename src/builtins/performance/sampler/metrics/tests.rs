use super::is_loopback;

#[test]
fn excludes_loopback_from_network_totals() {
    assert!(is_loopback("lo0"));
    assert!(is_loopback("lo"));
    assert!(!is_loopback("en0"));
}

#[test]
fn live_sampler_returns_bounded_metrics_without_panicking() {
    let snapshot = super::MetricsSampler::default().sample(true);
    assert!((0.0..=100.0).contains(&snapshot.cpu_percent));
    assert!(snapshot
        .gpu_percent
        .is_none_or(|value| (0.0..=100.0).contains(&value)));
    assert!(snapshot.download_bytes_per_second.is_finite());
    assert!(snapshot.upload_bytes_per_second.is_finite());
}
