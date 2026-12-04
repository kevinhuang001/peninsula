mod sprites;

mod transform;

use super::Renderer;
use crate::contracts::view::*;
use eframe::egui::{self, Color32, Id, Rect, Ui, Vec2};
use std::{collections::HashMap, time::Duration};

const MAX_KEYFRAMES: usize = 64;
const MAX_SPRITE_FRAMES: usize = 256;
const MAX_STATES: usize = 1024;

#[derive(Clone, Copy)]
struct Clock {
    time: f64,
    pass: u64,
}

impl Clock {
    fn new(ui: &Ui) -> Self {
        Self {
            time: ui.input(|input| input.time),
            pass: ui.ctx().cumulative_pass_nr(),
        }
    }
}

#[derive(Clone, Default)]
struct State {
    trigger: Option<Trigger>,
    playback: Playback,
    started: bool,
    elapsed: f64,
    transition: Option<Transition>,
    last: Option<Clock>,
}

#[derive(Clone, Copy)]
struct Transition {
    property: MotionProperty,
    from: f32,
    target: f32,
    elapsed: f64,
}

#[derive(Clone, Default)]
struct States(HashMap<Id, State>);

#[derive(Clone, Copy)]
struct Timing {
    duration: f64,
    delay: f64,
    gap: f64,
    repeat: Repeat,
}

struct Sample {
    at: f64,
    /// Seconds until the next change, including any initial delay or loop gap.
    wake: Option<f64>,
    backward: bool,
}

impl Timing {
    fn sample(self, elapsed: f64) -> Sample {
        if elapsed < self.delay {
            return Sample {
                at: 0.0,
                wake: Some(self.delay - elapsed),
                backward: false,
            };
        }
        let (count, alternates) = match self.repeat {
            Repeat::Once => (Some(1), false),
            Repeat::Count(n) => (Some(n.max(1)), false),
            Repeat::Reverse(n) => (n.map(|n| n.max(1)), true),
            Repeat::Infinite => (None, false),
        };
        let elapsed = elapsed - self.delay;
        let cycle = self.duration + self.gap;
        let pass = (elapsed / cycle).floor() as u64;
        if let Some(count) = count {
            let count = u64::from(count);
            if pass >= count || (pass == count - 1 && elapsed % cycle >= self.duration) {
                let backward = alternates && count % 2 == 0;
                return Sample {
                    at: if backward { 0.0 } else { self.duration },
                    wake: None,
                    backward,
                };
            }
        }
        let backward = alternates && pass % 2 == 1;
        let within = elapsed % cycle;
        let at = within.min(self.duration);
        Sample {
            at: if backward { self.duration - at } else { at },
            wake: Some(if within < self.duration {
                0.0
            } else {
                cycle - within
            }),
            backward,
        }
    }
}

impl State {
    fn step(&mut self, clock: Clock, trigger: &Trigger, playback: Playback) -> (f64, Playback) {
        if self.trigger.as_ref().is_some_and(|previous| {
            std::mem::discriminant(previous) != std::mem::discriminant(trigger)
        }) {
            self.started = false;
            self.elapsed = 0.0;
        }
        let delta = self
            .last
            .filter(|last| last.pass.saturating_add(1) == clock.pass)
            .map_or(0.0, |last| (clock.time - last.time).max(0.0));
        self.last = Some(clock);
        if self.started && self.playback == Playback::Running {
            self.elapsed += delta;
        }
        let next = match trigger {
            Trigger::Always | Trigger::While(true) => Playback::Running,
            Trigger::While(false) => Playback::Stopped,
            Trigger::OnChange(value) => {
                if matches!(&self.trigger, Some(Trigger::OnChange(previous)) if previous != value) {
                    self.elapsed = 0.0;
                    self.started = true;
                }
                if self.started {
                    Playback::Running
                } else {
                    Playback::Stopped
                }
            }
            Trigger::State {
                current,
                active,
                paused,
            } => {
                if current == active {
                    Playback::Running
                } else if paused.as_ref() == Some(current) {
                    Playback::Paused
                } else {
                    Playback::Stopped
                }
            }
        };
        if self.trigger.as_ref() != Some(trigger) {
            self.trigger = Some(trigger.clone());
        }
        self.playback = match (next, playback) {
            (Playback::Stopped, _) | (_, Playback::Stopped) => Playback::Stopped,
            (Playback::Paused, _) | (_, Playback::Paused) => Playback::Paused,
            _ => Playback::Running,
        };
        match self.playback {
            Playback::Stopped => {
                self.started = false;
                self.elapsed = 0.0;
            }
            Playback::Running => self.started = true,
            Playback::Paused => {}
        }
        (delta, self.playback)
    }

