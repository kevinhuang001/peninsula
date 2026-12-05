use super::*;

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
            cancellation: peninsula_sdk::execution::tasks::CancellationToken::default(),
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
    let cancellation = peninsula_sdk::execution::tasks::CancellationToken::default();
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
