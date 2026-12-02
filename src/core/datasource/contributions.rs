use super::{source_display_name, DataSourceManager, MetricSwitch, DEFAULT_MIN_ALERT_INTERVAL_MS};
use crate::{
    core::extension_manager::ExtensionManager,
    extension::{
        ContributionDescriptor, ContributionKind, ExecutionPolicy, ExtensionDescriptor,
        ExtensionId, NotificationPresentationProvider, RuntimeExtension, SettingSchema,
        SettingValue,
    },
};
use std::{collections::BTreeMap, time::Instant};

const MIN_ALERT_INTERVAL_MS: u64 = 60 * 1000;
const MAX_ALERT_INTERVAL_MS: u64 = 30 * 24 * 60 * 60 * 1000;
const DATA_SOURCE_CAPSULE_PREFIX: &str = "datasource/";

pub const CATALOG_OWNER: &str = "datasource";
const ALERT_COOLDOWN: &str = "cooldown";

pub struct DataSourceCatalog;

impl NotificationPresentationProvider for DataSourceCatalog {}
impl RuntimeExtension for DataSourceCatalog {
    fn descriptor(&self) -> ExtensionDescriptor {
        let mut descriptor =
            ExtensionDescriptor::builtin(CATALOG_OWNER, "数据源", "已授权的数据源", vec![]);
        descriptor.default_enabled = true;
        descriptor.execution_policy = ExecutionPolicy::EventDriven;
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

pub(crate) fn metric_capsule_id(id: &str, metric: &str) -> Result<ExtensionId, String> {
    ExtensionId::new(format!("{DATA_SOURCE_CAPSULE_PREFIX}{id}/{metric}/value"))
        .map_err(|_| "数据源指标 id 无效".to_owned())
}

pub(crate) fn capsule_id(id: &str) -> Result<ExtensionId, String> {
    ExtensionId::new(format!("{DATA_SOURCE_CAPSULE_PREFIX}{id}/value"))
        .map_err(|_| "数据源 id 无效".to_owned())
}

impl DataSourceManager {
    pub fn contributions(&self) -> Vec<ContributionDescriptor> {
        let mut entries = Vec::new();
        for source in self.sources.values() {
            let id = &source.definition.id;
            let display_name = source_display_name(source);
            if source.definition.is_multi() {
                for (metric_id, metric) in &source.definition.values {
                    if let Ok(capsule) = metric_capsule_id(id, metric_id) {
                        entries.push(ContributionDescriptor::new(
                            capsule,
                            ContributionKind::Capsule,
                            format!("{display_name} {}", metric.name),
                            "chart",
                            false,
                            150,
                        ));
                    }
                    if metric.alert.is_some() {
                        if let Ok(alert) = metric_notification_id(id, metric_id) {
                            entries.push(
                                ContributionDescriptor::new(
                                    alert,
                                    ContributionKind::Notification,
                                    format!("{display_name} {} 提醒", metric.name),
                                    "bell",
                                    false,
                                    150,
                                )
                                .with_settings(
                                    1,
                                    vec![SettingSchema::new(
                                        ALERT_COOLDOWN,
                                        SettingValue::Duration(DEFAULT_MIN_ALERT_INTERVAL_MS),
                                        "最短提醒间隔",
                                    )
                                    .range(
                                        MIN_ALERT_INTERVAL_MS as f64,
                                        MAX_ALERT_INTERVAL_MS as f64,
                                    )
                                    .duration_minutes()],
                                ),
                            );
                        }
                    }
                }
            } else {
                if let Ok(capsule) = capsule_id(id) {
                    entries.push(ContributionDescriptor::new(
                        capsule,
                        ContributionKind::Capsule,
                        display_name.clone(),
                        "chart",
                        false,
                        150,
                    ));
                }
                if source.definition.alert.is_some() {
                    if let Ok(alert) = notification_id(id) {
                        entries.push(
                            ContributionDescriptor::new(
                                alert,
                                ContributionKind::Notification,
                                format!("{display_name} 提醒"),
                                "bell",
                                false,
                                150,
                            )
                            .with_settings(
                                1,
                                vec![SettingSchema::new(
                                    ALERT_COOLDOWN,
                                    SettingValue::Duration(DEFAULT_MIN_ALERT_INTERVAL_MS),
                                    "最短提醒间隔",
                                )
                                .range(MIN_ALERT_INTERVAL_MS as f64, MAX_ALERT_INTERVAL_MS as f64)
                                .duration_minutes()],
                            ),
                        );
                    }
                }
            }
        }
        entries
    }

    pub fn apply_contributions(&mut self, host: &ExtensionManager) {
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
                            if let Some(SettingValue::Duration(ms)) = host
                                .configured_contribution_settings(&id)
                                .and_then(|values| values.get(ALERT_COOLDOWN))
                            {
                                alert_interval_ms = *ms;
                            }
                            host.accepts_notification(&id)
                        });
                    switches.insert(
                        metric_id.clone(),
                        MetricSwitch {
                            capsule,
                            alerts,
                            alert_interval_ms,
                        },
                    );
                }
                source.capsule = switches.values().any(|metric| metric.capsule);
                source.active_alerts = switches.values().any(|metric| metric.alerts);
                source.metric_switches = switches;
            } else {
                source.capsule = capsule_id(id).is_ok_and(|id| host.contribution_running(&id));
                source.active_alerts = notification_id(id).is_ok_and(|id| {
                    if let Some(SettingValue::Duration(ms)) = host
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
        let Some(local) = notification_source_local(id) else {
            return false;
        };
        self.sources.get(local).is_some_and(|source| {
            if !source.config.enabled {
                return false;
            }
            if source.definition.is_multi() {
                notification_metric_local(id).is_some_and(|(_, metric)| {
                    source
                        .metric_switches
                        .get(metric)
                        .is_some_and(|settings| settings.alerts)
                        && source.definition.metric_alert(metric).is_some()
                })
            } else {
                source.active_alerts
                    && source.definition.alert.is_some()
                    && notification_id(local).is_ok_and(|expected| expected == *id)
            }
        })
    }
}
