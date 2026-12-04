//! Power sampling stays independent of GPU/driver queries and process scans.
use crate::core::worker::Worker;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PowerSnapshot {
    pub percent: Option<u8>,
    pub external: Option<bool>,
    pub charging: bool,
}

pub(super) fn start(
    tasks: &crate::sdk::tasks::TaskScope,
) -> std::io::Result<Worker<PowerSnapshot>> {
    Worker::spawn_scoped_latest(tasks, "battery", Duration::from_millis(250), |_| sample())
}

fn sample() -> PowerSnapshot {
    #[cfg(feature = "demo-power")]
    if let Some(demo) = demo_input() {
        return demo;
    }
    #[cfg(target_os = "windows")]
    if let Some(snapshot) = windows_battery_status() {
        return snapshot;
    }

    #[cfg(target_os = "linux")]
    let external = linux_external_power(std::path::Path::new("/sys/class/power_supply"));
    #[cfg(target_os = "macos")]
    let external = mac_external_power();
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let external = None;

    let mut result = PowerSnapshot {
        external,
        ..Default::default()
    };
    let Ok(manager) = battery::Manager::new() else {
        return result;
    };
    let Ok(batteries) = manager.batteries() else {
        return result;
    };
    let mut energy = 0.0;
    let mut full = 0.0;
    let mut fallback = None;
    for battery in batteries.flatten() {
        let ratio = battery.state_of_charge().value;
        fallback = ratio_to_percent(ratio).or(fallback);
        let capacity = battery.energy_full().value;
        if capacity.is_finite() && capacity > 0.0 && ratio_to_percent(ratio).is_some() {
            full += capacity;
            energy += capacity * ratio.clamp(0.0, 1.0);
        }
        result.charging |= battery.state() == battery::State::Charging;
    }
    result.percent = if full > 0.0 {
        Some((energy / full * 100.0).round() as u8)
    } else {
        fallback
    };
    // Explicit disconnection wins over a stale per-battery charging flag.
    result.charging &= result.external != Some(false);
    if result.charging && result.external.is_none() {
        result.external = Some(true);
    }
    result
}

fn ratio_to_percent(ratio: f32) -> Option<u8> {
    (ratio.is_finite() && (0.0..=1.0).contains(&ratio)).then(|| (ratio * 100.0).round() as u8)
}

#[cfg(any(target_os = "linux", test))]
fn linux_external_power(root: &std::path::Path) -> Option<bool> {
    let mut known = false;
    let mut online = false;
    for entry in std::fs::read_dir(root).ok()?.flatten() {
        let path = entry.path();
        let Ok(kind) = std::fs::read_to_string(path.join("type")) else {
            continue;
        };
        if !matches!(
            kind.trim(),
            "Mains" | "USB" | "USB_C" | "USB_PD" | "USB_DCP" | "USB_CDP" | "Wireless"
        ) {
            continue;
        }
        match std::fs::read_to_string(path.join("online"))
            .ok()
            .as_deref()
            .map(str::trim)
        {
            Some("0") => known = true,
            Some("1") => {
                known = true;
                online = true;
            }
            _ => {}
        }
    }
    known.then_some(online)
}

#[cfg(target_os = "macos")]
fn mac_external_power() -> Option<bool> {
    let output = crate::core::external::process::command("pmset")
        .args(["-g", "batt"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    decode_mac_power(&String::from_utf8_lossy(&output.stdout))
}
#[cfg(any(target_os = "macos", test))]
fn decode_mac_power(text: &str) -> Option<bool> {
    // Only the source line is authoritative. Battery detail may say "not charging".
    let source = text
        .lines()
        .find(|line| line.contains("Now drawing from"))?;
    if source.contains("AC Power") {
        Some(true)
    } else if source.contains("Battery Power") {
        Some(false)
    } else {
        None
    }
}

#[cfg(target_os = "windows")]
fn windows_battery_status() -> Option<crate::builtins::device::power::PowerSnapshot> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
    Some(decode_windows_battery_status(
        status.ACLineStatus,
        status.BatteryFlag,
        status.BatteryLifePercent,
    ))
}

#[cfg(any(target_os = "windows", test))]
fn decode_windows_battery_status(
    ac_line: u8,
    flags: u8,
    percent: u8,
) -> crate::builtins::device::power::PowerSnapshot {
    use crate::builtins::device::power::PowerSnapshot;
    let external = match ac_line {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    if flags != 255 && flags & 128 != 0 {
        return PowerSnapshot {
            external,
            ..Default::default()
        };
    }
    PowerSnapshot {
        percent: (percent <= 100).then_some(percent),
        external,
        charging: flags != 255 && flags & 8 != 0 && external != Some(false),
    }
}

#[cfg(test)]
mod tests;

// Recording-only input. Normal builds cannot read simulated power values.
#[cfg(feature = "demo-power")]
fn demo_input() -> Option<PowerSnapshot> {
    #[derive(serde::Deserialize)]
    struct Input {
        percent: Option<u8>,
        external: Option<bool>,
        charging: bool,
    }
    let path = std::env::var_os("PENINSULA_DEMO_POWER_FILE")?;
    let input: Input = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    Some(PowerSnapshot {
        percent: input.percent.filter(|p| *p <= 100),
        external: input.external,
        charging: input.charging && input.external != Some(false),
    })
}

#[cfg(test)]
mod ratio_tests;
