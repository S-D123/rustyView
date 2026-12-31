use crate::*;
use lopdf::{
    content::{Content, Operation},
    dictionary, Document, Object, Stream,
};
use std::io::Cursor;
pub fn raster(doc: &mut OpenDocument, i: u32, limit: f32) -> Result<image::DynamicImage> {
    let size = doc.page_info(i)?;
    let b = doc.render_page(i, limit / size.width.max(size.height))?;
    Ok(image::DynamicImage::ImageRgba8(
        image::RgbaImage::from_raw(b.width, b.height, b.pixels).ok_or("Invalid bitmap")?,
    ))
}
pub fn encode(im: &image::DynamicImage, fmt: &str) -> Result<Vec<u8>> {
    let mut data = Cursor::new(Vec::new());
    if fmt != "pdf" {
        let kind = image::ImageFormat::from_extension(fmt).ok_or("Unsupported format")?;
        if fmt == "jpg" {
            im.to_rgb8().write_to(&mut data, kind)?
        } else {
            im.write_to(&mut data, kind)?
        }
    } else {
        let mut doc = Document::with_version("1.5");
        let pages = doc.new_object_id();
        let (w, h) = (im.width(), im.height());
        let mut stream = Stream::new(
            dictionary! {"Type"=>"XObject","Subtype"=>"Image","Width"=>w,"Height"=>h,"ColorSpace"=>"DeviceRGB","BitsPerComponent"=>8},
            im.to_rgb8().into_raw(),
        );
        stream.compress()?;
        let img = doc.add_object(stream);
        let content = doc.add_object(Stream::new(
            dictionary! {},
            format!("q {w} 0 0 {h} 0 0 cm /Im Do Q").into_bytes(),
        ));
        let page=doc.add_object(dictionary!{"Type"=>"Page","Parent"=>pages,"MediaBox"=>vec![0.into(),0.into(),w.into(),h.into()],"Resources"=>dictionary!{"XObject"=>dictionary!{"Im"=>img}},"Contents"=>content});
        doc.objects.insert(
            pages,
            dictionary! {"Type"=>"Pages","Kids"=>vec![page.into()],"Count"=>1}.into(),
        );
        let root = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages});
        doc.trailer.set("Root", root);
        doc.save_to(&mut data)?;
    }
    Ok(data.into_inner())
}

pub fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut f = tempfile::NamedTempFile::new_in(path.parent().ok_or("Choose a folder")?)?;
    f.write_all(bytes)?;
    f.as_file().sync_all()?;
    f.persist_noclobber(path)?;
    Ok(())
}

