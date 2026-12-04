use base64::{engine::general_purpose::STANDARD, Engine};
use eframe::egui;
use image::GenericImageView;
use peninsula_core::datasource::{DataSourceManager, Definition, IconSpec};
use peninsula_ui::renderer;
use std::collections::HashMap;

const MAX_ICON_BYTES: usize = 1_000_000;
const MAX_ICON_PIXELS: u64 = 1_000_000;

#[derive(Default)]
pub(in crate::app) struct DataSourceIcons {
    revision: Option<u64>,
    entries: HashMap<String, IconEntry>,
}

struct IconEntry {
    asset: String,
    result: Result<(), String>,
}

impl DataSourceIcons {
    pub(in crate::app) fn sync(
        &mut self,
        context: &egui::Context,
        manager: &mut DataSourceManager,
    ) {
        let revision = manager.definition_revision();
        if self.revision == Some(revision) {
            return;
        }
        let mut previous = std::mem::take(&mut self.entries);
        let mut results = Vec::new();
        for (id, icon) in manager.icon_specs() {
            let asset = icon.asset_key(id);
            let entry = match previous.remove(id) {
                Some(entry) if entry.asset == asset => entry,
                replaced => {
                    if let Some(old) = replaced {
                        renderer::unregister_image(context, &old.asset);
                    }
                    let result = decode_icon(context, &asset, icon).map(|texture| {
                        renderer::register_image(context, &asset, texture);
                    });
                    IconEntry { asset, result }
                }
            };
            results.push((id.to_owned(), entry.result.clone()));
            self.entries.insert(id.to_owned(), entry);
        }
        for removed in previous.into_values() {
            renderer::unregister_image(context, &removed.asset);
        }
        for (id, result) in results {
            manager.report_icon_result(&id, result);
        }
        self.revision = Some(revision);
    }
}

pub(super) fn preview_icon(
    context: &egui::Context,
    definition: &Definition,
) -> Option<egui::TextureHandle> {
    let icon = definition.icon.as_ref()?;
    let asset = format!("preview/{}", icon.asset_key(&definition.id));
    decode_icon(context, &asset, icon).ok()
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
    Ok(texture)
}
