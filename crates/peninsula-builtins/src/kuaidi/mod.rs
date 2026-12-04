mod notifications;
use notifications::shipment_notification;

mod parcels;
mod poller;
mod widget;

use self::{
    parcels::{Parcel, ShipmentChange, Snapshot},
    poller::{Platform, SyncError},
};
use peninsula_contracts::view::{Overflow, ScrollAxes, WidgetBounds};
use peninsula_contracts::{
    Action, Capability, ContributionDescriptor, ContributionKind, ExtensionId, ExtensionOutput,
    Notification, NotificationPriority, ReloadPolicy, SettingSchema, SettingValue, Settings,
    WidgetView,
};
use peninsula_extension::{NotificationPresentationProvider, RuntimeExtension};
use peninsula_sdk::ExtensionContext;
use peninsula_sdk::{storage::StorageArea, tasks::TaskScope};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub const WIDGET_ID: &str = "builtin.kuaidi/shipments";
const SERVICE_ID: &str = "builtin.kuaidi/service.tracking";
const PICKUP_ID: &str = "builtin.kuaidi/pickup";
const NOTIFICATION_ID: &str = "builtin.kuaidi/notifications";
pub const DEFAULT_REFRESH_MINUTES: u16 = 20;
pub const REFRESH_MINUTES_KEY: &str = "refresh_minutes";
pub const MAX_REFRESH_MINUTES: u16 = 180;

pub fn descriptors() -> Vec<ContributionDescriptor> {
    vec![
        ContributionDescriptor::builtin(
            WIDGET_ID,
            ContributionKind::Widget,
            "快递",
            "bell",
            true,
            3,
        )
        .with_dependency(ExtensionId::builtin(SERVICE_ID))
        .with_capabilities(vec![Capability::Action])
        .with_widget_bounds(WidgetBounds {
            fit_width: true,
            fit_height: true,
            overflow: Overflow::Scroll(ScrollAxes::Vertical),
            ..WidgetBounds::default()
        }),
        ContributionDescriptor::builtin(
            NOTIFICATION_ID,
            ContributionKind::Notification,
            "快递动态",
            "bell",
            true,
            21,
        )
        .with_dependency(ExtensionId::builtin(SERVICE_ID)),
        ContributionDescriptor::builtin(
            PICKUP_ID,
            ContributionKind::Notification,
            "取件提醒",
            "bell",
            true,
            22,
        )
        .with_dependency(ExtensionId::builtin(SERVICE_ID)),
        ContributionDescriptor::builtin(
            SERVICE_ID,
            ContributionKind::BackgroundService,
            "物流查询",
            "bell",
            true,
            0,
        )
        .with_execution_policy(peninsula_contracts::ExecutionPolicy::Interval(
            Duration::from_millis(250),
        )),
    ]
}

#[derive(Default)]
struct Source {
    snapshot: Option<Snapshot>,
    error: Option<SyncError>,
}

struct Refresh {
    results: Receiver<(Platform, Result<Vec<Parcel>, SyncError>)>,
}

pub struct KuaidiExtension {
    storage: Option<StorageArea>,
    tasks: Option<TaskScope>,
    sources: [Source; 2],
    refresh: Option<Refresh>,
    last_poll: Option<Instant>,
    poll_interval: Duration,
    change_notifications: bool,
    pickup_notifications: bool,
    sequence: u64,
}

impl Default for KuaidiExtension {
    fn default() -> Self {
        Self {
            storage: None,
            tasks: None,
            sources: Default::default(),
            refresh: None,
            last_poll: None,
            poll_interval: Duration::from_secs(u64::from(DEFAULT_REFRESH_MINUTES) * 60),
            change_notifications: true,
            pickup_notifications: true,
            sequence: 0,
        }
    }
}

impl KuaidiExtension {
    fn begin_refresh(&mut self, now: Instant) {
        let Some(tasks) = self.tasks.as_ref() else {
            return;
        };
        let (sender, results) = mpsc::channel();
        let worker = tasks.spawn("kuaidi-sync", move |cancel| {
            let program = PathBuf::from("opencli");
            let cli = poller::check_plugin(&program, &cancel).map(|()| program);

            if cancel.is_cancelled() {
                return;
            }
            for platform in Platform::ALL {
                if cancel.is_cancelled() {
                    break;
                }
                let result = match &cli {
                    Ok(program) => platform.collect(program, &cancel),
                    Err(error) => Err(*error),
                };
                if sender.send((platform, result)).is_err() {
                    break;
                }
            }
        });
        if worker.is_ok() {
            self.refresh = Some(Refresh { results });
        } else {
            for source in &mut self.sources {
                source.error = Some(SyncError::Query);
            }
        }
        self.last_poll = Some(now);
    }

