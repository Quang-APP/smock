//! Our own icons: sheets of coloured paper on one another. What a colour means is the same in Smock and Ply.
//! They are drawn on the processor when first needed and kept in one picture; they move when their button is
//! touched, and once at rest nothing is drawn any more. Both apps hold this same file.
#![allow(dead_code)]
use super::icons::*;
use egui::{Color32, Context, Id, Painter, Pos2, Rect, Response, TextureHandle, TextureOptions, pos2, vec2};
use std::{cell::Cell, collections::HashMap, f32::consts::{PI, TAU}};
use tiny_skia as sk;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Icon(pub u16);
/// What it is, how thick its line (nothing: a filled shape; less than nothing: one with round corners), its outline.
pub type Sheet = (char, f32, &'static str);

/// What an icon is about decides what it wears.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Family { Bones, Cuts, Time, Motion, Files, Plain }
impl Family {
    /// The front sheet and the one behind it, on a dark ground or on a light one.
    pub const fn colours(self, dark: bool) -> (Color32, Color32) {
        const fn c(v: u32) -> Color32 { Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }
        match (self, dark) {
            (Family::Bones, true) => (c(0x3ec9b0), c(0x1c7f86)), (Family::Bones, false) => (c(0x0c8674), c(0x0a5560)),
            (Family::Cuts, true) => (c(0xff7f6a), c(0xb5405f)), (Family::Cuts, false) => (c(0xd8432f), c(0x8f2a4c)),
            (Family::Time, true) => (c(0xffc64d), c(0xd9772e)), (Family::Time, false) => (c(0xb56e00), c(0x823a0a)),
            (Family::Motion, true) => (c(0xb79bff), c(0x6a55cf)), (Family::Motion, false) => (c(0x7856dc), c(0x4a359e)),
            (Family::Files, true) => (c(0x6db8ff), c(0x3767c4)), (Family::Files, false) => (c(0x2172c8), c(0x1f4c99)),
            (Family::Plain, true) => (c(0xf5f1e8), c(0x8f8a80)), (Family::Plain, false) => (c(0x2b2a27), c(0x8a857b)),
        }
    }
    pub const fn front(self, dark: bool) -> Color32 { self.colours(dark).0 }
    /// The ground under something chosen: its own colour, far enough down to leave the icon readable.
    pub fn tile(self, panel: Color32, dark: bool) -> Color32 {
        if self == Family::Plain { return panel.lerp_to_gamma(self.front(dark), if dark { 0.2 } else { 0.14 }); }
        panel.lerp_to_gamma(self.front(dark), if dark { 0.24 } else { 0.17 })
    }
}

/// How a sheet can move.
#[derive(Clone, Copy)]
enum How {
    /// Swings about a point and comes to rest: degrees, x, y.
    Swing(f32, f32, f32),
    /// Tips over and back: degrees, x, y.
    Tip(f32, f32, f32),
    /// Turns once, by an angle that leaves it looking the same: degrees, x, y.
    Spin(f32, f32, f32),
    /// Goes there and springs back.
    Go(f32, f32),
    /// Leaves in that direction and comes in from the other side.
    Pass(f32, f32),
    /// Draws itself; only for lines.
    Draw,
    /// Grows or shrinks for a moment: across, down, about x, y.
    Beat(f32, f32, f32, f32),
}
use How::*;
/// Which sheets (one bit each, holes go with what they are in), how, after how long, for how long.
type Step = (u32, How, f32, f32);
const ALL: u32 = !0;
const FRONT: u32 = 1 << 30;
const BACK: u32 = 1 << 31;

fn steps(i: Icon) -> &'static [Step] {
    macro_rules! s { ($($m:expr, $h:expr, $d:expr, $l:expr);* $(;)?) => { { const S: &[Step] = &[$(($m, $h, $d, $l)),*]; S } } }
    match i {
        BRUSH => s![ALL, Swing(-14., 20., 4.), 0., 0.75],
        ERASER => s![0b011, Go(-2.2, 0.4), 0., 0.55; 0b100, Beat(0.5, 1., 21., 20.), 0., 0.6],
        BLEND => s![FRONT, Go(0., 2.), 0., 0.5; BACK, Beat(1.08, 0.9, 15., 21.), 0.06, 0.6],
        BUCKET => s![0b1110, Swing(-12., 11., 11.), 0., 0.75; 1, Pass(0., 5.), 0.12, 0.5],
        PICK | PEN | SCRIBBLE | PIXELS => s![ALL, Go(1.5, -1.5), 0., 0.5; FRONT, Go(0.7, -0.7), 0.04, 0.45],
        TUNE => s![0b0100, Go(7., 0.), 0., 0.6; 0b1000, Go(-7., 0.), 0.05, 0.6],
        SUN => s![BACK, Spin(45., 12., 12.), 0., 0.65; FRONT, Beat(0.84, 0.84, 12., 12.), 0., 0.5],
        SETTINGS => s![ALL, Spin(45., 12., 12.), 0., 0.7],
        SCISSORS => s![0b00011, Swing(13., 12., 11.), 0., 0.6; 0b11000, Swing(-13., 12., 11.), 0., 0.6],
        CUT => s![FRONT, Go(1.1, -0.9), 0., 0.5; BACK, Go(-1.1, 0.9), 0., 0.5],
        JOINT => s![FRONT, Swing(-16., 11.2, 12.7), 0., 0.75],
        BONE => s![FRONT, Swing(9., 12., 12.), 0., 0.7],
        WEIGHT => s![1, Go(-1.1, 0.), 0., 0.5; 2, Go(1.1, 0.), 0., 0.5],
        LINE | PATH | CHECK | GRAPH | STEADY | SMOOTH => s![FRONT, Draw, 0., 0.42],
        MOVE | TRANSLATE => s![FRONT, Beat(1.14, 1., 12., 12.), 0., 0.5; BACK, Beat(1., 1.14, 12., 12.), 0.05, 0.5],
        SCALE => s![0b1100, Go(1.1, -1.1), 0., 0.5; 0b0011, Go(-1.1, 1.1), 0., 0.5],
        ROTATE | SYNC | LOOP => s![ALL, Spin(360., 12., 12.), 0., 0.75],
        RESET => s![ALL, Spin(-360., 12., 12.), 0., 0.75],
        HAND => s![ALL, Swing(11., 12., 22.), 0., 0.75],
        KEYFRAME | KEY_ADD | KEY_COPY => s![FRONT, Beat(0.84, 0.84, 9., 11.), 0., 0.45; BACK, Go(1., 0.6), 0., 0.5],
        PLAY | END | NEXT_KEY | RIGHT => s![FRONT, Go(1.5, 0.), 0., 0.45],
        START | PREV_KEY | LEFT => s![FRONT, Go(-1.5, 0.), 0., 0.45],
        PAUSE => s![FRONT, Beat(1., 0.8, 12., 12.), 0., 0.4; BACK, Beat(1., 0.8, 12., 12.), 0.07, 0.4],
        EVENT => s![FRONT, Beat(0.84, 1., 6.6, 9.), 0., 0.5],
        SWAY => s![FRONT, Swing(9., 7., 3.), 0., 0.9; BACK, Swing(9., 15., 3.), 0.09, 0.9],
        ONION => s![FRONT, Go(-1., 0.), 0., 0.5; 1, Go(1., 0.), 0., 0.5],
        FLIP | MIRROR_V | FLIP_VIEW => s![FRONT, Beat(0.2, 1., 12., 12.), 0., 0.5; BACK, Beat(0.2, 1., 12., 12.), 0.06, 0.5],
        LAYERS => s![FRONT, Go(0., -1.2), 0., 0.5; BACK, Go(0., 0.9), 0., 0.5],
        LAYER_PLUS => s![0b1111 & !0b0011, Spin(90., 18.6, 5.6), 0., 0.5; 2, Go(0., -0.8), 0., 0.5],
        FOLDER => s![FRONT, Beat(1., 0.86, 12., 20.), 0., 0.5],
        EXPORT => s![FRONT, Pass(0., -6.), 0., 0.5],
        DOWNLOAD => s![FRONT, Pass(0., 6.), 0., 0.5],
        GAME => s![1, Swing(7., 12., 14.), 0., 0.6; FRONT, Go(0., -1.), 0., 0.5],
        SAVE => s![0b10, Go(0., 1.4), 0., 0.45; 0b100, Go(0., -1.), 0.05, 0.45],
        LINK => s![FRONT, Go(1., -1.), 0., 0.5; BACK, Go(-1., 1.), 0., 0.5],
        EYE => s![ALL, Beat(1., 0.1, 12., 12.), 0., 0.4],
        LOCK => s![BACK, Go(0., 1.2), 0., 0.4],
        UNLOCK => s![BACK, Swing(12., 7., 11.), 0., 0.6],
        PLUS | X => s![ALL, Spin(90., 12., 12.), 0., 0.45],
        MINUS => s![ALL, Beat(0.6, 1., 12., 12.), 0., 0.4],
        DOWN => s![ALL, Go(0., 1.8), 0., 0.45],
        UP => s![ALL, Go(0., -1.8), 0., 0.45],
        DOTS => s![1, Go(0., -2.4), 0., 0.34; 2, Go(0., -2.4), 0.07, 0.34; 4, Go(0., -2.4), 0.14, 0.34],
        TRASH => s![FRONT, Tip(-20., 3., 6.), 0., 0.6; FRONT, Go(0., -1.), 0., 0.6],
        UNDO => s![ALL, Swing(-18., 12., 13.), 0., 0.6],
        REDO => s![ALL, Swing(18., 12., 13.), 0., 0.6],
        SEARCH => s![ALL, Go(-1.5, -1.5), 0., 0.5],
        FIT => s![BACK, Beat(0.84, 0.84, 12., 12.), 0., 0.5; FRONT, Beat(1.25, 1.25, 12., 12.), 0., 0.5],
        SWAP => s![FRONT, Go(1.8, 0.), 0., 0.5; BACK, Go(-1.8, 0.), 0., 0.5],
        MAGNET => s![ALL, Swing(-13., 12., 12.), 0., 0.7],
        PET => s![0b10, Swing(16., 19., 11.), 0., 0.8; 0b1000, Go(0., -0.8), 0., 0.45],
        CUBE | MODEL | BALL | WEDGE | CYLINDER | CONE => s![ALL, Go(0., -1.5), 0., 0.5],
        MENU => s![1, Go(-1.4, 0.), 0., 0.42; 2, Go(1.4, 0.), 0.05, 0.42; 4, Go(-1.4, 0.), 0.1, 0.42],
        DOT | GRIP | MAXIMIZE | MESH | EMPTY | GRADIENT | WARNING | KEYBOARD | QUESTION => s![ALL, Beat(0.88, 0.88, 12., 12.), 0., 0.4],
        // Sheets on one another: they come apart a little and lie down again.
        _ => s![FRONT, Go(-0.8, -0.8), 0., 0.5; BACK, Go(0.8, 0.8), 0., 0.5],
    }
}
fn out(u: f32) -> f32 { 1.0 - (1.0 - u).powi(3) }
fn inout(u: f32) -> f32 { if u < 0.5 { 4.0 * u * u * u } else { 1.0 - (-2.0 * u + 2.0).powi(3) / 2.0 } }
/// Out quickly, past the middle, and back softly.
fn hump(u: f32) -> f32 { (PI * out(u).powf(1.15)).sin().max(0.0) }
fn back(u: f32) -> f32 { let c = 1.4; 1.0 + (c + 1.0) * (u - 1.0).powi(3) + c * (u - 1.0).powi(2) }

