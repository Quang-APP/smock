//! Makes the pages to practise on: always new ones, never twice the same.
use super::{geo::*, judge::Aim, plan::Bag, solid::*, art};
use glam::{Mat4, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

pub const PAGE: Vec2 = vec2(1200.0, 800.0);

/// A page: single strokes to make, or one form to draw.
#[derive(Clone, Default)]
pub struct Page {
    pub aims: Vec<Aim>,
    /// Grey lines that belong to the page, such as the lane of a hatching.
    pub grey: Vec<Vec<Vec2>>,
    pub form: Option<Form>,
    /// Colour is poured in here when the shape is done.
    pub pour: Vec<Vec2>,
    /// What stands on the page already.
    pub set: super::place::Set,
    /// Pictures that lie on the page, and others that come with the result.
    pub pics: Vec<std::rc::Rc<super::tone::Pic>>, pub late: Vec<std::rc::Rc<super::tone::Pic>>, /// Lines above the paint.
    pub over: Option<std::rc::Rc<super::tone::Pic>>,
    /// Something to paint in tones or colours.
    pub task: Option<super::tone::Task>,
    /// Where the light comes from: beside this point, from this side, and whether from the front or from behind.
    pub sun: Option<(Vec2, Vec2, bool, bool)>, pub suns: Vec<(Vec2, Vec2, bool, bool)>, /// A lamp and its colour.
    pub lamp: Option<(Vec2, [u8; 3])>,
    /// Why a choice was the wrong one.
    pub why: Option<super::plan::Two>,
    /// The lines to draw are not shown on the model.
    pub hide: bool,
}
#[derive(Clone)]
pub struct Form { pub model: Model, pub view: View, /// The lines, where the model stands.
    pub parts: Vec<Part>, /// Moves them to where they are to be drawn over.
    pub to: Vec2, pub turn: bool, /// It is finished right where it stands, instead of being copied beside it.
    pub place: bool }
/// How much help there is: 0: draw over it, 1: only its ends or marks, 2: nothing.
pub fn help(b: &Bag) -> u8 { match b.text("help", "none") { "over" => 0, "dots" => 1, _ => 2 } }

fn grid(n: usize, r: &mut Rng) -> Vec<(Vec2, f32)> {
    let cols = match n { 0..=3 => n.max(1), 4 => 2, 5..=6 => 3, 7..=8 => 4, 9 => 3, _ => 4 };
    let rows = n.div_ceil(cols);
    let c = vec2(PAGE.x / cols as f32, PAGE.y / rows as f32);
    (0..n).map(|i| { let _ = &r; (vec2((i % cols) as f32 + 0.5, (i / cols) as f32 + 0.5) * c, c.min_element() * 0.5) }).collect()
}
fn dir(b: &Bag, i: usize, r: &mut Rng) -> f32 { (match b.text("dir", "all") { "flat" => 0.0, "up" => 90.0, "rise" => -35.0, "fall" => 35.0, _ => [0.0, 90.0, -40.0, 40.0, -20.0, 65.0, 20.0, -65.0][i % 8] } + r.to(-6.0, 6.0) as f32).to_radians() }

pub fn page(kind: &str, b: &Bag, r: &mut Rng) -> Page {
    if let Some(p) = super::place::page(kind, b, r).or_else(|| super::tone::page(kind, b, r)).or_else(|| super::color::page(kind, b, r)).or_else(|| super::body::page(kind, b, r)).or_else(|| super::game::page(kind, b, r)) { return p; }
    let n = b.num("n", 6.0) as usize;
    let mut p = Page::default();
    match kind {
        "tap" => { let mut last = PAGE * 0.5; for _ in 0..n { let q = loop { let q = vec2(r.to(90.0, 1110.0), r.to(90.0, 710.0)); if q.distance(last) > 240.0 { break q; } }; last = q; p.aims.push(Aim::Tap(q)); } }
        "trail" => for (c, s) in grid(n, r) { let w = (PAGE.x / (if n < 3 { 1 } else { 2 }) as f32 * 0.4).min(s * 2.2); let k = r.sign(); let f = r.to(1.0, 1.6); p.aims.push(Aim::Trail((0..=60).map(|i| { let u = i as f32 / 60.0; c + vec2((u - 0.5) * 2.0 * w * 0.9, (u * TAU * f).sin() * s * 0.5 * k) }).collect(), 16.0)); },
        "loose" | "line" => {
            let rows = b.text("dir", "all") == "flat";
            if rows { let h = 640.0 / n as f32; for i in 0..n { let l = r.to(480.0, 860.0) * if b.on("short") { 0.45 } else { 1.0 }; let x = (1200.0 - l) * 0.5 + r.to(-80.0, 80.0); let y = 80.0 + (i as f32 + 0.5) * h; let a = dir(b, i, r) * 0.4; let d = Vec2::from_angle(a) * l * 0.5; let c = vec2(x + l * 0.5, y); p.aims.push(if kind == "line" { Aim::Line(c - d, c + d) } else { Aim::Loose(c - d, c + d) }); } }
            else { for (i, (c, s)) in grid(n, r).into_iter().enumerate() { let d = Vec2::from_angle(dir(b, i, r)) * s * r.to(0.62, 0.84); p.aims.push(if kind == "line" { Aim::Line(c - d, c + d) } else { Aim::Loose(c - d, c + d) }); } }
        }
        "hatch" => { let c = PAGE * 0.5; let a = r.to(-0.9, -0.5) * if b.on("fall") { -1.0 } else { 1.0 }; let (d, e) = (Vec2::from_angle(a), Vec2::from_angle(a).perp()); let (l, g) = (r.to(110.0, 170.0), b.num("gap", 34.0)); let w = g * (n as f32 - 1.0) * 0.5; for i in 0..n { let o = c + e * (i as f32 * g - w); p.aims.push(Aim::Line(o - d * l, o + d * l)); } for s in [-1.0, 1.0] { p.grey.push(vec![c + d * l * s - e * (w + 20.0), c + d * l * s + e * (w + 20.0)]); } }
        "curve" => { let s_kind = b.text("shape", "c") == "s"; for (i, (c, s)) in grid(n, r).into_iter().enumerate() { let a = dir(b, i, r); let (d, e) = (Vec2::from_angle(a), Vec2::from_angle(a).perp() * r.sign()); let l = s * 0.86; let h = s * r.to(0.55, 0.95); let (q, z) = (c - d * l, c + d * l); let v = if s_kind { bezier(q, q + d * l * 0.7 + e * h * 1.5, z - d * l * 0.7 - e * h * 1.5, z, 48) } else { let k = r.to(0.35, 0.65); bezier(q, q + e * h + d * l * k, z + e * h - d * l * (1.0 - k) * 0.8, z, 48) }; let m = if s_kind { Vec2::ZERO } else { e * h * 0.35 }; p.aims.push(Aim::Curve(v.into_iter().map(|p| p - m).collect())); } }
        "round" => {
            let k = b.text("shape", "circle");
            for (i, (c, s)) in grid(n, r).into_iter().enumerate() {
                let a = s * r.to(0.5, 0.76);
                let e = match k { "circle" => Ell::circle(c, a), "flat" => Ell { c, a, b: a * r.to(0.3, 0.62), ang: 0.0 }, _ => Ell { c, a, b: a * r.to(0.26, 0.62), ang: [0.5, -0.6, 1.2, -1.15, 0.0, 1.57][i % 6] + r.to(-0.12, 0.12) } };
                if k == "axis" { let d = e.short_way(); p.grey.push(vec![c - d * s * 0.92, c + d * s * 0.92]); }
                if k == "lane" { let d = e.short_way(); let l = e.long_way(); for z in [-1.0, 1.0] { p.grey.push(vec![c + l * e.a * z - d * s * 0.9, c + l * e.a * z + d * s * 0.9]); } p.grey.push(vec![c - d * s * 0.9, c + d * s * 0.9]); }
                p.aims.push(Aim::Round(e, k == "lane"));
            }
        }
        "weight" => { let k = b.text("shape", "mix"); let h = 640.0 / n as f32; for i in 0..n { let l = r.to(420.0, 640.0); let c = vec2(600.0 + r.to(-60.0, 60.0), 80.0 + (i as f32 + 0.5) * h); let d = Vec2::from_angle(r.to(-0.14, 0.14)) * l * 0.5; p.aims.push(Aim::Weight(c - d, c + d, match k { "grow" => 0, "fade" => 1, "swell" => 2, "light" => 3, _ => (i % 3) as u8 })); } }
        "angle" => for (i, (c, s)) in grid(n, r).into_iter().enumerate() { let deg = [35.0, 120.0, 55.0, 150.0, 75.0, 105.0, 25.0, 135.0][i % 8] + r.to(-8.0, 8.0) as f32; let flip = r.sign(); let base = r.to(-0.25, 0.25); let l = s * 0.62; let arm = |o: Vec2, turn: f32| (o, o + Vec2::from_angle(base + turn) * l, o + Vec2::from_angle(base + turn - deg.to_radians() * flip) * l); let g = if deg > 90.0 { s * 0.05 } else { -s * 0.3 }; let up = vec2(0.0, if flip > 0.0 { s * 0.3 } else { -s * 0.3 }); let (o, x, y) = arm(c + vec2(-s * 0.98 - g, 0.0) + up, 0.0); p.grey.push(vec![x, o, y]); let (o, x, y) = arm(c + vec2(s * 0.42 - g * 0.6, 0.0) + up, 0.0); p.grey.push(vec![o, x]); p.aims.push(Aim::Angle(o, y, x)); },
        "belts" => {
            let what = b.text("on", "ball");
            if what == "ball" { for (c, s) in grid(n, r) { let rad = s * 0.72; let t = r.to(-1.3, 1.3); p.grey.push(Ell::circle(c, rad).all()); p.aims.push(Aim::Round(Ell { c, a: rad, b: rad * r.to(0.2, 0.6), ang: t }, false)); } }
            else { for (c, s) in grid(n, r) { let (spine, rad) = tube(c, s, r); let (l, rr) = sides(&spine, &rad); let mut o = l; o.extend(cap(&spine, &rad, false)); o.extend(rr.into_iter().rev()); o.extend(cap(&spine, &rad, true)); let first = o[0]; o.push(first); p.grey.push(o); let v: Vec<Vec2> = spine.iter().map(|s| s.truncate()).collect(); p.grey.push(v.clone()); let m = b.num("rings", 4.0) as usize; for j in 0..m { let k = ((j as f32 + 0.7) / (m as f32 + 0.4) * (v.len() - 1) as f32) as usize; let t = (spine[(k + 1).min(v.len() - 1)] - spine[k.max(1) - 1]).normalize(); p.aims.push(Aim::Round(Ell { c: v[k], a: rad[k], b: rad[k] * t.z.abs().max(0.16), ang: t.truncate().to_angle() + PI * 0.5 }, true)); } } }
        }
        "flat" => { let name = pick(b, art::FLAT, r); let v = art::flat(name); let (lo, hi) = bounds(v.iter().flatten().copied()); let k = 420.0 / (hi - lo).max_element(); let parts = v.iter().map(|l| { let q: Vec<Vec2> = l.iter().map(|p| (*p - (lo + hi) * 0.5) * k + vec2(300.0, 400.0)).collect(); Part { line: if q.len() == 2 { Line::Seg(q[0], q[1]) } else { Line::Path(q) }, need: Need::Must, family: 0, of: 0 } }).collect(); p.form = Some(Form { model: Model::default(), view: View { cam: Cam::default(), at: vec2(300.0, 400.0), size: 200.0 }, parts, to: vec2(600.0, 0.0), turn: false, place: false }); }
        "close" => { let sides = [3, 4, 5, 6][r.below(4)]; let turn = r.to(0.0, 6.0); let v: Vec<Vec2> = (0..sides).map(|i| { let t = turn + (i as f32 + r.to(-0.18, 0.18)) / sides as f32 * TAU; PAGE * 0.5 + Vec2::from_angle(t) * r.to(190.0, 300.0) }).collect(); for i in 0..sides { p.aims.push(Aim::Line(v[i], v[(i + 1) % sides])); } p.pour.push(v.iter().copied().sum::<Vec2>() / sides as f32); }
        _ => p.form = Some(form(b, r)),
    }
    p
}
fn pick(b: &Bag, all: &[&'static str], r: &mut Rng) -> &'static str { match b.get("shape") { Some(s) => { let v: Vec<&str> = s.split(',').collect(); v[r.below(v.len())] } None => all[r.below(all.len())] } }

/// A bent tube: its middle line in space (seen straight on) and its radius along it.
pub fn tube(c: Vec2, s: f32, r: &mut Rng) -> (Vec<Vec3>, Vec<f32>) {
    let (a, bend, lean) = (r.to(-0.7, 0.7) + if r.unit() < 0.3 { 1.57 } else { 0.0 }, r.to(0.25, 0.75) * r.sign(), r.to(0.35, 0.8) * r.sign());
    let l = s * 0.66;
    let p = |t: f32| { let u = t * 2.0 - 1.0; let q = Vec2::from_angle(a).rotate(vec2(u * l, (1.0 - u * u) * bend * l * 0.6)); (c + q - Vec2::from_angle(a).rotate(vec2(0.0, bend * l * 0.35))).extend(u * u * lean * l * 0.5 + u * lean * l * 0.55) };
    let (r0, r1) = (s * r.to(0.2, 0.28), s * r.to(0.2, 0.28));
    ((0..=60).map(|i| p(i as f32 / 60.0)).collect(), (0..=60).map(|i| { let u = i as f32 / 60.0; r0 + (r1 - r0) * u }).collect())
}
pub fn sides(v: &[Vec3], r: &[f32]) -> (Vec<Vec2>, Vec<Vec2>) { let n = v.len(); (0..n).map(|i| { let d = (v[(i + 1).min(n - 1)] - v[i.max(1) - 1]).truncate().normalize_or_zero().perp() * r[i]; (v[i].truncate() + d, v[i].truncate() - d) }).unzip() }
pub fn cap(v: &[Vec3], r: &[f32], first: bool) -> Vec<Vec2> { let n = v.len(); let (c, d, k) = if first { (v[0], (v[0] - v[1]).truncate(), r[0]) } else { (v[n - 1], (v[n - 1] - v[n - 2]).truncate(), r[n - 1]) }; let a = d.to_angle(); (0..=14).map(|i| c.truncate() + Vec2::from_angle(a + PI * 0.5 - i as f32 / 14.0 * PI) * k).collect() }

/// The models by name.
pub fn model(name: &str, r: &mut Rng) -> Model {
    if let Some(m) = super::body::model(name) { return m; }
    let up = |y: f32| Mat4::from_translation(vec3(0.0, y, 0.0));
    let at = |x: f32, y: f32, z: f32| Mat4::from_translation(vec3(x, y, z));
    let lay = Mat4::from_rotation_z(PI * 0.5);
    const WOOD: [f32; 3] = [0.74, 0.55, 0.38]; const IRON: [f32; 3] = [0.62, 0.65, 0.70]; const RED: [f32; 3] = [0.80, 0.42, 0.36]; const BLUE: [f32; 3] = [0.45, 0.62, 0.74];
    match name {
        "cube" => Model::one(Shape::Box(Vec3::splat(0.82))),
        "box" => Model::one(Shape::Box(vec3(1.0, 0.7, 0.75))),
        "long" => Model::one(Shape::Box(vec3(1.35, r.to(0.32, 0.5), r.to(0.5, 0.75)))),
        "tall" => Model::one(Shape::Box(vec3(r.to(0.45, 0.6), 1.2, r.to(0.45, 0.6)))),
        "slab" => Model::one(Shape::Box(vec3(1.2, 0.2, 0.85))),
        "drum" => Model::one(Shape::Drum(0.72, 0.72, 0.95)),
        "coin" => Model::one(Shape::Drum(1.1, 1.1, 0.24)),
        "pipe" => Model::one(Shape::Drum(0.42, 0.42, 1.25)),
        "cone" => Model::one(Shape::Drum(0.95, 0.0, 1.0)),
        "bucket" => Model::one(Shape::Drum(0.62, 0.92, 0.85)),
        "cup" => Model::one(Shape::Drum(0.5, 0.75, 0.95)),
        "ball" => Model::one(Shape::Ball(1.1)).mark(belt(1.1, Vec3::Y, 0.0), true),
        "ball2" => Model::one(Shape::Ball(1.1)).mark(belt(1.1, Vec3::Y, 0.0), true).mark(belt(1.1, Vec3::X, 0.0), true),
        "slime" => { let f = |u: f32, v: f32| vec3(u.sin() * v.cos(), v.sin(), u.cos() * v.cos()) * 1.1; let eye = |x: f32| { (0..=30).map(|i| { let t = i as f32 / 30.0 * TAU; f(x + 0.11 * t.cos(), 0.16 + 0.19 * t.sin()) }).collect::<Vec<_>>() }; Model::one(Shape::Ball(1.1)).tone([0.52, 0.74, 0.52]).mark(belt(1.1, Vec3::Y, 0.0), true).mark(belt(1.1, Vec3::X, 0.0), true).mark(eye(-0.36), true).mark(eye(0.36), true).mark((0..=20).map(|i| { let u = i as f32 / 10.0 - 1.0; f(u * 0.3, -0.24 - 0.13 * (1.0 - u * u)) }).collect(), false) }
        "steps" => Model::one(Shape::Box(vec3(1.0, 0.35, 0.8))).turned(up(-0.35)).with(Shape::Box(vec3(0.5, 0.35, 0.8)), at(-0.5, 0.35, 0.0)),
        "stack" => Model::one(Shape::Box(vec3(0.85, 0.42, 0.85))).turned(up(-0.55)).with(Shape::Drum(0.5, 0.5, 0.5), up(0.37)),
        "hammer" => Model::one(Shape::Drum(0.17, 0.17, 0.95)).tone(WOOD).turned(up(-0.45)).with(Shape::Box(vec3(0.78, 0.33, 0.33)), up(0.8)).tone(IRON),
        "house" => Model::one(Shape::Box(vec3(0.95, 0.55, 0.75))).turned(up(-0.4)).with(Shape::Box(vec3(0.14, 0.32, 0.14)), at(0.5, 0.45, 0.2)).tone(RED),
        "robot" => Model::one(Shape::Box(vec3(0.62, 0.6, 0.42))).tone(BLUE).turned(up(-0.35)).with(Shape::Box(vec3(0.42, 0.32, 0.36)), up(0.65)).tone(BLUE).with(Shape::Drum(0.14, 0.14, 0.42), at(-0.8, -0.3, 0.0)).tone(IRON).with(Shape::Drum(0.14, 0.14, 0.42), at(0.8, -0.3, 0.0)).tone(IRON),
        "barrel" => Model::one(Shape::Drum(0.62, 0.8, 0.5)).tone(WOOD).turned(up(-0.5)).with(Shape::Drum(0.8, 0.62, 0.5), up(0.5)).tone(WOOD),
        "potion" => Model::one(Shape::Ball(0.82)).tone(BLUE).turned(up(-0.42)).with(Shape::Drum(0.28, 0.28, 0.42), up(0.62)).tone([0.72, 0.80, 0.84]).with(Shape::Drum(0.38, 0.38, 0.1), up(1.06)).tone(WOOD),
        "chest" => Model::one(Shape::Box(vec3(1.05, 0.46, 0.66))).tone(WOOD).turned(up(-0.42)).with(Shape::Box(vec3(1.12, 0.24, 0.73)), up(0.28)).tone([0.66, 0.46, 0.32]).with(Shape::Box(vec3(0.17, 0.2, 0.06)), at(0.0, 0.0, 0.78)).tone([0.86, 0.70, 0.36]),
        "lamp" => Model::one(Shape::Drum(0.36, 0.36, 0.8)).tone(IRON).turned(lay * up(0.35)).with(Shape::Drum(0.36, 0.66, 0.32), at(0.77, 0.0, 0.0) * Mat4::from_rotation_z(-PI * 0.5)).tone(RED),
        "mushroom" => Model::one(Shape::Drum(0.36, 0.28, 0.6)).turned(up(-0.55)).with(Shape::Drum(1.0, 0.34, 0.42), up(0.42)).tone(RED),
        "gable" => Model::one(Shape::Prism(outline(&[(-0.8, -0.8), (0.8, -0.8), (0.8, 0.15), (0.0, 0.85), (-0.8, 0.15)]), 1.0)),
        "stairs" => Model::one(Shape::Prism(outline(&[(1.0, -0.8), (1.0, 0.72), (0.5, 0.72), (0.5, 0.34), (0.0, 0.34), (0.0, -0.04), (-0.5, -0.04), (-0.5, -0.42), (-1.0, -0.42), (-1.0, -0.8)]), 0.62)).turned(Mat4::from_rotation_y(PI * 0.5)),
        "ramp" => Model::one(Shape::Prism(outline(&[(-1.1, -0.5), (1.1, -0.5), (1.1, 0.45)]), 0.6)).turned(Mat4::from_rotation_y(PI * 0.5)),
        "sofa" => Model::one(Shape::Prism(outline(&[(-0.6, -0.5), (0.6, -0.5), (0.6, 0.62), (0.3, 0.62), (0.3, 0.0), (-0.6, 0.0)]), 1.1)).tone(BLUE).turned(Mat4::from_rotation_y(PI * 0.5)),
        "car" => { let w = lay_wheel(); Model::one(Shape::Prism(outline(&[(-1.3, -0.3), (1.3, -0.3), (1.3, 0.06), (0.72, 0.1), (0.42, 0.5), (-0.62, 0.5), (-1.0, 0.1), (-1.3, 0.06)]), 0.58)).tone(RED).with(Shape::Drum(0.27, 0.27, 0.1), at(-0.8, -0.32, 0.56) * w).tone([0.42, 0.42, 0.46]).with(Shape::Drum(0.27, 0.27, 0.1), at(0.8, -0.32, 0.56) * w).tone([0.42, 0.42, 0.46]).with(Shape::Drum(0.27, 0.27, 0.1), at(-0.8, -0.32, -0.56) * w).tone([0.42, 0.42, 0.46]).with(Shape::Drum(0.27, 0.27, 0.1), at(0.8, -0.32, -0.56) * w).tone([0.42, 0.42, 0.46]) }
        "cart" => { let w = lay_wheel(); Model::one(Shape::Box(vec3(0.95, 0.3, 0.55))).tone(WOOD).with(Shape::Drum(0.46, 0.46, 0.07), at(0.0, -0.32, 0.66) * w).tone(IRON).with(Shape::Drum(0.46, 0.46, 0.07), at(0.0, -0.32, -0.66) * w).tone(IRON) }
        "notch" => Model::one(Shape::Box(vec3(1.0, 0.3, 0.8))).turned(up(-0.4)).with(Shape::Box(vec3(0.3, 0.4, 0.8)), at(-0.7, 0.3, 0.0)).with(Shape::Box(vec3(0.3, 0.4, 0.8)), at(0.7, 0.3, 0.0)),
        _ => Model::one(Shape::Box(vec3(1.0, 0.7, 0.75))),
    }
}
fn outline(p: &[(f32, f32)]) -> std::sync::Arc<Vec<Vec2>> { let mut v: Vec<Vec2> = p.iter().map(|p| vec2(p.0, p.1)).collect(); let a: f32 = (0..v.len()).map(|i| v[i].perp_dot(v[(i + 1) % v.len()])).sum(); if a < 0.0 { v.reverse(); } std::sync::Arc::new(v) }
fn lay_wheel() -> Mat4 { Mat4::from_rotation_x(PI * 0.5) }
/// A view from which the form can be read: never straight at a face.
pub fn pose(b: &Bag, r: &mut Rng) -> (Cam, Mat4) {
    let yaw = (r.below(4) as f32) * PI * 0.5 * b.on("around") as u8 as f32 + r.to(0.42, 1.12) * r.sign();
    let cam = Cam { yaw, pitch: match b.text("pose", "stand") { "low" => r.to(-0.5, -0.3), "high" => r.to(0.7, 0.95), _ => r.to(0.34, 0.62) }, ..Cam::default() };
    // Seen as games show it: no matter how far away, everything keeps its size.
    let cam = if b.on("game") { Cam { yaw: PI * 0.25 * r.sign(), pitch: 0.6155, dist: 80.0, ..cam } } else { Cam { dist: b.num("dist", cam.dist), ..cam } };
    let m = match b.text("pose", "stand") { "lie" => Mat4::from_rotation_y(r.to(-0.5, 0.5)) * Mat4::from_rotation_z(PI * 0.5), "any" => Mat4::from_rotation_z(r.to(0.35, 0.95) * r.sign()) * Mat4::from_rotation_x(r.to(-0.4, 0.4)), _ => Mat4::IDENTITY };
    (cam, m)
}
fn form(b: &Bag, r: &mut Rng) -> Form {
    // Seen right along its middle a cone is only a circle: not worth a page.
    for _ in 0..30 { let f = form_once(b, r); if f.parts.iter().filter(|p| p.need == Need::Must).count() > 1 || f.model.solids.iter().all(|s| matches!(s.shape, Shape::Ball(_))) { return f; } }
    form_once(b, r)
}
fn form_once(b: &Bag, r: &mut Rng) -> Form {
    let name = pick(b, &["box"], r);
    let (cam, turn) = pose(b, r);
    let cam = if matches!(name, "slime" | "ball2") { Cam { yaw: r.to(0.18, 0.72) * r.sign(), pitch: if b.text("pose", "stand") == "high" { r.to(0.4, 0.62) } else { r.to(0.12, 0.42) * r.sign() }, ..cam } } else { cam };
    let model = model(name, r).turned(turn);
    let view = fit(&model, cam, vec2(300.0, 400.0), 230.0);
    let parts = parts(&model, &view);
    Form { model, view, parts, to: vec2(600.0, 0.0), turn: b.on("turn"), place: false }
}
/// Makes it as large as its place allows.
pub fn fit(m: &Model, cam: Cam, at: Vec2, half: f32) -> View {
    let v = View { cam, at: Vec2::ZERO, size: 200.0 };
    let (lo, hi) = bounds(m.parts(&v).iter().flat_map(|p| p.line.points()));
    let k = half * 2.0 / (hi - lo).max_element().max(1.0);
    View { cam, size: 200.0 * k, at: at - (lo + hi) * 0.5 * k }
}
/// Its lines, with the middle line of round forms to draw along.
pub fn parts(m: &Model, v: &View) -> Vec<Part> {
    let mut p = m.parts(v);
    if m.solids.len() > 1 { let mut i = 0; while i < p.len() { let q = even(&p[i].line.points(), 12); let l = long(&q); let twin = p[i].need == Need::Must && (0..p.len()).any(|j| j != i && p[j].need == Need::Must && { let w = p[j].line.points(); (long(&w) > l || long(&w) == l && j < i) && q.iter().all(|z| nearest(&w, *z).0.distance(*z) < 2.5) }); if l < 5.0 || twin { p.remove(i); } else { i += 1; } } }
    for (i, s) in m.solids.iter().enumerate() { if let Shape::Drum(_, _, h) = s.shape { let q = |y: f32| v.on(s.put.transform_point3(vec3(0.0, y, 0.0))); p.push(Part { line: Line::Seg(q(-h * 1.25), q(h * 1.25)), need: Need::Extra, family: 0, of: i as u16 }); } }
    p
}
/// The order in which a teacher would draw the lines: the middle line, rims, then what joins them; for a box the nearest corner first.
pub fn order(f: &Form) -> Vec<usize> {
    if f.place || f.parts.iter().all(|p| p.of == super::body::BONE) { return (0..f.parts.len()).collect(); }
    let mut o: Vec<usize> = (0..f.parts.len()).filter(|i| f.parts[*i].need != Need::Behind && long(&f.parts[*i].line.points()) > 4.0).collect();
    let near = |i: usize| -> f32 { let p = &f.parts[i]; let k = match (&p.line, p.need) { (_, Need::Extra) => 0.0, (Line::Round(..), _) => 1.0, (Line::Seg(..), _) if p.family == 2 => 0.5, _ => 2.0 }; let low = p.line.points().iter().map(|p| p.y).fold(f32::MIN, f32::max); (if p.of == u16::MAX { 99.0 } else { p.of as f32 }) * 10.0 + k - low * 1e-3 };
    o.sort_by(|a, b| near(*a).total_cmp(&near(*b)));
    let b: Vec<usize> = (0..f.parts.len()).filter(|i| f.parts[*i].need == Need::Behind && long(&f.parts[*i].line.points()) > 14.0).collect();
    if f.model.solids.len() == 1 { o.extend(b); }
    o
}
