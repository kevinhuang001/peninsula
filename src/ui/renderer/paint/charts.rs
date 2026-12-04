use super::{images::paint_image, *};

#[allow(clippy::too_many_arguments)]
pub(super) fn range_chart(
    painter: &egui::Painter,
    rect: Rect,
    labels: &[String],
    high: &[f32],
    low: &[f32],
    unit: &str,
    opacity: f32,
    muted: Color32,
) {
    let count = labels.len().min(high.len()).min(low.len()).min(31);
    let pairs = high.iter().copied().zip(low.iter().copied()).take(count);
    let (minimum, maximum) = pairs
        .clone()
        .filter(|(high, low)| high.is_finite() && low.is_finite())
        .fold(
            (f32::INFINITY, f32::NEG_INFINITY),
            |(min, max), (high, low)| (min.min(low), max.max(high)),
        );
    if !minimum.is_finite() || !maximum.is_finite() || rect.width() < 74.0 || rect.height() < 56.0 {
        return;
    }
    let warm = Color32::from_rgb(255, 168, 114);
    let cool = Color32::from_rgb(105, 180, 255);
    let warm = warm.linear_multiply(opacity);
    let cool = cool.linear_multiply(opacity);
    let left = rect.left() + 13.0;
    let width = rect.width() - 26.0;
    let top = rect.top() + 15.0;
    let bottom = rect.bottom() - 27.0;
    let span = (maximum - minimum).max(1.0);
    let y = |v: f32| bottom - (v - minimum + 0.12 * span) / (1.24 * span) * (bottom - top);
    let x = |index: usize| {
        if count == 1 {
            rect.center().x
        } else {
            left + width * index as f32 / (count - 1) as f32
        }
    };
    for ratio in [0.0, 0.5, 1.0] {
        painter.hline(
            left..=left + width,
            egui::lerp(top..=bottom, ratio),
            Stroke::new(1.0_f32, muted.gamma_multiply(0.22)),
        );
    }
    let mut previous: Option<(egui::Pos2, egui::Pos2)> = None;
    for (index, (high, low)) in pairs.enumerate() {
        let x = x(index);
        painter.text(
            pos2(x, rect.bottom() - 5.0),
            egui::Align2::CENTER_BOTTOM,
            &labels[index],
            Typography::font_id(painter.ctx(), Typography::SMALL),
            muted,
        );
        if !high.is_finite() || !low.is_finite() {
            previous = None;
            continue;
        }
        let high_point = pos2(x, y(high));
        let low_point = pos2(x, y(low));
        if let Some((previous_high, previous_low)) = previous {
            painter.add(egui::Shape::convex_polygon(
                vec![previous_high, high_point, low_point, previous_low],
                cool.gamma_multiply(0.15),
                Stroke::NONE,
            ));
            painter.line_segment([previous_high, high_point], Stroke::new(1.8_f32, warm));
            painter.line_segment([previous_low, low_point], Stroke::new(1.8_f32, cool));
        }
        for (point, value, color, offset, alignment) in [
            (high_point, high, warm, -5.0, egui::Align2::CENTER_BOTTOM),
            (low_point, low, cool, 5.0, egui::Align2::CENTER_TOP),
        ] {
            painter.circle_filled(point, 2.6, color);
            if count <= 7 && width / count as f32 >= 30.0 {
                painter.text(
                    point + vec2(0.0, offset),
                    alignment,
                    format!("{value:.0}{unit}"),
                    Typography::font_id(painter.ctx(), Typography::SMALL),
                    color,
                );
            }
        }
        previous = Some((high_point, low_point));
    }
}

