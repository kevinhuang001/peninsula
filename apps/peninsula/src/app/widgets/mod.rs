pub(super) mod layout;

use peninsula_contracts::ExtensionId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Direction {
    Previous,
    Next,
}

impl Direction {
    pub(super) fn from_swipe(delta_x: f32) -> Self {
        // Dragging the current page left reveals the next page on its right.
        if delta_x < 0.0 {
            Self::Next
        } else {
            Self::Previous
        }
    }

    fn offset(self) -> isize {
        match self {
            Self::Previous => -1,
            Self::Next => 1,
        }
    }
}

pub(super) fn key_direction(input: &eframe::egui::InputState) -> Option<Direction> {
    use eframe::egui::Key;
    match (
        input.key_pressed(Key::ArrowLeft),
        input.key_pressed(Key::ArrowRight),
    ) {
        (true, false) => Some(Direction::Previous),
        (false, true) => Some(Direction::Next),
        _ => None,
    }
}

pub fn default_widget_id() -> ExtensionId {
    ExtensionId::builtin(peninsula_contracts::NOTIFICATION_CENTER_ID)
}

pub(super) fn next_widget(
    current: &ExtensionId,
    ids: &[ExtensionId],
    direction: Direction,
) -> ExtensionId {
    if ids.is_empty() {
        return default_widget_id();
    }
    let index = ids.iter().position(|id| id == current).unwrap_or(0);
    let target = (index as isize + direction.offset()).rem_euclid(ids.len() as isize) as usize;
    ids[target].clone()
}

#[cfg(test)]
mod tests;
