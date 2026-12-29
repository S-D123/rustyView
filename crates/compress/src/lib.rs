use image::DynamicImage;
use image::{codecs::jpeg::JpegEncoder, imageops::FilterType, ImageReader};
use lopdf::{Document, Object, Stream};
use std::io::{self, Cursor, Read};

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
    let masks: std::collections::HashSet<_> = doc
        .objects
        .values()
        .filter_map(|obj| obj.as_stream().ok())
        .flat_map(|stream| {
            [b"SMask".as_slice(), b"Mask"]
                .into_iter()
                .filter_map(|key| stream.dict.get(key).ok()?.as_reference().ok())
        })
        .collect();
    for (id, obj) in &mut doc.objects {
        if masks.contains(id) {
            continue;
        }
        if let Object::Stream(stream) = obj {
            recompress(stream, preset);
        }
    }
    doc.compress();
    let mut out = Vec::new();
    doc.save_modern(&mut out).map_err(io::Error::other)?;
    if out.len() >= pdf.len() {
        return Ok(pdf.to_vec());
    }
    Ok(out)
}

// Preserve masks, color profiles and unsupported encodings unchanged.
fn recompress(stream: &mut Stream, preset: Preset) -> Option<()> {
    let d = &stream.dict;
    if d.get(b"Subtype").ok()?.as_name().ok()? != b"Image"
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
    let gray = match d.get(b"ColorSpace").ok()?.as_name().ok()? {
        b"DeviceRGB" => false,
        b"DeviceGray" => true,
        _ => return None,
    };
    let filters = if d.has(b"Filter") {
        stream.filters().ok()?
    } else {
        vec![]
    };
    let decoded;
    let (filter, data) = match filters.as_slice() {
        [] => (b"".as_slice(), &stream.content),
        [filter] => (*filter, &stream.content),
        [b"ASCII85Decode", filter] if stream.content.len() <= 32_000_000 => {
            let mut wrapper = stream.clone();
            wrapper.dict.set("Filter", "ASCII85Decode");
            decoded = wrapper.decompressed_content().ok()?;
            (*filter, &decoded)
        }
        _ => return None,
    };
    let image = match filter {
        b"DCTDecode" => {
            let mut reader = ImageReader::with_format(Cursor::new(data), image::ImageFormat::Jpeg);
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(w);
            limits.max_image_height = Some(h);
            reader.limits(limits);
            let img = reader.decode().ok()?;
            if img.width() != w
                || img.height() != h
                || img.color()
                    != if gray {
                        image::ColorType::L8
                    } else {
                        image::ColorType::Rgb8
                    }
            {
                return None;
            }
            img
        }
        b"FlateDecode" | b"" if !matches!(preset, Preset::HighQuality) => {
            let len = (w * h) as usize * if gray { 1 } else { 3 };
            let pixels = if filter.is_empty() {
                if data.len() != len {
                    return None;
                }
                data.clone()
            } else {
                // Bound inflation even when the stream lies about its dimensions.
                let mut inflated = Vec::new();
                flate2::read::ZlibDecoder::new(data.as_slice())
                    .take(len as u64 + 1)
                    .read_to_end(&mut inflated)
                    .ok()?;
                if inflated.len() != len {
                    return None;
                }
                inflated
            };
            if gray {
                DynamicImage::ImageLuma8(image::GrayImage::from_raw(w, h, pixels)?)
            } else {
                DynamicImage::ImageRgb8(image::RgbImage::from_raw(w, h, pixels)?)
            }
        }
        _ => return None,
    };
    let (edge, quality) = match preset {
        Preset::Small => (1050, 38),
        Preset::Balanced => (1680, 65),
        Preset::HighQuality => (4096, 92),
    };
    let image = if w.max(h) > edge {
        image.resize(edge, edge, FilterType::Triangle)
    } else {
        image
    };
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, quality)
        .encode_image(&image)
        .ok()?;
    if filter == b"DCTDecode" && data.len() < bytes.len() && data.len() < stream.content.len() {
        bytes = data.clone();
    }
    if bytes.len() >= stream.content.len() {
        return None;
    }
    stream.dict.set("Width", image.width() as i64);
    stream.dict.set("Height", image.height() as i64);
    stream.dict.set("Filter", "DCTDecode");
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

#[test]
fn compresses_flate_scans_without_changing_masks() {
    use lopdf::dictionary;
    let pixels = (0..256 * 256).map(|n| (n * (n / 256)) as u8).collect();
    let mut scan = Stream::new(
        dictionary! {
            "Subtype"=>"Image","ColorSpace"=>"DeviceGray","BitsPerComponent"=>8,"Width"=>256,"Height"=>256
        },
        pixels,
    );
    scan.compress().unwrap();
    let before = scan.content.len();
    let mut masked = scan.clone();
    masked.dict.set("SMask", (42, 0));
    assert!(recompress(&mut masked, Preset::Small).is_none());
    recompress(&mut scan, Preset::Small).unwrap();
    assert!(scan.content.len() < before);
    assert_eq!(
        scan.dict.get(b"Filter").unwrap().as_name().unwrap(),
        b"DCTDecode"
    );
    assert_eq!(image::load_from_memory(&scan.content).unwrap().width(), 256);
}

#[test]
fn sample_sizes_and_page_counts() {
    for (name, input) in [
        (
            "Design Systems",
            include_bytes!("../../../ui/public/samples/Design Systems.pdf").as_slice(),
        ),
        (
            "Alpine Journal",
            include_bytes!("../../../ui/public/samples/Alpine Journal.pdf").as_slice(),
        ),
    ] {
        let output = compress(input, Preset::Small).unwrap();
        println!("{name} {} -> {} bytes", input.len(), output.len());
        assert!(output.len() < input.len() * 9 / 10);
        assert_eq!(Document::load_mem(&output).unwrap().get_pages().len(), 4);
    }
}
