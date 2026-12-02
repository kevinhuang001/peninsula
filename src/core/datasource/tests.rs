use super::alerts::{evaluate_alert, evaluate_metric_alert, should_notify};
use super::inputs::replace_input_secret_refs;
use super::request::{extract_metric, request_needed_by_active_metric, run_request, RequestTask};
use super::*;
use super::{presentation::render_capsule_text, refresh::retry_delay};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::collections::BTreeSet;

#[test]
fn string_input_secret_reference_is_resolved_only_for_the_request() {
    let mut inputs = BTreeMap::from([
        ("token".to_owned(), Value::String("$API_KEY$".into())),
        ("label".to_owned(), Value::String("price $5".into())),
    ]);
    replace_input_secret_refs(&mut inputs, |name| {
        assert_eq!(name, "API_KEY");
        Ok(Some("private-value".into()))
    })
    .unwrap();
    assert_eq!(inputs["token"], "private-value");
    assert_eq!(inputs["label"], "price $5");
}

pub(super) fn definition() -> Definition {
    Definition::parse(include_str!(
        "../../../examples/datasources/shanghai-temperature.pds.json"
    ))
    .unwrap()
}

fn managed_source() -> ManagedSource {
    let definition = definition();
    let mut config = new_config(&definition, definition.origin().unwrap(), false);
    config
        .inputs
        .insert("alert_threshold".into(), Value::from(10));
    ManagedSource {
        definition,
        config,
        state: SavedState {
            value: Some(11.0),
            formatted: Some("11.0 °C".into()),
            ..SavedState::default()
        },
        capsule: true,
        active_alerts: false,
        alert_interval_ms: DEFAULT_MIN_ALERT_INTERVAL_MS,
        metric_switches: BTreeMap::new(),
        next_refresh: Instant::now(),
        last_request: None,
        in_flight: None,
        generation: 0,
        retry_count: 0,
        force_refresh: false,
        manual_refresh: false,
        icon_warning: None,
    }
}

fn multi_definition() -> Definition {
    Definition::parse(
        &serde_json::json!({
            "schema": "peninsula.datasource/v2",
            "id": "github-repository",
            "name": "GitHub",
            "name_template": "${input.repo}",
            "inputs": {"repo": {"type": "string", "label": "仓库", "default": "peninsula"}},
            "request": {"method": "GET", "url": "https://example.org"},
            "values": {
                "issues": {
                    "name": "Issue 数",
                    "value": {"path": "$.data.issues", "decimals": 0},
                    "alert": {
                        "mode": "change", "operator": "gt", "threshold": 0,
                        "title": "${input.repo} 新 Issue",
                        "message": "新增 ${delta} 个，之前 ${previous}，现在 ${value}"
                    }
                },
                "stars": {"name": "Star 数", "value": {"path": "$.data.stars", "decimals": 0}}
            }
        })
        .to_string(),
    )
    .unwrap()
}

#[test]
fn datasource_display_names_use_declared_template_and_input() {
    let root = tempfile::tempdir().unwrap();
    let mut manager = DataSourceManager::open(root.path());
    manager.import(multi_definition(), false).unwrap();
    assert_eq!(manager.snapshots()[0].name, "peninsula");
    manager
        .set_input("github-repository", "repo", Value::String("fiex".into()))
        .unwrap();
    assert_eq!(manager.snapshots()[0].name, "fiex");
}

#[test]
fn capsule_template_renders_formatted_value_for_each_metric() {
    assert_eq!(
        render_capsule_text(Some("Star: ${value}"), "1 个"),
        "Star: 1 个"
    );
    assert_eq!(render_capsule_text(Some("PR ${value}"), "—"), "PR —");
    assert_eq!(render_capsule_text(None, "42"), "42");

    let root = tempfile::tempdir().unwrap();
    let mut manager = DataSourceManager::open(root.path());
    let mut definition = multi_definition();
    definition.values.get_mut("stars").unwrap().capsule_text = Some("Star: ${value}".into());
    manager.import(definition, false).unwrap();
    let snap = manager.snapshots();
    let stars = snap[0]
        .metrics
        .iter()
        .find(|metric| metric.id == "stars")
        .unwrap();
    assert_eq!(stars.capsule_text, "Star: —");
}

