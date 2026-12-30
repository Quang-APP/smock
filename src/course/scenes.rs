//! The moving pictures that explain something. Each is worked out from the real thing: a rim is a real circle
//! seen in space, edges meet where they would meet.
use super::{art, drills, geo::*, ink::*, plan::Bag, say2, solid::*};
use egui::{Align2, Color32, Painter, Pos2};
use glam::{Mat4, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

pub struct Stage<'a> { pub p: &'a Painter, pub to: &'a dyn Fn(Vec2) -> Pos2, pub k: f32, /// Seconds since it began.
    pub t: f32, /// Turned by hand.
    pub turn: Vec2, /// Puts a shaded model on the page.
    pub model: &'a mut dyn FnMut(&Model, &View, &Light, f32), /// Puts a picture on the page: where, what it depends on, and how to make it at a size.
    pub film: &'a mut dyn FnMut([f32; 4], u64, &dyn Fn(usize, usize) -> Vec<u8>) }
pub fn go(t: f32, a: f32, b: f32) -> f32 { let u = ((t - a) / (b - a)).clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) }
/// Speed of a hand: starts and stops softly.
pub fn hand(u: f32) -> f32 { let u = u.clamp(0.0, 1.0); u * u * u * (10.0 + u * (6.0 * u - 15.0)) }
fn at(v: &[Vec2], u: f32) -> Vec2 { let e = even(v, 101); let k = u.clamp(0.0, 1.0) * 100.0; e[k as usize].lerp(e[(k as usize + 1).min(100)], k.fract()) }

impl Stage<'_> {
    pub fn line(&self, v: &[Vec2], w: f32, c: Color32, share: f32) { line(self.p, v, self.to, w * self.k, c, share) }
    pub fn seg(&self, a: Vec2, b: Vec2, w: f32, c: Color32) { self.line(&[a, b], w, c, 1.0) }
    pub fn dash(&self, a: Vec2, b: Vec2, c: Color32) { dashed(self.p, &[a, b], self.to, 1.4, c) }
    pub fn dot(&self, p: Vec2, r: f32, c: Color32) { dot(self.p, (self.to)(p), r * self.k, c) }
    pub fn pen(&self, p: Vec2, up: f32) { pen(self.p, (self.to)(p), up, 1.0) }
    pub fn text(&self, p: Vec2, s: &str, size: f32, c: Color32) { self.p.text((self.to)(p), Align2::CENTER_CENTER, s, crate::ui::theme::bold(size * self.k.max(0.7)), c); }
    pub fn ell(&self, e: &Ell, w: f32, c: Color32, share: f32) { self.line(&e.all(), w, c, share) }
}

// Layout dimensions shared by the drawing and its geometry regression test.
const CUP_CENTRES: [f32; 2] = [210., 990.];
const CUP_SCALE: f32 = 0.84;
const CUP_X_MIN: f32 = -130.;
const CUP_X_MAX: f32 = 115. + 65. + 25. / 2.;
const CUP_X_MID: f32 = (CUP_X_MIN + CUP_X_MAX) / 2.;
const ADJUST_CARD: [f32; 2] = [475., 730.];
const ADJUST_ARROWS: [f32; 2] = [414., 792.];
const MASK_ARROWS: [f32; 2] = [405., 795.];
const ARROW_HALF: f32 = 20.;
const ARROW_STROKE: f32 = 4.;
const LINEAR_END_MAX: f32 = 465.;
const LINEAR_RIGHT: f32 = 500.;
const GRADIENT_HANDLE_RADIUS: f32 = 10.;

#[cfg(test)]
mod diagram_layout_tests {
    use super::*;
    #[test]
    fn diagram_arrows_and_handles_have_clearance() {
        // Account for the round handle, line width, and the outer bounds of the arrow.
        let cup_half = (CUP_X_MAX - CUP_X_MIN) * CUP_SCALE / 2.;
        let arrow_half = ARROW_HALF + ARROW_STROKE / 2.;
        let min_gap = 20.;
        assert!(ADJUST_ARROWS[0] - arrow_half - (CUP_CENTRES[0] + cup_half) >= min_gap);
        assert!(ADJUST_CARD[0] - (ADJUST_ARROWS[0] + arrow_half) >= min_gap);
        assert!(ADJUST_ARROWS[1] - arrow_half - ADJUST_CARD[1] >= min_gap);
        assert!(CUP_CENTRES[1] - cup_half - (ADJUST_ARROWS[1] + arrow_half) >= min_gap);
        assert!(CUP_CENTRES[0] - cup_half >= min_gap && 1200. - (CUP_CENTRES[1] + cup_half) >= min_gap);
        for (x, left, right) in [(MASK_ARROWS[0], 360., 450.), (MASK_ARROWS[1], 750., 840.)] {
            assert!(x - arrow_half - left >= min_gap && right - (x + arrow_half) >= min_gap);
        }
        assert!(LINEAR_RIGHT - LINEAR_END_MAX - GRADIENT_HANDLE_RADIUS >= min_gap);
    }
}

