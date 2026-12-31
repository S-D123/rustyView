#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod book;
mod glass;
mod library;
mod output;
#[allow(dead_code)]
mod spring;
mod viewer;
use book::*;
use eframe::egui::*;
use glass::{action, motion, ACCENT};
use rfd::FileDialog;
use rustyview_compress::{compress, Preset};
use rustyview_core::{DocId, Position};
use rustyview_engine::{Destination, OpenDocument, PdfWorker, Renderer};
use rustyview_storage::{Library, Recent};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn name(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
fn is_pdf(p: &Path) -> bool {
    p.extension().is_some_and(|s| s.eq_ignore_ascii_case("pdf"))
}
fn resource(file: &str) -> PathBuf {
    let path = std::env::current_exe().unwrap().with_file_name(file);
    if path.exists() {
        return path;
    }
    if let Some(manifest) = std::env::var_os("CARGO_MANIFEST_DIR") {
        Path::new(&manifest).parent().unwrap().join(file)
    } else {
        path
    }
}
fn main() {
    if let Err(e) = run() {
        rfd::MessageDialog::new()
            .set_title("rustyView")
            .set_description(e.to_string())
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}
fn run() -> Result<()> {
    let dll = std::env::var_os("PDFIUM_LIBRARY")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            resource("native").join(if cfg!(windows) {
                "pdfium.dll"
            } else {
                "libpdfium.so"
            })
        });
    let worker = PdfWorker::start(dll)?;
    let viewport = ViewportBuilder::default()
        .with_inner_size([1120., 760.])
        .with_min_inner_size([760., 500.])
        .with_maximized(true)
        .with_icon(eframe::icon_data::from_png_bytes(include_bytes!(
            "../icon.png"
        ))?);
    eframe::run_native(
        "rustyView",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(App::new(cc, worker).map_err(|e| e.to_string())?))),
    )?;
    Ok(())
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    dark: Option<bool>,
    glass: bool,
    single: bool,
    swipe: bool,
    fade: u32,
    last: u32,
    spread: bool,
    samples: bool,
    list: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: None,
            glass: false,
            single: true,
            swipe: true,
            fade: 3,
            last: 3,
            spread: false,
            samples: true,
            list: false,
        }
    }
}
enum Panel {
    Settings,
    Info(PathBuf),
    Unsaved(bool),
    Convert,
    Split,
    Forms(Vec<output::Field>),
    Compress,
    Move,
}
struct App {
    worker: PdfWorker,
    settings: Settings,
    db: Library,
    dbpath: PathBuf,
    book: Option<Book>,
    panel: Option<Panel>,
    notice: Option<(String, Instant)>,
    idle: Instant,
    swipe: f32,
    range: String,
    requested: usize,
    compressed: Option<(usize, Vec<u8>)>,
    library: library::Home,
}
impl App {
    fn new(cc: &eframe::CreationContext, worker: PdfWorker) -> Result<Self> {
        let dir = std::env::var_os("RUSTYVIEW_DATA")
            .map(PathBuf::from)
            .unwrap_or(
                dirs::data_local_dir()
                    .ok_or("No local data directory")?
                    .join("app.rustyview.reader"),
            );
        std::fs::create_dir_all(&dir)?;
        let dbpath = dir.join("library.json");
        let db = Library::load(&dbpath)?;
        let settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, "preferences"))
            .unwrap_or_default();
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let library = library::Home::new(worker.clone(), cc.egui_ctx.clone());
        let mut app = Self {
            worker,
            settings,
            db,
            dbpath,
            book: None,
            panel: None,
            notice: None,
            idle: Instant::now(),
            swipe: 0.,
            range: String::new(),
            requested: 1,
            compressed: None,
            library,
        };
        if let Some(path) = std::env::args_os().nth(1) {
            if let Err(e) = app.open(Path::new(&path)) {
                app.notify(e.to_string())
            }
        }
        Ok(app)
    }
    fn notify(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), Instant::now()))
    }
    fn remember(&mut self) -> Result<()> {
        if let Some(b) = &self.book {
            let page = if b.dirty() {
                b.plan.pages[b.at].index.min(b.docs[0].page_count() - 1)
            } else {
                b.at as u32
            };
            let pos = Position {
                page,
                offset: if b.dirty() {
                    0.
                } else {
                    b.scroll.fract().clamp(0., 1.)
                },
            };
            self.db.remember(
                &self.dbpath,
                Recent {
                    id: doc_id(&b.path),
                    opened: std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_millis() as u64,
                    position: pos,
                },
            )?;
        }
        Ok(())
    }
    fn open(&mut self, path: &Path) -> Result<()> {
        let path = path.canonicalize()?;
        let pos = self
            .db
            .recent
            .iter()
            .find(|r| r.id == doc_id(&path))
            .map(|r| r.position);
        let mut b = Book::open(&self.worker, &path, pos.map_or(0, |p| p.page as usize))?;
        b.scroll = pos.map_or(0., |p| p.offset);
        self.book = Some(b);
        self.idle = Instant::now();
        self.swipe = 0.;
        self.remember()
    }
    fn back(&mut self, ctx: &Context, quit: bool) -> Result<()> {
        if self.book.as_ref().is_some_and(Book::dirty) {
            self.panel = Some(Panel::Unsaved(quit));
            return Ok(());
        }
        self.leave(ctx, quit)
    }
    fn leave(&mut self, ctx: &Context, quit: bool) -> Result<()> {
        self.remember()?;
        self.book = None;
        self.panel = None;
        self.compressed = None;
        if quit {
            ctx.send_viewport_cmd(ViewportCommand::Close)
        }
        Ok(())
    }
    fn save_pdf(&mut self, copy: bool) -> Result<bool> {
        let b = self.book.as_ref().ok_or("Open a PDF first")?;
        let Some(original) = &b.dest else {
            return Ok(false);
        };
        if !b.dirty() && !copy {
            return Ok(true);
        }
        let new;
        let dest = if copy {
            let Some(p) = save_path(&b.path, "copy", "pdf") else {
                return Ok(false);
            };
            if p.canonicalize().ok().as_ref() == Some(&b.path) {
                return Err("Choose a different name for the copy".into());
            }
            new = Destination::new(p)?;
            &new
        } else {
            original
        };
        let backup = b.save(dest)?;
        let mut updated = Book::open(&self.worker, dest.path(), b.at)
            .map_err(|err| format!("Saved {} but could not reopen it. {err}", name(dest.path())))?;
        updated.zoom = b.zoom;
        updated.invert = b.invert;
        updated.rail = b.rail;
        updated.scroll = b.scroll.fract();
        updated.pan = b.pan;
        let mut msg = format!("Saved {}", name(dest.path()));
        if let Some(p) = backup {
            msg += &format!("\nBackup  {}", name(&p))
        }
        self.book = Some(updated);
        self.library.invalidate();
        self.notify(msg);
        self.remember()?;
        Ok(true)
    }
    fn settings_ui(&mut self, ui: &mut Ui) {
        let s = &mut self.settings;
        ui.horizontal(|ui| {
            ui.label("Appearance");
            for (v, t) in [
                (None, "System"),
                (Some(false), "Light"),
                (Some(true), "Dark"),
            ] {
                ui.selectable_value(&mut s.dark, v, t);
            }
        });
        ui.separator();
        for (title, desc, v) in [
            (
                "Liquid Glass",
                "Optical controls and tinted surfaces",
                &mut s.glass,
            ),
            (
                "Open with one click",
                "Turn off to use double-click",
                &mut s.single,
            ),
            (
                "Swipe right to go back",
                "Two fingers on a trackpad",
                &mut s.swipe,
            ),
            (
                "Show sample files",
                "Include the built-in collection",
                &mut s.samples,
            ),
        ] {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(15.).strong());
                    ui.label(desc);
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (rect, r) = ui.allocate_exact_size(vec2(44., 24.), Sense::click());
                    let r = r.on_hover_cursor(CursorIcon::PointingHand);
                    if r.has_focus() {
                        ui.painter().rect_stroke(
                            rect.expand(2.),
                            14,
                            ui.visuals().selection.stroke,
                            StrokeKind::Outside,
                        );
                    }
                    if r.clicked() {
                        *v = !*v
                    }
                    r.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *v, title));
                    let t = ui.ctx().animate_bool(r.id, *v);
                    ui.painter()
                        .rect_filled(rect, 12, if *v { ACCENT } else { Color32::GRAY });
                    ui.painter().circle_filled(
                        pos2(rect.left() + 12. + 20. * t, rect.center().y),
                        9.,
                        Color32::WHITE,
                    );
                });
            });
            ui.separator();
        }
        ui.horizontal(|ui| {
            ui.label("Auto-fade delay");
            ui.add(
                DragValue::new(&mut s.fade)
                    .range(0..=3600)
                    .suffix(" seconds"),
            );
            ui.weak("0 keeps bars visible");
        });
    }
}
fn doc_id(p: &Path) -> DocId {
    DocId(format!("file:{}", p.display()))
}
fn save_path(p: &Path, suffix: &str, ext: &str) -> Option<PathBuf> {
    let file = format!("{}-{suffix}.{ext}", p.file_stem()?.to_string_lossy());
    let mut path = FileDialog::new()
        .set_file_name(file)
        .add_filter(ext, &[ext])
        .save_file()?;
    if path.extension().is_none() {
        path.set_extension(ext);
    }
    Some(path)
}
fn texture(ctx: &Context, img: &image::DynamicImage) -> TextureHandle {
    let rgba = img.to_rgba8();
    ctx.load_texture(
        "page",
        ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], &rgba),
        TextureOptions::LINEAR,
    )
}
fn fit(rect: Rect, size: Vec2) -> Rect {
    Rect::from_center_size(
        rect.center(),
        size * (rect.width() / size.x).min(rect.height() / size.y),
    )
}
fn bytes(n: u64) -> String {
    if n >= 1048576 {
        format!("{:.2} MB", n as f64 / 1048576.)
    } else {
        format!("{:.1} KB", n as f64 / 1024.)
    }
}

