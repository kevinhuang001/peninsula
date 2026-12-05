mod accounts;
mod delivery;
mod runtime;

mod client;
mod otp;
mod view;

use peninsula_contracts::view::WidgetBounds;
use peninsula_contracts::{
    Action, ContributionDescriptor, ContributionKind, ExtensionDescriptor, ExtensionId,
    ExtensionOutput, Notification, NotificationAction, NotificationPriority, ReloadPolicy,
    SettingSchema, SettingValue, Settings, WidgetView,
};
use peninsula_extension::{NotificationPresentationProvider, RuntimeExtension};
use peninsula_platform::webview as reader;
use peninsula_sdk::ExtensionContext;
use peninsula_sdk::{
    execution::tasks::{CancellationToken, TaskScope},
    security::secrets::{SecretBackend, SecretStore},
    storage::ExtensionStorage,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    time::{Duration, Instant, SystemTime},
};

const ID: &str = "builtin.mail";
const WIDGET_ID: &str = "builtin.mail/inbox";
const SERVICE_ID: &str = "builtin.mail/service.sync";
const NOTIFICATION_ID: &str = "builtin.mail/updates";
const ACCOUNT_FILE: &str = "accounts.json";
const REFRESH_MINUTES_KEY: &str = "refresh_minutes";
const DEFAULT_REFRESH_MINUTES: i64 = 3;
const MAX_MESSAGES: usize = 200;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Account {
    id: String,
    email: String,
    server: String,
    port: u16,
    #[serde(default)]
    last_uid: Option<u32>,
}

#[derive(Clone, Debug)]
struct EmailMessage {
    uid: u32,
    from: String,
    subject: String,
    date: String,
    timestamp: i64,
    is_read: bool,
    verification_code: Option<String>,
}

