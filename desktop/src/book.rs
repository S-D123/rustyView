use crate::output::{encode, raster, write_new};
use crate::*;
use rustyview_engine::{Destination, PageRef, TextRun};
use std::collections::HashMap;

#[derive(Clone, Default)]
pub struct Plan {
    pub pages: Vec<Page>,
    pub fields: Vec<output::Field>,
}
#[derive(Clone)]
pub struct Page {
    pub source: usize,
    pub index: u32,
    pub turns: u8,
    pub marks: Vec<Mark>,
}
#[derive(Clone, Debug)]
pub struct Mark {
    pub tool: Tool,
    pub points: Vec<[f32; 2]>,
    pub label: String,
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Tool {
    #[default]
    Select,
    Highlight,
    Pen,
    Text,
    Signature,
    Eraser,
}
impl Page {
    fn list(source: usize, n: u32) -> impl Iterator<Item = Self> {
        (0..n).map(move |index| Self {
            source,
            index,
            turns: 0,
            marks: vec![],
        })
    }
    pub fn rotate(&mut self) {
        self.turns = (self.turns + 1) % 4;
        for m in &mut self.marks {
            for p in &mut m.points {
                *p = [1. - p[1], p[0]]
            }
        }
    }
}
pub struct Book {
    pub path: PathBuf,
    pub dest: Option<Destination>,
    pub docs: Vec<OpenDocument>,
    pub image: Option<image::DynamicImage>,
    pub plan: Plan,
    pub undo: Vec<Plan>,
    truncated: bool,
    pub preview: Option<OpenDocument>,
    pub redo: Vec<Plan>,
    pub at: usize,
    pub zoom: f32,
    pub invert: bool,
    pub jump: bool,
    pub textures: HashMap<(usize, u32, u8, bool, u32), TextureHandle>,
    pub words: HashMap<(usize, u32), Vec<TextRun>>,
    pub tool: Tool,
    pub draft: Vec<[f32; 2]>,
    pub label: String,
    pub selection: String,
    pub search: String,
    pub found: Vec<usize>,
    pub rail: bool,
    pub scroll: f32,
    pub pan: f32,
}
impl Book {
    pub fn open(worker: &PdfWorker, path: &Path, at: usize) -> Result<Self> {
        let path = path.canonicalize()?;
        let pdf = is_pdf(&path);
        let (docs, dest, image, n) = if pdf {
            let dest = Destination::new(path.clone())?;
            let doc = worker.open(&path)?;
            let n = doc.page_count();
            (vec![doc], Some(dest), None, n)
        } else {
            (vec![], None, Some(read_image(&path)?), 1)
        };
        Ok(Self {
            path,
            dest,
            docs,
            image,
            plan: Plan {
                pages: Page::list(0, n).collect(),
                fields: vec![],
            },
            at: at.min(n as usize - 1),
            undo: vec![],
            truncated: false,
            preview: None,
            redo: vec![],
            zoom: 1.,
            invert: false,
            jump: true,
            textures: HashMap::new(),
            words: HashMap::new(),
            tool: Tool::Select,
            draft: vec![],
            label: String::new(),
            selection: String::new(),
            search: String::new(),
            found: vec![],
            rail: false,
            scroll: 0.,
            pan: 0.,
        })
    }
    pub fn dirty(&self) -> bool {
        self.truncated || !self.undo.is_empty()
    }
    pub fn goto(&mut self, n: usize) {
        self.at = n.min(self.plan.pages.len() - 1);
        self.scroll = 0.;
        self.jump = true;
        self.draft.clear();
        self.selection.clear()
    }
    pub fn checkpoint(&mut self) {
        if self.undo.len() >= 60 {
            self.undo.remove(0);
            self.truncated = true;
        }
        self.undo.push(self.plan.clone());
        self.redo.clear();
        self.found.clear();
    }
    pub fn history(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(plan) = from.pop() {
            if self.plan.fields != plan.fields {
                self.preview = None;
                self.textures.clear();
            }
            to.push(std::mem::replace(&mut self.plan, plan));
            self.found.clear();
            self.goto(self.at)
        }
    }
    pub fn append(&mut self, worker: &PdfWorker, paths: Vec<PathBuf>) -> Result<()> {
        let docs = paths
            .iter()
            .map(|path| worker.open(path))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        self.checkpoint();
        for doc in docs {
            self.plan
                .pages
                .extend(Page::list(self.docs.len(), doc.page_count()));
            self.docs.push(doc)
        }
        Ok(())
    }
    pub fn words_at(&mut self, n: usize) -> Result<&[TextRun]> {
        let p = &self.plan.pages[n];
        let key = (p.source, p.index);
        if let std::collections::hash_map::Entry::Vacant(v) = self.words.entry(key) {
            v.insert(self.docs[p.source].text(p.index)?);
        }
        Ok(&self.words[&key])
    }
    pub fn text(&mut self, n: usize) -> Result<String> {
        Ok(self
            .words_at(n)?
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" "))
    }
    pub fn find(&mut self) -> Result<()> {
        self.found.clear();
        let search = self.search.to_lowercase();
        if search.is_empty() {
            return Ok(());
        }
        for i in 0..self.plan.pages.len() {
            if self.text(i)?.to_lowercase().contains(&search) {
                self.found.push(i)
            }
        }
        if let Some(&n) = self.found.first() {
            self.goto(n)
        }
        Ok(())
    }
    pub fn export(&self, range: std::ops::Range<usize>) -> Result<Vec<u8>> {
        let pages = &self.plan.pages[range];
        let refs = pages
            .iter()
            .map(|p| PageRef {
                source: self.docs[p.source].info().id.clone(),
                index: p.index,
                turns: p.turns,
            })
            .collect();
        let bytes = self.docs[0].export(refs)?;
        output::annotate(bytes, pages, &self.plan.fields)
    }
    pub fn form_preview(
        &self,
        worker: &PdfWorker,
        fields: &[output::Field],
    ) -> Result<OpenDocument> {
        let root = &self.docs[0];
        let refs = (0..root.page_count())
            .map(|index| PageRef {
                source: root.info().id.clone(),
                index,
                turns: 0,
            })
            .collect();
        let data = output::annotate(root.export(refs)?, &[], fields)?;
        Ok(worker.open_bytes(data)?)
    }
    pub fn save(&self, dest: &Destination) -> Result<Option<PathBuf>> {
        let n = self.plan.pages.len();
        let bytes = self.export(0..n)?;
        Ok(dest.save_prepared(&self.docs[0], &bytes, n)?)
    }
    pub fn convert(&mut self, worker: &PdfWorker, path: &Path, fmt: &str) -> Result<()> {
        let data = if fmt == "txt" {
            let mut text = String::new();
            for i in 0..self.plan.pages.len() {
                text.push_str(&self.text(i)?);
                text.push_str("\n\n")
            }
            if text.trim().is_empty() {
                return Err("No selectable text. Scans need OCR.".into());
            }
            text.into_bytes()
        } else if let Some(im) = &self.image {
            encode(im, fmt)?
        } else {
            let p = &self.plan.pages[self.at];
            let im = if self.dirty() {
                let mut doc = worker.open_bytes(self.export(0..self.plan.pages.len())?)?;
                raster(&mut doc, self.at as u32, 3500.)?
            } else {
                raster(&mut self.docs[p.source], p.index, 3500.)?
            };
            encode(&im, fmt)?
        };
        write_new(path, &data)
    }
}
pub fn read_image(path: &Path) -> Result<image::DynamicImage> {
    let mut r = image::ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(192 * 1024 * 1024);
    r.limits(limits);
    Ok(r.decode()?)
}
#[test]
fn turns_follow_page() {
    let mut p = Page::list(0, 1).next().unwrap();
    p.marks.push(Mark {
        tool: Tool::Pen,
        points: vec![[0.25, 0.75]],
        label: String::new(),
    });
    for _ in 0..4 {
        p.rotate()
    }
    assert_eq!(p.turns, 0);
    assert_eq!(p.marks[0].points[0], [0.25, 0.75]);
}
#[test]
#[ignore = "requires PDFIUM_LIBRARY"]
fn native_round_trip() -> Result<()> {
    let worker = PdfWorker::start(std::env::var_os("PDFIUM_LIBRARY").unwrap())?;
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("working.pdf");
    let original = include_bytes!("../../samples/Design Systems.pdf");
    std::fs::write(&path, original)?;
    let mut book = Book::open(&worker, &path, 0)?;
    book.search = "Design".into();
    book.find()?;
    assert!(book.found.contains(&0));
    book.checkpoint();
    book.plan.pages[0].rotate();
    for tool in [Tool::Pen, Tool::Signature, Tool::Highlight, Tool::Text] {
        book.plan.pages[0].marks.push(Mark {
            tool,
            points: vec![[0.1, 0.2], [0.4, 0.3]],
            label: "Sample".into(),
        });
    }
    book.history(false);
    assert!(!book.dirty());
    book.history(true);
    let dest = book.dest.as_ref().unwrap();
    let backup = book.save(dest)?.unwrap();
    assert_eq!(std::fs::read(backup)?, original);
    let mut reopened = worker.open(&path)?;
    assert_eq!(reopened.page_count(), 4);
    assert_eq!(reopened.page_info(0)?.width, 560.);
    let pdf = lopdf::Document::load(&path)?;
    assert_eq!(pdf.get_page_annotations(pdf.get_pages()[&1])?.len(), 4);
    let mut plain = worker.open_bytes(
        book.docs[0].export(
            (0..4)
                .map(|index| PageRef {
                    source: book.docs[0].info().id.clone(),
                    index,
                    turns: u8::from(index == 0),
                })
                .collect(),
        )?,
    )?;
    assert_ne!(
        plain.render_page(0, 1.)?.pixels,
        reopened.render_page(0, 1.)?.pixels
    );
    let txt = tmp.path().join("out.txt");
    book.convert(&worker, &txt, "txt")?;
    assert!(std::fs::read_to_string(&txt)?.contains("Design"));
    assert!(book.convert(&worker, &txt, "txt").is_err());
    Ok(())
}
