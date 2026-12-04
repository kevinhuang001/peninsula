use super::*;

fn font_size(ui: &Ui, style: TextStyle) -> f32 {
    Typography::size(ui.ctx(), style.font_size)
}

pub(super) fn galley(
    ui: &Ui,
    text: &str,
    style: TextStyle,
    width: f32,
    elide: bool,
) -> Arc<egui::Galley> {
    use egui::text::{LayoutJob, TextFormat};
    let bold = style.font_weight == FontWeight::Bold;
    let mut job = LayoutJob::single_section(
        text.into(),
        TextFormat {
            font_id: FontId::new(
                font_size(ui, style),
                if style.monospace {
                    FontFamily::Monospace
                } else {
                    FontFamily::Proportional
                },
            ),
            color: Color32::PLACEHOLDER,
            extra_letter_spacing: if bold { 0.25 } else { 0.0 },
            line_height: style.line_height.map(point).filter(|v| *v > 0.0),
            ..Default::default()
        },
    );
    if style.wrap || elide {
        job.wrap.max_width = width.max(1.0);
    }
    if let Some(max_lines) = style.max_lines.filter(|_| style.wrap) {
        job.wrap.max_rows = max_lines.max(1);
    }
    if elide && !style.wrap {
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
    }
    job.halign = match style.align {
        Align::Start | Align::Stretch => egui::Align::LEFT,
        Align::Center => egui::Align::Center,
        Align::End => egui::Align::RIGHT,
    };
    ui.fonts(|fonts| fonts.layout_job(job))
}

pub(super) fn table_header_style() -> TextStyle {
    TextStyle {
        font_size: FontSize::Small,
        font_weight: FontWeight::Bold,
        align: Align::Start,
        ..TextStyle::default()
    }
}

pub(in crate::ui::renderer) fn table_header_width(ui: &Ui, title: &str) -> f32 {
    galley(ui, title, table_header_style(), f32::INFINITY, false)
        .size()
        .x
}

pub(super) fn text(ui: &Ui, rect: Rect, value: &str, style: TextStyle, color: Color32) {
    if value.is_empty() || !rect.is_positive() {
        return;
    }
    let galley = galley(ui, value, style, rect.width(), true);
    let size = galley.size();
    let at = anchor(rect, size, [style.align, Align::Center])
        - vec2(galley.rect.left(), galley.rect.top());
    let painter = ui.painter().with_clip_rect(rect);
    if style.font_weight == FontWeight::Bold {
        painter.galley(at + vec2(0.4, 0.0), galley.clone(), color);
    }
    painter.galley(at, galley, color);
}
