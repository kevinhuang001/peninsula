use super::{
    metric_notification_id, notification_id, schema, AlertMode, AlertOperator, DataSourceManager,
    ManagedSource, PendingAlert, PendingAlertMarker,
};
use peninsula_contracts::{ExtensionId, Notification, NotificationKey, NotificationPriority};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, UNIX_EPOCH},
};

impl DataSourceManager {
    pub fn alert_accepted(
        &mut self,
        id: &str,
        notification_id: &str,
        alerted_at_ms: u64,
    ) -> Result<(), String> {
        let Some(source) = self.sources.get_mut(id) else {
            return Ok(());
        };
        if let Some(metric) = metric_from_notification(notification_id) {
            let Some(state) = source.state.metrics.get_mut(metric) else {
                return Ok(());
            };
            if state
                .pending_alert
                .as_ref()
                .is_none_or(|pending| pending.notification_id != notification_id)
            {
                return Ok(());
            }
            state.last_alert_ms = Some(
                state
                    .last_alert_ms
                    .map_or(alerted_at_ms, |previous| previous.max(alerted_at_ms)),
            );
            state.pending_delta = 0.0;
            state.pending_alert = None;
        } else {
            if source
                .state
                .pending_alert
                .as_ref()
                .is_none_or(|pending| pending.notification_id != notification_id)
            {
                return Ok(());
            }
            source.state.last_alert_ms = Some(
                source
                    .state
                    .last_alert_ms
                    .map_or(alerted_at_ms, |previous| previous.max(alerted_at_ms)),
            );
            source.state.pending_alert = None;
        }
        self.save_state()
    }

    pub fn prepare_alert(
        &mut self,
        id: &str,
        notification_id: &str,
        alerted_at_ms: u64,
    ) -> Result<(), String> {
        let source = self.sources.get_mut(id).ok_or("数据源不存在")?;
        let marker = PendingAlertMarker {
            notification_id: notification_id.to_owned(),
            alerted_at_ms,
        };
        if let Some(metric) = metric_from_notification(notification_id) {
            let state = source.state.metrics.get_mut(metric).ok_or("指标不存在")?;
            let previous = state.pending_alert.replace(marker);
            if let Err(error) = self.save_state() {
                if let Some(source) = self.sources.get_mut(id) {
                    if let Some(state) = source.state.metrics.get_mut(metric) {
                        state.pending_alert = previous;
                    }
                }
                return Err(error);
            }
        } else {
            let previous = source.state.pending_alert.replace(marker);
            if let Err(error) = self.save_state() {
                if let Some(source) = self.sources.get_mut(id) {
                    source.state.pending_alert = previous;
                }
                return Err(error);
            }
        }
        Ok(())
    }

    pub fn cancel_pending_alert(&mut self, id: &str, notification_id: &str) {
        if let Some(source) = self.sources.get_mut(id) {
            let pending = if let Some(metric) = metric_from_notification(notification_id) {
                source
                    .state
                    .metrics
                    .get_mut(metric)
                    .map(|state| &mut state.pending_alert)
            } else {
                Some(&mut source.state.pending_alert)
            };
            if let Some(pending) = pending {
                if pending
                    .as_ref()
                    .is_some_and(|item| item.notification_id == notification_id)
                {
                    *pending = None;
                    let _ = self.save_state();
                }
            }
        }
    }

    pub fn reconcile_alert_history(
        &mut self,
        accepted: &BTreeSet<NotificationKey>,
    ) -> Result<(), String> {
        let mut changed = false;
        for (id, source) in &mut self.sources {
            if let Some(pending) = source.state.pending_alert.take() {
                if was_committed(accepted, notification_id(id), &pending) {
                    source.state.last_alert_ms = Some(
                        source
                            .state
                            .last_alert_ms
                            .map_or(pending.alerted_at_ms, |last| {
                                last.max(pending.alerted_at_ms)
                            }),
                    );
                }
                changed = true;
            }
            for (metric, state) in &mut source.state.metrics {
                if let Some(pending) = state.pending_alert.take() {
                    if was_committed(accepted, metric_notification_id(id, metric), &pending) {
                        state.last_alert_ms =
                            Some(state.last_alert_ms.map_or(pending.alerted_at_ms, |last| {
                                last.max(pending.alerted_at_ms)
                            }));
                        state.pending_delta = 0.0;
                    }
                    changed = true;
                }
            }
        }
        if changed {
            self.save_state()?;
        }
        Ok(())
    }
}

