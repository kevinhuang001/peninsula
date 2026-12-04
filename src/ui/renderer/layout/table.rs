use super::*;

impl Renderer<'_> {
    pub(super) fn table_natural_width(
        &mut self,
        ui: &Ui,
        table: &Table,
        limit: f32,
        depth: usize,
    ) -> f32 {
        let columns = &table.columns[..table.columns.len().min(MAX_TRACKS)];
        let overhead = table_overhead(columns.len());
        if limit <= overhead {
            return limit;
        }
        let total = columns.iter().map(column_weight).sum::<f32>();
        let available = limit - overhead;
        let mut required: f32 = 0.0;
        for (index, column) in columns.iter().enumerate() {
            let share = column_weight(column) / total;
            let column_limit = available * share;
            let mut widest = super::super::paint::table_header_width(ui, &column.title);
            for cell in table
                .rows
                .iter()
                .take(MAX_CHILDREN)
                .filter_map(|row| row.get(index))
            {
                let size = self.measure(
                    ui,
                    cell,
                    vec2(super::super::MAX_EXTENT, 0.0),
                    [None; 2],
                    depth,
                );
                widest = widest.max(size.x);
                if widest >= column_limit {
                    return limit;
                }
            }
            required = required.max(widest / share);
        }
        (required.ceil() + overhead).min(limit)
    }

    pub(in crate::ui::renderer) fn table(
        &mut self,
        ui: &Ui,
        table: &Table,
        width: f32,
        depth: usize,
    ) -> TableLayout {
        let columns = &table.columns[..table.columns.len().min(MAX_TRACKS)];
        let available = (width - table_overhead(columns.len())).max(0.0);
        let weights: Vec<_> = columns.iter().map(column_weight).collect();
        let total: f32 = weights.iter().sum();
        let columns: Vec<_> = weights
            .into_iter()
            .map(|weight| available * weight / total)
            .collect();
        let rows = table
            .rows
            .iter()
            .take(MAX_CHILDREN)
            .map(|row| {
                row.iter()
                    .zip(&columns)
                    .map(|(cell, &width)| {
                        self.in_cell(
                            ui,
                            cell,
                            vec2(width, 0.0),
                            [Align::Stretch, Align::Start],
                            depth,
                        )
                        .y
                    })
                    .fold(15.0, f32::max)
                    + 2.0 * TABLE_Y_PADDING
            })
            .collect();
        TableLayout { columns, rows }
    }
}