#[test]
fn manual_refresh_works_without_any_running_capsule_or_alert() {
    let root = tempfile::tempdir().unwrap();
    let mut manager = DataSourceManager::open(root.path());
    manager.import(multi_definition(), false).unwrap();
    let source = manager.sources.get_mut("github-repository").unwrap();
    source.config.enabled = false;
    source.capsule = false;
    source.active_alerts = false;
    assert!(!source.manual_refresh);

    manager.refresh_now("github-repository").unwrap();
    let source = &manager.sources["github-repository"];
    assert!(
        !source.config.enabled,
        "manual preview must not enable background polling"
    );
    assert!(source.manual_refresh);
    assert!(manager.next_wake().is_some());

    // Completion closes the one-off scheduling state rather than
    // creating a recurring polling task for a disabled data source.
    manager
        .sources
        .get_mut("github-repository")
        .unwrap()
        .manual_refresh = false;
    assert!(manager.next_wake().is_none());
}

#[test]
fn multiple_metrics_extract_from_one_response() {
    let definition = multi_definition();
    let json = serde_json::json!({"data": {"issues": 3, "stars": 101}});
    let issues = extract_metric(&json, definition.metric_value("issues").unwrap()).unwrap();
    let stars = extract_metric(&json, definition.metric_value("stars").unwrap()).unwrap();
    assert_eq!(issues.value, 3.0);
    assert_eq!(stars.value, 101.0);
}

#[test]
fn change_alert_uses_delta_not_total_and_first_fetch_is_baseline() {
    let definition = multi_definition();
    let mut source = managed_source();
    source.config = new_config(&definition, definition.origin().unwrap(), false);
    source.definition = definition;
    source.metric_switches.insert(
        "issues".into(),
        MetricSwitch {
            capsule: true,
            alerts: true,
            alert_interval_ms: 60_000,
        },
    );
    source.state.metrics.insert(
        "issues".into(),
        MetricState {
            value: Some(30.0),
            formatted: Some("30".into()),
            ..MetricState::default()
        },
    );
    assert!(evaluate_metric_alert(&source, "issues", 10_000).is_none());
    let state = source.state.metrics.get_mut("issues").unwrap();
    state.previous = Some(30.0);
    state.value = Some(32.0);
    state.formatted = Some("32".into());
    state.pending_delta = 2.0;
    let alert = evaluate_metric_alert(&source, "issues", 10_000).unwrap();
    assert_eq!(alert.notification.body, "新增 2 个，之前 30，现在 32");
    assert_eq!(
        alert.notification.source_id,
        metric_notification_id("github-repository", "issues").unwrap()
    );
    assert!(evaluate_metric_alert(&source, "stars", 10_000).is_none());
}

#[test]
fn multi_url_requests_only_run_for_enabled_metrics() {
    let mut definition = multi_definition();
    definition.requests = BTreeMap::from([
        (
            "issues_endpoint".into(),
            schema::RequestDefinition {
                method: HttpMethod::Get,
                url: "https://api.github.com/search/issues".into(),
                headers: BTreeMap::new(),
                query: BTreeMap::new(),
                body: None,
                body_text: None,
                timeout_ms: 10_000,
            },
        ),
        (
            "star_endpoint".into(),
            schema::RequestDefinition {
                method: HttpMethod::Get,
                url: "https://api.github.com/repos/owner/repo".into(),
                headers: BTreeMap::new(),
                query: BTreeMap::new(),
                body: None,
                body_text: None,
                timeout_ms: 10_000,
            },
        ),
    ]);
    definition.request = None;
    definition.values.get_mut("issues").unwrap().request = Some("issues_endpoint".into());
    definition.values.get_mut("stars").unwrap().request = Some("star_endpoint".into());
    definition.validate().unwrap();
    let active = BTreeSet::from(["stars".to_owned()]);
    assert!(request_needed_by_active_metric(
        &definition,
        &active,
        "star_endpoint"
    ));
    assert!(!request_needed_by_active_metric(
        &definition,
        &active,
        "issues_endpoint"
    ));
    assert!(!request_needed_by_active_metric(
        &definition,
        &active,
        "unknown_endpoint"
    ));
}

