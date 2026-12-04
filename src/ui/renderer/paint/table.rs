use super::*;

impl Renderer<'_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_table(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        table: &Table,
        id: Id,
        foreground: Color32,
        opacity: f32,
        depth: usize,
    ) {
        use layout::{TABLE_GAP, TABLE_HEADER_HEIGHT, TABLE_X_PADDING, TABLE_Y_PADDING};
        let layout = self.table(ui, table, rect.width(), depth);
        let painter = ui.painter().with_clip_rect(rect);
        let color = |spec| self.theme.color(ui, spec).linear_multiply(opacity);
        let surface = color(ColorSpec::SurfaceVariant);
        let divider = Stroke::new(1.0_f32, color(ColorSpec::Border).gamma_multiply(0.58));
        let header = Rect::from_min_size(rect.min, vec2(rect.width(), TABLE_HEADER_HEIGHT));
        painter.rect_filled(
            header,
            egui::CornerRadius {
                nw: 7,
                ne: 7,
                ..Default::default()
            },
            surface,
        );
        painter.hline(header.x_range(), header.bottom(), divider);
        let mut x = rect.left() + TABLE_X_PADDING;
        for (column, &width) in table.columns.iter().zip(&layout.columns) {
            self.paint_text(
                ui,
                Rect::from_min_size(pos2(x, rect.top()), vec2(width, TABLE_HEADER_HEIGHT)),
                &column.title,
                TextStyle {
                    align: column.header_align.unwrap_or(Align::Start),
                    ..table_header_style()
                },
                color(ColorSpec::SecondaryText),
                opacity,
            );
            x += width + TABLE_GAP;
        }
        let mut y = header.bottom();
        for (index, (row, height)) in table.rows.iter().zip(layout.rows).enumerate() {
            let row_rect = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), height));
            y += height;
            if row_rect.top() >= rect.bottom() {
                break;
            }
            if !ui.clip_rect().intersects(row_rect) {
                continue;
            }
            if index % 2 == 0 {
                painter.rect_filled(row_rect, 0.0, surface.gamma_multiply(0.36));
            }
            if let Some(Some(menu)) = table.row_menus.get(index) {
                let response = ui.interact(
                    row_rect.intersect(rect),
                    id.with(("row-menu", &menu.action)),
                    Sense::click(),
                );
                super::super::context_menu(&response, |ui| {
                    ui.label(&menu.title);
                    let clicked = ui.button(&menu.label).clicked();
                    if clicked {
                        self.action = Some(menu.action.clone());
                    }
                    clicked
                });
            }
            painter.hline(row_rect.x_range(), row_rect.bottom(), divider);
            let mut x = rect.left() + TABLE_X_PADDING;
            for (column, (cell, &width)) in row.iter().zip(&layout.columns).enumerate() {
                let bounds = Rect::from_min_size(
                    pos2(x, row_rect.top() + TABLE_Y_PADDING),
                    vec2(width, height - 2.0 * TABLE_Y_PADDING),
                );
                let child_id = id.with((index, column, cell.key.as_deref()));
                let mut child = ui.new_child(UiBuilder::new().id_salt(child_id).max_rect(bounds));
                child.set_clip_rect(ui.clip_rect().intersect(rect).intersect(bounds));
                let size = self.in_cell(
                    &child,
                    cell,
                    vec2(width, 0.0),
                    [Align::Stretch, Align::Start],
                    depth,
                );
                self.paint(
                    &mut child,
                    cell,
                    Rect::from_min_size(anchor(bounds, size, [Align::Start, Align::Center]), size),
                    child_id,
                    foreground,
                    opacity,
                    depth,
                );
                x += width + TABLE_GAP;
            }
        }
    }
}
