use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MascotMotion {
    #[default]
    Idle,
    Blink,
    LookAround,
    Sleepy,
    Happy,
    Excited,
    Thinking,
    Surprised,
    Love,
    Celebrate,
    Listening,
    Focused,
    Charging,
    Typing,
    Verifying,
    Error,
    Success,
}

impl MascotMotion {
    pub fn duration(self) -> Duration {
        use MascotMotion::*;
        Duration::from_millis(match self {
            Blink => 220,
            Error => 1000,
            Success | Happy | Surprised => 850,
            Celebrate | Excited | Love => 1500,
            Sleepy | Thinking => 2300,
            _ => 1800,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MascotTrigger {
    While(Vec<(String, String)>),
    OnEvent { name: String, ttl: Duration },
}

#[derive(Clone, Debug, PartialEq)]
pub struct MascotExpression {
    pub id: String,
    pub name: String,
    pub motion: MascotMotion,
    pub trigger: MascotTrigger,
    pub duration: Duration,
    pub weight: u8,
}

impl MascotExpression {
    pub fn event(id: &str, event: &str, motion: MascotMotion) -> Self {
        Self::new(
            id,
            motion,
            MascotTrigger::OnEvent {
                name: event.into(),
                ttl: Duration::from_secs(15),
            },
        )
    }

    pub fn state(id: &str, key: &str, value: &str, motion: MascotMotion) -> Self {
        Self::new(
            id,
            motion,
            MascotTrigger::While(vec![(key.into(), value.into())]),
        )
    }

    fn new(id: &str, motion: MascotMotion, trigger: MascotTrigger) -> Self {
        Self {
            id: id.into(),
            name: id.into(),
            trigger,
            motion,
            weight: 1,
            duration: motion.duration(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MotionPolicy {
    #[default]
    Full,
    Reduced,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MascotPose {
    pub lift: f32,
    pub drift: f32,
    pub tilt: f32,
    pub squash: f32,
    pub eyes: [f32; 2],
    pub gaze: [f32; 2],
    pub spacing: f32,
    pub smile: f32,
    pub mouth: f32,
}

impl Default for MascotPose {
    fn default() -> Self {
        Self {
            lift: 0.0,
            drift: 0.0,
            tilt: 0.0,
            squash: 0.0,
            eyes: [1.0; 2],
            gaze: [0.0; 2],
            spacing: 0.0,
            smile: 0.64,
            mouth: 0.0,
        }
    }
}

impl MascotPose {
    pub fn blend(self, other: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            lift: mix(self.lift, other.lift),
            drift: mix(self.drift, other.drift),
            tilt: mix(self.tilt, other.tilt),
            squash: mix(self.squash, other.squash),
            eyes: [
                mix(self.eyes[0], other.eyes[0]),
                mix(self.eyes[1], other.eyes[1]),
            ],
            gaze: [
                mix(self.gaze[0], other.gaze[0]),
                mix(self.gaze[1], other.gaze[1]),
            ],
            spacing: mix(self.spacing, other.spacing),
            smile: mix(self.smile, other.smile),
            mouth: mix(self.mouth, other.mouth),
        }
    }
}
