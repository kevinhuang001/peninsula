#[derive(Clone, Copy, Debug)]
pub(crate) struct Spring {
    pub value: f32,
    velocity: f32,
    target: f32,
    stiffness: f32,
    damping: f32,
}

impl Spring {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
            stiffness: 330.0,
            damping: 2.0 * 0.70 * 330.0_f32.sqrt(),
        }
    }

    pub fn target(&mut self, value: f32) {
        self.target = value;
    }

    pub fn tune(&mut self, stiffness: f32, damping_ratio: f32) {
        self.stiffness = stiffness;
        self.damping = 2.0 * damping_ratio * stiffness.sqrt();
    }

    #[cfg(test)]
    pub fn target_value(&self) -> f32 {
        self.target
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        let steps = (dt * 480.0).ceil().max(1.0) as usize;
        let h = dt / steps as f32;
        for _ in 0..steps {
            let acceleration =
                -self.stiffness * (self.value - self.target) - self.damping * self.velocity;
            self.velocity += acceleration * h;
            self.value += self.velocity * h;
        }
    }

    pub fn settled(&self) -> bool {
        (self.value - self.target).abs() < 0.002 && self.velocity.abs() < 0.02
    }
}

impl Default for Spring {
    fn default() -> Self {
        Self::new(0.0)
    }
}

#[cfg(test)]
#[path = "animation_tests.rs"]
mod tests;
