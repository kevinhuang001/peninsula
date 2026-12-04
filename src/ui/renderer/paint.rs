mod primitives;
use primitives::arc;
use primitives::ratio;
use primitives::supports_progress;

mod text;
use text::galley;
use text::table_header_style;
pub(super) use text::table_header_width;
use text::text;

mod charts;
mod leaf;
mod table;
use charts::chart;
use charts::line_chart;
use charts::range_chart;
mod images;
use images::image_size;
use images::paint_image;
use images::paint_raster;
use images::segments_paint;

use super::{
    anchor,
    animation::Effects,
    assets::{self, image},
    layout, point, Renderer, MAX_DEPTH,
};
use crate::{
    app::icons::Icon,
    ui::{declarative::*, typography::Typography},
};
use eframe::egui::{
    self, pos2, vec2, Color32, FontFamily, FontId, Id, Rect, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2,
};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

fn named_icon(name: &str) -> Option<Icon> {
    Some(match name {
        "battery" => Icon::Battery,
        "battery-charging" => Icon::BatteryCharging,
        "cpu" => Icon::Cpu,
        "chart" => Icon::Chart,
        "gpu" => Icon::Gpu,
        "clock" => Icon::Clock,
        "moon" => Icon::Moon,
        "music" => Icon::Music,
        "music-note" => Icon::MusicNote,
        "speaker" => Icon::Speaker,
        "speaker-playing" => Icon::SpeakerPlaying,
        "equalizer" => Icon::Equalizer,
        "equalizer-playing" => Icon::EqualizerPlaying,
        "media-play" => Icon::MediaPlay,
        "media-pause" => Icon::MediaPause,
        "media-previous" => Icon::MediaPrevious,
        "media-next" => Icon::MediaNext,
        "arrow-down" | "download" => Icon::ArrowDown,
        "arrow-up" => Icon::ArrowUp,
        "close" => Icon::Close,
        "timer" => Icon::Clock,
        "bell" => Icon::Bell,
        _ => return None,
    })
}

