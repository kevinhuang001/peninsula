use super::{layout, Renderer};
use crate::assets::icons::Icons;
use egui::{Rect, Ui, Vec2};
use peninsula_contracts::ViewNode;

pub use super::mascot::paint as paint_mascot;

pub fn layout_cells(
    ui: &Ui,
    icons: &Icons,
    node: &ViewNode,
    available: Vec2,
    depth: usize,
) -> Vec<Rect> {
    Renderer::new(ui, icons)
        .layout(ui, node, available, depth)
        .expect("container layout")
        .cells
        .into_iter()
        .map(|(_, rect)| rect)
        .collect()
}

pub fn inset(rect: Rect, padding: [f32; 4]) -> Rect {
    layout::inset(rect, padding)
}
