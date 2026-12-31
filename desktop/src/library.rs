use super::*;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
type Preview = (PathBuf, Option<image::DynamicImage>);
pub struct Home {
    query: String,
    filter: usize,
    sort: usize,
    folder: usize,
    folders: Vec<(PathBuf, Vec<PathBuf>)>,
    samples: Vec<PathBuf>,
    send: SyncSender<PathBuf>,
    receive: Receiver<Preview>,
    cache: HashMap<PathBuf, Option<TextureHandle>>,
    selected: Vec<PathBuf>,
}
fn scan(root: &Path) -> Result<Vec<PathBuf>> {
    let root = root.canonicalize()?;
    let mut dirs = vec![root.clone()];
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    while let Some(p) = dirs.pop() {
        let p = p.canonicalize()?;
        if !p.starts_with(&root) || !seen.insert(p.clone()) {
            continue;
        }
        for e in std::fs::read_dir(p)? {
            let e = e?;
            let kind = e.file_type()?;
            if kind.is_dir() {
                dirs.push(e.path())
            } else if kind.is_file() && rustyview_storage::supported(&name(&e.path())) {
                let file = e.path().canonicalize()?;
                if file.starts_with(&root) {
                    out.push(file)
                }
            }
        }
    }
    out.sort();
    Ok(out)
}
impl Home {
    pub fn new(worker: PdfWorker, ctx: Context) -> Self {
        let (send, rx) = sync_channel::<PathBuf>(20);
        let (tx, receive) = sync_channel(8);
        std::thread::spawn(move || {
            while let Ok(path) = rx.recv() {
                let im = if is_pdf(&path) {
                    worker
                        .open(&path)
                        .ok()
                        .and_then(|mut d| output::raster(&mut d, 0, 300.).ok())
                } else {
                    read_image(&path).ok().map(|i| i.thumbnail(300, 300))
                };
                if tx.send((path, im)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        let mut samples: Vec<_> = scan(&resource("samples"))
            .unwrap_or_default()
            .into_iter()
            .filter(|p| !name(p).ends_with(".pdf.webp"))
            .collect();
        samples.sort_by_key(|p| !is_pdf(p));
        Self {
            send,
            receive,
            samples,
            query: String::new(),
            filter: 0,
            sort: 0,
            folder: 0,
            folders: vec![],
            cache: HashMap::new(),
            selected: vec![],
        }
    }
    pub fn invalidate(&mut self) {
        self.cache.clear()
    }
    fn files(&self, db: &Library, samples: bool) -> Vec<PathBuf> {
        let mut files = if self.folder == 0 {
            let mut v = db
                .recent
                .iter()
                .filter_map(|r| r.id.0.strip_prefix("file:").map(PathBuf::from))
                .filter(|p| samples || !self.samples.contains(p))
                .collect::<Vec<_>>();
            if samples {
                for p in &self.samples {
                    if !v.contains(p) {
                        v.push(p.clone())
                    }
                }
            }
            v
        } else {
            self.folders[self.folder - 1].1.clone()
        };
        let query = self.query.to_lowercase();
        files.retain(|p| {
            (self.filter == 0 || is_pdf(p) == (self.filter == 1))
                && name(p).to_lowercase().contains(&query)
        });
        match self.sort {
            1 => files.sort_by_cached_key(|p| name(p).to_lowercase()),
            2 => files.sort_by_cached_key(|p| {
                std::cmp::Reverse(p.metadata().map(|m| m.len()).unwrap_or(0))
            }),
            _ => (),
        }
        files
    }
}
enum Open {
    Read,
    Info,
    Convert,
    Compress,
    Merge,
}
impl App {
    pub fn home(&mut self, ctx: &Context) -> Result<()> {
        let h = &mut self.library;
        if h.cache.len() > 220 {
            h.cache.clear()
        }
        while let Ok((path, img)) = h.receive.try_recv() {
            h.cache.insert(path, img.map(|i| texture(ctx, &i)));
        }
        let mut open = None;
        let old = h.folder;
        let glass = self.settings.glass;
        let dark = ctx.style().visuals.dark_mode;
        let panel = if glass {
            glass::surface(dark)
        } else {
            ctx.style().visuals.window_fill
        };
        SidePanel::left("navigation")
            .exact_width(204.)
            .resizable(false)
            .frame(
                Frame::side_top_panel(&ctx.style())
                    .inner_margin(18)
                    .fill(panel),
            )
            .show(ctx, |ui| -> Result<()> {
                ui.add_space(7.);
                ui.horizontal(|ui| {
                    let (logo, _) = ui.allocate_exact_size(Vec2::splat(34.), Sense::hover());
                    ui.painter().rect_filled(logo, 10, ACCENT);
                    ui.painter().text(
                        logo.center(),
                        Align2::CENTER_CENTER,
                        "V",
                        FontId::proportional(24.),
                        Color32::WHITE,
                    );
                    ui.label(RichText::new("rustyView").strong().size(22.));
                });
                ui.add_space(24.);
                ui.set_width(168.);
                if ui
                    .add_sized(
                        [168., 38.],
                        Button::new(RichText::new("Recent files").size(15.))
                            .corner_radius(12)
                            .stroke(Stroke::NONE)
                            .selected(h.folder == 0),
                    )
                    .clicked()
                {
                    h.folder = 0
                }
                ui.add_space(8.);
                ui.horizontal(|ui| -> Result<()> {
                    if ui
                        .add_sized([168., 38.], Button::new("+   Add folder").corner_radius(12))
                        .clicked()
                    {
                        if let Some(p) = FileDialog::new().pick_folder() {
                            let files = scan(&p)?;
                            h.folders.push((p, files));
                            h.folder = h.folders.len()
                        }
                    }
                    Ok(())
                })
                .inner?;
                for (i, (p, _)) in h.folders.iter().enumerate() {
                    if ui.selectable_label(h.folder == i + 1, name(p)).clicked() {
                        h.folder = i + 1
                    }
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    if action(ui, "⚙  Settings", false).clicked() {
                        self.panel = Some(Panel::Settings)
                    }
                });
                Ok(())
            })
            .inner?;
        if old != h.folder {
            h.selected.clear();
            h.query.clear()
        }
        let files = h.files(&self.db, self.settings.samples);
        CentralPanel::default()
            .frame(Frame::central_panel(&ctx.style()).inner_margin(26))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.allocate_ui(vec2((ui.available_width() - 325.).max(90.), 34.), |ui| {
                        ui.add(
                            Label::new(
                                RichText::new(if h.folder == 0 {
                                    "Recent files".into()
                                } else {
                                    name(&h.folders[h.folder - 1].0)
                                })
                                .size(28.)
                                .strong(),
                            )
                            .truncate(),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if action(ui, "+  Open file", true).clicked()
                            || self.panel.is_none()
                                && ctx.input(|i| i.modifiers.command && i.key_pressed(Key::O))
                        {
                            if let Some(mut list) = FileDialog::new()
                                .add_filter("Documents", &["pdf", "png", "jpeg", "jpg", "webp"])
                                .pick_files()
                            {
                                if !list.is_empty() {
                                    let first = list.remove(0);
                                    if !list.is_empty() {
                                        h.folders.push((
                                            "Opened files".into(),
                                            std::iter::once(first.clone()).chain(list).collect(),
                                        ));
                                        h.folder = h.folders.len()
                                    }
                                    open = Some((first, Open::Read))
                                }
                            }
                        }
                        ui.add(
                            TextEdit::singleline(&mut h.query)
                                .hint_text("Search files")
                                .desired_width(180.)
                                .margin(vec2(10., 8.)),
                        );
                    });
                });
                ui.add_space(10.);
                ui.horizontal(|ui| {
                    for (i, t) in ["All files", "PDFs", "Images"].iter().enumerate() {
                        if ui
                            .selectable_label(h.filter == i, RichText::new(*t).size(14.))
                            .clicked()
                        {
                            h.filter = i;
                            h.selected.clear()
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(if self.settings.list { "Grid" } else { "List" })
                            .clicked()
                        {
                            self.settings.list = !self.settings.list
                        }
                        let sorts = ["Last opened", "Name", "Size"];
                        ComboBox::from_id_salt("sort")
                            .selected_text(sorts[h.sort])
                            .show_ui(ui, |ui| {
                                for (i, t) in sorts.iter().enumerate() {
                                    ui.selectable_value(&mut h.sort, i, *t);
                                }
                            });
                    });
                });
                if !h.selected.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{} selected", h.selected.len()));
                        let first = h.selected[0].clone();
                        if h.selected.len() == 1 {
                            if ui.button("File info").clicked() {
                                open = Some((first.clone(), Open::Info))
                            }
                            if ui.button("Convert").clicked() {
                                open = Some((first.clone(), Open::Convert))
                            }
                            if is_pdf(&first) && ui.button("Compress").clicked() {
                                open = Some((first, Open::Compress))
                            }
                        } else if h.selected.iter().all(|p| is_pdf(p))
                            && ui.button("Merge PDFs").clicked()
                        {
                            open = Some((first, Open::Merge))
                        }
                        if ui.button("Clear").clicked() {
                            h.selected.clear()
                        }
                    });
                }
                ui.add_space(12.);
                if files.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.label(if h.query.is_empty() && h.filter == 0 {
                            "Open a file or add a folder to start reading."
                        } else {
                            "No matching files. Try another search or filter."
                        })
                    });
                    return;
                }
                let list = self.settings.list;
                let cols = if list {
                    1
                } else {
                    (ui.available_width() / 190.).floor().max(1.) as usize
                };
                let gap = if glass { 16. } else { 10. };
                ui.spacing_mut().item_spacing = Vec2::splat(gap);
                let width = (ui.available_width() - 12. + gap) / cols as f32 - gap;
                let height = if list {
                    66.
                } else if glass {
                    238.
                } else {
                    212.
                };
                ScrollArea::vertical()
                    .id_salt(("grid", h.folder))
                    .show_rows(ui, height, files.len().div_ceil(cols), |ui, rows| {
                        for row in rows {
                            ui.horizontal(|ui| {
                                for p in files.iter().skip(row * cols).take(cols) {
                                    let (rect, r) =
                                        ui.allocate_exact_size(vec2(width, height), Sense::click());
                                    let card = if list || glass {
                                        rect
                                    } else {
                                        Rect::from_min_size(rect.min, vec2(width, 158.))
                                    };
                                    let pic = if list {
                                        Rect::from_min_size(
                                            rect.min + vec2(32., 0.),
                                            vec2(70., height),
                                        )
                                    } else if glass {
                                        Rect::from_min_size(rect.min, vec2(width, 178.))
                                    } else {
                                        card
                                    };
                                    let r = r.on_hover_cursor(CursorIcon::PointingHand);
                                    let t = motion(
                                        ctx,
                                        r.id.with("lift"),
                                        r.hovered() || r.has_focus(),
                                    );
                                    let painter = ui.painter();
                                    let off = vec2(0., -2. * t);
                                    if glass {
                                        painter.rect_stroke(
                                            card.translate(off),
                                            14,
                                            Stroke::new(
                                                1_f32,
                                                if dark {
                                                    Color32::from_rgba_premultiplied(34, 36, 42, 45)
                                                } else {
                                                    Color32::from_white_alpha(210)
                                                },
                                            ),
                                            StrokeKind::Inside,
                                        );
                                    }
                                    painter.rect_filled(
                                        card.translate(off),
                                        14,
                                        if glass && !dark {
                                            Color32::from_rgba_premultiplied(131, 131, 131, 131)
                                        } else {
                                            ui.visuals().widgets.inactive.weak_bg_fill
                                        },
                                    );
                                    let selected = h.selected.contains(p);
                                    if selected || r.hovered() || r.has_focus() {
                                        painter.rect_stroke(
                                            card.translate(off),
                                            14,
                                            Stroke::new(1.4_f32, ACCENT),
                                            StrokeKind::Inside,
                                        );
                                    }
                                    if let Some(Some(tex)) = h.cache.get(p) {
                                        let fade = ctx.animate_bool(Id::new(("preview", p)), true);
                                        let preview =
                                            fit(pic.shrink(12.).translate(off), tex.size_vec2());
                                        painter.rect_filled(
                                            preview.translate(vec2(0., 2.)).expand(1.),
                                            2,
                                            Color32::from_black_alpha(35),
                                        );
                                        painter.image(
                                            tex.id(),
                                            preview,
                                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                            Color32::WHITE.gamma_multiply(fade),
                                        );
                                    } else {
                                        let page = Rect::from_center_size(
                                            pic.center(),
                                            if list {
                                                vec2(32., 42.)
                                            } else {
                                                vec2(82., 110.)
                                            },
                                        );
                                        painter.rect_filled(page, 6, panel);
                                        painter.text(
                                            pic.center(),
                                            Align2::CENTER_CENTER,
                                            if p.exists() {
                                                if is_pdf(p) {
                                                    "PDF"
                                                } else {
                                                    "IMG"
                                                }
                                            } else if list {
                                                "?"
                                            } else {
                                                "Missing file"
                                            },
                                            FontId::proportional(13.),
                                            ui.visuals().text_color(),
                                        );
                                        if !h.cache.contains_key(p)
                                            && h.send.try_send(p.clone()).is_ok()
                                        {
                                            ctx.animate_bool(Id::new(("preview", p)), false);
                                            h.cache.insert(p.clone(), None);
                                        }
                                    }
                                    let label = if list {
                                        rect.min + vec2(114., 12.)
                                    } else if glass {
                                        pic.left_bottom() + vec2(14., 3.)
                                    } else {
                                        card.left_bottom() + vec2(3., 9.)
                                    } + off;
                                    let painter =
                                        painter.with_clip_rect(rect.intersect(ui.clip_rect()));
                                    let mut job = text::LayoutJob::simple_singleline(
                                        p.file_stem()
                                            .unwrap_or_default()
                                            .to_string_lossy()
                                            .into_owned(),
                                        FontId::proportional(15.),
                                        ui.visuals().strong_text_color(),
                                    );
                                    job.wrap = text::TextWrapping::truncate_at_width(
                                        rect.right() - label.x - 6.,
                                    );
                                    painter.galley(
                                        label,
                                        painter.layout_job(job),
                                        ui.visuals().text_color(),
                                    );
                                    painter.text(
                                        label + vec2(0., 21.),
                                        Align2::LEFT_TOP,
                                        format!(
                                            "{}   {}",
                                            p.extension()
                                                .unwrap_or_default()
                                                .to_string_lossy()
                                                .to_uppercase(),
                                            p.metadata()
                                                .map(|m| bytes(m.len()))
                                                .unwrap_or_default()
                                        ),
                                        FontId::proportional(12.),
                                        if dark {
                                            Color32::from_rgb(198, 208, 227)
                                        } else {
                                            Color32::from_rgb(66, 78, 100)
                                        },
                                    );
                                    let check = Rect::from_min_size(
                                        card.min + vec2(10., 10.),
                                        Vec2::splat(17.),
                                    );
                                    if list
                                        || selected
                                        || r.hovered()
                                        || r.has_focus()
                                        || !h.selected.is_empty()
                                    {
                                        painter.rect_filled(check, 4, panel);
                                        painter.rect_stroke(
                                            check,
                                            4,
                                            Stroke::new(1.0_f32, Color32::GRAY),
                                            StrokeKind::Inside,
                                        );
                                        if selected {
                                            painter.rect_filled(check, 4, ACCENT);
                                            painter.text(
                                                check.center(),
                                                Align2::CENTER_CENTER,
                                                "✓",
                                                FontId::proportional(14.),
                                                Color32::WHITE,
                                            );
                                        }
                                    }
                                    if r.clicked()
                                        && (r
                                            .interact_pointer_pos()
                                            .is_some_and(|p| check.expand(5.).contains(p))
                                            || ctx.input(|i| i.modifiers.command))
                                    {
                                        if selected {
                                            h.selected.retain(|x| x != p)
                                        } else {
                                            h.selected.push(p.clone())
                                        }
                                    } else if r.double_clicked()
                                        || self.settings.single && r.clicked()
                                    {
                                        open = Some((p.clone(), Open::Read))
                                    }
                                    r.on_hover_text(name(p)).context_menu(|ui| {
                                        for (label, what) in [
                                            ("Open", Open::Read),
                                            ("File info", Open::Info),
                                            ("Convert", Open::Convert),
                                            ("Compress PDF", Open::Compress),
                                        ] {
                                            if matches!(what, Open::Compress) && !is_pdf(p) {
                                                continue;
                                            }
                                            if ui.button(label).clicked() {
                                                open = Some((p.clone(), what));
                                                ui.close_menu()
                                            }
                                        }
                                    });
                                }
                            });
                        }
                    });
            });
        if let Some((path, what)) = open {
            if matches!(what, Open::Info) {
                self.panel = Some(Panel::Info(path))
            } else {
                self.open(&path)?;
                match what {
                    Open::Convert => self.panel = Some(Panel::Convert),
                    Open::Compress => self.panel = Some(Panel::Compress),
                    Open::Merge => {
                        let paths = self.library.selected[1..].to_vec();
                        self.book.as_mut().unwrap().append(&self.worker, paths)?;
                        self.library.selected.clear()
                    }
                    _ => (),
                }
            }
        }
        Ok(())
    }
}
#[test]
fn folder_scope() -> Result<()> {
    let root = tempfile::tempdir()?;
    let p = root.path().join("docs");
    std::fs::create_dir(&p)?;
    std::fs::write(p.join("one.pdf"), [])?;
    std::fs::write(root.path().join("outside.pdf"), [])?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.path(), p.join("link"))?;
    assert_eq!(scan(&p)?.len(), 1);
    Ok(())
}