fn was_committed(
    accepted: &BTreeSet<NotificationKey>,
    source: Result<ExtensionId, String>,
    pending: &PendingAlertMarker,
) -> bool {
    source.is_ok_and(|source_extension_id| {
        accepted.contains(&NotificationKey {
            source_extension_id,
            notification_id: pending.notification_id.clone(),
        })
    })
}

fn metric_from_notification(notification_id: &str) -> Option<&str> {
    let remainder = notification_id.strip_prefix("metric:")?;
    let (metric, suffix) = remainder.split_once(':')?;
    (!metric.is_empty() && suffix.starts_with("alert-")).then_some(metric)
}

pub(super) fn evaluate_alert(source: &ManagedSource, now_ms: u64) -> Option<PendingAlert> {
    let alert = source.definition.alert.as_ref()?;
    let value = source.state.value?;
    let threshold = alert_threshold(source, alert)?;
    if !should_notify(
        value,
        threshold,
        alert.operator,
        source.state.last_alert_ms,
        source.alert_interval_ms,
        now_ms,
    ) {
        return None;
    }
    let formatted = source.state.formatted.as_deref().unwrap_or("—");
    let title = expand_alert_template(&alert.title, formatted, &source.config.inputs);
    let body = expand_alert_template(&alert.message, formatted, &source.config.inputs);
    let source_id = notification_id(&source.definition.id).ok()?;
    Some(PendingAlert {
        source_id: source.definition.id.clone(),
        alerted_at_ms: now_ms,
        notification: Notification {
            source_id,
            id: format!("alert-{now_ms}"),
            title,
            body,
            icon: None,
            priority: NotificationPriority::Normal,
            actions: vec![],
            created_at: UNIX_EPOCH + Duration::from_millis(now_ms),
        },
    })
}

fn metric_delta_text(delta: f64) -> String {
    if delta.fract() == 0.0 && delta.abs() < i64::MAX as f64 {
        format!("{}", delta as i64)
    } else {
        format!("{delta}")
    }
}

pub(super) fn evaluate_metric_alert(
    source: &ManagedSource,
    metric_id: &str,
    now_ms: u64,
) -> Option<PendingAlert> {
    let alert = source.definition.metric_alert(metric_id)?;
    let state = source.state.metrics.get(metric_id)?;
    if state.last_error.is_some() {
        return None;
    }
    let runtime = source.metric_switches.get(metric_id)?;
    if !runtime.alerts {
        return None;
    }
    let value = state.value?;
    if alert.mode == AlertMode::Change && state.previous.is_none() {
        return None; // First fetch establishes the baseline; it is not a change.
    }
    let compared = if alert.mode == AlertMode::Change {
        state.pending_delta
    } else {
        value
    };
    let threshold = alert_threshold(source, alert)?;
    if !should_notify(
        compared,
        threshold,
        alert.operator,
        state.last_alert_ms,
        runtime.alert_interval_ms,
        now_ms,
    ) {
        return None;
    }
    let current = state.formatted.as_deref().unwrap_or("—");
    let previous = state
        .previous
        .map_or_else(|| "—".to_owned(), metric_delta_text);
    let delta = metric_delta_text(state.pending_delta);
    let title = expand_metric_alert_template(
        &alert.title,
        current,
        &previous,
        &delta,
        &source.config.inputs,
    );
    let body = expand_metric_alert_template(
        &alert.message,
        current,
        &previous,
        &delta,
        &source.config.inputs,
    );
    Some(PendingAlert {
        source_id: source.definition.id.clone(),
        alerted_at_ms: now_ms,
        notification: Notification {
            source_id: metric_notification_id(&source.definition.id, metric_id).ok()?,
            id: format!("metric:{metric_id}:alert-{now_ms}"),
            title,
            body,
            icon: None,
            priority: NotificationPriority::Normal,
            actions: vec![],
            created_at: UNIX_EPOCH + Duration::from_millis(now_ms),
        },
    })
}

