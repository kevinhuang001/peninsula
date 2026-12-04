mod runtime;

mod feed;
mod view;

use feed::{article_html, Article, Feed};
use peninsula_contracts::{
    Action, ContributionDescriptor, ContributionKind, ExtensionDescriptor, ExtensionId,
    ExtensionOutput, Notification, NotificationAction, NotificationKey, NotificationPriority,
    ReloadPolicy, SettingSchema, SettingValue, Settings, WidgetView,
};
use peninsula_extension::{NotificationPresentationProvider, RuntimeExtension};
use peninsula_platform::webview as reader;
use peninsula_sdk::ExtensionContext;
use peninsula_sdk::{execution::tasks::TaskScope, storage::StorageArea};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant, SystemTime},
};

const ID: &str = "builtin.rss";
const WIDGET_ID: &str = "builtin.rss/reader";
const SERVICE_ID: &str = "builtin.rss/service.feed";
const NOTIFICATION_ID: &str = "builtin.rss/updates";

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ReaderTarget {
    url: String,
    source: String,
    article: Article,
}

fn notification_id(url: &str, article_id: &str) -> String {
    let mut hash = DefaultHasher::new();
    (url, article_id).hash(&mut hash);
    format!("rss-update-{:016x}", hash.finish())
}

struct Fetcher {
    requests: Sender<Option<String>>,
    results: Receiver<(String, Result<Feed, String>)>,
}

