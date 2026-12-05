mod diagnostics;
mod schema;

pub(super) use diagnostics::doctor;
#[cfg(test)]
pub(super) use schema::parse_number_text;
pub(super) use schema::setting_control_with_draft;

use super::theme::{BORDER, ROW, SECONDARY_TEXT, TEXT};
use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, Vec2};
use peninsula_ui::theme::typography::Typography;

pub(super) const SWITCH_OFF: Color32 = Color32::from_rgb(75, 81, 92);
const CONTROL_WIDTH: f32 = 132.0;
pub(super) fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(title)
            .text_style(egui::TextStyle::Body)
            .strong()
            .color(SECONDARY_TEXT),
    );
    ui.add_space(3.0);
}

/// A measured, uniformly framed settings row with a bounded control column.
/// Long schema labels grow the row instead of pushing controls underneath.
pub(super) fn row(
    ui: &mut egui::Ui,
    label: &str,
    control: impl FnOnce(&mut egui::Ui) -> bool,
) -> bool {
    let width = if ui.is_sizing_pass() {
        let label_width = ui
            .painter()
            .layout_no_wrap(
                label.into(),
                Typography::font_id(ui.ctx(), Typography::FORM_LABEL),
                TEXT,
            )
            .size()
            .x;
        (label_width + CONTROL_WIDTH + 30.0)
            .ceil()
            .min(ui.available_width())
    } else {
        ui.available_width()
    }
    .max(1.0);
    let factor = Typography::factor(ui.ctx()).max(1.0);
    let control_width = (CONTROL_WIDTH * factor).min(width * 0.47);
    let label_width = (width - control_width - 30.0).max(1.0);
    let galley = ui.painter().layout(
        label.into(),
        Typography::font_id(ui.ctx(), Typography::FORM_LABEL),
        TEXT,
        label_width,
    );
    // Controls (including ComboBox and TextEdit) need more height when the
    // user's global text preset is Large/Extra Large.
    let height = (galley.size().y + 16.0 * factor)
        .max(ui.spacing().interact_size.y + 12.0 * factor)
        .max(36.0 * factor);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter().rect_filled(rect, 7.0, ROW);
    ui.painter().rect_stroke(
        rect,
        7.0,
        Stroke::new(1.0_f32, BORDER),
        egui::StrokeKind::Inside,
    );
    ui.painter().galley(
        egui::pos2(rect.left() + 10.0, rect.center().y - galley.size().y * 0.5),
        galley,
        TEXT,
    );
    let control_rect = Rect::from_min_max(
        egui::pos2(rect.right() - control_width - 8.0, rect.top() + 6.0),
        rect.max - egui::vec2(8.0, 6.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(response.id)
            .max_rect(control_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    // The child can use the full control width for hit testing, but its
    // centered focus stroke needs a little room outside that rectangle.
    child.set_clip_rect(ui.clip_rect().intersect(control_rect.expand(2.0)));
    let changed = control(&mut child);
    ui.add_space(5.0);
    changed
}

pub(in crate::app) fn toggle(ui: &mut egui::Ui, value: &mut bool, label: &str) -> bool {
    let scale = Typography::factor(ui.ctx()).max(1.0);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(32.0 * scale, 18.0 * scale), Sense::click());
    let changed = response.clicked();
    if changed {
        *value = !*value;
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *value, label)
    });
    let accent = peninsula_ui::theme::palette::accent_tokens(ui.ctx());
    ui.painter().rect_filled(
        rect,
        9.0 * scale,
        if *value { accent.accent } else { SWITCH_OFF },
    );
    ui.painter().circle_filled(
        egui::pos2(
            if *value {
                rect.right() - 9.0 * scale
            } else {
                rect.left() + 9.0 * scale
            },
            rect.center().y,
        ),
        7.0 * scale,
        if *value { accent.on_accent } else { TEXT },
    );
    response.on_hover_text(format!(
        "{label}：{}",
        if *value { "已开启" } else { "已关闭" }
    ));
    changed
}

pub(super) fn boolean(ui: &mut egui::Ui, label: &str, value: &mut bool) -> bool {
    row(ui, label, |ui| toggle(ui, value, label))
}

pub(super) fn value(ui: &mut egui::Ui, label: &str, text: &str) {
    row(ui, label, |ui| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .text_style(egui::TextStyle::Small)
                    .color(SECONDARY_TEXT),
            )
            .truncate(),
        )
        .on_hover_text(text);
        false
    });
}

pub(super) fn reorder(ui: &mut egui::Ui) -> i8 {
    let mut direction = 0;
    if ui.small_button("↓").on_hover_text("下移").clicked() {
        direction = 1;
    }
    if ui.small_button("↑").on_hover_text("上移").clicked() {
        direction = -1;
    }
    direction
}

pub(super) fn empty(ui: &mut egui::Ui, text: &str) {
    let rect = ui.available_rect_before_wrap();
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        Typography::font_id(ui.ctx(), Typography::BODY),
        SECONDARY_TEXT,
    );
}
