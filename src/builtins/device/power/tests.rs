#[test]
fn windows_distinguishes_charging_full_charge_limit_and_unknown_data() {
    use crate::builtins::device::power::PowerSnapshot as Power;
    let decode = super::decode_windows_battery_status;
    assert_eq!(
        decode(1, 8, 60),
        Power {
            percent: Some(60),
            external: Some(true),
            charging: true
        }
    );
    for percent in [80, 100] {
        assert_eq!(
            decode(1, 1, percent),
            Power {
                percent: Some(percent),
                external: Some(true),
                charging: false
            }
        );
    }
    assert!(!decode(0, 8, 60).charging);
    assert!(!decode(1, 255, 60).charging);
    assert_eq!(decode(1, 0, 255).external, Some(true));
    assert_eq!(decode(1, 0, 255).percent, None);
    assert_eq!(decode(255, 255, 255), Power::default());
    assert_eq!(decode(1, 128, 255).percent, None);
}

use super::*;
#[test]
fn adapter_detection_distinguishes_unknown_offline_and_multiple_supplies() {
    let root = tempfile::tempdir().unwrap();
    let make = |name: &str, kind: &str, online: &str| {
        let path = root.path().join(name);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("type"), kind).unwrap();
        std::fs::write(path.join("online"), online).unwrap();
    };
    assert_eq!(linux_external_power(root.path()), None);
    make("BAT0", "Battery", "1");
    assert_eq!(linux_external_power(root.path()), None);
    make("AC", "Mains", "0");
    assert_eq!(linux_external_power(root.path()), Some(false));
    make("USB", "USB_PD", "1");
    assert_eq!(linux_external_power(root.path()), Some(true));
    make("USB", "USB_PD", "0");
    assert_eq!(linux_external_power(root.path()), Some(false));
}
#[test]
fn mac_uses_power_source_even_when_charge_limit_stops_charging() {
    assert_eq!(
        decode_mac_power("Now drawing from 'AC Power'\n80%; not charging"),
        Some(true)
    );
    assert_eq!(
        decode_mac_power("Now drawing from 'Battery Power'\n79%; discharging"),
        Some(false)
    );
    assert_eq!(decode_mac_power("unavailable"), None);
}
