mod runtime;
mod symbols;
use symbols::normalize_assets;
use symbols::parse_asset;

mod client;
mod model;
mod view;

use crate::{
    contracts::view::{Overflow, ScrollAxes, WidgetBounds},
    contracts::{
        Action, CapsuleView, ContributionDescriptor, ContributionKind, ExecutionPolicy,
        ExtensionDescriptor, ExtensionId, ExtensionOutput, Notification, NotificationAlertView,
        NotificationCenterItemView, NotificationPriority, ReloadPolicy, SettingSchema,
        SettingValue, Settings,
    },
    extension::{NotificationPresentationProvider, RuntimeExtension},
    sdk::ExtensionContext,
};
use model::{Asset, MarketKind, MarketQuote};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const ID: &str = "builtin.market";
const WIDGET_ID: &str = "builtin.market/overview";
const SERVICE_ID: &str = "builtin.market/service.quotes";
const CONDITION: &str = "condition";
const THRESHOLD: &str = "threshold";
const ADD_KEY: &str = "market-symbol";
const ADD_ACTION: &str = "market:add";
const ADD_OPEN_ACTION: &str = "market:add-open";
const ADD_CANCEL_ACTION: &str = "market:add-cancel";
const REMOVE_PREFIX: &str = "market:remove:";
const REFRESH_INTERVAL: Duration = Duration::from_secs(30);
const MAX_ASSETS: usize = 24;
const DEFAULT_ALERT_INTERVAL_MINUTES: u32 = 30;
const SETTINGS_ALERT_INTERVAL: &str = "alert_interval_minutes";

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Watchlist {
    #[serde(default = "default_assets")]
    assets: Vec<Asset>,
}

#[derive(Clone, Copy, Debug)]
enum AlertCondition {
    Greater,
    Less,
}

impl Default for Watchlist {
    fn default() -> Self {
        Self {
            assets: default_assets(),
        }
    }
}

fn default_assets() -> Vec<Asset> {
    [
        (MarketKind::Stock, "AAPL"),
        (MarketKind::Stock, "NVDA"),
        (MarketKind::Stock, "TSLA"),
        (MarketKind::Crypto, "BTC"),
        (MarketKind::Crypto, "ETH"),
        (MarketKind::Crypto, "SOL"),
    ]
    .into_iter()
    .map(|(kind, symbol)| Asset {
        kind,
        symbol: symbol.into(),
    })
    .collect()
}

pub struct MarketExtension {
    watchlist: Watchlist,
    watchlist_revision: u64,
    quotes: HashMap<String, MarketQuote>,
    draft: String,
    error: Option<String>,
    pending: Option<Receiver<Vec<MarketQuote>>>,
    watchlist_path: Option<PathBuf>,
    alert_interval_minutes: u32,
    active: BTreeMap<ExtensionId, Settings>,
    next_refresh: Instant,
    refresh_requested: bool,
    refreshing: bool,
    add_open: bool,
    last_updated: Option<String>,
    last_alerts: HashMap<String, Instant>,
    pending_notifications: Vec<Notification>,
}

impl MarketExtension {
    pub fn new() -> Self {
        let watchlist = Watchlist::default();
        Self {
            quotes: loading_quotes(&watchlist.assets),
            watchlist,
            watchlist_revision: 0,
            draft: String::new(),
            error: None,
            pending: None,
            watchlist_path: None,
            alert_interval_minutes: DEFAULT_ALERT_INTERVAL_MINUTES,
            active: BTreeMap::new(),
            next_refresh: Instant::now(),
            refresh_requested: false,
            refreshing: false,
            add_open: false,
            last_updated: None,
            last_alerts: HashMap::new(),
            pending_notifications: Vec::new(),
        }
    }

