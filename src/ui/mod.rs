//! Everything that can be pressed.
pub mod bar;
pub mod brushes;
pub mod canvas;
pub mod cut;
pub mod dialogs;
pub mod gradient;
pub mod home;
pub mod icons;
pub mod motion;
pub mod sheets;
pub mod options;
pub mod quick;
pub mod refs;
pub mod side;
pub mod theme;
pub mod widgets;

use crate::{i18n::tr, studio::{Act, Studio}};
use egui::{Align2, Id, Order, Rect, Ui, pos2, vec2};
use std::collections::HashMap;
use theme::*;
use widgets::*;

/// What the window should do, and what it looks like now.
#[derive(Default)]
pub struct Win { pub maximized: bool, pub full: bool, pub focused: bool, pub min: bool, pub max: bool, pub close: bool, pub drag: bool, pub full_toggle: bool, pub dropping: bool, pub copy: Option<Copied> }
pub enum Copied { Picture(u32, u32, Vec<u8>) }

/// Pictures the interface shows, kept on the graphics card.
#[derive(Default)]
pub struct Shelf { pub map: HashMap<(u8, u64), egui::TextureHandle> }
impl Shelf {
    pub fn get(&mut self, ctx: &egui::Context, key: (u8, u64), make: impl FnOnce() -> (u32, u32, Vec<u8>)) -> egui::TextureHandle {
        self.map.entry(key).or_insert_with(|| { let (w, h, px) = make(); ctx.load_texture("shelf", egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px), egui::TextureOptions::LINEAR) }).clone()
    }
}
pub const BAR: f32 = 44.0;
pub const SIDE: f32 = 264.0;

pub fn show(ui: &mut Ui, st: &mut Studio, win: &mut Win, shelf: &mut Shelf) {
    block_background_hints(st.dialog.is_some());
    let ctx = ui.ctx().clone();
    let full = ui.max_rect();
    let show = !st.zen || st.doc.is_none();
    let k = motion::ease(&ctx, Id::unique("zen"), show, 0.2);
    let mut rest = full;
    if k > 0.0 {
        let r = Rect::from_min_size(full.min - vec2(0.0, BAR * (1.0 - k)), vec2(full.width(), BAR));
        rest.min.y = r.max.y.max(full.min.y);
        let mut u = ui.new_child(egui::UiBuilder::new().id_salt("bar").max_rect(r));
        bar::show(&mut u, st, win);
    }
    if st.class.is_some() && st.doc.is_none() { st.class_show(ui, rest); }
    else if st.doc.is_none() {
        let k = motion::enter(&ctx, Id::unique("home"), 0.0, 0.3);
        let mut u = ui.new_child(egui::UiBuilder::new().id_salt("home").max_rect(rest));
        let t = theme();
        u.painter().rect_filled(rest, egui::CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 }, if t.dark { egui::Color32::from_gray(36) } else { t.panel });
        u.set_opacity(k);
        home::show(&mut u, st, shelf);
    } else {
        let mut area = rest;
        if k > 0.0 {
            let r = Rect::from_min_size(pos2(full.right() - SIDE * k, rest.top()), vec2(SIDE, rest.height()));
            area.max.x = r.left();
            let mut u = ui.new_child(egui::UiBuilder::new().id_salt("side").max_rect(r));
            side::show(&mut u, st, shelf);
        }
        area = refs::show(ui, st, area);
        canvas::show(ui, st, area);
        if k > 0.02 { options::rail(&ctx, st, area, k); options::show(&ctx, st, area, k, shelf); }
        if !show { zen_hint(&ctx, area); }
    }
    if st.doc.is_some() { quick::show(&ctx, st, full); cut::show(&ctx, st, full); }
    toasts(&ctx, st, full, k);
    dialogs::show(&ctx, st, win, full);
    if win.dropping { drop_here(&ctx, st, full); }
    // The window's own edge, since it brings its own frame.
    if !win.maximized && !win.full { ui.ctx().layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("edge"))).rect_stroke(full, 12.0, egui::Stroke::new(1.0, theme().line), egui::StrokeKind::Inside); }
}

fn zen_hint(ctx: &egui::Context, area: Rect) {
    let u = 1.0 - motion::enter(ctx, Id::unique("zen-hint"), 1.2, 0.8);
    if u <= 0.01 { return; }
    let t = theme();
    let p = ctx.layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("zen-hint")));
    let g = p.layout_no_wrap(tr("Press Tab to show the tools").into(), font(13.0), t.text.gamma_multiply(u));
    let r = Rect::from_center_size(pos2(area.center().x, area.bottom() - 40.0), g.size() + vec2(28.0, 16.0));
    p.rect_filled(r, r.height() / 2.0, t.panel.gamma_multiply(u));
    p.galley(r.center() - g.size() * 0.5, g, t.text);
}

