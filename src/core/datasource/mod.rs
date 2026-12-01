mod alerts;
mod inputs;
mod presentation;
mod request;
mod schema;
mod storage;

use self::{
    alerts::{alert_diagnostic, evaluate_alert, evaluate_metric_alert, metric_alert_diagnostic},
    inputs::{resolve_input_secret_refs, validate_required_inputs, validate_runtime_input},
    presentation::{render_capsule_text, validate_icon_data},
    request::{run_request, FetchError, FetchResult, RequestTask},
    storage::read_json,
};
use crate::{extension::{ExtensionId, Notification}, sdk::secrets::SecretStore};
use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub use schema::{
    parse_duration, AlertMode, AlertOperator, CapsuleTextLayout, Definition, HttpMethod, IconSpec, InputDefinition, InputType,
    ValueDefinition,
};

const MAX_CONCURRENT_REQUESTS: usize = 4;
const DATA_SOURCE_CAPSULE_PREFIX: &str = "datasource/";
const DEFAULT_REFRESH_INTERVAL_MS: u64 = 5 * 60 * 1000;
const DEFAULT_MIN_ALERT_INTERVAL_MS: u64 = 60 * 60 * 1000;
const MIN_ALERT_INTERVAL_MS: u64 = 60 * 1000;
const MAX_ALERT_INTERVAL_MS: u64 = 30 * 24 * 60 * 60 * 1000;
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

#[derive(Clone, Debug)]
pub struct SourceSnapshot {
    pub id: String,
    pub name: String,
    pub capsule_text: String,
    pub description: String,
    pub origin: String,
    pub enabled: bool,
    pub refresh_interval_ms: u64,
    pub min_alert_interval_ms: u64,
    pub next_refresh_in_ms: u64,
    pub inputs: BTreeMap<String, Value>,
    pub input_schema: BTreeMap<String, InputDefinition>,
    pub value_path: String,
    pub metrics: Vec<MetricSnapshot>,
    pub value: Option<f64>,
    pub formatted: Option<String>,
    pub updated_ms: Option<u64>,
    pub last_request_ms: Option<u64>,
    pub last_alert_ms: Option<u64>,
    pub alert_status: String,
    pub last_error: Option<String>,
    pub http_status: Option<u16>,
    pub in_flight: bool,
    pub icon_warning: Option<String>,
    pub storage_error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct MetricSnapshot {
    pub id: String,
    pub name: String,
    pub capsule_text: String,
    pub value_path: String,
    pub value: Option<f64>,
    pub last_error: Option<String>,
    pub formatted: Option<String>,
    pub pending_delta: f64,
    pub has_alert: bool,
    pub alert_status: String,
    pub alert_interval_ms: u64,
}

struct FinishedRequest {
    id: String,
    generation: u64,
    result: Result<FetchResult, FetchError>,
}

pub const CATALOG_OWNER: &str = "datasource";
const ALERT_COOLDOWN: &str = "cooldown";

pub struct DataSourceCatalog;

impl crate::extension::NotificationPresentationProvider for DataSourceCatalog {}
impl crate::extension::RuntimeExtension for DataSourceCatalog {
    fn descriptor(&self) -> crate::extension::ExtensionDescriptor {
        let mut descriptor = crate::extension::ExtensionDescriptor::builtin(
            CATALOG_OWNER,
            "数据源",
            "已授权的数据源",
            vec![],
        );
        descriptor.default_enabled = true;
        descriptor.execution_policy = crate::extension::ExecutionPolicy::EventDriven;
        descriptor
    }
}

fn notification_source_local(id: &ExtensionId) -> Option<&str> {
    let key = id.as_str();
    key.strip_prefix("datasource/")
        .and_then(|key| key.split_once('/').map(|(source, _)| source))
}

fn notification_metric_local(id: &ExtensionId) -> Option<(&str, &str)> {
    let tail = id.as_str().strip_prefix("datasource/")?;
    let (source, rest) = tail.split_once('/')?;
    let metric = rest.strip_suffix("/notification")?;
    (!metric.is_empty()).then_some((source, metric))
}

pub(crate) fn metric_notification_id(id: &str, metric: &str) -> Result<ExtensionId, String> {
    ExtensionId::new(format!("datasource/{id}/{metric}/notification"))
        .map_err(|error| error.to_string())
}

pub(crate) fn notification_id(id: &str) -> Result<ExtensionId, String> {
    ExtensionId::new(format!("datasource/{id}/notification")).map_err(|error| error.to_string())
}

pub struct DataSourceManager {
    root: PathBuf,
    sources: BTreeMap<String, ManagedSource>,
    sender: mpsc::Sender<FinishedRequest>,
    receiver: mpsc::Receiver<FinishedRequest>,
    active_requests: usize,
    request_tasks: crate::sdk::tasks::TaskScope,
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
        let (sender, receiver) = mpsc::channel();
        Self {
            root,
            sources,
            sender,
            receiver,
            active_requests: 0,
            request_tasks: Default::default(),
            registered_icons: HashMap::new(),
            icon_textures: HashMap::new(),
            storage_read_error,
            storage_write_error: None,
            definition_errors,
        }
    }