    fn start_fetch(&mut self, context: &ExtensionContext) {
        if self.pending.is_some() {
            return;
        }
        let full_watchlist = self.active.contains_key(&ExtensionId::builtin(WIDGET_ID));
        let assets: Vec<_> = self
            .watchlist
            .assets
            .iter()
            .filter(|asset| {
                full_watchlist
                    || self.active.contains_key(&capsule_item_id(asset))
                    || self.active.contains_key(&alert_id(asset))
            })
            .cloned()
            .collect();
        if assets.is_empty() {
            self.refresh_requested = false;
            self.next_refresh = Instant::now() + REFRESH_INTERVAL;
            return;
        }
        let cached_logos = self
            .quotes
            .iter()
            .filter_map(|(key, quote)| quote.logo.clone().map(|logo| (key.clone(), logo)))
            .collect();
        let (sender, receiver) = mpsc::channel();
        match context.sdk().tasks().spawn("market-quotes", move |cancel| {
            if let Ok(Some(quotes)) = crate::sdk::http::run_cancellable(
                &cancel,
                client::fetch_quotes(&assets, &cached_logos),
            ) {
                let _ = sender.send(quotes);
            }
        }) {
            Ok(_) => {
                self.pending = Some(receiver);
                self.refresh_requested = false;
                self.refreshing = true;
                self.error = None;
            }
            Err(error) => {
                self.error = Some(format!("无法启动行情查询：{error}"));
                self.next_refresh = Instant::now() + REFRESH_INTERVAL;
            }
        }
    }

    fn poll_fetch(&mut self, now: Instant) -> bool {
        let Some(receiver) = &self.pending else {
            return false;
        };
        match receiver.try_recv() {
            Ok(quotes) => {
                self.pending = None;
                self.refreshing = false;
                for quote in quotes {
                    let key = quote.asset.cache_key();
                    if let (Some(current), Some(settings)) =
                        (quote.price, self.active.get(&alert_id(&quote.asset)))
                    {
                        let threshold = threshold(settings);
                        let condition = if matches!(settings.get(CONDITION), Some(SettingValue::Enum(value)) if value == "低于")
                        {
                            AlertCondition::Less
                        } else {
                            AlertCondition::Greater
                        };
                        let cooldown =
                            Duration::from_secs(u64::from(self.alert_interval_minutes) * 60);
                        let triggered = match condition {
                            AlertCondition::Greater => current > threshold,
                            AlertCondition::Less => current < threshold,
                        };
                        let cooling_down = self
                            .last_alerts
                            .get(&key)
                            .is_some_and(|last| now.saturating_duration_since(*last) < cooldown);
                        if threshold > 0.0 && triggered && !cooling_down {
                            self.pending_notifications
                                .push(price_alert(&quote, threshold, condition));
                            self.last_alerts.insert(key.clone(), now);
                        }
                    }
                    self.quotes.insert(key, quote);
                }
                self.retain_current_quotes();
                self.last_updated = Some(local_time());
                self.next_refresh = now + REFRESH_INTERVAL;
                true
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                self.refreshing = false;
                self.error = Some("行情服务暂时中断".into());
                self.next_refresh = now + REFRESH_INTERVAL;
                true
            }
        }
    }

    fn retain_current_quotes(&mut self) {
        self.quotes.retain(|key, _| {
            self.watchlist
                .assets
                .iter()
                .any(|asset| asset.cache_key() == *key)
        });
    }

