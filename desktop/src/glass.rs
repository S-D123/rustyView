//! Optical bevel adapted from ziuus/liquid-glass, see LICENSE-liquid-glass.
use super::*;
use spring::{Spring, SpringParams};
pub const ACCENT: Color32 = Color32::from_rgb(225, 75, 30);
pub fn motion(ctx: &Context, id: Id, target: bool) -> f32 {
    let dt = ctx.input(|i| i.stable_dt);
    let (v, moving) = ctx.data_mut(|data| {
        let s = data
            .get_temp_mut_or_insert_with(id, || Spring::with_params(0., SpringParams::snappy()));
        if s.target != target as u8 as f32 {
            s.set_target(target as u8 as f32)
        }
        s.update(dt);
        (s.value, !s.is_at_rest())
    });
    if moving {
        ctx.request_repaint()
    }
    v
}
fn backdrop(x: f32, y: f32, dark: bool) -> [f32; 3] {
    let tint = 0.5 + 0.5 * (x * 0.034 + y * 0.083).sin();
    if dark {
        [51. + 12. * tint, 64. + 9. * tint, 86. + 8. * tint]
    } else {
        [224. + 24. * tint, 236. + 13. * tint, 255.]
    }
}
fn lens(dark: bool, width: usize) -> ColorImage {
    let mut im = ColorImage::new([width, 76], Color32::TRANSPARENT);
    for y in 0..76 {
        for x in 0..width {
            let p = vec2(x as f32 - (width as f32 - 1.) / 2., y as f32 - 37.5);
            let end = (width as f32 / 2. - 38.).max(0.);
            let q = vec2(p.x - p.x.clamp(-end, end), p.y);
            let depth = 38. - q.length();
            if depth <= 0. {
                continue;
            }
            let n = q.normalized();
            let rim = (1. - depth / 12.).clamp(0., 1.);
            let angle = rim.asin();
            let shift = (angle - (rim / 1.48).asin()).tan() * 21.;
            let mut c = [0.; 3];
            for (i, v) in c.iter_mut().enumerate() {
                let uv = p - n * shift * (1. + (i as f32 - 1.) * 0.12 * rim);
                let light = (0.18 - 0.42 * n.y - 0.22 * n.x) * rim.powi(4);
                *v = backdrop(uv.x, uv.y, dark)[i] + light * 170. - rim * 13.;
            }
            im[(x, y)] = Color32::from_rgba_unmultiplied(
                c[0] as u8,
                c[1] as u8,
                c[2] as u8,
                (depth.min(1.) * (155. + rim * 100.)) as u8,
            );
        }
    }
    im
}
pub fn surface(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(22, 30, 46, 164)
    } else {
        Color32::from_rgba_premultiplied(155, 158, 160, 160)
    }
}

