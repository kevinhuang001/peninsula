use super::*;
#[test]
fn native_region_matches_capsule_at_fractional_dpi() {
    let rect = Rect::from_min_max(
        eframe::egui::pos2(100.5, 4.0),
        eframe::egui::pos2(380.5, 48.0),
    );
    assert_eq!(physical_region(rect, 1.5), [150, 6, 572, 73, 66]);
    assert!(capsule_contains(rect, rect.center()));
    assert!(!capsule_contains(rect, rect.min));
    assert!(!capsule_contains(
        rect,
        rect.min - eframe::egui::vec2(5.0, 5.0)
    ));
}
