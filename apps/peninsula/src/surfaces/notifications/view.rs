use eframe::egui::{self, vec2, Rect};
use peninsula_contracts::view::*;
use peninsula_contracts::{
    Action, AlertInteraction, ExtensionId, NotificationAction, NotificationAlertView,
    NotificationKey,
};
use peninsula_ui::assets::icons::Icons;
use peninsula_ui::renderer;

const ALERT_PADDING: egui::Vec2 = vec2(18.0, 12.0);
const MIN_ALERT_HEIGHT: f32 = 76.0;

pub struct AlertSurface {
    source: ExtensionId,
    view: WidgetView,
    actions: Vec<NotificationAction>,
}

impl AlertSurface {
    pub fn new(key: &NotificationKey, data: NotificationAlertView, max_actions: usize) -> Self {
        let actions: Vec<_> = data.actions.into_iter().take(max_actions.min(4)).collect();
        let fill = |node: ViewNode| node.sized(Size::Fill(1.0), Size::Auto);
        let title = fill(ViewNode::text(
            data.title,
            TextStyle {
                align: Align::Start,
                font_size: FontSize::Title,
                ..Default::default()
            },
        ));
        let close = ViewNode::subtle_button("×", Action::Dismiss)
            .sized(Size::Fixed(24.0), Size::Fixed(23.0));
        let mut header = Vec::new();
        if let Some(icon) = data.icon {
            header.push(ViewNode::icon(icon, 16.0).color(ColorSpec::Info));
        }
        header.extend([title, close]);
        let body = fill(ViewNode::text(
            data.body,
            TextStyle {
                align: Align::Start,
                font_size: FontSize::Body,
                wrap: true,
                ..Default::default()
            },
        ))
        .color(ColorSpec::SecondaryText);
        let mut buttons: Vec<_> = actions
            .iter()
            .enumerate()
            .map(|(i, action)| button(&action.label, Action::Custom(format!("run:{i}"))))
            .collect();
        let confirm = ViewNode::primary_button("确定", Action::Custom("acknowledge".into()))
            .sized(Size::Fill(1.0), Size::Fixed(26.0));
        buttons.push(if actions.is_empty() {
            confirm.sized(Size::Fixed(80.0), Size::Fixed(26.0))
        } else {
            confirm
        });
        let mut root = ViewNode::column(
            vec![
                fill(ViewNode::row(
                    header,
                    Flow {
                        gap: Some(7.0),
                        ..Default::default()
                    },
                )),
                body,
                fill(ViewNode::row(
                    buttons,
                    Flow {
                        gap: Some(5.0),
                        justify: Justify::End,
                        ..Default::default()
                    },
                )),
            ],
            Flow {
                gap: Some(6.0),
                justify: Justify::SpaceBetween,
                ..Default::default()
            },
        );
        root.key = Some(key.stable_id());
        Self {
            source: key.source_extension_id.clone(),
            view: WidgetView::new(root, [crate::capsule::ALERT_WIDTH, MIN_ALERT_HEIGHT]),
            actions,
        }
    }

    pub fn extra_height(&self, context: &egui::Context, icons: &Icons) -> f32 {
        let width = self.view.preferred_size[0] - 2.0 * ALERT_PADDING.x;
        let content = renderer::content_height(context, &self.view.root, width, icons);
        (content + 2.0 * ALERT_PADDING.y - crate::capsule::EXPANDED_BASE_HEIGHT)
            .ceil()
            .max(MIN_ALERT_HEIGHT)
    }

    pub fn show(&self, ui: &mut egui::Ui, rect: Rect, icons: &Icons) -> Option<AlertInteraction> {
        let rect = rect.shrink2(ALERT_PADDING);
        let invocation = renderer::show_widget(ui, rect, &self.source, &self.view, icons, 1.0)?;
        match invocation.action {
            Action::Dismiss => Some(AlertInteraction::Close),
            Action::Custom(id) if id == "acknowledge" => Some(AlertInteraction::Acknowledge),
            Action::Custom(id) => {
                let index = id.strip_prefix("run:")?.parse::<usize>().ok()?;
                self.actions
                    .get(index)
                    .cloned()
                    .map(AlertInteraction::RunAction)
            }
            _ => None,
        }
    }
}

fn button(label: &str, action: Action) -> ViewNode {
    ViewNode::button(label, action).sized(Size::Fill(1.0), Size::Fixed(26.0))
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
