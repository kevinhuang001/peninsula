use super::{Icon, Icons};
use egui::{self, Color32, Pos2, Rect, Vec2};

#[test]
fn bundled_lucide_icons_load_and_are_attributed_under_the_open_license() {
    let context = egui::Context::default();
    let icons = Icons::load(&context);
    assert!(icons.battery_charging.size()[0] > 0);
    let output = context.run(Default::default(), |context| {
        egui::CentralPanel::default().show(context, |ui| {
            for icon in [
                Icon::Database,
                Icon::Dashboard,
                Icon::Pin,
                Icon::Moon,
                Icon::Settings,
            ] {
                icons.paint(
                    ui.painter(),
                    icon,
                    Rect::from_min_size(Pos2::ZERO, Vec2::splat(24.0)),
                    Color32::WHITE,
                    1.0,
                );
            }
        });
    });
    assert!(
        output
            .shapes
            .iter()
            .filter(|shape| { matches!(&shape.shape, egui::Shape::Mesh(_)) })
            .count()
            >= 5
    );
    let license = include_str!("../../../../../assets/icons/lucide/LICENSE");
    assert!(license.contains("ISC License"));
}
#[test]
fn bundled_lucide_toolbar_svgs_render_as_clear_antialiased_vector_assets() {
    for svg in [
        include_bytes!("../../../../../assets/icons/lucide/database.svg").as_slice(),
        include_bytes!("../../../../../assets/icons/lucide/gauge.svg").as_slice(),
        include_bytes!("../../../../../assets/icons/lucide/pin.svg").as_slice(),
        include_bytes!("../../../../../assets/icons/lucide/moon.svg").as_slice(),
        include_bytes!("../../../../../assets/icons/lucide/settings-2.svg").as_slice(),
    ] {
        let image = super::assets::svg_image(svg, 96).expect("valid toolbar svg");
        let visible = image.pixels.iter().filter(|pixel| pixel.a() > 64).count();
        assert!(visible > 100, "toolbar icon should be visible at high DPI");
    }
}
#[test]
fn weather_svg_keeps_its_color_and_rasters_above_retina_hero_size() {
    let svg = include_bytes!("../../../../../assets/icons/meteocons/partly-cloudy-night.svg");
    let pixels = super::assets::WEATHER_ICON_PIXELS as usize;
    let image = super::assets::svg_image(svg, super::assets::WEATHER_ICON_PIXELS).unwrap();
    assert_eq!(image.size, [pixels, pixels]);
    let foreground = image.pixels.iter().filter(|pixel| pixel.a() > 200).count();
    assert!(foreground > pixels * pixels / 20);
    assert!(image
        .pixels
        .iter()
        .any(|pixel| pixel.a() > 200 && pixel.r() != pixel.b()));
}
