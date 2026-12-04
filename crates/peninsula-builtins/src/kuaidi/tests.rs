use super::*;
use peninsula_core::notifications::NotificationManager;

#[test]
fn refresh_button_recovers_when_the_worker_finishes() {
    let mut extension = KuaidiExtension::default();
    let widget = || ExtensionId::builtin(WIDGET_ID);
    let describe = |extension: &KuaidiExtension| {
        serde_json::to_string(&extension.widget_view(&widget()).unwrap().root).unwrap()
    };
    assert!(describe(&extension).contains("立即刷新"));
    let (sender, results) = mpsc::channel();
    extension.refresh = Some(Refresh { results });
    let pending = describe(&extension);
    assert!(pending.contains("刷新中…"));
    assert!(pending.contains("\"enabled\":false"));
    assert!(extension
        .on_action(Action::Advance, Instant::now())
        .invalidated
        .is_empty());
    drop(sender);
    assert_eq!(
        extension
            .on_contribution_update(
                &peninsula_sdk::HostContext::new(Default::default(), Default::default()).unscoped(),
                &ExtensionId::builtin(SERVICE_ID),
                Instant::now()
            )
            .invalidated,
        vec![widget()]
    );
    assert!(describe(&extension).contains("立即刷新"));
}

fn row(status: &str, time: &str, detail: &str) -> Vec<Parcel> {
    vec![serde_json::from_value(serde_json::json!({
        "order_id": "001",
        "product_name": "数据线",
        "current_status": status,
        "latest_time": time,
        "latest_detail": detail
    }))
    .unwrap()]
}

#[test]
fn pickup_reminder_takes_priority_and_respects_both_switches() {
    for (change, pickup, expected) in [
        (true, true, Some("淘宝 · 取件提醒")),
        (false, true, Some("淘宝 · 取件提醒")),
        (true, false, Some("淘宝 · 待取件")),
        (false, false, None),
    ] {
        let mut extension = KuaidiExtension {
            change_notifications: change,
            pickup_notifications: pickup,
            ..KuaidiExtension::default()
        };
        let mut pending = Vec::new();
        extension.receive(
            Platform::Taobao,
            Ok(row("运输中", "10:00", "已离开网点")),
            &mut pending,
        );
        assert!(pending.is_empty());

        let detail = "快件已送达菜鸟驿站，请凭取件码 1-2-3456 领取。";
        let mut ready = row("待取件", "11:00", detail);
        ready[0].tracking_no = "TEST001".into();
        ready[0].carrier = "测试快递".into();
        extension.receive(Platform::Taobao, Ok(ready.clone()), &mut pending);
        assert_eq!(pending.len(), usize::from(expected.is_some()));
        if let Some(title) = expected {
            assert_eq!(pending[0].title, title);
            assert!(pending[0].body.contains(detail));
            if pickup {
                assert!(pending[0].body.contains("测试快递 · TEST001 · 11:00"));
            }
        }
        pending.clear();
        extension.receive(Platform::Taobao, Ok(ready), &mut pending);
        assert!(pending.is_empty());
        extension.receive(
            Platform::Taobao,
            Ok(row("已签收", "12:00", "已完成取件")),
            &mut pending,
        );
        assert_eq!(pending.len(), usize::from(change));
    }
}

#[test]
fn reloads_each_platform_baseline_and_publishes_only_the_changed_logistics() {
    let directory = tempfile::tempdir().unwrap();
    let context = peninsula_sdk::HostContext::new(directory.path().into(), directory.path().into())
        .unscoped();
    let mut extension = KuaidiExtension::default();
    let mut pending = vec![];
    extension.on_start(&context).unwrap();
    extension.receive(
        Platform::Taobao,
        Ok(row("运输中", "10:00", "已离开网点")),
        &mut pending,
    );
    extension.receive(
        Platform::Jingdong,
        Ok(row("待揽收", "09:00", "仓库已打包")),
        &mut pending,
    );
    assert!(pending.is_empty());

    let mut restarted = KuaidiExtension::default();
    restarted.on_start(&context).unwrap();
    restarted.receive(Platform::Jingdong, Err(SyncError::Login), &mut pending);
    assert_eq!(
        restarted.sources[Platform::Jingdong as usize]
            .snapshot
            .as_ref()
            .unwrap()
            .parcels[0]
            .current_status,
        "待揽收"
    );
    restarted.receive(
        Platform::Taobao,
        Ok(row("运输中", "11:00", "已到达分拨中心")),
        &mut pending,
    );
    restarted.receive(
        Platform::Taobao,
        Ok(row("运输中", "11:00", "已到达分拨中心")),
        &mut pending,
    );
    restarted.receive(
        Platform::Jingdong,
        Ok(row("待揽收", "09:00", "仓库已打包")),
        &mut pending,
    );
    assert_eq!(pending.len(), 1);
    let mut center = NotificationManager::default();
    assert!(center.publish(pending.pop().unwrap()));
    let notification = center.pending().next().unwrap();
    assert_eq!(notification.source_id.as_str(), NOTIFICATION_ID);
    assert_eq!(notification.title, "淘宝 · 运输中");
    assert!(notification.body.contains("已到达分拨中心"));
}
