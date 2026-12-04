use super::*;

#[test]
fn progress_ring_strokes_fit_their_clip_bounds_at_each_display_scale() {
    for scale in [1.0, 1.5, 2.0] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        let icons = Icons::load(&ctx);
        let rect = Rect::from_min_size(pos2(20.0, 20.0), Vec2::splat(70.0));
        let view = WidgetView::new(ViewNode::ring(0.82, "", 70.0, 4.0, 14.0), [70.0; 2]);
        let output = ctx.run(RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                show_widget(
                    ui,
                    rect,
                    &ExtensionId::builtin("test.ring"),
                    &view,
                    &icons,
                    1.0,
                );
            });
        });
        let paths: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Path(path) => Some(path),
                _ => None,
            })
            .collect();
        assert_eq!(paths.len(), 2);
        assert!(paths[0].closed);
        assert!(!paths[1].closed);
        for path in paths {
            for point in &path.points {
                let outer_radius = point.distance(rect.center())
                    + path.stroke.width * 0.5
                    + 0.5 / ctx.pixels_per_point();
                assert!(outer_radius <= rect.width() * 0.5 + 0.001);
            }
            assert!(path
                .points
                .windows(2)
                .all(|points| points[0].distance(points[1]) * ctx.pixels_per_point() <= 2.01));
        }
    }
}

#[test]
fn serializable_tree_renders_inherited_custom_color_with_ancestor_opacity() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let rgba = ColorSpec::Rgba {
        r: 28,
        g: 183,
        b: 235,
        a: 160,
    };
    let mut root = ViewNode::new(Node::Container(Box::new(ViewNode::text(
        "visible",
        TextStyle::default(),
    ))))
    .color(rgba);
    root.style.normal.opacity = Some(0.5);
    let view = WidgetView::new(root, [100.0, 60.0]);
    let decoded: WidgetView = serde_json::from_str(&serde_json::to_string(&view).unwrap()).unwrap();
    assert_eq!(decoded, view);
    let output = ctx.run(RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let mut renderer = Renderer::new(ui, &icons);
            let color = renderer.theme.color(ui, rgba);
            assert_eq!(color, Color32::from_rgba_unmultiplied(28, 183, 235, 160));
            renderer.paint_root(
                ui,
                Rect::from_min_size(pos2(30.0, 30.0), vec2(100.0, 60.0)),
                &decoded.root,
                1.0,
            );
        });
    });
    assert!(output.shapes.iter().any(|clipped| match &clipped.shape {
        egui::Shape::Text(shape) =>
            shape.fallback_color
                == Color32::from_rgba_unmultiplied(28, 183, 235, 160).linear_multiply(0.5),
        _ => false,
    }));
}

#[test]
fn text_roles_do_not_change_when_accent_changes() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let read = |accent| {
        crate::theme::palette::install_accent_tokens(&ctx, accent);
        let colors = Cell::new(None);
        let _ = ctx.run(RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let theme = Renderer::new(ui, &icons).theme;
                colors.set(Some([
                    theme.color(ui, ColorSpec::PrimaryText),
                    theme.color(ui, ColorSpec::DisabledText),
                    theme.color(ui, ColorSpec::Accent),
                    theme.color(ui, ColorSpec::rgb(24, 89, 146)),
                ]));
            });
        });
        colors.get().unwrap()
    };
    let blue = read([37, 87, 156]);
    let violet = read([109, 69, 160]);
    assert_eq!(blue[0], violet[0]);
    assert_eq!(blue[1], violet[1]);
    assert_ne!(blue[2], violet[2]);
    assert_eq!(blue[3], violet[3]);
}

#[test]
fn semantic_text_uses_the_dark_palette() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let _ = ctx.run(RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let theme = Renderer::new(ui, &icons).theme;
            let text = TextPalette::DEFAULT;
            for (role, expected) in [
                (ColorSpec::PrimaryText, text.primary),
                (ColorSpec::SecondaryText, text.secondary),
                (ColorSpec::MutedText, text.muted),
                (ColorSpec::DisabledText, text.disabled),
                (ColorSpec::PlaceholderText, text.placeholder),
                (ColorSpec::Success, text.success),
                (ColorSpec::Warning, text.warning),
                (ColorSpec::Danger, text.danger),
                (ColorSpec::Info, text.info),
                (ColorSpec::Cyan, text.cyan),
                (ColorSpec::Violet, text.violet),
            ] {
                assert_eq!(theme.color(ui, role), expected);
            }
        });
    });
}

