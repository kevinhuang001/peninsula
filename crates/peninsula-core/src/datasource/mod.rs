mod instances;

mod alerts;
mod contributions;
mod inputs;
mod presentation;
mod refresh;
mod request;
mod schema;
mod storage;

use self::{
    inputs::validate_runtime_input,
    presentation::validate_icon_data,
    refresh::{restored_next_refresh, InFlightRequest, RequestQueue},
    storage::read_json,
};
use peninsula_contracts::Notification;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub use contributions::{capsule_id, metric_capsule_id, metric_notification_id, notification_id};
pub use contributions::{ContributionStateSnapshot, DataSourceCatalog, CATALOG_OWNER};
pub use presentation::SourceSnapshot;
pub use schema::{
    parse_duration, AlertMode, AlertOperator, CapsuleTextLayout, Definition, HttpMethod, IconSpec,
    InputDefinition, InputType, ValueDefinition,
};

const DEFAULT_REFRESH_INTERVAL_MS: u64 = 5 * 60 * 1000;
const DEFAULT_MIN_ALERT_INTERVAL_MS: u64 = 60 * 60 * 1000;
const MAX_REFRESH_INTERVAL_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct SourceConfig {
    #[serde(default = "default_true")]
    enabled: bool,
    #[serde(default = "default_refresh_interval_ms")]
    refresh_interval_ms: u64,
    #[serde(default)]
    allow_private_network: bool,
    #[serde(default)]
    origin: String,
    #[serde(default)]
    inputs: BTreeMap<String, Value>,
}

