use super::*;

impl Icons {
    pub fn load(context: &egui::Context) -> Self {
        use crate::ui::renderer::register_svg;
        for (asset, source) in [
            (
                "lucide/clock",
                include_str!("../../../../../assets/icons/lucide/clock.svg"),
            ),
            (
                "calendar",
                include_str!("../../../../../assets/icons/lucide/calendar-days.svg"),
            ),
            (
                "lucide/arrow-down",
                include_str!("../../../../../assets/icons/lucide/arrow-down.svg"),
            ),
            (
                "capsule/battery",
                include_str!("../../../../../assets/icons/capsule/battery.svg"),
            ),
            (
                "capsule/bolt",
                include_str!("../../../../../assets/icons/capsule/bolt.svg"),
            ),
            (
                "capsule/check",
                include_str!("../../../../../assets/icons/capsule/check.svg"),
            ),
            (
                "capsule/network",
                include_str!("../../../../../assets/icons/capsule/network.svg"),
            ),
            (
                "capsule/speaker-body",
                include_str!("../../../../../assets/icons/capsule/speaker-body.svg"),
            ),
            (
                "capsule/speaker-cone",
                include_str!("../../../../../assets/icons/capsule/speaker-cone.svg"),
            ),
            (
                "capsule/speaker-waves",
                include_str!("../../../../../assets/icons/capsule/speaker-waves.svg"),
            ),
        ] {
            register_svg(context, asset, source);
        }
        let icons = Self {
            battery: load(
                context,
                "lucide-battery",
                include_bytes!("../../../../../assets/icons/lucide/battery.svg"),
            ),
            battery_charging: load(
                context,
                "lucide-battery-charging",
                include_bytes!("../../../../../assets/icons/lucide/battery-charging.svg"),
            ),
            arrow_down: load(
                context,
                "lucide-arrow-down",
                include_bytes!("../../../../../assets/icons/lucide/arrow-down.svg"),
            ),
            arrow_up: load(
                context,
                "lucide-arrow-up",
                include_bytes!("../../../../../assets/icons/lucide/arrow-up.svg"),
            ),
            clock: load(
                context,
                "lucide-clock",
                include_bytes!("../../../../../assets/icons/lucide/clock.svg"),
            ),
            close: load(
                context,
                "lucide-close",
                include_bytes!("../../../../../assets/icons/lucide/x.svg"),
            ),
            toolbar_icons: [
                (
                    "lucide-toolbar-database",
                    include_bytes!("../../../../../assets/icons/lucide/database.svg").as_slice(),
                ),
                (
                    "lucide-toolbar-dashboard",
                    include_bytes!("../../../../../assets/icons/lucide/gauge.svg").as_slice(),
                ),
                (
                    "lucide-toolbar-pin",
                    include_bytes!("../../../../../assets/icons/lucide/pin.svg").as_slice(),
                ),
                (
                    "lucide-toolbar-moon",
                    include_bytes!("../../../../../assets/icons/lucide/moon.svg").as_slice(),
                ),
                (
                    "lucide-toolbar-settings",
                    include_bytes!("../../../../../assets/icons/lucide/settings-2.svg").as_slice(),
                ),
            ]
            .map(|(name, source)| load(context, name, source)),
            widget_icons: [
                (
                    "calendar",
                    "calendar-days",
                    include_bytes!("../../../../../assets/icons/lucide/calendar-days.svg")
                        .as_slice(),
                ),
                (
                    "notifications",
                    "bell",
                    include_bytes!("../../../../../assets/icons/lucide/bell.svg").as_slice(),
                ),
                (
                    "system-monitor",
                    "cpu",
                    include_bytes!("../../../../../assets/icons/lucide/cpu.svg").as_slice(),
                ),
                (
                    "pomodoro",
                    "timer",
                    include_bytes!("../../../../../assets/icons/lucide/timer.svg").as_slice(),
                ),
                (
                    "kuaidi",
                    "package",
                    include_bytes!("../../../../../assets/icons/lucide/package.svg").as_slice(),
                ),
                (
                    "weather",
                    "cloud",
                    include_bytes!("../../../../../assets/icons/lucide/cloud.svg").as_slice(),
                ),
                (
                    "health",
                    "heart-pulse",
                    include_bytes!("../../../../../assets/icons/lucide/heart-pulse.svg").as_slice(),
                ),
                (
                    "market",
                    "chart-no-axes-combined",
                    include_bytes!("../../../../../assets/icons/lucide/chart-no-axes-combined.svg")
                        .as_slice(),
                ),
                (
                    "rss",
                    "rss",
                    include_bytes!("../../../../../assets/icons/lucide/rss.svg").as_slice(),
                ),
                (
                    "mail",
                    "mail",
                    include_bytes!("../../../../../assets/icons/lucide/mail.svg").as_slice(),
                ),
                (
                    "music",
                    "audio-lines",
                    include_bytes!("../../../../../assets/icons/lucide/audio-lines.svg").as_slice(),
                ),
                (
                    "download",
                    "download",
                    include_bytes!("../../../../../assets/icons/lucide/download.svg").as_slice(),
                ),
                (
                    "bilibili",
                    "tv",
                    include_bytes!("../../../../../assets/icons/lucide/tv.svg").as_slice(),
                ),
            ]
            .into_iter()
            .map(|(key, name, svg)| (key, load(context, name, svg)))
            .collect(),
        };
        for (name, texture) in [
            ("lucide/clock", &icons.clock),
            ("lucide/arrow-down", &icons.arrow_down),
            ("lucide/arrow-up", &icons.arrow_up),
        ] {
            crate::ui::renderer::register_image(context, name, texture.clone());
        }
        for (name, svg) in [
            (
                "cloud-rain",
                include_bytes!("../../../../../assets/icons/lucide/cloud-rain.svg").as_slice(),
            ),
            (
                "droplet",
                include_bytes!("../../../../../assets/icons/lucide/droplet.svg").as_slice(),
            ),
            (
                "health/stand",
                br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="4" r="2"/><path d="M7 10l5-2 5 2M12 8v7m0 0-4 6m4-6 4 6"/></svg>"#.as_slice(),
            ),
            (
                "rss",
                br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="5" cy="19" r="1" fill="currentColor"/><path d="M4 11a9 9 0 0 1 9 9M4 4a16 16 0 0 1 16 16"/></svg>"#.as_slice(),
            ),
            (
                "mail",
                br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2"/><path d="m3 7 9 6 9-6"/></svg>"#.as_slice(),
            ),
            (
                "health/heart",
                br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M20.8 4.6a5.5 5.5 0 0 0-7.8 0L12 5.7l-1.1-1.1a5.5 5.5 0 0 0-7.8 7.8L12 21l8.8-8.6a5.5 5.5 0 0 0 0-7.8Z"/><path d="M5 12h4l2-3 2 6 2-3h4"/></svg>"#.as_slice(),
            ),
            (
                "eye",
                include_bytes!("../../../../../assets/icons/lucide/eye.svg").as_slice(),
            ),
            (
                "gauge",
                include_bytes!("../../../../../assets/icons/lucide/gauge.svg").as_slice(),
            ),
            (
                "locate-fixed",
                include_bytes!("../../../../../assets/icons/lucide/locate-fixed.svg").as_slice(),
            ),
            (
                "map-pin",
                include_bytes!("../../../../../assets/icons/lucide/map-pin.svg").as_slice(),
            ),
            (
                "search",
                include_bytes!("../../../../../assets/icons/lucide/search.svg").as_slice(),
            ),
            (
                "sun",
                include_bytes!("../../../../../assets/icons/lucide/sun.svg").as_slice(),
            ),
            (
                "sunrise",
                include_bytes!("../../../../../assets/icons/lucide/sunrise.svg").as_slice(),
            ),
            (
                "sunset",
                include_bytes!("../../../../../assets/icons/lucide/sunset.svg").as_slice(),
            ),
            (
                "thermometer",
                include_bytes!("../../../../../assets/icons/lucide/thermometer.svg").as_slice(),
            ),
            (
                "triangle-alert",
                include_bytes!("../../../../../assets/icons/lucide/triangle-alert.svg").as_slice(),
            ),
            (
                "wind",
                include_bytes!("../../../../../assets/icons/lucide/wind.svg").as_slice(),
            ),
        ] {
            crate::ui::renderer::register_image(context, name, load(context, name, svg));
        }
        register_weather_icons(context);
        icons
    }
}

