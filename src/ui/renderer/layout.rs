mod flow;

mod grid;
use grid::distribute;
mod table;

use super::{point, Renderer, MAX_DEPTH};
use crate::contracts::view::*;
use eframe::egui::{pos2, vec2, Pos2, Rect, Ui, Vec2};

const MAX_TRACKS: usize = 128;
const MAX_CHILDREN: usize = 512;

#[derive(Default)]
pub(super) struct Layout {
    pub size: Vec2,
    pub cells: Vec<(usize, Rect)>,
}

impl Layout {
    fn push(&mut self, index: usize, at: Pos2, size: Vec2) {
        self.cells.push((index, Rect::from_min_size(at, size)));
    }
}

pub(super) const TABLE_HEADER_HEIGHT: f32 = 29.0;
pub(super) const TABLE_X_PADDING: f32 = 10.0;
pub(super) const TABLE_Y_PADDING: f32 = 6.0;
pub(super) const TABLE_GAP: f32 = 10.0;

pub(super) struct TableLayout {
    pub columns: Vec<f32>,
    pub rows: Vec<f32>,
}

fn table_overhead(column_count: usize) -> f32 {
    2.0 * TABLE_X_PADDING + TABLE_GAP * column_count.saturating_sub(1) as f32
}

fn column_weight(column: &TableColumn) -> f32 {
    point(column.weight).max(0.01)
}

impl TableLayout {
    fn height(&self) -> f32 {
        TABLE_HEADER_HEIGHT + self.rows.iter().sum::<f32>()
    }
}

pub(super) fn inset(rect: Rect, [left, top, right, bottom]: [f32; 4]) -> Rect {
    let min = (rect.min + vec2(point(left), point(top))).min(rect.max);
    Rect::from_min_max(min, (rect.max - vec2(point(right), point(bottom))).max(min))
}

pub(super) struct Axis {
    pub(super) mode: Size,
    min: f32,
    max: f32,
}

impl Axis {
    fn new(mode: Size, min: Option<f32>, max: Option<f32>) -> Self {
        let (floor, ceiling) = match mode {
            Size::MinMax { min, max } => (point(min), point(max)),
            _ => (0.0, super::MAX_EXTENT),
        };
        let min = min.map_or(floor, |value| floor.max(point(value)));
        let max = max
            .map_or(ceiling, |value| ceiling.min(point(value)))
            .max(min);
        Self { mode, min, max }
    }

    pub(super) fn definite(&self, available: f32) -> Option<f32> {
        match self.mode {
            Size::Fixed(value) => Some(self.bound(value)),
            Size::Percent(value) => Some(self.bound(available * point(value).min(1.0))),
            Size::Auto | Size::Fill(_) | Size::MinMax { .. } => None,
        }
    }

    pub(super) fn bound(&self, value: f32) -> f32 {
        point(value).clamp(self.min, self.max)
    }
}

fn stretch_cross(axis: &Axis, align: Align) -> bool {
    matches!(axis.mode, Size::Fill(_))
        || (align == Align::Stretch && matches!(axis.mode, Size::Auto | Size::MinMax { .. }))
}

pub(super) fn axes(size: SizeSpec) -> [Axis; 2] {
    [
        Axis::new(size.width, size.min_width, size.max_width),
        Axis::new(size.height, size.min_height, size.max_height),
    ]
}

fn node_size(node: &ViewNode) -> SizeSpec {
    let mut size = node.size;
    if let Node::Capsule(capsule) = &node.kind {
        if size.width == Size::Auto {
            size.width = capsule.layout.width;
        }
        if size.height == Size::Auto {
            size.height = capsule.layout.height;
        }
    }
    size
}

pub(super) fn offset(align: Align, spare: f32) -> f32 {
    let spare = spare.max(0.0);
    match align {
        Align::Start | Align::Stretch => 0.0,
        Align::Center => spare * 0.5,
        Align::End => spare,
    }
}

