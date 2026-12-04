mod assets;

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, TextureHandle, Vec2};
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Pin,
    Dashboard,
    Database,
    Music,
    MusicNote,
    Speaker,
    SpeakerPlaying,
    Equalizer,
    EqualizerPlaying,
    MediaPlay,
    MediaPause,
    MediaPrevious,
    MediaNext,
    Moon,
    Settings,
    Battery,
    BatteryCharging,
    Chart,
    Cpu,
    Gpu,
    ArrowDown,
    ArrowUp,
    Clock,
    Close,
    Bell,
}

pub(crate) struct Icons {
    battery: TextureHandle,
    battery_charging: TextureHandle,
    arrow_down: TextureHandle,
    arrow_up: TextureHandle,
    clock: TextureHandle,
    close: TextureHandle,
    widget_icons: HashMap<&'static str, TextureHandle>,
    toolbar_icons: [TextureHandle; 5],
}

impl Icons {
    pub fn paint_widget_icon(&self, painter: &Painter, name: &str, rect: Rect, tint: Color32) {
        if let Some(texture) = self.widget_icons.get(name) {
            painter.image(
                texture.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                tint,
            );
        }
    }

    pub fn paint(&self, painter: &Painter, icon: Icon, rect: Rect, color: Color32, opacity: f32) {
        if matches!(
            icon,
            Icon::Database | Icon::Dashboard | Icon::Pin | Icon::Moon | Icon::Settings
        ) {
            let index = match icon {
                Icon::Database => 0,
                Icon::Dashboard => 1,
                Icon::Pin => 2,
                Icon::Moon => 3,
                Icon::Settings => 4,
                _ => unreachable!(),
            };
            painter.image(
                self.toolbar_icons[index].id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                color.linear_multiply(opacity),
            );
            return;
        }
        if matches!(icon, Icon::Cpu) {
            paint_cpu(painter, rect, color.linear_multiply(opacity));
            return;
        }
        if matches!(icon, Icon::Chart) {
            let origin = rect.min;
            let unit = rect.width().min(rect.height()) / 24.0;
            let point = |x: f32, y: f32| origin + Vec2::new(x, y) * unit;
            let stroke = Stroke::new(1.7 * unit, color.linear_multiply(opacity));
            painter.line_segment([point(3.0, 3.0), point(3.0, 21.0)], stroke);
            painter.line_segment([point(3.0, 21.0), point(21.0, 21.0)], stroke);
            painter.add(egui::Shape::line(
                vec![
                    point(5.0, 16.0),
                    point(10.0, 11.0),
                    point(14.0, 14.0),
                    point(20.0, 6.0),
                ],
                stroke,
            ));
            return;
        }
        if matches!(icon, Icon::Gpu) {
            paint_gpu(painter, rect, color.linear_multiply(opacity));
            return;
        }
        if matches!(icon, Icon::Bell) {
            let c = rect.center();
            let r = rect.width().min(rect.height()) * 0.30;
            let stroke = Stroke::new(1.2_f32, color.linear_multiply(opacity));
            painter.add(eframe::egui::Shape::line(
                vec![
                    c + Vec2::new(-r * 1.25, r * 0.65),
                    c + Vec2::new(-r, 0.0),
                    c + Vec2::new(-r * 0.8, -r * 0.75),
                    c + Vec2::new(0.0, -r),
                    c + Vec2::new(r * 0.8, -r * 0.75),
                    c + Vec2::new(r, 0.0),
                    c + Vec2::new(r * 1.25, r * 0.65),
                    c + Vec2::new(-r * 1.25, r * 0.65),
                ],
                stroke,
            ));
            painter.circle_filled(c + Vec2::new(0.0, r), 0.9, stroke.color);
            return;
        }
        if matches!(icon, Icon::Equalizer | Icon::EqualizerPlaying) {
            let playing = matches!(icon, Icon::EqualizerPlaying)
                && !crate::ui::renderer::reduced_motion(painter.ctx());
            let time = painter.ctx().input(|input| input.time) as f32;
            paint_equalizer(
                painter,
                rect,
                color.linear_multiply(opacity),
                playing.then_some(time),
            );
            if playing {
                painter
                    .ctx()
                    .request_repaint_after(std::time::Duration::from_millis(33));
            }
            return;
        }
        if matches!(icon, Icon::Speaker | Icon::SpeakerPlaying) {
            let playing = matches!(icon, Icon::SpeakerPlaying)
                && !crate::ui::renderer::reduced_motion(painter.ctx());
            let time = painter.ctx().input(|input| input.time) as f32;
            paint_speaker(
                painter,
                rect,
                color.linear_multiply(opacity),
                if playing { Some(time) } else { None },
            );
            if playing {
                painter
                    .ctx()
                    .request_repaint_after(std::time::Duration::from_millis(16));
            }
            return;
        }
        if matches!(icon, Icon::Music) {
            let origin = rect.center();
            let unit = rect.width().min(rect.height()) / 24.0;
            let point = |x, y| origin + Vec2::new(x, y) * unit;
            let color = color.linear_multiply(opacity);
            let stroke = Stroke::new(1.8 * unit, color);
            painter.line_segment([point(-3.0, 5.0), point(-3.0, -7.0)], stroke);
            painter.line_segment([point(8.0, 2.0), point(8.0, -10.0)], stroke);
            painter.line_segment([point(-3.0, -7.0), point(8.0, -10.0)], stroke);
            painter.circle_filled(point(-5.4, 5.7), 2.8 * unit, color);
            painter.circle_filled(point(5.6, 2.7), 2.8 * unit, color);
            return;
        }
        if matches!(
            icon,
            Icon::MusicNote
                | Icon::MediaPlay
                | Icon::MediaPause
                | Icon::MediaPrevious
                | Icon::MediaNext
        ) {
            paint_media_icon(painter, icon, rect, color.linear_multiply(opacity));
            return;
        }
        let texture = match icon {
            Icon::Battery => &self.battery,
            Icon::BatteryCharging => &self.battery_charging,
            Icon::Cpu
            | Icon::Chart
            | Icon::Gpu
            | Icon::Bell
            | Icon::Dashboard
            | Icon::Database
            | Icon::Pin
            | Icon::Moon
            | Icon::Settings
            | Icon::Music
            | Icon::MusicNote
            | Icon::Speaker
            | Icon::SpeakerPlaying
            | Icon::Equalizer
            | Icon::EqualizerPlaying
            | Icon::MediaPlay
            | Icon::MediaPause
            | Icon::MediaPrevious
            | Icon::MediaNext => unreachable!(),
            Icon::ArrowDown => &self.arrow_down,
            Icon::ArrowUp => &self.arrow_up,
            Icon::Clock => &self.clock,
            Icon::Close => &self.close,
        };
        painter.image(
            texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            color.linear_multiply(opacity),
        );
    }
}