pub(super) const WEATHER_ICON_PIXELS: u32 = 192;

fn register_weather_icons(context: &egui::Context) {
    for (name, svg) in [
        (
            "meteo/clear-day",
            include_bytes!("../../../../../assets/icons/meteocons/clear-day.svg").as_slice(),
        ),
        (
            "meteo/clear-night",
            include_bytes!("../../../../../assets/icons/meteocons/clear-night.svg").as_slice(),
        ),
        (
            "meteo/partly-cloudy-day",
            include_bytes!("../../../../../assets/icons/meteocons/partly-cloudy-day.svg")
                .as_slice(),
        ),
        (
            "meteo/partly-cloudy-night",
            include_bytes!("../../../../../assets/icons/meteocons/partly-cloudy-night.svg")
                .as_slice(),
        ),
        (
            "meteo/overcast",
            include_bytes!("../../../../../assets/icons/meteocons/overcast.svg").as_slice(),
        ),
        (
            "meteo/fog",
            include_bytes!("../../../../../assets/icons/meteocons/fog.svg").as_slice(),
        ),
        (
            "meteo/drizzle",
            include_bytes!("../../../../../assets/icons/meteocons/drizzle.svg").as_slice(),
        ),
        (
            "meteo/rain",
            include_bytes!("../../../../../assets/icons/meteocons/rain.svg").as_slice(),
        ),
        (
            "meteo/sleet",
            include_bytes!("../../../../../assets/icons/meteocons/sleet.svg").as_slice(),
        ),
        (
            "meteo/snow",
            include_bytes!("../../../../../assets/icons/meteocons/snow.svg").as_slice(),
        ),
        (
            "meteo/thunderstorms",
            include_bytes!("../../../../../assets/icons/meteocons/thunderstorms.svg").as_slice(),
        ),
        (
            "meteo/not-available",
            include_bytes!("../../../../../assets/icons/meteocons/not-available.svg").as_slice(),
        ),
    ] {
        let texture = rasterize_svg(context, name, svg, WEATHER_ICON_PIXELS);
        crate::ui::renderer::register_image(context, name, texture);
    }
}

fn load(context: &egui::Context, name: &str, svg: &[u8]) -> TextureHandle {
    let svg = String::from_utf8_lossy(svg).replace("currentColor", "#FFFFFF");
    rasterize_svg(context, name, svg.as_bytes(), 96)
}

fn rasterize_svg(context: &egui::Context, name: &str, svg: &[u8], pixels: u32) -> TextureHandle {
    let image = svg_image(svg, pixels)
        .unwrap_or_else(|error| panic!("invalid bundled icon {name}: {error}"));
    context.load_texture(
        name,
        image,
        egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
    )
}

pub(super) fn svg_image(svg: &[u8], pixels: u32) -> Result<egui::ColorImage, String> {
    egui_extras::image::load_svg_bytes_with_size(svg, Some(egui::SizeHint::Size(pixels, pixels)))
}