    pub fn snapshots(&self) -> Vec<SourceSnapshot> {
        self.sources
            .iter()
            .map(|(id, source)| {
                let now_ms = timestamp_ms();
                let alert_status = alert_diagnostic(source, now_ms);
                SourceSnapshot {
                    id: id.clone(),
                    name: source_display_name(source),
                    capsule_text: render_capsule_text(
                        source.definition.capsule_text.as_deref(),
                        source.state.formatted.as_deref().unwrap_or("—"),
                    ),
                    description: source.definition.description.clone(),
                    origin: source.config.origin.clone(),
                    enabled: source.config.enabled,
                    refresh_interval_ms: source.config.refresh_interval_ms,
                    min_alert_interval_ms: source.alert_interval_ms,
                    next_refresh_in_ms: source
                        .next_refresh
                        .saturating_duration_since(Instant::now())
                        .as_millis() as u64,
                    inputs: source.config.inputs.clone(),
                    input_schema: source.definition.inputs.clone(),
                    value_path: source.definition.value.as_ref().map_or_else(
                        || source.definition.values.values().next().map_or(String::new(), |metric| metric.value.path.clone()),
                        |value| value.path.clone()
                    ),
                    metrics: source.definition.values.iter().map(|(metric_id, metric)| {
                        let state = source.state.metrics.get(metric_id);
                        let runtime = source.metric_switches.get(metric_id);
                        MetricSnapshot {
                            id: metric_id.clone(),
                            name: metric.name.clone(),
                            capsule_text: render_capsule_text(
                                metric.capsule_text.as_deref(),
                                state.and_then(|state| state.formatted.as_deref()).unwrap_or("—"),
                            ),
                            value_path: metric.value.path.clone(),
                            value: state.and_then(|state| state.value),
                            last_error: state.and_then(|state| state.last_error.clone()),
                            formatted: state.and_then(|state| state.formatted.clone()),
                            pending_delta: state.map_or(0.0, |state| state.pending_delta),
                            has_alert: metric.alert.is_some(),
                            alert_status: metric_alert_diagnostic(source, metric_id, now_ms),
                            alert_interval_ms: runtime.map_or(DEFAULT_MIN_ALERT_INTERVAL_MS, |runtime| runtime.alert_interval_ms),
                        }
                    }).collect(),
                    value: source.state.value,
                    formatted: source.state.formatted.clone(),
                    updated_ms: source.state.updated_ms,
                    last_request_ms: source.state.last_request_ms,
                    last_alert_ms: source.state.last_alert_ms,
                    alert_status,
                    last_error: source.state.last_error.clone(),
                    http_status: source.state.http_status,
                    in_flight: source.in_flight,
                    icon_warning: source.icon_warning.clone(),
                    storage_error: self.storage_error().map(ToOwned::to_owned),
                }
            })
            .collect()
    }

