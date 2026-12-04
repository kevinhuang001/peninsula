use super::*;

impl Renderer<'_> {
    pub(super) fn grid(
        &mut self,
        ui: &Ui,
        grid: &Grid,
        children: &[ViewNode],
        available: Vec2,
        depth: usize,
    ) -> Layout {
        let gx = point(grid.column_gap.unwrap_or(self.theme.gap));
        let gy = point(grid.row_gap.unwrap_or(self.theme.gap));
        let columns = match &grid.columns {
            Columns::Tracks(tracks) if !tracks.is_empty() => {
                tracks[..tracks.len().min(MAX_TRACKS)].to_vec()
            }
            Columns::Tracks(_) => vec![Track::Auto],
            Columns::AutoFit {
                min_item_width,
                max_columns,
            } => {
                let min = point(*min_item_width).max(1.0);
                let n = (((available.x + gx) / (min + gx)).floor() as usize)
                    .clamp(1, (*max_columns).clamp(1, MAX_TRACKS));
                vec![Track::Fraction(1.0); n]
            }
        };
        let children = &children[..children.len().min(MAX_CHILDREN)];
        let positions = place(children, columns.len(), grid.rows.len(), grid.auto_flow);
        let rows = positions
            .iter()
            .flatten()
            .map(|cell| cell.y + cell.h)
            .max()
            .unwrap_or(0)
            .max(grid.rows.len().min(MAX_TRACKS));
        let y_tracks: Vec<_> = (0..rows)
            .map(|i| grid.rows.get(i).copied().unwrap_or(Track::Auto))
            .collect();
        let mut intrinsic = vec![Vec2::ZERO; children.len()];
        for (index, cell) in positions.iter().enumerate() {
            if let Some(cell) = cell {
                // Measure intrinsic tracks against the host width. An equal
                // share would truncate an Auto column beside a narrow Fixed one.
                let width = if matches!(children[index].size.width, Size::Percent(_)) {
                    available.x * cell.w as f32 / columns.len() as f32
                } else {
                    available.x
                };
                intrinsic[index] = self.measure(
                    ui,
                    &children[index],
                    vec2(width, available.y),
                    [None; 2],
                    depth,
                );
            }
        }
        let widths = tracks(
            &columns,
            available.x,
            gx,
            positions
                .iter()
                .zip(&intrinsic)
                .filter_map(|(cell, size)| cell.map(|c| (c.x, c.w, size.x))),
        );
        for (index, cell) in positions.iter().enumerate() {
            if let Some(cell) = cell {
                let width = extent(&widths, cell.x, cell.w, gx);
                let child = &children[index];
                let forced = match child.size.width {
                    Size::Auto | Size::Fill(_) | Size::MinMax { .. } => Some(width),
                    _ => None,
                };
                intrinsic[index] =
                    self.measure(ui, child, vec2(width, available.y), [forced, None], depth);
            }
        }
        let heights = tracks(
            &y_tracks,
            available.y,
            gy,
            positions
                .iter()
                .zip(&intrinsic)
                .filter_map(|(cell, size)| cell.map(|c| (c.y, c.h, size.y))),
        );
        let mut result = Layout {
            size: vec2(
                extent(&widths, 0, widths.len(), gx),
                extent(&heights, 0, heights.len(), gy),
            ),
            ..Layout::default()
        };
        for (index, cell) in positions.into_iter().enumerate() {
            let Some(cell) = cell else {
                continue;
            };
            let available = vec2(
                extent(&widths, cell.x, cell.w, gx),
                extent(&heights, cell.y, cell.h, gy),
            );
            let size = self.in_cell(ui, &children[index], available, [Align::Stretch; 2], depth);
            result.push(
                index,
                pos2(
                    extent(&widths, 0, cell.x, gx) + if cell.x > 0 { gx } else { 0.0 },
                    extent(&heights, 0, cell.y, gy) + if cell.y > 0 { gy } else { 0.0 },
                ),
                size,
            );
        }
        result
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Cell {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

/// Reserve explicitly placed cells first. Conflicting positions fall back to
/// auto placement, so a responsive grid cannot silently hide a child.
fn place(
    children: &[ViewNode],
    columns: usize,
    explicit_rows: usize,
    flow: AutoFlow,
) -> Vec<Option<Cell>> {
    let rows = MAX_TRACKS.max(children.len());
    let mut occupied = vec![false; columns * rows];
    let mut placed = vec![None; children.len()];
    let area = |c: Cell| {
        (c.y..c.y + c.h).flat_map(move |y| (c.x..c.x + c.w).map(move |x| y * columns + x))
    };
    let mut dense_rows = explicit_rows
        .clamp(1, rows)
        .max(children.len().div_ceil(columns));
    for child in children {
        let p = child.placement;
        dense_rows = dense_rows.max(
            p.row
                .unwrap_or(0)
                .min(rows - 1)
                .saturating_add(p.row_span.clamp(1, rows))
                .min(rows),
        );
    }
    for priority in (0..=2).rev() {
        for (index, child) in children.iter().enumerate() {
            let p = child.placement;
            let explicit = usize::from(p.column.is_some()) + usize::from(p.row.is_some());
            if placed[index].is_some() || (priority > 0 && priority != explicit) {
                continue;
            }
            let w = p.column_span.clamp(1, columns);
            let h = p.row_span.clamp(1, rows);
            let x = p.column.map(|x| x.min(columns - w));
            let y = p.row.map(|y| y.min(rows - h));
            let mut try_cell = |x, y| {
                let c = Cell { x, y, w, h };
                if x + w > columns || y + h > rows || area(c).any(|i| occupied[i]) {
                    return false;
                }
                for i in area(c) {
                    occupied[i] = true;
                }
                placed[index] = Some(c);
                true
            };
            if priority == 2 {
                try_cell(x.unwrap(), y.unwrap());
            } else if priority == 1 {
                if let Some(x) = x {
                    (0..rows).any(|y| try_cell(x, y));
                }
                if let Some(y) = y {
                    (0..columns).any(|x| try_cell(x, y));
                }
            } else if flow == AutoFlow::Column {
                let _ = (0..columns)
                    .any(|x| (0..dense_rows.saturating_sub(h - 1)).any(|y| try_cell(x, y)))
                    || (dense_rows.saturating_sub(h - 1)..rows)
                        .any(|y| (0..columns).any(|x| try_cell(x, y)));
            } else {
                (0..rows).any(|y| (0..columns).any(|x| try_cell(x, y)));
            }
        }
    }
    placed
}

fn extent(tracks: &[f32], start: usize, count: usize, gap: f32) -> f32 {
    tracks[start..start + count].iter().sum::<f32>() + count.saturating_sub(1) as f32 * gap
}

fn tracks(
    tracks: &[Track],
    available: f32,
    gap: f32,
    requirements: impl Iterator<Item = (usize, usize, f32)>,
) -> Vec<f32> {
    let mut sizes: Vec<_> = tracks
        .iter()
        .map(|t| match *t {
            Track::Fixed(value) | Track::MinMax { min: value, .. } => point(value),
            _ => 0.0,
        })
        .collect();
    let limits: Vec<_> = tracks
        .iter()
        .zip(&sizes)
        .map(|(t, base)| match *t {
            Track::Fixed(_) => *base,
            Track::MinMax { max, .. } => point(max).max(*base),
            _ => super::super::MAX_EXTENT,
        })
        .collect();
    let weights: Vec<_> = tracks
        .iter()
        .map(|t| match *t {
            Track::Fraction(w) => point(w),
            _ => 0.0,
        })
        .collect();
    let mut needs: Vec<_> = requirements.collect();
    needs.sort_by_key(|&(_, span, _)| span);
    for (start, span, size) in needs {
        let end = start + span;
        let deficit = size - extent(&sizes, start, span, gap);
        let intrinsic: Vec<_> = tracks[start..end]
            .iter()
            .map(|t| {
                if matches!(t, Track::Auto | Track::MinMax { .. }) {
                    1.0
                } else {
                    0.0
                }
            })
            .collect();
        distribute(
            &mut sizes[start..end],
            &intrinsic,
            &limits[start..end],
            deficit,
        );
    }
    let free = available - extent(&sizes, 0, sizes.len(), gap);
    distribute(&mut sizes, &weights, &limits, free);
    sizes
}

pub(super) fn distribute(sizes: &mut [f32], weights: &[f32], limits: &[f32], mut free: f32) {
    // Redistribute unused space when a weighted item hits a maximum.
    while free > 0.01 {
        let sum: f32 = (0..sizes.len())
            .filter(|&i| limits[i] - sizes[i] > 0.001)
            .map(|i| weights[i])
            .sum();
        if sum <= 0.0 {
            break;
        }
        let mut used = 0.0;
        for i in 0..sizes.len() {
            let amount = (free * weights[i] / sum).min(limits[i] - sizes[i]).max(0.0);
            sizes[i] += amount;
            used += amount;
        }
        if used <= 0.001 {
            break;
        }
        free -= used;
    }
}
