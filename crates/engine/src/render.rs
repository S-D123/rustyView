use crate::RgbaImage;
use pdfium_render::prelude::PdfPage;
use rustyview_core::{Error, PageInfo, Result};

pub(crate) fn info(page: &PdfPage<'_>) -> Result<PageInfo> {
    PageInfo::new(page.width().value, page.height().value)
}

fn dimensions(size: PageInfo, scale: f32) -> Result<(u32, u32)> {
    if !scale.is_finite() || scale <= 0. {
        return Err(Error::InvalidScale);
    }
    let width = (size.width * scale).round().max(1.) as u32;
    let height = (size.height * scale).round().max(1.) as u32;
    // Bound both native bitmap allocation and the owned RGBA copy.
    if width > 16384 || height > 16384 || width * height > 16_777_216 {
        return Err(Error::ImageTooLarge);
    }
    Ok((width, height))
}

pub(crate) fn render_page(page: &PdfPage<'_>, scale: f32) -> Result<RgbaImage> {
    let (width, height) = dimensions(info(page)?, scale)?;
    let bitmap = page
        .render(width as i32, height as i32, None)
        .map_err(|e| Error::Render(e.to_string()))?;
    let pixels = bitmap.as_rgba_bytes();
    if pixels.len() != (width * height * 4) as usize {
        return Err(Error::Render("Unexpected pixel buffer length".into()));
    }
    Ok(RgbaImage {
        width,
        height,
        pixels,
    })
}

#[test]
fn scale_is_checked_before_allocating() {
    let size = PageInfo::new(420., 560.).unwrap();
    for scale in [0., -1., f32::NAN, f32::INFINITY] {
        assert!(matches!(dimensions(size, scale), Err(Error::InvalidScale)));
    }
    for scale in [10., f32::MAX] {
        assert!(matches!(dimensions(size, scale), Err(Error::ImageTooLarge)));
    }
    assert_eq!(dimensions(size, 0.5).unwrap(), (210, 280));
}