impl App {
    fn panel_ui(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        title: &str,
        panel: &mut Panel,
        close: &mut bool,
    ) -> Result<()> {
        ui.set_opacity(ctx.animate_bool(Id::new("dialog-fade"), true));
        ui.set_width(408.);
        ui.horizontal(|ui| {
            ui.heading(title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                *close = ui.button("Close").clicked();
            });
        });
        ui.separator();
        match panel {
            Panel::Settings => self.settings_ui(ui),
            Panel::Info(p) => {
                let m = std::fs::metadata(&p)?;
                Grid::new("meta")
                    .max_col_width(297.)
                    .spacing([18., 14.])
                    .show(ui, |ui| {
                        let mut row = |label: &str, value: String| {
                            ui.label(label);
                            ui.label(value);
                            ui.end_row();
                        };
                        row("Name", name(p));
                        row(
                            "Folder",
                            p.parent()
                                .unwrap_or(p)
                                .display()
                                .to_string()
                                .trim_start_matches(r"\\?\")
                                .into(),
                        );
                        row("Size", bytes(m.len()));
                        if is_pdf(p) {
                            let pages = ctx.data(|d| {
                                d.get_temp::<u32>(Id::new((&p, m.len(), m.modified().ok())))
                            });
                            let count = pages
                                .or_else(|| self.worker.open(&p).ok().map(|doc| doc.page_count()));
                            if let Some(n) = count {
                                ctx.data_mut(|d| {
                                    d.insert_temp(Id::new((&p, m.len(), m.modified().ok())), n)
                                });
                                row("Pages", n.to_string());
                            }
                        }
                        for (key, time) in [("Created", m.created()), ("Modified", m.modified())] {
                            if let Ok(t) = time {
                                let d = time::OffsetDateTime::from(t);
                                row(
                                    key,
                                    format!("{}  {:02}:{:02} UTC", d.date(), d.hour(), d.minute()),
                                )
                            }
                        }
                    });
            }
            Panel::Unsaved(quit) => {
                ui.label("Save your edits before leaving this document?");
                ui.horizontal(|ui| -> Result<()> {
                    if action(ui, "Save", true).clicked() && self.save_pdf(false)? {
                        self.leave(ctx, *quit)?;
                        *close = true
                    }
                    if action(ui, "Discard edits", false).clicked() {
                        self.leave(ctx, *quit)?;
                        *close = true
                    }
                    Ok(())
                })
                .inner?;
            }
            _ => {
                let b = self.book.as_mut().ok_or("No document")?;
                match panel {
                    Panel::Convert => {
                        ui.label(format!("{}   /   Page {}", name(&b.path), b.at + 1));
                        ui.label(if b.image.is_some() {
                            "Choose a format for a new copy."
                        } else {
                            "Export the current page as an image or all selectable PDF text."
                        });
                        ui.horizontal_wrapped(|ui| -> Result<()> {
                            for fmt in [
                                "png",
                                "jpg",
                                "webp",
                                if b.image.is_some() { "pdf" } else { "txt" },
                            ] {
                                if action(
                                    ui,
                                    if fmt == "jpg" {
                                        "JPEG"
                                    } else {
                                        match fmt {
                                            "pdf" => "PDF",
                                            "txt" => "Plain text",
                                            "webp" => "WebP",
                                            _ => "PNG",
                                        }
                                    },
                                    false,
                                )
                                .clicked()
                                {
                                    if let Some(p) = save_path(&b.path, "export", fmt) {
                                        if !p
                                            .extension()
                                            .is_some_and(|ext| ext.eq_ignore_ascii_case(fmt))
                                        {
                                            return Err("Use the selected extension".into());
                                        }
                                        b.convert(&self.worker, &p, fmt)?;
                                        self.notice =
                                            Some((format!("Saved {}", name(&p)), Instant::now()));
                                        *close = true;
                                    }
                                }
                            }
                            Ok(())
                        })
                        .inner?;
                    }
                    Panel::Move => {
                        ui.add(
                            DragValue::new(&mut self.requested)
                                .range(1..=b.plan.pages.len())
                                .prefix("Position  "),
                        );
                        if action(ui, "Move", true).clicked() {
                            b.checkpoint();
                            let p = b.plan.pages.remove(b.at);
                            b.plan.pages.insert(self.requested - 1, p);
                            b.goto(self.requested - 1);
                            *close = true
                        }
                    }
                    Panel::Split => {
                        ui.label("Pages for one copy, e.g. 1-3. Separate copies with commas.");
                        ui.text_edit_singleline(&mut self.range);
                        if action(ui, "Save copies", true).clicked() {
                            let ranges = split_ranges(&self.range, b.plan.pages.len())?;
                            let Some(folder) = FileDialog::new().pick_folder() else {
                                return Ok(());
                            };
                            for (i, r) in ranges.into_iter().enumerate() {
                                let p = folder.join(format!(
                                    "{}-part-{}.pdf",
                                    b.path.file_stem().unwrap().to_string_lossy(),
                                    i + 1
                                ));
                                let bytes = b.export(r.clone())?;
                                if p.exists() {
                                    return Err("Part already exists. Choose another folder. Earlier parts may have been saved.".into());
                                }
                                write_checked(&self.worker, &p, &bytes, r.len())?;
                            }
                            self.notify("Saved PDF parts");
                            *close = true;
                        }
                    }
                    Panel::Forms(fields) => {
                        ScrollArea::vertical().max_height(340.).show(ui, |ui| {
                            for (i, f) in fields.iter_mut().enumerate() {
                                ui.label(&f.name);
                                if f.choices.is_empty() {
                                    ui.text_edit_singleline(&mut f.value);
                                } else {
                                    ComboBox::from_id_salt(i).selected_text(&f.value).show_ui(
                                        ui,
                                        |ui| {
                                            for v in &f.choices {
                                                ui.selectable_value(&mut f.value, v.clone(), v);
                                            }
                                        },
                                    );
                                }
                            }
                        });
                        if action(ui, "Apply", true).clicked() {
                            b.preview = Some(b.form_preview(&self.worker, fields)?);
                            b.textures.clear();
                            b.checkpoint();
                            b.plan.fields = fields.clone();
                            *close = true;
                            self.notify("Form changes ready to save")
                        }
                    }
                    Panel::Compress => {
                        ui.horizontal(|ui| -> Result<()> {
                            for (s, p) in [
                                ("Small", Preset::Small),
                                ("Balanced", Preset::Balanced),
                                ("High quality", Preset::HighQuality),
                            ] {
                                if action(ui, s, false).clicked() {
                                    let data = if b.dirty() {
                                        b.export(0..b.plan.pages.len())?
                                    } else {
                                        std::fs::read(&b.path)?
                                    };
                                    self.compressed = Some((data.len(), compress(&data, p)?));
                                }
                            }
                            Ok(())
                        })
                        .inner?;
                        if let Some((len, data)) = &self.compressed {
                            ui.label(format!(
                                "{}  to  {}",
                                bytes(*len as u64),
                                bytes(data.len() as u64)
                            ));
                            if data.len() >= *len {
                                ui.weak("No further reduction with this preset.");
                            } else if action(ui, "Save copy", true).clicked() {
                                if let Some(p) = save_path(&b.path, "compressed", "pdf") {
                                    write_checked(&self.worker, &p, data, b.plan.pages.len())?;
                                    *close = true;
                                    self.notify("Saved compressed copy")
                                }
                            }
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }
        Ok(())
    }
    fn dialogs(&mut self, ctx: &Context) {
        let Some(mut panel) = self.panel.take() else {
            return;
        };
        let mut close = false;
        let title = match &panel {
            Panel::Settings => "Settings",
            Panel::Info(_) => "File info",
            Panel::Unsaved(_) => "Save changes?",
            Panel::Convert => "Convert",
            Panel::Split => "Split or extract",
            Panel::Forms(_) => "Fill form",
            Panel::Compress => "Compress PDF",
            Panel::Move => "Move page",
        };
        let response = Modal::new(Id::new(title))
            .frame(Frame::window(&ctx.style()).inner_margin(18))
            .show(ctx, |ui| {
                self.panel_ui(ctx, ui, title, &mut panel, &mut close)
            });
        if let Err(ref e) = response.inner {
            self.notify(e.to_string());
            close = true
        }
        if !close && !response.should_close() {
            self.panel = Some(panel)
        } else {
            self.compressed = None;
            self.idle = Instant::now()
        }
    }
}
fn write_checked(worker: &PdfWorker, p: &Path, data: &[u8], n: usize) -> Result<()> {
    if !is_pdf(p) {
        return Err("Choose a PDF filename".into());
    }
    let doc = worker.open_bytes(data.to_vec())?;
    if doc.page_count() as usize != n {
        return Err("Unexpected page count".into());
    }
    for i in 0..doc.page_count() {
        doc.page_info(i)?;
    }
    output::write_new(p, data)
}
fn split_ranges(s: &str, count: usize) -> Result<Vec<std::ops::Range<usize>>> {
    s.split(',')
        .map(|item| {
            let (a, b) = item.split_once('-').unwrap_or((item, item));
            let (a, b) = (a.trim().parse::<usize>()?, b.trim().parse::<usize>()?);
            if a == 0 || b < a || b > count {
                return Err("Invalid page range".into());
            }
            Ok(a - 1..b)
        })
        .collect()
}
impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "preferences", &self.settings);
        if let Err(e) = self.remember() {
            self.notify(e.to_string())
        }
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        glass::theme(
            ctx,
            self.settings
                .dark
                .unwrap_or_else(|| ctx.system_theme() == Some(Theme::Dark)),
            self.settings.glass,
        );
        if self.panel.is_none() {
            ctx.animate_bool(Id::new("dialog-fade"), false);
        }
        if ctx.input(|i| i.viewport().close_requested())
            && self.book.as_ref().is_some_and(Book::dirty)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.panel = Some(Panel::Unsaved(true));
        }
        if self.panel.is_none() && self.book.is_none() {
            if let Some(path) =
                ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
            {
                if let Err(e) = self.open(&path) {
                    self.notify(e.to_string())
                }
            }
        }
        let result = if self.book.is_some() {
            self.viewer(ctx)
        } else {
            self.home(ctx)
        };
        if let Err(e) = result {
            self.notify(e.to_string())
        }
        self.dialogs(ctx);
        if let Some((msg, start)) = &self.notice {
            let t = start.elapsed().as_secs_f32();
            let a = (t * 6.).min((6. - t) * 4.).clamp(0., 1.);
            let mut dismiss = false;
            Area::new(Id::new("notice"))
                .order(Order::Foreground)
                .anchor(Align2::RIGHT_BOTTOM, [-20., -20. + (1. - a) * 24.])
                .show(ctx, |ui| {
                    ui.set_opacity(a);
                    Frame::popup(ui.style()).inner_margin(16).show(ui, |ui| {
                        ui.set_max_width(350.);
                        ui.horizontal_wrapped(|ui| {
                            dismiss = ui.small_button("x").clicked();
                            ui.label(msg);
                        });
                    });
                });
            if t >= 6. || dismiss {
                self.notice = None
            } else if t < 0.2 || t > 5.7 {
                ctx.request_repaint()
            } else {
                ctx.request_repaint_after(Duration::from_secs_f32(5.71 - t))
            }
        }
    }
}
#[test]
fn ranges_checked() {
    assert_eq!(split_ranges("1-2, 3", 3).unwrap(), vec![0..2, 2..3]);
    for s in ["0", "2-1", "4", ""] {
        assert!(split_ranges(s, 3).is_err())
    }
}

