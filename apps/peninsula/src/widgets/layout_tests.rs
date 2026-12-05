use super::*;
#[test]
fn minimum_widget_dimensions_follow_the_screen() {
    assert_eq!(
        minimum_widget_size(egui::vec2(1440.0, 900.0)),
        egui::vec2(280.0, 160.0)
    );
    assert_eq!(
        minimum_widget_size(egui::vec2(2160.0, 1350.0)),
        egui::vec2(343.0, 240.0)
    );
}

#[test]
fn large_screens_grow_gently_and_have_bounded_minimum_and_maximum_widths() {
    assert_eq!(width_range(1440.0), [280.0, 560.0]);
    let hd = width_range(1920.0);
    let qhd = width_range(2560.0);
    let uhd = width_range(3840.0);
    assert!(hd[0] > 280.0 && hd[1] > 560.0);
    assert!(qhd[0] >= hd[0] && qhd[1] >= hd[1]);
    assert_eq!(uhd, [350.0, 700.0]);
    assert!(uhd[0] < 3840.0 * 0.1);
}
#[test]
fn small_screens_never_overflow_and_invalid_screen_sizes_use_reference_widths() {
    for screen in [320.0, 1024.0, 1440.0, 1920.0, 3840.0] {
        let [minimum, maximum] = width_range(screen);
        assert!(minimum <= maximum && maximum <= screen - 32.0);
    }
    assert_eq!(width_range(f32::NAN), width_range(1440.0));
}
