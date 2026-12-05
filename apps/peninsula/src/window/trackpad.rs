use crate::widgets::Direction;
use eframe::egui::Vec2;

#[derive(Default)]
pub(crate) struct TrackpadSwipe {
    distance: f32,
    last_event: Option<f64>,
    switched_direction: Option<Direction>,
    #[cfg(any(target_os = "macos", test))]
    gesture: Gesture,
}

impl TrackpadSwipe {
    pub fn update(&mut self, delta: Vec2, time: f64, eligible: bool) -> Option<Direction> {
        if !eligible {
            *self = Self::default();
            return None;
        }
        if delta == Vec2::ZERO {
            return None;
        }
        if self.last_event.is_none_or(|last| time - last > 0.3) {
            self.distance = 0.0;
            self.switched_direction = None;
        }
        self.last_event = Some(time);
        if delta.x.abs() <= delta.y.abs() {
            return None;
        }
        if self.switched_direction == Some(Direction::from_swipe(delta.x)) {
            self.distance = 0.0;
            return None;
        }
        self.distance += delta.x;
        if self.distance.abs() < 35.0 {
            return None;
        }
        let direction = Direction::from_swipe(self.distance);
        self.switched_direction = Some(direction);
        self.distance = 0.0;
        Some(direction)
    }
}

#[cfg(test)]
#[path = "trackpad_tests.rs"]
mod tests;

#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy)]
pub(crate) enum ScrollPhase {
    Began,
    Changed,
    Ended,
    Momentum,
}

#[cfg(any(target_os = "macos", test))]
#[derive(Default)]
struct Gesture {
    distance: Vec2,
    finished: bool,
}

#[cfg(any(target_os = "macos", test))]
impl TrackpadSwipe {
    pub fn phased(&mut self, phase: ScrollPhase, delta: Vec2, eligible: bool) -> Option<Direction> {
        self.distance = 0.0;
        self.last_event = None;
        self.switched_direction = None;
        if !eligible || matches!(phase, ScrollPhase::Ended) {
            self.gesture = Gesture::default();
            return None;
        }
        if matches!(phase, ScrollPhase::Momentum) {
            return None;
        }
        if matches!(phase, ScrollPhase::Began) {
            self.gesture = Gesture::default();
        }
        if self.gesture.finished {
            return None;
        }
        self.gesture.distance += delta;
        let distance = self.gesture.distance;
        if distance.y.abs() >= 35.0 && distance.y.abs() >= distance.x.abs() {
            self.gesture.finished = true;
        } else if distance.x.abs() >= 35.0 && distance.x.abs() > distance.y.abs() {
            self.gesture.finished = true;
            return Some(Direction::from_swipe(distance.x));
        }
        None
    }
}
