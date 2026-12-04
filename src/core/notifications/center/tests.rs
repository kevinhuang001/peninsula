use super::*;
use crate::contracts::ExtensionId;

fn entry(number: usize) -> NotificationCenterEntry {
    NotificationCenterEntry {
        key: NotificationKey {
            source_extension_id: ExtensionId::builtin("builtin.test/notifications"),
            notification_id: number.to_string(),
        },
        view: NotificationCenterItemView {
            title: format!("通知 {number}"),
            body: format!("内容 {number}"),
            icon: None,
        },
    }
}

#[test]
fn empty_center_has_bottom_cleanup_without_an_active_action() {
    let Node::Column(_, children) = widget_view(&[], 0).root.kind else {
        panic!("expected column");
    };
    let Node::Column(_, empty) = &children[0].kind else {
        panic!("expected empty state");
    };
    assert!(matches!(empty[1].kind, Node::Text { ref text, .. } if text == "没有通知"));
    let Node::Row(_, footer) = &children[1].kind else {
        panic!("expected footer");
    };
    assert!(matches!(&footer.last().unwrap().kind, Node::Control {
        enabled: false, action: Action::Custom(id), ..
    } if id == "core.notifications.clear_all"));
}

#[test]
fn pagination_keeps_actions_reachable_in_groups_of_eight() {
    let entries: Vec<_> = (1..=9).map(entry).collect();
    for (page, expected) in [&entries[..8], &entries[8..]].into_iter().enumerate() {
        let view = widget_view(&entries, page);
        if page > 0 {
            assert!(view.preferred_size[1] < widget_view(&entries, 0).preferred_size[1]);
        }
        let Node::Column(_, children) = view.root.kind else {
            panic!("expected column");
        };
        let Node::Scroll(ScrollAxes::Vertical, list) = &children[0].kind else {
            panic!("expected scrollable list");
        };
        let Node::Column(_, rows) = &list.kind else {
            panic!("expected rows");
        };
        assert_eq!(rows.len(), expected.len());
        for (node, entry) in rows.iter().zip(expected) {
            let id = entry.key.stable_id();
            let Node::Row(_, parts) = &node.kind else {
                panic!("expected row");
            };
            assert!(
                matches!(&parts[0].kind, Node::ActionArea { action: Action::Select(key), .. } if *key == id)
            );
            assert!(
                matches!(&parts[1].kind, Node::Control { action: Action::Custom(key), .. } if *key == format!("core.notifications.acknowledge:{id}"))
            );
        }
        let Node::Row(_, footer) = &children[1].kind else {
            panic!("expected footer");
        };
        assert!(
            matches!(&footer[0].kind, Node::Control { enabled, .. } if *enabled == (page == 1))
        );
        assert!(
            matches!(&footer[2].kind, Node::Control { enabled, .. } if *enabled == (page == 0))
        );
        assert_eq!(footer[0].size.width, Size::Fixed(44.0));
    }
}

#[test]
fn notification_rows_are_compact_but_preserve_two_lines() {
    assert!((46.0..=50.0).contains(&ROW_HEIGHT));
    assert!(ROW_GAP <= 4.0);
    let view = widget_view(&[entry(1), entry(2), entry(3)], 0);
    let expected = (ROW_HEIGHT * 3.0 + ROW_GAP * 2.0) + FOOTER_GAP + FOOTER_HEIGHT + CAPSULE_BOTTOM;
    assert_eq!(view.preferred_size[1], expected.max(MIN_HEIGHT));
}

#[test]
fn title_and_body_have_distinct_lines_in_a_full_notification_row() {
    use eframe::egui::{self, pos2, vec2, Rect};
    let ctx = egui::Context::default();
    let icons = crate::app::icons::Icons::load(&ctx);
    let mut entry = entry(1);
    entry.view.title = "AAPL 价格提醒".into();
    entry.view.body = "AAPL 当前价格 $342.56，已满足价格提醒条件".into();
    let view = widget_view(&[entry], 0);
    let out = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            crate::ui::renderer::show_widget(
                ui,
                Rect::from_min_size(
                    pos2(20.0, 20.0),
                    vec2(
                        view.preferred_size[0],
                        view.preferred_size[1] - CAPSULE_BOTTOM,
                    ),
                ),
                &ExtensionId::builtin(NOTIFICATION_CENTER_ID),
                &view,
                &icons,
                1.0,
            );
        });
    });
    let positions: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|shape| {
            let egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            (text.galley.job.text.starts_with("AAPL")).then_some((
                text.galley.job.text.clone(),
                text.pos.y,
                text.galley.size().y,
            ))
        })
        .collect();
    assert_eq!(
        positions.len(),
        2,
        "the full title and body must both be rendered"
    );
    assert!(
        positions[0].1 + positions[0].2 <= positions[1].1 + 1.0,
        "title must end before body starts: {positions:?}"
    );
}

#[test]
fn a_full_page_renders_eight_rows_above_the_footer() {
    use eframe::egui::{self, pos2, vec2, Rect};
    let entries: Vec<_> = (1..=9).map(entry).collect();
    let view = widget_view(&entries, 0);
    let ctx = egui::Context::default();
    let icons = crate::app::icons::Icons::load(&ctx);
    let body = vec2(
        view.preferred_size[0],
        view.preferred_size[1] - CAPSULE_BOTTOM,
    );
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            crate::ui::renderer::show_widget(
                ui,
                Rect::from_min_size(pos2(16.0, 16.0), body),
                &ExtensionId::builtin(NOTIFICATION_CENTER_ID),
                &view,
                &icons,
                1.0,
            );
        });
    });
    let y = |label: &str| {
        output.shapes.iter().find_map(|shape| {
            let egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            (text.galley.job.text == label).then_some(text.pos.y)
        })
    };
    let last_row = y("通知 8").expect("eighth notification should render");
    assert!(y("全部清理").expect("footer should render") > last_row);
    assert!(y("通知 9").is_none());
}
