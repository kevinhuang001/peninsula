use super::*;

#[test]
fn data_source_surface_respects_small_and_high_density_logical_viewports() {
    for [w, h] in [
        [360.0, 320.0],
        [560.0, 440.0],
        [790.0, 570.0],
        [1600.0, 1200.0],
    ] {
        let size = preferred_size([w, h]);
        assert!(size.x > 0.0 && size.x <= w);
        assert!(size.y > 0.0 && size.y <= h);
    }
}

#[test]
fn datasource_default_window_stays_narrow_with_readable_detail_width() {
    assert_eq!(preferred_size([1600.0, 1000.0]).x, 740.0);
    assert_eq!(DETAIL_WIDTH, 510.0);
    const { assert!(VIEW_WIDTH >= LEFT_WIDTH + COLUMN_GAP + DETAIL_WIDTH) };
}

#[test]
fn parameter_labels_are_drawn_at_the_left_edge() {
    let context = egui::Context::default();
    let mut label_rect = None;
    let output = context.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(500.0, 180.0),
            )),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    label_rect = Some(left_aligned_label(ui, "仓库所有者", 220.0));
                });
        },
    );
    let rect = label_rect.unwrap();
    let x = output
        .shapes
        .iter()
        .find_map(|shape| {
            let egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            (text.galley.job.text == "仓库所有者").then_some(text.pos.x)
        })
        .expect("input label text must be painted");
    assert!(
        (x - rect.left()).abs() <= 1.5,
        "label x={x}, row starts at {}",
        rect.left()
    );
}

#[test]
fn metric_values_share_one_background_without_per_row_frames() {
    let context = egui::Context::default();
    let mut bounds = None;
    let _ = context.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(540.0, 280.0),
            )),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let panel = form_surface(ui).show(ui, |ui| {
                        let issue = info_row(ui, "开放 Issue", "3 个", 13.0);
                        ui.separator();
                        let pr = info_row(ui, "开放 PR", "2 个", 13.0);
                        ui.separator();
                        let stars = info_row(ui, "Star 数", "4 个", 13.0);
                        (issue, pr, stars)
                    });
                    bounds = Some((panel.response.rect, panel.inner));
                });
        },
    );
    let (frame, (issue, pr, stars)) = bounds.unwrap();
    assert!(frame.contains(issue.center()));
    assert!(frame.contains(pr.center()));
    assert!(frame.contains(stars.center()));
    assert!(issue.bottom() < pr.top() && pr.bottom() < stars.top());
    assert!((issue.left() - pr.left()).abs() < 0.5);
    assert!((issue.width() - stars.width()).abs() < 0.5);
}

#[test]
fn detail_rows_fill_right_pane_and_keep_controls_inside() {
    // Logical point widths; the same geometry is used at all DPI scales.
    for width in [360.0, 540.0, 790.0, 1200.0] {
        let context = egui::Context::default();
        let mut geometry = None;
        let _ = context.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(width, 600.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        let available = ui.available_width();
                        let info = info_row(ui, "开放 Issue", "0 个", 13.0);
                        let mut control = egui::Rect::NOTHING;
                        let notification = runtime_row(ui, "通知提醒", |ui| {
                            control = ui.add_sized([50.0, 22.0], egui::Button::new("切换")).rect;
                        });
                        geometry = Some((available, info, notification, control));
                    });
            },
        );
        let (available, info, notification, control) = geometry.unwrap();
        assert!(
            (info.width() - available).abs() <= 5.0,
            "at {width} pt info width {} does not fill {available}",
            info.width(),
        );
        let expected_controls = available.min(470.0);
        assert!(
            (notification.width() - expected_controls).abs() <= 5.0,
            "at {width} pt setting row width {} should remain near {expected_controls}",
            notification.width(),
        );
        assert!(
            notification.contains(control.center()),
            "at {width} pt notification control is outside its row",
        );
        assert!(
            control.right() <= notification.right() + 1.0,
            "at {width} pt notification control overflows right edge",
        );
    }
}

#[test]
fn source_picker_stacks_below_the_compact_breakpoint() {
    for width in [320.0, 480.0, 619.0] {
        assert!(compact_layout(width));
    }
    for width in [620.0, 790.0, 1440.0] {
        assert!(!compact_layout(width));
        assert!(sidebar_width(width) <= LEFT_WIDTH);
        assert!(sidebar_width(width) + COLUMN_GAP < width);
    }
}