#[test]
fn sprite_uses_atlas_frames_and_respects_the_reduced_motion_preference() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let atlas = ctx.load_texture(
        "test.sprite-atlas",
        egui::ColorImage::new([16, 256], Color32::WHITE),
        egui::TextureOptions::NEAREST,
    );
    register_image(&ctx, "test.sprite-atlas", atlas);
    let node = ViewNode::new(Node::SpriteSequence(SpriteSequence {
        frames: vec![
            SpriteFrame {
                asset: "test.sprite-atlas".into(),
                duration_ms: 100,
                uv: [0.0, 0.0, 1.0, 0.0625],
            },
            SpriteFrame {
                asset: "test.sprite-atlas".into(),
                duration_ms: 100,
                uv: [0.0, 0.0625, 1.0, 0.125],
            },
        ],
        speed: 1.0,
        trigger: Trigger::Always,
        playback: Playback::Running,
        repeat: Repeat::Once,
        delay_ms: 0,
        gap_ms: 0,
    }))
    .sized(Size::Fixed(24.0), Size::Fixed(24.0));
    let draw = |time| {
        ctx.run(
            RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show_capsule(
                        ui,
                        Rect::from_min_size(pos2(20.0, 20.0), Vec2::splat(24.0)),
                        &ExtensionId::builtin("test.sprite"),
                        &node,
                        &icons,
                        1.0,
                    );
                });
            },
        )
        .shapes
        .into_iter()
        .find_map(|entry| match entry.shape {
            egui::Shape::Rect(rect) => rect.brush.map(|brush| brush.uv),
            _ => None,
        })
        .unwrap()
    };
    assert_eq!(draw(0.0).top(), 0.0);
    assert_eq!(draw(0.125).top(), 0.0625);
    assert_eq!(draw(1.0).top(), 0.0625);
    set_reduced_motion(&ctx, true);
    assert_eq!(draw(1.25).top(), 0.0);
}

#[test]
fn host_svg_style_and_image_fit_render_from_registered_assets() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(30.0, 24.0));
    let asset = "test/colored-svg";
    register_svg(
        &ctx,
        asset,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 24" fill="none" stroke="currentColor"><rect x="5" y="5" width="38" height="14"/></svg>"#,
    );
    let mut node = ViewNode::new(Node::Svg {
        asset: asset.into(),
        svg_style: SvgStyle {
            fit: ImageFit::Cover,
            fill: Some(ColorSpec::rgb(100, 150, 210)),
            stroke: Some(ColorSpec::rgb(224, 190, 86)),
            stroke_width: Some(2.0),
        },
    })
    .sized(Size::Fixed(30.0), Size::Fixed(24.0));
    node.style.normal.corner_radius = Some(3.0);
    let output = ctx.run(RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            show_capsule(
                ui,
                rect,
                &ExtensionId::builtin("test.svg"),
                &node,
                &icons,
                1.0,
            );
        });
    });
    assert!(output.shapes.iter().any(|entry| {
        matches!(&entry.shape, egui::Shape::Rect(shape)
            if shape.rect == rect && shape.corner_radius.nw == 3
                && shape.brush.as_ref().is_some_and(|brush| brush.uv.left() > 0.0))
    }));
    let test_color = Color32::from_rgb(100, 150, 210);
    assert!(output.textures_delta.set.iter().any(|(_, delta)| {
        let egui::ImageData::Color(image) = &delta.image else {
            return false;
        };
        image.pixels.contains(&test_color)
    }));
}

#[test]
fn small_svg_uses_target_physical_size_and_antialiased_edges_at_fractional_dpi() {
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.5);
    let icons = Icons::load(&ctx);
    let source = ExtensionId::builtin("test.smooth-clock");
    let node = ViewNode::svg(
        r#"inline:<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="1.3" stroke-linecap="round"><circle cx="12" cy="12" r="10"/><path d="M12 12L12 5M12 12L17 12"/></svg>"#,
        18.0,
    );
    let mut physical_size = 0;
    let output = ctx.run(RawInput::default(), |ctx| {
        physical_size = (18.0 * ctx.pixels_per_point()).ceil() as usize;
        egui::CentralPanel::default().show(ctx, |ui| {
            show_capsule(
                ui,
                Rect::from_min_size(pos2(30.0, 30.0), vec2(18.0, 18.0)),
                &source,
                &node,
                &icons,
                1.0,
            );
        });
    });
    assert!(output.textures_delta.set.iter().any(|(_, delta)| {
        let egui::ImageData::Color(image) = &delta.image else {
            return false;
        };
        image.size == [physical_size, physical_size]
            && image.pixels.iter().any(|p| p.a() > 0 && p.a() < 255)
    }));
}
