use eframe::egui::{self, Color32, FontId, Pos2, Rect, Vec2};
use peninsula_contracts::ExtensionId;
use peninsula_ui::assets::icons::{Icon, Icons};

pub(super) struct HeaderContent<'a> {
    pub title: &'a str,
    pub pinned: bool,
    pub do_not_disturb: bool,
    pub settings_open: bool,
    pub datasource_open: bool,
    pub icons: &'a Icons,
    pub opacity: f32,
}

pub(super) fn paint_header(
    ui: &mut egui::Ui,
    rect: Rect,
    content: HeaderContent<'_>,
) -> (bool, bool, bool, bool, bool) {
    let HeaderContent {
        title,
        pinned,
        do_not_disturb,
        settings_open,
        datasource_open,
        icons,
        opacity,
    } = content;
    let text = if settings_open {
        Color32::WHITE
    } else {
        ui.visuals().text_color()
    };
    let (widget_icon, title) = title
        .strip_prefix("[widget:")
        .and_then(|value| value.split_once("] "))
        .map_or((None, title), |(icon, title)| (Some(icon), title));
    let button_size = Vec2::splat(20.0);
    // Left to right: dashboard, pin, quiet hours, data source, settings.
    let dashboard_rect = header_button(rect, 104.0, button_size);
    let datasource_rect = header_button(rect, 38.0, button_size);
    let title_bounds = Rect::from_min_max(
        Pos2::new(rect.left() + 15.0, rect.top()),
        Pos2::new(dashboard_rect.left() - 8.0, rect.top() + 46.0),
    );
    if title_bounds.is_positive() {
        let painter = ui.painter().with_clip_rect(title_bounds);
        let galley = painter.layout_no_wrap(
            title.to_owned(),
            peninsula_ui::theme::typography::Typography::font_id(
                ui.ctx(),
                peninsula_ui::theme::typography::Typography::TITLE,
            ),
            text,
        );
        // The data source manager opens in a separate native window.
        // It must never replace the active widget's header icon.
        let page_icon = header_page_icon(settings_open);
        let icon_size = if widget_icon.is_some() || page_icon.is_some() {
            16.0
        } else {
            0.0
        };
        let gap = if icon_size > 0.0 { 6.0 } else { 0.0 };
        let total_width = galley.size().x + icon_size + gap;
        let center = rect
            .center()
            .x
            .min(title_bounds.right() - total_width * 0.5);
        let icon_rect = Rect::from_min_size(
            Pos2::new(center - total_width * 0.5, rect.top() + 19.0),
            Vec2::splat(icon_size),
        );
        if let Some(icon) = page_icon {
            icons.paint(&painter, icon, icon_rect, text, opacity);
        } else if let Some(icon) = widget_icon {
            icons.paint_widget_icon(
                &painter,
                icon.strip_prefix("builtin.").unwrap_or(icon),
                icon_rect,
                text.linear_multiply(opacity),
            );
        }
        painter.galley(
            Pos2::new(
                center - galley.size().x * 0.5 + (icon_size + gap) * 0.5,
                rect.top() + 27.0 - galley.size().y * 0.5,
            ),
            galley,
            text.linear_multiply(opacity),
        );
    }
    let datasource_requested = header_control(
        ui,
        datasource_rect,
        icons,
        Icon::Database,
        datasource_open,
        text,
        opacity,
    )
    .on_hover_text(if datasource_open {
        "显示数据源窗口"
    } else {
        "打开数据源窗口"
    })
    .clicked();
    let dashboard_requested = header_control(
        ui,
        dashboard_rect,
        icons,
        Icon::Dashboard,
        false,
        text,
        opacity,
    )
    .on_hover_text("打开仪表盘")
    .clicked();
    let pin_toggled = header_control(
        ui,
        header_button(rect, 82.0, button_size),
        icons,
        Icon::Pin,
        pinned,
        text,
        opacity,
    )
    .on_hover_text(if pinned {
        "取消固定"
    } else {
        "固定展开"
    })
    .clicked();
    let quiet_toggled = header_control(
        ui,
        header_button(rect, 60.0, button_size),
        icons,
        Icon::Moon,
        do_not_disturb,
        text,
        opacity,
    )
    .on_hover_text(if do_not_disturb {
        "关闭免打扰"
    } else {
        "一直开启免打扰"
    })
    .clicked();
    let settings = header_control(
        ui,
        header_button(rect, 16.0, button_size),
        icons,
        if settings_open {
            Icon::Close
        } else {
            Icon::Settings
        },
        settings_open,
        text,
        opacity,
    )
    .on_hover_text(if settings_open {
        "关闭设置"
    } else {
        "设置"
    })
    .clicked();
    (
        pin_toggled,
        quiet_toggled,
        settings,
        dashboard_requested,
        datasource_requested,
    )
}

/// Only the in-capsule Settings page owns the header decoration.
/// A separate Data Sources viewport does not override the active widget.
fn header_page_icon(settings_open: bool) -> Option<Icon> {
    settings_open.then_some(Icon::Settings)
}

fn header_control(
    ui: &mut egui::Ui,
    rect: Rect,
    icons: &Icons,
    icon: Icon,
    selected: bool,
    text: Color32,
    opacity: f32,
) -> egui::Response {
    let response = ui.put(rect, egui::Button::new("").frame(false));
    let interactive = response.hovered() || response.has_focus();
    if selected || interactive {
        let tint = ui.visuals().selection.bg_fill;
        let strength = if selected || response.is_pointer_button_down_on() {
            1.0
        } else {
            0.45
        };
        ui.painter()
            .rect_filled(rect, 7.0, tint.gamma_multiply(strength * opacity));
    }
    let color = if selected {
        ui.visuals().selection.stroke.color
    } else {
        text
    };
    icons.paint(ui.painter(), icon, rect.shrink(3.0), color, opacity);
    response
}