#[test]
fn accepted_metric_alert_clears_pending_delta_and_persists() {
    let root = tempfile::tempdir().unwrap();
    let mut manager = DataSourceManager::open(root.path());
    manager.import(multi_definition(), false).unwrap();
    let source = manager.sources.get_mut("github-repository").unwrap();
    source.state.metrics.insert(
        "issues".into(),
        MetricState {
            value: Some(4.0),
            previous: Some(1.0),
            pending_delta: 3.0,
            ..MetricState::default()
        },
    );
    let notification_id = "metric:issues:alert-3000";
    manager
        .prepare_alert("github-repository", notification_id, 3_000)
        .unwrap();
    manager
        .alert_accepted("github-repository", notification_id, 3_000)
        .unwrap();
    drop(manager);
    let manager = DataSourceManager::open(root.path());
    let state = &manager.sources["github-repository"].state.metrics["issues"];
    assert_eq!(state.pending_delta, 0.0);
    assert_eq!(state.last_alert_ms, Some(3_000));
}

#[test]
fn text_based_svg_icons_are_rejected() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><text x="1" y="1">D</text></svg>"#;
    let icon = IconSpec {
        mime: "image/svg+xml".into(),
        base64: STANDARD.encode(svg),
    };
    let error = validate_icon_data(&icon).unwrap_err();
    assert!(error.contains("<text>"), "{error}");
}

#[test]
fn editing_an_input_requests_an_immediate_refresh() {
    let root = tempfile::tempdir().unwrap();
    let mut manager = DataSourceManager::open(root.path());
    manager.import(definition(), false).unwrap();
    manager
        .set_enabled("open-meteo-shanghai-temperature", true)
        .unwrap();
    {
        let source = manager
            .sources
            .get_mut("open-meteo-shanghai-temperature")
            .unwrap();
        source.state.retry_at_ms = Some(u64::MAX);
        source.retry_count = 3;
        source.state.last_error = Some("请填写必填参数：阈值".into());
        source.state.http_status = Some(400);
        source.next_refresh = Instant::now() + Duration::from_secs(300);
    }
    manager
        .set_input(
            "open-meteo-shanghai-temperature",
            "alert_threshold",
            Value::from(12),
        )
        .unwrap();
    let source = manager
        .sources
        .get("open-meteo-shanghai-temperature")
        .unwrap();
    assert!(source.force_refresh);
    assert!(source.state.retry_at_ms.is_none());
    assert_eq!(source.retry_count, 0);
    assert!(source.next_refresh <= Instant::now() + Duration::from_millis(350));
    assert!(
        source.state.last_error.is_none(),
        "成功保存后必须清除旧警告"
    );
    assert!(source.state.http_status.is_none());

    manager
        .set_enabled("open-meteo-shanghai-temperature", false)
        .unwrap();
    manager
        .set_input(
            "open-meteo-shanghai-temperature",
            "alert_threshold",
            Value::from(13),
        )
        .unwrap();
    assert!(
        !manager
            .sources
            .get("open-meteo-shanghai-temperature")
            .unwrap()
            .force_refresh
    );
}

