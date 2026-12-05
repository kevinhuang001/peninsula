use super::{
    alerts::{evaluate_alert, evaluate_metric_alert},
    inputs::{resolve_input_secret_refs, validate_required_inputs},
    request::{run_request, FetchError, FetchResult, RequestTask},
    schema, timestamp_ms, DataSourceManager, ManagedSource, PendingAlert, SavedState, SourceConfig,
};
use peninsula_sdk::{
    execution::tasks::{CancellationToken, TaskScope},
    security::secrets::SecretStore,
};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

const MAX_CONCURRENT_REQUESTS: usize = 4;

#[derive(Clone)]
pub(super) struct InFlightRequest {
    pub(super) request_id: u64,
    pub(super) cancellation: CancellationToken,
}

struct FinishedRequest {
    source_id: String,
    request_id: u64,
    generation: u64,
    result: Result<FetchResult, FetchError>,
}

pub(super) struct RequestQueue {
    sender: mpsc::Sender<FinishedRequest>,
    receiver: mpsc::Receiver<FinishedRequest>,
    active: usize,
    next_request_id: u64,
    tasks: TaskScope,
}

impl RequestQueue {
    pub(super) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            sender,
            receiver,
            active: 0,
            next_request_id: 0,
            tasks: TaskScope::default(),
        }
    }

    fn available(&self) -> usize {
        MAX_CONCURRENT_REQUESTS.saturating_sub(self.active)
    }

    fn take_finished(&mut self) -> Option<FinishedRequest> {
        let finished = self.receiver.try_recv().ok()?;
        self.active = self.active.saturating_sub(1);
        Some(finished)
    }

    fn spawn(
        &mut self,
        id: &str,
        generation: u64,
        task: RequestTask,
        wake: impl FnOnce() + Send + 'static,
    ) -> Result<InFlightRequest, String> {
        let sender = self.sender.clone();
        let source_id = id.to_owned();
        let request_id = self.next_request_id;
        let cancellation = task.cancellation.clone();
        self.tasks
            .spawn(format!("datasource-{id}"), move |_| {
                let result = run_request(task);
                let _ = sender.send(FinishedRequest {
                    source_id,
                    request_id,
                    generation,
                    result,
                });
                wake();
            })
            .map_err(|error| error.to_string())?;
        self.active += 1;
        self.next_request_id = self.next_request_id.wrapping_add(1);
        Ok(InFlightRequest {
            request_id,
            cancellation,
        })
    }
}

impl ManagedSource {
    fn refresh_scheduled(&self) -> bool {
        self.in_flight.is_none()
            && (self.manual_refresh
                || (self.config.enabled && (self.capsule || self.active_alerts)))
    }
}

impl DataSourceManager {
    pub fn next_wake(&self) -> Option<Instant> {
        if self.requests.available() == 0 {
            return None;
        }
        self.sources
            .values()
            .filter(|source| source.refresh_scheduled())
            .map(|source| source.next_refresh)
            .min()
    }

    pub fn poll(
        &mut self,
        now: Instant,
        store: &SecretStore,
        wake: impl Fn() + Clone + Send + 'static,
    ) -> Vec<PendingAlert> {
        let mut notifications = Vec::new();
        let mut changed = false;
        while let Some(finished) = self.requests.take_finished() {
            let Some(source) = self.sources.get_mut(&finished.source_id) else {
                continue;
            };
            // A deleted source can be reimported under the same ID and generation.
            if !source
                .in_flight
                .as_ref()
                .is_some_and(|request| request.request_id == finished.request_id)
            {
                continue;
            }
            source.in_flight = None;
            if source.generation != finished.generation {
                continue;
            }
            source.last_request = Some(now);
            source.force_refresh = false;
            source.manual_refresh = false;
            match finished.result {
                Ok(result) => record_values(source, result, now, &mut notifications),
                Err(error) => record_failure(source, error, now),
            }
            changed = true;
        }
        if changed {
            let _ = self.save_state();
        }

        let due: Vec<String> = self
            .sources
            .iter()
            .filter(|(_, source)| source.refresh_scheduled() && source.next_refresh <= now)
            .map(|(id, _)| id.clone())
            .take(self.requests.available())
            .collect();
        for id in due {
            if let Err(error) = self.start_request(&id, store.clone(), wake.clone(), now) {
                if let Some(source) = self.sources.get_mut(&id) {
                    source.state.last_error = Some(error);
                    source.state.http_status = None;
                    source.force_refresh = false;
                    source.manual_refresh = false;
                    let retry_wait = source
                        .state
                        .retry_at_ms
                        .map_or(0, |retry_at| retry_at.saturating_sub(timestamp_ms()));
                    if retry_wait == 0 {
                        let delay = schema::MIN_REFRESH;
                        source.state.retry_at_ms =
                            Some(timestamp_ms().saturating_add(delay.as_millis() as u64));
                        source.next_refresh = now + delay;
                    } else {
                        source.next_refresh = now + Duration::from_millis(retry_wait);
                    }
                }
                let _ = self.save_state();
            }
        }
        notifications
    }

