use super::*;

impl AppPreferences {
    pub fn parse(source: &str) -> Self {
        let mut settings = Self::default();
        for line in source.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key.trim() {
                "mascot_enabled" => {
                    if let Some(v) = parse_bool(value) {
                        settings.mascot_enabled = v;
                    }
                }
                "mascot_motion" => {
                    if ["Full", "Reduced", "Off"].contains(&value.trim()) {
                        settings.mascot_motion = value.trim().into();
                    }
                }
                "text_scale" => {
                    if let Some(preset) = TextScale::parse(value) {
                        settings.text_scale = preset;
                    }
                }
                "accent_color" => {
                    if let Some(accent) = parse_accent_color(value) {
                        settings.accent_color = accent;
                    }
                }
                "capsule_text_size" => {
                    if let Ok(size) = value.trim().parse::<f32>() {
                        if size.is_finite() {
                            settings.capsule_text_size = size.clamp(
                                peninsula_ui::theme::typography::Typography::CAPSULE_MIN,
                                peninsula_ui::theme::typography::Typography::CAPSULE_MAX,
                            );
                        }
                    }
                }
                "capsule_text_color" => {
                    settings.capsule_text_color = if value.trim() == "theme" {
                        None
                    } else {
                        parse_hex_color(value)
                    };
                }
                "widget_order" => {
                    settings.widget_order = value
                        .split(',')
                        .filter_map(|v| ExtensionId::new(v.trim()).ok())
                        .collect()
                }
                "contribution_enabled" => {
                    if let Some((id, enabled)) = value.split_once('|') {
                        if let (Ok(id), Some(enabled)) =
                            (ExtensionId::new(id.trim()), parse_bool(enabled))
                        {
                            settings.contribution_enabled.insert(id, enabled);
                        }
                    }
                }
                "capsule_item" => {
                    let fields: Vec<_> = value.split('|').collect();
                    if fields.len() != 3 {
                        continue;
                    }
                    let (Ok(id), Some(enabled), Ok(order)) = (
                        ExtensionId::new(fields[0].trim()),
                        parse_bool(fields[1]),
                        fields[2].trim().parse::<u32>(),
                    ) else {
                        continue;
                    };
                    if let Some(item) = settings.capsule_items.iter_mut().find(|item| item.id == id)
                    {
                        item.enabled = enabled;
                        item.order = order;
                    } else {
                        settings
                            .capsule_items
                            .push(CapsuleItemPreference { id, enabled, order });
                    }
                }
                "quiet_periods" => {
                    let manual = settings.quiet_hours.manual_enabled;
                    settings.quiet_hours = parse_periods(value);
                    settings.quiet_hours.manual_enabled = manual;
                }
                "quiet_manual" => {
                    settings.quiet_hours.manual_enabled = parse_bool(value).unwrap_or(false)
                }
                _ => {}
            }
        }
        settings.normalize_order();
        settings
    }

    pub fn encode(&self) -> String {
        let mut lines: Vec<_> = self
            .ordered_capsule_items()
            .into_iter()
            .map(|i| format!("capsule_item={}|{}|{}", i.id, i.enabled, i.order))
            .collect();
        lines.extend(
            self.contribution_enabled
                .iter()
                .map(|(id, enabled)| format!("contribution_enabled={id}|{enabled}")),
        );
        lines.extend([
            format!("mascot_enabled={}", self.mascot_enabled),
            format!("mascot_motion={}", self.mascot_motion),
            format!(
                "accent_color=#{:02x}{:02x}{:02x}",
                self.accent_color[0], self.accent_color[1], self.accent_color[2]
            ),
            format!("text_scale={}", self.text_scale.key()),
            format!("capsule_text_size={:.1}", self.capsule_text_size),
            format!(
                "capsule_text_color={}",
                self.capsule_text_color.map_or_else(
                    || "theme".into(),
                    |color| format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2]),
                )
            ),
            format!("quiet_manual={}", self.quiet_hours.manual_enabled),
            format!("quiet_periods={}", encode_periods(&self.quiet_hours)),
            format!(
                "widget_order={}",
                self.widget_order
                    .iter()
                    .map(|id| id.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        ]);
        format!("{}\n", lines.join("\n"))
    }

    pub fn load() -> Self {
        let source = preference_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .unwrap_or_default();
        Self::parse(&source)
    }
}

impl AppPreferences {
    pub fn save(&self) -> io::Result<()> {
        self.save_to(
            &preference_path()
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "无法找到设置目录"))?,
        )
    }

    pub(super) fn save_to(&self, path: &std::path::Path) -> io::Result<()> {
        let encoded = self.encode();
        match fs::read_to_string(path) {
            Ok(previous) if previous == encoded => return Ok(()),
            Ok(_) => (),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            Err(error) => return Err(error),
        }
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("missing settings directory"))?;
        fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        use std::io::Write;
        file.write_all(encoded.as_bytes())?;
        file.as_file().sync_all()?;
        file.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
}

fn parse_hex_color(value: &str) -> Option<[u8; 3]> {
    let value = value.trim().strip_prefix('#')?;
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some([
        u8::from_str_radix(&value[0..2], 16).ok()?,
        u8::from_str_radix(&value[2..4], 16).ok()?,
        u8::from_str_radix(&value[4..6], 16).ok()?,
    ])
}

fn parse_periods(value: &str) -> QuietHours {
    let mut hours = QuietHours::default();
    for encoded in value.split(';').take(MAX_QUIET_PERIODS) {
        let mut fields = encoded.split(',');
        let (Some(enabled), Some(days), Some(start), Some(end)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let (Some(enabled), Ok(days), Ok(start), Ok(end)) = (
            parse_bool(enabled),
            days.trim().parse::<u8>(),
            start.trim().parse::<u16>(),
            end.trim().parse::<u16>(),
        ) else {
            continue;
        };
        hours.add_period(QuietPeriod {
            enabled,
            days,
            start_minute: start,
            end_minute: end,
        });
    }
    hours
}

fn encode_periods(hours: &QuietHours) -> String {
    hours
        .periods()
        .iter()
        .map(|period| {
            format!(
                "{},{},{},{}",
                period.enabled, period.days, period.start_minute, period.end_minute
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

fn preference_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let root = std::env::var_os("APPDATA").map(PathBuf::from)?;
    #[cfg(not(target_os = "windows"))]
    let root = std::env::var_os("HOME").map(PathBuf::from)?;

    #[cfg(target_os = "macos")]
    return Some(root.join("Library/Application Support/island-lab/preferences.conf"));
    #[cfg(target_os = "windows")]
    return Some(root.join("IslandLab/preferences.conf"));
    #[cfg(target_os = "linux")]
    return Some(root.join(".config/island-lab/preferences.conf"));
    #[allow(unreachable_code)]
    None
}
