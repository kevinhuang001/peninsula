use crate::{
    contracts::{
        mascot::{MascotExpression, MotionPolicy},
        view::Node,
        ExtensionId,
    },
    core::mascot::MascotHost,
};
use std::time::Instant;

#[test]
fn every_procedural_motion_fits_both_small_and_large_slots() {
    use crate::contracts::mascot::MascotMotion::*;
    use eframe::egui::{self, pos2, vec2};
    let motions = [
        Idle, Blink, LookAround, Sleepy, Happy, Excited, Thinking, Surprised, Love, Celebrate,
        Listening, Focused, Charging, Typing, Verifying, Error, Success,
    ];
    let ctx = egui::Context::default();
    for size in [
        vec2(18.0, 28.0),
        vec2(32.0, 28.0),
        vec2(38.0, 38.0),
        vec2(64.0, 48.0),
    ] {
        let rect = egui::Rect::from_min_size(pos2(20.0, 20.0), size);
        for motion in motions {
            let now = Instant::now();
            let sources = [(
                ExtensionId::builtin("test.mascot"),
                vec![MascotExpression::event("test", "play", motion)],
                Default::default(),
            )];
            let mut host = MascotHost::default();
            host.event("play", &sources, now);
            for step in 0..=32 {
                let phase = step as f32 / 32.0;
                host.update(
                    &sources,
                    true,
                    now + motion.duration().mul_f32(phase),
                    MotionPolicy::Full,
                );
                let Node::CoreMascot(pose) = host.node().kind else {
                    unreachable!()
                };
                let output = ctx.run(egui::RawInput::default(), |ctx| {
                    let painter = ctx.layer_painter(egui::LayerId::background());
                    crate::ui::renderer::test_support::paint_mascot(&painter, rect, pose);
                });
                assert!(!output.shapes.is_empty(), "{motion:?} emitted no shapes");
                for entry in output.shapes {
                    let bounds = entry.shape.visual_bounding_rect();
                    if bounds == egui::Rect::NOTHING {
                        continue;
                    }
                    assert!(
                        rect.contains_rect(bounds),
                        "{motion:?} at phase {phase}: {bounds:?} exceeds {rect:?}",
                    );
                }
            }
        }
    }
}
