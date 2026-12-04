use super::*;
use peninsula_contracts::view::*;
use peninsula_contracts::ExtensionId;

#[test]
fn long_lyric_measures_with_fonts_and_exceeds_old_capsule_limit() {
    let context = egui::Context::default();
    super::super::fonts::install(&context);
    let icons = Icons::load(&context);
    // Exercise host layout with a Capsule ID registered on every platform;
    // the music extension itself is intentionally unavailable on macOS.
    let id = ExtensionId::builtin("builtin.calendar/time");
    let view = CapsuleView {
        id: id.clone(),
        source_extension_id: id.clone(),
        content: ViewNode::capsule(
            ViewNode::icon("speaker-playing", 16.0),
            ViewNode::text(
                "♪把这一整句长长的歌词完整地显示出来，直到最后一个音符也不会省略♪".repeat(3),
                TextStyle {
                    font_size: FontSize::Relative(0.9167),
                    ..Default::default()
                },
            ),
            CapsuleLayout {
                leading_size: [16.0, 20.0],
                ..Default::default()
            },
        ),
        visibility: Default::default(),
        min_width: 360.0,
        preferred_width: 360.0,
        fit_width: true,
        priority: 0,
        tooltip: None,
    };
    let mut preferences = AppPreferences::default();
    preferences.set_enabled(&id, true);
    let _ = context.run(egui::RawInput::default(), |context| {
        let measured = measure_views(context, [&view], &icons, preferences.capsule_text_size);
        let references = [&measured[0]];
        let capsule = width(&preferences, &measured);
        assert!(capsule > 600.0);
        assert_eq!(
            fitted_widths(&references, capsule)[0],
            measured[0].preferred_width
        );
        let natural = renderer::content_width(context, &view.content, 16_384.0, &icons);
        assert!(measured[0].preferred_width >= natural + 6.0);
        let large = measure_views(context, [&view], &icons, 18.0);
        assert!(large[0].preferred_width > measured[0].preferred_width);
        let mut short = view.clone();
        let Node::Capsule(capsule) = &mut short.content.kind else {
            unreachable!("lyric fixture is a Capsule node");
        };
        capsule.content = ViewNode::text("♪短句♪", Default::default());
        let short = measure_views(context, [&short], &icons, preferences.capsule_text_size);
        assert_eq!(short[0].preferred_width, 360.0);
        assert_eq!(short[0].min_width, 360.0);
        assert_eq!(width(&preferences, &short), 360.0 + HORIZONTAL_PADDING);
    });
}