fn header_button(rect: Rect, from_right: f32, size: Vec2) -> Rect {
    Rect::from_center_size(
        Pos2::new(rect.right() - from_right, rect.top() + 26.0),
        size,
    )
}

pub(crate) const NAVIGATION_HEIGHT: f32 = 22.0;
const TAB_PADDING: f32 = 3.0;
const NAVIGATION_SIDE: f32 = 28.0;

fn navigation_font_size(context: &egui::Context) -> f32 {
    peninsula_ui::theme::typography::Typography::scaled(
        context,
        peninsula_ui::theme::typography::Typography::SMALL,
    )
}

/// Include the same font, per-tab padding and shell margins used when painting.
pub(crate) fn navigation_width(
    context: &egui::Context,
    widget_ids: &[ExtensionId],
    titles: &[String],
) -> f32 {
    let font = FontId::proportional(navigation_font_size(context));
    let required: f32 = context.fonts(|fonts| {
        widget_ids
            .iter()
            .enumerate()
            .map(|(index, _)| {
                let title = titles.get(index).map(String::as_str).unwrap_or("扩展");
                fonts
                    .layout_no_wrap(title.into(), font.clone(), Color32::PLACEHOLDER)
                    .size()
                    .x
                    + 2.0 * TAB_PADDING
            })
            .sum()
    });
    (required + 2.0 * NAVIGATION_SIDE).ceil() + 1.0
}

pub(crate) fn navigation_rect(rect: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(
            rect.left() + NAVIGATION_SIDE,
            rect.bottom() - NAVIGATION_HEIGHT,
        ),
        Pos2::new(rect.right() - NAVIGATION_SIDE, rect.bottom() - 2.0),
    )
}

/// Title tabs use the same runtime-visible widget list as swipe/keyboard paging.
/// Every title has a short line; only the active widget's line is bright.
pub(super) fn paint_tabs(
    ui: &mut egui::Ui,
    rect: Rect,
    active_widget: &mut ExtensionId,
    widget_ids: &[ExtensionId],
    titles: &[String],
    opacity: f32,
) {
    let font_size = navigation_font_size(ui.ctx());
    let bounds = navigation_rect(rect);
    if !bounds.is_positive() {
        return;
    }
    let primary = ui.visuals().text_color().linear_multiply(opacity);
    let muted = peninsula_ui::theme::palette::TextPalette::DEFAULT
        .muted
        .linear_multiply(opacity);
    let active_key = ui.id().with("navigation-active-widget");
    let changed = ui.data_mut(|data| {
        let previous = data.get_temp::<ExtensionId>(active_key);
        data.insert_temp(active_key, active_widget.clone());
        previous.as_ref() != Some(active_widget)
    });
    let mut surface = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("widget-title-navigation")
            .max_rect(bounds),
    );
    surface.set_clip_rect(ui.clip_rect().intersect(bounds));
    egui::ScrollArea::horizontal()
        .id_salt("title-tabs")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .auto_shrink([false, false])
        .show(&mut surface, |ui| {
            let entries: Vec<_> = widget_ids
                .iter()
                .enumerate()
                .map(|(index, id)| (id, titles.get(index).map(String::as_str).unwrap_or("扩展")))
                .collect();
            let galleys: Vec<_> = entries
                .iter()
                .map(|(_, title)| {
                    ui.painter().layout_no_wrap(
                        (*title).to_owned(),
                        FontId::proportional(font_size),
                        Color32::PLACEHOLDER,
                    )
                })
                .collect();
            let required: f32 = galleys
                .iter()
                .map(|galley| galley.size().x + 2.0 * TAB_PADDING)
                .sum();
            let total = bounds.width().max(required);
            let (row, _) =
                ui.allocate_exact_size(Vec2::new(total, bounds.height()), egui::Sense::hover());
            let mut x = row.left() + (total - required) * 0.5;
            for ((id, title), galley) in entries.into_iter().zip(galleys) {
                let width = galley.size().x + 2.0 * TAB_PADDING;
                let tab = Rect::from_min_size(
                    Pos2::new(x, row.top() + 1.0),
                    Vec2::new(width, row.height() - 1.0),
                );
                let selected = id == active_widget;
                let response = ui
                    .interact(tab, ui.id().with(("title-tab", id)), egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        true,
                        selected,
                        title,
                    )
                });
                let color = if response.hovered() || response.has_focus() {
                    muted
                } else {
                    muted.gamma_multiply(0.72)
                };
                let at = Pos2::new(
                    tab.center().x - galley.size().x * 0.5,
                    tab.bottom() - galley.size().y - 1.0,
                );
                ui.painter().rect_filled(
                    Rect::from_center_size(
                        Pos2::new(tab.center().x, at.y - 1.0),
                        Vec2::new(14.0, 1.5),
                    ),
                    1.0,
                    if selected {
                        primary
                    } else {
                        muted.gamma_multiply(0.32)
                    },
                );
                ui.painter().galley(at, galley, color);
                if selected && changed {
                    response.scroll_to_me(Some(egui::Align::Center));
                }
                if response.clicked() {
                    *active_widget = id.clone();
                    ui.ctx().request_repaint();
                }
                x += width;
            }
        });
}

#[cfg(test)]
#[path = "expanded_navigation_tests.rs"]
mod navigation_tests;

#[cfg(test)]
#[path = "expanded_toolbar_tests.rs"]
mod toolbar_tests;

#[cfg(test)]
#[path = "expanded_sizing_tests.rs"]
mod sizing_tests;