fn default_true() -> bool {
    true
}
fn default_refresh_interval_ms() -> u64 {
    DEFAULT_REFRESH_INTERVAL_MS
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedState {
    #[serde(default)]
    value: Option<f64>,
    #[serde(default)]
    formatted: Option<String>,
    #[serde(default)]
    updated_ms: Option<u64>,
    #[serde(default)]
    last_request_ms: Option<u64>,
    #[serde(default)]
    retry_at_ms: Option<u64>,
    #[serde(default)]
    last_error: Option<String>,
    #[serde(default)]
    http_status: Option<u16>,
    #[serde(default)]
    last_alert_ms: Option<u64>,
    #[serde(default)]
    pending_alert: Option<PendingAlertMarker>,
    #[serde(default)]
    metrics: BTreeMap<String, MetricState>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MetricState {
    #[serde(default)]
    value: Option<f64>,
    #[serde(default)]
    previous: Option<f64>,
    #[serde(default)]
    formatted: Option<String>,
    #[serde(default)]
    pending_delta: f64,
    #[serde(default)]
    last_alert_ms: Option<u64>,
    #[serde(default)]
    pending_alert: Option<PendingAlertMarker>,
    #[serde(default)]
    last_error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct MetricSwitch {
    capsule: bool,
    alerts: bool,
    alert_interval_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PendingAlertMarker {
    notification_id: String,
    alerted_at_ms: u64,
}

struct ManagedSource {
    definition: Definition,
    config: SourceConfig,
    state: SavedState,
    capsule: bool,
    active_alerts: bool,
    alert_interval_ms: u64,
    metric_switches: BTreeMap<String, MetricSwitch>,
    next_refresh: Instant,
    last_request: Option<Instant>,
    in_flight: Option<InFlightRequest>,
    generation: u64,
    retry_count: u8,
    force_refresh: bool,
    /// A one-shot preview may read metrics while all contribution switches are off.
    manual_refresh: bool,
    icon_warning: Option<String>,
}

impl ManagedSource {
    fn cancel_request(&self) {
        if let Some(request) = &self.in_flight {
            if !request.cancellation.is_cancelled() {
                request.cancellation.cancel();
            }
        }
    }
}

pub struct DataSourceManager {
    root: PathBuf,
    sources: BTreeMap<String, ManagedSource>,
    requests: RequestQueue,
    catalog_revision: u64,
    definition_revision: u64,
    storage_read_error: Option<String>,
    storage_write_error: Option<String>,
    definition_errors: Vec<String>,
}

pub struct PendingAlert {
    pub notification: Notification,
    pub source_id: String,
    pub alerted_at_ms: u64,
}

impl DataSourceManager {
    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<(), String> {
        let source = self.source_mut(id)?;
        if source.config.enabled == enabled {
            return Ok(());
        }
        let previous = source.config.enabled;
        let previous_next_refresh = source.next_refresh;
        let previous_force_refresh = source.force_refresh;
        source.config.enabled = enabled;
        source.generation = source.generation.wrapping_add(1);
        if !enabled {
            source.force_refresh = false;
            source.cancel_request();
        }
        source.next_refresh = Instant::now();
        if let Err(error) = self.save_all() {
            if let Some(source) = self.sources.get_mut(id) {
                source.config.enabled = previous;
                source.next_refresh = previous_next_refresh;
                source.force_refresh = previous_force_refresh;
            }
            return Err(error);
        }
        Ok(())
    }

    pub fn set_refresh_interval(&mut self, id: &str, interval: Duration) -> Result<(), String> {
        let millis = interval
            .as_millis()
            .try_into()
            .map_err(|_| "刷新间隔无效")?;
        if !(schema::MIN_REFRESH.as_millis() as u64..=MAX_REFRESH_INTERVAL_MS).contains(&millis) {
            return Err("刷新间隔必须在 30 秒到 24 小时之间".into());
        }
        let source = self.source_mut(id)?;
        let previous = source.config.refresh_interval_ms;
        let previous_next_refresh = source.next_refresh;
        source.config.refresh_interval_ms = millis;
        if source.in_flight.is_none() {
            source.next_refresh = Instant::now() + interval;
        }
        if let Err(error) = self.save_all() {
            if let Some(source) = self.sources.get_mut(id) {
                source.config.refresh_interval_ms = previous;
                source.next_refresh = previous_next_refresh;
            }
            return Err(error);
        }
        Ok(())
    }

    pub fn refresh_now(&mut self, id: &str) -> Result<(), String> {
        let source = self.source_mut(id)?;
        if source.in_flight.is_some() {
            source.cancel_request();
            source.generation = source.generation.wrapping_add(1);
        }
        source.force_refresh = true;
        source.manual_refresh = true;
        source.state.retry_at_ms = None;
        source.retry_count = 0;
        // Drop the old failure text so the button visibly starts a new attempt instead of
        // leaving a stale "rate limited" message on screen while the request is running.
        source.state.last_error = None;
        source.state.http_status = None;
        source.next_refresh = Instant::now();
        Ok(())
    }

    pub fn set_input(&mut self, id: &str, key: &str, value: Value) -> Result<(), String> {
        let source = self.source_mut(id)?;
        let input = source
            .definition
            .inputs
            .get(key)
            .ok_or_else(|| "参数不存在".to_owned())?;
        validate_runtime_input(input, &value)?;
        let input_kind = input.kind;
        let previous_name = source_display_name(source);
        let old_metrics = source.state.metrics.clone();
        let old_value = source.state.value;
        let old_formatted = source.state.formatted.clone();
        let previous = source.config.inputs.insert(key.to_owned(), value);
        if source.definition.is_multi() {
            source.state.metrics.clear();
        } else {
            source.state.value = None;
            source.state.formatted = None;
        }
        let previous_next_refresh = source.next_refresh;
        let previous_force_refresh = source.force_refresh;
        let previous_retry_at = source.state.retry_at_ms;
        let previous_retry_count = source.retry_count;
        let previous_error = source.state.last_error.take();
        let previous_http_status = source.state.http_status.take();
        source.generation = source.generation.wrapping_add(1);
        source.cancel_request();
        // A user edit should refresh immediately and drop any backoff caused by the previous
        // value, such as the "required parameter is empty" preflight failure. Disabled sources
        // keep the new value and request once they are enabled again.
        source.force_refresh = source.config.enabled;
        source.state.retry_at_ms = None;
        source.retry_count = 0;
        // Text-based editors persist valid drafts as the user types. Debounce all
        // of them so partial numbers/durations do not trigger spurious requests.
        source.next_refresh = Instant::now()
            + if matches!(
                input_kind,
                InputType::String | InputType::Number | InputType::Integer | InputType::Duration
            ) {
                Duration::from_millis(350)
            } else {
                Duration::ZERO
            };
        let name_changed = source_display_name(source) != previous_name;
        if let Err(error) = self.save_all() {
            if let Some(source) = self.sources.get_mut(id) {
                if let Some(previous) = previous {
                    source.config.inputs.insert(key.to_owned(), previous);
                } else {
                    source.config.inputs.remove(key);
                }
                source.next_refresh = previous_next_refresh;
                source.force_refresh = previous_force_refresh;
                source.state.metrics = old_metrics;
                source.state.value = old_value;
                source.state.formatted = old_formatted;
                source.state.retry_at_ms = previous_retry_at;
                source.retry_count = previous_retry_count;
                source.state.last_error = previous_error;
                source.state.http_status = previous_http_status;
            }
            return Err(error);
        }
        if name_changed {
            self.catalog_revision = self.catalog_revision.wrapping_add(1);
        }
        Ok(())
    }

    fn source_mut(&mut self, id: &str) -> Result<&mut ManagedSource, String> {
        self.sources
            .get_mut(id)
            .ok_or_else(|| "数据源不存在".to_owned())
    }
}

fn source_display_name(source: &ManagedSource) -> String {
    source.definition.display_name(&source.config.inputs)
}

fn timestamp_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests;
