use super::*;
use egui::{self, pos2, vec2, Rect};
use peninsula_ui::assets::icons::Icons;
use peninsula_ui::renderer;

#[test]
fn continuous_fill_matches_charge_at_capsule_and_prompt_sizes() {
    for scale in [1.0, 1.15] {
        for percent in [10, 50, 100] {
            let ctx = egui::Context::default();
            ctx.set_visuals(egui::Visuals::dark());
            let icons = Icons::load(&ctx);
            let metrics = PowerSnapshot {
                percent: Some(percent),
                external: Some(true),
                charging: percent < 100,
            };
            let view = WidgetView::new(
                battery_symbol(&metrics, scale, false),
                [28.0 * scale, 18.0 * scale],
            );
            let bounds = Rect::from_min_size(pos2(40.0, 40.0), vec2(28.0 * scale, 18.0 * scale));
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    renderer::show_widget(
                        ui,
                        bounds,
                        &ExtensionId::builtin(ID),
                        &view,
                        &icons,
                        1.0,
                    );
                });
            });
            if metrics.charging {
                let bolt = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Rect(rect) if rect.brush.is_some() => Some(rect.rect),
                        _ => None,
                    })
                    .next_back()
                    .expect("charging bolt must render");
                let center = bounds.min + vec2(12.5 * scale, 9.0 * scale);
                assert!(
                    bolt.center().distance(center) < 0.1,
                    "bolt must be centered in the cell: {bolt:?}"
                );
                assert!(bolt.height() >= 11.0 * scale);
            }
            let width = 18.0 * scale * f32::from(percent) / 100.0;
            assert!(
                output.shapes.iter().any(|shape| {
                    matches!(&shape.shape, egui::Shape::Rect(rect)
                    if (rect.rect.width() - width).abs() < 0.05
                    && (rect.rect.height() - 8.0 * scale).abs() < 0.05
                    && rect.fill.a() == 255)
                }),
                "charge fill must occupy {percent}% of the cell at scale {scale}"
            );
        }
    }
}
#[test]
fn full_charge_percentage_is_not_elided_at_measured_width() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let extension = BatteryExtension {
        snapshot: PowerSnapshot {
            percent: Some(100),
            external: Some(true),
            charging: false,
        },
        ..Default::default()
    };
    let views = extension.capsule_views();
    let view = &views[0];
    assert!(view.fit_width);
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        let width = (renderer::natural_content_width(ctx, &view.content, 4096.0, &icons) + 6.0)
            .ceil()
            .max(view.min_width);
        egui::CentralPanel::default().show(ctx, |ui| {
            let chip = Rect::from_min_size(pos2(40.0, 40.0), vec2(width, 28.0));
            renderer::show_capsule(
                ui,
                chip.shrink2(vec2(3.0, 0.0)),
                &view.id,
                &view.content,
                &icons,
                1.0,
            );
        });
    });
    let label = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == "100%" => Some(&text.galley),
            _ => None,
        })
        .expect("full percentage must render");
    assert!(!label.elided);
}
