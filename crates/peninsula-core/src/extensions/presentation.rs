use super::*;
use peninsula_contracts::view::{RefreshHint, WidgetBounds};
use peninsula_contracts::WidgetVisibility;
use peninsula_contracts::NOTIFICATION_CENTER_ID;

#[derive(Default)]
pub(super) struct PresentationCache {
    pub(super) widgets: ViewCache<ExtensionId, Option<Arc<WidgetView>>>,
    pub(super) capsules: ViewCache<usize, Vec<Arc<peninsula_contracts::CapsuleView>>>,
}

impl ExtensionManager {
    pub fn widget_ids(&self) -> Vec<ExtensionId> {
        std::iter::once(ExtensionId::builtin(NOTIFICATION_CENTER_ID))
            .chain(
                self.registry
                    .by_kind(ContributionKind::Widget)
                    .into_iter()
                    .filter(|d| {
                        self.owners.get(&d.id).is_some_and(|&owner| {
                            self.contribution_running(&d.id)
                                && self.instances[owner].runtime.widget_visibility(&d.id)
                                    == WidgetVisibility::Visible
                        })
                    })
                    .map(|d| d.id.clone()),
            )
            .collect()
    }

    pub fn widget_size(
        &self,
        id: &ExtensionId,
        view: Option<&WidgetView>,
        host_limit: [f32; 2],
        content_size: [Option<f32>; 2],
    ) -> [f32; 2] {
        let center = crate::notifications::descriptor();
        let descriptor = self
            .registry
            .get(id)
            .or_else(|| (id.as_str() == NOTIFICATION_CENTER_ID).then_some(&center));
        let preferred = descriptor.map_or([300.0, 76.0], |d| d.size_hint);
        let limits = descriptor.map_or_else(WidgetBounds::default, |d| d.widget_bounds);
        let requested = view.map_or(limits, |view| view.bounds);
        let resizable = limits.resizable || requested.resizable;
        std::array::from_fn(|i| {
            let upper = [limits.max[i], requested.max[i]]
                .into_iter()
                .flatten()
                .filter(|v| v.is_finite() && *v >= 0.0)
                .fold(host_limit[i].max(0.0), f32::min);
            let lower = [limits.min[i], requested.min[i]]
                .into_iter()
                .filter(|v| v.is_finite())
                .fold(0.0, f32::max)
                .min(upper);
            let default = preferred[i].is_finite() && preferred[i] > 0.0;
            let runtime_hint = view
                .map(|v| v.preferred_size[i])
                .filter(|v| v.is_finite() && *v > 0.0);
            let size = if let Some(content) = content_size[i] {
                content
            } else if default && !resizable {
                preferred[i]
            } else {
                runtime_hint.unwrap_or(if default {
                    preferred[i]
                } else {
                    [300.0, 76.0][i]
                })
            };
            size.clamp(lower, upper)
        })
    }

    pub fn widget_title(&self, id: &ExtensionId) -> String {
        if id.as_str() == NOTIFICATION_CENTER_ID {
            "通知中心".into()
        } else {
            self.registry
                .get(id)
                .map_or_else(|| "扩展".into(), |d| d.title.clone())
        }
    }

    pub fn widget_view(&mut self, id: &ExtensionId, now: Instant) -> Option<Arc<WidgetView>> {
        let descriptor = self
            .registry
            .get(id)
            .filter(|d| d.kind == ContributionKind::Widget)?;
        let owner = *self.owners.get(id)?;
        if !self.contribution_running(id) {
            return None;
        }
        let extension = &self.instances.get(owner)?.runtime;
        self.presentation
            .widgets
            .get_or_build(id.clone(), now, || {
                let view = extension.widget_view(id).map(|mut view| {
                    view.bounds.fit_width |= descriptor.widget_bounds.fit_width;
                    view.bounds.fit_height |= descriptor.widget_bounds.fit_height;
                    if view.bounds.overflow == peninsula_contracts::view::Overflow::Clip {
                        view.bounds.overflow = descriptor.widget_bounds.overflow;
                    }
                    Arc::new(view)
                });
                let hint = view.as_ref().map_or(descriptor.refresh_hint, |view| {
                    if view.refresh_hint == RefreshHint::OnInvalidation {
                        descriptor.refresh_hint
                    } else {
                        view.refresh_hint
                    }
                });
                (
                    view,
                    (hint == RefreshHint::EverySecond).then_some(Duration::from_secs(1)),
                )
            })
            .clone()
    }

    pub fn capsule_views(&mut self, now: Instant) -> Vec<Arc<peninsula_contracts::CapsuleView>> {
        for (index, instance) in self
            .instances
            .iter()
            .enumerate()
            .filter(|(_, instance)| instance.state == LifecycleState::Running)
        {
            self.presentation.capsules.get_or_build(index, now, || {
                (
                    instance
                        .runtime
                        .capsule_views()
                        .into_iter()
                        .filter(|view| {
                            self.owners.get(&view.id) == Some(&index)
                                && instance.active_contributions.contains_key(&view.id)
                                && self
                                    .registry
                                    .get(&view.id)
                                    .is_some_and(|entry| entry.kind == ContributionKind::Capsule)
                        })
                        .map(Arc::new)
                        .collect(),
                    instance.runtime.capsule_refresh_interval(),
                )
            });
        }
        self.instances
            .iter()
            .enumerate()
            .filter(|(_, instance)| instance.state == LifecycleState::Running)
            .flat_map(|(index, _)| self.presentation.capsules.get(&index).into_iter().flatten())
            .filter(|view| view.visibility == peninsula_contracts::CapsuleVisibility::Visible)
            .cloned()
            .collect()
    }
}
