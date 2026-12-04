use super::*;

impl Effects {
    pub(in crate::ui::renderer) fn has_transform(self) -> bool {
        self.translation != Vec2::ZERO || self.scale != 1.0 || self.rotation != 0.0
    }

    pub(in crate::ui::renderer) fn transform_shapes(
        self,
        ui: &Ui,
        start: egui::layers::ShapeIdx,
        center: egui::Pos2,
    ) {
        let layer = ui.layer_id();
        let clip = ui.clip_rect();
        let transform = egui::emath::TSTransform::new(
            self.translation + center.to_vec2() * (1.0 - self.scale),
            self.scale,
        );
        let rotation = egui::emath::Rot2::from_angle(self.rotation);
        let rotation_center = center + self.translation;
        let transform_clip = |rect: Rect| {
            if rect == clip {
                return clip;
            }
            let rect = transform.mul_rect(rect);
            let bounds = if self.rotation == 0.0 {
                rect
            } else {
                Rect::from_points(
                    &[
                        rect.left_top(),
                        rect.right_top(),
                        rect.left_bottom(),
                        rect.right_bottom(),
                    ]
                    .map(|point| rotation_center + rotation * (point - rotation_center)),
                )
            };
            bounds.intersect(clip)
        };
        if self.rotation == 0.0 {
            ui.ctx().graphics_mut(|graphics| {
                let list = graphics.entry(layer);
                for index in start.0..list.next_idx().0 {
                    list.mutate_shape(egui::layers::ShapeIdx(index), |entry| {
                        entry.shape.transform(transform);
                        entry.clip_rect = transform_clip(entry.clip_rect);
                    });
                }
            });
            return;
        }

        let shapes = ui.ctx().graphics(|graphics| {
            graphics.get(layer).map_or_else(Vec::new, |list| {
                list.all_entries().skip(start.0).cloned().collect()
            })
        });
        // Tessellate before rotation so text, circles and textures share the same transform.
        for (index, mut entry) in shapes.into_iter().enumerate() {
            let bounds = transform_clip(entry.clip_rect);
            entry.shape.transform(transform);
            entry.clip_rect = Rect::EVERYTHING;
            let meshes = ui
                .ctx()
                .tessellate(vec![entry], ui.ctx().pixels_per_point());
            let shapes = meshes
                .into_iter()
                .filter_map(|item| {
                    if let egui::epaint::Primitive::Mesh(mut mesh) = item.primitive {
                        mesh.rotate(rotation, rotation_center);
                        Some(egui::Shape::mesh(mesh))
                    } else {
                        None
                    }
                })
                .collect();
            ui.ctx().graphics_mut(|graphics| {
                graphics.entry(layer).set(
                    egui::layers::ShapeIdx(start.0 + index),
                    bounds,
                    egui::Shape::Vec(shapes),
                );
            });
        }
    }
}