    fn transition(&mut self, spec: ValueTransition, delta: f64, playback: Playback) -> (f32, bool) {
        let target = finite(spec.value, rest_value(spec.property));
        let duration = seconds(spec.duration_ms);
        let mut current = self
            .transition
            .filter(|previous| previous.property == spec.property)
            .unwrap_or(Transition {
                property: spec.property,
                from: target,
                target,
                elapsed: duration,
            });
        current.elapsed = match playback {
            Playback::Running => current.elapsed + delta,
            Playback::Paused => current.elapsed,
            Playback::Stopped => duration,
        };
        let value_at = |state: Transition| {
            let progress = if duration > 0.0 {
                (state.elapsed / duration).min(1.0) as f32
            } else {
                1.0
            };
            mix(state.from, state.target, ease(spec.easing, progress))
        };
        if current.target != target {
            current = Transition {
                property: spec.property,
                from: value_at(current),
                target,
                elapsed: if playback == Playback::Stopped {
                    duration
                } else {
                    0.0
                },
            };
        }
        self.transition = Some(current);
        (
            value_at(current),
            playback == Playback::Running && current.elapsed < duration && current.from != target,
        )
    }
}

fn with_state<R>(ui: &Ui, id: Id, clock: Clock, run: impl FnOnce(&mut State) -> R) -> Option<R> {
    let id = id.with(ui.ctx().viewport_id());
    ui.data_mut(|data| {
        let states = &mut data
            .get_temp_mut_or_default::<States>(Id::new("declarative-animation-states"))
            .0;
        if states.len() >= MAX_STATES && !states.contains_key(&id) {
            states.retain(|_, state| state.last.is_some_and(|last| clock.time - last.time < 30.0));
            if states.len() >= MAX_STATES {
                return None;
            }
        }
        Some(run(states.entry(id).or_default()))
    })
}

pub(crate) fn set_reduced_motion(ctx: &egui::Context, reduced: bool) {
    ctx.data_mut(|data| data.insert_temp(Id::new("declarative-reduced-motion"), reduced));
}

pub(crate) fn reduced_motion(ctx: &egui::Context) -> bool {
    ctx.data(|data| {
        data.get_temp(Id::new("declarative-reduced-motion"))
            .unwrap_or(false)
    })
}

fn rest_value(property: MotionProperty) -> f32 {
    match property {
        MotionProperty::Opacity | MotionProperty::Scale => 1.0,
        _ => 0.0,
    }
}

#[derive(Clone, Copy)]
pub(super) struct Effects {
    pub translation: Vec2,
    pub scale: f32,
    pub rotation: f32,
    pub opacity: f32,
    pub color: Option<Color32>,
    pub progress: Option<f32>,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            translation: Vec2::ZERO,
            scale: 1.0,
            rotation: 0.0,
            opacity: 1.0,
            color: None,
            progress: None,
        }
    }
}

impl Effects {
    fn set(&mut self, property: MotionProperty, value: f32) {
        use MotionProperty::*;
        let value = finite(value, rest_value(property));
        match property {
            TranslateX => self.translation.x = value.clamp(-256.0, 256.0),
            TranslateY => self.translation.y = value.clamp(-256.0, 256.0),
            Scale => self.scale = value.clamp(0.01, 8.0),
            Rotation => self.rotation = value.rem_euclid(std::f32::consts::TAU),
            Opacity => self.opacity = value.clamp(0.0, 1.0),
            Progress => self.progress = Some(value.clamp(0.0, 1.0)),
        }
    }
}

