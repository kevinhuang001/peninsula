use super::*;

#[test]
fn two_line_capsules_use_one_shared_font_and_content_fitted_width_rule() {
    let make = |top: &str, bottom: &str| {
        ViewNode::capsule(
            ViewNode::icon("chart", 16.0),
            ViewNode::column(
                vec![
                    ViewNode::text(top, TextStyle::default()),
                    ViewNode::text(bottom, TextStyle::default()),
                ],
                Flow {
                    gap: Some(0.0),
                    ..Default::default()
                },
            ),
            CapsuleLayout {
                content_size: SizeSpec {
                    width: Size::Auto,
                    ..Default::default()
                },
                leading_size: [18.0, 18.0],
                ..Default::default()
            },
        )
    };
    let one_line = ViewNode::capsule(
        ViewNode::icon("chart", 16.0),
        ViewNode::text("Issue: 3 个", TextStyle::default()),
        CapsuleLayout::default(),
    );
    assert!(!is_multiline_capsule(&one_line));
    let network = make("下行 18 KB/s", "上行 2 KB/s");
    let repository = make("peninsula", "Issue: 3 个");
    assert!(is_multiline_capsule(&network));
    assert!(is_multiline_capsule(&repository));
    let initial = CapsuleTextAppearance {
        size: 15.0,
        color: None,
    };
    assert_eq!(fitted_capsule_appearance(&one_line, initial).size, 15.0);
    assert!(fitted_capsule_appearance(&network, initial).size < initial.size);
    assert_eq!(
        fitted_capsule_appearance(&network, initial).size,
        fitted_capsule_appearance(&repository, initial).size,
    );
    with_ui(|ui, icons| {
        let shorter =
            capsule_content_width(ui.ctx(), &make("repo", "Issue: 3 个"), 1200.0, icons, 15.0);
        let longer = capsule_content_width(
            ui.ctx(),
            &make("longer-repository-name", "Issue: 3 个"),
            1200.0,
            icons,
            15.0,
        );
        assert!(
            longer > shorter + 12.0,
            "two-line widths must follow their actual content"
        );
    });
}

#[test]
fn capsule_preserves_independent_regions_and_draws_a_center_overlay() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(92.0, 32.0));
    let ring = ViewNode::ring(0.5, "", 24.0, 2.0, 0.6667).color(ColorSpec::Info);
    let heading = "A heading that wraps and should be ellipsized".repeat(3);
    let node = ViewNode::capsule(
        ViewNode::new(Node::Stack(
            [Align::Center; 2],
            vec![ring, ViewNode::text("Go", TextStyle::default())],
        ))
        .sized(Size::Fixed(24.0), Size::Fixed(24.0)),
        ViewNode::text(
            &heading,
            TextStyle {
                wrap: true,
                max_lines: Some(1),
                align: Align::Start,
                ..Default::default()
            },
        ),
        CapsuleLayout {
            leading_size: [45.0, 26.0],
            leading_max_size: [Some(26.0), None],
            padding: [2.0, 2.0, 4.0, 2.0],
            gap: 5.0,
            height: Size::Fixed(32.0),
            ..Default::default()
        },
    );
    let decoded = serde_json::from_str::<ViewNode>(&serde_json::to_string(&node).unwrap()).unwrap();
    assert_eq!(decoded, node);
    let output = ctx.run(RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            show_capsule(
                ui,
                rect,
                &ExtensionId::builtin("test.capsule"),
                &node,
                &icons,
                1.0,
            );
        });
    });
    let find_text = |value: &str| {
        output
            .shapes
            .iter()
            .enumerate()
            .find_map(|(index, clipped)| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.job.text == value => {
                    Some((index, text, clipped.clip_rect))
                }
                _ => None,
            })
            .unwrap()
    };
    let (label_index, label, leading_clip) = find_text("Go");
    let (_, title, content_clip) = find_text(&heading);
    let center = label.pos + label.galley.rect.center().to_vec2();
    let ring_center = output.shapes[..label_index]
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Path(path) if path.closed => {
                Some(Rect::from_points(&path.points).center())
            }
            _ => None,
        })
        .unwrap();
    assert!((center - ring_center).length() < 1.0);
    assert!((ring_center.y - rect.center().y).abs() < 0.1);
    assert!(leading_clip.right() + 5.0 <= content_clip.left());
    assert!(content_clip.right() <= rect.right() - 4.0);
    assert!(title.galley.elided);
    assert_eq!(title.galley.rows.len(), 1);
}

