use super::{
    fitted_widths, item_widths, width, CapsuleItem, CAPSULE_HEIGHT, CHIP_HEIGHT,
    HORIZONTAL_PADDING, ITEM_GAP, MAX_WIDTH,
};
use crate::app::surfaces::settings::AppPreferences;
use peninsula_contracts::{CapsuleView, ContributionKind, ExtensionId, ViewNode};

fn available_views() -> Vec<CapsuleView> {
    crate::app::runtime::registry()
        .by_kind(ContributionKind::Capsule)
        .into_iter()
        .map(|descriptor| CapsuleView {
            id: descriptor.id.clone(),
            source_extension_id: descriptor.id.clone(),
            content: ViewNode::text(String::new(), Default::default()),
            visibility: Default::default(),
            min_width: descriptor.size_hint[0],
            preferred_width: descriptor.size_hint[0],
            fit_width: false,
            priority: 0,
            tooltip: None,
        })
        .collect()
}

#[test]
fn capsule_capsule_has_small_even_padding_around_its_contents() {
    let preferences = AppPreferences::default();
    let views = available_views();
    let widths = item_widths(
        &preferences,
        &views.iter().map(CapsuleItem::from).collect::<Vec<_>>(),
    );
    let content_width = widths.iter().sum::<f32>() + ITEM_GAP * (widths.len() - 1) as f32;
    assert_eq!(
        width(
            &preferences,
            &views.iter().map(CapsuleItem::from).collect::<Vec<_>>()
        ) - content_width,
        HORIZONTAL_PADDING
    );
    assert_eq!(HORIZONTAL_PADDING / 2.0, 8.0);
    assert_eq!(CAPSULE_HEIGHT - CHIP_HEIGHT, 16.0);
}

#[test]
fn prompt_owns_the_whole_capsule_width_without_capsule_chip_padding() {
    let view = CapsuleView {
        id: ExtensionId::builtin("builtin.usb/prompt"),
        source_extension_id: ExtensionId::builtin("builtin.usb"),
        content: ViewNode::text("USB", Default::default()),
        visibility: Default::default(),
        min_width: 230.0,
        preferred_width: 266.0,
        fit_width: false,
        priority: 0,
        tooltip: None,
    };
    let mut item = CapsuleItem::from(&view);
    item.exclusive = true;
    item.prompt = Some(
        peninsula_contracts::Prompt::new(
            view.source_extension_id.clone(),
            view.id.clone(),
            view.content.clone(),
            std::time::Duration::from_secs(4),
        )
        .with_width(230.0, 266.0),
    );
    assert_eq!(width(&AppPreferences::default(), &[item]), 266.0);
}

#[test]
fn capsule_width_tracks_available_view_content_without_feature_checks() {
    let views: Vec<_> = available_views()
        .into_iter()
        .filter(|view| view.id.as_str() != "builtin.downloads/status")
        .collect();
    let mut preferences = AppPreferences::default();
    preferences.set_enabled(&ExtensionId::builtin("builtin.downloads/status"), true);
    preferences.set_enabled(
        &ExtensionId::builtin("builtin.system-monitor/network"),
        true,
    );
    let without_download = width(
        &preferences,
        &views.iter().map(CapsuleItem::from).collect::<Vec<_>>(),
    );
    let mut active_views = views.clone();
    active_views.push(CapsuleView {
        id: ExtensionId::builtin("builtin.downloads/status"),
        source_extension_id: ExtensionId::builtin("builtin.downloads/notifications"),
        content: ViewNode::text("download", Default::default()),
        visibility: Default::default(),
        min_width: 88.0,
        preferred_width: 100.0,
        fit_width: false,
        priority: 0,
        tooltip: None,
    });
    assert!(
        width(
            &preferences,
            &active_views
                .iter()
                .map(CapsuleItem::from)
                .collect::<Vec<_>>()
        ) > without_download
    );
    for item in &mut preferences.capsule_items {
        item.enabled = false;
    }
    assert_eq!(
        width(
            &preferences,
            &active_views
                .iter()
                .map(CapsuleItem::from)
                .collect::<Vec<_>>()
        ),
        64.0
    );
}

#[test]
fn every_enabled_capsule_item_fits_inside_its_capsule() {
    let mut preferences = AppPreferences::default();
    for item in &mut preferences.capsule_items {
        item.enabled = true;
    }
    let views = available_views();
    let widths = item_widths(
        &preferences,
        &views.iter().map(CapsuleItem::from).collect::<Vec<_>>(),
    );
    let required =
        widths.iter().sum::<f32>() + ITEM_GAP * (widths.len() - 1) as f32 + HORIZONTAL_PADDING;
    assert_eq!(
        width(
            &preferences,
            &views.iter().map(CapsuleItem::from).collect::<Vec<_>>()
        ),
        required.min(MAX_WIDTH)
    );
    let items: Vec<_> = views.iter().map(CapsuleItem::from).collect();
    let references: Vec<_> = items.iter().collect();
    let fitted: f32 = fitted_widths(&references, MAX_WIDTH).into_iter().sum();
    assert!(fitted + ITEM_GAP * (views.len() - 1) as f32 + HORIZONTAL_PADDING <= MAX_WIDTH + 0.01);
}

#[test]
fn capsule_item_order_follows_the_saved_preference_order() {
    let mut preferences = AppPreferences::default();
    let views = available_views();
    preferences.move_capsule_item(&ExtensionId::builtin("builtin.battery/status"), -1);
    assert_eq!(
        item_widths(
            &preferences,
            &views.iter().map(CapsuleItem::from).collect::<Vec<_>>()
        ),
        [
            64.0,
            88.0,
            68.0,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            176.0,
        ]
    );
}