/// An outline and how long it is.
fn outline(d: &str) -> Option<(sk::Path, f32)> {
    let mut b = sk::PathBuilder::new();
    let (mut at, mut first, mut len) = ((0f32, 0f32), (0f32, 0f32), 0f32);
    let far = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
    let s = d.as_bytes();
    let mut i = 0;
    while i < s.len() {
        let e = s[i + 1..].iter().position(|c| c.is_ascii_uppercase()).map_or(s.len(), |n| i + 1 + n);
        let v: Vec<f32> = d[i + 1..e].split_ascii_whitespace().filter_map(|n| n.parse().ok()).collect();
        match s[i] {
            b'M' => { b.move_to(v[0], v[1]); at = (v[0], v[1]); first = at; }
            b'L' => { b.line_to(v[0], v[1]); len += far(at, (v[0], v[1])); at = (v[0], v[1]); }
            b'C' => { b.cubic_to(v[0], v[1], v[2], v[3], v[4], v[5]); let (p, q, r) = ((v[0], v[1]), (v[2], v[3]), (v[4], v[5])); len += (far(at, p) + far(p, q) + far(q, r) + far(at, r)) * 0.5; at = r; }
            _ => { b.close(); len += far(at, first); at = first; }
        }
        i = e;
    }
    b.finish().map(|p| (p, len))
}