#[allow(clippy::too_many_arguments)] // Shared chart painter receives layout and visual context.
pub(super) fn line_chart(
    ui: &Ui,
    rect: Rect,
    id: Id,
    points: &[LineChartPoint],
    unit: &str,
    accent: Color32,
    muted: Color32,
    opacity: f32,
) {
    let points = &points[..points.len().min(31)];
    if points.is_empty() {
        return;
    }
    let values = points
        .iter()
        .filter_map(|point| point.value.filter(|v| v.is_finite()));
    let (min, max) = values
        .map(f64::from)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), value| {
            (min.min(value), max.max(value))
        });
    let span = (max - min).max(1.0) * 1.3;
    let has_images = points.iter().any(|point| point.image.is_some());
    let top = rect.top() + 20.0;
    let bottom = rect.bottom() - if has_images { 43.0 } else { 20.0 };
    if bottom <= top {
        return;
    }
    let width = rect.width() / points.len() as f32;
    let painter = ui.painter().with_clip_rect(rect);
    for level in [0.0, 0.5, 1.0] {
        painter.hline(
            rect.x_range(),
            egui::lerp(top..=bottom, level),
            Stroke::new(1.0_f32, muted.gamma_multiply(0.23)),
        );
    }

    let mut previous: Option<egui::Pos2> = None;
    for (index, point) in points.iter().enumerate() {
        let cell = Rect::from_min_size(
            rect.min + vec2(width * index as f32, 0.0),
            vec2(width, rect.height()),
        );
        let x = cell.center().x;
        let sample = point.value.filter(|v| v.is_finite()).map(|value| {
            let ratio = 0.5 + ((f64::from(value) - (min + max) * 0.5) / span) as f32;
            (pos2(x, egui::lerp(bottom..=top, ratio)), value)
        });
        let position = sample.map(|(position, _)| position);
        if let (Some(a), Some(b)) = (previous, position) {
            painter.add(egui::Shape::convex_polygon(
                vec![a, b, pos2(b.x, bottom), pos2(a.x, bottom)],
                accent.gamma_multiply(0.13),
                Stroke::NONE,
            ));
            painter.line_segment([a, b], Stroke::new(1.8_f32, accent));
        }
        previous = position;
        let labels = painter.with_clip_rect(cell);
        if let Some((position, value)) = sample {
            painter.circle_filled(position, 2.7, accent);
            let value = format!("{value:.1}");
            let value = value.strip_suffix(".0").unwrap_or(&value);
            let value = if value == "-0" { "0" } else { value };
            labels.text(
                position - vec2(0.0, 5.0),
                egui::Align2::CENTER_BOTTOM,
                format!("{value}{unit}"),
                Typography::font_id(painter.ctx(), Typography::FORM_HINT),
                accent,
            );
        } else {
            labels.text(
                pos2(x, (top + bottom) * 0.5),
                egui::Align2::CENTER_CENTER,
                "—",
                Typography::font_id(painter.ctx(), Typography::FORM_HINT),
                muted,
            );
        }
        if let Some(image) = &point.image {
            paint_image(
                ui,
                &labels,
                image,
                Rect::from_center_size(pos2(x, rect.bottom() - 26.0), Vec2::splat(28.0)),
                opacity,
            );
        }
        labels.text(
            pos2(x, rect.bottom() - 1.0),
            egui::Align2::CENTER_BOTTOM,
            &point.label,
            Typography::font_id(painter.ctx(), Typography::SMALL),
            muted,
        );
        if let Some(tooltip) = &point.tooltip {
            ui.interact(
                cell.intersect(ui.clip_rect()),
                id.with(index),
                Sense::hover(),
            )
            .on_hover_text(tooltip);
        }
    }
}

pub(super) fn chart(
    painter: &egui::Painter,
    rect: Rect,
    kind: ChartKind,
    values: &[f32],
    color: Color32,
) {
    let step = values.len().div_ceil(1024).max(1);
    let data: Vec<_> = values
        .iter()
        .step_by(step)
        .map(|v| v.is_finite().then_some(f64::from(*v)))
        .collect();
    let mut range = if kind == ChartKind::Bar {
        [0.0, 0.0]
    } else {
        [f64::INFINITY, f64::NEG_INFINITY]
    };
    for &value in data.iter().flatten() {
        range = [range[0].min(value), range[1].max(value)];
    }
    let y = |v| {
        if range[0] == range[1] {
            rect.center().y
        } else {
            rect.bottom() - ((v - range[0]) / (range[1] - range[0])) as f32 * rect.height()
        }
    };
    if kind == ChartKind::Bar {
        let width = rect.width() / data.len().max(1) as f32;
        for (i, value) in data.iter().enumerate() {
            if let Some(v) = value {
                let x = rect.left() + i as f32 * width;
                painter.rect_filled(
                    Rect::from_two_pos(
                        pos2(x + width * 0.12, y(0.0)),
                        pos2(x + width * 0.88, y(*v)),
                    ),
                    1.0,
                    color,
                );
            }
        }
    } else {
        let spacing = rect.width() / data.len().saturating_sub(1).max(1) as f32;
        let mut previous = None;
        for (i, value) in data.iter().enumerate() {
            let current = value.map(|v| pos2(rect.left() + i as f32 * spacing, y(v)));
            if let (Some(a), Some(b)) = (previous, current) {
                painter.line_segment([a, b], Stroke::new(1.5_f32, color));
            }
            previous = current;
        }
    }
}