pub(super) fn scrolls(node: &ViewNode, axis: usize, depth: usize, remaining: &mut usize) -> bool {
    if depth == MAX_DEPTH || *remaining == 0 {
        return false;
    }
    *remaining -= 1;
    match &node.kind {
        Node::Scroll(axes, child) => {
            axes.axes()[axis] || scrolls(child, axis, depth + 1, remaining)
        }
        Node::Capsule(capsule) => {
            matches!(capsule.layout.overflow, Overflow::Scroll(axes) if axes.axes()[axis])
                || scrolls(&capsule.content, axis, depth + 1, remaining)
                || scrolls(&capsule.leading, axis, depth + 1, remaining)
        }
        Node::Container(child)
        | Node::Motion { child, .. }
        | Node::ActionArea { content: child, .. } => scrolls(child, axis, depth + 1, remaining),
        Node::Table(table) => table
            .rows
            .iter()
            .take(MAX_CHILDREN)
            .flat_map(|row| row.iter().take(table.columns.len().min(MAX_TRACKS)))
            .any(|child| scrolls(child, axis, depth + 1, remaining)),
        Node::Row(_, children)
        | Node::Column(_, children)
        | Node::Wrap(_, children)
        | Node::Grid(_, children)
        | Node::Stack(_, children) => children
            .iter()
            .take(MAX_CHILDREN)
            .any(|child| scrolls(child, axis, depth + 1, remaining)),
        _ => false,
    }
}

