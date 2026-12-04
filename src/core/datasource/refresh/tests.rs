use super::*;
use crate::core::datasource::{request::ExtractedMetric, tests::definition};

#[test]
fn a_deleted_sources_request_cannot_complete_for_a_reimported_source() {
    let root = tempfile::tempdir().unwrap();
    let mut manager = DataSourceManager::open(root.path());
    let definition = definition();
    let id = definition.id.clone();
    manager.import(definition.clone(), false).unwrap();

    let source = manager.sources.get_mut(&id).unwrap();
    let generation = source.generation;
    let old_token = CancellationToken::default();
    source.in_flight = Some(InFlightRequest {
        request_id: 0,
        cancellation: old_token.clone(),
    });
    manager.delete(&id).unwrap();
    assert!(old_token.is_cancelled());

    manager.import(definition, false).unwrap();
    let source = manager.sources.get_mut(&id).unwrap();
    assert_eq!(source.generation, generation);
    source.in_flight = Some(InFlightRequest {
        request_id: 1,
        cancellation: CancellationToken::default(),
    });
    manager.requests.active = 2;
    let finish = |request_id, value| FinishedRequest {
        source_id: id.clone(),
        request_id,
        generation,
        result: Ok(FetchResult {
            metrics: [(
                "value".into(),
                ExtractedMetric {
                    value,
                    formatted: format!("{value}"),
                },
            )]
            .into(),
            errors: Default::default(),
            status: 200,
        }),
    };
    let store = SecretStore::new(root.path().join("secrets.json"), root.path().to_owned());
    let context = egui::Context::default();

    manager.requests.sender.send(finish(0, 10.0)).unwrap();
    manager.poll(Instant::now(), &store, &context);
    let snapshot = manager.snapshots().remove(0);
    assert!(
        snapshot.in_flight,
        "the replacement request is still running"
    );
    assert_eq!(snapshot.value, None);
    assert_eq!(manager.requests.active, 1);

    manager.requests.sender.send(finish(1, 20.0)).unwrap();
    manager.poll(Instant::now(), &store, &context);
    let snapshot = manager.snapshots().remove(0);
    assert!(!snapshot.in_flight);
    assert_eq!(snapshot.value, Some(20.0));
    assert_eq!(manager.requests.active, 0);
}

#[test]
fn editing_a_numeric_input_waits_for_the_refresh_deadline() {
    let root = tempfile::tempdir().unwrap();
    let mut manager = DataSourceManager::open(root.path());
    let definition = definition();
    let id = definition.id.clone();
    manager.import(definition, false).unwrap();
    manager.set_enabled(&id, true).unwrap();
    let source = manager.sources.get_mut(&id).unwrap();
    source.capsule = true;
    // An attempted request fails during preflight without reaching the network.
    source.config.origin.clear();
    manager
        .set_input(&id, "alert_threshold", serde_json::json!(12))
        .unwrap();
    let deadline = manager.next_wake().unwrap();
    let store = SecretStore::new(root.path().join("secrets.json"), root.path().to_owned());
    let context = egui::Context::default();

    manager.poll(deadline - Duration::from_millis(1), &store, &context);
    assert!(manager.sources[&id].force_refresh);
    assert!(manager.sources[&id].state.last_error.is_none());
    assert_eq!(manager.next_wake(), Some(deadline));

    manager.poll(deadline, &store, &context);
    assert_eq!(
        manager.sources[&id].state.last_error.as_deref(),
        Some("请求目标没有获得授权")
    );
}