fn sky(ctx: &Context, dark: bool) {
    let id = Id::new(("sky", dark));
    let texture = ctx
        .data(|d| d.get_temp::<TextureHandle>(id))
        .unwrap_or_else(|| {
            let mut image = ColorImage::new([64, 64], Color32::TRANSPARENT);
            for y in 0..64 {
                for x in 0..64 {
                    let p = pos2(x as f32, y as f32) / 63.;
                    let glow = |x, y| (-6. * p.distance_sq(pos2(x, y))).exp();
                    let violet = glow(0.25, 0.);
                    let teal = glow(0.98, 0.72);
                    let rgb = if dark {
                        [
                            17. + 49. * violet,
                            24. + 34. * violet + 57. * teal,
                            39. + 76. * violet + 59. * teal,
                        ]
                    } else {
                        [
                            237. - 33. * violet - 60. * teal,
                            242. - 40. * violet - 9. * teal,
                            251. + 4. * violet - 12. * teal,
                        ]
                    };
                    image[(x, y)] = Color32::from_rgb(rgb[0] as u8, rgb[1] as u8, rgb[2] as u8);
                }
            }
            let t = ctx.load_texture("sky", image, TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(id, t.clone()));
            t
        });
    ctx.layer_painter(LayerId::background()).image(
        texture.id(),
        ctx.screen_rect(),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
}

pub fn theme(ctx: &Context, dark: bool, glass: bool) {
    if glass {
        sky(ctx, dark);
    }
    if dark != ctx.style().visuals.dark_mode {
        ctx.set_visuals(if dark {
            Visuals::dark()
        } else {
            Visuals::light()
        })
    }
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(9., 9.);
        s.spacing.button_padding = vec2(11., 7.);
        s.visuals.panel_fill = if glass {
            Color32::TRANSPARENT
        } else if dark {
            Color32::from_rgb(28, 31, 38)
        } else {
            Color32::from_rgb(249, 249, 251)
        };
        s.visuals.window_fill = if dark {
            Color32::from_rgb(38, 42, 52)
        } else {
            Color32::WHITE
        };
        s.visuals.window_corner_radius = 16.into();
        s.visuals.selection.bg_fill = if glass {
            if dark {
                Color32::from_rgb(68, 83, 116)
            } else {
                Color32::from_rgb(201, 218, 250)
            }
        } else {
            ACCENT.gamma_multiply(0.5)
        };
        s.visuals.hyperlink_color = ACCENT;
        s.visuals.override_text_color = Some(if dark {
            Color32::from_gray(225)
        } else {
            Color32::from_gray(44)
        });
        s.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        for state in [
            &mut s.visuals.widgets.inactive,
            &mut s.visuals.widgets.hovered,
            &mut s.visuals.widgets.active,
        ] {
            state.corner_radius = if glass { 16.into() } else { 8.into() };
        }
        s.visuals.extreme_bg_color = match (glass, dark) {
            (true, _) => surface(dark),
            (false, true) => Visuals::dark().extreme_bg_color,
            (false, false) => Visuals::light().extreme_bg_color,
        };
        s.visuals.widgets.inactive.weak_bg_fill = if glass {
            if dark {
                Color32::from_rgba_premultiplied(19, 21, 26, 34)
            } else {
                Color32::from_rgba_premultiplied(122, 129, 142, 144)
            }
        } else if dark {
            Color32::from_rgb(52, 57, 68)
        } else {
            Color32::from_rgb(234, 236, 241)
        };
    });
    ctx.data_mut(|d| d.insert_temp(Id::new("glass"), glass));
}
pub fn action(ui: &mut Ui, text: &str, active: bool) -> Response {
    let glass = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(Id::new("glass")).unwrap_or(false));
    let dark = ui.visuals().dark_mode;
    let font = FontId::proportional(14.);
    let size = ui
        .painter()
        .layout_no_wrap(text.into(), font.clone(), Color32::WHITE)
        .size();
    let (rect, r) = ui.allocate_exact_size(vec2((size.x + 26.).max(35.), 34.), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), text));
    let r = r.on_hover_cursor(CursorIcon::PointingHand);
    let hover = motion(ui.ctx(), r.id.with("hover"), r.hovered() || r.has_focus());
    let down = motion(ui.ctx(), r.id.with("press"), r.is_pointer_button_down_on());
    let width = (rect.width() * 76. / rect.height()).round() as usize;
    let rect = rect.expand(hover * 1.4 - down * 2.2);
    let painter = ui.painter();
    let radius = if glass { 17 } else { 9 };
    if glass {
        let texture = ui
            .ctx()
            .data(|d| d.get_temp::<TextureHandle>(Id::new(("lens", dark, width))))
            .unwrap_or_else(|| {
                let t = ui
                    .ctx()
                    .load_texture("glass", lens(dark, width), TextureOptions::LINEAR);
                ui.ctx()
                    .data_mut(|d| d.insert_temp(Id::new(("lens", dark, width)), t.clone()));
                t
            });
        painter.rect_filled(
            rect.translate(vec2(0., 2.)),
            radius,
            Color32::from_black_alpha(22),
        );
        painter.image(
            texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
    }
    if active {
        painter.rect_filled(
            rect,
            radius,
            if glass {
                Color32::from_rgba_unmultiplied(196, 60, 17, 235)
            } else {
                ACCENT
            },
        );
    } else if !glass {
        painter.rect_filled(rect, radius, ui.visuals().widgets.inactive.weak_bg_fill);
    }
    painter.rect_filled(
        rect,
        radius,
        Color32::from_rgba_unmultiplied(254, 125, 57, (hover * 54.) as u8),
    );
    if r.has_focus() {
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(2.0_f32, ACCENT),
            StrokeKind::Outside,
        );
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font,
        if active {
            Color32::WHITE
        } else {
            ui.visuals().strong_text_color()
        },
    );
    r
}
#[test]
fn lens_has_clear_corners_and_rim() {
    let l = lens(false, 320);
    assert_eq!(l[(0, 0)].a(), 0);
    assert!((128..255).contains(&l[(160, 38)].a()));
    assert_ne!(l[(160, 1)], l[(160, 74)]);
}