    fn receive(
        &mut self,
        platform: Platform,
        result: Result<Vec<Parcel>, SyncError>,
        notifications: &mut Vec<Notification>,
    ) {
        let source = &mut self.sources[platform as usize];
        let parcels = match result {
            Ok(parcels) => parcels,
            Err(error) => {
                source.error = Some(error);
                return;
            }
        };
        let mut snapshot = Snapshot {
            checked_at: SystemTime::now(),
            parcels,
        };
        let changes = if self.change_notifications || self.pickup_notifications {
            snapshot.changes(source.snapshot.as_ref())
        } else {
            Vec::new()
        };
        if let Some(storage) = &self.storage {
            let file = format!("{}.json", platform.command());
            source.error = storage
                .write_json(file, &snapshot)
                .err()
                .map(|_| SyncError::Save);
        }
        for change in changes {
            let (index, pickup) = match change {
                ShipmentChange::ReadyForPickup(index) if self.pickup_notifications => (index, true),
                ShipmentChange::Updated(index) | ShipmentChange::ReadyForPickup(index)
                    if self.change_notifications =>
                {
                    (index, false)
                }
                _ => continue,
            };
            self.sequence = self.sequence.wrapping_add(1);
            notifications.push(shipment_notification(
                platform,
                &snapshot.parcels[index],
                snapshot.checked_at,
                self.sequence,
                pickup,
            ));
        }
        source.snapshot = Some(snapshot);
    }
}

fn invalidated() -> ExtensionOutput {
    ExtensionOutput {
        invalidated: vec![ExtensionId::builtin(WIDGET_ID)],
        ..ExtensionOutput::default()
    }
}

impl RuntimeExtension for KuaidiExtension {
    fn descriptor(&self) -> peninsula_contracts::ExtensionDescriptor {
        let mut descriptor = peninsula_contracts::ExtensionDescriptor::builtin(
            "builtin.kuaidi",
            "快递",
            "物流状态与取件通知",
            descriptors(),
        );
        descriptor = descriptor.with_settings(
            2,
            vec![SettingSchema::new(
                REFRESH_MINUTES_KEY,
                SettingValue::Integer(i64::from(DEFAULT_REFRESH_MINUTES)),
                "快递刷新间隔（分钟）",
            )
            .range(1.0, f64::from(MAX_REFRESH_MINUTES))],
        );
        descriptor.execution_policy = peninsula_contracts::ExecutionPolicy::EventDriven;
        descriptor.settings_version = 2;
        descriptor
    }

    fn on_start(&mut self, ctx: &ExtensionContext) -> Result<(), String> {
        let storage = ctx.sdk().storage().data().clone();
        for platform in Platform::ALL {
            let name = format!("{}.json", platform.command());
            self.sources[platform as usize].snapshot = storage
                .read_json(&name)
                .map_err(|error| error.to_string())?;
        }
        self.storage = Some(storage);
        self.last_poll = None;
        Ok(())
    }

    fn on_stop(&mut self, _ctx: &ExtensionContext) -> Result<(), String> {
        self.refresh = None;
        self.storage = None;
        self.tasks = None;
        Ok(())
    }

    fn on_contribution_start(
        &mut self,
        ctx: &ExtensionContext,
        id: &ExtensionId,
    ) -> Result<(), String> {
        if id.as_str() == SERVICE_ID {
            self.tasks = Some(ctx.sdk().tasks());
            self.last_poll = None;
        }
        Ok(())
    }

    fn on_contribution_stop(
        &mut self,
        _: &ExtensionContext,
        id: &ExtensionId,
    ) -> Result<(), String> {
        if id.as_str() == SERVICE_ID {
            self.refresh = None;
            self.tasks = None;
        }
        Ok(())
    }

    fn on_contribution_state(
        &mut self,
        _: &ExtensionContext,
        active: &std::collections::BTreeMap<ExtensionId, Settings>,
    ) {
        self.change_notifications = active.contains_key(&ExtensionId::builtin(NOTIFICATION_ID));
        self.pickup_notifications = active.contains_key(&ExtensionId::builtin(PICKUP_ID));
    }