    fn add_asset(&mut self) {
        let asset = match parse_asset(&self.draft) {
            Ok(asset) => asset,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        if self.watchlist.assets.contains(&asset) {
            self.error = Some(format!("{} 已在自选列表中", asset.symbol));
            return;
        }
        if self.watchlist.assets.len() >= MAX_ASSETS {
            self.error = Some(format!("自选列表最多添加 {MAX_ASSETS} 个代码"));
            return;
        }
        let key = asset.cache_key();
        self.watchlist.assets.push(asset.clone());
        self.quotes.insert(key.clone(), MarketQuote::loading(asset));
        if let Err(error) = self.save_watchlist() {
            self.watchlist.assets.pop();
            self.quotes.remove(&key);
            self.error = Some(format!("自选列表保存失败：{error}"));
            return;
        }
        self.error = None;
        self.draft.clear();
        self.watchlist_revision = self.watchlist_revision.wrapping_add(1);
        self.refresh_requested = true;
    }

    fn remove_asset(&mut self, kind: MarketKind, symbol: &str) {
        let key = format!("{}:{symbol}", kind.key());
        let previous = self.watchlist.clone();
        self.watchlist
            .assets
            .retain(|asset| asset.kind != kind || asset.symbol != symbol);
        if let Err(error) = self.save_watchlist() {
            self.watchlist = previous;
            self.error = Some(format!("自选列表保存失败：{error}"));
            return;
        }
        if self.watchlist.assets != previous.assets {
            self.watchlist_revision = self.watchlist_revision.wrapping_add(1);
        }
        self.quotes.remove(&key);
        self.last_alerts.remove(&key);
    }

    fn save_watchlist(&self) -> Result<(), String> {
        let Some(path) = &self.watchlist_path else {
            return Err("设置目录尚未就绪".into());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let bytes =
            serde_json::to_vec_pretty(&self.watchlist).map_err(|error| error.to_string())?;
        let directory = path.parent().ok_or_else(|| "设置目录无效".to_owned())?;
        let mut temporary =
            tempfile::NamedTempFile::new_in(directory).map_err(|error| error.to_string())?;
        std::io::Write::write_all(&mut temporary, &bytes).map_err(|error| error.to_string())?;
        temporary
            .as_file()
            .sync_all()
            .map_err(|error| error.to_string())?;
        temporary
            .persist(path)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

fn asset_id(asset: &Asset) -> String {
    // Underscores are not valid market symbols. This mapping is injective for
    // normalized symbols, including index symbols that begin with a caret.
    let symbol = asset.symbol.replace('^', "_");
    format!("{ID}/assets/{}/{symbol}", asset.kind.key())
}

pub(in crate::builtins::market) fn capsule_item_id(asset: &Asset) -> ExtensionId {
    ExtensionId::new(asset_id(asset)).expect("normalized market asset IDs are valid")
}

fn alert_id(asset: &Asset) -> ExtensionId {
    ExtensionId::new(format!("{}/price-alert", asset_id(asset))).expect("normalized alert ID")
}

fn threshold(settings: &Settings) -> f64 {
    match settings.get(THRESHOLD) {
        Some(SettingValue::Float(value)) => *value,
        _ => 0.0,
    }
}

impl Default for MarketExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl NotificationPresentationProvider for MarketExtension {
    fn alert_view(&self, notification: &Notification) -> NotificationAlertView {
        NotificationAlertView {
            title: notification.title.clone(),
            body: notification.body.clone(),
            icon: Some("chart".into()),
            actions: notification.actions.clone(),
        }
    }

    fn center_item_view(&self, notification: &Notification) -> NotificationCenterItemView {
        NotificationCenterItemView {
            title: notification.title.clone(),
            body: notification.body.clone(),
            icon: Some("chart".into()),
        }
    }

    fn handles_notification(&self, source_id: &ExtensionId) -> bool {
        self.watchlist
            .assets
            .iter()
            .any(|asset| alert_id(asset) == *source_id)
    }
}

fn price_alert(quote: &MarketQuote, threshold: f64, condition: AlertCondition) -> Notification {
    let price = quote.price.unwrap_or(threshold);
    let operator = match condition {
        AlertCondition::Greater => ">",
        AlertCondition::Less => "<",
    };
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    Notification {
        source_id: alert_id(&quote.asset),
        id: format!("{}:{nonce}", quote.asset.cache_key()),
        title: format!("{} 价格提醒", quote.asset.symbol),
        body: format!(
            "{} 当前价格 {}，已满足 {} {} 的提醒条件",
            quote.asset.symbol,
            view::format_price(price, &quote.currency),
            operator,
            view::format_price(threshold, &quote.currency),
        ),
        icon: Some("chart".into()),
        priority: NotificationPriority::Normal,
        actions: Vec::new(),
        created_at: SystemTime::now(),
    }
}

fn local_time() -> String {
    time::OffsetDateTime::now_local()
        .map(|now| format!("{:02}:{:02}:{:02}", now.hour(), now.minute(), now.second()))
        .unwrap_or_else(|_| "刚刚".into())
}

fn loading_quotes(assets: &[Asset]) -> HashMap<String, MarketQuote> {
    assets
        .iter()
        .cloned()
        .map(|asset| (asset.cache_key(), MarketQuote::loading(asset)))
        .collect()
}

#[cfg(test)]
mod notification_contract_tests;
