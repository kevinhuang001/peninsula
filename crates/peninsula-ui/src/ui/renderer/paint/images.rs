use super::*;

pub(super) fn image_size(ui: &Ui, asset: &str) -> Vec2 {
    image(ui, asset).map_or(Vec2::ZERO, |texture| texture.size_vec2())
}

pub(super) fn paint_image(ui: &Ui, painter: &egui::Painter, asset: &str, rect: Rect, opacity: f32) {
    if let Some(texture) = image(ui, asset) {
        assets::paint_texture(
            painter,
            &texture,
            rect,
            assets::uv_rect([0.0, 0.0, 1.0, 1.0]),
            ImageFit::Contain,
            0.0,
            Color32::WHITE.linear_multiply(opacity),
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn segments_paint(
    painter: &egui::Painter,
    rect: Rect,
    count: u8,
    fraction: f32,
    gap: f32,
    direction: FillDirection,
    active: Color32,
    inactive: Color32,
) {
    let count = usize::from(count.clamp(1, 64));
    let horizontal = matches!(
        direction,
        FillDirection::LeftToRight | FillDirection::RightToLeft
    );
    let reverse = matches!(
        direction,
        FillDirection::RightToLeft | FillDirection::BottomToTop
    );
    let length = if horizontal {
        rect.width()
    } else {
        rect.height()
    };
    let gap = point(gap).min(length / count as f32 * 0.85);
    let step = (length + gap) / count as f32;
    let active_count = fraction * count as f32;
    for index in 0..count {
        let offset = index as f32 * step;
        let size = step - gap;
        let segment = match (horizontal, reverse) {
            (true, false) => Rect::from_min_size(
                rect.left_top() + vec2(offset, 0.0),
                vec2(size, rect.height()),
            ),
            (true, true) => Rect::from_min_size(
                rect.right_top() - vec2(offset + size, 0.0),
                vec2(size, rect.height()),
            ),
            (false, false) => Rect::from_min_size(
                rect.left_top() + vec2(0.0, offset),
                vec2(rect.width(), size),
            ),
            (false, true) => Rect::from_min_size(
                rect.left_bottom() - vec2(0.0, offset + size),
                vec2(rect.width(), size),
            ),
        };
        let fill = (active_count - index as f32).clamp(0.0, 1.0);
        painter.rect_filled(segment, 1.0, inactive);
        if fill > 0.0 {
            painter.rect_filled(segment, 1.0, active.linear_multiply(fill));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_raster(
    ui: &Ui,
    painter: &egui::Painter,
    id: Id,
    image: &RasterImage,
    rect: Rect,
    tint: Color32,
    radius: f32,
    fit: ImageFit,
) {
    let size = image.size.map(usize::from);
    if size.iter().any(|side| !(1..=256).contains(side))
        || image.rgba.len() != size[0] * size[1] * 4
    {
        return;
    }
    let mut hasher = DefaultHasher::new();
    image.size.hash(&mut hasher);
    image.rgba.hash(&mut hasher);
    let key = hasher.finish();
    let texture_id = id.with("raster");
    let cached = ui.data(|data| data.get_temp::<(u64, egui::TextureHandle)>(texture_id));
    let texture = match cached {
        Some((previous, texture)) if previous == key => texture,
        _ => {
            let texture = ui.ctx().load_texture(
                "widget raster",
                egui::ColorImage::from_rgba_unmultiplied(size, &image.rgba),
                egui::TextureOptions::LINEAR,
            );
            ui.data_mut(|data| data.insert_temp(texture_id, (key, texture.clone())));
            texture
        }
    };
    assets::paint_texture(
        painter,
        &texture,
        rect,
        assets::uv_rect([0.0, 0.0, 1.0, 1.0]),
        fit,
        radius,
        tint,
    );
}
