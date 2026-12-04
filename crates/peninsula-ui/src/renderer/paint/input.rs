use super::primitives::ratio;
use crate::theme::palette::TextPalette;
use egui::{self, Id, Rect, Ui, UiBuilder};
use peninsula_contracts::Action;

pub(super) fn edit_text(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    key: &str,
    value: &str,
    hint: &str,
    masked: bool,
) -> Option<Action> {
    let mut value = value.to_owned();
    let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(rect));
    let response = child.add_sized(
        rect.size(),
        egui::TextEdit::singleline(&mut value)
            .id(id.with(key))
            .hint_text(egui::RichText::new(hint).color(TextPalette::DEFAULT.placeholder))
            .text_color(TextPalette::DEFAULT.primary)
            .char_limit(2048)
            .password(masked),
    );
    response.changed().then(|| Action::SetText {
        key: key.to_owned(),
        value,
    })
}

pub(super) fn slider_input(
    ui: &Ui,
    rect: Rect,
    id: Id,
    fraction: f32,
    label: &str,
    enabled: bool,
) -> (f32, bool) {
    let mut value = ratio(fraction);
    let Some(response) = ui.ctx().read_response(id) else {
        return (value, false);
    };

    if enabled && (response.drag_started() || response.clicked()) {
        response.request_focus();
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Slider, enabled, label));
    if !enabled {
        return (value, false);
    }

    let mut committed = false;
    if response.dragged() || response.drag_stopped() || response.clicked() {
        let preview_id = id.with("slider-preview");
        if let Some(position) = response.interact_pointer_pos() {
            value = ((position.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
            ui.data_mut(|data| data.insert_temp(preview_id, value));
        } else if let Some(preview) = ui.data(|data| data.get_temp::<f32>(preview_id)) {
            value = preview;
        }
        committed = response.clicked() || response.drag_stopped();
    }
    if response.has_focus() {
        let step = ui.input_mut(|input| {
            i32::from(input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight))
                - i32::from(input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft))
        });
        if step != 0 {
            value = (value + step as f32 * 0.01).clamp(0.0, 1.0);
            committed = true;
        }
    }
    (value, committed)
}
