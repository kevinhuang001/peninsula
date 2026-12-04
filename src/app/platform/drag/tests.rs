use super::moved_origin;

#[test]
fn drag_can_move_canvas_below_visible_screen_to_place_capsule_over_dock() {
    let origin = moved_origin([400.0, 200.0], [500.0, 250.0], [550.0, 20.0]);
    assert_eq!(origin, [450.0, -30.0]);
}