impl Renderer<'_> {
    pub(super) fn effects(
        &mut self,
        ui: &Ui,
        id: Id,
        spec: &Motion,
        supports_progress: bool,
    ) -> Effects {
        let mut effects = Effects::default();
        let reduced = reduced_motion(ui.ctx());
        let transition = spec.transition.filter(|transition| {
            supports_progress || transition.property != MotionProperty::Progress
        });
        let snap = |mut effects: Effects| {
            if let Some(transition) = transition
                .filter(|transition| !reduced || transition.property == MotionProperty::Progress)
            {
                effects.set(transition.property, transition.value);
            }
            effects
        };
        if self.animations_remaining == 0 || reduced {
            return snap(effects);
        }
        let tracks = || {
            spec.tracks.iter().take(16).filter(|track| {
                !track.frames.is_empty()
                    && (supports_progress || track.property != MotionProperty::Progress)
            })
        };
        let has_timeline = tracks().next().is_some() || !spec.color.is_empty();
        if !has_timeline && transition.is_none() {
            return effects;
        }
        self.animations_remaining -= 1;
        let clock = Clock::new(ui);
        let Some((timing, transition, animate)) =
            with_state(ui, id.with("motion"), clock, |state| {
                let (delta, playback) = state.step(clock, &spec.trigger, spec.playback);
                // A data transition can run independently of an OnChange timeline.
                let data_playback = if matches!(spec.trigger, Trigger::OnChange(_)) {
                    spec.playback
                } else {
                    playback
                };
                let transition = transition.map(|transition| {
                    let (value, active) = state.transition(transition, delta, data_playback);
                    (transition.property, value, active)
                });
                let duration = seconds(spec.duration_ms).max(0.001);
                let sample = (state.started && has_timeline).then(|| {
                    let repeat = if matches!(spec.trigger, Trigger::OnChange(_)) {
                        Repeat::Once
                    } else {
                        spec.repeat
                    };
                    Timing {
                        duration,
                        delay: seconds(spec.delay_ms),
                        gap: seconds(spec.gap_ms),
                        repeat,
                    }
                    .sample(state.elapsed)
                });
                (sample, transition, playback == Playback::Running)
            })
        else {
            return snap(effects);
        };
        let interval = 1.0 / f64::from(spec.fps.clamp(1, 60));
        if let Some(sample) = timing {
            let at = sample.at * 1000.0;
            for track in tracks() {
                if let Some((a, b, t)) = keyframes(&track.frames, at, spec.easing) {
                    let value = mix(a, b, t);
                    let rest = rest_value(track.property);
                    effects.set(
                        track.property,
                        rest + (value - rest) * track.amplitude.map_or(1.0, mapping),
                    );
                }
            }
            if let Some((a, b, t)) = keyframes(&spec.color, at, spec.easing) {
                let from = egui::Rgba::from(self.theme.color(ui, a));
                let to = egui::Rgba::from(self.theme.color(ui, b));
                effects.color = Some(Color32::from(from * (1.0 - t) + to * t));
            }
            if animate {
                if let Some(wake) = sample.wake {
                    repaint(ui, if wake > 0.0 { wake } else { interval });
                }
            }
        }
        if let Some((property, value, active)) = transition {
            effects.set(property, value);
            if active {
                repaint(ui, interval);
            }
        }
        effects
    }
}

fn repaint(ui: &Ui, seconds: f64) {
    ui.ctx()
        .request_repaint_after(Duration::from_secs_f64(seconds.clamp(0.001, 1_000_000.0)));
}

fn seconds(ms: u32) -> f64 {
    f64::from(ms) / 1000.0
}

fn finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}

fn mapping(range: ValueMapping) -> f32 {
    let [start, end] = range.input;
    let t = finite((range.value - start) / (end - start), 0.0).clamp(0.0, 1.0);
    finite(mix(range.output[0], range.output[1], t), 1.0)
}

fn keyframes<T: Copy>(frames: &[Keyframe<T>], at: f64, easing: Easing) -> Option<(T, T, f32)> {
    let mut before = None;
    let mut after = None;
    for frame in frames.iter().take(MAX_KEYFRAMES) {
        if f64::from(frame.at_ms) <= at {
            if before.is_none_or(|previous: &Keyframe<T>| previous.at_ms <= frame.at_ms) {
                before = Some(frame);
            }
        } else if after.is_none_or(|next: &Keyframe<T>| next.at_ms > frame.at_ms) {
            after = Some(frame);
        }
    }
    match (before, after) {
        (Some(a), Some(b)) => {
            let t = ((at - f64::from(a.at_ms)) / f64::from(b.at_ms - a.at_ms)) as f32;
            Some((a.value, b.value, ease(a.easing.unwrap_or(easing), t)))
        }
        (Some(frame), None) | (None, Some(frame)) => Some((frame.value, frame.value, 0.0)),
        _ => None,
    }
}

fn ease(easing: Easing, t: f32) -> f32 {
    match easing {
        Easing::Linear => t,
        Easing::EaseIn => t * t,
        Easing::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
        Easing::EaseInOut => t * t * (3.0 - 2.0 * t),
        Easing::CubicBezier(points) => {
            let [x1, y1, x2, y2] = points.map(|v| finite(v, 0.0).clamp(0.0, 1.0));
            let bezier = |p: f32, a: f32, b: f32| {
                let inv = 1.0 - p;
                3.0 * inv * inv * p * a + 3.0 * inv * p * p * b + p * p * p
            };
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..12 {
                let center = (low + high) * 0.5;
                if bezier(center, x1, x2) < t {
                    low = center;
                } else {
                    high = center;
                }
            }
            bezier((low + high) * 0.5, y1, y2)
        }
    }
}

#[cfg(test)]
mod tests;