fn toasts(ctx: &egui::Context, st: &mut Studio, full: Rect, k: f32) {
    let t = theme();
    let mut act: Option<Act> = None;
    let mut y = full.bottom() - 22.0;
    let mid = if st.doc.is_some() { full.center().x - SIDE * 0.5 * k } else { full.center().x };
    let long = |b: &crate::studio::Toast| if b.bad || b.act.is_some() { 7.0 } else { 3.4 };
    for (i, b) in st.toasts.iter().enumerate().rev() {
        let age = b.born.elapsed().as_secs_f32();
        let a = (age / 0.22).min(1.0);
        let a = 1.0 - (1.0 - a).powi(3);
        let o = ((long(b) - age) / 0.25).clamp(0.0, 1.0);
        if a < 1.0 || o < 1.0 { ctx.request_repaint(); } else { ctx.request_repaint_after(std::time::Duration::from_secs_f32((long(b) - 0.25 - age).max(0.01))); }
        let r = egui::Area::new(Id::unique(("toast", i))).order(Order::Tooltip).pivot(Align2::CENTER_BOTTOM).fixed_pos(pos2(mid, y + 14.0 * (1.0 - a))).show(ctx, |ui| {
            ui.set_opacity(a * o);
            egui::Frame::new().fill(t.text).corner_radius(18).inner_margin(egui::Margin { left: 14, right: if b.act.is_some() { 6 } else { 16 }, top: 0, bottom: 0 }).shadow(shadow()).show(ui, |ui| {
                ui.set_height(36.0);
                ui.horizontal_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 36.0), egui::Sense::hover());
                    if b.bad { icons::WARNING } else { icons::CHECK }.paint(ui.painter(), r.center(), 15.0, true, t.panel);
                    ui.add(egui::Label::new(egui::RichText::new(&b.text).font(font(13.0)).color(t.panel)).wrap_mode(egui::TextWrapMode::Extend));
                    if let Some((name, a)) = &b.act {
                        let g = ui.painter().layout_no_wrap(tr(name).into(), bold(12.5), t.panel);
                        let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 22.0, 26.0), egui::Sense::click());
                        ui.painter().rect_filled(r, 13.0, t.panel.gamma_multiply(if resp.hovered() { 0.2 } else { 0.1 }));
                        ui.painter().galley(r.center() - g.size() * 0.5, g, t.panel);
                        if resp.clicked() { act = Some(a.clone()); }
                    }
                });
            });
        }).response.rect;
        y -= (r.height() + 8.0) * a;
    }
    st.toasts.retain(|b| b.born.elapsed().as_secs_f32() < long(b));
    if let Some(a) = act { st.act(a); }
    // Longer work, at the bottom left of the picture.
    for (i, j) in st.jobs.iter().enumerate() {
        let done = j.done.load(std::sync::atomic::Ordering::Relaxed) as f32 / 100.0;
        egui::Area::new(Id::unique(("job", i))).order(Order::Tooltip).pivot(Align2::CENTER_BOTTOM).fixed_pos(pos2(mid, y)).show(ctx, |ui| {
            ui.set_opacity(motion::enter(ctx, Id::unique(("job", j.what)), 0.15, 0.2));
            card().inner_margin(12).show(ui, |ui| {
                ui.set_width(220.0);
                ui.label(format!("{}…", tr(j.what)));
                let (r, _) = ui.allocate_exact_size(vec2(220.0, 4.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 2.0, t.raised);
                let k = ctx.animate_value_with_time(Id::unique(("job-k", j.what)), done.max(0.04), 0.2);
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * k, 4.0)), 2.0, t.on);
            });
        });
        y -= 58.0;
    }
}

fn drop_here(ctx: &egui::Context, st: &Studio, full: Rect) {
    let t = theme();
    let k = motion::enter(ctx, Id::unique("drop"), 0.0, 0.16);
    let p = ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("drop")));
    p.rect_filled(full, 12.0, t.table.gamma_multiply(0.72 * k));
    let text = if st.doc.is_none() { tr("Drop to open") } else if st.has_model() { tr("Drop on the model for a sticker, on the texture for a layer") } else { tr("Adds a new layer") };
    let r = Rect::from_center_size(full.center(), vec2(420.0, 130.0) * (0.94 + 0.06 * k));
    p.rect_filled(r, 18.0, t.panel.gamma_multiply(k));
    icons::DOWNLOAD.paint(&p, r.center() - vec2(0.0, 20.0), 34.0, false, t.text.gamma_multiply(k));
    p.text(r.center() + vec2(0.0, 28.0), Align2::CENTER_CENTER, text, font(14.0), t.text.gamma_multiply(k));
}
