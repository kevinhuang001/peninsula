mod storage;

use super::{
    quiet_hours::{QuietHours, QuietPeriod, MAX_QUIET_PERIODS},
    theme::{parse_accent_color, DEFAULT_ACCENT_COLOR},
};
use crate::app::runtime::registry;
use peninsula_contracts::{
    ContributionKind, DiagnosticCheck, ExtensionDescriptor, ExtensionId, Settings,
};
use peninsula_ui::theme::typography::TextScale;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::PathBuf,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CapsuleItemPreference {
    pub id: ExtensionId,
    pub enabled: bool,
    pub order: u32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ExtensionPage {
    pub descriptor: ExtensionDescriptor,
    pub values: Settings,
    pub enabled: bool,
    pub running: bool,
    pub status: String,
    pub doctor: Vec<DiagnosticCheck>,
}
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::app) enum SettingsEdit {
    ExtensionValues(ExtensionId),
    ExtensionEnabled(ExtensionId),
    ContributionEnabled(ExtensionId),
    ContributionValues(ExtensionId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppPreferences {
    pub capsule_items: Vec<CapsuleItemPreference>,
    pub mascot_enabled: bool,
    pub mascot_motion: String,
    pub quiet_hours: QuietHours,
    pub accent_color: [u8; 3],
    pub text_scale: TextScale,
    pub capsule_text_size: f32,
    pub capsule_text_color: Option<[u8; 3]>,
    pub widget_order: Vec<ExtensionId>,
    contribution_enabled: BTreeMap<ExtensionId, bool>,
    pub contribution_values: BTreeMap<ExtensionId, Settings>,
    pub pages: Vec<ExtensionPage>,
    pub(in crate::app) edits: BTreeSet<SettingsEdit>,
}
impl Default for AppPreferences {
    fn default() -> Self {
        let registry = registry();
        Self {
            capsule_items: registry
                .by_kind(ContributionKind::Capsule)
                .into_iter()
                .map(|d| CapsuleItemPreference {
                    id: d.id.clone(),
                    enabled: d.default_enabled,
                    order: d.default_order,
                })
                .collect(),
            mascot_enabled: true,
            mascot_motion: "Full".into(),
            quiet_hours: QuietHours::default(),
            accent_color: DEFAULT_ACCENT_COLOR,
            text_scale: TextScale::default(),
            capsule_text_size: peninsula_ui::theme::typography::Typography::CAPSULE_DEFAULT,
            capsule_text_color: None,
            widget_order: registry
                .by_kind(ContributionKind::Widget)
                .into_iter()
                .map(|d| d.id.clone())
                .collect(),
            contribution_enabled: BTreeMap::new(),
            contribution_values: BTreeMap::new(),
            edits: BTreeSet::new(),
            pages: registry
                .extensions()
                .iter()
                .map(|d| ExtensionPage {
                    descriptor: d.clone(),
                    values: peninsula_contracts::settings_defaults(&d.settings),
                    enabled: d.default_enabled,
                    running: false,
                    status: "已注册".into(),
                    doctor: vec![],
                })
                .collect(),
        }
    }
}
impl AppPreferences {
    pub fn refresh_status(
        &mut self,
        host: &peninsula_core::extensions::ExtensionManager,
        id: &ExtensionId,
    ) {
        if let Some(page) = self.pages.iter_mut().find(|page| &page.descriptor.id == id) {
            page.running = host.running(id);
            page.status = host.status(id);
            page.doctor = host.doctor(id);
        }
    }

    pub fn read_extension_settings(&mut self, host: &peninsula_core::extensions::ExtensionManager) {
        for page in &mut self.pages {
            Self::refresh_page(page, host);
        }
    }

    pub(in crate::app) fn refresh_extension_settings(
        &mut self,
        host: &peninsula_core::extensions::ExtensionManager,
        id: &ExtensionId,
    ) {
        if let Some(page) = self.pages.iter_mut().find(|page| &page.descriptor.id == id) {
            Self::refresh_page(page, host);
        }
    }

    fn refresh_page(page: &mut ExtensionPage, host: &peninsula_core::extensions::ExtensionManager) {
        let id = &page.descriptor.id;
        page.values = host
            .configured_settings(id)
            .cloned()
            .unwrap_or_else(|| peninsula_contracts::settings_defaults(&page.descriptor.settings));
        page.running = host.running(id);
        page.enabled = host.desired_enabled(id);
        page.status = host.status(id);
        page.doctor = host.doctor(id);
    }

    pub fn is_enabled(&self, id: &ExtensionId) -> bool {
        self.capsule_items
            .iter()
            .find(|item| &item.id == id)
            .is_some_and(|item| item.enabled)
    }

    pub fn contribution_preferences(&self) -> BTreeMap<ExtensionId, bool> {
        let mut enabled = self.contribution_enabled.clone();
        enabled.extend(
            self.capsule_items
                .iter()
                .map(|item| (item.id.clone(), item.enabled)),
        );
        enabled
    }

    pub(in crate::app) fn enabled_override(&self, id: &ExtensionId) -> Option<bool> {
        self.capsule_items
            .iter()
            .find(|item| &item.id == id)
            .map(|item| item.enabled)
            .or_else(|| self.contribution_enabled.get(id).copied())
    }

    pub fn contribution_enabled(
        &self,
        descriptor: &peninsula_contracts::ContributionDescriptor,
    ) -> bool {
        self.contribution_enabled
            .get(&descriptor.id)
            .copied()
            .unwrap_or(descriptor.default_enabled)
    }

    pub fn set_contribution_enabled(&mut self, id: ExtensionId, enabled: bool) {
        self.contribution_enabled.insert(id.clone(), enabled);
        self.edits.insert(SettingsEdit::ContributionEnabled(id));
    }

    pub fn read_contribution_settings(
        &mut self,
        host: &peninsula_core::extensions::ExtensionManager,
    ) {
        self.contribution_values = host
            .registry()
            .extensions()
            .iter()
            .flat_map(|entry| &entry.contributions)
            .filter(|entry| !entry.settings.is_empty())
            .map(|entry| {
                // Dynamic contributions may be visible before their first
                // settings record was written. Seed the edit form from schema,
                // then let the host persist it on the first change.
                let values = host
                    .configured_contribution_settings(&entry.id)
                    .cloned()
                    .unwrap_or_else(|| peninsula_contracts::settings_defaults(&entry.settings));
                (entry.id.clone(), values)
            })
            .collect();
    }

    pub fn sync_contributions(
        &mut self,
        registry: &peninsula_core::extensions::registry::ExtensionRegistry,
    ) -> bool {
        let old_counts = (
            self.capsule_items.len(),
            self.widget_order.len(),
            self.contribution_enabled.len(),
        );
        self.capsule_items.retain(|item| {
            registry
                .get(&item.id)
                .is_some_and(|c| c.kind == ContributionKind::Capsule)
        });
        self.widget_order.retain(|id| {
            registry
                .get(id)
                .is_some_and(|c| c.kind == ContributionKind::Widget)
        });
        self.contribution_enabled.retain(|id, _| {
            registry.get(id).is_some_and(|c| {
                matches!(
                    c.kind,
                    ContributionKind::Widget | ContributionKind::Notification
                )
            })
        });
        let mut changed = old_counts
            != (
                self.capsule_items.len(),
                self.widget_order.len(),
                self.contribution_enabled.len(),
            );
        let mut order = self
            .capsule_items
            .iter()
            .map(|item| item.order)
            .max()
            .map_or(0, |last| last.saturating_add(1));
        for c in registry.by_kind(ContributionKind::Capsule) {
            if !self.capsule_items.iter().any(|item| item.id == c.id) {
                self.capsule_items.push(CapsuleItemPreference {
                    id: c.id.clone(),
                    enabled: c.default_enabled,
                    order,
                });
                order = order.saturating_add(1);
                changed = true;
            }
        }
        for c in registry.by_kind(ContributionKind::Widget) {
            if !self.widget_order.contains(&c.id) {
                self.widget_order.push(c.id.clone());
                changed = true;
            }
        }
        for page in &mut self.pages {
            if let Some(descriptor) = registry.extension(&page.descriptor.id) {
                if page.descriptor.contributions != descriptor.contributions {
                    page.descriptor
                        .contributions
                        .clone_from(&descriptor.contributions);
                }
            }
        }
        if changed {
            self.normalize_order();
        }
        changed
    }

    pub fn set_capsule_item_enabled(&mut self, id: &ExtensionId, enabled: bool) -> bool {
        let Some(item) = self.capsule_items.iter_mut().find(|item| &item.id == id) else {
            return false;
        };
        if item.enabled == enabled {
            return false;
        }
        item.enabled = enabled;
        self.edits
            .insert(SettingsEdit::ContributionEnabled(id.clone()));
        true
    }

    #[cfg(test)]
    pub fn set_enabled(&mut self, id: &ExtensionId, enabled: bool) {
        if let Some(item) = self.capsule_items.iter_mut().find(|item| &item.id == id) {
            item.enabled = enabled;
        }
    }

    pub fn ordered_enabled_widgets(&self) -> Vec<ExtensionId> {
        self.widget_order
            .iter()
            .filter(|id| {
                self.pages
                    .iter()
                    .flat_map(|page| &page.descriptor.contributions)
                    .find(|entry| &entry.id == *id)
                    .is_some_and(|entry| self.contribution_enabled(entry))
            })
            .cloned()
            .collect()
    }

    pub fn move_widget(&mut self, id: &ExtensionId, offset: isize) -> bool {
        let enabled = self.ordered_enabled_widgets();
        let Some(index) = enabled.iter().position(|entry| entry == id) else {
            return false;
        };
        let next = index
            .saturating_add_signed(offset)
            .min(enabled.len().saturating_sub(1));
        if next == index {
            return false;
        }
        let left = self
            .widget_order
            .iter()
            .position(|entry| entry == id)
            .unwrap();
        let right = self
            .widget_order
            .iter()
            .position(|entry| entry == &enabled[next])
            .unwrap();
        self.widget_order.swap(left, right);
        true
    }

    pub fn ordered_capsule_items(&self) -> Vec<&CapsuleItemPreference> {
        let mut items: Vec<_> = self.capsule_items.iter().collect();
        items.sort_by_key(|item| (item.order, item.id.clone()));
        items
    }

    pub fn move_capsule_item(&mut self, id: &ExtensionId, offset: isize) -> bool {
        let ordered: Vec<_> = self
            .ordered_capsule_items()
            .into_iter()
            .filter(|item| item.enabled)
            .map(|item| item.id.clone())
            .collect();
        let Some(index) = ordered.iter().position(|candidate| candidate == id) else {
            return false;
        };
        let target = index
            .saturating_add_signed(offset)
            .min(ordered.len().saturating_sub(1));
        if target == index {
            return false;
        }
        let left = ordered[index].clone();
        let right = ordered[target].clone();
        let left_order = self
            .capsule_items
            .iter()
            .find(|item| item.id == left)
            .map(|item| item.order)
            .unwrap_or(index as u32);
        let right_order = self
            .capsule_items
            .iter()
            .find(|item| item.id == right)
            .map(|item| item.order)
            .unwrap_or(target as u32);
        if let Some(item) = self.capsule_items.iter_mut().find(|item| item.id == left) {
            item.order = right_order;
        }
        if let Some(item) = self.capsule_items.iter_mut().find(|item| item.id == right) {
            item.order = left_order;
        }
        self.normalize_order();
        true
    }

    fn normalize_order(&mut self) {
        let mut ordered: Vec<_> = self
            .capsule_items
            .iter()
            .map(|item| item.id.clone())
            .collect();
        ordered.sort_by_key(|id| {
            self.capsule_items
                .iter()
                .find(|item| &item.id == id)
                .map(|item| (item.order, item.id.clone()))
        });
        for (order, id) in ordered.into_iter().enumerate() {
            if let Some(item) = self.capsule_items.iter_mut().find(|item| item.id == id) {
                item.order = order as u32;
            }
        }
    }
}

#[cfg(test)]
mod tests;
