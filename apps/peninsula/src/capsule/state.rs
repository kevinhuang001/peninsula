use super::animation::Spring;

const HOVER_LEAVE_DELAY: f32 = 0.28;
const PAGE_SHRINK_GRACE: f32 = 1.2;

pub(crate) struct IslandState {
    pub expanded: bool,
    pinned: bool,
    pub width: Spring,
    pub height: Spring,
    expanded_width: f32,
    capsule_width: f32,
    hover_elapsed: f32,
    leave_elapsed: f32,
    shrink_grace_remaining: f32,
    notification_visible: bool,
    suppress_hover_until_exit: bool,
    hide_widget_until_reentry: bool,
}

impl Default for IslandState {
    fn default() -> Self {
        Self {
            expanded: false,
            pinned: false,
            width: Spring::new(114.0),
            height: Spring::new(0.0),
            expanded_width: 244.0,
            capsule_width: 114.0,
            hover_elapsed: 0.0,
            leave_elapsed: 0.0,
            shrink_grace_remaining: 0.0,
            notification_visible: false,
            suppress_hover_until_exit: false,
            hide_widget_until_reentry: false,
        }
    }
}

impl IslandState {
    pub fn begin_unlock_transition(&mut self, capsule_width: f32) {
        self.expanded = false;
        self.hover_elapsed = 0.0;
        self.suppress_hover_until_exit = true;
        self.capsule_width = capsule_width;
        self.width = Spring::new(capsule_width);
        self.height = Spring::new(0.0);
    }

    pub fn show_notification(&mut self) {
        self.notification_visible = true;
        self.suppress_hover_until_exit = false;
        self.hide_widget_until_reentry = false;
        self.expanded = true;
        self.hover_elapsed = 0.18;
        self.leave_elapsed = 0.0;
        self.shrink_grace_remaining = 0.0;
        self.width.tune(330.0, 0.70);
        self.height.tune(290.0, 0.74);
        self.width.target(crate::capsule::ALERT_WIDTH);
        self.height.target(1.0);
    }

    pub fn close_notification(&mut self) {
        if !self.notification_visible {
            return;
        }
        self.notification_visible = false;
        self.expanded = false;
        self.suppress_hover_until_exit = true;
        self.hide_widget_until_reentry = true;
        self.hover_elapsed = 0.0;
        self.leave_elapsed = 0.0;
        self.shrink_grace_remaining = 0.0;
        self.width.tune(620.0, 1.0);
        self.height.tune(620.0, 1.0);
        self.width.target(self.capsule_width);
        self.height.target(0.0);
    }

    pub fn hides_widget(&self) -> bool {
        self.hide_widget_until_reentry
    }

    pub fn is_pinned(&self) -> bool {
        self.pinned
    }

    pub fn toggle_pin(&mut self) {
        self.pinned = !self.pinned;
        self.leave_elapsed = 0.0;
        self.shrink_grace_remaining = 0.0;
    }

    pub fn set_expanded_width(&mut self, width: f32) {
        // Metrics are sampled continuously and their text width can change each
        // frame. Freeze the target for the whole transition to avoid retargeting
        // the spring while the native window is also resizing.
        if !self.expanded && !self.animating() {
            self.expanded_width = width.max(0.0);
        }
    }

    pub fn retarget_expanded_width(&mut self, width: f32) {
        self.expanded_width = width.max(0.0);
        if self.expanded {
            self.width.target(self.expanded_width);
        }
    }

    pub fn set_capsule_width(&mut self, width: f32) {
        self.capsule_width = width.max(64.0);
        if !self.expanded && !self.animating() {
            self.width.target(self.capsule_width);
        }
    }

    pub fn defer_collapse_after_shrink(&mut self) {
        self.shrink_grace_remaining = PAGE_SHRINK_GRACE;
    }

    pub fn observe_interaction(&mut self, hovered: bool, keep_open: bool, dt: f32) -> bool {
        self.observe_hover(hovered || keep_open, dt)
    }
    pub fn observe_hover(&mut self, hovered: bool, dt: f32) -> bool {
        self.shrink_grace_remaining = (self.shrink_grace_remaining - dt).max(0.0);
        if self.suppress_hover_until_exit {
            if hovered {
                self.hover_elapsed = 0.0;
                self.leave_elapsed = 0.0;
                return false;
            }
            self.suppress_hover_until_exit = false;
        }
        if self.expanded && self.pinned {
            self.leave_elapsed = 0.0;
            return false;
        }
        if hovered {
            self.hover_elapsed = (self.hover_elapsed + dt).min(0.18);
            // Re-entering the smaller page restores the normal delay.
            if self.leave_elapsed > 0.0 {
                self.shrink_grace_remaining = 0.0;
            }
            self.leave_elapsed = 0.0;
            if !self.expanded && self.hover_elapsed >= 0.18 {
                self.expanded = true;
                self.hide_widget_until_reentry = false;
                self.width.tune(330.0, 0.70);
                self.height.tune(290.0, 0.74);
                self.width.target(self.expanded_width);
                self.height.target(1.0);
                return true;
            }
        } else {
            self.hover_elapsed = 0.0;
            if self.expanded {
                self.leave_elapsed = (self.leave_elapsed + dt).min(HOVER_LEAVE_DELAY);
                if self.leave_elapsed >= HOVER_LEAVE_DELAY && self.shrink_grace_remaining == 0.0 {
                    self.expanded = false;
                    self.leave_elapsed = 0.0;
                    self.width.tune(620.0, 1.0);
                    self.height.tune(620.0, 1.0);
                    self.width.target(self.capsule_width);
                    self.height.target(0.0);
                    return true;
                }
            } else {
                self.leave_elapsed = 0.0;
            }
        }
        false
    }

    pub fn advance(&mut self, dt: f32) -> (f32, f32) {
        self.width.step(dt);
        self.height.step(dt);
        (self.width.value.max(0.0), self.height.value.clamp(0.0, 1.0))
    }

    pub fn hover_pending(&self) -> bool {
        (!self.expanded && self.hover_elapsed > 0.0 && self.hover_elapsed < 0.18)
            || (self.expanded && !self.pinned && self.leave_elapsed > 0.0)
            || self.shrink_grace_remaining > 0.0
    }
    pub fn animating(&self) -> bool {
        !self.width.settled() || !self.height.settled()
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "state_persistent_surface_tests.rs"]
mod persistent_surface_tests;