#[test]
fn image_formats() {
    let im = image::DynamicImage::new_rgb8(16, 12);
    for fmt in ["jpg", "png", "webp"] {
        assert_eq!(
            image::load_from_memory(&encode(&im, fmt).unwrap())
                .unwrap()
                .width(),
            16
        );
    }
    let pdf = Document::load_mem(&encode(&im, "pdf").unwrap()).unwrap();
    assert_eq!(pdf.get_pages().len(), 1);
}
use lopdf::{Dictionary, ObjectId};
#[derive(Clone, PartialEq)]
pub struct Field {
    pub name: String,
    pub value: String,
    pub original: String,
    pub choices: Vec<String>,
    pub button: bool,
}
fn widgets(d: &Dictionary) -> Vec<ObjectId> {
    d.get(b"Kids")
        .and_then(Object::as_array)
        .map(|a| a.iter().filter_map(|o| o.as_reference().ok()).collect())
        .unwrap_or_default()
}
fn states<'a>(doc: &'a Document, d: &'a Dictionary) -> Option<&'a Dictionary> {
    d.get_deref(b"AP", doc)
        .ok()?
        .as_dict()
        .ok()?
        .get_deref(b"N", doc)
        .ok()?
        .as_dict()
        .ok()
}
pub fn fields(data: &[u8]) -> Result<Vec<Field>> {
    let doc = Document::load_mem(data)?;
    let Ok(form) = doc.catalog()?.get_deref(b"AcroForm", &doc) else {
        return Ok(vec![]);
    };
    let form = form.as_dict()?;
    if form.has(b"XFA") {
        return Err("XFA forms are unsupported".into());
    }
    let mut out = vec![];
    for o in doc.objects.values() {
        let Ok(d) = o.as_dict() else { continue };
        let (Ok(t), Ok(name)) = (
            d.get(b"FT").and_then(Object::as_name),
            d.get(b"T").and_then(lopdf::decode_text_string),
        ) else {
            continue;
        };
        let flags = d.get(b"Ff").and_then(Object::as_i64).unwrap_or(0);
        if flags & (1 | 8192 | 65536) != 0 || !matches!(t, b"Tx" | b"Btn" | b"Ch") {
            continue;
        }
        let button = t == b"Btn";
        let mut choices = vec![];
        if button {
            choices.push("Off".into());
            for item in std::iter::once(d).chain(
                widgets(d)
                    .into_iter()
                    .filter_map(|id| doc.get_dictionary(id).ok()),
            ) {
                if let Some(s) = states(&doc, item) {
                    for (key, _) in s.iter() {
                        let v = String::from_utf8_lossy(key).to_string();
                        if !choices.contains(&v) {
                            choices.push(v)
                        }
                    }
                }
            }
            if choices.len() < 2 {
                continue;
            }
        } else if t == b"Ch" {
            if let Ok(opts) = d.get(b"Opt").and_then(Object::as_array) {
                for o in opts {
                    if let Ok(v) = lopdf::decode_text_string(
                        o.as_array().ok().and_then(|x| x.first()).unwrap_or(o),
                    ) {
                        choices.push(v)
                    }
                }
            }
        }
        let value = d
            .get(b"V")
            .map(|v| {
                if let Ok(n) = v.as_name() {
                    String::from_utf8_lossy(n).into_owned()
                } else {
                    lopdf::decode_text_string(v).unwrap_or_default()
                }
            })
            .unwrap_or_else(|_| if button { "Off".into() } else { String::new() });
        if out.iter().any(|f: &Field| f.name == name) {
            return Err("Duplicate field names are unsupported".into());
        }
        out.push(Field {
            name,
            value: value.clone(),
            original: value,
            choices,
            button,
        });
    }
    Ok(out)
}
fn fill(doc: &mut Document, fields: &[Field]) -> Result<()> {
    for field in fields.iter().filter(|f| f.value != f.original) {
        let id = doc
            .objects
            .iter()
            .find_map(|(id, o)| {
                let d = o.as_dict().ok()?;
                (d.has(b"FT")
                    && d.get(b"T")
                        .and_then(lopdf::decode_text_string)
                        .ok()
                        .as_ref()
                        == Some(&field.name))
                .then_some(*id)
            })
            .ok_or("Form no longer matches the page list")?;
        let d = doc.get_dictionary_mut(id)?;
        let mut kids = widgets(d);
        if kids.is_empty() {
            kids.push(id)
        }
        d.set(
            "V",
            if field.button {
                Object::Name(field.value.as_bytes().to_vec())
            } else {
                lopdf::text_string(&field.value)
            },
        );
        d.remove(b"I");
        for kid in kids {
            if field.button {
                let on = states(doc, doc.get_dictionary(kid)?)
                    .is_some_and(|s| s.has(field.value.as_bytes()));
                doc.get_dictionary_mut(kid)?
                    .set("AS", if on { field.value.as_str() } else { "Off" });
            } else {
                let rect = coords(doc.get_dictionary(kid)?.get(b"Rect")?)?;
                let (w, h) = ((rect[2] - rect[0]).abs(), (rect[3] - rect[1]).abs());
                let size = (h * 0.65)
                    .min(13.)
                    .min(w / (0.6 * field.value.len().max(1) as f32));
                let ap = appearance(
                    doc,
                    [0., 0., w, h],
                    label(&field.value, 2., (h - size) * 0.5, size)?,
                );
                doc.get_dictionary_mut(kid)?
                    .set("AP", dictionary! {"N"=>ap});
            }
        }
    }
    Ok(())
}
fn coords(o: &Object) -> Result<[f32; 4]> {
    let a = o.as_array()?;
    if a.len() != 4 {
        return Err("Invalid PDF bounds".into());
    }
    Ok([
        a[0].as_float()?,
        a[1].as_float()?,
        a[2].as_float()?,
        a[3].as_float()?,
    ])
}
fn inherited<'a>(doc: &'a Document, mut id: ObjectId, key: &[u8]) -> Option<&'a Object> {
    for _ in 0..64 {
        let d = doc.get_dictionary(id).ok()?;
        if let Ok(v) = d.get_deref(key, doc) {
            return Some(v);
        }
        id = d.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}
