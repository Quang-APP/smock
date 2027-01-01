//! Colour: measured the way eyes see it, lit the way light really adds up.
use super::{drills::Page, geo::*, ink::*, judge::Aim, light::{MOODS, NONE, around, film, full, ground, land, outlines, rim, shaded, sun, view}, place::Flat, plan::{Bag, Two}, say2, scenes::{Stage, go}, solid::*, tone::{H, Pic, Rgb, Spot, Task, W, depth_of, greys, tint}};
use egui::Color32;
use glam::{Mat4, Vec2, Vec3, vec2, vec3};
use std::{f32::consts::{PI, TAU}, rc::Rc};

pub fn lin(c: Rgb) -> Vec3 { let f = |v: u8| (v as f32 / 255.0).powf(2.2); vec3(f(c[0]), f(c[1]), f(c[2])) }
pub fn out(v: Vec3) -> Rgb { [v.x, v.y, v.z].map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0 + 0.5) as u8) }
/// Lightness and two axes of colour, in steps that look alike (Oklab).
pub fn lab(c: Rgb) -> Vec3 { let c = lin(c); let f = |a: f32, b: f32, d: f32| (a * c.x + b * c.y + d * c.z).cbrt(); let (l, m, s) = (f(0.4122215, 0.5363325, 0.0514460), f(0.2119035, 0.6806995, 0.1073970), f(0.0883025, 0.2817188, 0.6299787)); vec3(0.2104543 * l + 0.7936178 * m - 0.0040721 * s, 1.9779985 * l - 2.4285922 * m + 0.4505937 * s, 0.0259040 * l + 0.7827718 * m - 0.8086758 * s) }
fn unlab(v: Vec3) -> Vec3 { let l = (v.x + 0.3963378 * v.y + 0.2158038 * v.z).powi(3); let m = (v.x - 0.1055613 * v.y - 0.0638542 * v.z).powi(3); let s = (v.x - 0.0894842 * v.y - 1.2914855 * v.z).powi(3); vec3(4.0767417 * l - 3.3077116 * m + 0.2309699 * s, -1.2684380 * l + 2.6097574 * m - 0.3413194 * s, -0.0041961 * l - 0.7034186 * m + 1.7076147 * s) }
/// From lightness, strength and hue in degrees (30 red, 90 yellow, 145 green, 250 blue). Weaker where a screen can't show it.
pub fn lch(l: f32, c: f32, h: f32) -> Rgb { let mut c = c; loop { let a = h.to_radians(); let v = unlab(vec3(l, c * a.cos(), c * a.sin())); if c <= 0.0 || v.min_element() > -0.004 && v.max_element() < 1.004 { return out(v); } c -= 0.004; } }
pub fn parts(c: Rgb) -> (f32, f32, f32) { let v = lab(c); (v.x, vec2(v.y, v.z).length(), v.z.atan2(v.y).to_degrees().rem_euclid(360.0)) }
pub fn apart(a: Rgb, b: Rgb) -> f32 { lab(a).distance(lab(b)) }
/// How warm: towards orange, or away from it.
pub fn warm(c: Rgb) -> f32 { let v = lab(c); v.y * 0.64 + v.z * 0.77 }
pub fn ink(c: Rgb) -> Color32 { Color32::from_rgb(c[0], c[1], c[2]) }
fn mid(a: Rgb, b: Rgb, u: f32) -> Rgb { out(lin(a).lerp(lin(b), u)) }
/// Turns a hue a part of the way towards another, the shorter way round.
fn towards(h: f32, to: f32, by: f32) -> f32 { let d = (to - h + 540.0).rem_euclid(360.0) - 180.0; h + d.clamp(-by, by) }
/// Illustrative palette examples, not a model of all physical lighting.
#[derive(Clone, Copy, Debug)]
pub enum RampLight { Neutral, WarmCool, CoolWarm }
pub fn ramp(base: Rgb, n: usize) -> Vec<Rgb> { ramp_in(base,n,RampLight::Neutral) }
pub fn ramp_in(base: Rgb, n: usize, lighting: RampLight) -> Vec<Rgb> {
    if n <= 1 { return if n == 0 { vec![] } else { vec![base] }; }
    let (l,c,h)=parts(base);
    let (highlight,shadow)=match lighting { RampLight::Neutral => (h,h), RampLight::WarmCool => (95.0,285.0), RampLight::CoolWarm => (285.0,95.0) };
    (0..n).map(|i| {
        let u=i as f32/(n-1) as f32*2.0-1.0;
        if u == 0.0 { return base; }
        if u < 0.0 { lch(l+(0.95-l)*-u*0.72, c*(1.0+u*0.45), towards(h,highlight,26.0*-u)) }
        else { lch(l*(1.0-0.56*u), c*(1.0-0.18*u), towards(h,shadow,34.0*u)) }
    }).collect()
}
pub const STUFF: [(&str, Rgb); 9] = [("leaf", [112, 164, 78]), ("skin", [224, 160, 126]), ("clay", [196, 112, 78]), ("slime", [86, 176, 128]), ("stone", [140, 142, 150]), ("gold", [222, 166, 60]), ("berry", [190, 64, 92]), ("sea", [58, 134, 178]), ("cloth", [128, 104, 170])];
pub fn named(n: &str) -> Rgb { STUFF.iter().find(|s| s.0 == n).map_or([150, 150, 150], |s| s.1) }
/// Sets for a free page.
pub fn palette(n: &str) -> Vec<Rgb> { match n {
    "three" => vec![[244, 226, 190], [214, 104, 72], [46, 52, 84]], "four" => vec![[240, 232, 208], [226, 168, 84], [92, 140, 132], [44, 46, 72]],
    "warm" => vec![[250, 232, 196], [240, 178, 104], [206, 98, 66], [122, 52, 62], [52, 32, 52]], "cold" => vec![[226, 240, 236], [150, 198, 206], [78, 136, 172], [54, 74, 126], [32, 32, 66]],
    n => ramp(named(n), 5) } }