    fn start_request(
        &mut self,
        id: &str,
        store: SecretStore,
        wake: impl FnOnce() + Send + 'static,
        now: Instant,
    ) -> Result<(), String> {
        let now_ms = timestamp_ms();
        let (task, generation, previous_last_request, previous_last_request_ms, previous_retry_at) = {
            let source = self.sources.get_mut(id).ok_or("数据源不存在")?;
            if !source.config.enabled && !source.manual_refresh {
                return Err("数据源已停用".into());
            }
            // Explicit parameter edits/refresh skip the local 30 s floor. A scheduled retry
            // already has its own backoff (which may be shorter than 30 s), so let it run
            // too instead of overwriting the real failure with a misleading rate-limit error.
            let is_retry = source.state.retry_at_ms.is_some();
            if !source.force_refresh && !source.manual_refresh && !is_retry {
                if source
                    .last_request
                    .is_some_and(|last| last.elapsed() < schema::MIN_REFRESH)
                {
                    source.next_refresh = now + schema::MIN_REFRESH;
                    source.force_refresh = false;
                    return Err("请求频率受限，至少间隔 30 秒".into());
                }
                if let Some(last) = source.state.last_request_ms {
                    let wait_ms = minimum_request_wait_ms(last, now_ms);
                    if wait_ms > 0 {
                        source.next_refresh = now + Duration::from_millis(wait_ms);
                        source.force_refresh = false;
                        return Err("请求频率受限，至少间隔 30 秒".into());
                    }
                }
            }
            if let Some(retry_at) = source.state.retry_at_ms {
                let wait_ms = retry_at.saturating_sub(now_ms);
                if wait_ms > 0 {
                    source.next_refresh = now + Duration::from_millis(wait_ms);
                    source.force_refresh = false;
                    return Err("失败重试等待时间尚未结束".into());
                }
            }
            if source.config.origin != source.definition.origin()? {
                return Err("请求目标没有获得授权".into());
            }
            let mut inputs = source.config.inputs.clone();
            resolve_input_secret_refs(&mut inputs, &store)?;
            validate_required_inputs(&source.definition, &inputs)?;
            let active_metrics = if source.manual_refresh && source.definition.is_multi() {
                source.definition.values.keys().cloned().collect()
            } else {
                source
                    .metric_switches
                    .iter()
                    .filter(|(_, control)| control.capsule || control.alerts)
                    .map(|(id, _)| id.clone())
                    .collect()
            };
            let task = RequestTask {
                definition: source.definition.clone(),
                active_metrics,
                inputs,
                origin: source.config.origin.clone(),
                allow_private_network: source.config.allow_private_network,
                cancellation: CancellationToken::default(),
            };
            let previous_last_request = source.last_request;
            let previous_last_request_ms = source.state.last_request_ms;
            let previous_retry_at = source.state.retry_at_ms;
            source.last_request = Some(now);
            source.state.last_request_ms = Some(now_ms);
            source.state.retry_at_ms = None;
            source.force_refresh = false;
            (
                task,
                source.generation,
                previous_last_request,
                previous_last_request_ms,
                previous_retry_at,
            )
        };
        let result = self
            .save_state()
            .and_then(|()| self.requests.spawn(id, generation, task, wake));
        let source = self
            .sources
            .get_mut(id)
            .expect("source remains registered during submission");
        match result {
            Ok(request) => {
                source.in_flight = Some(request);
                Ok(())
            }
            Err(error) => {
                source.last_request = previous_last_request;
                source.state.last_request_ms = previous_last_request_ms;
                source.state.retry_at_ms = previous_retry_at;
                Err(error)
            }
        }
    }
}

