mod forecast_view;
use forecast_view::error_root;
use forecast_view::loading_root;
use forecast_view::temperature_label;
use forecast_view::weather_icon;
use forecast_view::weather_root;
mod runtime;

use super::{
    alerts::{self, WeatherAlert},
    client,
    model::{
        time_hm, uv_level, weather_description, wind_direction, wind_level, Location, Snapshot,
    },
    preferences::WeatherPreferences,
};
use peninsula_contracts::view::*;
use peninsula_contracts::{
    Action, CapsuleView, ContributionDescriptor, ContributionKind, ExtensionId, ExtensionOutput,
    Notification, NotificationAlertView, NotificationCenterItemView, NotificationPriority,
};
use peninsula_extension::RuntimeExtension;
use peninsula_sdk::ExtensionContext;
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant, SystemTime},
};

pub const WIDGET_ID: &str = "builtin.weather/forecast";
pub const CAPSULE_ID: &str = "builtin.weather/current";
const SERVICE_ID: &str = "builtin.weather/service.forecast";
pub const ALERTS_ID: &str = "builtin.weather/alerts";

const RETRY_INTERVAL: Duration = Duration::from_secs(60);
const WIDGET_SIZE: [f32; 2] = [506.0, 456.0];
const CAPSULE_WIDTH: f32 = 68.0;
const HOURLY_COUNT: usize = 5;

pub fn descriptors() -> Vec<ContributionDescriptor> {
    vec![
        ContributionDescriptor::builtin(
            WIDGET_ID,
            ContributionKind::Widget,
            "天气",
            "cloud-sun",
            true,
            4,
        )
        .with_dependency(ExtensionId::builtin(SERVICE_ID))
        .with_size_hint(WIDGET_SIZE[0], WIDGET_SIZE[1])
        .with_widget_bounds(WidgetBounds {
            fit_height: true,
            overflow: Overflow::Scroll(ScrollAxes::Vertical),
            ..WidgetBounds::default()
        })
        .with_capabilities(vec![
            peninsula_contracts::Capability::View,
            peninsula_contracts::Capability::Action,
            peninsula_contracts::Capability::Event,
        ]),
        ContributionDescriptor::builtin(
            CAPSULE_ID,
            ContributionKind::Capsule,
            "天气",
            "cloud-sun",
            true,
            8,
        )
        .with_dependency(ExtensionId::builtin(SERVICE_ID))
        .with_size_hint(CAPSULE_WIDTH, 28.0),
        ContributionDescriptor::builtin(
            ALERTS_ID,
            ContributionKind::Notification,
            "天气风险提示",
            "triangle-alert",
            true,
            2,
        )
        .with_capabilities(vec![
            peninsula_contracts::Capability::Event,
            peninsula_contracts::Capability::Action,
        ])
        .with_dependency(ExtensionId::builtin(SERVICE_ID)),
        ContributionDescriptor::builtin(
            SERVICE_ID,
            ContributionKind::BackgroundService,
            "天气服务",
            "cloud-sun",
            true,
            0,
        )
        .with_execution_policy(peninsula_contracts::ExecutionPolicy::Interval(
            Duration::from_millis(250),
        )),
    ]
}

pub struct WeatherExtension {
    preferences: WeatherPreferences,
    snapshot: Option<Snapshot>,
    alerts: Vec<WeatherAlert>,
    error: Option<String>,
    request_cancel: Option<peninsula_sdk::tasks::CancellationToken>,
    alerts_enabled: bool,
    pending: Option<Receiver<Result<Snapshot, String>>>,
    auto_location: Option<Location>,
    published_alerts: HashMap<String, alerts::Severity>,
    alert_history_path: Option<PathBuf>,
    next_refresh: Instant,
    last_success: Option<Instant>,
    forecast_hour: Option<i64>,
}

impl WeatherExtension {
    pub fn new(preferences: WeatherPreferences) -> Self {
        Self {
            preferences,
            snapshot: None,
            alerts: Vec::new(),
            error: None,
            pending: None,
            request_cancel: None,
            alerts_enabled: true,
            auto_location: None,
            published_alerts: HashMap::new(),
            alert_history_path: None,
            next_refresh: Instant::now(),
            last_success: None,
            forecast_hour: None,
        }
    }

    pub fn set_preferences(&mut self, preferences: &WeatherPreferences) -> bool {
        if self.preferences == *preferences {
            return false;
        }
        let location_changed = self.preferences.auto_locate != preferences.auto_locate
            || self.preferences.location != preferences.location;
        let interval_changed = self.preferences.refresh_minutes != preferences.refresh_minutes;
        self.preferences = preferences.clone();
        if location_changed {
            self.snapshot = None;
            self.alerts.clear();
            self.error = None;
            self.auto_location = None;
            self.cancel_fetch();
            self.last_success = None;
            self.next_refresh = Instant::now();
        } else if interval_changed && self.error.is_none() {
            if let Some(last_success) = self.last_success {
                self.next_refresh = last_success + self.preferences.refresh_interval();
            }
        }
        true
    }

    fn cancel_fetch(&mut self) {
        self.pending = None;
        if let Some(token) = self.request_cancel.take() {
            token.cancel();
        }
    }

