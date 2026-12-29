use pdfium_render::prelude::{PdfPage, PdfRenderConfig};
use rustyview_core::{Error, Result};
use serde::Serialize;

/// Word bounds relative to the visible, already rotated page.
#[derive(Debug, Serialize)]
pub struct TextRun {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub angle: i32,
}

pub(crate) fn extract(page: &PdfPage<'_>) -> Result<Vec<TextRun>> {
    let text = page.text().map_err(|e| Error::Text(e.to_string()))?;
    let rotation = page
        .rotation()
        .map_err(|e| Error::Text(e.to_string()))?
        .as_degrees();
    // PageToDevice accounts for crop box offsets and intrinsic page rotation.
    let config = PdfRenderConfig::new().set_target_size(10000, 10000);
    let point = |x, y| {
        page.points_to_pixels(x, y, &config)
            .map_err(|e| Error::Text(e.to_string()))
    };
    let mut runs: Vec<TextRun> = Vec::new();
    let mut word = false;
    for glyph in text.chars().iter() {
        let Some(ch) = glyph.unicode_char() else {
            continue;
        };
        if ch == '\0' || ch == '\r' {
            continue;
        }
        if ch.is_whitespace() {
            if let Some(last) = runs.last_mut() {
                last.text.push(if ch == '\n' { '\n' } else { ' ' })
            }
            word = false;
            continue;
        }
        let Ok(rect) = glyph.loose_bounds().or_else(|_| glyph.tight_bounds()) else {
            continue;
        };
        let (x1, y1) = point(rect.left(), rect.bottom())?;
        let (x2, y2) = point(rect.right(), rect.top())?;
        let x = x1.min(x2) as f32 / 10000.;
        let y = y1.min(y2) as f32 / 10000.;
        let w = x1.abs_diff(x2) as f32 / 10000.;
        let h = y1.abs_diff(y2) as f32 / 10000.;
        let angle =
            ((rotation - glyph.angle_degrees().unwrap_or(0.0)).round() as i32).rem_euclid(360);
        if let Some(last) = runs.last_mut().filter(|r| word && r.angle == angle) {
            last.text.push(ch);
            last.w = (last.x + last.w).max(x + w) - last.x.min(x);
            last.h = (last.y + last.h).max(y + h) - last.y.min(y);
            last.x = last.x.min(x);
            last.y = last.y.min(y);
        } else {
            runs.push(TextRun {
                text: ch.to_string(),
                x,
                y,
                w,
                h,
                angle,
            });
        }
        word = true;
    }
    Ok(runs)
}
