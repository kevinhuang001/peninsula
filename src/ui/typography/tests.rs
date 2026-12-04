use super::*;

#[test]
fn monitor_scaling_uses_logical_size_and_is_bounded() {
    assert_eq!(monitor_factor(1440.0), 1.0);
    assert_eq!(monitor_factor(600.0), 0.95);
    assert_eq!(monitor_factor(3840.0), 1.12);
    assert_eq!(monitor_factor(f32::NAN), 1.0);
    assert!(monitor_factor(1920.0) > monitor_factor(1440.0));
}

#[test]
fn every_preset_roundtrips_and_scales_monotonically() {
    let scales = TextScale::ALL;
    for scale in scales {
        assert_eq!(TextScale::parse(scale.key()), Some(scale));
    }
    assert!(scales
        .windows(2)
        .all(|pair| pair[0].factor() < pair[1].factor()));
}

#[test]
fn relative_font_sizes_use_body_as_the_unit() {
    let ctx = egui::Context::default();
    assert_eq!(
        Typography::size(&ctx, FontSize::Relative(1.0)),
        Typography::BODY
    );
    assert_eq!(
        Typography::size(&ctx, FontSize::Relative(1.5)),
        Typography::BODY * 1.5
    );
}

#[test]
fn dpi_changes_pixel_density_not_the_user_selected_logical_font_size() {
    for dpi in [1.0, 1.25, 1.5, 2.0, 3.0] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(dpi);
        Typography::install(&ctx, TextScale::Large);
        let expected = Typography::BODY * TextScale::Large.factor();
        assert!((Typography::size(&ctx, FontSize::Body) - expected).abs() < 0.01);
    }
}

#[test]
fn user_preference_scales_native_and_declarative_text_together() {
    let ctx = egui::Context::default();
    Typography::install(&ctx, TextScale::Large);
    let expected = Typography::BODY * TextScale::Large.factor();
    assert!((Typography::size(&ctx, FontSize::Body) - expected).abs() < 0.01);
    let native = ctx
        .style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .unwrap()
        .size;
    assert!((native - expected).abs() < 0.01);
}
