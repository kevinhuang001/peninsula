use super::*;
use peninsula_contracts::NOTIFICATION_CENTER_ID;
use peninsula_contracts::{
    Capability, ContributionDescriptor as C, ExecutionPolicy, ExtensionDescriptor as D,
    ScheduledTask, SettingSchema, SettingValue,
};
use std::sync::{Arc, Mutex};
#[derive(Default)]
struct Observations {
    starts: usize,
    stops: usize,
    updates: usize,
    events: usize,
    configured: Settings,
}
struct Probe {
    observations: Arc<Mutex<Observations>>,
    fail: bool,
}
impl peninsula_extension::NotificationPresentationProvider for Probe {}
impl RuntimeExtension for Probe {
    fn descriptor(&self) -> D {
        let mut d = D::builtin(
            "test.module",
            "Probe",
            "",
            vec![
                C::builtin(
                    "test.module/widget",
                    ContributionKind::Widget,
                    "Page",
                    "",
                    true,
                    1,
                ),
                C::builtin(
                    "test.module/capsule.a",
                    ContributionKind::Capsule,
                    "A",
                    "",
                    true,
                    0,
                ),
                C::builtin(
                    "test.module/capsule.b",
                    ContributionKind::Capsule,
                    "B",
                    "",
                    true,
                    1,
                ),
            ],
        );
        d.contributions[0].capabilities.push(Capability::Event);
        d.settings = vec![
            SettingSchema::new("minutes", SettingValue::Integer(25), "Minutes").range(1.0, 180.0),
        ];
        d.execution_policy = ExecutionPolicy::Interval(Duration::from_secs(1));
        d
    }
    fn on_start(&mut self, ctx: &ExtensionContext) -> Result<(), String> {
        self.observations.lock().unwrap().starts += 1;
        ctx.schedule_at("from-context", Instant::now() + Duration::from_secs(30));
        if self.fail {
            Err("startup failed".into())
        } else {
            Ok(())
        }
    }
    fn on_stop(&mut self, _: &ExtensionContext) -> Result<(), String> {
        self.observations.lock().unwrap().stops += 1;
        Ok(())
    }
    fn update(&mut self, _: Instant) -> ExtensionOutput {
        self.observations.lock().unwrap().updates += 1;
        Default::default()
    }
    fn on_event(&mut self, _: &peninsula_contracts::Event, _: Instant) -> ExtensionOutput {
        self.observations.lock().unwrap().events += 1;
        Default::default()
    }
    fn capsule_views(&self) -> Vec<peninsula_contracts::CapsuleView> {
        ["test.module/capsule.a", "test.module/capsule.b"]
            .map(|id| peninsula_contracts::CapsuleView {
                id: ExtensionId::builtin(id),
                source_extension_id: ExtensionId::builtin("test.module"),
                content: peninsula_contracts::ViewNode::text("", Default::default()),
                visibility: Default::default(),
                min_width: 10.0,
                preferred_width: 10.0,
                fit_width: false,
                priority: 0,
                tooltip: None,
            })
            .into()
    }
    fn on_action(&mut self, _: Action, now: Instant) -> ExtensionOutput {
        ExtensionOutput {
            schedule: vec![ScheduledTask {
                task_id: "deadline".into(),
                deadline: now + Duration::from_secs(1),
            }],
            ..Default::default()
        }
    }
    fn on_settings_changed(
        &mut self,
        _: &ExtensionContext,
        _: &ExtensionId,
        values: &Settings,
        _: ReloadPolicy,
    ) -> ExtensionOutput {
        self.observations.lock().unwrap().configured = values.clone();
        Default::default()
    }
}
fn host(root: &std::path::Path, probe: Probe) -> ExtensionManager {
    ExtensionManager::with_context(
        vec![Box::new(probe)],
        HostContext::new(root.into(), root.join("config")),
        Some(root.join("lifecycle.tsv")),
    )
}
struct DynamicProbe;
impl peninsula_extension::NotificationPresentationProvider for DynamicProbe {}
impl RuntimeExtension for DynamicProbe {
    fn descriptor(&self) -> peninsula_contracts::ExtensionDescriptor {
        use peninsula_contracts::{ContributionDescriptor, ExecutionPolicy, ExtensionDescriptor};
        let service = ContributionDescriptor::builtin(
            "test.dynamic/service",
            ContributionKind::BackgroundService,
            "Service",
            "",
            true,
            0,
        )
        .with_execution_policy(ExecutionPolicy::OnEnable);
        let mut descriptor =
            ExtensionDescriptor::builtin("test.dynamic", "Dynamic", "", vec![service]);
        descriptor.default_enabled = true;
        descriptor.execution_policy = ExecutionPolicy::EventDriven;
        descriptor
    }