impl Fetcher {
    fn start(tasks: TaskScope) -> Result<Self, String> {
        let (requests, input) = mpsc::channel::<Option<String>>();
        let (output, results) = mpsc::channel();
        tasks
            .spawn("rss-fetch", move |cancelled| {
                while let Ok(Some(url)) = input.recv() {
                    if cancelled.is_cancelled() {
                        break;
                    }
                    let result = match peninsula_sdk::network::http::run_cancellable(
                        &cancelled,
                        feed::fetch(&url),
                    ) {
                        Ok(Some(result)) => result,
                        Ok(None) => break,
                        Err(error) => Err(error.to_string()),
                    };
                    if cancelled.is_cancelled() || output.send((url, result)).is_err() {
                        break;
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        Ok(Self { requests, results })
    }
}

impl Drop for Fetcher {
    fn drop(&mut self) {
        let _ = self.requests.send(None);
    }
}

pub struct RssExtension {
    feeds: Vec<Feed>,
    selected: Option<String>,
    storage: Option<StorageArea>,
    fetcher: Option<Fetcher>,
    pending: HashSet<String>,
    errors: HashMap<String, String>,
    error: Option<String>,
    adding: bool,
    draft: String,
    refresh_interval: Duration,
    next_refresh: Instant,
    reader: Option<reader::Reader>,
    alerts_enabled: bool,
}

impl Default for RssExtension {
    fn default() -> Self {
        Self {
            feeds: Vec::new(),
            selected: None,
            storage: None,
            fetcher: None,
            pending: HashSet::new(),
            errors: HashMap::new(),
            error: None,
            adding: false,
            draft: String::new(),
            refresh_interval: Duration::from_secs(600),
            next_refresh: Instant::now(),
            reader: None,
            alerts_enabled: true,
        }
    }
}

impl NotificationPresentationProvider for RssExtension {
    fn handles_notification(&self, source_id: &ExtensionId) -> bool {
        source_id.as_str() == NOTIFICATION_ID
    }

    fn on_notification_action(
        &mut self,
        notification: &Notification,
        action: &NotificationAction,
    ) -> Result<(), String> {
        if !self.handles_notification(&notification.source_id) || action.id != "view" {
            return Err("未知的 RSS 通知操作".into());
        }
        let target: ReaderTarget =
            serde_json::from_str(action.data.as_deref().ok_or("通知缺少文章信息")?)
                .map_err(|error| error.to_string())?;
        let result = self.open_article(&target);
        self.error = result.as_ref().err().cloned();
        result
    }
}

impl RssExtension {
    fn target(&self, url: &str, article_id: &str) -> Option<ReaderTarget> {
        let feed = self.feeds.iter().find(|feed| feed.url == url)?;
        let article = feed
            .articles
            .iter()
            .find(|article| article.id == article_id)?;
        Some(ReaderTarget {
            url: url.into(),
            source: feed.title.clone(),
            article: article.clone(),
        })
    }

    fn mark_read(&mut self, url: &str, article_id: &str, read: bool) -> Result<(), String> {
        let Some(index) = self.feeds.iter().position(|feed| feed.url == url) else {
            return Ok(());
        };
        let previous = self.feeds[index].read_ids.contains(article_id);
        if previous == read {
            return Ok(());
        }
        if read {
            self.feeds[index].read_ids.insert(article_id.into());
        } else {
            self.feeds[index].read_ids.remove(article_id);
        }
        if let Err(error) = self.save() {
            if previous {
                self.feeds[index].read_ids.insert(article_id.into());
            } else {
                self.feeds[index].read_ids.remove(article_id);
            }
            return Err(format!("阅读状态保存失败：{error}"));
        }
        Ok(())
    }

    fn open_article(&mut self, target: &ReaderTarget) -> Result<(), String> {
        // A closed native window may retain a detached WebKit layer tree.
        // Recreate it on the next open instead of reusing that drawing surface.
        if self.reader.as_ref().is_none_or(reader::Reader::is_closed) {
            self.reader = None;
            self.reader = Some(reader::Reader::new(reader::ReaderFile::Article)?);
        }
        let current = self
            .target(&target.url, &target.article.id)
            .unwrap_or_else(|| target.clone());
        let reader = self.reader.as_ref().unwrap();
        let article = &current.article;
        let link = article.link.as_deref();
        if article.body.trim().is_empty() {
            reader.show_url(&article.title, link.ok_or("这篇文章没有正文或原文链接")?)?;
        } else {
            reader.show_html(
                &article.title,
                &article_html(article, &current.source),
                link,
            )?;
        }
        if self.feeds.iter().any(|feed| feed.url == target.url) {
            self.selected = Some(target.url.clone());
        }
        self.mark_read(&target.url, &target.article.id, true)
    }

    fn receive_feed(
        &mut self,
        index: usize,
        incoming: Feed,
    ) -> Result<Option<Notification>, String> {
        let old = self.feeds[index].clone();
        let (merged, fresh) = old.merge(incoming);
        self.feeds[index] = merged;
        if let Err(error) = self.save() {
            self.feeds[index] = old;
            return Err(format!("文章缓存保存失败：{error}"));
        }
        let Some(article) = fresh.first().filter(|_| self.alerts_enabled) else {
            return Ok(None);
        };
        let feed = &self.feeds[index];
        let target = ReaderTarget {
            url: feed.url.clone(),
            source: feed.title.clone(),
            article: article.clone(),
        };
        Ok(Some(Notification {
            source_id: ExtensionId::builtin(NOTIFICATION_ID),
            id: notification_id(&feed.url, &article.id),
            title: format!("{} · {} 篇新文章", feed.title, fresh.len()),
            body: article.title.clone(),
            icon: Some("rss".into()),
            priority: NotificationPriority::Normal,
            actions: vec![NotificationAction {
                id: "view".into(),
                label: "查看".into(),
                data: Some(serde_json::to_string(&target).map_err(|error| error.to_string())?),
            }],
            created_at: SystemTime::now(),
        }))
    }

    fn changed(&self) -> ExtensionOutput {
        ExtensionOutput {
            invalidated: vec![ExtensionId::builtin(WIDGET_ID)],
            ..Default::default()
        }
    }

    fn save(&self) -> Result<(), String> {
        self.storage
            .as_ref()
            .ok_or("RSS 尚未启动")?
            .write_json("subscriptions.json", &self.feeds)
            .map_err(|error| error.to_string())
    }

    fn request(&mut self, url: String) {
        if self.pending.contains(&url) {
            return;
        }
        match self
            .fetcher
            .as_ref()
            .ok_or("RSS 尚未启动".to_owned())
            .and_then(|fetcher| {
                fetcher
                    .requests
                    .send(Some(url.clone()))
                    .map_err(|error| error.to_string())
            }) {
            Ok(()) => {
                self.pending.insert(url);
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn subscribe(&mut self) -> Result<(), String> {
        let url = feed::normalize_url(&self.draft)?;
        if !self.feeds.iter().any(|feed| feed.url == url) {
            let title = url::Url::parse(&url)
                .ok()
                .and_then(|url| url.host_str().map(str::to_owned))
                .unwrap_or_else(|| url.clone());
            self.feeds.push(Feed {
                url: url.clone(),
                title,
                articles: Vec::new(),
                initialized: false,
                seen_ids: Default::default(),
                read_ids: Default::default(),
            });
            if let Err(error) = self.save() {
                self.feeds.pop();
                return Err(format!("订阅保存失败：{error}"));
            }
        }
        self.selected = Some(url.clone());
        self.adding = false;
        self.draft.clear();
        self.request(url);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
