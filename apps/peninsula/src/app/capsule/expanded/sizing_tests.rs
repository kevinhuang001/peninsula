use peninsula_ui::theme::typography::{monitor_factor, TextScale, Typography};

#[test]
fn navigation_font_responds_to_monitor_and_user_preference() {
    assert_eq!(monitor_factor(1440.0), 1.0);
    assert!(monitor_factor(1920.0) > monitor_factor(1440.0));
    assert_eq!(monitor_factor(3840.0), 1.12);
    let ctx = eframe::egui::Context::default();
    Typography::install(&ctx, TextScale::Large);
    assert!(Typography::scaled(&ctx, Typography::SMALL) > Typography::SMALL);
}
