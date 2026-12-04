mod capsule;
mod interaction;
mod painting;
mod sizing;

use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};
use peninsula_contracts::Action;
use std::cell::Cell;

fn with_ui(test: impl FnOnce(&mut Ui, &Icons)) {
    let context = egui::Context::default();
    let icons = Icons::load(&context);
    let mut test = Some(test);
    let _ = context.run(RawInput::default(), |context| {
        egui::CentralPanel::default().show(context, |ui| test.take().unwrap()(ui, &icons));
    });
}

fn spacer(width: Size, height: Size) -> ViewNode {
    ViewNode::new(Node::Spacer).sized(width, height)
}
