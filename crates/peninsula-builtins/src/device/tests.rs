use super::*;
use peninsula_contracts::{ContributionKind, ExtensionId};

#[test]
fn device_is_one_extension_with_independent_capsule_and_two_prompts() {
    let descriptor = DeviceExtension::default().descriptor();
    assert_eq!(descriptor.id, ExtensionId::builtin("builtin.device"));
    assert_eq!(descriptor.name, "设备");
    let capsule: Vec<_> = descriptor
        .contributions
        .iter()
        .filter(|c| c.kind == ContributionKind::Capsule)
        .collect();
    let prompts: Vec<_> = descriptor
        .contributions
        .iter()
        .filter(|c| c.kind == ContributionKind::Prompt)
        .collect();
    assert_eq!(capsule.len(), 1);
    assert_eq!(prompts.len(), 2);
    assert!(capsule
        .iter()
        .any(|c| c.id.as_str() == "builtin.device/battery"));
    assert!(prompts
        .iter()
        .any(|c| c.id.as_str() == "builtin.device/power-prompt"));
    assert!(prompts
        .iter()
        .any(|c| c.id.as_str() == "builtin.device/usb-prompt"));
    assert_eq!(descriptor.settings.len(), 2);
    let registered: Vec<_> = super::super::runtimes()
        .into_iter()
        .map(|runtime| runtime.registration_descriptor())
        .collect();
    assert!(registered.iter().any(|d| d.id == descriptor.id));
    assert!(!registered
        .iter()
        .any(|d| { d.id.as_str() == "builtin.battery" || d.id.as_str() == "builtin.usb" }));
}

#[test]
fn changing_device_prompt_settings_keeps_battery_capsule_independent() {
    let ctx = peninsula_sdk::HostContext::new(std::path::PathBuf::new(), std::path::PathBuf::new())
        .unscoped();
    let mut device = DeviceExtension::default();
    let settings = [
        ("power_prompt_enabled".into(), SettingValue::Boolean(false)),
        ("usb_prompt_enabled".into(), SettingValue::Boolean(false)),
    ]
    .into();
    device.on_settings_changed(
        &ctx,
        &ExtensionId::builtin("builtin.device"),
        &settings,
        ReloadPolicy::Live,
    );
    assert!(!device.power_prompt_enabled);
    assert!(!device.usb_prompt_enabled);
    assert_eq!(device.capsule_views().len(), 1);
}

#[test]
fn usb_prompt_is_owned_by_the_new_device_extension() {
    let old = std::collections::BTreeMap::new();
    let current = [("usb1".into(), "测试 U 盘".into())].into();
    let prompts = usb::changes(&old, &current);
    assert_eq!(prompts.len(), 1);
    assert_eq!(
        prompts[0].source_extension_id,
        ExtensionId::builtin("builtin.device")
    );
    assert_eq!(
        prompts[0].contribution_id,
        ExtensionId::builtin("builtin.device/usb-prompt")
    );
}
