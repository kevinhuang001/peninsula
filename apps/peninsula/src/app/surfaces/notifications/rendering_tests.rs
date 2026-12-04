use peninsula_contracts::{
    ExtensionId, NotificationCenterItemView, NotificationKey, NOTIFICATION_CENTER_ID,
};
use peninsula_core::notifications::{widget_view, NotificationCenterEntry};

const CAPSULE_BOTTOM: f32 = 15.0;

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
fn title_and_body_have_distinct_lines_in_a_full_notification_row() {
    use eframe::egui::{self, pos2, vec2, Rect};
    let ctx = egui::Context::default();
    let icons = peninsula_ui::assets::icons::Icons::load(&ctx);
    let mut entry = entry(1);
    entry.view.title = "AAPL 价格提醒".into();
    entry.view.body = "AAPL 当前价格 $342.56，已满足价格提醒条件".into();
    let view = widget_view(&[entry], 0);
    let out = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            peninsula_ui::renderer::show_widget(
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
    let icons = peninsula_ui::assets::icons::Icons::load(&ctx);
    let body = vec2(
        view.preferred_size[0],
        view.preferred_size[1] - CAPSULE_BOTTOM,
    );
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            peninsula_ui::renderer::show_widget(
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