/// Round the board there is room of two units, for what swings out.
const ROOM: f32 = 2.0;
/// The gap around a sheet that lies in front.
const GAP: f32 = 1.2;

/// The icon on a square of `px` pixels, `t` seconds after it began to move.
fn draw(icon: Icon, px: u32, dark: bool, t: Option<f32>) -> Vec<Color32> {
    let (family, sheets) = SHEETS[icon.0 as usize];
    let mut m = sk::Pixmap::new(px, px).unwrap();
    let k = px as f32 / (24.0 + 2.0 * ROOM);
    let board = sk::Transform::from_row(k, 0.0, 0.0, k, ROOM * k, ROOM * k);
    // A plain icon takes the ink of its button when it is shown; here it is only light and lighter.
    let (front, behind) = if family == Family::Plain { (Color32::WHITE, Color32::from_white_alpha(if dark { 140 } else { 130 })) } else { family.colours(dark) };
    let (mut now, mut alpha, mut keep) = (sk::Transform::identity(), 1.0f32, 1.0f32);
    for (n, &(what, wide, d)) in sheets.iter().enumerate() {
        let hole = what == 'h';
        if !hole || n == 0 {
            (now, alpha, keep) = (sk::Transform::identity(), 1.0, 1.0);
            let me = 1u32 << n | if matches!(what, 'b' | 'B') { BACK } else { FRONT };
            for &(mask, how, delay, long) in if t.is_some() { steps(icon) } else { &[] } {
                if mask & me == 0 { continue; }
                let t = t.unwrap_or(0.0);
                let u = ((t - delay) / long).clamp(0.0, 1.0);
                let about = |x: f32, y: f32, a: sk::Transform| sk::Transform::from_translate(-x, -y).post_concat(a).post_translate(x, y);
                let step = match how {
                    Swing(d, x, y) => about(x, y, sk::Transform::from_rotate(d * (-3.4 * u).exp() * (u * TAU * 1.5).sin() * (1.0 - u) * 1.5)),
                    Tip(d, x, y) => about(x, y, sk::Transform::from_rotate(d * hump(u))),
                    Spin(d, x, y) => about(x, y, sk::Transform::from_rotate(d * back(u))),
                    Go(x, y) => sk::Transform::from_translate(x * hump(u), y * hump(u)),
                    Pass(x, y) => { let e = inout(u); alpha *= ((e - 0.5).abs() * 4.0).min(1.0); let s = if e < 0.5 { e * 2.0 } else { -(1.0 - e) * 2.0 }; sk::Transform::from_translate(x * s, y * s) }
                    Draw => { if wide > 0.0 { keep = if t < delay { 0.0 } else { inout(u) }; } sk::Transform::identity() }
                    Beat(sx, sy, x, y) => { let h = hump(u); about(x, y, sk::Transform::from_scale((1.0 + (sx - 1.0) * h).max(0.02), (1.0 + (sy - 1.0) * h).max(0.02))) }
                };
                now = now.post_concat(step);
            }
        }
        if keep <= 0.0 || alpha <= 0.0 { continue; }
        let Some((path, len)) = outline(d) else { continue };
        let at = now.post_concat(board);
        let mut lay = |colour: sk::Color, gone: bool, more: f32| {
            let mut p = sk::Paint { anti_alias: true, ..Default::default() };
            p.set_color(colour);
            if gone { p.blend_mode = sk::BlendMode::DestinationOut; }
            if wide <= 0.0 { m.fill_path(&path, &p, sk::FillRule::Winding, at, None); }
            let w = wide.abs() + more * 2.0;
            if w > 0.0 {
                // A thin gap closes up when the icon is small: it is never less than a pixel.
                let dash = (keep < 1.0).then(|| sk::StrokeDash::new(vec![(len * keep).max(0.01), len * 2.0 + 1.0], 0.0)).flatten();
                m.stroke_path(&path, &p, &sk::Stroke { width: w, line_cap: sk::LineCap::Round, line_join: sk::LineJoin::Round, dash, ..Default::default() }, at, None);
            }
        };
        let solid = |c: Color32| { let [r, g, b, a] = c.to_srgba_unmultiplied(); sk::Color::from_rgba8(r, g, b, (a as f32 * alpha) as u8) };
        if what.is_ascii_uppercase() { lay(sk::Color::BLACK, true, GAP.max(0.95 / k)); }
        match what {
            'h' => lay(sk::Color::BLACK, true, 0.0),
            'b' | 'B' => lay(solid(behind), false, 0.0),
            'x' | 'X' => lay(solid(if dark { Color32::from_rgb(255, 226, 176) } else { Color32::from_rgb(255, 205, 150) }), false, 0.0),
            _ => lay(solid(front), false, 0.0),
        }
    }
    m.pixels().iter().map(|p| Color32::from_rgba_premultiplied(p.red(), p.green(), p.blue(), p.alpha())).collect()
}

