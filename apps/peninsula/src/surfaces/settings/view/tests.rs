#[path = "configuration_tests.rs"]
mod configuration;
#[path = "geometry_tests.rs"]
mod geometry;
#[path = "navigation_tests.rs"]
mod navigation;

use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};
use peninsula_contracts::SettingValue;

fn frame(
    ctx: &egui::Context,
    view: &mut SettingsView,
    prefs: &mut AppPreferences,
    events: Vec<Event>,
) -> egui::FullOutput {
    ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                egui::vec2(SettingsView::WIDTH + 40.0, 480.0),
            )),
            events,
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                view.show(ui, bounds(), prefs);
            });
        },
    )
}
fn bounds() -> Rect {
    Rect::from_min_size(Pos2::ZERO, egui::vec2(SettingsView::WIDTH, 440.0))
}
fn text_rect(output: &egui::FullOutput, value: &str) -> Rect {
    output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == value => {
                Some(Rect::from_min_size(t.pos, t.galley.size()))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing label: {value}"))
}
fn toggle_for(output: &egui::FullOutput, label: &str) -> Rect {
    let label = text_rect(output, label);
    output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Rect(r)
                if (r.rect.width() - 32.0).abs() < 0.5
                    && (r.rect.height() - 18.0).abs() < 0.5
                    && r.rect.center().x > label.right()
                    && (r.rect.center().y - label.center().y).abs() < 2.0 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .expect("form control must be to the right of its label")
}
fn click(ctx: &egui::Context, view: &mut SettingsView, prefs: &mut AppPreferences, point: Pos2) {
    frame(ctx, view, prefs, vec![Event::PointerMoved(point)]);
    for pressed in [true, false] {
        frame(
            ctx,
            view,
            prefs,
            vec![Event::PointerButton {
                pos: point,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
}
