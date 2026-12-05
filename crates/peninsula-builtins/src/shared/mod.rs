pub(crate) mod format;

use peninsula_contracts::view::ViewNode;
use peninsula_contracts::Action;
pub(crate) fn capsule_value(text: impl Into<String>, monospace: bool) -> ViewNode {
    use peninsula_contracts::view::*;
    ViewNode::text(
        text,
        TextStyle {
            font_size: FontSize::Relative(0.9167),
            font_weight: FontWeight::Bold,
            align: Align::Start,
            monospace,
            ..Default::default()
        },
    )
}

pub(crate) fn capsule_detail(text: impl Into<String>) -> ViewNode {
    use peninsula_contracts::view::*;
    ViewNode::text(
        text,
        TextStyle {
            font_size: FontSize::Relative(0.8333),
            align: Align::Start,
            ..Default::default()
        },
    )
    .color(ColorSpec::SecondaryText)
}

pub(crate) fn refresh_button(refreshing: bool) -> ViewNode {
    use peninsula_contracts::view::{Node, Size};
    let label = if refreshing {
        "刷新中…"
    } else {
        "立即刷新"
    };
    let mut button =
        ViewNode::subtle_button(label, Action::Advance).sized(Size::Fixed(66.0), Size::Fixed(22.0));
    if let Node::Control { enabled, .. } = &mut button.kind {
        *enabled = !refreshing;
    }
    button
}