/// Six centered, rounded bars matching the capsule waveform reference.
fn paint_equalizer(painter: &Painter, rect: Rect, color: Color32, time: Option<f32>) {
    let unit = (rect.width() / 32.0).min(rect.height() / 24.0);
    for (index, height) in [8.0, 16.0, 18.0, 10.0, 5.0, 5.0].into_iter().enumerate() {
        let pulse = time.map_or(1.0, |t| {
            let speed = [5.2, 6.4, 4.9, 5.8, 4.5, 5.5][index];
            0.55 + 0.45 * ((t * speed + index as f32 * 1.1).sin() * 0.5 + 0.5)
        });
        let center = rect.center() + Vec2::new((index as f32 - 2.5) * 5.5 * unit, 0.0);
        painter.rect_filled(
            Rect::from_center_size(center, Vec2::new(3.4, height * pulse) * unit),
            2.0 * unit,
            color,
        );
    }
}

/// A speaker cabinet with a pulsing woofer and a small rhythmic shake.
fn paint_speaker(painter: &Painter, rect: Rect, color: Color32, time: Option<f32>) {
    let unit = rect.width().min(rect.height()) / 24.0;
    let beat = time.map_or(0.0, |t| (t * 10.0).sin());
    let shake = time.map_or(0.0, |t| (t * 28.0).sin() * 0.65);
    let center = rect.center() + Vec2::new(shake, -beat.abs() * 0.55) * unit;
    let at = |x, y| center + Vec2::new(x, y) * unit;
    let stroke = Stroke::new((1.5 * unit).max(0.8), color);
    painter.rect_stroke(
        Rect::from_min_max(at(-6.0, -9.0), at(6.0, 9.0)),
        2.0 * unit,
        stroke,
        egui::StrokeKind::Inside,
    );
    painter.circle_stroke(at(0.0, -4.5), 1.6 * unit, stroke);
    painter.circle_stroke(at(0.0, 3.0), (3.4 + beat * 0.45) * unit, stroke);
    painter.circle_filled(at(0.0, 3.0), (1.15 + beat * 0.20) * unit, color);
    if time.is_some() {
        for side in [-1.0, 1.0] {
            painter.add(egui::Shape::line(
                vec![
                    at(side * 8.5, -3.0 - beat * 0.5),
                    at(side * (9.5 + beat.abs() * 0.7), 0.0),
                    at(side * 8.5, 3.0 + beat * 0.5),
                ],
                stroke,
            ));
        }
    }
}