impl Renderer<'_> {
    /// 'available' is the reference for percentages. 'forced' is an already
    /// resolved allocation, e.g. a weighted share or a stretched grid cell.
    pub(super) fn measure(
        &mut self,
        ui: &Ui,
        node: &ViewNode,
        available: Vec2,
        forced: [Option<f32>; 2],
        depth: usize,
    ) -> Vec2 {
        if depth >= MAX_DEPTH {
            return Vec2::ZERO;
        }
        let key = (
            node as *const ViewNode,
            available.x.to_bits(),
            available.y.to_bits(),
            forced.map(|value| value.map(f32::to_bits)),
            depth,
        );
        if let Some(size) = self.measured.get(&key) {
            return *size;
        }
        if self.measure_remaining == 0 {
            return Vec2::ZERO;
        }
        self.measure_remaining -= 1;
        let spec = node_size(node);
        let axes = axes(spec);
        let mut explicit = [
            forced[0]
                .map(|v| axes[0].bound(v))
                .or_else(|| axes[0].definite(available.x)),
            forced[1]
                .map(|v| axes[1].bound(v))
                .or_else(|| axes[1].definite(available.y)),
        ];
        let ratio = spec.aspect_ratio.filter(|r| r.is_finite() && *r > 0.0);
        if let Some(ratio) = ratio {
            match explicit {
                [Some(w), None] => explicit[1] = Some(axes[1].bound(w / ratio)),
                [None, Some(h)] => explicit[0] = Some(axes[0].bound(h * ratio)),
                [Some(w), Some(h)] if forced[0].is_some() || forced[1].is_some() => {
                    // Keep fixed dimensions authoritative; otherwise fit the ratio in the cell.
                    if forced[0].is_none() || (forced[1].is_some() && w / ratio <= h) {
                        explicit[1] = Some(axes[1].bound(w / ratio));
                    } else {
                        explicit[0] = Some(axes[0].bound(h * ratio));
                    }
                }
                _ => {}
            }
        }
        if let [Some(w), Some(h)] = explicit {
            let size = vec2(w, h);
            self.measured.insert(key, size);
            return size;
        }
        let available = vec2(
            explicit[0].unwrap_or_else(|| axes[0].bound(available.x)),
            explicit[1].unwrap_or_else(|| axes[1].bound(available.y)),
        );
        let padding = node.style.padding.map(point);
        let extras = vec2(padding[0] + padding[2], padding[1] + padding[3]);
        let inner = (available - extras).max(Vec2::ZERO);
        let native = match &node.kind {
            Node::Capsule(capsule) => {
                // Unspecified height uses the intrinsic heights of both regions.
                let inner = vec2(inner.x, explicit[1].map_or(0.0, |_| inner.y));
                self.measure_capsule(ui, capsule, inner, depth + 1)
            }
            Node::Table(table) => {
                let width = if explicit[0].is_some() {
                    inner.x
                } else {
                    self.table_natural_width(ui, table, inner.x, depth + 1)
                };
                vec2(width, self.table(ui, table, width, depth + 1).height())
            }
            _ => self
                .layout(ui, node, inner, depth + 1)
                .map_or_else(|| self.leaf_size(ui, node, inner), |layout| layout.size),
        };
        let mut size = native + extras;
        if let Some(ratio) = ratio {
            if explicit == [None, None] {
                size.y = size.y.max(size.x / ratio);
                size.x = size.y * ratio;
            }
        }
        let size = vec2(
            explicit[0].unwrap_or_else(|| axes[0].bound(size.x)),
            explicit[1].unwrap_or_else(|| axes[1].bound(size.y)),
        );
        self.measured.insert(key, size);
        size
    }

    pub(super) fn layout(
        &mut self,
        ui: &Ui,
        node: &ViewNode,
        available: Vec2,
        depth: usize,
    ) -> Option<Layout> {
        if depth > MAX_DEPTH {
            return Some(Layout::default());
        }
        Some(match &node.kind {
            Node::Row(flow, children) => self.flow(ui, children, *flow, available, true, depth),
            Node::Column(flow, children) => self.flow(ui, children, *flow, available, false, depth),
            Node::Wrap(flow, children) => self.flow(
                ui,
                children,
                Flow {
                    wrap: true,
                    ..*flow
                },
                available,
                true,
                depth,
            ),
            Node::Grid(grid, children) => self.grid(ui, grid, children, available, depth),
            Node::Stack(align, children) => {
                let mut result = Layout::default();
                for (index, child) in children.iter().take(MAX_CHILDREN).enumerate() {
                    let size = self.in_cell(ui, child, available, *align, depth);
                    result.size = result.size.max(size);
                    result.push(
                        index,
                        pos2(
                            offset(align[0], available.x - size.x),
                            offset(align[1], available.y - size.y),
                        ),
                        size,
                    );
                }
                result
            }
            Node::Motion { child, .. } => {
                let size = self.in_cell(ui, child, available, [Align::Start; 2], depth);
                let mut result = Layout {
                    size,
                    ..Layout::default()
                };
                result.push(0, Pos2::ZERO, size);
                result
            }
            Node::Container(child) | Node::ActionArea { content: child, .. } => {
                let size = self.in_cell(ui, child, available, [Align::Start; 2], depth);
                let mut result = Layout {
                    size,
                    ..Layout::default()
                };
                result.push(0, Pos2::ZERO, size);
                result
            }
            Node::Scroll(_, child) => {
                let size = self
                    .in_cell(ui, child, available, [Align::Start; 2], depth)
                    .min(available);
                Layout {
                    size,
                    ..Layout::default()
                }
            }
            _ => return None,
        })
    }

    pub(super) fn overflow_extent(
        &mut self,
        ui: &Ui,
        node: &ViewNode,
        size: Vec2,
        depth: usize,
        budget: &mut usize,
    ) -> Vec2 {
        if *budget == 0 || depth >= MAX_DEPTH || node.clip || matches!(node.kind, Node::Scroll(..))
        {
            return size;
        }
        *budget -= 1;
        let Some(children) = children(node) else {
            return size;
        };
        let inner = inset(Rect::from_min_size(Pos2::ZERO, size), node.style.padding);
        let Some(layout) = self.layout(ui, node, inner.size(), depth + 1) else {
            return size;
        };
        let trailing = size - inner.max.to_vec2();
        layout
            .cells
            .into_iter()
            .fold(size, |extent, (index, rect)| {
                extent.max(
                    inner.min.to_vec2()
                        + rect.min.to_vec2()
                        + self.overflow_extent(
                            ui,
                            &children[index],
                            rect.size(),
                            depth + 1,
                            budget,
                        )
                        + trailing,
                )
            })
    }

    pub(super) fn in_cell(
        &mut self,
        ui: &Ui,
        child: &ViewNode,
        available: Vec2,
        alignment: [Align; 2],
        depth: usize,
    ) -> Vec2 {
        let size = node_size(child);
        let modes = [size.width, size.height];
        let mut forced = [None; 2];
        for axis in 0..2 {
            if axis == 0 && self.intrinsic_width {
                continue;
            }
            if matches!(modes[axis], Size::Fill(_))
                || (alignment[axis] == Align::Stretch
                    && matches!(modes[axis], Size::Auto | Size::MinMax { .. }))
            {
                forced[axis] = Some(available[axis]);
            }
        }
        self.measure(ui, child, available, forced, depth)
    }
}

pub(super) fn children(node: &ViewNode) -> Option<&[ViewNode]> {
    match &node.kind {
        Node::Row(_, children)
        | Node::Column(_, children)
        | Node::Wrap(_, children)
        | Node::Grid(_, children)
        | Node::Stack(_, children) => Some(children),
        Node::Container(child)
        | Node::Motion { child, .. }
        | Node::ActionArea { content: child, .. } => Some(std::slice::from_ref(child.as_ref())),
        _ => None,
    }
}
