use peninsula_contracts::{
    ExtensionId, Notification, NotificationAction, NotificationAlertView,
    NotificationCenterItemView, NotificationPresentation,
};

/// Notification extensions supply data for both surfaces. The App owns the
/// egui layout and never invokes extension business code while painting.
pub trait NotificationPresentationProvider {
    fn alert_view(&self, notification: &Notification) -> NotificationAlertView {
        NotificationPresentation::from_notification(notification).alert
    }
    fn center_item_view(&self, notification: &Notification) -> NotificationCenterItemView {
        NotificationPresentation::from_notification(notification).center_item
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
