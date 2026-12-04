use super::*;

#[test]
fn completion_switches_the_descriptor_then_expires() {
    let (sender, updates) = std::sync::mpsc::channel();
    let mut extension = DownloadExtension {
        updates: Some(peninsula_sdk::execution::worker::Worker::from_receiver(
            updates,
        )),
        snapshot: Snapshot::default(),
        notification_sequence: 0,
        notification_enabled: true,
        capsule_enabled: true,
        recent_completion: None,
    };
    let context =
        peninsula_sdk::HostContext::new(Default::default(), Default::default()).unscoped();
    let service = ExtensionId::builtin(SERVICE_ID);
    let now = Instant::now();
    let download = Download {
        id: "job".into(),
        browser: "Chrome",
        path: "/tmp/example.zip".into(),
        received: 40,
        bytes_per_second: 20.0,
        state: DownloadState::Active,
    };
    sender
        .send(Snapshot {
            active: vec![download.clone()],
            completed: vec![],
        })
        .unwrap();
    extension.on_contribution_update(&context, &service, now);
    let active = serde_json::to_string(&extension.capsule_views()[0].content).unwrap();
    assert!(active.contains("lucide/arrow-down"));
    assert!(active.contains("下载中"));

    sender
        .send(Snapshot {
            active: vec![],
            completed: vec![Download {
                received: 100,
                state: DownloadState::Complete,
                ..download
            }],
        })
        .unwrap();
    assert_eq!(
        extension
            .on_contribution_update(&context, &service, now)
            .notifications
            .len(),
        1
    );
    let complete = serde_json::to_string(&extension.capsule_views()[0].content).unwrap();
    assert!(complete.contains("capsule/check"));
    assert!(complete.contains("下载完成"));

    extension.on_contribution_update(&context, &service, now + COMPLETION_HOLD);
    assert!(extension.capsule_views().is_empty());
}
