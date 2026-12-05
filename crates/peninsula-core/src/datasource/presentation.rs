use super::alerts::{alert_diagnostic, metric_alert_diagnostic};
use super::{
    capsule_id, metric_capsule_id, source_display_name, CapsuleTextLayout, DataSourceManager,
    IconSpec, ManagedSource,
};
use super::{timestamp_ms, InputDefinition, DEFAULT_MIN_ALERT_INTERVAL_MS};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::GenericImageView;
use peninsula_contracts::view::{CapsuleLayout, ColorSpec, FontSize, FontWeight, TextStyle};
use peninsula_contracts::{CapsuleView, ExtensionId, ViewNode};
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
    pub icon_asset: Option<String>,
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
                    icon_asset: source.icon_asset(),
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
    let leading = source.icon_asset().map_or_else(
        || ViewNode::icon("chart", 18.0),
        |asset| ViewNode::new(peninsula_contracts::view::Node::Image { asset }),
    );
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
            peninsula_contracts::view::Flow {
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
            content_size: peninsula_contracts::view::SizeSpec {
                width: peninsula_contracts::view::Size::Auto,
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

impl ManagedSource {
    fn icon_asset(&self) -> Option<String> {
        let icon = self.definition.icon.as_ref()?;
        self.icon_warning
            .is_none()
            .then(|| icon.asset_key(&self.definition.id))
    }
}

impl IconSpec {
    pub fn asset_key(&self, source: &str) -> String {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.mime.hash(&mut hasher);
        self.base64.hash(&mut hasher);
        format!("datasource-icon/{source}/{}", hasher.finish())
    }
}

impl DataSourceManager {
    pub fn catalog_revision(&self) -> u64 {
        self.catalog_revision
    }

    pub fn definition_revision(&self) -> u64 {
        self.definition_revision
    }

    pub fn icon_specs(&self) -> impl Iterator<Item = (&str, &IconSpec)> {
        self.sources.iter().filter_map(|(id, source)| {
            source
                .definition
                .icon
                .as_ref()
                .map(|icon| (id.as_str(), icon))
        })
    }

    pub fn report_icon_result(&mut self, id: &str, result: Result<(), String>) {
        if let Some(source) = self.sources.get_mut(id) {
            source.icon_warning = result.err();
        }
    }
}
