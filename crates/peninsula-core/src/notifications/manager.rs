use super::{policy::NotificationPolicy, store::NotificationStore};
use peninsula_contracts::{Notification, NotificationAction, NotificationKey, NotificationStatus};
use std::collections::VecDeque;
use std::time::Instant;

#[derive(Clone, Debug, Default)]
pub struct NotificationPresentationState {
    current: Option<(NotificationKey, Instant)>,
}

impl NotificationPresentationState {
    pub fn current_key(&self) -> Option<&NotificationKey> {
        self.current.as_ref().map(|(key, _)| key)
    }

    pub fn is_showing(&self) -> bool {
        self.current.is_some()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecordedNotificationAction {
    pub key: NotificationKey,
    pub action: NotificationAction,
}

#[derive(Clone, Debug, Default)]
pub struct NotificationManager {
    store: NotificationStore,
    alert_queue: VecDeque<NotificationKey>,
    presentation: NotificationPresentationState,
    policy: NotificationPolicy,
    action_log: Vec<RecordedNotificationAction>,
    revision: u64,
}

impl NotificationManager {
    pub fn open(path: std::path::PathBuf) -> Self {
        // Restored notifications remain in the center, avoiding a popup storm at launch.
        Self {
            store: NotificationStore::open(path),
            ..Default::default()
        }
    }
    pub fn next_deadline(&self) -> Option<Instant> {
        self.presentation
            .current
            .as_ref()
            .map(|(_, shown)| *shown + self.policy.alert_timeout)
    }
    pub fn publish(&mut self, notification: Notification) -> bool {
        match self.try_publish(notification) {
            Ok(accepted) => accepted,
            Err(error) => {
                eprintln!("Unable to accept notification: {error}");
                false
            }
        }
    }
    pub fn publish_if_enabled(
        &mut self,
        notification: Notification,
        enabled: impl FnOnce(&peninsula_contracts::ExtensionId) -> bool,
    ) -> bool {
        enabled(&notification.source_id) && self.publish(notification)
    }

    pub fn retain_alert_sources(
        &mut self,
        enabled: impl Fn(&peninsula_contracts::ExtensionId) -> bool,
    ) {
        self.alert_queue
            .retain(|key| enabled(&key.source_extension_id));
        if self
            .presentation
            .current_key()
            .is_some_and(|key| !enabled(&key.source_extension_id))
        {
            self.presentation.current = None;
        }
    }

    pub fn try_publish(&mut self, notification: Notification) -> Result<bool, String> {
        let key = notification.key();
        if !self.store.try_insert(notification)? {
            return Ok(false);
        }
        self.revision = self.revision.wrapping_add(1);
        self.alert_queue.push_back(key);
        Ok(true)
    }

    pub fn datasource_alert_history(&self) -> std::collections::BTreeSet<NotificationKey> {
        self.store.datasource_alert_history()
    }

    pub fn update(&mut self, now: Instant, may_show: bool, quiet: bool) -> bool {
        if self
            .presentation
            .current
            .as_ref()
            .is_some_and(|(_, shown_at)| {
                now.saturating_duration_since(*shown_at) >= self.policy.alert_timeout
            })
        {
            self.presentation.current = None;
        }
        if quiet {
            self.suppress_alert();
            return false;
        }
        if !may_show || self.presentation.is_showing() {
            return false;
        }
        while let Some(key) = self.alert_queue.pop_front() {
            let Some(record) = self.store.get(&key) else {
                continue;
            };
            if record.status != NotificationStatus::Pending {
                continue;
            }
            self.presentation.current = Some((key, now));
            return true;
        }
        false
    }

    pub fn current(&self) -> Option<&Notification> {
        let key = self.presentation.current_key()?;
        self.store
            .get(key)
            .filter(|record| record.status == NotificationStatus::Pending)
            .map(|record| &record.notification)
    }

    pub fn pending(&self) -> impl Iterator<Item = &Notification> {
        self.store.pending()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn pending_count(&self) -> usize {
        self.store.pending_count()
    }

    #[allow(dead_code)] // Exposes the unified Pending/Acknowledged state to host policy.
    pub fn status(&self, key: &NotificationKey) -> Option<NotificationStatus> {
        self.store.get(key).map(|record| record.status)
    }

    pub fn policy(&self) -> NotificationPolicy {
        self.policy
    }

    pub fn dismiss_alert(&mut self) {
        self.presentation.current = None;
    }

    pub fn show_again(&mut self, key: &NotificationKey, now: Instant) -> bool {
        let Some(record) = self.store.get(key) else {
            return false;
        };
        if record.status != NotificationStatus::Pending {
            return false;
        }
        self.alert_queue.retain(|queued| queued != key);
        self.presentation.current = Some((key.clone(), now));
        true
    }

    pub fn acknowledge(&mut self, key: &NotificationKey) -> bool {
        let changed = self.store.acknowledge(key);
        if changed {
            self.revision = self.revision.wrapping_add(1);
            self.alert_queue.retain(|queued| queued != key);
            if self.presentation.current_key() == Some(key) {
                self.presentation.current = None;
            }
        }
        changed
    }

    pub fn acknowledge_all(&mut self) -> usize {
        self.alert_queue.clear();
        self.presentation.current = None;
        let changed = self.store.acknowledge_all();
        if changed > 0 {
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }

    pub fn record_action(&mut self, key: NotificationKey, action: NotificationAction) {
        self.action_log
            .push(RecordedNotificationAction { key, action });
    }

    #[allow(dead_code)] // Keeps an auditable record of extension alert operations.
    pub fn action_log(&self) -> &[RecordedNotificationAction] {
        &self.action_log
    }

    pub fn keep_alert_visible(&mut self, now: Instant) {
        if let Some((_, shown_at)) = &mut self.presentation.current {
            *shown_at = now;
        }
    }

    /// Quiet mode postpones the visible alert without changing notification
    /// status, so it can be presented after quiet mode ends.
    pub fn suppress_alert(&mut self) {
        if let Some((key, _)) = self.presentation.current.take() {
            if self
                .store
                .get(&key)
                .is_some_and(|record| record.status == NotificationStatus::Pending)
                && !self.alert_queue.contains(&key)
            {
                self.alert_queue.push_front(key);
            }
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod persistence_tests;
