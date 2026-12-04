use super::*;

#[test]
fn dashboard_preserves_the_screen_relative_tile_width_when_choosing_columns() {
    assert_eq!(column_count(1280.0, 360.0), 3);
    assert_eq!(column_count(800.0, 360.0), 2);
    assert_eq!(column_count(670.0, 360.0), 1);
}
#[test]
fn capsule_rows_leave_space_for_taller_content() {
    let mut heights = [160.0, 570.0];
    fit_row_heights(&mut heights, 160.0, 700.0);
    assert_eq!(heights, [160.0, 540.0]);
    fit_row_heights(&mut heights, 160.0, 300.0);
    assert_eq!(heights, [160.0, 160.0]);
}
