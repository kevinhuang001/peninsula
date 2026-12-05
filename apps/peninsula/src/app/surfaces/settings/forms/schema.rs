use super::{row, toggle};
use crate::app::surfaces::settings::theme::{SECONDARY_TEXT, TEXT};
use eframe::egui;
use peninsula_contracts::{DurationDisplay, EditorHint, ExtensionId, SettingSchema, SettingValue};
use std::collections::HashMap;

/// Every extension shares this renderer; business code supplies only a schema.
fn setting_control(ui: &mut egui::Ui, field: &SettingSchema, value: &mut SettingValue) -> bool {
    let old = value.clone();
    let render = |ui: &mut egui::Ui| {
        match value {
            SettingValue::Boolean(v) => {
                toggle(ui, v, &field.description);
            }
            SettingValue::Integer(v) => {
                ui.add(
                    egui::DragValue::new(v)
                        .range(
                            field.constraints.min.unwrap_or(i32::MIN as f64) as i64
                                ..=field.constraints.max.unwrap_or(i32::MAX as f64) as i64,
                        )
                        .suffix(field.presentation.unit.as_deref().unwrap_or("")),
                );
            }
            SettingValue::Float(v) => {
                ui.add(
                    egui::DragValue::new(v)
                        .speed(0.1)
                        .range(
                            field.constraints.min.unwrap_or(-1e9)
                                ..=field.constraints.max.unwrap_or(1e9),
                        )
                        .suffix(field.presentation.unit.as_deref().unwrap_or("")),
                );
            }
            SettingValue::Duration(v) => {
                let (scale, suffix) = match field.presentation.duration_display {
                    DurationDisplay::Milliseconds => (1_u64, " ms"),
                    DurationDisplay::Minutes => (60_000_u64, " 分钟"),
                };
                let mut display = v.div_ceil(scale);
                let lower = (field.constraints.min.unwrap_or(0.0) as u64).div_ceil(scale);
                let upper = (field.constraints.max.unwrap_or(u32::MAX as f64) as u64) / scale;
                if ui
                    .add(
                        egui::DragValue::new(&mut display)
                            .suffix(suffix)
                            .range(lower..=upper),
                    )
                    .changed()
                {
                    *v = display.saturating_mul(scale);
                }
            }
            SettingValue::String(v) => {
                ui.add_sized(
                    [ui.available_width(), 24.0],
                    egui::TextEdit::singleline(v)
                        .text_color(TEXT)
                        .char_limit(field.constraints.max_length.unwrap_or(4096)),
                );
            }
            SettingValue::Enum(v) => {
                egui::ComboBox::from_id_salt(&field.key)
                    .width(ui.available_width())
                    .selected_text(v.clone())
                    .show_ui(ui, |ui| {
                        for option in &field.options {
                            ui.selectable_value(v, option.clone(), option);
                        }
                    });
            }
            SettingValue::Color(v) => {
                ui.color_edit_button_srgba_unmultiplied(v);
            }
            SettingValue::Search(_) => {}
        }
        false
    };
    row(ui, &field.description, render);
    if field.validate(value).is_err() {
        *value = old;
        return false;
    }
    *value != old
}

/// Keep incomplete text edits in the UI, separate from the validated stored value.
/// Every numeric text editor uses this path; no business-specific parser is needed.
pub(in crate::app::surfaces::settings) fn parse_number_text(
    field: &SettingSchema,
    draft: &str,
) -> Option<SettingValue> {
    let input = draft.trim();
    let value = match field.value_type {
        peninsula_contracts::ValueType::Float => SettingValue::Float(if input.is_empty() {
            0.0
        } else {
            input.parse().ok()?
        }),
        peninsula_contracts::ValueType::Integer => SettingValue::Integer(if input.is_empty() {
            0
        } else {
            input.parse().ok()?
        }),
        _ => return None,
    };
    field.validate(&value).ok().map(|_| value)
}

pub(in crate::app::surfaces::settings) fn setting_control_with_draft(
    ui: &mut egui::Ui,
    field: &SettingSchema,
    value: &mut SettingValue,
    owner: &ExtensionId,
    drafts: &mut HashMap<(ExtensionId, String), String>,
) -> bool {
    if field.presentation.editor != EditorHint::NumberText {
        return setting_control(ui, field, value);
    }
    let draft = drafts
        .entry((owner.clone(), field.key.clone()))
        .or_insert_with(|| match value {
            SettingValue::Float(n) if *n == 0.0 => String::new(),
            SettingValue::Integer(0) => String::new(),
            SettingValue::Float(n) => n.to_string(),
            SettingValue::Integer(n) => n.to_string(),
            _ => String::new(),
        });
    row(ui, &field.description, |ui| {
        ui.add_sized(
            [ui.available_width().max(24.0), 25.0],
            egui::TextEdit::singleline(draft)
                .text_color(TEXT)
                .hint_text(field.presentation.placeholder.as_deref().unwrap_or("")),
        );
        false
    });
    // A valid draft stays authoritative even if settings reload between edits.
    if let Some(parsed) = parse_number_text(field, draft) {
        let changed = parsed != *value;
        *value = parsed;
        changed
    } else {
        ui.label(
            egui::RichText::new("请输入有效范围内的数字")
                .text_style(egui::TextStyle::Small)
                .color(SECONDARY_TEXT),
        );
        false
    }
}
