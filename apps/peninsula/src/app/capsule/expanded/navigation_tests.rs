use super::*;
use egui::{vec2, Event, Modifiers, PointerButton, RawInput};

fn draw(ctx: &egui::Context, active: &mut ExtensionId, events: Vec<Event>) -> egui::FullOutput {
    let ids = [
        ExtensionId::builtin("test/notifications"),
        ExtensionId::builtin("test/performance"),
    ];
    let titles = ["通知中心".to_owned(), "性能监控".to_owned()];
    ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(440.0, 240.0))),
            events,
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                paint_tabs(
                    ui,
                    Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0)),
                    active,
                    &ids,
                    &titles,
                    1.0,
                );
            });
        },
    )
}

fn text_center(output: &egui::FullOutput, value: &str) -> Pos2 {
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == value => {
                Some(text.pos + text.galley.size() * 0.5)
            }
            _ => None,
        })
        .expect("navigation title must be rendered")
}

fn indicator(output: &egui::FullOutput) -> Rect {
    let marks: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(rect) if rect.rect.width() == 14.0 && rect.rect.height() == 1.5 => {
                Some((rect.rect, rect.fill))
            }
            _ => None,
        })
        .collect();
    assert_eq!(marks.len(), 2, "every widget title has its own short line");
    let brightness =
        |color: Color32| u16::from(color.r()) + u16::from(color.g()) + u16::from(color.b());
    let selected = marks
        .iter()
        .max_by_key(|(_, color)| brightness(*color))
        .unwrap();
    assert_eq!(
        marks
            .iter()
            .filter(|(_, color)| *color == selected.1)
            .count(),
        1,
        "only the current widget's line is bright"
    );
    selected.0
}

#[test]
fn title_click_changes_widget_and_brightens_its_short_line() {
    let ctx = egui::Context::default();
    crate::app::fonts::install(&ctx);
    let mut active = ExtensionId::builtin("test/performance");
    let initial = draw(&ctx, &mut active, vec![]);
    let mark = indicator(&initial);
    let selected = text_center(&initial, "性能监控");
    assert!((mark.center().x - selected.x).abs() < 1.0);
    assert!(mark.bottom() < selected.y);
    let next = text_center(&initial, "通知中心");
    let button = |pressed| Event::PointerButton {
        pos: next,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    draw(
        &ctx,
        &mut active,
        vec![Event::PointerMoved(next), button(true)],
    );
    draw(&ctx, &mut active, vec![button(false)]);
    assert_eq!(active, ExtensionId::builtin("test/notifications"));
    let updated = draw(&ctx, &mut active, vec![]);
    assert!((indicator(&updated).center().x - text_center(&updated, "通知中心").x).abs() < 1.0);
    assert!(indicator(&updated).center().x < mark.center().x);
}

#[test]
fn long_navigation_expands_the_shell_and_keeps_every_title_inside_its_clip() {
    let ctx = egui::Context::default();
    crate::app::fonts::install(&ctx);
    let titles: Vec<String> = [
        "通知中心",
        "性能监控",
        "番茄钟",
        "快递",
        "天气",
        "健康",
        "市场行情",
        "RSS",
        "邮件",
        "更多扩展页面",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let ids: Vec<_> = (0..titles.len())
        .map(|i| ExtensionId::new(format!("test/widget-{i}")).unwrap())
        .collect();
    let mut active = ids.last().unwrap().clone();
    let mut width = 0.0;
    let output = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0))),
            ..Default::default()
        },
        |ctx| {
            width = navigation_width(ctx, &ids, &titles).max(300.0);
            egui::CentralPanel::default().show(ctx, |ui| {
                paint_tabs(
                    ui,
                    Rect::from_min_size(Pos2::ZERO, vec2(width, 220.0)),
                    &mut active,
                    &ids,
                    &titles,
                    1.0,
                );
            });
        },
    );
    assert!(width > 300.0, "navigation must widen a smaller widget");
    for title in &titles {
        let (clip, text) = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == *title => {
                    Some((shape.clip_rect, text))
                }
                _ => None,
            })
            .expect("every navigation title must render");
        let bounds = Rect::from_min_size(text.pos, text.galley.size());
        assert!(!text.galley.elided);
        assert!(
            bounds.left() >= clip.left() && bounds.right() <= clip.right(),
            "title {title} clipped at width {width}"
        );
    }
}

#[test]
fn navigation_contains_only_widget_titles_without_an_all_entry() {
    let ctx = egui::Context::default();
    crate::app::fonts::install(&ctx);
    let mut active = ExtensionId::builtin("test/performance");
    let output = draw(&ctx, &mut active, vec![]);
    let titles: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(titles, ["通知中心", "性能监控"]);
    let mark = indicator(&output);
    assert!(mark.bottom() < text_center(&output, "性能监控").y);
}