    pub fn contributions(&self) -> Vec<crate::extension::ContributionDescriptor> {
        use crate::extension::{
            ContributionDescriptor as Descriptor, ContributionKind, SettingSchema, SettingValue,
        };
        let mut entries = Vec::new();
        for source in self.sources.values() {
            let id = &source.definition.id;
            let display_name = source_display_name(source);
            if source.definition.is_multi() {
                for (metric_id, metric) in &source.definition.values {
                    if let Ok(capsule) = metric_capsule_id(id, metric_id) {
                        entries.push(Descriptor::new(
                            capsule, ContributionKind::Capsule,
                            format!("{display_name} {}", metric.name), "chart", false, 150,
                        ));
                    }
                    if metric.alert.is_some() {
                        if let Ok(alert) = metric_notification_id(id, metric_id) {
                            entries.push(Descriptor::new(
                                alert, ContributionKind::Notification,
                                format!("{display_name} {} 提醒", metric.name),
                                "bell", false, 150,
                            ).with_settings(1, vec![SettingSchema::new(
                                ALERT_COOLDOWN,
                                SettingValue::Duration(DEFAULT_MIN_ALERT_INTERVAL_MS),
                                "最短提醒间隔",
                            ).range(MIN_ALERT_INTERVAL_MS as f64, MAX_ALERT_INTERVAL_MS as f64)
                             .duration_minutes()]));
                        }
                    }
                }
            } else {
                if let Ok(capsule) = capsule_id(id) {
                    entries.push(Descriptor::new(
                        capsule, ContributionKind::Capsule, display_name.clone(), "chart", false, 150,
                    ));
                }
                if source.definition.alert.is_some() {
                    if let Ok(alert) = notification_id(id) {
                        entries.push(Descriptor::new(
                            alert, ContributionKind::Notification,
                            format!("{display_name} 提醒"), "bell", false, 150,
                        ).with_settings(1, vec![SettingSchema::new(
                            ALERT_COOLDOWN,
                            SettingValue::Duration(DEFAULT_MIN_ALERT_INTERVAL_MS),
                            "最短提醒间隔",
                        ).range(MIN_ALERT_INTERVAL_MS as f64, MAX_ALERT_INTERVAL_MS as f64)
                         .duration_minutes()]));
                    }
                }
            }
        }
        entries
    }

    pub fn apply_contributions(&mut self, host: &crate::core::extension_manager::ExtensionManager) {
        let owner_enabled = host.running(&ExtensionId::builtin(CATALOG_OWNER));
        let mut enabled_changed = false;
        for (id, source) in &mut self.sources {
            let was_running = source.config.enabled;
            let previous_switches = source.metric_switches.clone();
            if source.definition.is_multi() {
                let mut switches = BTreeMap::new();
                for (metric_id, metric) in &source.definition.values {
                    let capsule = metric_capsule_id(id, metric_id)
                        .is_ok_and(|id| host.contribution_running(&id));
                    let mut alert_interval_ms = DEFAULT_MIN_ALERT_INTERVAL_MS;
                    let alerts = metric.alert.is_some()
                        && metric_notification_id(id, metric_id).is_ok_and(|id| {
                            if let Some(crate::extension::SettingValue::Duration(ms)) = host
                                .configured_contribution_settings(&id)
                                .and_then(|values| values.get(ALERT_COOLDOWN))
                            {
                                alert_interval_ms = *ms;
                            }
                            host.accepts_notification(&id)
                        });
                    switches.insert(metric_id.clone(), MetricSwitch {
                        capsule, alerts, alert_interval_ms,
                    });
                }
                source.capsule = switches.values().any(|metric| metric.capsule);
                source.active_alerts = switches.values().any(|metric| metric.alerts);
                source.metric_switches = switches;
            } else {
                source.capsule = capsule_id(id).is_ok_and(|id| host.contribution_running(&id));
                source.active_alerts = notification_id(id).is_ok_and(|id| {
                    if let Some(crate::extension::SettingValue::Duration(ms)) = host
                        .configured_contribution_settings(&id)
                        .and_then(|values| values.get(ALERT_COOLDOWN))
                    {
                        source.alert_interval_ms = *ms;
                    }
                    host.accepts_notification(&id)
                });
            }
            let running = owner_enabled && (source.capsule || source.active_alerts);
            if source.metric_switches != previous_switches && was_running && running {
                // Avoid completing requests that no longer have enabled consumers.
                source.generation = source.generation.wrapping_add(1);
                if let Some(token) = &source.cancellation {
                    token.cancel();
                }
                source.next_refresh = Instant::now();
            }
            if source.config.enabled != running {
                source.config.enabled = running;
                source.generation = source.generation.wrapping_add(1);
                enabled_changed = true;
            }
            if !running {
                source.force_refresh = false;
                // Preference sync must not cancel an explicit one-off preview.
                if !source.manual_refresh {
                    if let Some(token) = &source.cancellation {
                        if !token.is_cancelled() {
                            token.cancel();
                        }
                    }
                }
            } else if !was_running {
                source.next_refresh = Instant::now();
            }
        }
        if enabled_changed {
            if let Err(error) = self.save_all() {
                eprintln!("Unable to persist data-source enable state: {error}");
            }
        }
    }