impl Drop for DataSourceManager {
    fn drop(&mut self) {
        for source in self.sources.values() {
            source.cancel_request();
        }
        self.requests.tasks.shutdown();
    }
}

fn record_values(
    source: &mut ManagedSource,
    result: FetchResult,
    now: Instant,
    notifications: &mut Vec<PendingAlert>,
) {
    let updated_metrics: Vec<String> = result.metrics.keys().cloned().collect();
    let failed_metrics = result.errors;
    for (metric_id, metric) in result.metrics {
        if source.definition.is_multi() {
            let state = source.state.metrics.entry(metric_id).or_default();
            if let Some(previous) = state.value {
                let difference = metric.value - previous;
                if difference.is_finite() {
                    state.pending_delta += difference;
                }
            }
            state.previous = state.value;
            state.value = Some(metric.value);
            state.formatted = Some(metric.formatted);
            state.last_error = None;
        } else {
            source.state.value = Some(metric.value);
            source.state.formatted = Some(metric.formatted);
        }
    }
    for (metric_id, error) in &failed_metrics {
        source
            .state
            .metrics
            .entry(metric_id.clone())
            .or_default()
            .last_error = Some(error.clone());
    }
    source.state.updated_ms = Some(timestamp_ms());
    source.state.last_error = if failed_metrics.is_empty() {
        None
    } else {
        Some(format!("{} 个指标更新失败", failed_metrics.len()))
    };
    source.state.http_status = Some(result.status);
    source.state.retry_at_ms = None;
    source.retry_count = 0;
    source.next_refresh = now + configured_interval(source);
    if source.active_alerts {
        let at = timestamp_ms();
        if source.definition.is_multi() {
            for metric_id in &updated_metrics {
                if let Some(alert) = evaluate_metric_alert(source, metric_id, at) {
                    notifications.push(alert);
                }
            }
        } else if let Some(alert) = evaluate_alert(source, at) {
            notifications.push(alert);
        }
    }
}

fn record_failure(source: &mut ManagedSource, error: FetchError, now: Instant) {
    for (metric_id, runtime) in &source.metric_switches {
        if runtime.capsule || runtime.alerts {
            source
                .state
                .metrics
                .entry(metric_id.clone())
                .or_default()
                .last_error = Some(error.message.clone());
        }
    }
    source.state.last_error = Some(error.message);
    source.state.http_status = error.status;
    source.retry_count = source.retry_count.saturating_add(1);
    if source.retry_count <= 3 {
        let delay = retry_delay(source.retry_count, error.retry_after);
        source.state.retry_at_ms = Some(timestamp_ms().saturating_add(delay.as_millis() as u64));
        source.next_refresh = now + delay;
    } else {
        source.retry_count = 0;
        source.state.retry_at_ms = None;
        source.next_refresh = now + configured_interval(source);
    }
}

fn configured_interval(source: &ManagedSource) -> Duration {
    Duration::from_millis(source.config.refresh_interval_ms)
}

fn minimum_request_wait_ms(last_request_ms: u64, now_ms: u64) -> u64 {
    (schema::MIN_REFRESH.as_millis() as u64).saturating_sub(now_ms.saturating_sub(last_request_ms))
}

pub(super) fn restored_next_refresh(
    now: Instant,
    config: &SourceConfig,
    state: &SavedState,
) -> Instant {
    let now_ms = timestamp_ms();
    let regular_wait = state.updated_ms.map_or(1_000, |last_success| {
        config
            .refresh_interval_ms
            .saturating_sub(now_ms.saturating_sub(last_success))
    });
    let rate_limit_wait = state
        .last_request_ms
        .map_or(0, |last| minimum_request_wait_ms(last, now_ms));
    let retry_wait = state
        .retry_at_ms
        .map_or(0, |retry_at| retry_at.saturating_sub(now_ms));
    now + Duration::from_millis(regular_wait.max(rate_limit_wait).max(retry_wait))
}

pub(super) fn retry_delay(retry_count: u8, retry_after: Option<Duration>) -> Duration {
    let exponent = u32::from(retry_count.saturating_sub(1).min(10));
    let backoff = Duration::from_secs(5_u64.saturating_mul(2_u64.pow(exponent)));
    retry_after
        .unwrap_or(backoff)
        .max(Duration::from_secs(1))
        .min(Duration::from_secs(3600))
}

#[cfg(test)]
mod tests;