    fn start_fetch(&mut self, context: &ExtensionContext) {
        if self.pending.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let preferences = self.preferences.clone();
        let cached_auto_location = self.auto_location.clone();
        let token = peninsula_sdk::tasks::CancellationToken::default();
        let cancellation = token.clone();
        let spawn = context
            .sdk()
            .tasks()
            .spawn("weather-forecast", move |scope| {
                if scope.is_cancelled() {
                    return;
                }
                let result = peninsula_sdk::http::run_cancellable(
                    &cancellation,
                    client::fetch(&preferences, cached_auto_location.as_ref()),
                );
                if let Ok(Some(snapshot)) = result {
                    let _ = sender.send(snapshot);
                }
            });
        match spawn {
            Ok(()) => {
                self.pending = Some(receiver);
                self.request_cancel = Some(token);
            }
            Err(error) => {
                self.error = Some(error.to_string());
                self.next_refresh = Instant::now() + RETRY_INTERVAL;
            }
        }
    }

    fn apply_snapshot(&mut self, snapshot: Snapshot, now: Instant, output: &mut ExtensionOutput) {
        self.auto_location = self
            .preferences
            .auto_locate
            .then(|| snapshot.location.clone());
        let derived = if self.alerts_enabled {
            alerts::derive(&snapshot)
        } else {
            Vec::new()
        };
        if self.alerts_enabled {
            if let Some(today) = snapshot.today() {
                self.published_alerts.retain(|id, _| {
                    id.split_once(':')
                        .is_some_and(|(date, _)| date >= today.date.as_str())
                });
            }
            let mut published = false;
            for alert in &derived {
                let key = format!(
                    "{}:{:.2}:{:.2}",
                    alert.id, snapshot.location.latitude, snapshot.location.longitude
                );
                let should_publish = self
                    .published_alerts
                    .get(&key)
                    .is_none_or(|severity| alert.severity > *severity);
                if should_publish {
                    self.published_alerts.insert(key, alert.severity);
                    output
                        .notifications
                        .push(alert_notification(alert, &snapshot.location));
                    published = true;
                }
            }
            if published {
                if let Some(path) = &self.alert_history_path {
                    if let Err(error) = save_alert_history(path, &self.published_alerts) {
                        eprintln!("Unable to save weather alert history: {error}");
                    }
                }
            }
        }
        self.alerts = derived;
        self.snapshot = Some(snapshot);
        self.error = None;
        self.last_success = Some(now);
        self.next_refresh = now + self.preferences.refresh_interval();
    }

    fn poll_fetch(&mut self, now: Instant, output: &mut ExtensionOutput) -> bool {
        let Some(receiver) = &self.pending else {
            return false;
        };
        match receiver.try_recv() {
            Ok(Ok(snapshot)) => {
                self.pending = None;
                self.apply_snapshot(snapshot, now, output);
                true
            }
            Ok(Err(error)) => {
                self.pending = None;
                self.error = Some(error);
                self.next_refresh = now + RETRY_INTERVAL;
                true
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                self.error = Some("天气服务意外结束，请稍后重试".into());
                self.next_refresh = now + RETRY_INTERVAL;
                true
            }
        }
    }

    fn root(&self) -> ViewNode {
        let refreshing = self.pending.is_some();
        if let Some(snapshot) = &self.snapshot {
            weather_root(
                snapshot,
                &self.alerts,
                self.error.as_deref(),
                refreshing,
                time::OffsetDateTime::now_utc(),
            )
        } else if let Some(error) = &self.error {
            error_root(error, refreshing)
        } else {
            loading_root(self.preferences.auto_locate, refreshing)
        }
    }

    #[cfg(test)]
    pub(crate) fn for_test(
        snapshot: Option<Snapshot>,
        alerts: Vec<WeatherAlert>,
        error: Option<String>,
    ) -> Self {
        Self {
            preferences: WeatherPreferences::default(),
            snapshot,
            alerts,
            error,
            pending: None,
            request_cancel: None,
            alerts_enabled: true,
            auto_location: None,
            published_alerts: HashMap::new(),
            alert_history_path: None,
            next_refresh: Instant::now() + Duration::from_secs(3600),
            last_success: None,
            forecast_hour: None,
        }
    }
}

impl peninsula_extension::NotificationPresentationProvider for WeatherExtension {
    fn alert_view(&self, notification: &Notification) -> NotificationAlertView {
        NotificationAlertView {
            title: notification.title.clone(),
            body: notification.body.clone(),
            icon: Some("triangle-alert".into()),
            actions: notification.actions.clone(),
        }
    }

    fn center_item_view(&self, notification: &Notification) -> NotificationCenterItemView {
        NotificationCenterItemView {
            title: notification.title.clone(),
            body: notification.body.clone(),
            icon: Some("triangle-alert".into()),
        }
    }

    fn handles_notification(&self, source_id: &ExtensionId) -> bool {
        source_id.as_str() == ALERTS_ID
    }
}

fn save_alert_history(path: &Path, alerts: &HashMap<String, alerts::Severity>) -> io::Result<()> {
    let directory = path
        .parent()
        .expect("weather history is in the extension data directory");
    fs::create_dir_all(directory)?;
    let file = tempfile::NamedTempFile::new_in(directory)?;
    serde_json::to_writer(file.as_file(), alerts)?;
    file.persist(path)?;
    Ok(())
}

fn alert_notification(alert: &WeatherAlert, location: &Location) -> Notification {
    Notification {
        source_id: ExtensionId::builtin(ALERTS_ID),
        id: format!(
            "forecast:{:.2}:{:.2}:{}:{}",
            location.latitude, location.longitude, alert.id, alert.severity as u8
        ),
        title: alert.title.clone(),
        body: format!("{}\n来源：Open-Meteo 预报推算", alert.body),
        icon: Some("triangle-alert".into()),
        priority: if alert.is_urgent() {
            NotificationPriority::High
        } else {
            NotificationPriority::Normal
        },
        actions: Vec::new(),
        created_at: SystemTime::now(),
    }
}

#[cfg(test)]
mod tests;
