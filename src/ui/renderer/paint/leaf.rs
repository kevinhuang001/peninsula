use super::*;

impl Renderer<'_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_leaf(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        node: &ViewNode,
        id: Id,
        foreground: Color32,
        opacity: f32,
        effects: Effects,
    ) {
        let painter = ui.painter().with_clip_rect(rect);
        let fg = foreground.linear_multiply(opacity);
        let color = |color| self.theme.color(ui, color).linear_multiply(opacity);
        match &node.kind {
            Node::TextInput { key, value, hint } => {
                let mut value = value.clone();
                let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(rect));
                let response = child.add_sized(
                    rect.size(),
                    egui::TextEdit::singleline(&mut value)
                        .id(id.with(key))
                        .hint_text(
                            egui::RichText::new(hint)
                                .color(crate::ui::palette::TextPalette::DEFAULT.placeholder),
                        )
                        .text_color(crate::ui::palette::TextPalette::DEFAULT.primary)
                        .char_limit(2048),
                );
                if response.changed() {
                    self.action = Some(crate::extension::Action::SetText {
                        key: key.clone(),
                        value,
                    });
                }
            }
            Node::PasswordInput { key, value, hint } => {
                let mut value = value.clone();
                let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(rect));
                let response = child.add_sized(
                    rect.size(),
                    egui::TextEdit::singleline(&mut value)
                        .id(id.with(key))
                        .hint_text(
                            egui::RichText::new(hint)
                                .color(crate::ui::palette::TextPalette::DEFAULT.placeholder),
                        )
                        .text_color(crate::ui::palette::TextPalette::DEFAULT.primary)
                        .char_limit(2048)
                        .password(true),
                );
                if response.changed() {
                    self.action = Some(crate::extension::Action::SetText {
                        key: key.clone(),
                        value,
                    });
                }
            }
            Node::Text {
                text: value,
                text_style,
            } => self.paint_text(ui, rect, value, *text_style, fg, opacity),
            Node::Icon { name, icon_style } => {
                let size = Vec2::splat(point(icon_style.size)).min(rect.size());
                let icon_rect = Rect::from_min_size(anchor(rect, size, icon_style.alignment), size);
                let tint = if effects.color.is_some() {
                    fg
                } else {
                    icon_style.color.map_or(fg, color)
                };
                if let Some(icon) = named_icon(name) {
                    self.icons.paint(&painter, icon, icon_rect, tint, 1.0);
                } else if let Some(texture) = image(ui, name) {
                    painter.image(
                        texture.id(),
                        icon_rect,
                        Rect::from_min_max(egui::Pos2::ZERO, pos2(1.0, 1.0)),
                        tint,
                    );
                }
            }
            Node::Image { asset } => {
                if let Some(texture) = image(ui, asset) {
                    assets::paint_texture(
                        &painter,
                        &texture,
                        rect,
                        assets::uv_rect([0.0, 0.0, 1.0, 1.0]),
                        node.image_fit.unwrap_or_default(),
                        point(node.style.normal.corner_radius.unwrap_or(0.0)),
                        effects
                            .color
                            .map_or(Color32::WHITE, |_| foreground)
                            .linear_multiply(opacity),
                    );
                }
            }
            Node::Svg { asset, svg_style } => {
                if let Some(texture) =
                    assets::svg(ui, &self.theme, asset, *svg_style, Some(rect.size()))
                {
                    assets::paint_texture(
                        &painter,
                        &texture,
                        rect,
                        assets::uv_rect([0.0, 0.0, 1.0, 1.0]),
                        svg_style.fit,
                        point(node.style.normal.corner_radius.unwrap_or(0.0)),
                        effects
                            .color
                            .map_or_else(|| assets::svg_tint(*svg_style, fg, opacity), |_| fg),
                    );
                }
            }
            Node::RasterImage(image) => paint_raster(
                ui,
                &painter,
                id,
                image,
                rect,
                effects
                    .color
                    .map_or(Color32::WHITE, |_| foreground)
                    .linear_multiply(opacity),
                point(node.style.normal.corner_radius.unwrap_or(0.0)),
                node.image_fit.unwrap_or(ImageFit::Stretch),
            ),
            Node::Sprite { frames, frame_ms } => {
                let index = self.uniform_sprite_index(ui, id, frames.len(), *frame_ms);
                if let Some(asset) = frames.get(index) {
                    paint_image(ui, &painter, asset, rect, opacity);
                }
            }
            Node::CoreMascot(pose) => {
                let mut mascot_painter = painter.with_clip_rect(rect);
                mascot_painter.multiply_opacity(opacity);
                crate::core::mascot::paint(&mascot_painter, rect, *pose);
            }
            Node::SpriteSequence(spec) => {
                let index = self.sprite_index(ui, id, spec);
                if let Some(frame) = spec.frames.get(index) {
                    if let Some(texture) = image(ui, &frame.asset) {
                        assets::paint_texture(
                            &painter,
                            &texture,
                            rect,
                            assets::uv_rect(frame.uv),
                            node.image_fit.unwrap_or_default(),
                            point(node.style.normal.corner_radius.unwrap_or(0.0)),
                            effects
                                .color
                                .map_or(Color32::WHITE, |_| foreground)
                                .linear_multiply(opacity),
                        );
                    }
                }
            }
            Node::SegmentedIndicator {
                segments,
                fraction,
                gap,
                direction,
                inactive,
            } => {
                segments_paint(
                    &painter,
                    rect,
                    *segments,
                    ratio(effects.progress.unwrap_or(*fraction)),
                    *gap,
                    *direction,
                    fg,
                    color(*inactive),
                );
            }
            Node::Metric { label, value, unit } => {
                let mid = rect.top() + rect.height() * 0.42;
                self.paint_text(
                    ui,
                    Rect::from_min_max(rect.min, pos2(rect.right(), mid)),
                    label,
                    TextStyle {
                        font_size: FontSize::Small,
                        ..Default::default()
                    },
                    color(ColorSpec::SecondaryText),
                    opacity,
                );
                let value = format!("{value}{unit}");
                self.paint_text(
                    ui,
                    Rect::from_min_max(pos2(rect.left(), mid), rect.max),
                    &value,
                    TextStyle {
                        font_size: FontSize::Title,
                        ..Default::default()
                    },
                    fg,
                    opacity,
                );
            }
            Node::Badge(label) => self.paint_text(
                ui,
                rect.shrink2(vec2(5.0, 1.0)),
                label,
                TextStyle::default(),
                fg,
                opacity,
            ),
            Node::Divider { vertical } => {
                let c = rect.center();
                let line = if *vertical {
                    [pos2(c.x, rect.top()), pos2(c.x, rect.bottom())]
                } else {
                    [pos2(rect.left(), c.y), pos2(rect.right(), c.y)]
                };
                painter.line_segment(line, Stroke::new(1.0_f32, fg));
            }
            Node::Slider {
                fraction,
                label,
                action,
                enabled,
            } => {
                let enabled = *enabled && ui.is_enabled();
                let response = ui.ctx().read_response(id);
                let mut value = ratio(*fraction);
                if let Some(response) = &response {
                    if enabled && (response.drag_started() || response.clicked()) {
                        response.request_focus();
                    }
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Slider, enabled, label)
                    });
                    let preview_id = id.with("slider-preview");
                    if enabled
                        && (response.dragged() || response.drag_stopped() || response.clicked())
                    {
                        if let Some(position) = response.interact_pointer_pos() {
                            value = ((position.x - rect.left()) / rect.width().max(1.0))
                                .clamp(0.0, 1.0);
                            ui.data_mut(|data| data.insert_temp(preview_id, value));
                        } else if let Some(preview) =
                            ui.data(|data| data.get_temp::<f32>(preview_id))
                        {
                            value = preview;
                        }
                        if response.clicked() || response.drag_stopped() {
                            self.action = Some(crate::extension::Action::SetProgress {
                                key: action.clone(),
                                basis_points: (value * 10_000.0).round() as u16,
                            });
                        }
                    }
                    if enabled && response.has_focus() {
                        let step = ui.input_mut(|input| {
                            i32::from(
                                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight),
                            ) - i32::from(
                                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft),
                            )
                        });
                        if step != 0 {
                            value = (value + step as f32 * 0.01).clamp(0.0, 1.0);
                            self.action = Some(crate::extension::Action::SetProgress {
                                key: action.clone(),
                                basis_points: (value * 10_000.0).round() as u16,
                            });
                        }
                    }
                }
                let track = Rect::from_center_size(rect.center(), vec2(rect.width(), 3.0));
                let tint = if enabled {
                    fg
                } else {
                    color(ColorSpec::MutedText)
                };
                painter.rect_filled(track, 1.5, color(ColorSpec::SurfaceVariant));
                let x = egui::lerp(track.x_range(), value);
                painter.rect_filled(
                    Rect::from_min_max(track.min, pos2(x, track.bottom())),
                    1.5,
                    tint,
                );
                painter.circle_filled(pos2(x, track.center().y), 3.0, tint);
            }
            Node::ProgressBar {
                fraction,
                label,
                marker,
            } => {
                let fraction = ratio(effects.progress.unwrap_or(*fraction));
                let track = color(
                    node.style
                        .normal
                        .background
                        .unwrap_or(ColorSpec::SurfaceVariant),
                );
                if *marker {
                    let center = rect.center().y;
                    let radius = (rect.height() * 0.5).min(2.5);
                    let x = egui::lerp(rect.left() + radius..=rect.right() - radius, fraction);
                    let line = |right| {
                        Rect::from_min_max(
                            pos2(rect.left(), center - radius * 0.7),
                            pos2(right, center + radius * 0.7),
                        )
                    };
                    painter.rect_filled(line(rect.right()), radius, track);
                    painter.rect_filled(line(x), radius, fg.gamma_multiply(0.77));
                    painter.circle_filled(pos2(x, center), radius, fg);
                    return;
                }
                let label_color = color(ColorSpec::PrimaryText);
                let mut scope = ui.new_child(
                    UiBuilder::new()
                        .id_salt(id)
                        .max_rect(rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                scope.set_clip_rect(ui.clip_rect().intersect(rect));
                scope.visuals_mut().extreme_bg_color = track;
                scope.visuals_mut().override_text_color = Some(label_color);
                let bar = egui::ProgressBar::new(fraction)
                    .desired_width(rect.width())
                    .desired_height(rect.height())
                    .corner_radius(point(node.style.normal.corner_radius.unwrap_or(4.0)))
                    .fill(if fraction > 0.0 {
                        fg
                    } else {
                        Color32::TRANSPARENT
                    });
                scope.add(if label.is_empty() {
                    bar
                } else {
                    bar.text(label.as_str())
                });
            }
            Node::ProgressRing {
                fraction,
                label,
                stroke,
                text_style,
                ring_style,
            } => {
                let radius = (rect.width().min(rect.height()) - point(*stroke)) * 0.5
                    - 0.5 / ui.ctx().pixels_per_point();
                if radius > 0.0 {
                    arc(
                        &painter,
                        rect.center(),
                        radius,
                        0.0,
                        std::f32::consts::TAU,
                        Stroke::new(point(*stroke), color(ring_style.track)),
                    );
                    arc(
                        &painter,
                        rect.center(),
                        radius,
                        if ring_style.start_angle.is_finite() {
                            ring_style.start_angle
                        } else {
                            RingStyle::default().start_angle
                        },
                        std::f32::consts::TAU
                            * ratio(effects.progress.unwrap_or(*fraction))
                            * if ring_style.clockwise { 1.0 } else { -1.0 },
                        Stroke::new(point(*stroke), fg),
                    );
                }
                self.paint_text(
                    ui,
                    rect,
                    label,
                    *text_style,
                    color(ColorSpec::PrimaryText),
                    opacity,
                );
            }
            Node::Gauge { fraction, label } => {
                let radius = (rect.width() * 0.5).min(rect.height()) - 3.0;
                if radius > 0.0 {
                    let center = pos2(rect.center().x, rect.bottom() - 2.0);
                    let pi = std::f32::consts::PI;
                    arc(
                        &painter,
                        center,
                        radius,
                        pi,
                        pi,
                        Stroke::new(3.0_f32, color(ColorSpec::Border)),
                    );
                    arc(
                        &painter,
                        center,
                        radius,
                        pi,
                        pi * ratio(effects.progress.unwrap_or(*fraction)),
                        Stroke::new(3.0_f32, fg),
                    );
                }
                self.paint_text(ui, rect, label, TextStyle::default(), fg, opacity);
            }
            Node::Sparkline(values) => chart(&painter, rect, ChartKind::Line, values, fg),
            Node::Chart { kind, values } => chart(&painter, rect, *kind, values, fg),
            Node::LineChart { points, unit } => line_chart(
                ui,
                rect,
                id,
                points,
                unit,
                fg,
                color(ColorSpec::MutedText),
                opacity,
            ),
            Node::RangeChart {
                labels,
                high,
                low,
                unit,
            } => range_chart(
                &painter,
                rect,
                labels,
                high,
                low,
                unit,
                opacity,
                color(ColorSpec::MutedText),
            ),
            Node::Control {
                kind, label, icon, ..
            } => {
                if let ControlKind::Toggle { checked } = kind {
                    let track = Rect::from_center_size(
                        pos2(rect.left() + 14.0, rect.center().y),
                        vec2(22.0, 12.0),
                    );
                    painter.rect_filled(
                        track,
                        6.0,
                        color(if *checked {
                            ColorSpec::Accent
                        } else {
                            ColorSpec::Border
                        }),
                    );
                    painter.circle_filled(
                        pos2(
                            if *checked {
                                track.right() - 6.0
                            } else {
                                track.left() + 6.0
                            },
                            track.center().y,
                        ),
                        4.0,
                        fg,
                    );
                    self.paint_text(
                        ui,
                        Rect::from_min_max(rect.min + vec2(28.0, 0.0), rect.max),
                        label,
                        TextStyle {
                            align: Align::Start,
                            ..Default::default()
                        },
                        fg,
                        opacity,
                    );
                } else if let Some(icon) = icon.as_deref().and_then(named_icon) {
                    let extent = rect.width().min(rect.height()) * 0.76;
                    let target = Rect::from_center_size(rect.center(), Vec2::splat(extent));
                    self.icons.paint(&painter, icon, target, fg, 1.0);
                } else {
                    self.paint_text(
                        ui,
                        rect.shrink2(vec2(4.0, 0.0)),
                        label,
                        TextStyle::default(),
                        fg,
                        opacity,
                    );
                }
            }
            _ => {}
        }
    }
}
