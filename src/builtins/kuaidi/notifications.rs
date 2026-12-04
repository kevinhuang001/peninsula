use super::*;

pub(super) fn shipment_notification(
    platform: Platform,
    parcel: &Parcel,
    now: SystemTime,
    sequence: u64,
    pickup: bool,
) -> Notification {
    let status = if parcel.current_status.is_empty() {
        "物流有更新"
    } else {
        &parcel.current_status
    };
    let label = if parcel.product_name.is_empty() {
        "有一件快递".into()
    } else {
        shorten(&parcel.product_name, 26)
    };
    let body = if pickup {
        let metadata = [&parcel.carrier, &parcel.tracking_no, &parcel.latest_time]
            .into_iter()
            .map(String::as_str)
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        [
            label.as_str(),
            metadata.as_str(),
            parcel.latest_detail.as_str(),
        ]
        .into_iter()
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
    } else if parcel.latest_detail.is_empty() || parcel.latest_detail == status {
        label
    } else {
        format!("{label} · {}", shorten(&parcel.latest_detail, 62))
    };
    let timestamp = now
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    Notification {
        source_id: ExtensionId::builtin(if pickup { PICKUP_ID } else { NOTIFICATION_ID }),
        id: format!("shipment-{timestamp}-{sequence}"),
        title: if pickup {
            format!("{} · 取件提醒", platform.name())
        } else {
            format!("{} · {}", platform.name(), shorten(status, 18))
        },
        body,
        icon: Some("bell".into()),
        priority: NotificationPriority::Normal,
        actions: vec![],
        created_at: now,
    }
}

fn shorten(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let mut text: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        text.push('…');
    }
    text
}

impl NotificationPresentationProvider for KuaidiExtension {
    fn handles_notification(&self, source_id: &ExtensionId) -> bool {
        matches!(source_id.as_str(), NOTIFICATION_ID | PICKUP_ID)
    }
}