    fn dynamic_contributions(
        &self,
        accepted: Option<u64>,
    ) -> Option<(u64, Vec<peninsula_contracts::ContributionDescriptor>)> {
        if accepted == Some(0) {
            return None;
        }
        use peninsula_contracts::{ContributionDescriptor, SettingSchema, SettingValue};
        let service = ExtensionId::builtin("test.dynamic/service");
        Some((
            0,
            vec![
                ContributionDescriptor::builtin(
                    "test.dynamic/widget",
                    ContributionKind::Widget,
                    "Widget",
                    "",
                    true,
                    0,
                )
                .with_dependency(service.clone()),
                ContributionDescriptor::builtin(
                    "test.dynamic/alerts",
                    ContributionKind::Notification,
                    "Alert",
                    "",
                    true,
                    0,
                )
                .with_dependency(service)
                .with_settings(
                    1,
                    vec![SettingSchema::new(
                        "price",
                        SettingValue::Float(1.0),
                        "Price",
                    )],
                ),
            ],
        ))
    }

    fn on_contribution_start(
        &mut self,
        ctx: &ExtensionContext,
        id: &ExtensionId,
    ) -> Result<(), String> {
        if id.as_str() == "test.dynamic/service" {
            ctx.schedule_at("service-timer", Instant::now());
        }
        Ok(())
    }

    fn on_contribution_event(
        &mut self,
        _: &ExtensionContext,
        id: &ExtensionId,
        _: &peninsula_contracts::Event,
        _: Instant,
    ) -> ExtensionOutput {
        ExtensionOutput {
            invalidated: vec![id.clone()],
            ..Default::default()
        }
    }
}

#[test]
fn shared_service_survives_one_consumer_and_old_timers_cannot_cross_generations() {
    let dir = tempfile::tempdir().unwrap();
    let context = HostContext::new(dir.path().into(), dir.path().into());
    let mut host = ExtensionManager::with_context(vec![Box::new(DynamicProbe)], context, None);
    let service = ExtensionId::builtin("test.dynamic/service");
    let widget = ExtensionId::builtin("test.dynamic/widget");
    let alerts = ExtensionId::builtin("test.dynamic/alerts");
    let previous = host.drain_context_tasks().schedule[0].task_id.clone();
    host.set_contribution_preference(&widget, Some(false));
    assert!(!host.contribution_running(&widget));
    assert!(host.contribution_running(&service));
    assert!(host
        .on_action(&widget, Action::Toggle, Instant::now())
        .is_err());
    host.set_contribution_preference(&alerts, Some(false));
    assert!(!host.contribution_running(&service));
    assert!(host
        .update(Instant::now())
        .iter()
        .any(|output| output.cancel_tasks.contains(&previous)));
    host.set_contribution_preference(&widget, None);
    host.set_contribution_preference(&alerts, None);
    let fresh = host.drain_context_tasks().schedule[0].task_id.clone();
    assert_ne!(previous, fresh);
    assert!(host
        .on_event(
            &peninsula_contracts::Event::Custom(previous),
            Instant::now()
        )
        .is_empty());
    let outputs = host.on_event(&peninsula_contracts::Event::Custom(fresh), Instant::now());
    assert_eq!(outputs[0].invalidated, vec![service]);
}

#[test]
fn stopped_catalog_survives_restart_and_unregistering_drops_configuration() {
    let dir = tempfile::tempdir().unwrap();
    let context = || HostContext::new(dir.path().into(), dir.path().into());
    let lifecycle = || Some(dir.path().join("lifecycle.tsv"));
    let owner = ExtensionId::builtin("test.dynamic");
    let alert = ExtensionId::builtin("test.dynamic/alerts");
    {
        let mut host =
            ExtensionManager::with_context(vec![Box::new(DynamicProbe)], context(), lifecycle());
        host.update_contribution_settings(
            &alert,
            [("price".into(), SettingValue::Float(5.0))].into(),
        )
        .unwrap();
        host.set_enabled(&owner, false).unwrap();
    }
    let mut host =
        ExtensionManager::with_context(vec![Box::new(DynamicProbe)], context(), lifecycle());
    assert!(!host.running(&owner));
    assert!(host.registry().get(&alert).is_some());
    assert_eq!(
        host.configured_contribution_settings(&alert).unwrap()["price"],
        SettingValue::Float(5.0)
    );
    host.sync_external_contributions(&owner, vec![]).unwrap();
    assert!(host.registry().get(&alert).is_none());
    assert!(host.configured_contribution_settings(&alert).is_none());
}

