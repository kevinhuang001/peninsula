use super::*;

impl Renderer<'_> {
    pub(in crate::ui::renderer) fn sprite_index(
        &mut self,
        ui: &Ui,
        id: Id,
        spec: &SpriteSequence,
    ) -> usize {
        let frames = &spec.frames[..spec.frames.len().min(MAX_SPRITE_FRAMES)];
        if frames.len() < 2 || self.animations_remaining == 0 || reduced_motion(ui.ctx()) {
            return 0;
        }
        self.animations_remaining -= 1;
        let speed = f64::from(finite(spec.speed, 1.0).clamp(0.05, 8.0));
        let frame_duration = |frame: &SpriteFrame| seconds(frame.duration_ms).max(0.016) / speed;
        let duration = frames.iter().map(frame_duration).sum();
        let clock = Clock::new(ui);
        let Some((sample, running)) = with_state(ui, id.with("sprite"), clock, |state| {
            let (_, playback) = state.step(clock, &spec.trigger, spec.playback);
            let repeat = if matches!(spec.trigger, Trigger::OnChange(_)) {
                Repeat::Once
            } else {
                spec.repeat
            };
            let timing = Timing {
                duration,
                delay: seconds(spec.delay_ms),
                gap: seconds(spec.gap_ms),
                repeat,
            };
            (timing.sample(state.elapsed), playback == Playback::Running)
        }) else {
            return 0;
        };
        let mut end = 0.0;
        let mut start = 0.0;
        let index = frames
            .iter()
            .position(|frame| {
                start = end;
                end += frame_duration(frame);
                end > sample.at
            })
            .unwrap_or(frames.len() - 1);
        if running {
            if let Some(wake) = sample.wake {
                let boundary = if sample.backward {
                    sample.at - start
                } else {
                    end - sample.at
                };
                repaint(
                    ui,
                    if wake > 0.0 {
                        wake
                    } else {
                        boundary.max(1.0 / 60.0)
                    },
                );
            }
        }
        index
    }

    pub(in crate::ui::renderer) fn uniform_sprite_index(
        &mut self,
        ui: &Ui,
        id: Id,
        count: usize,
        frame_ms: u32,
    ) -> usize {
        if count < 2 || self.animations_remaining == 0 || reduced_motion(ui.ctx()) {
            return 0;
        }
        self.animations_remaining -= 1;
        let period = seconds(frame_ms).max(0.016);
        let clock = Clock::new(ui);
        let Some(elapsed) = with_state(ui, id.with("sprite"), clock, |state| {
            state.step(clock, &Trigger::Always, Playback::Running);
            state.elapsed
        }) else {
            return 0;
        };
        repaint(ui, period - elapsed % period);
        (elapsed / period) as usize % count.min(MAX_SPRITE_FRAMES)
    }
}
