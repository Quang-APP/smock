//! Colours at the tip of the pen: a wheel, what was used last, the set, and the brush's width.
use super::{icons::*, theme::*, widgets::*, *};
use crate::studio::Studio;
use egui::{Color32, Mesh, Sense, Stroke};
use std::{f32::consts::TAU, time::Instant};

/// Where it is, and since when; and since when it is on its way out.
#[derive(Clone, Copy)]
pub struct Quick { pub at: glam::Vec2, pub born: Instant, pub shut: Option<Instant> }
impl Quick { pub fn new(at: glam::Vec2) -> Self { Self { at, born: Instant::now(), shut: None } } }

const W: f32 = 216.0;
const R: f32 = W * 0.5;
const RING: f32 = 17.0;

pub fn show(ctx: &egui::Context, st: &mut Studio, full: Rect) {
    let Some(q) = st.quick else { return };
    let calm = motion::calm();
    let k = if calm { 1.0 } else { let u = (q.born.elapsed().as_secs_f32() / 0.16).min(1.0); 1.0 - (1.0 - u).powi(3) };
    let k = k * q.shut.map_or(1.0, |s| 1.0 - (s.elapsed().as_secs_f32() / if calm { 0.001 } else { 0.11 }).min(1.0));
    if q.shut.is_some() && k <= 0.0 { st.quick = None; return; }
    if k < 1.0 { ctx.request_repaint(); }
    let ppp = ctx.pixels_per_point();
    let tip = pos2(q.at.x / ppp, q.at.y / ppp);
    let pad = 12.0;
    let id = Id::unique("quick");
    let tall = ctx.memory(|m| m.area_rect(id)).map_or(340.0, |r| r.height());
    // The middle of the wheel lies under the tip, as far as the window allows.
    let corner = tip - vec2(R + pad, R + pad);
    let corner = pos2(corner.x.clamp(full.left() + 8.0, (full.right() - W - pad * 2.0 - 8.0).max(8.0)), corner.y.clamp(full.top() + 8.0, (full.bottom() - tall - 8.0).max(8.0)));
    let mut done = false;
    let r = egui::Area::new(id).order(Order::Foreground).fixed_pos(corner.round()).constrain(false).show(ctx, |ui| {
        ui.set_opacity(k);
        card().inner_margin(pad as i8).corner_radius(20).show(ui, |ui| {
            ui.set_width(W);
            ui.spacing_mut().item_spacing.y = 10.0;
            if st.editing_mask() {
                title(ui, tr("Editing layer mask"));
                ui.horizontal(|ui| {
                    if button_w(ui, None, tr("Hide (black)"), st.mask_gray == 0.0, Some((W-6.0)*0.5)).clicked() { st.mask_gray = 0.0; done = true; }
                    if button_w(ui, None, tr("Reveal (white)"), st.mask_gray == 1.0, Some((W-6.0)*0.5)).clicked() { st.mask_gray = 1.0; done = true; }
                });
                slide(ui, &mut st.mask_gray, Slide { name: tr("Mask brush"), min: 0.0, max: 1.0, curve: false, show: &|v| format!("{:.0}%",v*100.0) }, W);
            } else {
            done |= wheel(ui, st);
            if st.set.last.is_empty() { st.set.last = vec![st.set.color, st.set.other]; }
            for (own, list) in [(false, st.set.last.clone()), (true, st.set.palette.clone())] {
                const N: usize = 9;
                let s = (W - 5.0 * (N as f32 - 1.0)) / N as f32;
                egui::Grid::new(("quick-dots", own)).spacing(vec2(5.0, 5.0)).min_col_width(s).min_row_height(s).show(ui, |ui| for (i, c) in list.iter().take(if own { 27 } else { N }).enumerate() {
                    if swatch(ui, *c, vec2(s, s), crate::engine::byte(*c) == crate::engine::byte(st.set.color)).clicked() { st.set_color(*c); done = true; }
                    if i % N == N - 1 { ui.end_row(); }
                });
            }
            }
            let mut b = st.brush().size;
            let pixel = st.brush().tip == crate::engine::brush::Tip::Pixel;
            if slide(ui, &mut b, Slide { name: tr("Size"), min: 1.0, max: if pixel { 64.0 } else { 600.0 }, curve: true, show: &|v| if v < 10.0 && v.fract() > 0.05 { format!("{v:.1}") } else { format!("{v:.0}") } }, W).changed() { st.brush_mut().size = if pixel { b.round() } else { b }; }
        });
    }).response;
    if !calm { let s = 0.93 + 0.07 * k; let c = r.rect.min.to_vec2() + vec2(R + pad, R + pad); ctx.set_transform_layer(r.layer_id, egui::emath::TSTransform::from_translation(c) * egui::emath::TSTransform::from_scaling(s) * egui::emath::TSTransform::from_translation(-c)); }
    ctx.move_to_top(r.layer_id);
    let out = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !r.rect.expand(4.0).contains(p)));
    if (done || out) && q.shut.is_none() && q.born.elapsed().as_millis() > 60 { st.shut_quick(); ctx.request_repaint(); }
}