#[test]
fn manual_refresh_clears_backoff_and_cancels_the_current_request() {
    let root = tempfile::tempdir().unwrap();
    let mut manager = DataSourceManager::open(root.path());
    manager.import(definition(), false).unwrap();
    let id = "open-meteo-shanghai-temperature";
    manager.set_enabled(id, true).unwrap();
    {
        let source = manager.sources.get_mut(id).unwrap();
        source.state.retry_at_ms = Some(u64::MAX);
        source.state.last_error = Some("请求频率受限，至少间隔 30 秒".into());
        source.state.http_status = Some(401);
        source.retry_count = 3;
        source.in_flight = Some(InFlightRequest {
            request_id: 1,
            cancellation: crate::sdk::tasks::CancellationToken::default(),
        });
        source.generation = 7;
        source.next_refresh = Instant::now() + Duration::from_secs(300);
    }
    manager.refresh_now(id).unwrap();
    let source = manager.sources.get(id).unwrap();
    assert!(source.force_refresh);
    assert!(source.state.retry_at_ms.is_none());
    assert!(source.state.last_error.is_none());
    assert!(source.state.http_status.is_none());
    assert_eq!(source.retry_count, 0);
    assert_eq!(source.generation, 8);
    assert!(source.next_refresh <= Instant::now());
    assert!(source
        .in_flight
        .as_ref()
        .is_some_and(|request| request.cancellation.is_cancelled()));
    manager.set_enabled(id, false).unwrap();
    manager.refresh_now(id).unwrap();
    let source = manager.sources.get(id).unwrap();
    assert!(!source.config.enabled);
    assert!(
        source.manual_refresh,
        "one-off refresh is allowed while automatic monitoring is off"
    );
}

#[test]
fn alert_cooldown_uses_threshold_and_last_timestamp_only() {
    let operator = AlertOperator::Gte;
    assert!(should_notify(10.0, 10.0, operator, None, 100, 0));
    assert!(!should_notify(9.9, 10.0, operator, None, 100, 1000));
    assert!(!should_notify(11.0, 10.0, operator, Some(1000), 100, 1099));
    assert!(should_notify(11.0, 10.0, operator, Some(1000), 100, 1100));
    assert!(!should_notify(11.0, 10.0, operator, Some(2000), 100, 1500));
}

#[test]
fn retry_backoff_is_bounded_and_retry_after_takes_priority() {
    assert_eq!(retry_delay(1, None), Duration::from_secs(5));
    assert_eq!(retry_delay(3, None), Duration::from_secs(20));
    assert_eq!(
        retry_delay(1, Some(Duration::from_secs(120))),
        Duration::from_secs(120)
    );
    assert_eq!(
        retry_delay(1, Some(Duration::from_secs(7200))),
        Duration::from_secs(3600)
    );
}

#[test]
fn restored_schedule_respects_refresh_rate_limit_and_retry_after() {
    let mut config = new_config(&definition(), "https://example.com".into(), false);
    config.refresh_interval_ms = 300_000;
    let now_ms = timestamp_ms();
    let state = SavedState {
        updated_ms: Some(now_ms.saturating_sub(60_000)),
        last_request_ms: Some(now_ms.saturating_sub(10_000)),
        retry_at_ms: Some(now_ms + 120_000),
        ..SavedState::default()
    };
    let remaining = restored_next_refresh(Instant::now(), &config, &state)
        .saturating_duration_since(Instant::now());
    assert!((Duration::from_secs(239)..=Duration::from_secs(241)).contains(&remaining));
}

#[test]
fn cancelled_request_does_not_start_network_work() {
    let cancellation = crate::sdk::tasks::CancellationToken::default();
    cancellation.cancel();
    let error = run_request(RequestTask {
        active_metrics: BTreeSet::new(),
        definition: definition(),
        inputs: BTreeMap::new(),
        origin: String::new(),
        allow_private_network: false,
        cancellation,
    })
    .unwrap_err();
    assert_eq!(error.message, "请求已取消");
}

#[test]
fn creating_pending_alert_does_not_consume_cooldown() {
    let source = managed_source();
    let alert = evaluate_alert(&source, 5_000).unwrap();
    assert_eq!(alert.alerted_at_ms, 5_000);
    assert_eq!(alert.notification.id, "alert-5000");
    assert_eq!(source.state.last_alert_ms, None);
}

