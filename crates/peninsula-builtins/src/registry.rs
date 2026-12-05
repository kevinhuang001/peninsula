#[cfg(any(target_os = "linux", target_os = "windows"))]
use crate::music;
use crate::{
    bilibili, calendar, device, download, health, kuaidi, mail, market, performance, pomodoro, rss,
    weather,
};
use peninsula_extension::RuntimeExtension;

pub fn runtimes() -> Vec<Box<dyn RuntimeExtension>> {
    vec![
        Box::new(performance::PerformanceExtension::default()),
        Box::new(download::DownloadExtension::default()),
        Box::new(pomodoro::PomodoroExtension::default()),
        Box::new(health::HealthExtension::default()),
        Box::new(rss::RssExtension::default()),
        Box::new(mail::MailExtension::default()),
        Box::new(market::MarketExtension::new()),
        Box::new(calendar::CalendarExtension::default()),
        Box::new(bilibili::BilibiliExtension::default()),
        Box::new(kuaidi::KuaidiExtension::default()),
        Box::new(weather::WeatherExtension::new(
            weather::WeatherPreferences::default(),
        )),
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        Box::new(music::MusicExtension::default()),
        Box::new(device::DeviceExtension::default()),
    ]
}