#[test]
#[ignore = "requires PDFIUM_LIBRARY"]
fn desktop_controls() -> Result<()> {
    let ctx = Context::default();
    let tmp = tempfile::tempdir()?;
    let worker = PdfWorker::start(std::env::var_os("PDFIUM_LIBRARY").unwrap())?;
    let path = tmp.path().join("demo.pdf");
    std::fs::write(&path, include_bytes!("../../samples/Design Systems.pdf"))?;
    let mut app = App {
        library: library::Home::new(worker.clone(), ctx.clone()),
        worker,
        db: Library::default(),
        dbpath: tmp.path().join("recent.json"),
        settings: Settings {
            samples: false,
            ..Default::default()
        },
        panel: Some(Panel::Settings),
        book: None,
        notice: None,
        idle: Instant::now(),
        swipe: 0.,
        range: String::new(),
        requested: 1,
        compressed: None,
    };
    let frame = |a: &mut App, events: Vec<Event>| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120., 760.))),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| {
            glass::theme(ctx, true, a.settings.glass);
            if a.book.is_some() {
                a.viewer(ctx).unwrap()
            } else {
                a.home(ctx).unwrap()
            }
            a.dialogs(ctx);
        })
        .shapes
    };
    let click = |a: &mut App, pt: Pos2| {
        for pressed in [true, false] {
            frame(
                a,
                vec![
                    Event::PointerMoved(pt),
                    Event::PointerButton {
                        pos: pt,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    };
    for _ in 0..15 {
        frame(&mut app, vec![]);
    }
    let toggle = frame(&mut app, vec![])
        .into_iter()
        .find_map(|shape| match shape.shape {
            Shape::Circle(c) if c.radius == 9. => Some(c.center),
            _ => None,
        })
        .expect("glass toggle");
    assert!(ctx.screen_rect().contains(toggle));
    click(&mut app, toggle);
    assert!(app.settings.glass);
    app.panel = None;
    app.open(&path)?;
    for _ in 0..12 {
        frame(&mut app, vec![]);
    }
    let locate = |a: &mut App, label: &str| {
        frame(a, vec![])
            .into_iter()
            .find_map(|shape| match shape.shape {
                Shape::Text(t) if t.galley.text() == label => {
                    assert!(
                        ctx.screen_rect()
                            .contains_rect(Rect::from_min_size(t.pos, t.galley.size())),
                        "{label} is clipped"
                    );
                    Some(t.pos + t.galley.size() / 2.)
                }
                _ => None,
            })
            .expect("toolbar action")
    };
    let rotate = locate(&mut app, "Rotate");
    click(&mut app, rotate);
    assert!(app.book.as_ref().unwrap().dirty());
    let save = locate(&mut app, "Save");
    click(&mut app, save);
    assert!(!app.book.as_ref().unwrap().dirty());
    assert!(app.notice.as_ref().unwrap().0.starts_with("Saved"));
    let center = ctx.screen_rect().center();
    frame(
        &mut app,
        vec![
            Event::PointerMoved(center),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., -75.),
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let b = app.book.as_ref().unwrap();
    assert_eq!(b.zoom, 1.);
    assert!(b.scroll > 0.);
    frame(&mut app, vec![Event::Zoom(1.2)]);
    assert!(app.book.as_ref().unwrap().zoom > 1.);
    Ok(())
}
