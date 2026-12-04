use super::*;

pub(super) fn supports_progress(mut node: &ViewNode) -> bool {
    for _ in 0..MAX_DEPTH {
        match &node.kind {
            Node::Motion { child, .. } => node = child,
            Node::ProgressRing { .. }
            | Node::ProgressBar { .. }
            | Node::Gauge { .. }
            | Node::SegmentedIndicator { .. } => return true,
            _ => return false,
        }
    }
    false
}

pub(super) fn ratio(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub(super) fn arc(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    start: f32,
    sweep: f32,
    stroke: Stroke,
) {
    if sweep.abs() <= 0.0 || radius <= 0.0 {
        return;
    }
    // Keep adjacent vertices within two physical pixels, including on Retina.
    let segments = (sweep.abs() * radius * painter.ctx().pixels_per_point() / 2.0)
        .ceil()
        .clamp(2.0, 4096.0) as usize;
    let closed = sweep.abs() >= std::f32::consts::TAU - 0.0001;
    let points: Vec<_> = (0..=segments)
        .take(if closed { segments } else { segments + 1 })
        .map(|i| {
            let angle = start + sweep * i as f32 / segments as f32;
            center + vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    if closed {
        painter.add(egui::Shape::closed_line(points, stroke));
    } else {
        let first = points[0];
        let last = *points.last().unwrap();
        painter.add(egui::Shape::line(points, stroke));
        painter.circle_filled(first, stroke.width * 0.5, stroke.color);
        painter.circle_filled(last, stroke.width * 0.5, stroke.color);
    }
}