pub(super) fn metric_alert_diagnostic(
    source: &ManagedSource,
    metric_id: &str,
    now_ms: u64,
) -> String {
    let Some(alert) = source.definition.metric_alert(metric_id) else {
        return "未配置提醒".into();
    };
    let Some(runtime) = source.metric_switches.get(metric_id) else {
        return "提醒已关闭".into();
    };
    if !runtime.alerts {
        return "提醒已关闭".into();
    }
    let Some(state) = source.state.metrics.get(metric_id) else {
        return "等待首次采样".into();
    };
    if let Some(error) = &state.last_error {
        return format!("最近请求失败：{error}");
    }
    let Some(value) = state.value else {
        return "等待首次采样".into();
    };
    if alert.mode == AlertMode::Change && state.previous.is_none() {
        return "已记录基准值，等待变化".into();
    }
    let compared = if alert.mode == AlertMode::Change {
        state.pending_delta
    } else {
        value
    };
    let Some(threshold) = alert_threshold(source, alert) else {
        return "阈值参数无效".into();
    };
    if !compare_alert(compared, threshold, alert.operator) {
        return if alert.mode == AlertMode::Change {
            "当前无待提醒的变化".into()
        } else {
            "当前数值未达到阈值".into()
        };
    }
    if let Some(last) = state.last_alert_ms {
        let elapsed = now_ms.saturating_sub(last);
        if elapsed < runtime.alert_interval_ms {
            return format!(
                "冷却剩余 {}",
                duration_text(runtime.alert_interval_ms - elapsed)
            );
        }
    }
    "满足通知条件".into()
}

fn expand_metric_alert_template(
    template: &str,
    value: &str,
    previous: &str,
    delta: &str,
    inputs: &BTreeMap<String, Value>,
) -> String {
    expand_alert_template(
        &template
            .replace("${previous}", previous)
            .replace("${delta}", delta),
        value,
        inputs,
    )
}

fn alert_threshold(source: &ManagedSource, alert: &schema::AlertDefinition) -> Option<f64> {
    if let Some(number) = alert.threshold.as_f64() {
        return Some(number);
    }
    let token = alert
        .threshold
        .as_str()?
        .strip_prefix("${input.")?
        .strip_suffix('}')?;
    source
        .config
        .inputs
        .get(token)
        .or(source.definition.inputs.get(token)?.default.as_ref())?
        .as_f64()
}

fn compare_alert(value: f64, threshold: f64, operator: AlertOperator) -> bool {
    match operator {
        AlertOperator::Gt => value > threshold,
        AlertOperator::Gte => value >= threshold,
        AlertOperator::Lt => value < threshold,
        AlertOperator::Lte => value <= threshold,
        AlertOperator::Eq => value == threshold,
        AlertOperator::Ne => value != threshold,
    }
}

pub(super) fn should_notify(
    value: f64,
    threshold: f64,
    operator: AlertOperator,
    last_alert_ms: Option<u64>,
    min_interval_ms: u64,
    now_ms: u64,
) -> bool {
    compare_alert(value, threshold, operator)
        && last_alert_ms.is_none_or(|last| now_ms.saturating_sub(last) >= min_interval_ms)
}

pub(super) fn alert_diagnostic(source: &ManagedSource, now_ms: u64) -> String {
    let Some(alert) = &source.definition.alert else {
        return "未配置提醒".into();
    };
    if !source.active_alerts {
        return "提醒已关闭".into();
    }
    let Some(value) = source.state.value else {
        return "数据失效，暂不能判断".into();
    };
    if source.state.last_error.is_some() {
        return "最近请求失败，数据已失效，暂不能判断".into();
    }
    let Some(threshold) = alert_threshold(source, alert) else {
        return "阈值参数无效".into();
    };
    if !compare_alert(value, threshold, alert.operator) {
        return "当前数值未达到阈值".into();
    }
    if let Some(last) = source.state.last_alert_ms {
        let elapsed = now_ms.saturating_sub(last);
        if elapsed < source.alert_interval_ms {
            let remaining = source.alert_interval_ms - elapsed;
            return format!("已达到阈值，冷却剩余 {}", duration_text(remaining));
        }
    }
    "已达到阈值，可以再次提醒".into()
}

fn duration_text(millis: u64) -> String {
    let seconds = millis.div_ceil(1000);
    if seconds >= 86_400 {
        format!("{} 天 {} 小时", seconds / 86_400, seconds % 86_400 / 3600)
    } else if seconds >= 3600 {
        format!("{} 小时 {} 分", seconds / 3600, seconds % 3600 / 60)
    } else if seconds >= 60 {
        format!("{} 分 {} 秒", seconds / 60, seconds % 60)
    } else {
        format!("{seconds} 秒")
    }
}

fn value_to_string(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), ToOwned::to_owned)
}

fn expand_alert_template(template: &str, value: &str, inputs: &BTreeMap<String, Value>) -> String {
    let mut expanded = template.replace("${value}", value);
    for (key, input) in inputs {
        expanded = expanded.replace(&format!("${{input.{key}}}"), &value_to_string(input));
    }
    expanded
}
