use super::*;

#[test]
fn equalizer_changes_only_bar_heights_and_stops_with_reduced_motion() {
    use crate::renderer;
    use peninsula_contracts::view::*;
    use peninsula_contracts::ExtensionId;
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let draw = |time, playing, accent: Color32| {
        crate::theme::palette::install_accent_tokens(&ctx, [accent.r(), accent.g(), accent.b()]);
        let actual_accent = crate::theme::palette::accent_tokens(&ctx).accent;
        let output = ctx.run(
            egui::RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    renderer::show_capsule(
                        ui,
                        Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(32.0, 24.0)),
                        &ExtensionId::builtin("test/equalizer"),
                        &ViewNode::icon(
                            if playing {
                                "equalizer-playing"
                            } else {
                                "equalizer"
                            },
                            32.0,
                        )
                        .sized(Size::Fixed(32.0), Size::Fixed(24.0))
                        .color(ColorSpec::Accent),
                        &icons,
                        1.0,
                    );
                });
            },
        );
        output
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                egui::Shape::Rect(r) if r.fill == actual_accent => Some(r.rect),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let accent = Color32::from_rgb(195, 90, 208);
    let first = draw(0.0, true, accent);
    let next = draw(0.4, true, accent);
    assert_eq!(first.len(), 6);
    assert_ne!(first, next);
    assert!(first
        .iter()
        .zip(&next)
        .all(|(a, b)| a.width() == b.width() && a.center() == b.center()));
    let paused = draw(0.6, false, accent);
    assert_eq!(paused, draw(0.9, false, accent));
    renderer::set_reduced_motion(&ctx, true);
    assert_eq!(draw(1.0, true, accent), draw(1.4, true, accent));
    assert_eq!(draw(1.6, false, Color32::from_rgb(60, 130, 230)).len(), 6);
}
