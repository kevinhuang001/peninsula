use super::*;
use egui::{pos2, Event, Modifiers, PointerButton, RawInput};
use std::cell::Cell;

#[test]
fn confirmation_uses_the_core_accent_style() {
    let action = ViewNode::primary_button("确定", Action::Dismiss);
    assert_eq!(action.style.normal.background, Some(ColorSpec::Accent));
    assert_eq!(action.style.normal.foreground, Some(ColorSpec::OnAccent));
}

#[test]
fn alert_buttons_preserve_close_acknowledge_and_extension_action_semantics() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let key = NotificationKey {
        source_extension_id: ExtensionId::builtin("builtin.downloads/notifications"),
        notification_id: "download:12".into(),
    };
    let action = NotificationAction {
        id: "reveal".into(),
        label: "显示所在位置".into(),
        data: Some("/path/to/download".into()),
    };
    let surface = AlertSurface::new(
        &key,
        NotificationAlertView {
            title: "下载完成".into(),
            body: "report.pdf".into(),
            icon: Some("download".into()),
            actions: vec![action.clone()],
        },
        4,
    );
    let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(300.0, 124.0));
    let result = Cell::new(None);
    let draw = |events| {
        let _ = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .show(ctx, |ui| result.set(surface.show(ui, rect, &icons)));
            },
        );
        result.take()
    };
    let click = |x, y| {
        let pos = rect.min + vec2(x, y);
        draw(vec![Event::PointerMoved(pos)]);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        draw(vec![button(true)]);
        draw(vec![button(false)])
    };
    assert_eq!(click(270.0, 23.0), Some(AlertInteraction::Close));
    assert_eq!(click(215.0, 100.0), Some(AlertInteraction::Acknowledge));
    assert_eq!(
        click(90.0, 100.0),
        Some(AlertInteraction::RunAction(action))
    );
}
