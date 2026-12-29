use image::{codecs::jpeg::JpegEncoder, imageops::FilterType, ImageReader};
use lopdf::{Document, Object, Stream};
use std::io::{self, Cursor};

#[derive(Clone, Copy)]
pub enum Preset {
    Small,
    Balanced,
    HighQuality,
}

pub fn compress(pdf: &[u8], preset: Preset) -> io::Result<Vec<u8>> {
    let mut doc = Document::load_mem(pdf).map_err(io::Error::other)?;
    if doc.is_encrypted()
        || doc
            .objects
            .values()
            .any(|obj| obj.as_dict().is_ok_and(|d| d.has(b"ByteRange")))
    {
        return Err(io::Error::other("Cannot compress signed or encrypted PDFs"));
    }
    doc.prune_objects();
    for obj in doc.objects.values_mut() {
        if let Object::Stream(stream) = obj {
            recompress(stream, preset);
        }
    }
    doc.compress();
    let mut out = Vec::new();
    doc.save_to(&mut out)?;
    if out.len() >= pdf.len() {
        return Ok(pdf.to_vec());
    }
    Ok(out)
}

// Preserve masks, color profiles and unsupported encodings unchanged.
fn recompress(stream: &mut Stream, preset: Preset) -> Option<()> {
    let d = &stream.dict;
    if d.get(b"Subtype").ok()?.as_name().ok()? != b"Image"
        || d.get(b"ColorSpace").ok()?.as_name().ok()? != b"DeviceRGB"
        || d.get(b"BitsPerComponent").ok()?.as_i64().ok()? != 8
        || [
            b"Mask".as_slice(),
            b"SMask",
            b"Decode",
            b"DecodeParms",
            b"ImageMask",
        ]
        .iter()
        .any(|k| d.has(k))
    {
        return None;
    }
    let w = u32::try_from(d.get(b"Width").ok()?.as_i64().ok()?).ok()?;
    let h = u32::try_from(d.get(b"Height").ok()?.as_i64().ok()?).ok()?;
    if !(4096..=32_000_000).contains(&w.checked_mul(h)?) {
        return None;
    }
    let image = match d.get(b"Filter").ok()?.as_name().ok()? {
        b"DCTDecode" => {
            let mut reader =
                ImageReader::with_format(Cursor::new(&stream.content), image::ImageFormat::Jpeg);
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(w);
            limits.max_image_height = Some(h);
            reader.limits(limits);
            let img = reader.decode().ok()?;
            if img.width() != w || img.height() != h || img.color() != image::ColorType::Rgb8 {
                return None;
            }
            img.into_rgb8()
        }
        _ => return None,
    };
    let (edge, quality) = match preset {
        Preset::Small => (1200, 50),
        Preset::Balanced => (2000, 75),
        Preset::HighQuality => (4096, 92),
    };
    let image = if w.max(h) > edge {
        let ratio = edge as f64 / w.max(h) as f64;
        image::imageops::resize(
            &image,
            ((w as f64 * ratio) as u32).max(1),
            ((h as f64 * ratio) as u32).max(1),
            FilterType::Triangle,
        )
    } else {
        image
    };
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, quality)
        .encode_image(&image)
        .ok()?;
    if bytes.len() >= stream.content.len() {
        return None;
    }
    stream.dict.set("Width", image.width() as i64);
    stream.dict.set("Height", image.height() as i64);
    stream.set_content(bytes);
    Some(())
}

#[test]
fn reduces_photo_size_and_preserves_pages() {
    let input = include_bytes!("../../../ui/public/samples/Design Systems.pdf");
    let mut pdf = Document::load_mem(input).unwrap();
    let photo = image::RgbImage::from_fn(500, 400, |x, y| {
        image::Rgb([x as u8, y as u8, (x * y) as u8])
    });
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, 99)
        .encode_image(&photo)
        .unwrap();
    use lopdf::dictionary;
    let id=pdf.add_object(Stream::new(dictionary!{"Subtype"=>"Image","ColorSpace"=>"DeviceRGB","BitsPerComponent"=>8,"Width"=>500,"Height"=>400,"Filter"=>"DCTDecode"},bytes));
    let first = pdf.get_pages()[&1];
    pdf.get_object_mut(first)
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set("TestImage", id);
    let mut input = Vec::new();
    pdf.save_to(&mut input).unwrap();
    let mut previous = 0;
    for p in [Preset::Small, Preset::Balanced, Preset::HighQuality] {
        let out = compress(&input, p).unwrap();
        assert!(out.len() < input.len() && out.len() > previous);
        previous = out.len();
        assert_eq!(Document::load_mem(&out).unwrap().get_pages().len(), 4);
    }
    assert!(compress(b"broken", Preset::Small).is_err());
}