/// Draws one; answers how long it lasts. A still end stays on the page.
pub fn draw(name: &str, b: &Bag, s: &mut Stage<'_>) -> f32 {
    if let Some(d) = super::views::draw(name, b, s).or_else(|| super::light::draw(name, b, s)).or_else(|| super::color::draw(name, b, s)).or_else(|| super::body::draw(name, b, s)).or_else(|| super::game::draw(name, b, s)) { return d; }
    let t = s.t;
    let wave = |a: Vec2, b: Vec2, m: f32| -> Vec<Vec2> { let d = (b - a).normalize().perp(); (0..=140).map(|i| { let u = i as f32 / 140.0; a.lerp(b, u) + d * m * ((u * 37.0).sin() * 0.6 + (u * 61.0 + 1.0).sin() * 0.4 + (u * 11.0).sin() * 0.9) }).collect() };
    match name {
        "layergroups" => {
            // A group changes its children together; the base image never disappears with it.
            let blue = Color32::from_rgb(75, 133, 201);
            let gold = Color32::from_rgb(236, 184, 84);
            let shadow = Color32::from_rgb(45, 79, 128);
            let rect = |a: Vec2, z: Vec2, c: Color32| s.p.rect_filled(egui::Rect::from_min_max((s.to)(a), (s.to)(z)), 8. * s.k, c);
            let visible = t < 2.8 || t >= 5.5;
            let muted = Color32::from_rgb(103, 101, 97);
            s.text(vec2(280., 100.), say2("Layers", "Các lớp"), 26., INK);
            rect(vec2(70., 155.), vec2(490., 225.), see(BLUE, 0.16));
            s.text(vec2(282., 190.), say2("Clothing group", "Nhóm quần áo"), 23., if visible { INK } else { muted });
            s.seg(vec2(105., 225.), vec2(105., 409.), 3., muted);
            for (i, (en, vi, c)) in [("Details", "Chi tiết", gold), ("Shadows", "Bóng", shadow), ("Base colour", "Màu nền", blue)].into_iter().enumerate() {
                let y = 265. + i as f32 * 72.;
                s.seg(vec2(105., y), vec2(140., y), 3., muted);
                rect(vec2(150., y - 25.), vec2(200., y + 25.), see(c, if visible { 1. } else { 0.25 }));
                s.text(vec2(325., y), say2(en, vi), 20., if visible { INK } else { muted });
            }
            rect(vec2(70., 490.), vec2(490., 555.), see(INK, 0.09));
            s.text(vec2(280., 522.), say2("Body (outside group)", "Thân (ngoài nhóm)"), 20., INK);
            rect(vec2(690., 175.), vec2(930., 630.), Color32::from_rgb(220, 177, 144));
            s.dot(vec2(810., 140.), 62., Color32::from_rgb(220, 177, 144));
            if visible {
                rect(vec2(650., 250.), vec2(970., 500.), blue);
                rect(vec2(650., 442.), vec2(970., 500.), shadow);
                rect(vec2(760., 300.), vec2(860., 365.), gold);
            }
            s.text(vec2(810., 690.), if visible { say2("Show the whole group", "Hiện cả nhóm") } else { say2("Hide the whole group", "Ẩn cả nhóm") }, 24., INK);
            s.text(vec2(280., 650.), say2("One switch, three layers", "Một nút, ba lớp"), 22., BLUE);
            8.0
        }
        "layermasks" => {
            // Show the same source stripe throughout. A mask changes only its visibility.
            let blue = Color32::from_rgb(75, 133, 201);
            let gold = Color32::from_rgb(236, 184, 84);
            let white = Color32::from_rgb(250, 249, 246);
            let dark = Color32::from_rgb(42, 42, 49);
            let rect = |a: Vec2, z: Vec2, c: Color32| s.p.rect_filled(egui::Rect::from_min_max((s.to)(a), (s.to)(z)), 3. * s.k, c);
            let part = go(t, 2., 4.) * (1. - go(t, 5.6, 7.2));
            s.text(vec2(210., 154.), say2("Painted layer", "Lớp đã tô"), 24., INK);
            s.text(vec2(600., 154.), say2("Mask", "Mặt nạ"), 24., INK);
            s.text(vec2(990., 154.), say2("Over the base", "Trên lớp nền"), 24., INK);
            for y in 0..6 { for x in 0..6 { let a = vec2(60. + x as f32 * 50., 220. + y as f32 * 50.); rect(a, a + vec2(50., 50.), if (x + y) % 2 == 0 { white } else { Color32::from_rgb(218, 218, 218) }); } }
            rect(vec2(60., 340.), vec2(360., 400.), gold);
            rect(vec2(450., 220.), vec2(750., 520.), white);
            if part > 0.001 { rect(vec2(750. - part * 150., 220.), vec2(750., 520.), dark); }
            rect(vec2(840., 220.), vec2(1140., 520.), blue);
            rect(vec2(840., 340.), vec2(1140. - part * 150., 400.), gold);
            s.text(vec2(210., 565.), say2("The original stays", "Nét gốc vẫn còn"), 20., BLUE);
            s.text(vec2(600., 565.), say2("Black hides, white shows", "Đen che, trắng hiện"), 20., INK);
            s.text(vec2(990., 565.), if t < 5.6 { say2("Nothing is erased", "Không xóa nét nào") } else { say2("Paint white to restore", "Tô trắng để hiện lại") }, 20., BLUE);
            // Mark the operation, not the painted stripe: arrows sit entirely in the gutters.
            for x in MASK_ARROWS {
                let c = Color32::from_rgb(103, 101, 97);
                s.seg(vec2(x - ARROW_HALF, 370.), vec2(x + ARROW_HALF, 370.), ARROW_STROKE, c);
                s.line(&[vec2(x + 7., 357.), vec2(x + ARROW_HALF, 370.), vec2(x + 7., 383.)], ARROW_STROKE, c, 1.);
            }
            8.2
        }
        "softgradient" => {
            // Two different distances make two different kinds of transition.
            let warm = Color32::from_rgb(245, 209, 123);
            let cool = Color32::from_rgb(47, 71, 130);
            let rect = |a: Vec2, z: Vec2, c: Color32| s.p.rect_filled(egui::Rect::from_min_max((s.to)(a), (s.to)(z)), 0., c);
            let end = 290. + (LINEAR_END_MAX - 290.) * go(t, 0.7, 2.8);
            s.text(vec2(290., 105.), say2("Linear", "Tuyến tính"), 28., INK);
            let mut m = egui::Mesh::default();
            let xs = [80., 135., end, LINEAR_RIGHT];
            let colors = [warm, warm, cool, cool];
            for (x, c) in xs.into_iter().zip(colors) {
                m.colored_vertex((s.to)(vec2(x, 205.)), c);
                m.colored_vertex((s.to)(vec2(x, 490.)), c);
            }
            for i in 0..3 { let k = i * 2; m.add_triangle(k, k + 1, k + 2); m.add_triangle(k + 1, k + 3, k + 2); }
            s.p.add(egui::Shape::mesh(m));
            s.seg(vec2(135., 347.), vec2(end, 347.), 3., PAPER);
            s.dot(vec2(135., 347.), GRADIENT_HANDLE_RADIUS, PAPER);
            s.dot(vec2(end, 347.), GRADIENT_HANDLE_RADIUS, PAPER);
            s.dot(vec2(135., 347.), 5., INK);
            s.dot(vec2(end, 347.), 5., INK);
            s.text(vec2(290., 555.), say2("Longer means softer", "Kéo dài thì chuyển dịu"), 22., BLUE);

            s.text(vec2(910., 105.), say2("Radial", "Tỏa tròn"), 28., INK);
            rect(vec2(700., 205.), vec2(1120., 490.), cool);
            let c = vec2(910., 347.);
            let radius = 64. + 60. * go(t, 3.3, 5.5);
            // Interpolate from the centre to a matching outer colour in a single mesh.
            // This is smooth at any scale rather than painting dozens of concentric bands.
            let mut m = egui::Mesh::default();
            m.colored_vertex((s.to)(c), warm);
            for i in 0..72 {
                let p = c + Vec2::from_angle(TAU * i as f32 / 72.) * radius;
                m.colored_vertex((s.to)(p), cool);
            }
            for i in 0..72 { m.add_triangle(0, i + 1, (i + 1) % 72 + 1); }
            s.p.add(egui::Shape::mesh(m));
            s.seg(c, c + vec2(radius, 0.), 3., PAPER);
            s.dot(c, GRADIENT_HANDLE_RADIUS, PAPER);
            s.dot(c + vec2(radius, 0.), GRADIENT_HANDLE_RADIUS, PAPER);
            s.dot(c, 5., INK);
            s.dot(c + vec2(radius, 0.), 5., INK);
            s.text(vec2(910., 555.), say2("Light falls away from a point", "Ánh sáng dịu dần từ một điểm"), 21., BLUE);
            s.text(vec2(600., 665.), say2("The distance, not the number of strokes, shapes the transition.", "Khoảng cách quyết định độ chuyển, không phải số nét."), 21., INK);
            7.4
        }
        "adjustcolour" => {
            // The same painted objects remain underneath an editable color effect.
            let cold = [Color32::from_rgb(73, 125, 198), Color32::from_rgb(47, 76, 128), Color32::from_rgb(166, 205, 238)];
            let warm = [Color32::from_rgb(202, 124, 68), Color32::from_rgb(133, 69, 48), Color32::from_rgb(251, 209, 162)];
            let shift = go(t, 1.5, 3.5);
            let enabled = t < 5.5;
            let cup = |x: f32, palette: [Color32; 3]| {
                // Centre the *entire* silhouette, including its handle, in its own column.
                // Outer bounds are (-130, 192.5), so a centred, 84%-scale cup
                // leaves over 100 design units of clearance from the adjustment panel.
                let z = CUP_SCALE;
                let place = |p: Vec2| (s.to)(vec2(x, 349.) + (p - vec2(CUP_X_MID, 349.)) * z);
                let rect = |a: Vec2, b: Vec2, c: Color32| s.p.rect_filled(egui::Rect::from_min_max(place(a), place(b)), 14. * s.k * z, c);
                s.p.circle_stroke(place(vec2(115., 343.)), 65. * s.k * z, egui::Stroke::new(25. * s.k * z, palette[0]));
                rect(vec2(CUP_X_MIN, 245.), vec2(105., 470.), palette[0]);
                rect(vec2(46., 245.), vec2(105., 470.), palette[1]);
                rect(vec2(-102., 268.), vec2(-78., 438.), palette[2]);
            };
            s.text(vec2(CUP_CENTRES[0], 125.), say2("Original paint", "Tranh gốc"), 27., INK);
            cup(CUP_CENTRES[0], cold);
            s.text(vec2(CUP_CENTRES[0], 545.), say2("Unchanged", "Không đổi"), 23., BLUE);
            s.text(vec2(600., 125.), say2("Adjustment layer", "Lớp điều chỉnh"), 25., INK);
            let card = egui::Rect::from_min_max((s.to)(vec2(ADJUST_CARD[0], 236.)), (s.to)(vec2(ADJUST_CARD[1], 462.)));
            s.p.rect_filled(card, 12. * s.k, see(INK, 0.08));
            s.text(vec2(600., 272.), say2("Hue", "Sắc màu"), 22., INK);
            s.seg(vec2(513., 323.), vec2(687., 323.), 8., GREY);
            let muted = Color32::from_rgb(103, 101, 97);
            s.dot(vec2(513. + 174. * shift, 323.), 13., if enabled { BLUE } else { muted });
            s.text(vec2(600., 397.), if enabled { say2("Effect on", "Hiện hiệu ứng") } else { say2("Effect off", "Ẩn hiệu ứng") }, 22., if enabled { INK } else { muted });
            for x in ADJUST_ARROWS {
                s.seg(vec2(x - ARROW_HALF, 349.), vec2(x + ARROW_HALF, 349.), ARROW_STROKE, muted);
                s.line(&[vec2(x + 7., 336.), vec2(x + ARROW_HALF, 349.), vec2(x + 7., 362.)], ARROW_STROKE, muted, 1.);
            }
            // Bypass restores the original immediately; the slider's setting is retained.
            let after = std::array::from_fn(|i| cold[i].lerp_to_gamma(warm[i], if enabled { shift } else { 0. }));
            s.text(vec2(CUP_CENTRES[1], 125.), say2("What you see", "Kết quả hiển thị"), 27., INK);
            cup(CUP_CENTRES[1], after);
            s.text(vec2(CUP_CENTRES[1], 545.), if enabled { say2("New mood, same shapes", "Đổi tông, giữ hình") } else { say2("Back to the original", "Trở về màu gốc") }, 21., BLUE);
            s.text(vec2(600., 660.), say2("Change the effect, not the original pixels.", "Chỉnh hiệu ứng, không sửa pixel gốc."), 24., INK);
            8.2
        }
        "tablet" => {
            let round = |c: Vec2, h: Vec2| { let r = 22.0; let mut v: Vec<Vec2> = (0..=36).map(|i| { let q = (i / 9).min(3); let a = -PI * 0.5 + (i - q) as f32 / 8.25 * PI * 0.5; let k = [vec2(1., -1.), vec2(1., 1.), vec2(-1., 1.), vec2(-1., -1.)][q]; let a = if i == 36 { PI * 1.5 } else { -PI * 0.5 + (q as f32 + (i % 9) as f32 / 8.0) * PI * 0.5 + 0.0 * a }; c + k * (h - r) + Vec2::from_angle(a) * r }).collect(); v.push(v[0]); v };
            let (sc, tb) = ((vec2(600., 260.), vec2(330., 190.)), (vec2(600., 650.), vec2(170., 98.)));
            s.line(&round(sc.0, sc.1), 5., INK, 1.); s.line(&round(tb.0, tb.1), 4., INK, 1.); s.seg(vec2(540., 484.), vec2(660., 484.), 5., INK);
            let u = (t * 0.17).min(1.0) * TAU * 1.5; let q = |u: f32| vec2(u.cos() * 0.62, (u * 2.0).sin() * 0.5);
            let way: Vec<Vec2> = (0..=(u * 24.0) as usize).map(|i| q(i as f32 / 24.0)).collect();
            s.line(&way.iter().map(|p| sc.0 + *p * sc.1).collect::<Vec<_>>(), 5., BLUE, 1.);
            s.dot(sc.0 + q(u) * sc.1, 8., INK); s.pen(tb.0 + q(u) * tb.1, 0.0);
            s.dash(vec2(600. - 330., 470.), vec2(600. - 170., 552.), GREY); s.dash(vec2(930., 470.), vec2(770., 552.), GREY);
            9.0
        }
        "joints" => {
            let o = vec2(250., 690.);
            for (i, (r, n, m)) in [(150f32, "Wrist", "Cổ tay"), (390., "Elbow", "Khuỷu tay"), (650., "Shoulder", "Vai")].into_iter().enumerate() {
                let i = i as f32; let u = hand((t - i * 2.2 - 0.3) / 1.2);
                let e = Ell::circle(o, r); let a = e.arc(-1.42, -0.12);
                s.line(&a, 3., GREY, 1.); s.line(&a, 7., BLUE, u); if u > 0.0 { let q = at(&a, u); s.dash(o, q, see(INK, 0.4)); if u < 1.0 || i == 2.0 { s.pen(q, 0.0); } }
                s.text(o + vec2(r * 0.72, -r * 0.72) + vec2(74., -14.), say2(n, m), 19., if u > 0.0 { INK } else { GREY });
            }
            s.dot(o, 9., INK); 7.6
        }
        "slowfast" => {
            let (a, b, c, d) = (vec2(200., 280.), vec2(1000., 230.), vec2(200., 560.), vec2(1000., 510.));
            let v = wave(a, b, 6.5); let u = ((t - 0.4) / 4.6).clamp(0., 1.); s.line(&v, 6., INK, u); if u < 1.0 { s.pen(at(&v, u), 0.); }
            s.text(vec2(600., 150.), say2("Slow: the hand trembles all the way", "Chậm: tay run suốt đường đi"), 21., see(INK, go(t, 0., 0.6)));
            if t > 5.4 { s.text(vec2(600., 640.), say2("One swift pull: no time to tremble", "Một hơi dứt khoát: tay không kịp run"), 21., see(INK, go(t, 5.4, 6.0))); let h = t - 5.6; if h < 2.4 { let z = (h * 1.6).rem_euclid(2.0); s.pen(at(&[c, d], hand(if z > 1.0 { 2.0 - z } else { z })), 1.0); } else { let u = hand((h - 2.6) / 0.6); s.line(&[c, d], 6., INK, u); s.pen(at(&[c, d], u), if u >= 1.0 { go(h, 3.2, 3.6) } else { 0. }); } }
            10.0
        }
        "ghost" => {
            let (a, b) = (vec2(260., 520.), vec2(940., 260.));
            s.dot(a, 9., BLUE); s.dot(b, 9., BLUE);
            let step = if t < 1.6 { 0 } else if t < 5.0 { 1 } else { 2 };
            for (i, (e, v)) in [("1. Put the pen above the start", "1. Đưa bút tới trên điểm đầu"), ("2. Hover to the end and back", "2. Lướt thử tới cuối rồi về"), ("3. Touch down and pull through", "3. Hạ bút và kéo một hơi")].into_iter().enumerate() { s.text(vec2(600., 640. + i as f32 * 44.), say2(e, v), 21., if i == step { INK } else { GREY }); }
            if t < 1.6 { s.pen(vec2(480., 700.).lerp(a, hand(t / 1.2)), 1.0); } else if t < 5.0 { let z = ((t - 1.6) / 0.85).rem_euclid(2.0); let u = hand(if z > 1.0 { 2.0 - z } else { z }); dashed(s.p, &[a, b], s.to, 1.6, see(BLUE, 0.7)); s.pen(a.lerp(b, u), 1.0); } else { let u = hand((t - 5.3) / 0.65); s.line(&[a, b], 7., INK, u); s.pen(a.lerp(b, u) + (b - a) * 0.05 * go(t, 5.95, 6.2), go(t, 5.95, 6.3)); }
            7.6
        }
        "eyes" => {
            for (i, (y, ok)) in [(260., false), (560., true)].into_iter().enumerate() {
                let (a, b) = (vec2(220., y), vec2(980., y - 40.)); let u = hand((t - 0.5 - i as f32 * 3.4) / 1.6);
                let v = if ok { vec![a, b] } else { bezier(a, a + vec2(260., -20.), b + vec2(-260., 90.), b + vec2(-30., 74.), 50) };
                s.dot(a, 9., BLUE); s.dot(b, 9., BLUE); s.line(&v, 7., INK, u); let p = at(&v, u); s.pen(p, 0.);
                let look = if ok { b } else { p + vec2(4., 0.) }; let eye = vec2(600., y - 170.);
                s.line(&bezier(eye - vec2(34., 0.), eye - vec2(14., 26.), eye + vec2(14., -26.), eye + vec2(34., 0.), 20), 3., INK, 1.); s.line(&bezier(eye - vec2(34., 0.), eye + vec2(-14., 24.), eye + vec2(14., 24.), eye + vec2(34., 0.), 20), 3., INK, 1.); s.dot(eye + (look - eye).normalize() * 9., 8., INK); if u > 0.0 { s.dash(eye + (look - eye).normalize() * 40., look, see(if ok { BLUE } else { RED }, 0.8)); }
            }
            7.4
        }
        "turnpage" => {
            let u = go(t, 1.6, 3.2); let a = -1.05 * u; let c = vec2(600., 390.); let r = |p: Vec2| c + Vec2::from_angle(a).rotate(p);
            let h = vec2(270., 190.); s.line(&[r(-h), r(vec2(h.x, -h.y)), r(h), r(vec2(-h.x, h.y)), r(-h)], 4., INK, 1.);
            let (p, q) = (vec2(-120., -150.), vec2(60., 160.)); s.dot(r(p), 8., BLUE); s.dot(r(q), 8., BLUE);
            let v = [r(p), r(q)]; let k = hand((t - 4.0) / 0.7); s.line(&v, 7., INK, k); if t > 3.4 { s.pen(at(&v, k), if t < 4.0 { 1. } else { 0. }); }
            s.text(vec2(600., 740.), say2("Turn the page, not your arm", "Xoay giấy, đừng vặn tay"), 22., see(INK, go(t, 1.4, 2.0))); 6.4
        }
        "gaps" => { for (y, even_) in [(230., false), (560., true)] { let t0 = if even_ { 3.0 } else { 0.4 }; let mut x = 340.; for i in 0..11 { let u = hand((t - t0 - i as f32 * 0.2) / 0.3); let j = if even_ { 0. } else { [0., 16., -13., 20., -8., 14., -18., 6., 18., -14., 4.][i] }; s.line(&[vec2(x + 70. + j * 0.7, y - 110.), vec2(x + j - 30., y + 110.)], 5., INK, u); x += 52.; } } s.text(vec2(600., 410.), say2("Watch the white gaps, not the lines", "Nhìn khoảng trắng, đừng nhìn nét"), 21., see(BLUE, go(t, 2.8, 3.4))); 6.6 }
        "swing" => {
            let v = bezier(vec2(220., 560.), vec2(300., 90.), vec2(840., 60.), vec2(980., 520.), 60);
            let chop: Vec<Vec2> = [0., 0.14, 0.3, 0.47, 0.62, 0.8, 1.0f32].iter().map(|u| at(&v, *u) + vec2(0., 0.)).collect();
            if t < 4.0 { let u = ((t - 0.4) / 3.0).clamp(0., 1.); s.line(&chop, 6., INK, u); s.pen(at(&chop, u), 0.); s.text(vec2(600., 670.), say2("Piece by piece: it breaks", "Nhích từng đoạn: bị gãy khúc"), 21., INK); }
            else { let u = hand((t - 5.4) / 0.9); let z = ((t - 4.0) / 0.7).min(2.0); let g = hand(if z > 1.0 { 2.0 - z } else { z }); s.line(&chop, 4., see(GREY, 0.9), 1.); s.line(&v, 7., INK, u); s.pen(at(&v, if t < 5.4 { g } else { u }), if t < 5.4 { 1. } else { 0. }); s.text(vec2(600., 670.), say2("One swing: it stays round", "Một cú vung: cong đều"), 21., INK); }
            7.4
        }
        "scurve" => { let v = bezier(vec2(180., 520.), vec2(480., -160.), vec2(700., 980.), vec2(1020., 270.), 80); let u = hand((t - 0.6) / 1.4); s.line(&v, 7., INK, u); if u < 1.0 { s.pen(at(&v, u), 0.); } let m = at(&v, 0.5); if t > 2.2 { let k = go(t, 2.2, 2.8); s.dot(m, 9. * k, RED); s.text(m + vec2(150., -40.), say2("here it changes sides", "chỗ này đổi chiều cong"), 19., see(RED, k)); for (a, q) in [(0.24, -1.0f32), (0.76, 1.0)] { let p = at(&v, a); let n = (at(&v, a + 0.02) - at(&v, a - 0.02)).normalize().perp() * q; s.seg(p + n * 20., p + n * (20. + 60. * k), 3., see(BLUE, k)); } } 5.4 }
        "plate" => {
            // A real disc turning in space, with its two axes.
            let a = 0.12 + 1.4 * (0.5 - 0.5 * (t * 0.8 + s.turn.y * 0.02).cos()); let r = 250.0; let c = vec2(600., 380.);
            let e = Ell { c, a: r, b: r * a.sin().abs().max(0.02), ang: 0. };
            let f: Vec<Pos2> = e.all().iter().map(|p| (s.to)(*p)).collect(); s.p.add(egui::Shape::convex_polygon(f, see(BLUE, 0.13), egui::Stroke::NONE));
            s.ell(&e, 6., INK, 1.); s.seg(c - vec2(r, 0.), c + vec2(r, 0.), 3., BLUE); s.seg(c - vec2(0., e.b), c + vec2(0., e.b), 3., RED);
            s.text(c + vec2(r * 0.5, 26.), say2("major axis: fixed in this view", "trục dài cố định ở góc chiếu này"), 18., BLUE); s.text(c + vec2(0., -e.b - 34.), say2("short width: opens and closes", "chiều hẹp: mở ra khép lại"), 18., RED); 8.0
        }
        "press" => { let w = |u: f32| 1.6 + 17. * u; for i in 0..3 { let y = 200. + i as f32 * 150.; let u = hand((t - 0.4 - i as f32 * 2.0) / 1.5); let n = 60; let k = |x: f32| match i { 0 => x, 1 => 1. - x, _ => (x * PI).sin() }; let m = (u * n as f32) as usize; if m > 1 { let p: Vec<Pos2> = (0..=m).map(|j| (s.to)(vec2(220. + 760. * j as f32 / n as f32, y))).collect(); let z: Vec<f32> = (0..=m).map(|j| w(k(j as f32 / n as f32)) * s.k).collect(); s.p.add(egui::Shape::mesh(band(&p, &z, INK))); } if u > 0. && u < 1. { let q = vec2(220. + 760. * u, y); s.pen(q, 0.); let g = k(u); s.p.rect_filled(egui::Rect::from_min_max((s.to)(vec2(1040., 640. - 400. * g)), (s.to)(vec2(1066., 640.))), 5. * s.k, BLUE); } } s.text(vec2(1053., 672.), say2("force", "lực"), 17., BLUE); 6.6 }
        "leak" => {
            let v = [vec2(330., 210.), vec2(860., 170.), vec2(900., 560.), vec2(420., 620.)]; let shut = t > 5.0;
            for i in 0..4 { let (a, b) = (v[i], v[(i + 1) % 4]); let b = if i == 1 && !shut { a.lerp(b, 0.8) } else { b }; s.seg(a, b, 8., INK); }
            let r = |k: f32| { let c = vec2(630., 390.); let n = 60; let e: Vec<Pos2> = (0..n).map(|i| { let d = Vec2::from_angle(i as f32 / n as f32 * TAU); let mut m = 2000f32; for i in 0..4 { let (a, q) = (v[i], v[(i + 1) % 4] - v[i]); let z = d.perp_dot(q); if z.abs() > 1e-4 { let u = (a - c).perp_dot(q) / z; let w = (a - c).perp_dot(d) / z; if u > 0. && (0. ..=1.).contains(&w) { m = m.min(u); } } } (s.to)(c + d * (m - 6.).min(900. * k)) }).collect(); e };
            let k = if shut { go(t, 5.4, 6.8) } else { go(t, 0.8, 2.2) };
            if k > 0. { s.p.add(egui::Shape::convex_polygon(r(k), see(BLUE, 0.4), egui::Stroke::NONE)); }
            if !shut { let g = v[1].lerp(v[2], 0.9); let z = go(t, 2.0, 4.2); if z > 0. { for i in 0..9 { let u = (z * 1.3 - i as f32 * 0.07).clamp(0., 1.); let p = bezier(g, g + vec2(90., 0.), g + vec2(130., 90.), g + vec2(130., 260.), 20); s.dot(at(&p, u), 15. - i as f32, see(BLUE, 0.6)); } } }
            s.text(vec2(620., 720.), if shut { say2("Closed: G fills only the inside", "Khép kín: phím G chỉ tô bên trong") } else { say2("A gap: the colour runs out", "Hở một góc: màu tràn ra ngoài") }, 21., INK); 8.0
        }
        "bias" => { let o = vec2(300., 560.); let l = 420.; let real = 38f32.to_radians(); let k = go(t, 1.4, 2.8); s.seg(o, o + vec2(l, 0.), 7., INK); let f = |a: f32| o + vec2(a.cos(), -a.sin()) * l; s.seg(o, f(real), 7., INK); let g = 38f32 + 11. * k; if k > 0. { s.line(&[o, f(g.to_radians())], 5., RED, 1.); s.text(f(g.to_radians()) + vec2(40., -26.), say2("what people draw", "đa số vẽ thành thế này"), 19., see(RED, k)); } s.text(f(real) + vec2(110., 10.), say2("what is there", "góc thật"), 19., INK); if t > 3.6 { let k = go(t, 3.6, 4.6); let up = o - vec2(0., l * k); s.line(&[o, up], 3., BLUE, 1.); s.line(&Ell::circle(o, 170.).arc(-PI * 0.5, -real), 3., BLUE, k); s.text(o + vec2(-125., -230.), say2("compare with\nupright", "so với đường\nthẳng đứng"), 19., see(BLUE, k)); } 7.2 }
        "measure" => { let (a, w, h) = (vec2(470., 160.), 170., 510.); s.line(&[a, a + vec2(w, 0.), a + vec2(w, h), a + vec2(0., h), a], 7., INK, 1.); for i in 0..3 { let k = go(t, 0.8 + i as f32 * 1.0, 1.5 + i as f32 * 1.0); if k > 0. { let y = a.y + i as f32 * w; let c = vec2(a.x + w * 0.5, y + w * 0.5); s.line(&Ell { c, a: w * 0.5 * k, b: w * 0.5 * k, ang: 0. }.all(), 3., BLUE, 1.); s.text(c, &format!("{}", i + 1), 26., BLUE); } } s.seg(a + vec2(0., -26.), a + vec2(w, -26.), 4., BLUE); s.text(vec2(840., 410.), say2("The width fits into the\nheight three times", "Chiều ngang nằm vừa\ntrong chiều cao ba lần"), 21., see(INK, go(t, 3.6, 4.2))); 6.0 }
        "envelope" => { let (v, _) = (art::flat(b.text("shape", "arrow")), 0); let f = |p: Vec2| p * 5.2 + vec2(300., 130.); let q: Vec<Vec2> = v.iter().map(|l| f(l[0])).collect(); let (lo, hi) = bounds(q.iter().copied()); let _ = (lo, hi);
            // The outline a rubber band would make comes first.
            let mut p = q.clone(); p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y))); let half = |it: Vec<Vec2>| { let mut o: Vec<Vec2> = vec![]; for x in it { while o.len() > 1 && (o[o.len() - 1] - o[o.len() - 2]).perp_dot(x - o[o.len() - 1]) <= 0. { o.pop(); } o.push(x); } o.pop(); o }; let mut hull = half(p.clone()); p.reverse(); hull.extend(half(p)); hull.push(hull[0]);
            s.line(&hull, 4., BLUE, go(t, 0.3, 2.2)); let mut o = q.clone(); o.push(q[0]); s.line(&o, 7., INK, go(t, 3.0, 5.6)); s.text(vec2(600., 730.), if t < 3. { say2("First the big outline", "Trước tiên là đường bao lớn") } else { say2("Then cut into it", "Rồi mới gọt vào trong") }, 21., INK); 6.8 }
        "build" => {
            let (v, helpers) = art::drawing(b.text("art", "cat")); let f = |p: Vec2| (p - vec2(50., 50.)) * 7.2 + vec2(600., 400.);
            let each = b.num("each", 0.5); let mut z = t - 0.3;
            for (i, l) in v.iter().enumerate() { let q: Vec<Vec2> = l.iter().map(|p| f(*p)).collect(); let d = (long(&q) / 900.0).clamp(0.22, 1.0); let u = hand(z / d); let soft = i < helpers; let fade = if soft { 0.75 - 0.5 * go(t, helpers as f32 * 1.2 + 2.0, helpers as f32 * 1.2 + 6.0) } else { 1.0 }; s.line(&q, if soft { 3.5 } else { 6.5 }, if soft { see(BLUE, fade) } else { INK }, u); if u > 0. && u < 1. { s.pen(at(&q, u), 0.); } z -= d + each * 0.5; }
            t - z + 1.4
        }
        "inkover" => { let a = bezier(vec2(260., 560.), vec2(360., 140.), vec2(760., 90.), vec2(940., 420.), 60); let mut r = Rng::new(4); for i in 0..5 { let o = vec2(r.to(-9., 9.), r.to(-10., 10.)); let q: Vec<Vec2> = a.iter().enumerate().map(|(j, p)| *p + o + vec2(0., ((j as f32) * 0.16 + i as f32).sin() * 5.)).collect(); s.line(&q, 3., see(BLUE, 0.5 * (1.0 - 0.6 * go(t, 5., 6.))), ((t - 0.3 - i as f32 * 0.5) / 0.6).clamp(0., 1.)); } let u = hand((t - 4.0) / 1.0); let n = 60; let m = (u * n as f32) as usize; if m > 1 { let p: Vec<Pos2> = a[..=m].iter().map(|p| (s.to)(*p)).collect(); let w: Vec<f32> = (0..=m).map(|j| (3. + 9. * (j as f32 / n as f32 * PI).sin()) * s.k).collect(); s.p.add(egui::Shape::mesh(band(&p, &w, INK))); } if t > 3.0 { s.pen(at(&a, u), if u > 0. && u < 1. { 0. } else { 1. }); } s.text(vec2(600., 680.), if t < 3.4 { say2("Search with light lines", "Dò bằng nét nhẹ") } else { say2("Then one clean line on top", "Rồi một nét sạch đè lên") }, 21., INK); 6.4 }
        // A form in space, turning; what is shown on it is chosen in the lesson.
        _ => {
            let mut r = Rng::new(3);
            let mut m = drills::model(b.text("shape", "box"), &mut r);
            if b.on("lie") { m = m.turned(Mat4::from_rotation_z(PI * 0.5)); }
            let cam = Cam { yaw: b.num("yaw", if matches!(b.text("shape", ""), "slime" | "ball2" | "ball") { 0.0 } else { 0.6 }) + (t * b.num("speed", 0.35)).sin() * b.num("swing", 0.9) + s.turn.x * 0.008, pitch: (b.num("pitch", 0.45) + (t * 0.5).sin() * b.num("nod", 0.0) + s.turn.y * 0.006).clamp(-1.3, 1.3), dist: b.num("dist", 7.0), fov: 0.6 };
            let v = View { cam, at: vec2(600., 400.), size: b.num("size", 205.) * (cam.fov * 0.5).tan() * cam.dist };
            let flat = b.on("grow"); let k = if flat { go(t, 1.2, 2.6) } else { 1.0 };
            (s.model)(&m, &v, &Light { floor: b.get("floor").map(|_| -1.0), ..Light::default() }, k * b.num("shade", 1.0));
            let p = drills::parts(&m, &v);
            let green = Color32::from_rgb(62, 150, 98); let fam = [INK, RED, green, BLUE];
            let tint = b.on("families");
            if b.on("extend") { let g = go(t, 0.8, 2.6); for q in &p { if let Line::Seg(a, z) = q.line && q.family > 0 && q.need == Need::Must { let d = z - a; let c = if tint { fam[q.family as usize] } else { BLUE }; s.line(&[a, a + d * (1. + 7. * g)], 1.8, see(c, 0.55), 1.); s.line(&[z, z - d * (1. + 7. * g)], 1.8, see(c, 0.55), 1.); } } }
            for q in &p {
                let w = q.line.points();
                match q.need { Need::Extra => if b.on("axis") { s.line(&w, 3., RED, 1.) }, Need::Behind => if b.on("hidden") { dashed(s.p, &w, s.to, 2.2 * s.k, see(BLUE, 0.9 * go(t, 1.0, 2.0))) }, Need::Must => s.line(&w, 6., see(if tint && q.family > 0 { fam[q.family as usize] } else { INK }, if q.of == u16::MAX { k } else { 1. }), 1.) }
                if b.on("axes") && let Line::Round(e, ..) = q.line && q.need == Need::Must && q.of != u16::MAX { let d = e.short_way() * e.b; s.line(&[e.c - d, e.c + d], 2.6, RED, 1.); let d = e.long_way() * e.a; s.line(&[e.c - d, e.c + d], 2.6, BLUE, 1.); }
            }
            if b.on("diag") { let h = vec3(1.0, 0.7, 0.75); let f = |x: f32, y: f32| v.on(vec3(x * h.x, y * h.y, h.z)); let g = go(t, 1., 2.4); s.line(&[f(-1., -1.), f(1., 1.)], 3., BLUE, g); s.line(&[f(-1., 1.), f(1., -1.)], 3., BLUE, g); let g = go(t, 2.4, 3.2); s.dot(f(0., 0.), 9. * g, RED); s.line(&[f(0., -1.), f(0., 1.)], 3., RED, g); }
            let _ = Vec3::ZERO; b.num("secs", 12.0)
        }
    }
}
