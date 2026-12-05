mod runtime;

use super::timer::{Phase, Pomodoro};
use peninsula_contracts::view::*;
use peninsula_contracts::{
    Action, CapsuleView, CapsuleVisibility, ContributionDescriptor, ContributionKind, Event,
    ExtensionId, ExtensionOutput, Notification, NotificationAction, NotificationAlertView,
    NotificationCenterItemView, NotificationPriority, ReloadPolicy, ScheduledTask, SettingSchema,
    SettingValue, Settings, ViewNode, WidgetView,
};
use peninsula_extension::{NotificationPresentationProvider, RuntimeExtension};
use std::time::{Instant, SystemTime};

pub const WIDGET_ID: &str = "builtin.pomodoro/timer";
pub const CAPSULE_ID: &str = "builtin.pomodoro/status";
pub const NOTIFICATION_ID: &str = "builtin.pomodoro/notifications";
const SERVICE_ID: &str = "builtin.pomodoro/service.timer";
const TIMER_TASK: &str = "builtin.pomodoro/timer";

pub fn descriptors() -> Vec<ContributionDescriptor> {
    vec![
        ContributionDescriptor::builtin(
            CAPSULE_ID,
            ContributionKind::Capsule,
            "番茄钟进度",
            "timer",
            true,
            7,
        )
        .with_dependency(ExtensionId::builtin(SERVICE_ID))
        .with_size_hint(88.0, 28.0),
        ContributionDescriptor::builtin(
            WIDGET_ID,
            ContributionKind::Widget,
            "番茄钟",
            "timer",
            true,
            2,
        )
        .with_dependency(ExtensionId::builtin(SERVICE_ID))
        .with_size_hint(300.0, 126.0)
        .with_capabilities(vec![
            peninsula_contracts::Capability::View,
            peninsula_contracts::Capability::Action,
            peninsula_contracts::Capability::Schedule,
            peninsula_contracts::Capability::Event,
        ]),
        ContributionDescriptor::builtin(
            NOTIFICATION_ID,
            ContributionKind::Notification,
            "番茄钟提醒",
            "timer",
            true,
            1,
        )
        .with_capabilities(vec![
            peninsula_contracts::Capability::Event,
            peninsula_contracts::Capability::Action,
        ])
        .with_dependency(ExtensionId::builtin(SERVICE_ID)),
        ContributionDescriptor::builtin(
            SERVICE_ID,
            ContributionKind::BackgroundService,
            "计时服务",
            "timer",
            true,
            0,
        ),
    ]
}

pub struct PomodoroExtension {
    timer: Pomodoro,
    completion_sequence: u64,
    restored: bool,
    auto_start: bool,
    alerts_enabled: bool,
    timer_context: Option<peninsula_sdk::ExtensionContext>,
}

impl Default for PomodoroExtension {
    fn default() -> Self {
        Self {
            timer: Pomodoro::default(),
            completion_sequence: 0,
            restored: false,
            auto_start: true,
            alerts_enabled: true,
            timer_context: None,
        }
    }
}
impl PomodoroExtension {
    fn phase_color(&self) -> ColorSpec {
        if self.timer.phase == Phase::Focus {
            ColorSpec::Violet
        } else {
            ColorSpec::Success
        }
    }

    fn action_output(&self, old_deadline: Option<Instant>) -> ExtensionOutput {
        let deadline = self.timer.deadline();
        let mut output = ExtensionOutput {
            invalidated: vec![ExtensionId::builtin(WIDGET_ID)],
            ..ExtensionOutput::default()
        };
        if old_deadline.is_some() && old_deadline != deadline {
            if let Some(context) = &self.timer_context {
                context.cancel_task(TIMER_TASK);
            } else {
                output.cancel_tasks.push(TIMER_TASK.into());
            }
        }
        if let Some(deadline) = deadline.filter(|deadline| Some(*deadline) != old_deadline) {
            if let Some(context) = &self.timer_context {
                context.schedule_at(TIMER_TASK, deadline);
            } else {
                output.schedule.push(ScheduledTask {
                    task_id: TIMER_TASK.into(),
                    deadline,
                });
            }
        }
        output
    }

    fn completion_notification(&mut self, completed_phase: Phase) -> Notification {
        self.completion_sequence += 1;
        let (title, body) = match completed_phase {
            Phase::Focus => ("专注完成", "专注时段已结束，可以休息一下。"),
            Phase::Break => ("休息结束", "休息时段已结束，可以开始下一轮专注。"),
        };
        Notification {
            source_id: ExtensionId::builtin(NOTIFICATION_ID),
            id: format!(
                "pomodoro-{}-{}",
                SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos(),
                self.completion_sequence
            ),
            title: title.into(),
            body: body.into(),
            icon: Some("timer".into()),
            priority: NotificationPriority::Normal,
            actions: Vec::new(),
            created_at: SystemTime::now(),
        }
    }
}

impl NotificationPresentationProvider for PomodoroExtension {
    fn alert_view(&self, notification: &Notification) -> NotificationAlertView {
        NotificationAlertView {
            title: notification.title.clone(),
            body: notification.body.clone(),
            icon: Some("timer".into()),
            actions: notification.actions.clone(),
        }
    }

    fn center_item_view(&self, notification: &Notification) -> NotificationCenterItemView {
        NotificationCenterItemView {
            title: notification.title.clone(),
            body: notification.body.clone(),
            icon: Some("timer".into()),
        }
    }

    fn on_notification_action(
        &mut self,
        _notification: &Notification,
        _action: &NotificationAction,
    ) -> Result<(), String> {
        Ok(())
    }

    fn handles_notification(&self, source_id: &ExtensionId) -> bool {
        source_id.as_str() == NOTIFICATION_ID
    }
}

fn format_time(seconds: f32) -> String {
    let total = seconds.max(0.0).ceil() as u32;
    format!("{:02}:{:02}", total / 60, total % 60)
}

#[cfg(test)]
mod capsule_tests;

#[cfg(test)]
mod lifecycle_tests;
