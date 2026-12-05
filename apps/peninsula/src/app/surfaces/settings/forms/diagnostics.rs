use super::*;

pub(in crate::app::surfaces::settings) fn doctor(
    ui: &mut egui::Ui,
    checks: &[peninsula_contracts::DiagnosticCheck],
) {
    if checks.is_empty() {
        egui::Frame::new()
            .fill(ROW)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(9.0)
            .inner_margin(egui::Margin::symmetric(12, 11))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("暂无检查项")
                        .text_style(egui::TextStyle::Body)
                        .color(TEXT),
                );
                ui.label(
                    egui::RichText::new("此扩展尚未提供诊断结果")
                        .text_style(egui::TextStyle::Small)
                        .color(SECONDARY_TEXT),
                );
            });
        return;
    }
    for check in checks {
        let (symbol, status, color) = match check.status {
            peninsula_contracts::DiagnosticStatus::Passed => {
                ("✓", "正常", Color32::from_rgb(105, 207, 161))
            }
            peninsula_contracts::DiagnosticStatus::Warning => {
                ("!", "注意", Color32::from_rgb(245, 188, 95))
            }
            peninsula_contracts::DiagnosticStatus::Failed => {
                ("×", "异常", Color32::from_rgb(245, 130, 132))
            }
            peninsula_contracts::DiagnosticStatus::Unknown => ("·", "待检查", SECONDARY_TEXT),
        };
        egui::Frame::new()
            .fill(ROW.lerp_to_gamma(color, 0.035))
            .stroke(Stroke::new(1.0_f32, BORDER.lerp_to_gamma(color, 0.22)))
            .corner_radius(9.0)
            .inner_margin(egui::Margin::symmetric(11, 9))
            .show(ui, |ui| {
                let width = if ui.is_sizing_pass() {
                    (ui.painter()
                        .layout_no_wrap(
                            check.title.clone(),
                            Typography::font_id(ui.ctx(), Typography::FORM_LABEL),
                            TEXT,
                        )
                        .size()
                        .x
                        + 90.0)
                        .min(ui.available_width())
                } else {
                    ui.available_width()
                };
                ui.set_width(width);
                ui.horizontal(|ui| {
                    egui::Frame::new()
                        .fill(color.gamma_multiply(0.16))
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::symmetric(7, 2))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(symbol)
                                    .text_style(egui::TextStyle::Body)
                                    .strong()
                                    .color(color),
                            );
                        });
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&check.title)
                                .text_style(egui::TextStyle::Body)
                                .strong()
                                .color(TEXT),
                        )
                        .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(status)
                                .text_style(egui::TextStyle::Small)
                                .strong()
                                .color(color),
                        );
                    });
                });
                if let Some(remediation) = &check.remediation {
                    ui.add_space(5.0);
                    ui.label(
                        egui::RichText::new(format!("建议 · {remediation}"))
                            .text_style(egui::TextStyle::Small)
                            .color(color),
                    );
                }
            });
        ui.add_space(5.0);
    }
}