    fn on_contribution_update(
        &mut self,
        _: &ExtensionContext,
        id: &ExtensionId,
        now: Instant,
    ) -> ExtensionOutput {
        if id.as_str() != SERVICE_ID {
            return ExtensionOutput::default();
        }
        let mut output = ExtensionOutput::default();
        if self.storage.is_some()
            && self.refresh.is_none()
            && self
                .last_poll
                .is_none_or(|last| now.saturating_duration_since(last) >= self.poll_interval)
        {
            self.begin_refresh(now);
            output = invalidated();
        }
        while let Some(refresh) = &self.refresh {
            match refresh.results.try_recv() {
                Ok((platform, result)) => {
                    if output.invalidated.is_empty() {
                        output = invalidated();
                    }
                    self.receive(platform, result, &mut output.notifications);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.refresh = None;
                    if output.invalidated.is_empty() {
                        output = invalidated();
                    }
                    break;
                }
            }
        }
        output
    }

    fn on_settings_changed(
        &mut self,
        _ctx: &ExtensionContext,
        id: &ExtensionId,
        settings: &Settings,
        _policy: ReloadPolicy,
    ) -> ExtensionOutput {
        if id.as_str() == WIDGET_ID || id.as_str() == "builtin.kuaidi" {
            if let Some(SettingValue::Integer(minutes)) = settings.get(REFRESH_MINUTES_KEY) {
                self.poll_interval = Duration::from_secs(*minutes as u64 * 60);
            }
        }
        ExtensionOutput::default()
    }

    fn on_action(&mut self, action: Action, now: Instant) -> ExtensionOutput {
        if action != Action::Advance || self.storage.is_none() || self.refresh.is_some() {
            return ExtensionOutput::default();
        }
        self.begin_refresh(now);
        invalidated()
    }

    fn widget_view(&self, widget_id: &ExtensionId) -> Option<WidgetView> {
        (widget_id.as_str() == WIDGET_ID)
            .then(|| widget::build(&self.sources, self.refresh.is_some()))
    }

    fn doctor(&self) -> Vec<peninsula_contracts::DiagnosticCheck> {
        use peninsula_contracts::{DiagnosticCheck as Check, DiagnosticStatus as Status};
        let errors: Vec<_> = self
            .sources
            .iter()
            .filter_map(|source| source.error)
            .collect();
        let all_ready = self.sources.iter().all(|source| source.snapshot.is_some());
        let mut checks = Vec::new();
        for (id, title, issue, detail, fix) in [
            (
                "opencli-command",
                "OpenCLI 命令",
                SyncError::OpenCli,
                "无法启动 OpenCLI。",
                "安装 OpenCLI，并确认它位于 Peninsula 可访问的 PATH 中。",
            ),
            (
                "kuaidi-plugin",
                "快递插件",
                SyncError::Plugin,
                "OpenCLI 未找到快递查询插件。",
                "安装 OpenCLI 快递插件后重新启用扩展。",
            ),
            (
                "browser-bridge",
                "浏览器连接",
                SyncError::Browser,
                "没有连接到 Chrome Browser Bridge。",
                "打开 Chrome 并连接 OpenCLI Browser Bridge。",
            ),
            (
                "account-login",
                "电商账号登录",
                SyncError::Login,
                "淘宝或京东需要重新登录。",
                "在 Chrome 中登录对应账号，再刷新快递列表。",
            ),
            (
                "query-result",
                "查询结果",
                SyncError::Query,
                "OpenCLI 查询未能返回可用数据。",
                "检查浏览器登录状态、插件版本和网络后重试。",
            ),
        ] {
            if errors.contains(&issue) {
                checks.push(Check::new(id, title, Status::Failed, detail, Some(fix)));
            } else if all_ready {
                checks.push(Check::passed(id, title, "淘宝和京东最近一次查询均已完成。"));
            } else if self.last_poll.is_some() {
                checks.push(Check::new(
                    id,
                    title,
                    Status::Warning,
                    "最近一次检查未能覆盖所有来源。",
                    Some(fix),
                ));
            } else {
                checks.push(Check::unknown(id, title, "等待首次快递查询完成。"));
            }
        }
        checks
    }
}

#[cfg(test)]
mod tests;
