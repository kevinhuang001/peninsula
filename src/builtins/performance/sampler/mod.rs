mod icons;
mod metrics;
mod network;
mod platform;

#[cfg(test)]
pub(super) use metrics::ApplicationSnapshot;
pub use metrics::{MetricsSampler, Snapshot};

/// Driver queries share the owning extension's stop/join lifecycle.
pub(super) fn start_gpu(
    tasks: &crate::sdk::tasks::TaskScope,
    interval: std::time::Duration,
) -> std::io::Result<crate::core::worker::Worker<Option<f32>>> {
    crate::core::worker::Worker::spawn_scoped_latest(
        tasks,
        "gpu",
        interval,
        platform::gpu_utilization,
    )
}

#[cfg(test)]
mod tests;