#[test]
fn instance_settings_and_alert_time_survive_changes_and_restart() {
    let root = tempfile::tempdir().unwrap();
    {
        let mut manager = DataSourceManager::open(root.path());
        manager.import(definition(), false).unwrap();
        manager
            .prepare_alert("open-meteo-shanghai-temperature", "alert-test", 1_000_000)
            .unwrap();
        manager
            .alert_accepted("open-meteo-shanghai-temperature", "alert-test", 1_000_000)
            .unwrap();
        manager
            .set_refresh_interval("open-meteo-shanghai-temperature", Duration::from_secs(120))
            .unwrap();
        assert!(manager
            .set_refresh_interval("open-meteo-shanghai-temperature", Duration::from_secs(20))
            .is_err());
        manager
            .set_input(
                "open-meteo-shanghai-temperature",
                "alert_threshold",
                Value::from(8),
            )
            .unwrap();
        manager
            .set_enabled("open-meteo-shanghai-temperature", false)
            .unwrap();
        manager
            .set_enabled("open-meteo-shanghai-temperature", true)
            .unwrap();
        let mut updated = definition();
        updated.description = "重新导入后的描述".into();
        manager.import(updated, false).unwrap();
    }
    let manager = DataSourceManager::open(root.path());
    let source = manager.snapshots().remove(0);
    assert_eq!(source.refresh_interval_ms, 120_000);
    let alert = manager
        .contributions()
        .into_iter()
        .find(|entry| entry.kind == crate::extension::ContributionKind::Notification)
        .unwrap();
    assert_eq!(
        alert.settings[0].default,
        Some(crate::extension::SettingValue::Duration(
            DEFAULT_MIN_ALERT_INTERVAL_MS
        ))
    );
    assert_eq!(source.last_alert_ms, Some(1_000_000));
    assert!(!alert.default_enabled);
    assert!(source.enabled);
}

#[test]
fn interrupted_alert_commit_recovers_only_from_its_matching_history_entry() {
    let root = tempfile::tempdir().unwrap();
    let source_id = "open-meteo-shanghai-temperature";
    let notification_id = "alert-900000";
    {
        let mut manager = DataSourceManager::open(root.path());
        manager.import(definition(), false).unwrap();
        manager
            .prepare_alert(source_id, notification_id, 900_000)
            .unwrap();
    }
    let mut manager = DataSourceManager::open(root.path());
    let history = BTreeSet::from([crate::extension::NotificationKey {
        source_extension_id: super::notification_id(source_id).unwrap(),
        notification_id: notification_id.into(),
    }]);
    manager.reconcile_alert_history(&history).unwrap();
    assert_eq!(manager.snapshots()[0].last_alert_ms, Some(900_000));

    manager.delete(source_id).unwrap();
    manager.import(definition(), false).unwrap();
    manager.reconcile_alert_history(&history).unwrap();
    assert_eq!(manager.snapshots()[0].last_alert_ms, None);
}

#[test]
fn malformed_storage_is_reported_and_never_overwritten() {
    let root = tempfile::tempdir().unwrap();
    let storage = root.path().join("data-sources/instances.json");
    fs::create_dir_all(storage.parent().unwrap()).unwrap();
    fs::write(&storage, b"not json").unwrap();
    let mut manager = DataSourceManager::open(root.path());
    assert!(manager.import(definition(), false).is_err());
    assert_eq!(fs::read(storage).unwrap(), b"not json");
}

#[test]
fn ignored_old_definition_is_preserved_without_blocking_a_new_import() {
    let root = tempfile::tempdir().unwrap();
    let definitions = root.path().join("data-sources/definitions");
    fs::create_dir_all(&definitions).unwrap();
    let old_file = definitions.join("old-source.pds.json");
    fs::write(
        &old_file,
        br#"{"schema":"peninsula.datasource/v1","request":{"interval":"5m"}}"#,
    )
    .unwrap();
    let old_bytes = fs::read(&old_file).unwrap();
    let mut manager = DataSourceManager::open(root.path());
    assert!(manager.storage_error().is_some());
    manager.import(definition(), false).unwrap();
    manager
        .set_refresh_interval("open-meteo-shanghai-temperature", Duration::from_secs(120))
        .unwrap();
    assert_eq!(fs::read(old_file).unwrap(), old_bytes);
    assert_eq!(manager.snapshots().len(), 1);
}