const SIDE: usize = 1024;
#[derive(Default)]
struct Book { tex: Option<TextureHandle>, map: HashMap<(Icon, u32, bool, Option<Id>), Pos2>, x: usize, y: usize, row: usize }
impl Book {
    fn cell(&mut self, ctx: &Context, key: (Icon, u32, bool, Option<Id>), t: Option<f32>) -> (egui::TextureId, Rect) {
        let px = key.1 as usize;
        let tex = self.tex.get_or_insert_with(|| ctx.load_texture("icons", egui::ColorImage::filled([SIDE, SIDE], Color32::TRANSPARENT), TextureOptions::LINEAR));
        let known = self.map.get(&key).copied();
        let at = known.unwrap_or_else(|| {
            if self.x + px + 1 > SIDE { self.x = 0; self.y += self.row + 1; self.row = 0; }
            // Full: start over. What was drawn before in this frame is drawn once more right after.
            if self.y + px + 1 > SIDE { self.map.clear(); (self.x, self.y, self.row) = (0, 0, 0); ctx.request_repaint(); }
            let at = pos2(self.x as f32, self.y as f32);
            self.x += px + 1;
            self.row = self.row.max(px);
            self.map.insert(key, at);
            at
        });
        if known.is_none() || t.is_some() { tex.set_partial([at.x as usize, at.y as usize], egui::ColorImage::new([px, px], draw(key.0, key.1, key.2, t)), TextureOptions::LINEAR); }
        (tex.id(), Rect::from_min_size(at / SIDE as f32, vec2(px as f32, px as f32) / SIDE as f32))
    }
}