#[derive(Clone, Debug)]
struct OpenedMessage {
    from: String,
    subject: String,
    date: String,
    body: String,
    unread_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct NotificationTarget {
    account_id: String,
    uid: u32,
}

#[derive(Default)]
struct Mailbox {
    messages: Vec<EmailMessage>,
    unread_count: usize,
    pending: bool,
    error: Option<String>,
    credential_warning: Option<String>,
}

enum WorkerRequest {
    Refresh {
        account: Account,
        password: String,
    },
    Open {
        account: Account,
        password: String,
        uid: u32,
    },
    Stop,
}

enum WorkerResult {
    Refreshed {
        account_id: String,
        result: Result<client::MailboxSnapshot, String>,
    },
    Opened {
        account_id: String,
        uid: u32,
        result: Result<OpenedMessage, String>,
    },
}

struct Worker {
    requests: Sender<WorkerRequest>,
    results: Receiver<WorkerResult>,
}

impl Worker {
    fn start(tasks: TaskScope, notifications: Arc<AtomicBool>) -> Result<Self, String> {
        let (requests, incoming) = mpsc::channel();
        let (outgoing, results) = mpsc::channel();
        tasks
            .spawn("mail-imap", move |cancel: CancellationToken| {
                while !cancel.is_cancelled() {
                    let Ok(request) = incoming.recv() else {
                        break;
                    };
                    if cancel.is_cancelled() {
                        break;
                    }
                    let result = match request {
                        WorkerRequest::Refresh { account, password } => {
                            let account_id = account.id.clone();
                            WorkerResult::Refreshed {
                                account_id,
                                result: client::fetch_mailbox(
                                    &account,
                                    &password,
                                    account.last_uid,
                                    &cancel,
                                    &notifications,
                                ),
                            }
                        }
                        WorkerRequest::Open {
                            account,
                            password,
                            uid,
                        } => {
                            let account_id = account.id.clone();
                            WorkerResult::Opened {
                                account_id,
                                uid,
                                result: client::open_message(&account, &password, uid, &cancel),
                            }
                        }
                        WorkerRequest::Stop => break,
                    };
                    if outgoing.send(result).is_err() {
                        break;
                    }
                }
            })
            .map_err(|error| format!("无法启动邮件同步：{error}"))?;
        Ok(Self { requests, results })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.requests.send(WorkerRequest::Stop);
    }
}

pub struct MailExtension {
    accounts: Vec<Account>,
    mailboxes: HashMap<String, Mailbox>,
    passwords: HashMap<String, String>,
    selected: Option<String>,
    storage: Option<ExtensionStorage>,
    secrets: Option<SecretStore>,
    worker: Option<Worker>,
    widget_worker: Option<Worker>,
    opening: Option<(String, u32)>,
    reader: Option<reader::Reader>,
    adding: bool,
    email_draft: String,
    server_draft: String,
    port_draft: String,
    password_draft: String,
    error: Option<String>,
    pending_notifications: Vec<Notification>,
    refresh_interval: Duration,
    next_refresh: Instant,
    notify_new: Arc<AtomicBool>,
}

impl Default for MailExtension {
    fn default() -> Self {
        Self {
            accounts: Vec::new(),
            mailboxes: HashMap::new(),
            passwords: HashMap::new(),
            selected: None,
            storage: None,
            secrets: None,
            worker: None,
            widget_worker: None,
            opening: None,
            reader: None,
            adding: false,
            email_draft: String::new(),
            server_draft: "imap.gmail.com".into(),
            port_draft: "993".into(),
            password_draft: String::new(),
            error: None,
            pending_notifications: Vec::new(),
            refresh_interval: Duration::from_secs(DEFAULT_REFRESH_MINUTES as u64 * 60),
            next_refresh: Instant::now(),
            notify_new: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl MailExtension {
    fn request_refresh(&mut self, account: &Account) {
        let Some(mailbox) = self.mailboxes.get_mut(&account.id) else {
            return;
        };
        if mailbox.pending {
            return;
        }
        let Some(password) = self.passwords.get(&account.id).cloned() else {
            mailbox.error = Some("请重新添加账号并输入应用专用密码".into());
            return;
        };
        let Some(worker) = self.worker.as_ref() else {
            mailbox.error = Some("邮件同步服务尚未启动".into());
            return;
        };
        match worker.requests.send(WorkerRequest::Refresh {
            account: account.clone(),
            password,
        }) {
            Ok(()) => {
                mailbox.pending = true;
                mailbox.error = None;
            }
            Err(error) => mailbox.error = Some(format!("无法开始邮件同步：{error}")),
        }
    }

    fn refresh_accounts(&mut self) {
        let accounts = self.accounts.clone();
        for account in &accounts {
            self.request_refresh(account);
        }
    }

    fn refresh_selected(&mut self) {
        let account = self
            .selected
            .as_ref()
            .and_then(|id| self.accounts.iter().find(|account| &account.id == id))
            .cloned();
        if let Some(account) = account {
            self.request_refresh(&account);
        }
    }

    fn queue_open(&mut self, account_id: &str, uid: u32) -> Result<(), String> {
        if self
            .opening
            .as_ref()
            .is_some_and(|(id, pending_uid)| id == account_id && *pending_uid == uid)
        {
            return Ok(());
        }
        let account = self
            .accounts
            .iter()
            .find(|account| account.id == account_id)
            .cloned()
            .ok_or_else(|| "这个邮件账号已经删除".to_owned())?;
        let password = self
            .passwords
            .get(account_id)
            .cloned()
            .ok_or_else(|| "请重新添加账号并输入应用专用密码".to_owned())?;
        let worker = self
            .widget_worker
            .as_ref()
            .ok_or_else(|| "邮件同步服务尚未启动".to_owned())?;
        worker
            .requests
            .send(WorkerRequest::Open {
                account,
                password,
                uid,
            })
            .map_err(|error| format!("无法打开邮件：{error}"))?;
        self.opening = Some((account_id.into(), uid));
        self.error = None;
        Ok(())
    }

    fn invalidated(&self) -> ExtensionOutput {
        ExtensionOutput {
            invalidated: vec![ExtensionId::builtin(WIDGET_ID)],
            ..Default::default()
        }
    }

    fn configure(&mut self, settings: &Settings) {
        if let Some(SettingValue::Integer(minutes)) = settings.get(REFRESH_MINUTES_KEY) {
            self.refresh_interval = Duration::from_secs((*minutes).clamp(1, 60) as u64 * 60);
            self.next_refresh = Instant::now() + self.refresh_interval;
        }
    }

    fn poll_worker(&mut self) -> bool {
        let results: Vec<_> = self
            .worker
            .iter()
            .chain(&self.widget_worker)
            .flat_map(|worker| worker.results.try_iter())
            .collect();
        let mut changed = false;
        for result in results {
            changed |= self.receive(result);
        }
        changed
    }
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
