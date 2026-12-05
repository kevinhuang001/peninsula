use super::support::{
    classify_error, current_timestamp_ms, display_millis, doctor_row, required_inputs_ready,
    timestamp_text,
};
use eframe::egui::{self, RichText};
use peninsula_core::datasource::SourceSnapshot;

pub(super) fn show(ui: &mut egui::Ui, source: &SourceSnapshot) {
    ui.label(RichText::new("运行诊断").strong());
    let now_ms = current_timestamp_ms();
    egui::Grid::new(("datasource-doctor", &source.id))
        .num_columns(2)
        .spacing([18.0, 5.0])
        .show(ui, |ui| {
            doctor_row(
                ui,
                "Schema",
                if source.metrics.is_empty() {
                    "v1"
                } else {
                    "v2 · 多指标"
                },
            );
            doctor_row(
                ui,
                "Icon",
                source
                    .icon_warning
                    .as_deref()
                    .unwrap_or("Passed / 使用默认图标"),
            );
            doctor_row(
                ui,
                "Inputs",
                if required_inputs_ready(source) {
                    "Passed"
                } else {
                    "Warning · 仍需填写"
                },
            );
            doctor_row(ui, "Permissions", &source.origin);
            let http_status = source
                .http_status
                .map_or_else(|| "Unknown".to_owned(), |status| format!("HTTP {status}"));
            doctor_row(ui, "HTTP", &http_status);
            if source.metrics.is_empty() {
                doctor_row(
                    ui,
                    "Value",
                    if source.value.is_some() {
                        "提取与数值转换成功"
                    } else {
                        "尚无有效结果"
                    },
                );
                doctor_row(ui, "JSONPath", &source.value_path);
                doctor_row(ui, "Alert", &source.alert_status);
                let cooldown = source.last_alert_ms.map_or_else(
                    || "此前没有已接受的提醒".to_owned(),
                    |last| {
                        let allowed_at = last.saturating_add(source.min_alert_interval_ms);
                        let remaining = allowed_at.saturating_sub(now_ms);
                        format!(
                            "上次 {}，最早下次 {}{}",
                            timestamp_text(last),
                            timestamp_text(allowed_at),
                            if remaining > 0 {
                                format!("（剩余 {}）", display_millis(remaining))
                            } else {
                                String::new()
                            }
                        )
                    },
                );
                doctor_row(ui, "Cooldown", &cooldown);
            } else {
                for metric in &source.metrics {
                    doctor_row(
                        ui,
                        &format!("{} 结果", metric.name),
                        if metric.value.is_some() {
                            "提取成功"
                        } else {
                            "尚无有效结果"
                        },
                    );
                    doctor_row(ui, &format!("{} JSONPath", metric.name), &metric.value_path);
                    if metric.has_alert {
                        doctor_row(ui, &format!("{} 提醒", metric.name), &metric.alert_status);
                    }
                }
            }
            if source.last_alert_ms.is_some_and(|last| last > now_ms)
                || source.last_request_ms.is_some_and(|last| last > now_ms)
            {
                doctor_row(ui, "Clock", "检测到时钟回拨，按保守策略延后提醒");
            }
            doctor_row(
                ui,
                "Refresh",
                &format!(
                    "{} · 下次检查 {} 后",
                    display_millis(source.refresh_interval_ms),
                    display_millis(source.next_refresh_in_ms)
                ),
            );
            let worker = if source.in_flight {
                "请求进行中".to_owned()
            } else if !source.enabled {
                "数据源已停用".to_owned()
            } else if let Some(error) = &source.last_error {
                classify_error(error)
            } else {
                "等待计划执行".to_owned()
            };
            doctor_row(ui, "Worker", &worker);
            doctor_row(
                ui,
                "Storage",
                source.storage_error.as_deref().unwrap_or("正常"),
            );
        });
}