impl Renderer<'_> {
    fn paint_text(
        &self,
        ui: &Ui,
        rect: Rect,
        value: &str,
        style: TextStyle,
        color: Color32,
        opacity: f32,
    ) {
        let color = self.capsule_text_appearance.map_or(color, |appearance| {
            let primary = self.theme.color(ui, ColorSpec::PrimaryText);
            let background = ui.visuals().widgets.noninteractive.bg_fill;
            appearance
                .color
                .map_or(primary, |custom| {
                    crate::ui::palette::ensure_text_contrast(custom, background, primary)
                })
                .linear_multiply(opacity)
        });
        text(ui, rect, value, self.capsule_text_style(style), color);
    }

    pub(super) fn leaf_size(&self, ui: &Ui, node: &ViewNode, available: Vec2) -> Vec2 {
        let measure_text = |value, style| galley(ui, value, style, available.x, false).size();
        match &node.kind {
            Node::Text { text, text_style } => {
                measure_text(text.as_str(), self.capsule_text_style(*text_style))
                    .min(vec2(available.x, f32::INFINITY))
            }
            Node::Icon { icon_style, .. } => Vec2::splat(point(icon_style.size)),
            Node::Metric { label, value, unit } => {
                let caption = measure_text(
                    label,
                    self.capsule_text_style(TextStyle {
                        font_size: FontSize::Small,
                        ..Default::default()
                    }),
                );
                let data = measure_text(
                    &format!("{value}{unit}"),
                    self.capsule_text_style(TextStyle {
                        font_size: FontSize::Title,
                        ..Default::default()
                    }),
                );
                vec2(caption.x.max(data.x), caption.y + data.y)
            }
            Node::Badge(label) => {
                measure_text(label, self.capsule_text_style(TextStyle::default())) + vec2(12.0, 4.0)
            }
            Node::Divider { vertical } => {
                if *vertical {
                    vec2(1.0, 16.0)
                } else {
                    vec2(32.0, 1.0)
                }
            }
            Node::ProgressBar { .. } => vec2(100.0, 16.0),
            Node::Slider { .. } => vec2(100.0, 24.0),
            Node::TextInput { .. } | Node::PasswordInput { .. } => vec2(180.0, 30.0),
            Node::ProgressRing { .. } | Node::Gauge { .. } => Vec2::splat(60.0),
            Node::Chart { .. } | Node::Sparkline(_) | Node::RangeChart { .. } => vec2(100.0, 36.0),
            Node::LineChart { .. } => vec2(120.0, 104.0),
            Node::Image { asset } => image_size(ui, asset),
            Node::Svg { asset, svg_style } => assets::svg(ui, &self.theme, asset, *svg_style, None)
                .map_or(Vec2::ZERO, |texture| texture.size_vec2()),
            Node::SpriteSequence(spec) => spec.frames.first().map_or(Vec2::ZERO, |frame| {
                image_size(ui, &frame.asset) * assets::uv_rect(frame.uv).size()
            }),
            Node::SegmentedIndicator { .. } => vec2(24.0, 10.0),
            Node::RasterImage(image) => vec2(f32::from(image.size[0]), f32::from(image.size[1])),
            Node::Sprite { frames, .. } => frames
                .first()
                .map_or(Vec2::ZERO, |asset| image_size(ui, asset)),
            Node::Control { label, kind, .. } => {
                measure_text(label, self.capsule_text_style(TextStyle::default()))
                    + vec2(
                        if matches!(kind, ControlKind::Toggle { .. }) {
                            30.0
                        } else {
                            14.0
                        },
                        8.0,
                    )
            }
            _ => Vec2::ZERO,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint(
        &mut self,
        ui: &mut Ui,
        node: &ViewNode,
        rect: Rect,
        id: Id,
        inherited: Color32,
        opacity: f32,
        depth: usize,
    ) {
        self.paint_with_effects(
            ui,
            node,
            rect,
            id,
            inherited,
            opacity,
            depth,
            Effects::default(),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_with_effects(
        &mut self,
        ui: &mut Ui,
        node: &ViewNode,
        rect: Rect,
        id: Id,
        inherited: Color32,
        opacity: f32,
        depth: usize,
        effects: Effects,
    ) {
        let visible = rect.is_positive() && ui.is_rect_visible(rect);
        if depth >= MAX_DEPTH
            || self.remaining == 0
            || (!visible && (node.clip || layout::children(node).is_none()))
        {
            return;
        }
        self.remaining -= 1;
        let (interactive, enabled) = match node.kind {
            Node::Control { enabled, .. } | Node::Slider { enabled, .. } => {
                (true, enabled && ui.is_enabled())
            }
            Node::ActionArea { .. } => (true, ui.is_enabled()),
            _ => (false, true),
        };
        let response = if interactive && visible {
            // Use the same hit rectangle and focus behavior as egui widgets.
            let target = rect.intersect(ui.clip_rect());
            if enabled {
                Some(ui.interact(
                    target,
                    id,
                    if matches!(node.kind, Node::Slider { .. }) {
                        Sense::click_and_drag()
                    } else {
                        Sense::click()
                    },
                ))
            } else {
                let disabled =
                    ui.new_child(UiBuilder::new().id_salt(id).max_rect(target).disabled());
                Some(disabled.interact(target, id, Sense::hover()))
            }
        } else {
            None
        };
        let active = if !enabled {
            node.style.disabled
        } else if response
            .as_ref()
            .is_some_and(|r| r.is_pointer_button_down_on())
        {
            node.style.pressed
        } else if response
            .as_ref()
            .is_some_and(|r| r.hovered() || r.has_focus())
        {
            node.style.hovered
        } else {
            Paint::default()
        };
        let normal = node.style.normal;
        // Disabled controls have their own legible colors, not reduced opacity.
        let opacity = opacity
            * active
                .opacity
                .or(normal.opacity)
                .filter(|v| v.is_finite())
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
        let color = |value| self.theme.color(ui, value).linear_multiply(opacity);
        let background =
            if !enabled && matches!(node.kind, Node::Control { .. }) && active.background.is_none()
            {
                color(ColorSpec::DisabledSurface)
            } else {
                active
                    .background
                    .or(normal.background)
                    .map(color)
                    .unwrap_or_else(|| match node.kind {
                        Node::Control {
                            kind: ControlKind::Link,
                            ..
                        }
                        | Node::ActionArea { .. } => Color32::TRANSPARENT,
                        Node::Control { .. } => response
                            .as_ref()
                            .map_or(color(ColorSpec::SurfaceVariant), |r| {
                                ui.style().interact(r).bg_fill.linear_multiply(opacity)
                            }),
                        Node::Badge(_) => color(ColorSpec::SurfaceVariant),
                        _ => Color32::TRANSPARENT,
                    })
            };
        let is_button = matches!(
            node.kind,
            Node::Control {
                kind: ControlKind::Button | ControlKind::Action,
                ..
            }
        );
        let foreground = effects.color.unwrap_or_else(|| {
            let requested = active.foreground.or(normal.foreground);
            let candidate = requested.map_or_else(
                || {
                    let default = match node.kind {
                        Node::Control { .. } if !enabled => ColorSpec::DisabledText,
                        Node::Control {
                            kind: ControlKind::Link,
                            ..
                        } => ColorSpec::Info,
                        _ if inherited != Color32::PLACEHOLDER => return inherited,
                        _ => ColorSpec::PrimaryText,
                    };
                    self.theme.color(ui, default)
                },
                |value| self.theme.color(ui, value),
            );
            if is_button && background.a() == 255 {
                crate::ui::palette::ensure_text_contrast(
                    candidate,
                    background,
                    crate::ui::palette::readable_on(background),
                )
            } else {
                candidate
            }
        });
        let radius = point(active.corner_radius.or(normal.corner_radius).unwrap_or(
            if interactive || matches!(node.kind, Node::Badge(_)) {
                self.theme.radius
            } else {
                0.0
            },
        ));
        if let Some(shadow) = active.shadow.or(normal.shadow) {
            ui.painter().add(
                egui::Shadow {
                    offset: shadow.offset,
                    blur: shadow.blur,
                    spread: shadow.spread,
                    color: color(shadow.color),
                }
                .as_shape(rect, radius),
            );
        }
        if background != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, radius, background);
        }
        if let Some(width) = active
            .border_width
            .or(normal.border_width)
            .filter(|w| *w > 0.0)
        {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(
                    point(width),
                    color(
                        active
                            .border_color
                            .or(normal.border_color)
                            .unwrap_or(ColorSpec::Border),
                    ),
                ),
                StrokeKind::Inside,
            );
        } else if response.as_ref().is_some_and(|r| r.has_focus()) {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(1.0_f32, color(ColorSpec::Accent)),
                StrokeKind::Inside,
            );
        }
        if response.as_ref().is_some_and(|r| r.clicked()) {
            if let Node::Control { action, .. } | Node::ActionArea { action, .. } = &node.kind {
                self.action = Some(action.clone());
            }
        }
        if let (
            Node::ActionArea {
                context_menu: Some(menu),
                ..
            },
            Some(response),
        ) = (&node.kind, response.as_ref())
        {
            super::context_menu(response, |ui| {
                ui.label(&menu.title);
                let clicked = ui.button(&menu.label).clicked();
                if clicked {
                    self.action = Some(menu.action.clone());
                }
                clicked
            });
        }
        if let Node::Control { label, .. } | Node::ActionArea { label, .. } = &node.kind {
            if let Some(r) = &response {
                let info = match &node.kind {
                    Node::Control {
                        kind: ControlKind::Toggle { checked },
                        ..
                    } => egui::WidgetInfo::selected(
                        egui::WidgetType::Checkbox,
                        enabled,
                        *checked,
                        label,
                    ),
                    Node::Control {
                        kind: ControlKind::Link,
                        ..
                    } => egui::WidgetInfo::labeled(egui::WidgetType::Link, enabled, label),
                    _ => egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label),
                };
                r.widget_info(|| info.clone());
                if matches!(node.kind, Node::Control { icon: Some(_), .. }) {
                    r.clone().on_hover_text(label);
                }
            }
        }
        let inner = layout::inset(rect, node.style.padding);
        let mut scope;
        let ui = if node.clip {
            scope = ui.new_child(UiBuilder::new().id_salt(id).max_rect(inner));
            scope.set_clip_rect(ui.clip_rect().intersect(inner));
            &mut scope
        } else {
            ui
        };

        if let Node::Capsule(capsule) = &node.kind {
            self.paint_capsule(ui, capsule, inner, id, foreground, opacity, depth + 1);
            return;
        }
        if let Node::Motion { motion, child } = &node.kind {
            if visible {
                let child_id = id.with(("motion-child", &child.key));
                let mut current = self.effects(ui, id, motion, supports_progress(child));
                current.color = effects.color.or(current.color);
                current.progress = effects.progress.or(current.progress);
                let size = self.in_cell(ui, child, inner.size(), [Align::Stretch; 2], depth + 1);
                let rect = Rect::from_min_size(inner.min, size);
                let start = current.has_transform().then(|| {
                    ui.ctx()
                        .graphics_mut(|graphics| graphics.entry(ui.layer_id()).next_idx())
                });
                self.paint_with_effects(
                    ui,
                    child,
                    rect,
                    child_id,
                    foreground,
                    opacity * current.opacity,
                    depth + 1,
                    current,
                );
                if let Some(start) = start {
                    current.transform_shapes(ui, start, rect.center());
                }
            }
            return;
        }
        if let Node::Scroll(axes, child) = &node.kind {
            self.scroll(ui, inner, child, *axes, id, foreground, opacity, depth + 1);
            return;
        }
        if let Node::Table(table) = &node.kind {
            self.paint_table(ui, inner, table, id, foreground, opacity, depth + 1);
            return;
        }
        if let Some(layout) = self.layout(ui, node, inner.size(), depth + 1) {
            let Some(children) = layout::children(node) else {
                return;
            };
            for (index, cell) in layout.cells {
                let child = &children[index];
                let child_id = child
                    .key
                    .as_ref()
                    .map_or_else(|| id.with(index), |key| id.with(key));
                self.paint(
                    ui,
                    child,
                    cell.translate(inner.min.to_vec2()),
                    child_id,
                    foreground,
                    opacity,
                    depth + 1,
                );
            }
            return;
        }
        self.paint_leaf(ui, inner, node, id, foreground, opacity, effects);
    }
}