fn label(s: &str, x: f32, y: f32, size: f32) -> Result<Vec<u8>> {
    if !s.is_ascii() {
        return Err("Text annotations and fields require ASCII characters".into());
    }
    Ok(Content {
        operations: vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F".into(), size.into()]),
            Operation::new("Td", vec![x.into(), y.into()]),
            Operation::new("Tj", vec![Object::string_literal(s)]),
            Operation::new("ET", vec![]),
        ],
    }
    .encode()?)
}
fn appearance(doc: &mut Document, b: [f32; 4], data: Vec<u8>) -> ObjectId {
    let font = dictionary! {"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica"};
    let gs = dictionary! {"Type"=>"ExtGState","ca"=>0.4,"BM"=>"Multiply"};
    doc.add_object(Stream::new(dictionary!{"Type"=>"XObject","Subtype"=>"Form","BBox"=>nums(b),"Resources"=>dictionary!{"Font"=>dictionary!{"F"=>font},"ExtGState"=>dictionary!{"G"=>gs}}},data))
}
fn nums(a: impl IntoIterator<Item = f32>) -> Vec<Object> {
    a.into_iter().map(Object::from).collect()
}
pub fn annotate(data: Vec<u8>, pages: &[Page], fields: &[Field]) -> Result<Vec<u8>> {
    if pages.iter().all(|p| p.marks.is_empty()) && fields.iter().all(|f| f.original == f.value) {
        return Ok(data);
    }
    let mut doc = Document::load_mem(&data)?;
    fill(&mut doc, fields)?;
    for (id, page) in doc.get_pages().into_values().zip(pages) {
        if page.marks.is_empty() {
            continue;
        }
        let [l, b, r, t] = coords(
            inherited(&doc, id, b"CropBox")
                .or_else(|| inherited(&doc, id, b"MediaBox"))
                .ok_or("Missing page size")?,
        )?;
        let turn = inherited(&doc, id, b"Rotate")
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0)
            .rem_euclid(360)
            / 90;
        let mut annots = doc
            .get_dictionary(id)?
            .get_deref(b"Annots", &doc)
            .and_then(Object::as_array)
            .cloned()
            .unwrap_or_default();
        for mark in &page.marks {
            let points = mark
                .points
                .iter()
                .map(|&[mut x, mut y]| {
                    for _ in 0..turn {
                        (x, y) = (y, 1. - x)
                    }
                    [l + x * (r - l), t - y * (t - b)]
                })
                .collect::<Vec<_>>();
            let Some(&[x, y]) = points.first() else {
                continue;
            };
            let mut bounds = [x, y, x, y];
            for &[a, c] in &points {
                bounds = [
                    bounds[0].min(a),
                    bounds[1].min(c),
                    bounds[2].max(a),
                    bounds[3].max(c),
                ]
            }
            let mut d = dictionary! {"Type"=>"Annot","F"=>4};
            let data = match mark.tool {
                Tool::Highlight => {
                    let [a, c, u, v] = bounds;
                    d.set("Subtype", "Highlight");
                    d.set("QuadPoints", nums([a, v, u, v, a, c, u, c]));
                    format!("/G gs 1 0.82 0 rg {a} {c} {} {} re f", u - a, v - c).into_bytes()
                }
                Tool::Text => {
                    d.set("Subtype", "FreeText");
                    d.set("Contents", Object::string_literal(mark.label.clone()));
                    d.set("DA", Object::string_literal("/F 14 Tf 0 g"));
                    bounds = [x, y - 4., x + mark.label.len() as f32 * 14., y + 16.];
                    label(&mark.label, x, y, 14.)?
                }
                _ => {
                    d.set("Subtype", "Ink");
                    d.set(
                        "InkList",
                        vec![Object::Array(nums(points.iter().flatten().copied()))],
                    );
                    let mut s = format!("0.08 0.25 0.76 RG 2 w 1 J 1 j {x} {y} m ");
                    for [a, c] in points {
                        s += &format!("{a} {c} l ")
                    }
                    s.push('S');
                    s.into_bytes()
                }
            };
            bounds = [
                bounds[0] - 2.,
                bounds[1] - 2.,
                bounds[2] + 2.,
                bounds[3] + 2.,
            ];
            d.set("Rect", nums(bounds));
            d.set("AP", dictionary! {"N"=>appearance(&mut doc,bounds,data)});
            annots.push(doc.add_object(d).into());
        }
        doc.get_dictionary_mut(id)?.set("Annots", annots);
    }
    let mut result = vec![];
    doc.save_to(&mut result)?;
    Ok(result)
}
#[test]
fn form_round_trip() -> Result<()> {
    let mut pdf = Document::load_mem(&encode(&image::DynamicImage::new_rgb8(100, 100), "pdf")?)?;
    let widget=pdf.add_object(dictionary!{"FT"=>"Tx","T"=>Object::string_literal("Name"),"Rect"=>nums([0.,0.,90.,15.]),"Subtype"=>"Widget"});
    pdf.catalog_mut()?.set(
        "AcroForm",
        dictionary! {"Fields"=>vec![Object::Reference(widget)]},
    );
    let mut data = vec![];
    pdf.save_to(&mut data)?;
    let mut f = fields(&data)?;
    f[0].value = "Ada".into();
    let changed = annotate(data, &[], &f)?;
    assert_eq!(fields(&changed)?[0].value, "Ada");
    let saved = Document::load_mem(&changed)?;
    assert!(saved.get_dictionary(widget)?.has(b"AP"));
    Ok(())
}