fn paint_media_icon(painter: &Painter, icon: Icon, rect: Rect, color: Color32) {
    let center = rect.center();
    let unit = rect.width().min(rect.height()) / 24.0;
    let at = |x, y| center + Vec2::new(x, y) * unit;
    let triangle = |middle: f32, direction: f32| {
        painter.add(egui::Shape::convex_polygon(
            vec![
                at(middle - 4.8 * direction, -7.0),
                at(middle + 5.6 * direction, 0.0),
                at(middle - 4.8 * direction, 7.0),
            ],
            color,
            Stroke::NONE,
        ));
    };
    match icon {
        Icon::MediaPlay => triangle(0.0, 1.0),
        Icon::MediaPrevious | Icon::MediaNext => {
            let direction = if matches!(icon, Icon::MediaPrevious) {
                -1.0
            } else {
                1.0
            };
            triangle(-5.4, direction);
            triangle(5.4, direction);
        }
        Icon::MediaPause => {
            for x in [-4.7, 4.7] {
                painter.rect_filled(
                    Rect::from_center_size(at(x, 0.0), Vec2::new(4.8, 19.0) * unit),
                    1.3 * unit,
                    color,
                );
            }
        }
        Icon::MusicNote => {
            let stroke = Stroke::new(1.8 * unit, color);
            painter.line_segment([at(1.0, 5.0), at(1.0, -8.0)], stroke);
            painter.line_segment([at(1.0, -8.0), at(6.5, -4.5)], stroke);
            painter.circle_filled(at(-2.1, 5.9), 3.1 * unit, color);
        }
        _ => unreachable!(),
    }
}

fn paint_cpu(painter: &Painter, rect: Rect, color: Color32) {
    let body = Rect::from_center_size(rect.center(), Vec2::splat(rect.width() * 0.52));
    let stroke = Stroke::new(1.15_f32, color);
    painter.rect_stroke(body, 1.5, stroke, egui::StrokeKind::Inside);
    painter.rect_stroke(body.shrink(2.0), 0.5, stroke, egui::StrokeKind::Inside);
    for offset in [-2.0_f32, 0.0, 2.0] {
        let x = rect.center().x + offset;
        let y = rect.center().y + offset;
        painter.line_segment(
            [Pos2::new(x, body.top() - 2.0), Pos2::new(x, body.top())],
            stroke,
        );
        painter.line_segment(
            [
                Pos2::new(x, body.bottom()),
                Pos2::new(x, body.bottom() + 2.0),
            ],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(body.left() - 2.0, y), Pos2::new(body.left(), y)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(body.right(), y), Pos2::new(body.right() + 2.0, y)],
            stroke,
        );
    }
}

fn paint_gpu(painter: &Painter, rect: Rect, color: Color32) {
    let body = Rect::from_center_size(
        rect.center(),
        Vec2::new(rect.width() * 0.9, rect.height() * 0.66),
    );
    let stroke = Stroke::new(1.15_f32, color);
    painter.rect_stroke(body, 1.5, stroke, egui::StrokeKind::Inside);
    let fan = Pos2::new(body.left() + body.width() * 0.38, body.center().y);
    painter.circle_stroke(fan, rect.width() * 0.16, stroke);
    painter.circle_filled(fan, rect.width() * 0.045, color);
    for offset in [-2.0_f32, 0.0, 2.0] {
        let y = body.center().y + offset;
        painter.line_segment(
            [
                Pos2::new(body.right() - 3.0, y),
                Pos2::new(body.right() - 1.0, y),
            ],
            stroke,
        );
    }
    painter.line_segment(
        [
            Pos2::new(body.left() + 3.0, body.bottom()),
            Pos2::new(body.left() + 3.0, rect.bottom()),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(body.right() - 3.0, body.bottom()),
            Pos2::new(body.right() - 3.0, rect.bottom()),
        ],
        stroke,
    );
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod live_indicator_tests;
