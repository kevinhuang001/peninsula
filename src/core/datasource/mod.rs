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
    refresh::{restored_next_refresh, RequestQueue},
    storage::read_json,
};
use crate::extension::Notification;
use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub(crate) use contributions::{
    capsule_id, metric_capsule_id, metric_notification_id, notification_id,
};
pub use contributions::{DataSourceCatalog, CATALOG_OWNER};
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
    in_flight: bool,
    generation: u64,
    retry_count: u8,
    force_refresh: bool,
    /// A one-shot preview may read metrics while all contribution switches are off.
    manual_refresh: bool,
    cancellation: Option<crate::sdk::tasks::CancellationToken>,
    icon_warning: Option<String>,
}

pub struct DataSourceManager {
    root: PathBuf,
    sources: BTreeMap<String, ManagedSource>,
    requests: RequestQueue,
    registered_icons: HashMap<String, (u64, Option<String>)>,
    icon_textures: HashMap<String, egui::TextureHandle>,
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
    pub fn open(data_dir: &Path) -> Self {
        let root = data_dir.join("data-sources");
        let definitions_dir = root.join("definitions");
        let definitions_dir_error = fs::create_dir_all(&definitions_dir)
            .err()
            .map(|error| format!("无法准备定义目录：{error}"));
        let (configs, config_error): (BTreeMap<String, SourceConfig>, _) =
            read_json(&root.join("instances.json"));
        let (states, state_error): (BTreeMap<String, SavedState>, _) =
            read_json(&root.join("state.json"));
        let mut storage_read_error = config_error.or(state_error).or(definitions_dir_error);
        let mut definition_errors = Vec::new();
        let now = Instant::now();
        let mut sources = BTreeMap::new();
        if let Err(error) = fs::read_dir(&definitions_dir) {
            storage_read_error.get_or_insert_with(|| format!("无法列出定义目录：{error}"));
        }
        if let Ok(entries) = fs::read_dir(&definitions_dir) {
            for entry in entries.flatten() {
                if entry
                    .file_name()
                    .to_string_lossy()
                    .strip_suffix(".pds.json")
                    .is_none()
                {
                    continue;
                }
                let Ok(text) = fs::read_to_string(entry.path()) else {
                    definition_errors.push(format!("无法读取定义文件：{}", entry.path().display()));
                    continue;
                };
                let definition = match Definition::parse(&text) {
                    Ok(definition) => definition,
                    Err(error) => {
                        definition_errors
                            .push(format!("定义文件 {} 无效：{error}", entry.path().display()));
                        continue;
                    }
                };
                if entry.file_name().to_string_lossy() != format!("{}.pds.json", definition.id) {
                    definition_errors.push(format!(
                        "定义文件名与数据源 ID 不匹配：{}",
                        entry.path().display()
                    ));
                    continue;
                }
                let id = definition.id.clone();
                let mut config = configs.get(&id).cloned().unwrap_or_else(|| {
                    new_config(&definition, definition.origin().unwrap_or_default(), false)
                });
                if !(schema::MIN_REFRESH.as_millis() as u64..=MAX_REFRESH_INTERVAL_MS)
                    .contains(&config.refresh_interval_ms)
                {
                    storage_read_error.get_or_insert_with(|| {
                        format!("数据源 {id} 的刷新间隔无效，实例文件已保留")
                    });
                    config.refresh_interval_ms = DEFAULT_REFRESH_INTERVAL_MS;
                }
                config
                    .inputs
                    .retain(|key, _| definition.inputs.contains_key(key));
                for (key, input) in &definition.inputs {
                    if !config.inputs.contains_key(key) {
                        if let Some(value) = &input.default {
                            config.inputs.insert(key.clone(), value.clone());
                        }
                    }
                }
                let icon_warning = definition
                    .icon
                    .as_ref()
                    .and_then(|icon| validate_icon_data(icon).err());
                let state = states.get(&id).cloned().unwrap_or_default();
                let next_refresh = restored_next_refresh(now, &config, &state);
                sources.insert(
                    id.clone(),
                    ManagedSource {
                        definition,
                        config,
                        state,
                        capsule: false,
                        active_alerts: false,
                        alert_interval_ms: DEFAULT_MIN_ALERT_INTERVAL_MS,
                        metric_switches: BTreeMap::new(),
                        next_refresh,
                        last_request: None,
                        in_flight: false,
                        generation: 0,
                        retry_count: 0,
                        force_refresh: false,
                        manual_refresh: false,
                        cancellation: None,
                        icon_warning,
                    },
                );
            }
        }
        Self {
            root,
            sources,
            requests: RequestQueue::new(),
            registered_icons: HashMap::new(),
            icon_textures: HashMap::new(),
            storage_read_error,
            storage_write_error: None,
            definition_errors,
        }
    }

