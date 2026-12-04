use peninsula_contracts::{
    Action, CapsuleView, DiagnosticCheck, Event, ExtensionId, ExtensionOutput, Notification,
    NotificationAction, NotificationAlertView, NotificationCenterItemView, ReloadPolicy,
    SearchOption, Settings, WidgetView, WidgetVisibility,
};

pub type SettingSearchTask = Box<
    dyn FnOnce(peninsula_sdk::tasks::CancellationToken) -> Result<Vec<SearchOption>, String> + Send,
>;

/// Notification extensions supply data for both surfaces. The App owns the
/// egui layout and never invokes extension business code while painting.
pub trait NotificationPresentationProvider {
    fn alert_view(&self, notification: &Notification) -> NotificationAlertView {
        peninsula_contracts::NotificationPresentation::from_notification(notification).alert
    }
    fn center_item_view(&self, notification: &Notification) -> NotificationCenterItemView {
        peninsula_contracts::NotificationPresentation::from_notification(notification).center_item
    }
    fn on_notification_action(
        &mut self,
        _notification: &Notification,
        _action: &NotificationAction,
    ) -> Result<(), String> {
        Ok(())
    }
    fn handles_notification(&self, _source_id: &ExtensionId) -> bool {
        false
    }
}

/// In-process extension runtime used by the built-in extensions. Its surface
/// is data-only so the App can render views without knowing feature IDs.
pub trait RuntimeExtension: NotificationPresentationProvider {
    fn descriptor(&self) -> peninsula_contracts::ExtensionDescriptor;
    fn registration_descriptor(&self) -> peninsula_contracts::ExtensionDescriptor {
        let d = self.descriptor();
        let service = !matches!(
            d.execution_policy,
            peninsula_contracts::ExecutionPolicy::EventDriven
                | peninsula_contracts::ExecutionPolicy::WhenVisible
        ) || d.contributions.iter().any(|c| {
            c.capabilities
                .contains(&peninsula_contracts::Capability::Schedule)
        });
        let events = d.contributions.iter().any(|c| {
            c.capabilities
                .contains(&peninsula_contracts::Capability::Event)
                || c.capabilities
                    .contains(&peninsula_contracts::Capability::Schedule)
        });
        d.with_runtime_contributions(service, events, &self.mascot_expressions())
    }
    fn set_motion_policy(&mut self, _policy: peninsula_contracts::mascot::MotionPolicy) {}
    fn mascot_state(&self) -> std::collections::BTreeMap<String, String> {
        Default::default()
    }
    fn mascot_expressions(&self) -> Vec<peninsula_contracts::mascot::MascotExpression> {
        Vec::new()
    }
    fn on_install(&mut self, _ctx: &peninsula_sdk::ExtensionContext) -> Result<(), String> {
        Ok(())
    }
    fn on_enable(&mut self, _ctx: &peninsula_sdk::ExtensionContext) -> Result<(), String> {
        Ok(())
    }
    fn on_start(&mut self, _ctx: &peninsula_sdk::ExtensionContext) -> Result<(), String> {
        Ok(())
    }
    fn on_stop(&mut self, _ctx: &peninsula_sdk::ExtensionContext) -> Result<(), String> {
        Ok(())
    }
    fn on_disable(&mut self, _ctx: &peninsula_sdk::ExtensionContext) -> Result<(), String> {
        Ok(())
    }
    fn on_uninstall(&mut self, _ctx: &peninsula_sdk::ExtensionContext) -> Result<(), String> {
        Ok(())
    }
    fn update(&mut self, _now: std::time::Instant) -> ExtensionOutput {
        ExtensionOutput::default()
    }
    fn on_event(&mut self, _event: &Event, _now: std::time::Instant) -> ExtensionOutput {
        ExtensionOutput::default()
    }
    fn widget_view(&self, _widget_id: &ExtensionId) -> Option<WidgetView> {
        None
    }
    fn widget_visibility(&self, _widget_id: &ExtensionId) -> WidgetVisibility {
        WidgetVisibility::Visible
    }
    fn capsule_refresh_interval(&self) -> Option<std::time::Duration> {
        None
    }

    fn capsule_views(&self) -> Vec<CapsuleView> {
        Vec::new()
    }
    /// Return a complete snapshot when the supplied revision differs from the
    /// current revision. An empty snapshot unregisters the dynamic contributions.
    fn dynamic_contributions(
        &self,
        _accepted_revision: Option<u64>,
    ) -> Option<(u64, Vec<peninsula_contracts::ContributionDescriptor>)> {
        None
    }
    fn on_action(&mut self, _action: Action, _now: std::time::Instant) -> ExtensionOutput {
        ExtensionOutput::default()
    }
    /// Receives a validated snapshot. Restart-only changes take effect at the
    /// next launch; Reload lets the extension reload any owned resources.
    fn on_settings_changed(
        &mut self,
        _ctx: &peninsula_sdk::ExtensionContext,
        _id: &ExtensionId,
        _settings: &Settings,
        _policy: ReloadPolicy,
    ) -> ExtensionOutput {
        ExtensionOutput::default()
    }
    fn contribution_setup_complete(&self, _id: &ExtensionId, _settings: &Settings) -> bool {
        false
    }

    fn on_contribution_start(
        &mut self,
        _ctx: &peninsula_sdk::ExtensionContext,
        _id: &ExtensionId,
    ) -> Result<(), String> {
        Ok(())
    }
    fn on_contribution_stop(
        &mut self,
        _ctx: &peninsula_sdk::ExtensionContext,
        _id: &ExtensionId,
    ) -> Result<(), String> {
        Ok(())
    }
    fn on_contribution_update(
        &mut self,
        _ctx: &peninsula_sdk::ExtensionContext,
        _id: &ExtensionId,
        _now: std::time::Instant,
    ) -> ExtensionOutput {
        ExtensionOutput::default()
    }

    fn on_contribution_event(
        &mut self,
        _ctx: &peninsula_sdk::ExtensionContext,
        _id: &ExtensionId,
        _event: &Event,
        _now: std::time::Instant,
    ) -> ExtensionOutput {
        ExtensionOutput::default()
    }
    fn on_contribution_action(
        &mut self,
        _ctx: &peninsula_sdk::ExtensionContext,
        _id: &ExtensionId,
        action: Action,
        now: std::time::Instant,
    ) -> ExtensionOutput {
        self.on_action(action, now)
    }

    /// Receive the host's current active contributions and validated settings.
    /// Inactive or unconfigured contributions are absent from the snapshot.
    fn on_contribution_state(
        &mut self,
        _ctx: &peninsula_sdk::ExtensionContext,
        _active: &std::collections::BTreeMap<ExtensionId, Settings>,
    ) {
    }
    fn status_message(&self) -> Option<String> {
        None
    }
    /// Return cached checks only; probes and network calls belong on extension
    /// tasks and should update this snapshot when they finish.
    fn doctor(&self) -> Vec<DiagnosticCheck> {
        vec![DiagnosticCheck::passed(
            "extension-loaded",
            "扩展状态",
            "扩展已加载，暂无额外依赖检查。",
        )]
    }
    /// Construct a detached search task for the provider declared in a setting
    /// schema. The host runs it away from the UI thread.
    fn setting_search(&self, _provider: &str, _query: &str) -> Option<SettingSearchTask> {
        None
    }
    fn on_notifications_committed(&mut self, _notifications: &[peninsula_contracts::Notification]) {
    }
}
