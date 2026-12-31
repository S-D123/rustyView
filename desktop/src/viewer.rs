use super::*;
impl App {
    pub fn viewer(&mut self, ctx: &Context) -> Result<()> {
        let modal = self.panel.is_some();
        let elapsed = self.idle.elapsed().as_secs_f32();
        let active = ctx.input(|i| !i.events.is_empty() || i.pointer.any_down());
        if active || modal {
            self.idle = Instant::now()
        }
        let b = self.book.as_mut().unwrap();
        let pdf = b.image.is_none();
        let s = &mut self.settings;
        let bar = if s.glass {
            glass::surface(ctx.style().visuals.dark_mode)
        } else {
            ctx.style().visuals.window_fill
        };
        let delay = s.fade as f32;
        let visible = active
            || modal
            || delay == 0.
            || elapsed < delay
            || b.tool != Tool::Select
            || ctx.wants_keyboard_input();
        if visible && delay > 0. && elapsed < delay {
            ctx.request_repaint_after(Duration::from_secs_f32(delay - elapsed + 0.01))
        }

        let mut back = false;
        let mut save = None;
        let old_zoom = b.zoom;

        let locked = b.plan.fields.iter().any(|f| f.value != f.original);
        if locked && b.preview.is_none() {
            b.preview = Some(b.form_preview(&self.worker, &b.plan.fields)?);
        }
        if !modal && !ctx.wants_keyboard_input() {
            let mut copy = false;
            ctx.input(|i| {
                back = i.key_pressed(Key::Escape);
                if i.modifiers.command {
                    if pdf && i.key_pressed(Key::S) {
                        save = Some(i.modifiers.shift)
                    }
                    if i.key_pressed(Key::Z) {
                        b.history(i.modifiers.shift)
                    }
                    if i.key_pressed(Key::Y) {
                        b.history(true)
                    }
                    if (i.key_pressed(Key::C) || i.events.contains(&Event::Copy))
                        && !b.selection.is_empty()
                    {
                        copy = true
                    }
                    if i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals) {
                        b.zoom *= 1.15
                    }
                    if i.key_pressed(Key::Minus) {
                        b.zoom /= 1.15
                    }
                    if i.key_pressed(Key::Num0) {
                        b.zoom = 1.
                    }
                } else {
                    if i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::PageDown) {
                        b.goto(b.at + 1)
                    }
                    if i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::PageUp) {
                        b.goto(b.at.saturating_sub(1))
                    }
                    if pdf {
                        for (k, t) in [
                            (Key::V, Tool::Select),
                            (Key::H, Tool::Highlight),
                            (Key::P, Tool::Pen),
                            (Key::T, Tool::Text),
                            (Key::E, Tool::Eraser),
                        ] {
                            if i.key_pressed(k) {
                                b.tool = t
                            }
                        }
                    }
                }
            });
            if copy {
                ctx.copy_text(b.selection.clone())
            }
        }
        {
            TopBottomPanel::top("tools")
                .frame(Frame::NONE.fill(bar).inner_margin(10))
                .show_animated(ctx, visible, |ui| -> Result<()> {
                    ui.horizontal_wrapped(|ui| {
                        if action(ui, "<  Library", false).clicked() {
                            back = true
                        }
                        ui.add_sized(
                            [
                                (ui.available_size_before_wrap().x - if pdf { 576. } else { 150. })
                                    .max(80.),
                                34.,
                            ],
                            Label::new(
                                RichText::new(format!(
                                    "{}{}",
                                    name(&b.path),
                                    if b.dirty() { " *" } else { "" }
                                ))
                                .strong(),
                            )
                            .truncate(),
                        );
                        ui.menu_button("View", |ui| {
                            if ui.checkbox(&mut b.invert, "Invert colors").clicked() {
                                ui.close_menu();
                            }
                            if ui
                                .selectable_label(s.fade > 0, "Auto-fade controls")
                                .clicked()
                            {
                                if s.fade == 0 {
                                    s.fade = s.last.max(1)
                                } else {
                                    s.last = s.fade;
                                    s.fade = 0
                                }
                            }
                            if ui.button("File info").clicked() {
                                ui.close_menu();
                                self.panel = Some(Panel::Info(b.path.clone()))
                            }
                            if ui.button("Settings").clicked() {
                                ui.close_menu();
                                self.panel = Some(Panel::Settings)
                            }
                        });
                        if ui.button("Convert").clicked() {
                            self.panel = Some(Panel::Convert)
                        }
                        if pdf {
                            if ui.button("Rotate").clicked() {
                                b.checkpoint();
                                b.plan.pages[b.at].rotate();
                            }
                            if ui
                                .add_enabled(!b.undo.is_empty(), Button::new("Undo"))
                                .clicked()
                            {
                                b.history(false)
                            }
                            if ui
                                .add_enabled(!b.redo.is_empty(), Button::new("Redo"))
                                .clicked()
                            {
                                b.history(true)
                            }
                            if ui.button("Compress").clicked() {
                                self.panel = Some(Panel::Compress)
                            }
                            if action(ui, "Save As", false).clicked() {
                                save = Some(true)
                            }
                            if ui
                                .add_enabled_ui(b.dirty(), |ui| action(ui, "Save", true))
                                .inner
                                .clicked()
                            {
                                save = Some(false)
                            }
                        }
                    });
                    if pdf {
                        ui.horizontal_wrapped(|ui| -> Result<()> {
                            for t in [
                                Tool::Select,
                                Tool::Highlight,
                                Tool::Pen,
                                Tool::Text,
                                Tool::Signature,
                                Tool::Eraser,
                            ] {
                                if ui.selectable_label(b.tool == t, format!("{t:?}")).clicked() {
                                    b.tool = t;
                                    b.draft.clear()
                                }
                            }
                            if b.tool == Tool::Text {
                                ui.add(
                                    TextEdit::singleline(&mut b.label)
                                        .hint_text("Type, then click page")
                                        .desired_width(150.),
                                );
                            }
                            if ui.button("Form").clicked() {
                                let fields = if b.plan.fields.is_empty() {
                                    output::fields(&b.export(0..b.plan.pages.len())?)?
                                } else {
                                    b.plan.fields.clone()
                                };
                                if fields.is_empty() {
                                    return Err("No editable fields found".into());
                                }
                                self.panel = Some(Panel::Forms(fields))
                            }
                            ui.add_enabled_ui(!locked, |ui| -> Result<()> {
                                if ui.button("Move").clicked() {
                                    self.requested = b.at + 1;
                                    self.panel = Some(Panel::Move)
                                }
                                if ui
                                    .add_enabled(b.plan.pages.len() > 1, Button::new("Delete"))
                                    .clicked()
                                {
                                    b.checkpoint();
                                    b.plan.pages.remove(b.at);
                                    b.goto(b.at)
                                }
                                if ui.button("Merge").clicked() {
                                    if let Some(paths) =
                                        FileDialog::new().add_filter("PDF", &["pdf"]).pick_files()
                                    {
                                        b.append(&self.worker, paths)?
                                    }
                                }
                                if ui.button("Split").clicked() {
                                    self.range = (b.at + 1).to_string();
                                    self.panel = Some(Panel::Split)
                                }
                                Ok(())
                            })
                            .inner?;
                            if locked {
                                ui.weak("Save fields before moving pages.");
                            }
                            Ok(())
                        })
                        .inner?;
                    }
                    Ok(())
                })
                .map(|r| r.inner)
                .transpose()?;
            TopBottomPanel::bottom("nav")
                .frame(Frame::NONE.fill(bar).inner_margin(10))
                .show_animated(ctx, visible, |ui| -> Result<()> {
                    ui.horizontal_wrapped(|ui| -> Result<()> {
                        if pdf {
                            if ui.selectable_label(b.rail, "Pages").clicked() {
                                b.rail = !b.rail
                            }
                            if ui.button("<").clicked() {
                                b.goto(b.at.saturating_sub(1))
                            }
                            let mut page = b.at + 1;
                            if ui
                                .add(DragValue::new(&mut page).range(1..=b.plan.pages.len()))
                                .changed()
                            {
                                b.goto(page - 1)
                            }
                            ui.label(format!("/ {}", b.plan.pages.len()));
                            if ui.button(">").clicked() {
                                b.goto(b.at + 1)
                            }
                            if action(ui, "Two pages", s.spread).clicked() {
                                s.spread = !s.spread;
                                b.goto(b.at)
                            }
                        }
                        if ui.button("-").clicked() {
                            b.zoom /= 1.15
                        }
                        if ui
                            .button(format!("{:.0}%", b.zoom * 100.))
                            .on_hover_text("Fit page")
                            .clicked()
                        {
                            b.zoom = 1.
                        }
                        if ui.button("+").clicked() {
                            b.zoom *= 1.15
                        }
                        if pdf {
                            let input = ui.add(
                                TextEdit::singleline(&mut b.search)
                                    .hint_text("Find in document")
                                    .desired_width(140.),
                            );
                            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::F)) {
                                input.request_focus()
                            }
                            if input.changed() {
                                b.found.clear()
                            }
                            if ui.button("Find").clicked()
                                || input.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter))
                            {
                                b.find()?;
                                if b.found.is_empty() {
                                    self.notice = Some(("No matches".into(), Instant::now()))
                                }
                            }
                            if !b.found.is_empty() {
                                if ui.button("Prev").clicked() {
                                    b.goto(
                                        *b.found
                                            .iter()
                                            .rev()
                                            .find(|&&i| i < b.at)
                                            .unwrap_or(b.found.last().unwrap()),
                                    )
                                }
                                if ui.button(format!("Next ({})", b.found.len())).clicked() {
                                    b.goto(
                                        *b.found.iter().find(|&&i| i > b.at).unwrap_or(&b.found[0]),
                                    )
                                }
                            }
                            if !b.selection.is_empty() && ui.button("Copy").clicked() {
                                ctx.copy_text(b.selection.clone())
                            }
                        }
                        Ok(())
                    })
                    .inner
                })
                .map(|r| r.inner)
                .transpose()?;
        }
        {
            SidePanel::left("pages")
                .exact_width(116.)
                .show_animated(ctx, b.rail && pdf, |ui| {
                    ScrollArea::vertical().show_rows(ui, 142., b.plan.pages.len(), |ui, rows| {
                        for i in rows {
                            let (rect, r) =
                                ui.allocate_exact_size(vec2(108., 142.), Sense::click());
                            if let Ok(tex) = b.render(ctx, i, 140) {
                                ui.painter().image(
                                    tex.id(),
                                    fit(rect.shrink(13.), tex.size_vec2()),
                                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                    Color32::WHITE,
                                );
                            }
                            ui.painter().text(
                                rect.center_bottom(),
                                Align2::CENTER_BOTTOM,
                                (i + 1).to_string(),
                                FontId::proportional(12.),
                                if b.at == i {
                                    ACCENT
                                } else {
                                    ui.visuals().text_color()
                                },
                            );
                            if r.clicked() {
                                b.goto(i)
                            }
                        }
                    });
                });
        }
        let swiped = CentralPanel::default()
            .frame(Frame::NONE.fill(if s.glass {
                Color32::TRANSPARENT
            } else if ctx.style().visuals.dark_mode {
                Color32::from_rgb(16, 18, 23)
            } else {
                Color32::from_rgb(229, 232, 238)
            }))
            .show(ctx, |ui| b.canvas(ui, s.spread && pdf, old_zoom, modal))
            .inner?;
        if s.swipe && swiped > 0. {
            if elapsed > 0.25 {
                self.swipe = 0.
            }
            self.swipe += swiped;
            if self.swipe > 115. {
                back = true
            }
        } else if swiped < 0. {
            self.swipe = 0.
        }
        if let Some(copy) = save {
            self.save_pdf(copy)?;
        }
        if back && !modal {
            self.back(ctx, false)?
        }
        Ok(())
    }
}
impl Book {
    fn render(&mut self, ctx: &Context, n: usize, limit: u32) -> Result<TextureHandle> {
        let p = &self.plan.pages[n];
        let k = (p.source, p.index, p.turns, self.invert, limit);
        if let Some(t) = self.textures.get(&k) {
            return Ok(t.clone());
        }
        let mut img = if let Some(im) = &self.image {
            im.thumbnail(limit, limit)
        } else {
            output::raster(
                self.preview
                    .as_mut()
                    .filter(|_| p.source == 0)
                    .unwrap_or(&mut self.docs[p.source]),
                p.index,
                limit as f32,
            )?
        };
        img = match p.turns {
            1 => img.rotate90(),
            2 => img.rotate180(),
            3 => img.rotate270(),
            _ => img,
        };
        if self.invert {
            img.invert()
        }
        let t = texture(ctx, &img);
        if self.textures.len() > 36 {
            self.textures.retain(|k, _| k.4 > 150)
        }
        if limit > 150 && self.textures.keys().filter(|k| k.4 > 150).count() >= 12 {
            self.textures.retain(|key, _| {
                key.4 <= 150
                    || key.4 == limit
                        && key.3 == self.invert
                        && key.0 == p.source
                        && key.1.abs_diff(p.index) < 5
            });
        }
        self.textures.insert(k, t.clone());
        Ok(t)
    }
    fn canvas(&mut self, ui: &mut Ui, spread: bool, old_zoom: f32, modal: bool) -> Result<f32> {
        let ctx = ui.ctx().clone();
        let area = ui.max_rect();
        let cols = if spread { 2 } else { 1 };
        let rows = self.plan.pages.len().div_ceil(cols);
        let (delta, z, mouse) =
            ctx.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
        let hot = !modal && mouse.is_some_and(|p| area.contains(p));
        if hot {
            self.zoom *= z
        }
        self.zoom = self.zoom.clamp(0.25, 4.);
        let base = (ctx.screen_rect().height() - 234.).max(190.);
        let height = base * self.zoom;
        let stride = height + 18.;
        let mut top = self.scroll * stride;
        if self.jump {
            top = ((self.at / cols) as f32 + self.scroll.fract()) * stride;
            self.jump = false
        }
        if hot {
            if z == 1. {
                top -= delta.y;
                self.pan += delta.x;
            }
            if self.zoom != old_zoom {
                let anchor = mouse.unwrap() - area.min;
                top += anchor.y * (self.zoom / old_zoom - 1.);
                self.pan += (area.width() / 2. - anchor.x + self.pan) * (self.zoom / old_zoom - 1.)
            }
        }
        let max = (rows as f32 * stride - area.height() + 18.).max(0.);
        top = top.clamp(0., max);
        let track = Rect::from_min_size(
            pos2(area.right() - 11., area.top() + 4.),
            vec2(7., area.height() - 8.),
        );
        let thumb = (track.height() * area.height() / (max + area.height()))
            .max(28.)
            .min(track.height());
        if max > 0. {
            let bar = ui.interact(track.expand(3.), Id::new("scroll"), Sense::click_and_drag());
            if (bar.dragged() || bar.clicked()) && !modal {
                if let Some(p) = bar.interact_pointer_pos() {
                    top = max
                        * ((p.y - track.top() - thumb / 2.) / (track.height() - thumb))
                            .clamp(0., 1.)
                }
            }
            ui.painter().rect_filled(
                Rect::from_min_size(
                    track.min + vec2(0., (track.height() - thumb) * top / max),
                    vec2(7., thumb),
                ),
                4,
                if bar.hovered() || bar.dragged() {
                    ACCENT
                } else {
                    Color32::from_gray(133)
                },
            );
        }
        self.scroll = top / stride;
        let row = ((top + (area.height() * 0.45).min(stride * 0.49)) / stride).floor() as usize;
        if self.at / cols != row {
            self.at = (row * cols).min(self.plan.pages.len() - 1)
        }
        let cell = (area.width() - 42.) / cols as f32;
        let mut swipe = 0.;
        for row in (top / stride) as usize..rows {
            let y = area.top() + 12. + row as f32 * stride - top;
            if y >= area.bottom() {
                break;
            }
            let start = row * cols;
            let mut visible = vec![];
            let mut width = 0.;
            for i in start..(start + cols).min(self.plan.pages.len()) {
                let limit = ((height.max(cell * self.zoom) * ctx.pixels_per_point() / 256.).ceil()
                    as u32
                    * 256)
                    .clamp(512, 2048);
                let tex = self.render(&ctx, i, limit)?;
                let size = tex.size_vec2();
                let size = size * (height / size.y).min(cell * self.zoom / size.x);
                width += size.x;
                visible.push((i, tex, size))
            }
            width += 12. * (visible.len() - 1) as f32;
            let bound = ((width - area.width() + 32.) / 2.).max(0.);
            if self.at / cols == row {
                self.pan = self.pan.clamp(-bound, bound);
                if bound == 0. && hot && delta.x.abs() > delta.y.abs() * 2. && z == 1. {
                    swipe = delta.x
                }
            }
            let mut x = area.center().x - width / 2. + self.pan.clamp(-bound, bound);
            for (i, tex, size) in visible {
                let rect = Rect::from_min_size(pos2(x, y + (height - size.y) / 2.), size);
                x += size.x + 12.;
                ui.painter()
                    .rect_filled(rect.expand(2.), 2, Color32::from_black_alpha(24));
                ui.painter().image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
                if self.image.is_none() {
                    self.markup(ui, rect, i, modal)?
                }
            }
        }
        Ok(swipe)
    }
}
impl Book {
    fn markup(&mut self, ui: &mut Ui, rect: Rect, n: usize, modal: bool) -> Result<()> {
        let r = ui.interact(rect, Id::new(("sheet", n)), Sense::click_and_drag());
        let local = |pt: Pos2| {
            let d = (rect.clamp(pt) - rect.min) / rect.size();
            [d.x, d.y]
        };
        let point = |[x, y]: [f32; 2]| rect.min + rect.size() * vec2(x, y);
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        if !modal {
            if r.clicked() || r.drag_started() {
                self.at = n;
                self.selection.clear();
                self.draft.clear();
                if let Some(pt) = ui
                    .input(|i| i.pointer.press_origin())
                    .or_else(|| r.interact_pointer_pos())
                {
                    self.draft.push(local(pt))
                }
            }
            if r.dragged() {
                if let Some(pt) = r.interact_pointer_pos() {
                    self.draft.push(local(pt))
                }
            }
            if (r.drag_stopped() || r.clicked()) && !self.draft.is_empty() {
                let points = std::mem::take(&mut self.draft);
                match self.tool {
                    Tool::Select => {
                        self.draft = points;
                    }
                    Tool::Eraser => {
                        let p = point(points[0]);
                        let hit = self.plan.pages[n].marks.iter().rposition(|m| {
                            let mut box_ = Rect::NOTHING;
                            for &v in &m.points {
                                box_.extend_with(point(v))
                            }
                            box_.expand(12.).contains(p)
                        });
                        if let Some(j) = hit {
                            self.checkpoint();
                            self.plan.pages[n].marks.remove(j);
                        }
                    }
                    Tool::Text if self.label.trim().is_empty() => {
                        return Err("Type a label in the toolbar first".into())
                    }
                    t if points.len() > 1 || t == Tool::Text => {
                        self.checkpoint();
                        self.plan.pages[n].marks.push(Mark {
                            tool: t,
                            points,
                            label: self.label.clone(),
                        })
                    }
                    _ => {}
                }
            }
        }
        let turn = self.plan.pages[n].turns;
        if self.found.contains(&n)
            || self.at == n && self.tool == Tool::Select && !self.draft.is_empty()
        {
            let sel = if self.at == n && self.tool == Tool::Select && !self.draft.is_empty() {
                Rect::from_two_pos(point(self.draft[0]), point(*self.draft.last().unwrap()))
                    .expand(2.)
            } else {
                Rect::NOTHING
            };
            let search = self.search.to_lowercase();
            let mut selected = vec![];
            let rotate = |mut p: [f32; 2]| {
                for _ in 0..turn {
                    p = [1. - p[1], p[0]]
                }
                point(p)
            };
            for w in self.words_at(n)? {
                let area = Rect::from_two_pos(rotate([w.x, w.y]), rotate([w.x + w.w, w.y + w.h]));
                if area.intersects(sel) {
                    selected.push(w.text.as_str());
                    painter.rect_filled(area, 1, Color32::from_rgba_unmultiplied(55, 129, 255, 92));
                } else if !search.is_empty()
                    && search
                        .split_whitespace()
                        .any(|q| w.text.to_lowercase().contains(q))
                {
                    painter.rect_filled(area, 1, Color32::from_rgba_unmultiplied(255, 178, 0, 105));
                }
            }
            if sel.is_positive() {
                self.selection = selected.join(" ")
            }
        }
        let draw = |tool, pts: &[[f32; 2]], label: &str| {
            if pts.is_empty() {
                return;
            }
            let a = point(pts[0]);
            match tool {
                Tool::Highlight => {
                    painter.rect_filled(
                        Rect::from_two_pos(a, point(*pts.last().unwrap())),
                        1,
                        Color32::from_rgba_unmultiplied(255, 211, 0, 105),
                    );
                }
                Tool::Text => {
                    painter.text(
                        a,
                        Align2::LEFT_BOTTOM,
                        label,
                        FontId::proportional(14. * self.zoom),
                        Color32::BLACK,
                    );
                }
                Tool::Signature | Tool::Pen => {
                    painter.add(Shape::line(
                        pts.iter().copied().map(point).collect(),
                        Stroke::new(2. * self.zoom, Color32::from_rgb(20, 72, 192)),
                    ));
                }
                _ => {}
            }
        };
        for m in &self.plan.pages[n].marks {
            draw(m.tool, &m.points, &m.label)
        }
        if self.at == n {
            draw(self.tool, &self.draft, &self.label)
        }
        Ok(())
    }
}
