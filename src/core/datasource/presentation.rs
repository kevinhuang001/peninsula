use super::alerts::{alert_diagnostic, metric_alert_diagnostic};
use super::{
    capsule_id, metric_capsule_id, source_display_name, CapsuleTextLayout, DataSourceManager,
    Definition, IconSpec, ManagedSource,
};
use super::{timestamp_ms, InputDefinition, DEFAULT_MIN_ALERT_INTERVAL_MS};
use crate::{
    contracts::view::{CapsuleLayout, ColorSpec, FontSize, FontWeight, TextStyle},
    contracts::{CapsuleView, ExtensionId, ViewNode},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use eframe::egui;
use image::GenericImageView;
use serde_json::Value;
use std::{collections::BTreeMap, time::Instant};

const MAX_ICON_BYTES: usize = 1_000_000;
const MAX_ICON_PIXELS: u64 = 1_000_000;

#[derive(Clone, Debug)]
pub struct SourceSnapshot {
    pub id: String,
    pub name: String,
    pub capsule_text: String,
    pub description: String,
    pub origin: String,
    pub enabled: bool,
    pub refresh_interval_ms: u64,
    pub min_alert_interval_ms: u64,
    pub next_refresh_in_ms: u64,
    pub inputs: BTreeMap<String, Value>,
    pub input_schema: BTreeMap<String, InputDefinition>,
    pub value_path: String,
    pub metrics: Vec<MetricSnapshot>,
    pub value: Option<f64>,
    pub formatted: Option<String>,
    pub updated_ms: Option<u64>,
    pub last_request_ms: Option<u64>,
    pub last_alert_ms: Option<u64>,
    pub alert_status: String,
    pub last_error: Option<String>,
    pub http_status: Option<u16>,
    pub in_flight: bool,
    pub icon_warning: Option<String>,
    pub storage_error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct MetricSnapshot {
    pub id: String,
    pub name: String,
    pub capsule_text: String,
    pub value_path: String,
    pub value: Option<f64>,
    pub last_error: Option<String>,
    pub formatted: Option<String>,
    pub pending_delta: f64,
    pub has_alert: bool,
    pub alert_status: String,
    pub alert_interval_ms: u64,
}

impl DataSourceManager {
    pub fn snapshots(&self) -> Vec<SourceSnapshot> {
        self.sources
            .iter()
            .map(|(id, source)| {
                let now_ms = timestamp_ms();
                let alert_status = alert_diagnostic(source, now_ms);
                SourceSnapshot {
                    id: id.clone(),
                    name: source_display_name(source),
                    capsule_text: render_capsule_text(
                        source.definition.capsule_text.as_deref(),
                        source.state.formatted.as_deref().unwrap_or("—"),
                    ),
                    description: source.definition.description.clone(),
                    origin: source.config.origin.clone(),
                    enabled: source.config.enabled,
                    refresh_interval_ms: source.config.refresh_interval_ms,
                    min_alert_interval_ms: source.alert_interval_ms,
                    next_refresh_in_ms: source
                        .next_refresh
                        .saturating_duration_since(Instant::now())
                        .as_millis() as u64,
                    inputs: source.config.inputs.clone(),
                    input_schema: source.definition.inputs.clone(),
                    value_path: source.definition.value.as_ref().map_or_else(
                        || {
                            source
                                .definition
                                .values
                                .values()
                                .next()
                                .map_or(String::new(), |metric| metric.value.path.clone())
                        },
                        |value| value.path.clone(),
                    ),
                    metrics: source
                        .definition
                        .values
                        .iter()
                        .map(|(metric_id, metric)| {
                            let state = source.state.metrics.get(metric_id);
                            let runtime = source.metric_switches.get(metric_id);
                            MetricSnapshot {
                                id: metric_id.clone(),
                                name: metric.name.clone(),
                                capsule_text: render_capsule_text(
                                    metric.capsule_text.as_deref(),
                                    state
                                        .and_then(|state| state.formatted.as_deref())
                                        .unwrap_or("—"),
                                ),
                                value_path: metric.value.path.clone(),
                                value: state.and_then(|state| state.value),
                                last_error: state.and_then(|state| state.last_error.clone()),
                                formatted: state.and_then(|state| state.formatted.clone()),
                                pending_delta: state.map_or(0.0, |state| state.pending_delta),
                                has_alert: metric.alert.is_some(),
                                alert_status: metric_alert_diagnostic(source, metric_id, now_ms),
                                alert_interval_ms: runtime
                                    .map_or(DEFAULT_MIN_ALERT_INTERVAL_MS, |runtime| {
                                        runtime.alert_interval_ms
                                    }),
                            }
                        })
                        .collect(),
                    value: source.state.value,
                    formatted: source.state.formatted.clone(),
                    updated_ms: source.state.updated_ms,
                    last_request_ms: source.state.last_request_ms,
                    last_alert_ms: source.state.last_alert_ms,
                    alert_status,
                    last_error: source.state.last_error.clone(),
                    http_status: source.state.http_status,
                    in_flight: source.in_flight.is_some(),
                    icon_warning: source.icon_warning.clone(),
                    storage_error: self.storage_error().map(ToOwned::to_owned),
                }
            })
            .collect()
    }

    pub fn capsule_views(&self) -> Vec<CapsuleView> {
        let mut views = Vec::new();
        for (id, source) in &self.sources {
            if !source.config.enabled {
                continue;
            }
            if source.definition.is_multi() {
                for (metric_id, metric) in &source.definition.values {
                    if !source
                        .metric_switches
                        .get(metric_id)
                        .is_some_and(|switch| switch.capsule)
                    {
                        continue;
                    }
                    if let Ok(capsule) = metric_capsule_id(id, metric_id) {
                        let formatted = source
                            .state
                            .metrics
                            .get(metric_id)
                            .and_then(|state| state.formatted.as_deref())
                            .unwrap_or("—");
                        let text = render_capsule_text(metric.capsule_text.as_deref(), formatted);
                        views.push(capsule_view_for(
                            source,
                            capsule,
                            &text,
                            format!("{} {}", source_display_name(source), metric.name),
                            metric.capsule_layout,
                        ));
                    }
                }
            } else if source.capsule {
                if let Ok(capsule) = capsule_id(id) {
                    let text = render_capsule_text(
                        source.definition.capsule_text.as_deref(),
                        source.state.formatted.as_deref().unwrap_or("—"),
                    );
                    views.push(capsule_view_for(
                        source,
                        capsule,
                        &text,
                        source_display_name(source),
                        source.definition.capsule_layout,
                    ));
                }
            }
        }
        views
    }

    pub fn register_icons(&mut self, context: &egui::Context) {
        for (id, source) in &mut self.sources {
            let Some(icon) = &source.definition.icon else {
                continue;
            };
            let signature = icon_hash(source.definition.icon.as_ref());
            if self
                .registered_icons
                .get(id)
                .is_some_and(|(previous, _)| *previous == signature)
            {
                continue;
            }
            let key = format!("datasource-icon/{id}/{signature}");
            let previous_key = self
                .registered_icons
                .get(id)
                .and_then(|(_, key)| key.clone());
            match decode_icon(context, &key, icon) {
                Ok(texture) => {
                    source.icon_warning = None;
                    if let Some(previous_key) = previous_key.filter(|old| old != &key) {
                        self.icon_textures.remove(&previous_key);
                    }
                    self.registered_icons
                        .insert(id.clone(), (signature, Some(key.clone())));
                    self.icon_textures.insert(key, texture);
                }
                Err(error) => {
                    source.icon_warning = Some(error.clone());
                    self.registered_icons.insert(id.clone(), (signature, None));
                }
            }
        }
    }

    pub fn icon_texture(&self, id: &str) -> Option<&egui::TextureHandle> {
        let (_, key) = self.registered_icons.get(id)?;
        self.icon_textures.get(key.as_ref()?)
    }

    pub fn preview_icon(
        &self,
        context: &egui::Context,
        definition: &Definition,
    ) -> Option<egui::TextureHandle> {
        let icon = definition.icon.as_ref()?;
        let key = format!(
            "datasource-preview-icon/{}/{}",
            definition.id,
            icon_hash(Some(icon))
        );
        decode_icon(context, &key, icon).ok()
    }
}

pub(super) fn render_capsule_text(template: Option<&str>, formatted: &str) -> String {
    template.map_or_else(
        || formatted.to_owned(),
        |text| text.replace("${value}", formatted),
    )
}

fn capsule_view_for(
    source: &ManagedSource,
    id: ExtensionId,
    formatted: &str,
    tooltip: String,
    text_layout: CapsuleTextLayout,
) -> CapsuleView {
    let icon_key = format!(
        "datasource-icon/{}/{}",
        source.definition.id,
        icon_hash(source.definition.icon.as_ref())
    );
    let leading = if source.definition.icon.is_some() && source.icon_warning.is_none() {
        ViewNode::new(crate::contracts::view::Node::Image { asset: icon_key })
    } else {
        ViewNode::icon("chart", 18.0)
    };
    let text = ViewNode::text(
        formatted.to_owned(),
        TextStyle {
            font_size: FontSize::Relative(1.0833),
            font_weight: FontWeight::Bold,
            wrap: false,
            ..Default::default()
        },
    )
    .color(ColorSpec::PrimaryText);
    let content = if text_layout == CapsuleTextLayout::TwoLine {
        ViewNode::column(
            vec![
                ViewNode::text(
                    source_display_name(source),
                    TextStyle {
                        font_size: FontSize::Relative(0.88),
                        font_weight: FontWeight::Bold,
                        wrap: false,
                        ..Default::default()
                    },
                )
                .color(ColorSpec::SecondaryText),
                text,
            ],
            crate::contracts::view::Flow {
                gap: Some(0.0),
                ..Default::default()
            },
        )
    } else {
        text
    };
    let content = ViewNode::capsule(
        leading,
        content,
        CapsuleLayout {
            leading_size: [18.0, 18.0],
            gap: 5.0,
            content_size: crate::contracts::view::SizeSpec {
                width: crate::contracts::view::Size::Auto,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    CapsuleView {
        id: id.clone(),
        source_extension_id: id,
        content,
        visibility: Default::default(),
        min_width: 48.0,
        preferred_width: 78.0,
        fit_width: true,
        priority: 0,
        tooltip: Some(tooltip),
    }
}

fn icon_hash(icon: Option<&IconSpec>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    icon.hash(&mut hasher);
    hasher.finish()
}

impl std::hash::Hash for IconSpec {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.mime.hash(state);
        self.base64.hash(state);
    }
}

fn decode_icon(
    context: &egui::Context,
    key: &str,
    icon: &IconSpec,
) -> Result<egui::TextureHandle, String> {
    let bytes = STANDARD
        .decode(icon.base64.trim())
        .map_err(|_| "图标 Base64 无法解码".to_owned())?;
    if bytes.len() > MAX_ICON_BYTES {
        return Err("图标超过 1 MB".into());
    }
    let pixels = match icon.mime.as_str() {
        "image/png" | "image/webp" => {
            let image = image::load_from_memory(&bytes).map_err(|_| "图片无法解码".to_owned())?;
            let (width, height) = image.dimensions();
            if u64::from(width) * u64::from(height) > MAX_ICON_PIXELS
                || width > 2048
                || height > 2048
            {
                return Err("图标像素数量超过限制".into());
            }
            egui::ColorImage::from_rgba_unmultiplied(
                [width as usize, height as usize],
                image.to_rgba8().as_raw(),
            )
        }
        "image/svg+xml" => {
            let source = std::str::from_utf8(&bytes).map_err(|_| "SVG 不是 UTF-8".to_owned())?;
            let lower = source.to_ascii_lowercase();
            if lower.contains("<text") {
                return Err("SVG 图标不能使用 <text>，文字不会被渲染".into());
            }
            if source.len() > 64_000
                || [
                    "<script",
                    "<foreignobject",
                    "href=",
                    "xlink:",
                    "url(",
                    "@import",
                    "<!doctype",
                    "<!entity",
                ]
                .iter()
                .any(|marker| lower.contains(marker))
            {
                return Err("SVG 含有不允许的主动内容或外部资源".into());
            }
            egui_extras::image::load_svg_bytes_with_size(
                &bytes,
                Some(egui::SizeHint::Size(128, 128)),
            )
            .map_err(|_| "SVG 无法安全渲染".to_owned())?
        }
        _ => return Err("图标 MIME 类型不受支持".into()),
    };
    if pixels.size[0] > 2048
        || pixels.size[1] > 2048
        || pixels.size[0] * pixels.size[1] > MAX_ICON_PIXELS as usize
    {
        return Err("图标渲染尺寸超过限制".into());
    }
    let texture = context.load_texture(key, pixels, egui::TextureOptions::LINEAR);
    crate::ui::renderer::register_image(context, key, texture.clone());
    Ok(texture)
}

pub(super) fn validate_icon_data(icon: &IconSpec) -> Result<(), String> {
    let bytes = STANDARD
        .decode(icon.base64.trim())
        .map_err(|_| "图标 Base64 无法解码".to_owned())?;
    if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES {
        return Err("图标数据为空或超过 1 MB".into());
    }
    match icon.mime.as_str() {
        "image/png" | "image/webp" => {
            let image = image::load_from_memory(&bytes).map_err(|_| "图片无法解码".to_owned())?;
            let (width, height) = image.dimensions();
            if u64::from(width) * u64::from(height) > MAX_ICON_PIXELS
                || width > 2048
                || height > 2048
            {
                return Err("图标像素数量超过限制".into());
            }
        }
        "image/svg+xml" => {
            let source = std::str::from_utf8(&bytes).map_err(|_| "SVG 不是 UTF-8".to_owned())?;
            let lower = source.to_ascii_lowercase();
            if lower.contains("<text") {
                return Err("SVG 图标不能使用 <text>，文字不会被渲染".into());
            }
            if source.len() > 64_000
                || !lower.contains("<svg")
                || [
                    "<script",
                    "<foreignobject",
                    "href=",
                    "xlink:",
                    "url(",
                    "@import",
                    "<!doctype",
                    "<!entity",
                ]
                .iter()
                .any(|marker| lower.contains(marker))
            {
                return Err("SVG 无效，含主动内容或外部资源".into());
            }
        }
        _ => return Err("图标 MIME 类型不受支持".into()),
    }
    Ok(())
}