impl Icon {
    pub fn family(self) -> Family { SHEETS[self.0 as usize].0 }
    /// `ink` is the colour of text on the same ground: it tells the icon whether the ground is dark, how faint to
    /// be, and dresses the plain ones.
    pub fn paint(self, p: &Painter, at: Pos2, size: f32, _on: bool, ink: Color32) { self.show(p, at, size, ink, None) }
    /// Moves when the pointer comes over `r` and when it is pressed.
    pub fn live(self, p: &Painter, r: &Response, at: Pos2, size: f32, _on: bool, ink: Color32) {
        let ctx = p.ctx();
        let (hot, now) = (r.hovered() && r.enabled(), ctx.input(|i| i.time));
        let id = r.id.with("motion");
        let (was, mut start): (bool, f64) = ctx.data(|d| d.get_temp(id)).unwrap_or((false, -9.0));
        let long = steps(self).iter().map(|s| s.2 + s.3).fold(0.0, f32::max) as f64;
        if ((hot && !was) || r.clicked()) && now - start > long * 0.6 && !calm() { start = now; }
        if hot != was || start == now { ctx.data_mut(|d| d.insert_temp(id, (hot, start))); }
        let t = now - start;
        if t < long { ctx.request_repaint(); }
        self.show(p, at, size, ink, (t < long).then_some((id, t as f32)));
    }
    fn show(self, p: &Painter, at: Pos2, size: f32, ink: Color32, t: Option<(Id, f32)>) {
        // One picture per window context, so that a second context never borrows a handle of the first.
        let book = p.ctx().data_mut(|d| d.get_temp_mut_or_default::<std::sync::Arc<egui::mutex::Mutex<Book>>>(Id::unique("icon-sheets")).clone());
        let k = p.pixels_per_point();
        let px = (size * (24.0 + 2.0 * ROOM) / 24.0 * k).round().clamp(8.0, 320.0) as u32;
        let [r, g, b, a] = ink.to_srgba_unmultiplied();
        let dark = r as u32 * 3 + g as u32 * 6 + b as u32 > 1280;
        let (tex, uv) = book.lock().cell(p.ctx(), (self, px, dark, t.map(|t| t.0)), t.map(|t| t.1));
        let side = px as f32 / k;
        let q = at - vec2(side, side) * 0.5;
        let q = pos2((q.x * k).round() / k, (q.y * k).round() / k);
        p.image(tex, Rect::from_min_size(q, vec2(side, side)), uv, if self.family() == Family::Plain { ink } else { Color32::from_white_alpha(a) });
    }
}

