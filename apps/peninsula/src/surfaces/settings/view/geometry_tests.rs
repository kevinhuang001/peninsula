use super::*;

#[test]
fn every_menu_keeps_its_bordered_navigation_and_content_panels() {
    for section in Section::ALL {
        let ctx = egui::Context::default();
        let mut prefs = AppPreferences::default();
        let mut view = SettingsView {
            section,
            ..Default::default()
        };
        let output = frame(&ctx, &mut view, &mut prefs, vec![]);
        let panels = Panels::new(
            bounds(),
            matches!(
                section,
                Section::Extensions
                    | Section::Capsule
                    | Section::Components
                    | Section::Notifications
            ),
        );
        for rect in [Some(panels.navigation), panels.plugins, Some(panels.form)]
            .into_iter()
            .flatten()
        {
            assert!(output.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.rect == rect && r.stroke.color == BORDER && r.stroke.width >= 1.0)));
        }
    }
}

#[test]
fn settings_panels_stay_ordered_on_narrow_and_wide_monitors() {
    for width in [360.0, 440.0, 560.0, 680.0, 1100.0] {
        for extra_column in [false, true] {
            let layout = Panels::new(
                Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 700.0)),
                extra_column,
            );
            assert!(layout.navigation.is_positive());
            assert!(layout.form.is_positive());
            assert!(layout.navigation.right() < layout.form.left());
            if let Some(plugins) = layout.plugins {
                assert!(plugins.is_positive());
                assert!(layout.navigation.right() < plugins.left());
                assert!(plugins.right() < layout.form.left());
            }
            assert!(layout.form.right() <= width);
        }
    }
}

#[test]
fn settings_width_uses_available_viewport_not_double_monitor_limit() {
    let ctx = egui::Context::default();
    let prefs = AppPreferences::default();
    for width in [480.0, 600.0, 800.0, 1280.0] {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 800.0))),
                ..Default::default()
            },
            |ctx| {
                let view = SettingsView {
                    section: Section::Notifications,
                    ..Default::default()
                };
                let actual = view.width(ctx, &prefs);
                assert!(actual <= width * 0.96 + 0.1);
                assert!(actual > 0.0);
                // A naturally sized panel should not expand to fill a 1280pt
                // monitor merely because the viewport is large.
                if width >= 800.0 {
                    assert!(actual >= 380.0);
                }
            },
        );
    }
}

#[test]
fn settings_columns_and_font_height_are_stable_at_multiple_dpi_scales() {
    for pixels_per_point in [1.0, 1.25, 1.5, 2.0, 3.0] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(pixels_per_point);
        peninsula_ui::theme::typography::Typography::install(
            &ctx,
            peninsula_ui::theme::typography::TextScale::ExtraLarge,
        );
        let prefs = AppPreferences::default();
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 750.0))),
                ..Default::default()
            },
            |ctx| {
                let view = SettingsView {
                    section: Section::Notifications,
                    ..Default::default()
                };
                let width = view.width(ctx, &prefs);
                let layout = Panels::new(
                    Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 750.0)),
                    true,
                );
                assert!(layout.form.is_positive(), "DPI scale: {pixels_per_point}");
                assert!(layout.plugins.unwrap().right() < layout.form.left());
                assert!(navigation_row_height(ctx) >= 40.0);
            },
        );
    }
}

#[test]
fn settings_height_grows_with_content_before_host_applies_the_screen_limit() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let mut view = SettingsView::default();
    frame(&ctx, &mut view, &mut prefs, vec![]);
    let general = view.extra_height(&ctx, &prefs);
    view.section = Section::Extensions;
    let extensions = view.extra_height(&ctx, &prefs);
    view.section = Section::Capsule;
    view.capsule_section = CapsuleSection::CapsuleSwitch;
    let capsule = view.extra_height(&ctx, &prefs);
    assert!(extensions >= general);
    assert!(capsule >= general);
    assert!(general >= 8.0 * 40.0 + 49.0);
    assert!(general < 600.0);
}

#[test]
fn settings_width_follows_the_selected_content_and_screen_limit() {
    let ctx = egui::Context::default();
    let prefs = AppPreferences::default();
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1400.0, 900.0))),
            ..Default::default()
        },
        |ctx| {
            let general = SettingsView::default().width(ctx, &prefs);
            let quiet = SettingsView {
                section: Section::QuietHours,
                ..Default::default()
            }
            .width(ctx, &prefs);
            assert!(general < 680.0);
            assert!(quiet < 680.0);
            let id = ExtensionId::builtin("builtin.calendar");
            let view = SettingsView {
                section: Section::Extensions,
                selected: Some(id.clone()),
                ..Default::default()
            };
            let normal = view.width(ctx, &prefs);
            let mut longer = prefs.clone();
            let page = longer
                .pages
                .iter_mut()
                .find(|page| page.descriptor.id == id)
                .unwrap();
            page.descriptor.settings[0].description =
                "A much longer setting description that requires more room for the control".into();
            assert_eq!(view.width(ctx, &longer), normal);
            assert!(view.width(ctx, &longer) <= ctx.screen_rect().width() * 0.96);
        },
    );
}

#[test]
fn nested_settings_children_preserve_input_focus_stroke_edges() {
    let ctx = egui::Context::default();
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(500.0, 300.0))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let rect = Rect::from_min_size(Pos2::new(50.0, 50.0), egui::vec2(250.0, 90.0));
                let nested = child(ui, rect, "focus-clip-test");
                assert!(nested.clip_rect().left() < rect.left() - 1.0);
                assert!(nested.clip_rect().right() > rect.right() + 1.0);
            });
        },
    );
}

#[test]
fn all_settings_rows_use_a_consistent_core_card_frame() {
    let ctx = egui::Context::default();
    let mut input_rect = Rect::NOTHING;
    let mut toggle_rect = Rect::NOTHING;
    let mut text = String::from("example");
    let mut flag = false;
    let output = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 300.0))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                input_rect = ui.available_rect_before_wrap();
                forms::row(ui, "输入", |ui| {
                    ui.add_sized([100.0, 22.0], egui::TextEdit::singleline(&mut text))
                        .changed()
                });
                toggle_rect = ui.available_rect_before_wrap();
                forms::boolean(ui, "开关", &mut flag);
            });
        },
    );
    let row_border = |r: Rect| {
        output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Rect(rect)
            if rect.stroke.color == BORDER
                && (rect.rect.left() - r.left()).abs() <= 2.0
                && rect.rect.width() > 250.0
                && (rect.rect.top() - r.top()).abs() <= 1.0)
        })
    };
    assert!(row_border(input_rect));
    assert!(row_border(toggle_rect));
}