/// Colours of sky, far hill, middle, near, window over a day.
pub const HOURS: [(&str, [Rgb; 5], &str, &str); 5] = [
    ("morning", [[247, 216, 188], [198, 174, 194], [142, 134, 166], [84, 84, 120], [255, 240, 200]], "Morning: pale, warm sky, soft violet shadows", "Sáng sớm: trời ấm và nhạt, bóng tím dịu"),
    ("noon", [[150, 202, 234], [146, 186, 182], [134, 176, 104], [72, 124, 74], [66, 70, 92]], "Noon: clear colours, clear shadows", "Trưa: màu rõ, bóng rõ"),
    ("evening", [[244, 152, 92], [182, 98, 108], [112, 64, 100], [50, 36, 66], [255, 216, 124]], "Evening: a burning sky, everything else dark and violet", "Chiều tà: trời rực, còn lại tối và ngả tím"),
    ("night", [[36, 46, 92], [27, 36, 72], [19, 25, 50], [46, 56, 92], [255, 198, 92]], "Night: blue, not black. One warm light", "Đêm: xanh chứ không đen. Một đốm sáng ấm"),
    ("fog", [[208, 214, 214], [184, 194, 198], [140, 154, 162], [78, 92, 104], [236, 216, 170]], "Fog: colours fade away with distance", "Sương: càng xa màu càng phai"),
];
/// The scheme as a picture of the same place. `zoom` puts it on the page.
fn scene(s: &Stage<'_>, c: &[Rgb; 5], zoom: &dyn Fn(Vec2) -> Vec2) { place(s, c, zoom, &|| {}) }
/// `behind`: what stands in the sky.
fn place(s: &Stage<'_>, c: &[Rgb; 5], zoom: &dyn Fn(Vec2) -> Vec2, behind: &dyn Fn()) {
    let low = mid(c[0], c[1], 0.45); let q = [vec2(0., 0.), vec2(600., 0.), vec2(600., 360.), vec2(0., 360.)].map(|q| (s.to)(zoom(q))); let mut m = egui::Mesh::default(); for (q, c) in q.into_iter().zip([c[0], c[0], low, low]) { m.colored_vertex(q, ink(c)); } m.add_triangle(0, 1, 2); m.add_triangle(0, 2, 3); s.p.add(egui::Shape::mesh(m)); behind();
    for (p, l) in land().into_iter().skip(1) { super::ink::fill(s.p, &p.iter().map(|q| zoom(*q)).collect::<Vec<_>>(), s.to, ink(c[l])); }
}
fn whole(q: Vec2) -> Vec2 { vec2(195.0 + q.x * 1.35, 10.0 + q.y * 1.25) }
fn says(s: &Stage<'_>, y: f32, x: &str) { super::views::says(s, y, x) }
fn patch(s: &Stage<'_>, c: Vec2, h: Vec2, r: f32, k: Rgb) { s.p.rect_filled(egui::Rect::from_min_max((s.to)(c - h), (s.to)(c + h)), r * s.k, ink(k)); }
/// Light on a point: a sun of its own colour, and the sky from above.
fn lit(albedo: Vec3, q: &Spot, l: Vec3, sun: Vec3, sky: Vec3, open: bool) -> [f32; 4] { let d = if open { q.n.dot(l).max(0.0) } else { 0.0 }; let up = 0.5 + 0.5 * q.n.y; full(out(albedo * (sun * d + sky * (0.35 + 0.65 * up)))) }

/// The answer to a page: patches with the colours that belong there.
struct Patches { want: Vec<u8>, area: Vec<u16>, pal: Vec<Rgb>, pg: Page, next: u16 }
impl Patches {
    fn new(pal: Vec<Rgb>) -> Self { Self { want: vec![0; W * H], area: vec![0; W * H], pal, pg: Page::default(), next: 1 } }
    fn solid(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb) { self.pg.pics.push(Rc::new(Pic { at: [x as usize, y as usize, w as usize, h as usize], px: vec![[c[0], c[1], c[2], 255]; w as usize * h as usize] })); }
    fn ask(&mut self, x: f32, y: f32, w: f32, h: f32, tone: usize) { for y in y as usize..(y + h) as usize { for x in x as usize..(x + w) as usize { self.want[y * W + x] = tone as u8 + 1; self.area[y * W + x] = self.next; } } self.next += 1; let p = vec![vec2(x, y), vec2(x + w, y), vec2(x + w, y + h), vec2(x, y + h), vec2(x, y)]; self.pg.set.flats.push(Flat { p, tone: 0.0, edge: 0.9 }); }
    fn done(mut self, mix: bool) -> Page { let mask: Vec<bool> = self.want.iter().map(|w| *w > 0).collect(); let walls = self.area.iter().map(|a| if *a == 0 { u16::MAX } else { *a }).collect(); self.pg.task = Some(Task { pal: self.pal, want: Rc::new(self.want), area: Rc::new(self.area), walls: Rc::new(walls), mask: Some(Rc::new(mask)), mix, ..Task::default() }); self.pg }
}
fn any(r: &mut Rng, weak: bool) -> Rgb { lch(r.to(0.42, 0.82), if weak { r.to(0.02, 0.07) } else { r.to(0.06, 0.17) }, r.to(0.0, 360.0)) }
pub fn page(kind: &str, b: &Bag, r: &mut Rng) -> Option<Page> {
    let n = b.num("n", 3.0) as usize;
    Some(match kind {
        // A colour to be mixed: beside the empty place stands the one to match.
        "mix" => {
            let mut pal = vec![]; while pal.len() < n { let c = any(r, b.on("weak")); if pal.iter().all(|p| apart(*p, c) > 0.12) { pal.push(c); } }
            let mut p = Patches::new(pal.clone()); let w = 1120.0 / n as f32; let trick = b.on("ground");
            for (i, c) in pal.iter().enumerate() { let x = 40.0 + i as f32 * w; let (g, h) = if trick { let (l, _, a) = parts(*c); (lch((l + 0.24 * r.sign()).clamp(0.25, 0.92), 0.13, a + 180.0), lch(l, 0.12, a + 30.0 * r.sign())) } else { ([244, 241, 234], [244, 241, 234]) };
                if trick { p.solid(x, 120.0, w - 20.0, 280.0, g); p.solid(x, 400.0, w - 20.0, 280.0, h); p.solid(x + w * 0.5 - 70.0, 200.0, 120.0, 120.0, *c); p.ask(x + w * 0.5 - 70.0, 480.0, 120.0, 120.0, i); } else { p.solid(x, 180.0, w - 20.0, 210.0, *c); p.ask(x, 400.0, w - 20.0, 210.0, i); } }
            p.done(true)
        }
        // A grey, and which of the colours is just as light.
        "equal" => {
            let mut hue: Vec<f32> = (0..8).map(|i| i as f32 * 45.0 + 10.0).collect(); r.mix(&mut hue); let pal: Vec<Rgb> = hue.iter().enumerate().map(|(i, h)| lch(0.34 + i as f32 * 0.082, 0.12, *h)).collect(); let mut order: Vec<usize> = (0..8).collect(); r.mix(&mut order); let mut p = Patches::new(order.iter().map(|i| pal[*i]).collect()); let w = 1120.0 / n as f32; let mut pick: Vec<usize> = (0..8).collect(); r.mix(&mut pick);
            for i in 0..n { let x = 40.0 + i as f32 * w; let c = p.pal[pick[i]]; let g = lch(parts(c).0, 0.0, 0.0); p.solid(x, 180.0, w - 20.0, 210.0, g); p.ask(x, 390.0, w - 20.0, 210.0, pick[i]); }
            p.done(false)
        }
        // The steps of a colour, some of them missing.
        "ramp" => {
            let mut all: Vec<Rgb> = STUFF.iter().filter(|s| s.0 != "stone").map(|s| s.1).collect();
            r.mix(&mut all);
            let mut base: Vec<Rgb> = vec![];
            for c in all {
                let h = parts(c).2;
                if base.iter().all(|b| ((parts(*b).2 - h + 540.0).rem_euclid(360.0) - 180.0).abs() > 55.0) { base.push(c); }
            }
            let rows = n.max(1).min(base.len());
            let mut pal: Vec<Rgb> = vec![];
            let ramps: Vec<Vec<Rgb>> = base[..rows].iter().map(|c| ramp_in(*c,5,[RampLight::Neutral,RampLight::WarmCool,RampLight::CoolWarm][r.below(3)])).collect();
            // Endpoints and middle show the actual lighting context. Fill only
            // the two intermediate patches; don't judge an arbitrary hue recipe.
            for v in &ramps {
                for i in [1,3] { if !pal.contains(&v[i]) { pal.push(v[i]); } }
            }
            if b.on("trap") {
                for v in &ramps {
                    let (_, c, h) = parts(v[2]);
                    for x in [lch(parts(v[3]).0,0.0,0.0), lch(parts(v[1]).0,c,h+150.0)] {
                        if !pal.contains(&x) { pal.push(x); }
                    }
                }
            }
            r.mix(&mut pal);
            let mut p = Patches::new(pal);
            let h=660.0/rows as f32;
            for (j, v) in ramps.iter().enumerate() {
                for (i,c) in v.iter().enumerate() {
                    let (x,y)=(40.0+i as f32*224.0,70.0+j as f32*h);
                    if i==1 || i==3 { let k=p.pal.iter().position(|q| q==c).unwrap(); p.ask(x,y,224.0,h-50.0,k); }
                    else { p.solid(x,y,224.0,h-50.0,*c); }
                }
            }
            p.done(false)
        }
        // Things under a coloured lamp.
        "lit" => {
            let (lamp, _) = [(0, vec3(1.0, 0.62, 0.26)), (1, vec3(0.35, 0.55, 1.0)), (2, vec3(1.0, 0.36, 0.42)), (3, vec3(0.42, 1.0, 0.55))].map(|q| (q.1, q.0))[r.below(4)]; let things = [[236, 234, 228], [206, 66, 58], [92, 160, 72], [64, 104, 190], [226, 186, 70]]; let mut order: Vec<usize> = (0..5).collect(); r.mix(&mut order); let order = &order[..n.min(5)];
            let see = |c: Rgb| out(lin(c) * lamp * 1.15); let mut pal: Vec<Rgb> = vec![]; for i in order { pal.push(see(things[*i])); } let traps: Vec<Rgb> = order.iter().map(|i| things[*i]).filter(|c| pal.iter().all(|p| apart(*p, *c) > 0.09)).take(3).collect(); if pal.iter().enumerate().any(|(i, c)| pal[..i].iter().any(|d| apart(*c, *d) < 0.05)) { return page(kind, b, r); } let right = pal.clone(); pal.extend(traps); r.mix(&mut pal);
            let mut p = Patches::new(pal); let w = 1120.0 / order.len() as f32; for (i, t) in order.iter().enumerate() { let x = 40.0 + i as f32 * w; p.solid(x, 250.0, w - 20.0, 130.0, things[*t]); let k = p.pal.iter().position(|q| *q == right[i]).unwrap(); p.ask(x, 420.0, w - 20.0, 230.0, k); }
            let c = out(lamp); p.pg.lamp = Some((vec2(600.0, 130.0), c)); p.done(false)
        }
        // The same place at another hour.
        "hours" => { let v: Vec<&str> = b.text("m", "noon").split(',').collect(); let m = v[r.below(v.len())]; let m = HOURS.iter().find(|q| q.0 == m).unwrap(); super::tone::mood(m.1.to_vec(), [1, 2, 3, 4, 5], b.on("mix"), r) }
        // Two patches: which one?
        "choose" if matches!(b.text("q", ""), "warm" | "dark" | "strong") => {
            let q = b.text("q", "warm"); let hard = b.num("hard", 1.0); let mut pg = Page::default(); let n = b.num("n", 6.0) as usize;
            for i in 0..n { let (x, y) = (40.0 + (i % 3) as f32 * 380.0, 60.0 + (i / 3) as f32 * 360.0); let (a, c) = loop { let l = r.to(0.5, 0.78); let h = r.to(0.0, 360.0); let k = r.to(0.03, 0.12); let (a, c) = match q { "dark" => { let d = r.to(0.09, 0.16) / hard * r.sign(); (lch(l + d * 0.5, r.to(0.08, 0.16), h), lch(l - d * 0.5, r.to(0.08, 0.16), h + r.to(80.0, 280.0))) } "strong" => (lch(l, k, h), lch(l + r.to(-0.1, 0.1), k + r.to(0.045, 0.07) / hard, h + r.to(-60.0, 60.0))), _ => (lch(l, k, h), lch(l + r.to(-0.08, 0.08), k, h + r.to(25.0, 70.0) / hard * r.sign())) };
                    let f = |c: Rgb| match q { "dark" => -parts(c).0, "strong" => parts(c).1, _ => warm(c) }; let d = f(a) - f(c); let need = match q { "dark" => 0.07, "strong" => 0.032, _ => 0.03 } / hard; if d.abs() > need { break if d > 0.0 { (a, c) } else { (c, a) }; } };
                let left = r.unit() < 0.5; let (u, w) = if left { (a, c) } else { (c, a) }; let mut put = |x: f32, c: Rgb| pg.pics.push(Rc::new(Pic { at: [x as usize, y as usize, 180, 320], px: vec![[c[0], c[1], c[2], 255]; 180 * 320] })); put(x, u); put(x + 180.0, w); let g = vec2(if left { x } else { x + 180.0 }, y); pg.aims.push(Aim::Pick(g, g + vec2(180.0, 320.0), vec2(x, y), vec2(x + 360.0, y + 320.0))); }
            pg.why = Some(match q { "dark" => Two("Squint until the colours almost vanish. The one that stays longer against the paper is the darker one.", "Nheo mắt tới khi màu gần như biến mất. Màu nào còn nổi trên nền giấy lâu hơn thì tối hơn."), "strong" => Two("Strong is not the same as dark. Ask which one is farther from grey.", "Rực không giống với tối. Hãy hỏi màu nào cách xa màu xám hơn."), _ => Two("Warm leans towards orange, cold towards blue. A red can be colder than another red, too.", "Ấm là ngả về cam, lạnh là ngả về xanh dương. Đỏ này cũng có thể lạnh hơn đỏ kia.") }); pg
        }
        _ => return None,
    })
}

/// The ring of hues, as in the app, with a square of strength and light.
fn wheel(s: &Stage<'_>, c: Vec2, r: f32, now: [f32; 3], marks: &[(f32, Color32)]) {
    let n = 120; let mut m = egui::Mesh::default(); let hue = |h: f32| { let v = crate::ui::side::rgb([h.rem_euclid(1.0), 1.0, 1.0]); Color32::from_rgb((v[0] * 255.0) as u8, (v[1] * 255.0) as u8, (v[2] * 255.0) as u8) };
    for i in 0..=n { let h = i as f32 / n as f32; let d = Vec2::from_angle(h * TAU); m.colored_vertex((s.to)(c + d * r), hue(h)); m.colored_vertex((s.to)(c + d * r * 0.82), hue(h)); } for i in 0..n { let a = i * 2; m.add_triangle(a, a + 1, a + 3); m.add_triangle(a, a + 3, a + 2); } s.p.add(egui::Shape::mesh(m)); s.ell(&Ell::circle(c, r), 1.4, see(PAPER, 0.6), 1.); s.ell(&Ell::circle(c, r * 0.82), 1.4, see(PAPER, 0.6), 1.);
    let q = r * 0.52; let k = [vec2(-q, -q), vec2(q, -q), vec2(q, q), vec2(-q, q)]; for col in [[Color32::WHITE, hue(now[0]), hue(now[0]), Color32::WHITE], [Color32::TRANSPARENT, Color32::TRANSPARENT, Color32::BLACK, Color32::BLACK]] { let mut m = egui::Mesh::default(); for (k, col) in k.iter().zip(col) { m.colored_vertex((s.to)(c + *k), col); } m.add_triangle(0, 1, 2); m.add_triangle(0, 2, 3); s.p.add(egui::Shape::mesh(m)); }
    let knob = |p: Vec2| { s.dot(p, 13., Color32::WHITE); s.dot(p, 10., INK); s.dot(p, 7.5, Color32::WHITE); }; knob(c + Vec2::from_angle(now[0] * TAU) * r * 0.91); knob(c + vec2(-q + now[1] * 2. * q, q - now[2] * 2. * q)); for (h, col) in marks { let p = c + Vec2::from_angle(h * TAU) * r * 0.91; s.ell(&Ell::circle(p, 17.), 4., *col, 1.); }
}
fn hsv(h: f32, s: f32, v: f32) -> Rgb { crate::ui::side::rgb([h.rem_euclid(1.0), s, v]).map(|v| (v * 255.0 + 0.5) as u8) }
/// Which of three words belongs to a moment; words change where the picture does.
pub fn draw(name: &str, b: &Bag, s: &mut Stage<'_>) -> Option<f32> {
    let t = s.t; let wave = |a: f32, z: f32| 0.5 - 0.5 * ((t - a) / (z - a)).clamp(0., 1.).mul_add(TAU, 0.).cos();
    Some(match name {
        "dials" => {
            let (mut h, mut sa, mut v) = (0.04, 0.72, 0.86); let part = if t < 4. { h += wave(0.5, 4.) * 0.9; 0 } else if t < 7.6 { sa -= wave(4., 7.6) * 0.66; 1 } else { v -= wave(7.6, 11.2) * 0.62; 2 }; if s.turn != Vec2::ZERO { h += s.turn.x * 0.002; v = (v - s.turn.y * 0.003).clamp(0.1, 1.0); }
            wheel(s, vec2(330., 380.), 230., [h.rem_euclid(1.), sa, v], &[]); let c = hsv(h, sa, v); let vw = view(0.2, 0.3, vec2(860., 330.), 170.); let m = Model::one(Shape::Ball(1.0)); let l = around(-0.6, 0.7); let pal = ramp(c, 5); film(s, [680., 150., 360., 360.], &[h, sa, v], &m, &vw, &|q, _| q.map_or(NONE, |q| full(tint(&pal, depth_of(&m, q, l, 5), true))));
            for (i, (x, u)) in [(say2("hue", "sắc màu"), h.rem_euclid(1.)), (say2("strength", "độ rực"), sa), (say2("lightness", "độ sáng"), v)].into_iter().enumerate() { let y = 560. + i as f32 * 44.; let on = i == part; s.text(vec2(730., y), x, 18., if on { INK } else { GREY }); s.seg(vec2(810., y), vec2(1050., y), 5., see(INK, 0.15)); s.seg(vec2(810., y), vec2(810. + 240. * u, y), 5., if on { BLUE } else { see(INK, 0.4) }); }
            says(s, 755., [say2("Hue: where on the ring", "Sắc màu: nằm đâu trên vòng"), say2("Strength: from grey to full", "Độ rực: từ xám tới rực hết cỡ"), say2("Lightness: from black upwards", "Độ sáng: từ đen đi lên")][part]); 11.4
        }
        "deceive" => {
            let (a, z) = ([214, 120, 52], [70, 132, 168]); let c = [168, 146, 120]; let g = go(t, 5.4, 6.8); patch(s, vec2(300., 330.), vec2(270., 250.), 0., a); patch(s, vec2(900., 330.), vec2(270., 250.), 0., z); for x in [300., 900.] { patch(s, vec2(x, 330.), vec2(75., 75.), 0., c); } if g > 0. { let w = 300. * g; patch(s, vec2(300. + w, 330.), vec2(w, 26.), 0., c); }
            says(s, 690., if t < 5.4 { say2("One looks cold and dull, the other warm. Really?", "Ô này trông lạnh và xỉn, ô kia trông ấm. Thật không?") } else { say2("The same colour. Its neighbours changed it", "Cùng một màu. Hàng xóm đã làm nó đổi") }); 9.
        }
        "ingrey" => {
            // The same scheme twice: once with a clear order of light and dark, once without.
            let bad = [lch(0.66, 0.11, 230.), lch(0.66, 0.1, 320.), lch(0.66, 0.12, 140.), lch(0.66, 0.13, 40.), lch(0.68, 0.13, 95.)]; let good = HOURS[1].1; let g = go(t, 2.4, 4.2) * (1. - go(t, 8., 9.4)); let f = |c: [Rgb; 5]| c.map(|c| { let l = parts(c).0; mid(c, lch(l, 0., 0.), g) });
            for (i, c) in [good, bad].into_iter().enumerate() { let x = 40. + i as f32 * 570.; let z = move |q: Vec2| vec2(x + q.x * 0.92, 110. + q.y * 0.92); scene(s, &f(c), &z); }
            says(s, 700., if g < 0.5 { say2("Both are colourful. Which one is clearer?", "Cả hai đều nhiều màu. Bức nào rõ hơn?") } else { say2("Without colour the right one falls apart: all of it is equally light", "Bỏ màu đi thì bức bên phải tan mất: chỗ nào cũng sáng như nhau") }); 10.
        }
        "warmcold" => {
            let c = vec2(330., 380.); wheel(s, c, 240., [0.07, 0.8, 0.9], &[]); let g = go(t, 1., 2.); let d = Vec2::from_angle((0.07 + 0.25) * TAU); s.line(&[c - d * 290. * g, c + d * 290. * g], 4., INK, 1.); s.text(c + Vec2::from_angle(0.07 * TAU) * 285., say2("warm", "ấm"), 22., see(INK, g)); s.text(c - Vec2::from_angle(0.07 * TAU) * 292., say2("cold", "lạnh"), 22., see(INK, g));
            // A plain grey between warm neighbours looks cold.
            let u = go(t, 3.4, 5.4) - go(t, 7.4, 9.); let ground = mid([150, 150, 150], [226, 132, 58], u); patch(s, vec2(880., 380.), vec2(210., 210.), 0., ground); patch(s, vec2(880., 380.), vec2(80., 80.), 0., [138, 139, 140]); says(s, 730., if u > 0.4 { say2("Plain grey, and beside orange it looks blue", "Chỉ là màu xám, vậy mà cạnh màu cam nó trông xanh") } else { say2("Warm and cold are a comparison, not a fixed place", "Ấm và lạnh là so sánh, không phải chỗ cố định") }); 10.
        }
        "skylight" => {
            let v = view(0.4, 0.34, vec2(600., 370.), 170.); let m = Model::one(Shape::Ball(1.0)); let l = around(-0.8 + s.turn.x * 0.012, 0.75); let (a, z) = (go(t, 0.4, 1.4) * (1. - go(t, 3.2, 4.)) + go(t, 6.4, 7.4), go(t, 3.4, 4.4)); let sun_ = vec3(1.0, 0.82, 0.56) * a; let sky = vec3(0.24, 0.36, 0.62) * z; let al = lin([226, 222, 214]);
            film(s, [100., 0., 1000., 720.], &[a, z, l.x], &m, &v, &|q, p| if let Some(q) = q { lit(al, q, l, sun_, sky, true) } else if let Some(g) = ground(&v, p, -1.0) { let d = if shaded(&m, g, l) { 0. } else { l.y }; let c = full(out(lin([206, 196, 176]) * (sun_ * d + sky))); [c[0], c[1], c[2], rim(p, vec2(600., 440.), vec2(500., 330.))] } else { NONE });
            if a > 0.5 { sun(s, &v, l, 330., 185.); } says(s, 755., if t < 3.2 { say2("Only the sun: warm light, black shadow", "Chỉ có nắng: sáng ấm, bóng đen") } else if t < 6.4 { say2("Only the sky: weak, blue, from everywhere above", "Chỉ có bầu trời: yếu, xanh, từ khắp phía trên") } else { say2("Both together: warm light, blue shadow. That is a sunny day", "Cả hai: sáng ấm, bóng xanh. Đó là một ngày nắng") }); 10.
        }
        "lamps" => {
            let k = t / 2.8; let i = (k as usize).min(3); let u = go(k - i as f32, 0.6, 1.0); let list = [vec3(1., 1., 1.), vec3(1.0, 0.6, 0.24), vec3(0.32, 0.5, 1.0), vec3(1.0, 0.34, 0.4)]; let lamp = list[i].lerp(list[(i + 1).min(3)], u); let l = around(-0.5, 0.8);
            for (j, c) in [[236, 234, 228], [206, 66, 58], [92, 160, 72], [64, 104, 190]].into_iter().enumerate() { let x = 170. + j as f32 * 287.; let v = view(0.3, 0.3, vec2(x, 420.), 122.); let m = Model::one(Shape::Ball(1.0)); film(s, [x - 135., 285., 270., 270.], &[lamp.x, lamp.y, lamp.z, j as f32], &m, &v, &|q, _| q.map_or(NONE, |q| lit(lin(c), q, l, lamp * 1.05, lamp * 0.12, true))); patch(s, vec2(x, 610.), vec2(34., 22.), 6., c); }
            s.text(vec2(600., 660.), say2("their own colour in white light", "màu thật của chúng dưới ánh sáng trắng"), 16., see(INK, 0.7)); let c = ink(out(lamp)); s.dot(vec2(600., 130.), 34., c); for a in 0..10 { let d = Vec2::from_angle(a as f32 * TAU / 10.); s.line(&[vec2(600., 130.) + d * 46., vec2(600., 130.) + d * 64.], 5., c, 1.); }
            says(s, 755., [say2("White light: everything keeps its colour", "Ánh sáng trắng: vật nào giữ màu nấy"), say2("Orange light: white turns orange, blue turns nearly black", "Ánh sáng cam: trắng thành cam, xanh dương gần như đen"), say2("Blue light: red turns dark", "Ánh sáng xanh: đỏ thành tối"), say2("A thing can only throw back what the light brings", "Vật chỉ dội lại được thứ ánh sáng mang tới")][if u > 0.5 { (i + 1).min(3) } else { i }]); 11.2
        }
        "steps" | "ramps" => {
            let base = named(b.text("c", "leaf"));
            let l = around(-0.7 + s.turn.x * 0.012, 0.7);
            let contexts = [
                (RampLight::Neutral,say2("Only white and black: a little dull", "Chỉ thêm trắng đen: hơi xỉn")),
                (RampLight::WarmCool,say2("Warm light: up to yellow, down to blue", "Sáng ấm: lên vàng, xuống xanh")),
                (RampLight::CoolWarm,say2("Cold light: up to blue, down to red", "Sáng lạnh: lên xanh, xuống đỏ")),
            ];
            for (i,(context,label)) in contexts.into_iter().enumerate() {
                let g = go(t,i as f32*2.2,i as f32*2.2+0.7);
                if g <= 0.0 { continue; }
                let x = 200.0+i as f32*400.0;
                let v = view(0.3,0.3,vec2(x,285.0),142.0);
                let m = Model::one(Shape::Ball(1.0));
                let pal=ramp_in(base,5,context);
                film(s,[x-170.0,100.0,340.0,370.0],&[l.x,i as f32,g],&m,&v,&|q,_| q.map_or(NONE,|q| {
                    let mut c=full(tint(&pal,depth_of(&m,q,l,5),true)); c[3]=g; c
                }));
                for (j,c) in pal.iter().enumerate() {
                    patch(s,vec2(x-128.0+j as f32*64.0,535.0),vec2(48.0,48.0*g),4.0,*c);
                }
                s.text(vec2(x,625.),label,17.0,see(INK,g));
            }
            says(s,750.,say2("The same colour three times. Which row looks alive?", "Cùng một màu, ba cách. Hàng nào nhìn có sức sống?")); 8.0
        }
        "few" => {
            let sets: [([Rgb; 5], &str, &str); 3] = [([[118, 206, 240], [232, 120, 200], [250, 214, 60], [70, 190, 90], [240, 70, 60]], "Five loud colours, and nobody listens", "Năm màu gào cùng lúc, không ai nghe ai"), ([[242, 222, 182], [222, 172, 124], [206, 98, 70], [48, 54, 86], [242, 222, 182]], "Three colours and their mixtures: calm and clear", "Ba màu và màu pha từ chúng: yên và rõ"), ([[222, 230, 214], [150, 184, 172], [84, 132, 126], [42, 50, 74], [232, 164, 84]], "Four: three quiet ones and one that shines", "Bốn màu: ba màu lặng và một màu bật lên")];
            let i = ((t / 3.) as usize).min(2); scene(s, &sets[i].0, &whole); for j in 0..5 { patch(s, vec2(1100., 180. + j as f32 * 78.), vec2(32., 32.), 8., sets[i].0[j]); } says(s, 757., say2(sets[i].1, sets[i].2)); 9.2
        }
        "friends" => {
            let i = ((t / 3.6) as usize).min(2); let h = 0.55 + s.turn.x * 0.001 + (t * 0.3).sin() * 0.03; let dark = see(INK, 0.9); let (marks, c, w): (Vec<(f32, Color32)>, [Rgb; 5], &str) = match i { 0 => (vec![(h - 0.09, dark), (h + 0.09, dark)], [hsv(h, 0.35, 0.95), hsv(h + 0.05, 0.4, 0.78), hsv(h - 0.08, 0.5, 0.56), hsv(h + 0.09, 0.6, 0.3), hsv(h - 0.09, 0.2, 0.98)], say2("Neighbours: quiet, all of one family", "Hàng xóm: êm, như cùng một nhà")), 1 => (vec![(h + 0.5, dark)], [hsv(h, 0.35, 0.95), hsv(h, 0.4, 0.74), hsv(h, 0.5, 0.5), hsv(h, 0.6, 0.27), hsv(h + 0.5, 0.75, 1.0)], say2("Opposites: a little of the other side shines most", "Đối diện: một chút màu phía bên kia là nổi nhất")), _ => (vec![(h + 0.333, dark), (h + 0.667, dark)], [hsv(h, 0.25, 0.96), hsv(h, 0.35, 0.76), hsv(h + 0.333, 0.38, 0.6), hsv(h + 0.333, 0.5, 0.28), hsv(h + 0.667, 0.6, 1.0)], say2("Three corners: lively. Let one of them lead", "Ba góc: rộn ràng. Để một màu dẫn dắt")) };
            wheel(s, vec2(250., 380.), 190., [h.rem_euclid(1.), 0.6, 0.8], &marks); scene(s, &c, &|q| vec2(520. + q.x * 1.05, 90. + q.y * 1.05)); says(s, 740., w); 10.8
        }
        "loud" => {
            let hot = [236, 92, 48]; let mut r = Rng::new(5); let all = go(t, 5.6, 6.6); let one = go(t, 2., 2.8); for i in 0..40 { let (x, y) = (i % 8, i / 8); let c = lch(r.to(0.5, 0.68), 0.025, r.to(180., 280.)); let full_ = lch(r.to(0.6, 0.75), 0.2, r.to(0., 360.)); let c = if i == 21 { mid(c, hot, one) } else { mid(c, full_, all) }; patch(s, vec2(180. + x as f32 * 120., 130. + y as f32 * 120.), vec2(50., 50.), 10., c); }
            says(s, 745., if t < 2. { say2("Quiet colours", "Màu lặng") } else if t < 5.6 { say2("One loud one: the eye is there at once", "Một màu rực: mắt tới đó ngay lập tức") } else { say2("All loud: where is it now?", "Tất cả đều rực: nó đâu rồi?") }); 9.
        }
        "fleshes" => {
            let l = around(-0.7 + s.turn.x * 0.012, 0.7); for (i, (k, w)) in [("skin", say2("skin: reddest at the edge of the shadow", "da: đỏ nhất ở mép bóng")), ("leaf", say2("leaf: glows where light comes through", "lá: ánh lên chỗ sáng xuyên qua")), ("gold", say2("gold: brown and pale yellow, no 'gold paint'", "vàng kim: nâu và vàng nhạt, không có 'màu vàng kim'"))].into_iter().enumerate() {
                let g = go(t, i as f32 * 1.4, i as f32 * 1.4 + 0.8); if g <= 0. { continue; } let x = 210. + i as f32 * 390.; let v = view(0.3, 0.3, vec2(x, 330.), 150.); let m = Model::one(Shape::Ball(1.0)); let eye = v.cam.eye(); film(s, [x - 165., 165., 330., 330.], &[l.x, i as f32, g], &m, &v, &|q, _| q.map_or(NONE, |q| { let mut c = full(flesh(k, q, eye, l)); c[3] = g; c })); for (j, c) in w.split(": ").enumerate() { s.text(vec2(x, 540. + j as f32 * 34.), c, if j == 0 { 21. } else { 14.5 }, see(INK, g)); }
            } 7.
        }
        "air" => {
            let u = go(t, 1., 3.) - go(t, 6.6, 8.2); let c = HOURS[1].1; let sky = c[0]; let f = |k: f32| mid(lch(0.5, 0.1, 140.), sky, k * u); let near = f(0.); let col = [sky, f(0.72), f(0.34), mid(near, [40, 60, 40], 0.4), [66, 70, 92]]; scene(s, &col, &whole); says(s, 757., if u > 0.5 { say2("Air lies between: the farther, the more it looks like the sky", "Có không khí ở giữa: càng xa càng giống màu trời") } else { say2("The same green everywhere: flat", "Chỗ nào cũng một màu xanh lá: phẳng lì") }); 9.
        }
        "hours" => {
            let k = (t / 3.4).min(3.0); let i = (k as usize).min(2); let u = go(k - i as f32, 0.5, 1.0); let (a, z) = (HOURS[i], HOURS[i + 1]); let mut c = a.1; for j in 0..5 { c[j] = mid(a.1[j], z.1[j], u); } let sky = || { let d = (k + s.turn.x * 0.004) / 2.6; if d < 1.05 { let p = whole(vec2(60. + 480. * d, 300. - 250. * (d * PI).sin())); if p.y < 370. { s.dot(p, 30., ink(mid(c[0], [255, 248, 220], 0.75))); } } else { let p = whole(vec2(180., 90.)); s.dot(p, 22., ink([226, 230, 240])); s.dot(p + vec2(10., -6.), 20., ink(c[0])); } }; place(s, &c, &whole, &sky);
            let w = if u > 0.5 { z } else { a }; says(s, 757., say2(w.2, w.3)); 12.4
        }
        "outfit" => {
            // One figure, three ways to share out light and dark.
            let l = around(-0.7, 0.7); let _ = outlines; for (i, (body, hat, w)) in [(lch(0.62, 0.13, 150.), lch(0.62, 0.15, 30.), say2("same lightness: one lump", "cùng độ sáng: dính thành một cục")), (lch(0.74, 0.1, 150.), lch(0.42, 0.13, 25.), say2("light and dark: clear parts", "một sáng một tối: tách bạch")), (lch(0.72, 0.035, 150.), lch(0.5, 0.19, 28.), say2("one part loud: that's its sign", "một phần rực: đó là dấu hiệu của nó"))].into_iter().enumerate() {
                let g = go(t, i as f32 * 1.8, i as f32 * 1.8 + 0.8); if g <= 0. { continue; } let x = 210. + i as f32 * 390.; let v = view(0.4, 0.22, vec2(x, 330.), 140.); let m = Model::one(Shape::Ball(0.95)).turned(Mat4::from_translation(vec3(0., -0.4, 0.)) * Mat4::from_scale(vec3(1.1, 0.9, 1.1))).with(Shape::Drum(1.0, 0.1, 0.5), Mat4::from_translation(vec3(0., 0.7, 0.)) * Mat4::from_rotation_z(-0.12)); let (p, q_) = (ramp(body, 5), ramp(hat, 5)); film(s, [x - 185., 60., 370., 460.], &[i as f32, g], &m, &v, &|q, _| q.map_or(NONE, |q| { let mut c = full(tint(if q.of == 0 { &p } else { &q_ }, depth_of(&m, q, l, 5), true)); c[3] = g; c })); let v = View { at: vec2(x, 570.), size: v.size * 0.3, ..v }; film(s, [x - 55., 490., 110., 140.], &[i as f32, g, 2.], &m, &v, &|q, _| q.map_or(NONE, |q| { let c = tint(if q.of == 0 { &p } else { &q_ }, depth_of(&m, q, l, 5), true); let k = super::tone::light(c) * 255.; [k, k, k, g] })); s.text(vec2(x, 665.), w, 16., see(INK, g));
            } 7.
        }
        _ => { let _ = (MOODS, greys as fn(usize) -> Vec<Rgb>); return None }
    })
}
/// What colour a thing takes on in light and shadow.
pub fn flesh(k: &str, q: &Spot, eye: Vec3, l: Vec3) -> Rgb {
    let d = q.n.dot(l); let to = (eye - q.p).normalize(); let m = q.n * 2. * q.n.dot(to) - to; let shine = m.dot(l).max(0.);
    match k {
        "skin" => { let p = ramp(named("skin"), 5); let u = (d + 0.35) / 1.35; let base = tint(&p, 5. - 4. * u.clamp(0., 1.), true); let red = (1. - ((d + 0.02) / 0.3).powi(2)).max(0.); mid(mid(base, [206, 78, 62], red * 0.45), [255, 240, 224], shine.powi(18) * 0.35) }
        "gold" => { let y = m.y; let v = if y > 0.02 { 0.6 + 0.4 * y } else { (0.12 - y * 0.55).min(0.62) }; let p = [[255, 246, 196], [240, 196, 88], [190, 126, 40], [112, 64, 34], [52, 30, 34]]; mid(tint(&p, 1. + (1. - v) * 4., true), [255, 255, 240], shine.powi(50)) }
        _ => { let p = ramp(named(k), 5); let u = (d + 0.1) / 1.1; let base = tint(&p, 5. - 4. * u.clamp(0., 1.), true); let through = (-d).max(0.) * (1. - q.n.dot(to).max(0.)).powf(0.6); mid(base, [206, 214, 70], (through * 1.5).min(0.75)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn there_and_back() { for (l, c, h) in [(0.6, 0.1, 30.0), (0.4, 0.05, 250.0), (0.8, 0.08, 95.0), (0.5, 0.0, 0.0)] { let (a, b, d) = parts(lch(l, c, h)); assert!((a - l).abs() < 0.01 && (b - c).abs() < 0.01 && (c < 0.01 || (d - h).abs() < 3.0), "{a} {b} {d}"); } }
    #[test] fn ramps_go_down_evenly() {
        for (name,color) in STUFF {
            for context in [RampLight::Neutral,RampLight::WarmCool,RampLight::CoolWarm] {
                let r = ramp_in(color,5,context);
                let values: Vec<f32> = r.iter().map(|c| parts(*c).0).collect();
                assert!(values.windows(2).all(|w| w[0] - w[1] > 0.035), "{name} {values:?}");
                assert_eq!(r[2],color);
            }
        }
        let red = named("berry");
        assert_ne!(ramp_in(red,5,RampLight::WarmCool),ramp_in(red,5,RampLight::CoolWarm));
        assert_eq!(ramp(red,1),vec![red]);
    }
    /// Each page has one clear answer, and the answer passes.
    #[test] fn pages_have_one_answer() {
        let bag = |s: &'static str| super::super::plan::bag(s.split_whitespace());
        for (k, w) in [("mix", "n=3"), ("mix", "n=4 weak=1"), ("mix", "n=3 ground=1"), ("equal", "n=5"), ("ramp", "n=2 trap=1"), ("lit", "n=4"), ("hours", "m=morning,noon,evening,night,fog"), ("hours", "m=noon,night mix=1")] { for seed in 0..12 {
            let p = super::super::drills::page(k, &bag(w), &mut Rng::new(seed)); let t = p.task.unwrap(); let mut s = super::super::tone::Sheet::new(t.mask.clone()); for i in 0..W * H { if t.want[i] > 0 { let c = t.pal[t.want[i] as usize - 1]; s.px[i] = [c[0], c[1], c[2], 255]; } }
            let (v, _) = super::super::tone::judge(&t, &s, 1.0); assert_eq!((v.level, v.good), (super::super::judge::Level::Good, v.all), "{k} {w} {seed}"); assert!(v.all >= 3);
            for px in &mut s.px { if px[3] > 0 { *px = [150, 60, 150, 255]; } } let (v, _) = super::super::tone::judge(&t, &s, 1.5); assert_ne!(v.level, super::super::judge::Level::Good, "{k} {w} {seed}");
        } }
        for q in ["q=warm", "q=dark", "q=strong hard=1.4"] { let p = super::super::drills::page("choose", &bag(q), &mut Rng::new(3)); assert_eq!(p.aims.len(), 6); assert!(p.why.is_some()); }
    }
}
