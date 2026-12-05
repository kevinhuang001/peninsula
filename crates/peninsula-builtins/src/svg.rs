use peninsula_contracts::view::RasterImage;
use resvg::tiny_skia::{IntSize, Pixmap};
use resvg::usvg::{Options, Tree, TreeParsing};

pub(crate) fn rasterize(bytes: &[u8], limit: u32) -> Option<RasterImage> {
    let mut source = Tree::from_data(bytes, &Options::default()).ok()?;
    let size = source
        .size
        .to_int_size()
        .scale_to(IntSize::from_wh(limit, limit)?);
    let mut image = Pixmap::new(size.width(), size.height())?;
    source.size = size.to_size();
    resvg::Tree::from_usvg(&source).render(Default::default(), &mut image.as_mut());
    Some(RasterImage {
        size: [
            u16::try_from(size.width()).ok()?,
            u16::try_from(size.height()).ok()?,
        ],
        rgba: image
            .pixels()
            .iter()
            .flat_map(|pixel| {
                let color = pixel.demultiply();
                [color.red(), color.green(), color.blue(), color.alpha()]
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_svg_without_distorting_aspect_ratio_or_premultiplying_output() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect width="200" height="100" fill="red" opacity="0.5"/></svg>"#;
        let image = rasterize(svg, 32).unwrap();
        assert_eq!(image.size, [32, 16]);
        assert_eq!(image.rgba.len(), 32 * 16 * 4);
        assert_eq!(&image.rgba[..4], [255, 0, 0, 128]);
    }
}