thread_local!(static CALM: Cell<bool> = const { Cell::new(false) });
/// For people who asked for less motion.
pub fn calm() -> bool { CALM.get() }
pub fn set_calm(on: bool) { CALM.set(on) }

/// A picture of an icon for the tests, with straight colours.
pub fn still(icon: Icon, px: u32, dark: bool, t: Option<f32>) -> Vec<u8> { draw(icon, px, dark, t).iter().flat_map(|c| c.to_srgba_unmultiplied()).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    fn light(c: [f64; 3]) -> f64 { let l = c.map(|v| { let v = v / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }); 0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2] }
    fn apart(a: [f64; 3], b: [f64; 3]) -> f64 { let (a, b) = (light(a), light(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05) }
    #[test]
    fn every_icon_shows_in_both_themes_and_all_sizes() {
        for i in 0..SHEETS.len() as u16 { for dark in [true, false] { for px in [14, 19, 23, 28, 56] {
            let p = still(Icon(i), px, dark, None);
            let n = p.chunks(4).filter(|c| c[3] > 128).count() as f32 / (px * px) as f32;
            assert!((0.02..0.75).contains(&n), "icon {i} at {px}: {n}");
        } for t in [0.0, 0.1, 0.25, 0.5, 2.0] { draw(Icon(i), 28, dark, Some(t)); }
            // At rest it looks as if it had never moved.
            let (a, b) = (still(Icon(i), 28, dark, Some(5.0)), still(Icon(i), 28, dark, None));
            let off = a.iter().zip(&b).map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>() as f32 / a.len() as f32;
            assert!(off < 6.0, "icon {i} does not come to rest: {off}");
        } }
    }
    #[test]
    fn colours_read_on_their_ground() {
        for dark in [true, false] { for f in [Family::Bones, Family::Cuts, Family::Time, Family::Motion, Family::Files, Family::Plain] {
            let v = |c: Color32| [c.r() as f64, c.g() as f64, c.b() as f64];
            let panel = Color32::from_gray(if dark { 30 } else { 246 });
            assert!(apart(v(f.front(dark)), v(panel)) >= 3.5, "{f:?} {dark}");
            assert!(apart(v(f.front(dark)), v(f.tile(panel, dark))) >= 2.9, "{f:?} {dark} chosen: {}", apart(v(f.front(dark)), v(f.tile(panel, dark))));
        } }
    }
}
