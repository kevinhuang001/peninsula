use super::*;
use egui::{self, pos2, vec2, RawInput, Rect};
use peninsula_ui::assets::icons::Icons;
use peninsula_ui::renderer;

#[test]
fn expanded_long_lyric_paints_one_complete_unelided_line() {
    let lyric = "Keep the whole lyric visible all the way to the final note. ".repeat(4);
    let playback = Playback {
        session: "test".into(),
        track: super::super::Track {
            title: "Long lyric regression".into(),
            artist: "Test".into(),
            album: String::new(),
            duration: Some(180.0),
            file: None,
        },
        playing: true,
        controls: Default::default(),
        position: 1.0,
        rate: 1.0,
        observed: Instant::now(),
        audio_level: None,
        artwork: None,
    };
    let lyrics = Some(Ok(Some(std::sync::Arc::new(Lyrics::Synced(vec![
        super::super::lyrics::Line {
            at: 0.0,
            text: lyric.clone(),
        },
    ])))));
    let view = widget(&playback, lyrics.as_ref(), Some(0), false, false);
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let output = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(4096.0, 500.0))),
            ..Default::default()
        },
        |ctx| {
            let width =
                renderer::natural_content_width(ctx, &view.root, 4076.0, &icons).ceil() + 1.0;
            assert!(width > 600.0 && width < 4076.0, "width={width}");
            egui::CentralPanel::default().show(ctx, |ui| {
                renderer::show_widget(
                    ui,
                    Rect::from_min_size(pos2(10.0, 10.0), vec2(width, 200.0)),
                    &super::super::ExtensionId::builtin(super::super::WIDGET_ID),
                    &view,
                    &icons,
                    1.0,
                );
            });
        },
    );
    let galley = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == lyric => Some(&text.galley),
            _ => None,
        })
        .expect("lyric must be painted");
    assert_eq!(galley.rows.len(), 1);
    assert!(!galley.elided, "the final note must remain visible");
}