    pub fn storage_error(&self) -> Option<&str> {
        self.storage_read_error
            .as_deref()
            .or(self.storage_write_error.as_deref())
            .or_else(|| self.definition_errors.first().map(String::as_str))
    }

    pub fn import(
        &mut self,
        definition: Definition,
        allow_private_network: bool,
    ) -> Result<bool, String> {
        definition.validate()?;
        let id = definition.id.clone();
        let origin = definition.origin()?;
        let config = self.sources.get(&id).map_or_else(
            || new_config(&definition, origin.clone(), allow_private_network),
            |old| {
                let mut config = old.config.clone();
                config.origin = origin.clone();
                config.allow_private_network = allow_private_network;
                config.inputs.retain(|key, value| {
                    definition
                        .inputs
                        .get(key)
                        .is_some_and(|input| validate_runtime_input(input, value).is_ok())
                });
                for (key, input) in &definition.inputs {
                    if !config.inputs.contains_key(key) {
                        if let Some(default) = &input.default {
                            config.inputs.insert(key.clone(), default.clone());
                        }
                    }
                }
                config
            },
        );
        let previous = self.sources.remove(&id);
        let replaced = previous.is_some();
        let in_flight = previous.as_ref().is_some_and(|source| source.in_flight);
        let generation = previous
            .as_ref()
            .map_or(0, |source| source.generation.wrapping_add(1));
        let state = previous.as_ref().map_or_else(SavedState::default, |old| {
            if old.definition.origin().ok() == Some(origin.clone())
                && old.definition.request == definition.request
                && old.definition.requests == definition.requests
                && old.definition.value.as_ref().map(|v| &v.path)
                    == definition.value.as_ref().map(|v| &v.path)
                && old
                    .definition
                    .values
                    .iter()
                    .map(|(key, metric)| (key, &metric.value.path))
                    .eq(definition
                        .values
                        .iter()
                        .map(|(key, metric)| (key, &metric.value.path)))
            {
                old.state.clone()
            } else {
                SavedState {
                    last_alert_ms: old.state.last_alert_ms,
                    ..SavedState::default()
                }
            }
        });
        let capsule = previous.as_ref().is_some_and(|old| old.capsule);
        let icon_warning = definition
            .icon
            .as_ref()
            .and_then(|icon| validate_icon_data(icon).err());
        if let Some(token) = previous
            .as_ref()
            .and_then(|source| source.cancellation.as_ref())
        {
            token.cancel();
        }
        let now = Instant::now();
        self.sources.insert(
            id.clone(),
            ManagedSource {
                definition,
                config,
                state,
                capsule,
                active_alerts: false,
                alert_interval_ms: DEFAULT_MIN_ALERT_INTERVAL_MS,
                metric_switches: previous
                    .as_ref()
                    .map_or_else(BTreeMap::new, |old| old.metric_switches.clone()),
                next_refresh: now,
                last_request: None,
                in_flight,
                generation,
                retry_count: 0,
                force_refresh: false,
                manual_refresh: false,
                cancellation: None,
                icon_warning,
            },
        );
        if let Err(error) = self.save_all() {
            self.sources.remove(&id);
            if let Some(previous) = previous {
                self.sources.insert(id.clone(), previous);
            } else {
                let _ = fs::remove_file(self.definition_path(&id));
            }
            let _ = self.save_all();
            return Err(error);
        }
        self.definition_errors
            .retain(|error| !error.contains(&format!("{id}.pds.json")));
        Ok(replaced)
    }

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
            if let Some(token) = &source.cancellation {
                token.cancel();
            }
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
        if !source.in_flight {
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
        if source.in_flight {
            if let Some(token) = &source.cancellation {
                token.cancel();
            }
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
        if let Some(token) = &source.cancellation {
            token.cancel();
        }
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
        Ok(())
    }

    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        let source = self.sources.remove(id).ok_or("数据源不存在")?;
        if let Some(token) = &source.cancellation {
            token.cancel();
        }
        if let Err(error) = self.save_all() {
            self.sources.insert(id.to_owned(), source);
            let _ = self.save_all();
            return Err(error);
        }
        let path = self.definition_path(id);
        if let Err(error) = fs::remove_file(&path) {
            if error.kind() != std::io::ErrorKind::NotFound {
                self.sources.insert(id.to_owned(), source);
                let _ = self.save_all();
                return Err(error.to_string());
            }
        }
        if let Some((_, Some(key))) = self.registered_icons.remove(id) {
            self.icon_textures.remove(&key);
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

fn new_config(
    definition: &Definition,
    origin: String,
    allow_private_network: bool,
) -> SourceConfig {
    SourceConfig {
        enabled: false,
        refresh_interval_ms: DEFAULT_REFRESH_INTERVAL_MS,
        allow_private_network,
        origin,
        inputs: definition
            .inputs
            .iter()
            .filter_map(|(key, input)| input.default.clone().map(|value| (key.clone(), value)))
            .collect(),
    }
}

fn timestamp_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests;