/// The ring of hues with strength and light inside. True once a colour was chosen in the middle.
fn wheel(ui: &mut Ui, st: &mut Studio) -> bool { let mut c = st.set.color; let done = ring(ui, Id::unique("hsv"), W, &mut c); if c != st.set.color { st.set_color(c); } done }
/// The same for any colour; the course mixes with it, too.
pub fn ring(ui: &mut Ui, id: Id, wide: f32, color: &mut [f32; 3]) -> bool {
    let (r_, band) = (wide * 0.5, RING * (wide / W).sqrt());
    let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() <= 0.003);
    let mut c: [f32; 3] = ui.data(|d| d.get_temp(id)).filter(|c| near(side::rgb(*c), *color)).unwrap_or_else(|| side::hsv(*color));
    let old = c;
    let (r, resp) = ui.allocate_exact_size(vec2(wide, wide), Sense::click_and_drag());
    let o = r.center();
    let p = ui.painter();
    const N: u32 = 90;
    let dir = |a: f32| vec2(a.cos(), a.sin());
    let mut m = Mesh::default();
    // One more thin rim on each side, see-through at its end, keeps the ring smooth.
    for i in 0..=N { let h = i as f32 / N as f32; let col = color32(side::rgb([h % 1.0, 1.0, 1.0])); let d = dir(h * TAU); for (k, c) in [(r_ + 0.6, Color32::TRANSPARENT), (r_ - 0.4, col), (r_ - band, col), (r_ - band - 1.0, Color32::TRANSPARENT)] { m.colored_vertex(o + d * k, c); } }
    for i in 0..N { for j in 0..3 { let a = i * 4 + j; m.add_triangle(a, a + 1, a + 5); m.add_triangle(a, a + 5, a + 4); } }
    p.add(m);
    let s = ((r_ - band - 9.0) * std::f32::consts::FRAC_1_SQRT_2).floor();
    let q = Rect::from_center_size(o, vec2(s, s) * 2.0);
    let hue = color32(side::rgb([c[0], 1.0, 1.0]));
    side::field(p, q, hue, 8.0, theme().panel);
    let part = id.with("part");
    let from = ui.input(|i| i.pointer.press_origin());
    if (resp.is_pointer_button_down_on() || resp.clicked()) && let Some(at) = resp.interact_pointer_pos() {
        let start = from.unwrap_or(at);
        let ring = ui.data(|d| d.get_temp::<bool>(part)).unwrap_or((start - o).length() > r_ - band - 4.0);
        ui.data_mut(|d| d.insert_temp(part, ring));
        if ring { c[0] = ((at - o).angle() / TAU).rem_euclid(1.0).min(0.9999); if c[1] < 0.02 { c[1] = 0.7; } if c[2] < 0.05 { c[2] = 0.8; } } else { c[1] = ((at.x - q.left()) / q.width()).clamp(0.0, 1.0); c[2] = 1.0 - ((at.y - q.top()) / q.height()).clamp(0.0, 1.0); }
    }
    let mut done = false;
    if resp.clicked() || resp.drag_stopped() { done = !ui.data(|d| d.get_temp::<bool>(part)).unwrap_or(true); }
    if !resp.is_pointer_button_down_on() { ui.data_mut(|d| d.remove::<bool>(part)); }
    let knob = |at: egui::Pos2, r: f32, f: Color32| { p.circle(at, r, f, Stroke::new(2.0, Color32::WHITE)); p.circle_stroke(at, r + 1.5, Stroke::new(1.0, Color32::from_black_alpha(90))); };
    knob(o + dir(c[0] * TAU) * (r_ - RING * 0.5), 7.0, color32(side::rgb([c[0], 1.0, 1.0])));
    knob(pos2(q.left() + c[1] * q.width(), q.bottom() - c[2] * q.height()), 7.0, color32(side::rgb(c)));
    if c != old { *color = side::rgb(c); }
    ui.data_mut(|d| d.insert_temp(id, c));
    let _ = PALETTE;
    done
}
