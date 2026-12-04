mod persistence;
mod refresh;

use super::alerts::{evaluate_alert, evaluate_metric_alert, should_notify};
use super::inputs::replace_input_secret_refs;
use super::request::{extract_metric, request_needed_by_active_metric, run_request, RequestTask};
use super::{instances::new_config, *};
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
    Definition::parse(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/datasources/shanghai-temperature.pds.json"
    )))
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
fn a_title_edit_changes_catalog_revision_without_invalidating_icons() {
    let root = tempfile::tempdir().unwrap();
    let mut manager = DataSourceManager::open(root.path());
    let definition = multi_definition();
    let id = definition.id.clone();
    let original_catalog = manager.catalog_revision();
    let original_definition = manager.definition_revision();
    manager.import(definition, false).unwrap();
    let catalog = manager.catalog_revision();
    let icons = manager.definition_revision();
    assert_ne!(original_catalog, catalog);
    assert_ne!(original_definition, icons);

    manager
        .set_input(&id, "repo", Value::String("fiex".into()))
        .unwrap();
    assert_ne!(manager.catalog_revision(), catalog);
    assert_eq!(manager.definition_revision(), icons);
    assert!(manager
        .contributions()
        .iter()
        .all(|entry| entry.title.starts_with("fiex")));

    let catalog = manager.catalog_revision();
    manager
        .set_input(&id, "repo", Value::String("fiex".into()))
        .unwrap();
    assert_eq!(manager.catalog_revision(), catalog);
    manager.delete(&id).unwrap();
    assert_ne!(manager.catalog_revision(), catalog);
    assert_ne!(manager.definition_revision(), icons);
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
fn alert_cooldown_uses_threshold_and_last_timestamp_only() {
    let operator = AlertOperator::Gte;
    assert!(should_notify(10.0, 10.0, operator, None, 100, 0));
    assert!(!should_notify(9.9, 10.0, operator, None, 100, 1000));
    assert!(!should_notify(11.0, 10.0, operator, Some(1000), 100, 1099));
    assert!(should_notify(11.0, 10.0, operator, Some(1000), 100, 1100));
    assert!(!should_notify(11.0, 10.0, operator, Some(2000), 100, 1500));
}

#[test]
fn creating_pending_alert_does_not_consume_cooldown() {
    let source = managed_source();
    let alert = evaluate_alert(&source, 5_000).unwrap();
    assert_eq!(alert.alerted_at_ms, 5_000);
    assert_eq!(alert.notification.id, "alert-5000");
    assert_eq!(source.state.last_alert_ms, None);
}