    pub fn accepts_notification(&self, id: &ExtensionId) -> bool {
        let Some(local) = notification_source_local(id) else { return false; };
        self.sources.get(local).is_some_and(|source| {
            if !source.config.enabled { return false; }
            if source.definition.is_multi() {
                notification_metric_local(id).is_some_and(|(_, metric)| {
                    source.metric_switches.get(metric).is_some_and(|settings| settings.alerts)
                        && source.definition.metric_alert(metric).is_some()
                })
            } else {
                source.active_alerts && source.definition.alert.is_some()
                    && notification_id(local).is_ok_and(|expected| expected == *id)
            }
        })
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
                && old.definition.value.as_ref().map(|v| &v.path) == definition.value.as_ref().map(|v| &v.path)
                && old.definition.values.iter().map(|(key, metric)| (key, &metric.value.path)).eq(
                    definition.values.iter().map(|(key, metric)| (key, &metric.value.path))
                )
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
                metric_switches: previous.as_ref().map_or_else(BTreeMap::new, |old| old.metric_switches.clone()),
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
            + if matches!(input_kind, InputType::String | InputType::Number | InputType::Integer | InputType::Duration) {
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

    pub fn next_wake(&self) -> Option<Instant> {
        if self.active_requests >= MAX_CONCURRENT_REQUESTS {
            return None;
        }
        self.sources
            .values()
            .filter(|source| {
                !source.in_flight
                    && (source.manual_refresh
                        || (source.config.enabled && (source.capsule || source.active_alerts)))
            })
            .map(|source| source.next_refresh)
            .min()
    }

    pub fn poll(
        &mut self,
        now: Instant,
        store: &SecretStore,
        context: &egui::Context,
    ) -> Vec<PendingAlert> {
        let mut notifications = Vec::new();
        let mut changed = false;
        while let Ok(finished) = self.receiver.try_recv() {
            self.active_requests = self.active_requests.saturating_sub(1);
            let Some(source) = self.sources.get_mut(&finished.id) else {
                continue;
            };
            if source.generation != finished.generation {
                source.in_flight = false;
                source.cancellation = None;
                continue;
            }
            source.in_flight = false;
            source.cancellation = None;
            source.last_request = Some(now);
            source.force_refresh = false;
            source.manual_refresh = false;
            match finished.result {
                Ok(result) => {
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
                        source.state.metrics.entry(metric_id.clone()).or_default().last_error = Some(error.clone());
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
                    changed = true;
                }
                Err(error) => {
                    for (metric_id, runtime) in &source.metric_switches {
                        if runtime.capsule || runtime.alerts {
                            source.state.metrics.entry(metric_id.clone()).or_default()
                                .last_error = Some(error.message.clone());
                        }
                    }
                    source.state.last_error = Some(error.message);
                    source.state.http_status = error.status;
                    source.retry_count = source.retry_count.saturating_add(1);
                    if source.retry_count <= 3 {
                        let delay = retry_delay(source.retry_count, error.retry_after);
                        source.state.retry_at_ms =
                            Some(timestamp_ms().saturating_add(delay.as_millis() as u64));
                        source.next_refresh = now + delay;
                    } else {
                        source.retry_count = 0;
                        source.state.retry_at_ms = None;
                        source.next_refresh = now + configured_interval(source);
                    }
                    changed = true;
                }
            }
        }
        if changed {
            let _ = self.save_state();
        }

        let due: Vec<String> = self
            .sources
            .iter()
            .filter(|(_, source)| {
                !source.in_flight
                    && self.active_requests < MAX_CONCURRENT_REQUESTS
                    && (source.manual_refresh
                        || (source.config.enabled
                            && (source.capsule || source.active_alerts)
                            && (source.force_refresh || source.next_refresh <= now)))
            })
            .map(|(id, _)| id.clone())
            .take(MAX_CONCURRENT_REQUESTS.saturating_sub(self.active_requests))
            .collect();
        for id in due {
            if let Err(error) = self.start_request(&id, store.clone(), context.clone(), now) {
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
        context: egui::Context,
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
            let cancellation = crate::sdk::tasks::CancellationToken::default();
            let active_metrics = if source.manual_refresh && source.definition.is_multi() {
                source.definition.values.keys().cloned().collect()
            } else {
                source.metric_switches.iter()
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
                cancellation: cancellation.clone(),
            };
            let previous_last_request = source.last_request;
            let previous_last_request_ms = source.state.last_request_ms;
            let previous_retry_at = source.state.retry_at_ms;
            source.in_flight = true;
            source.last_request = Some(now);
            source.state.last_request_ms = Some(now_ms);
            source.state.retry_at_ms = None;
            source.force_refresh = false;
            source.cancellation = Some(cancellation);
            (
                task,
                source.generation,
                previous_last_request,
                previous_last_request_ms,
                previous_retry_at,
            )
        };
        if let Err(error) = self.save_state() {
            if let Some(source) = self.sources.get_mut(id) {
                source.in_flight = false;
                source.last_request = previous_last_request;
                source.state.last_request_ms = previous_last_request_ms;
                source.state.retry_at_ms = previous_retry_at;
                source.cancellation = None;
            }
            return Err(error);
        }
        let sender = self.sender.clone();
        let request_id = id.to_owned();
        let spawned = self
            .request_tasks
            .spawn(format!("datasource-{id}"), move |_| {
                let result = run_request(task);
                let _ = sender.send(FinishedRequest {
                    id: request_id,
                    generation,
                    result,
                });
                context.request_repaint();
            });
        if let Err(error) = spawned {
            if let Some(source) = self.sources.get_mut(id) {
                source.in_flight = false;
                source.cancellation = None;
                source.last_request = previous_last_request;
                source.state.last_request_ms = previous_last_request_ms;
                source.state.retry_at_ms = previous_retry_at;
            }
            return Err(error.to_string());
        }
        self.active_requests += 1;
        Ok(())
    }

    fn source_mut(&mut self, id: &str) -> Result<&mut ManagedSource, String> {
        self.sources
            .get_mut(id)
            .ok_or_else(|| "数据源不存在".to_owned())
    }


}

impl Drop for DataSourceManager {
    fn drop(&mut self) {
        for source in self.sources.values() {
            if let Some(token) = &source.cancellation {
                token.cancel();
            }
        }
        self.request_tasks.shutdown();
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

pub(crate) fn metric_capsule_id(id: &str, metric: &str) -> Result<ExtensionId, String> {
    ExtensionId::new(format!("{DATA_SOURCE_CAPSULE_PREFIX}{id}/{metric}/value"))
        .map_err(|_| "数据源指标 id 无效".to_owned())
}

pub(crate) fn capsule_id(id: &str) -> Result<ExtensionId, String> {
    ExtensionId::new(format!("{DATA_SOURCE_CAPSULE_PREFIX}{id}/value"))
        .map_err(|_| "数据源 id 无效".to_owned())
}

fn timestamp_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn configured_interval(source: &ManagedSource) -> Duration {
    Duration::from_millis(source.config.refresh_interval_ms)
}

fn minimum_request_wait_ms(last_request_ms: u64, now_ms: u64) -> u64 {
    (schema::MIN_REFRESH.as_millis() as u64).saturating_sub(now_ms.saturating_sub(last_request_ms))
}

fn restored_next_refresh(now: Instant, config: &SourceConfig, state: &SavedState) -> Instant {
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

fn retry_delay(retry_count: u8, retry_after: Option<Duration>) -> Duration {
    let exponent = u32::from(retry_count.saturating_sub(1).min(10));
    let backoff = Duration::from_secs(5_u64.saturating_mul(2_u64.pow(exponent)));
    retry_after
        .unwrap_or(backoff)
        .max(Duration::from_secs(1))
        .min(Duration::from_secs(3600))
}

#[cfg(test)]
mod tests;