#[test]
fn capsule_centers_its_leading_and_content_together_in_wide_chips() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let bounds = Rect::from_min_size(pos2(20.0, 20.0), vec2(360.0, 28.0));
    let marker = Color32::from_rgb(35, 178, 220);
    let mut leading = spacer(Size::Fixed(24.0), Size::Fixed(24.0));
    leading.style.normal.background = Some(ColorSpec::rgb(35, 178, 220));
    let label = "Short lyric";
    let node = ViewNode::capsule(
        leading,
        ViewNode::text(
            label,
            TextStyle {
                align: Align::Start,
                ..Default::default()
            },
        ),
        CapsuleLayout {
            gap: 5.0,
            ..Default::default()
        },
    );
    let output = ctx.run(RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            show_capsule(
                ui,
                bounds,
                &ExtensionId::builtin("test.centered-capsule"),
                &node,
                &icons,
                1.0,
            );
        });
    });

    let mut icon = None;
    let mut text = None;
    for clipped in &output.shapes {
        match &clipped.shape {
            egui::Shape::Rect(rect) if rect.fill == marker => icon = Some(rect.rect),
            egui::Shape::Text(shape) if shape.galley.job.text == label => {
                text = Some(shape.galley.rect.translate(shape.pos.to_vec2()));
                assert!(!shape.galley.elided);
            }
            _ => {}
        }
    }
    let (icon, text) = (icon.unwrap(), text.unwrap());
    assert_eq!(icon.width(), 24.0);
    assert!((text.left() - icon.right() - 5.0).abs() < 0.5);
    assert!(((icon.left() + text.right()) * 0.5 - bounds.center().x).abs() < 0.5);
}

#[test]
fn capsule_can_anchor_its_leading_and_center_short_content_across_the_chip() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(360.0, 28.0));
    let marker = Color32::from_rgb(45, 156, 210);
    let mut leading = spacer(Size::Fixed(24.0), Size::Fixed(24.0));
    leading.style.normal.background = Some(ColorSpec::rgb(45, 156, 210));
    let draw = |text: &str| {
        let node = ViewNode::capsule(
            leading.clone(),
            ViewNode::text(text, TextStyle::default()),
            CapsuleLayout {
                width: Size::Fill(1.0),
                content_size: SizeSpec::default(),
                content_align: Align::Center,
                ..Default::default()
            },
        );
        ctx.run(RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                show_capsule(
                    ui,
                    rect,
                    &ExtensionId::builtin("test.lyric-alignment"),
                    &node,
                    &icons,
                    1.0,
                );
            });
        })
    };

    for (lyric, short) in [
        ("Short lyric".to_owned(), true),
        ("A longer lyric ".repeat(25), false),
    ] {
        let output = draw(&lyric);
        let icon = output
            .shapes
            .iter()
            .find_map(|item| match &item.shape {
                egui::Shape::Rect(shape) if shape.fill == marker => Some(shape.rect),
                _ => None,
            })
            .unwrap();
        let (label, clip) = output
            .shapes
            .iter()
            .find_map(|item| match &item.shape {
                egui::Shape::Text(shape) if shape.galley.job.text == lyric => {
                    Some((shape, item.clip_rect))
                }
                _ => None,
            })
            .unwrap();
        assert_eq!(icon.left(), rect.left());
        assert!(clip.left() >= icon.right() + CapsuleLayout::default().gap);
        assert!(clip.right() <= rect.right());
        if short {
            let center = label.pos.x + label.galley.rect.center().x;
            assert!((center - rect.center().x).abs() < 0.5);
            assert!(!label.galley.elided);
        } else {
            assert_eq!(clip.right(), rect.right());
            assert!(label.galley.elided);
        }
    }
}

#[test]
fn motion_transforms_paint_without_moving_capsule_regions_and_reduced_motion_is_static() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(70.0, 28.0));
    let color = ColorSpec::rgb(47, 176, 200);
    let mut tile = spacer(Size::Fixed(10.0), Size::Fixed(10.0));
    tile.style.normal.background = Some(color);
    let motion = tile.motion(Motion {
        duration_ms: 100,
        tracks: vec![
            MotionTrack::new(MotionProperty::TranslateX, &[(0, 0.0), (100, 12.0)]),
            MotionTrack::new(MotionProperty::Rotation, &[(0, 0.0), (100, 1.0)]),
        ],
        ..Default::default()
    });
    let node = ViewNode::capsule(
        motion,
        ViewNode::text("status", TextStyle::default()),
        CapsuleLayout {
            leading_size: [24.0, 24.0],
            ..Default::default()
        },
    );
    let render = |time| {
        ctx.run(
            RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show_capsule(
                        ui,
                        rect,
                        &ExtensionId::builtin("test.motion"),
                        &node,
                        &icons,
                        1.0,
                    );
                });
            },
        )
    };
    let resting = render(0.0);
    let moving = render(0.1);
    let label = |output: &egui::FullOutput| {
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.job.text == "status" => Some(text.pos),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(label(&resting), label(&moving));
    let tile_rect = |output: &egui::FullOutput| {
        output
            .shapes
            .iter()
            .find_map(|entry| match &entry.shape {
                egui::Shape::Rect(shape) if shape.fill == Color32::from_rgb(47, 176, 200) => {
                    Some(shape.rect)
                }
                _ => None,
            })
            .unwrap()
    };
    let leading_right = tile_rect(&resting).center().x + 12.0;
    assert!(moving.shapes.iter().any(|entry| {
        matches!(&entry.shape, egui::Shape::Vec(shapes) if shapes.iter().any(|shape| matches!(shape, egui::Shape::Mesh(_))))
            && entry.clip_rect.right() <= leading_right
    }));
    set_reduced_motion(&ctx, true);
    let reduced = render(0.2);
    assert_eq!(tile_rect(&resting), tile_rect(&reduced));
}