#[test]
fn unreadable_catalog_is_preserved_without_blocking_live_discovery() {
    let dir = tempfile::tempdir().unwrap();
    let catalog = dir.path().join("contribution-catalog.json");
    let data = b"{invalid";
    std::fs::write(&catalog, data).unwrap();
    let host = ExtensionManager::with_context(
        vec![Box::new(DynamicProbe)],
        HostContext::new(dir.path().into(), dir.path().into()),
        Some(dir.path().join("lifecycle.tsv")),
    );

    let alert = ExtensionId::builtin("test.dynamic/alerts");
    assert!(host.registry().get(&alert).is_some());
    assert_eq!(std::fs::read(&catalog).unwrap(), data);
}

#[test]
fn stop_is_idempotent_and_removes_all_contributions_subscriptions_and_tasks() {
    let dir = tempfile::tempdir().unwrap();
    let log = Arc::new(Mutex::new(Observations::default()));
    let mut h = host(
        dir.path(),
        Probe {
            observations: log.clone(),
            fail: false,
        },
    );
    let id = ExtensionId::builtin("test.module");
    let now = Instant::now();
    assert_eq!(h.capsule_views(now).len(), 2);
    assert_eq!(h.widget_ids().len(), 2);
    h.set_enabled(&id, true).unwrap();
    assert_eq!(log.lock().unwrap().starts, 1);
    assert_eq!(
        h.drain_context_tasks().schedule[0].task_id,
        "test.module::1::from-context"
    );
    let output = h.on_action(&id, Action::Toggle, now).unwrap();
    assert_eq!(output.schedule[0].task_id, "test.module::1::deadline");
    h.update(now);
    h.update(now + Duration::from_millis(10));
    assert_eq!(log.lock().unwrap().updates, 1);
    h.set_enabled(&id, false).unwrap();
    h.set_enabled(&id, false).unwrap();
    assert_eq!(log.lock().unwrap().stops, 1);
    let outputs = h.update(now + Duration::from_secs(2));
    let cancelled: Vec<_> = outputs.into_iter().flat_map(|o| o.cancel_tasks).collect();
    assert!(
        cancelled.contains(&"test.module::1::deadline".into())
            && cancelled.contains(&"test.module::1::from-context".into())
    );
    assert_eq!(
        h.widget_ids(),
        [ExtensionId::builtin(NOTIFICATION_CENTER_ID)]
    );
    assert!(h.capsule_views(now).is_empty());
    assert!(h
        .on_event(
            &peninsula_contracts::Event::Custom("test.module::1::deadline".into()),
            now
        )
        .is_empty());
    assert_eq!(log.lock().unwrap().events, 0);
    h.update_settings(&id, [("minutes".into(), SettingValue::Integer(42))].into())
        .unwrap();
    assert_ne!(
        log.lock().unwrap().configured["minutes"],
        SettingValue::Integer(42)
    );
    h.set_enabled(&id, true).unwrap();
    assert_eq!(
        log.lock().unwrap().configured["minutes"],
        SettingValue::Integer(42)
    );
    assert_eq!(h.capsule_views(now).len(), 2);
    let fresh = h
        .on_action(&id, Action::Toggle, now)
        .unwrap()
        .schedule
        .remove(0)
        .task_id;
    assert!(h
        .on_event(
            &peninsula_contracts::Event::Custom("test.module::1::deadline".into()),
            now
        )
        .is_empty());
    h.on_event(&peninsula_contracts::Event::Custom(fresh), now);
    assert_eq!(log.lock().unwrap().events, 1);
}
#[test]
fn failed_start_rolls_back_and_preserves_the_desired_state() {
    let dir = tempfile::tempdir().unwrap();
    let log = Arc::new(Mutex::new(Observations::default()));
    let id = ExtensionId::builtin("test.module");
    {
        let h = host(
            dir.path(),
            Probe {
                observations: log.clone(),
                fail: true,
            },
        );
        assert_eq!(h.state(&id), Some(LifecycleState::Failed));
        assert_eq!(h.widget_ids().len(), 1);
        assert_eq!(log.lock().unwrap().stops, 1);
    }
    let mut h = host(
        dir.path(),
        Probe {
            observations: log.clone(),
            fail: false,
        },
    );
    assert!(h.running(&id));
    assert!(h.desired_enabled(&id));
    assert_eq!(log.lock().unwrap().starts, 2);
    h.set_enabled(&id, false).unwrap();
    assert!(!h.desired_enabled(&id));
}
