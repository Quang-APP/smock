//! People: a jointed figure made of simple forms, poses for it, heads, faces and hands.
use super::{color::ramp, drills::{self, Form, Page}, geo::*, ink::*, judge::Aim, light::{self, NONE, full}, place::Flat, plan::{Bag, Two}, say2, scenes::{Stage, go}, solid::*, tone::{Pic, Rgb, Spot, depth_of, tint}};
use egui::Color32;
use glam::{Mat3, Mat4, Vec2, Vec3, vec2, vec3};
use std::{f32::consts::{PI, TAU}, rc::Rc};

/// Joints as turns in degrees. Sides: 0 stands on the left of the page when the figure looks at us, 1 on the right.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose { /// Turned round, bent forward, tipped to a side.
    pub hips: [f32; 3], /// The chest, against the hips.
    pub chest: [f32; 3], pub head: [f32; 3], /// Forward, outward, twist, elbow.
    pub arms: [[f32; 4]; 2], /// Forward, outward, twist, knee, foot.
    pub legs: [[f32; 5]; 2], /// Off the ground, in heads.
    pub up: f32 }
const STAND: Pose = Pose { hips: [0.; 3], chest: [0.; 3], head: [0.; 3], arms: [[4., 8., 0., 10.]; 2], legs: [[0., 5., 10., 0., 0.]; 2], up: 0. };
/// Known by name, so that lessons can ask for them.
pub const POSES: [(&str, Pose); 16] = [
    ("stand", STAND),
    ("contra", Pose { hips: [8., 0., -9.], chest: [-6., -2., 17.], head: [10., 0., -8.], arms: [[-8., 34., 40., 78.], [6., 10., 0., 14.]], legs: [[-3., 3., 4., 0., 0.], [16., 13., 24., 24., -6.]], up: 0. }),
    ("walk", Pose { hips: [10., 4., 3.], chest: [-20., 2., -4.], head: [8., 0., 0.], arms: [[30., 7., 0., 26.], [-30., 8., 0., 12.]], legs: [[-24., 2., 4., 16., 26.], [27., 2., 4., 6., -14.]], up: 0. }),
    ("run", Pose { hips: [14., 20., 4.], chest: [-30., 8., -5.], head: [12., -14., 0.], arms: [[62., 10., 0., 92.], [-56., 14., 0., 82.]], legs: [[-38., 3., 0., 62., 34.], [74., 3., 0., 84., 0.]], up: 0.35 }),
    ("jump", Pose { hips: [0., 6., 0.], chest: [0., -16., 0.], head: [0., -14., 0.], arms: [[158., 22., 0., 16.], [150., 30., 0., 20.]], legs: [[-14., 8., 0., 58., 40.], [30., 10., 0., 88., 30.]], up: 1.1 }),
    ("throw", Pose { hips: [28., 4., 8.], chest: [30., -12., 14.], head: [-46., 0., -10.], arms: [[-20., 88., -60., 92.], [70., 30., 0., 12.]], legs: [[-26., 16., 30., 22., 14.], [36., 10., 0., 14., -8.]], up: 0. }),
    ("reach", Pose { hips: [0., 0., -7.], chest: [6., -10., -14.], head: [0., -24., -6.], arms: [[168., 10., 0., 6.], [-6., 18., 0., 24.]], legs: [[0., 3., 6., 0., 22.], [-14., 8., 20., 22., 34.]], up: 0. }),
    ("sneak", Pose { hips: [20., 34., 0.], chest: [-10., 26., 0.], head: [-10., -40., 0.], arms: [[64., 12., 0., 96.], [38., 16., 0., 104.]], legs: [[62., 8., 8., 88., 0.], [18., 6., 8., 66., 24.]], up: 0. }),
    ("hero", Pose { hips: [0., -3., 0.], chest: [0., -8., 0.], head: [18., -4., 0.], arms: [[-14., 38., 62., 96.], [-14., 38., 62., 96.]], legs: [[-2., 15., 26., 0., 0.], [2., 15., 26., 0., 0.]], up: 0. }),
    ("think", Pose { hips: [-14., 2., 7.], chest: [8., 14., -12.], head: [-6., 20., 8.], arms: [[44., -2., -34., 132.], [36., 6., -62., 88.]], legs: [[10., 8., 20., 18., -4.], [-2., 3., 6., 0., 0.]], up: 0. }),
    ("bow", Pose { hips: [24., 52., 0.], chest: [0., 26., 0.], head: [0., 10., 0.], arms: [[-34., 24., 0., 26.], [52., 6., -40., 74.]], legs: [[50., 4., 4., 12., 0.], [66., 5., 6., 26., 0.]], up: 0. }),
    ("kick", Pose { hips: [34., -20., -8.], chest: [-24., 14., 10.], head: [-10., 8., 0.], arms: [[-34., 40., 0., 34.], [58., 34., 0., 46.]], legs: [[-18., 5., 14., 12., 8.], [94., 10., 0., 8., 34.]], up: 0. }),
    ("cheer", Pose { hips: [0., -4., 5.], chest: [0., -12., -9.], head: [0., -16., 4.], arms: [[166., 34., 0., 22.], [160., 38., 0., 30.]], legs: [[-4., 8., 14., 0., 0.], [22., 14., 20., 52., 24.]], up: 0. }),
    ("carry", Pose { hips: [18., -8., 0.], chest: [0., -8., 0.], head: [0., 6., 0.], arms: [[42., 6., -14., 76.], [42., 6., -14., 76.]], legs: [[18., 8., 12., 34., 6.], [-10., 6., 12., 22., 20.]], up: 0. }),
    ("push", Pose { hips: [30., 34., 0.], chest: [-4., 10., 0.], head: [0., -26., 0.], arms: [[92., 6., 0., 24.], [84., 8., 0., 34.]], legs: [[-20., 5., 6., 14., 34.], [54., 6., 6., 58., 0.]], up: 0. }),
    ("point", Pose { hips: [-10., 0., 6.], chest: [-18., -2., -10.], head: [30., 0., 4.], arms: [[-4., 26., 50., 86.], [74., 52., 0., 6.]], legs: [[14., 12., 22., 20., -4.], [-2., 4., 8., 0., 0.]], up: 0. }),
];
pub fn named(n: &str) -> Pose { POSES.iter().find(|p| p.0 == n).unwrap_or_else(|| panic!("no pose {n}")).1 }
impl Pose {
    pub fn mirror(mut self) -> Self { self.arms.swap(0, 1); self.legs.swap(0, 1); for v in [&mut self.hips, &mut self.chest, &mut self.head] { v[0] = -v[0]; v[2] = -v[2]; } self }
    pub fn mix(&self, o: &Self, u: f32) -> Self { let f = |a: f32, b: f32| a + (b - a) * u; let mut p = *self; for i in 0..3 { p.hips[i] = f(p.hips[i], o.hips[i]); p.chest[i] = f(p.chest[i], o.chest[i]); p.head[i] = f(p.head[i], o.head[i]); } for s in 0..2 { for i in 0..4 { p.arms[s][i] = f(p.arms[s][i], o.arms[s][i]); } for i in 0..5 { p.legs[s][i] = f(p.legs[s][i], o.legs[s][i]); } } p.up = f(p.up, o.up); p }
    /// Never quite the same twice.
    pub fn loosen(mut self, r: &mut Rng, by: f32) -> Self { for v in [&mut self.hips, &mut self.chest, &mut self.head] { for x in v.iter_mut() { *x += r.to(-by, by); } } for s in 0..2 { for x in self.arms[s].iter_mut() { *x += r.to(-by, by) * 1.6; } for x in self.legs[s].iter_mut().take(4) { *x += r.to(-by, by); } self.arms[s][3] = self.arms[s][3].max(2.); self.legs[s][3] = self.legs[s][3].max(0.); } self }
}
/// How long and how wide, for somebody so many heads tall. All in heads.
#[derive(Clone, Copy)]
pub struct Build { pub heads: f32, neck: f32, torso: f32, thigh: f32, shin: f32, foot: f32, arm: [f32; 3], wide: f32, hip: f32, thick: f32, chest: Vec3, pelvis: Vec3 }
pub fn build(heads: f32) -> Build { let u = ((heads - 3.0) / 4.5).clamp(-0.4, 1.0); let f = |a: f32, b: f32| a + (b - a) * u; let r = heads - 1.0; Build { heads, neck: f(0.03, 0.043) * r, torso: f(0.43, 0.362) * r, thigh: f(0.235, 0.285) * r, shin: f(0.215, 0.262) * r, foot: f(0.09, 0.048) * r, arm: [f(0.235, 0.208) * r, f(0.2, 0.177) * r, f(0.14, 0.098) * r], wide: f(0.4, 0.86), hip: f(0.22, 0.4), thick: f(0.68, 1.0), chest: vec3(f(0.43, 0.7), f(0.42, 0.78), f(0.34, 0.45)), pelvis: vec3(f(0.38, 0.55), f(0.27, 0.44), f(0.32, 0.4)) } }
/// Where everything is, in heads, standing on the ground at 0.
#[derive(Clone, Copy)]
pub struct Joints { pub hips: Vec3, pub chest: Vec3, pub neck: Vec3, pub head: Vec3, pub crown: Vec3, pub s: [Vec3; 2], pub e: [Vec3; 2], pub w: [Vec3; 2], pub h: [Vec3; 2], pub k: [Vec3; 2], pub a: [Vec3; 2], pub t: [Vec3; 2], rh: Mat3, rc: Mat3, rk: Mat3, hand: [Vec3; 2] }
fn turn(yaw: f32, bend: f32, tip: f32) -> Mat3 { Mat3::from_rotation_y(yaw.to_radians()) * Mat3::from_rotation_z(tip.to_radians()) * Mat3::from_rotation_x(bend.to_radians()) }
pub fn joints(p: &Pose, b: &Build) -> Joints {
    let rh = turn(p.hips[0], p.hips[1], p.hips[2]); let rc = rh * turn(p.chest[0], p.chest[1], p.chest[2]); let rk = rc * turn(p.head[0], p.head[1], p.head[2]);
    let hips = Vec3::ZERO; let waist = hips + rh * Vec3::Y * b.torso * 0.34; let chest = waist + rc * Vec3::Y * b.torso * 0.36; let neck = waist + rc * Vec3::Y * b.torso * 0.66; let head = neck + (rc * Vec3::Y * 0.4 + rk * Vec3::Y * 0.6) * b.neck + rk * vec3(0., 0.5, 0.05); let crown = head + rk * Vec3::Y * 0.5;
    let mut j = Joints { hips, chest, neck, head, crown, s: [Vec3::ZERO; 2], e: [Vec3::ZERO; 2], w: [Vec3::ZERO; 2], h: [Vec3::ZERO; 2], k: [Vec3::ZERO; 2], a: [Vec3::ZERO; 2], t: [Vec3::ZERO; 2], rh, rc, rk, hand: [Vec3::ZERO; 2] };
    for i in 0..2 { let z = if i == 0 { -1.0 } else { 1.0 };
        let limb = |f: f32, o: f32, t: f32| Mat3::from_rotation_z((o * z).to_radians()) * Mat3::from_rotation_x(-f.to_radians()) * Mat3::from_rotation_y((t * z).to_radians());
        let [f, o, t, e] = p.arms[i]; let r = rc * limb(f, o * ((112. - f) / 16.).clamp(-1., 1.), t); j.s[i] = neck + rc * vec3(b.wide * z, -b.neck * 0.5 - 0.1 * b.thick + (o - 60.).max(0.) * 0.0022 + (f - 90.).max(0.) * 0.0018, 0.); j.e[i] = j.s[i] - r * Vec3::Y * b.arm[0]; let r2 = r * Mat3::from_rotation_x(-e.to_radians()); j.w[i] = j.e[i] - r2 * Vec3::Y * b.arm[1]; j.hand[i] = j.w[i] - r2 * Mat3::from_rotation_x(-0.12) * Vec3::Y * b.arm[2];
        let [f, o, t, e, a] = p.legs[i]; let r = rh * Mat3::from_rotation_x(-p.hips[1].to_radians()) * limb(f - p.hips[1] * 0.0, o, t); let r = Mat3::from_rotation_y(0.) * r; j.h[i] = hips + rh * vec3(b.hip * z, -0.06, 0.); j.k[i] = j.h[i] - r * Vec3::Y * b.thigh; let r2 = r * Mat3::from_rotation_x(e.to_radians()); j.a[i] = j.k[i] - r2 * Vec3::Y * b.shin;
        // Feet lie flat unless told to stretch.
        let ahead = { let v = r * Vec3::Z; vec3(v.x, 0., v.z).normalize_or(Vec3::Z) }; let c = a.to_radians(); j.t[i] = j.a[i] + (ahead * c.cos() - Vec3::Y * c.sin()) * (0.62 * b.thick + 0.18) - Vec3::Y * b.foot * 0.55; }
    let low = (0..2).map(|i| (j.a[i].y - b.foot * 0.85).min(j.t[i].y - b.foot * 0.35)).fold(f32::MAX, f32::min); let mid = if p.up > 0. { 0. } else { (j.a[0].x + j.a[1].x) * 0.25 }; j.moved(vec3(-mid, p.up - low, 0.))
}
impl Joints {
    fn moved(mut self, d: Vec3) -> Self { for v in [&mut self.hips, &mut self.chest, &mut self.neck, &mut self.head, &mut self.crown] { *v += d; } for i in 0..2 { for v in [&mut self.s[i], &mut self.e[i], &mut self.w[i], &mut self.h[i], &mut self.k[i], &mut self.a[i], &mut self.t[i], &mut self.hand[i]] { *v += d; } } self }
    /// Tips over as a whole, around the middle of the feet.
    pub fn tipped(&self, by: f32) -> Self { let c = (self.a[0] + self.a[1]) * 0.5; let c = vec3(c.x, 0., c.z); let r = Mat3::from_rotation_z(by); let mut j = *self; let f = |v: &mut Vec3| *v = c + r * (*v - c); for v in [&mut j.hips, &mut j.chest, &mut j.neck, &mut j.head, &mut j.crown] { f(v); } for i in 0..2 { for v in [&mut j.s[i], &mut j.e[i], &mut j.w[i], &mut j.h[i], &mut j.k[i], &mut j.a[i], &mut j.t[i], &mut j.hand[i]] { f(v); } } j.rh = r * j.rh; j.rc = r * j.rc; j.rk = r * j.rk; let low = j.a.iter().chain(&j.t).map(|p| p.y).fold(f32::MAX, f32::min); let was = self.a.iter().chain(&self.t).map(|p| p.y).fold(f32::MAX, f32::min); j.moved(Vec3::Y * (was - low)) }
    /// Where the weight is. The parts of a body weigh about this much of the whole.
    pub fn weight(&self) -> Vec3 { let mut m = self.head * 0.08 + self.chest * 0.3 + (self.hips + self.chest) * 0.5 * 0.2; for i in 0..2 { m += (self.s[i] + self.e[i]) * 0.5 * 0.028 + (self.e[i] + self.w[i]) * 0.5 * 0.022 + (self.h[i] + self.k[i]) * 0.5 * 0.1 + (self.k[i] + self.a[i]) * 0.5 * 0.046 + self.t[i] * 0.014; } m }
    /// From the head through the trunk into the leg that carries most.
    pub fn action(&self) -> Vec<Vec3> { let c = self.weight(); let mean = (self.a[0] + self.a[1]) * 0.5; if (self.a[0].y - self.a[1].y).abs() < 0.12 && vec2(mean.x - c.x, mean.z - c.z).length() < 0.12 { return vec![self.crown, self.neck, self.chest, self.hips, (self.k[0] + self.k[1]) * 0.5, mean]; } let i = if (self.a[0].y - self.a[1].y).abs() > 0.35 { if self.a[0].y < self.a[1].y { 0 } else { 1 } } else if vec2(self.a[0].x - c.x, self.a[0].z - c.z).length() < vec2(self.a[1].x - c.x, self.a[1].z - c.z).length() { 0 } else { 1 }; vec![self.crown, self.neck, self.chest, self.hips.lerp(self.h[i], 0.4), self.k[i], self.a[i]] }
    /// All of it as solid forms, `k` heads high.
    pub fn model(&self, b: &Build) -> Model {
        let k = 2.6 / b.heads.max(3.4); let o = vec3(0., b.heads * 0.5, 0.); let w = |p: Vec3| (p - o) * k; let mut m = Model::default(); let put = |c: Vec3, r: Mat3, s: Vec3| Mat4::from_translation(w(c)) * Mat4::from_mat3(r) * Mat4::from_scale(s * k);
        m = m.with(Shape::Ball(1.), put(self.head, self.rk, vec3(0.37, 0.5, 0.43))); m = m.with(Shape::Ball(1.), put(self.head + self.rk * vec3(0., -0.07, 0.42), self.rk, vec3(0.055, 0.1, 0.09)));
        let limb = |m: Model, a: Vec3, z: Vec3, r0: f32, r1: f32| { let d = w(z) - w(a); let l = d.length(); if l < 1e-4 { return m; } let y = d / l; let x = y.any_orthonormal_vector(); let r = Mat3::from_cols(x, y, x.cross(y)); m.with(Shape::Drum(r0 * k, r1 * k, l * 0.5), Mat4::from_translation((w(a) + w(z)) * 0.5) * Mat4::from_mat3(r)).with(Shape::Ball(r1 * k), Mat4::from_translation(w(z))) };
        let t = b.thick; m = limb(m, self.neck - self.rc * Vec3::Y * 0.1, self.head - self.rk * Vec3::Y * 0.3, 0.19 * t, 0.17 * t);
        m = m.with(Shape::Ball(1.), put(self.chest + self.rc * vec3(0., b.chest.y * 0.1, 0.), self.rc, b.chest)); m = m.with(Shape::Ball(1.), put((self.chest + self.hips) * 0.5 - self.rh * Vec3::Y * 0.04, self.rh, vec3(b.pelvis.x * 0.84, b.torso * 0.27, b.pelvis.z * 0.9))); m = m.with(Shape::Ball(1.), put(self.hips + self.rh * vec3(0., b.pelvis.y * 0.12, 0.), self.rh, b.pelvis));
        for i in 0..2 { m = m.with(Shape::Ball(0.2 * t * k), Mat4::from_translation(w(self.s[i]))); m = limb(m, self.s[i], self.e[i], 0.17 * t, 0.125 * t); m = limb(m, self.e[i], self.w[i], 0.14 * t, 0.09 * t); let d = (self.hand[i] - self.w[i]).normalize(); let x = d.any_orthonormal_vector(); m = m.with(Shape::Ball(1.), put(self.w[i].lerp(self.hand[i], 0.52), Mat3::from_cols(x, d, x.cross(d)), vec3(0.14 * t, b.arm[2] * 0.56, 0.1 * t)));
            m = limb(m, self.h[i], self.k[i], 0.29 * t, 0.185 * t); m = limb(m, self.k[i], self.a[i], 0.2 * t, 0.115 * t); let f = (self.t[i] - self.a[i]).normalize_or(Vec3::Z); let heel = self.a[i] - Vec3::Y * b.foot * 0.3 - f * 0.1; let mid = heel.lerp(self.t[i], 0.5); let z = (self.t[i] - heel).normalize_or(Vec3::Z); let x = Vec3::Y.cross(z).normalize_or(Vec3::X); m = m.with(Shape::Ball(1.), put(mid, Mat3::from_cols(x, z.cross(x), z), vec3(0.17 * t, 0.12 * t + b.foot * 0.12, heel.distance(self.t[i]) * 0.6))); }
        m
    }
    pub fn at(&self, b: &Build, p: Vec3) -> Vec3 { (p - vec3(0., b.heads * 0.5, 0.)) * (2.6 / b.heads.max(3.4)) }
}
pub const DOLL: Rgb = [214, 180, 146];
/// Clay with a soft light and a darker rim, so that limbs stay apart.
fn clay(pal: &[Rgb], q: &Spot, l: Vec3, eye: Vec3) -> [f32; 4] { let d = q.n.dot(l); let rim = 1. - q.n.dot((eye - q.p).normalize()).max(0.); let f = 1. + (0.92 - d).max(0.) * 1.75 + (rim - 0.72).max(0.) * 6.; full(tint(pal, f.min(4.6), true)) }
fn cam(yaw: f32, pitch: f32) -> Cam { Cam { yaw, pitch, dist: 9., fov: 0.5 } }
pub(super) fn seen(yaw: f32, pitch: f32, at: Vec2, k: f32) -> View { let cam = cam(yaw, pitch); View { cam, at, size: k * (cam.fov * 0.5).tan() * cam.dist } }
fn sunlight(c: &Cam) -> Vec3 { let (r, u, f) = c.axes(); (u * 0.7 - r * 0.5 - f * 0.6).normalize() }
/// The doll on a page, as a picture.
pub(super) fn snap(m: &Model, v: &View, at: [usize; 4], pal: &[Rgb]) -> Pic { let l = sunlight(&v.cam); let eye = v.cam.eye(); let d = light::shot(m, v, at.map(|a| a as f32), at[2], at[3], &|q, _| q.map_or(NONE, |q| clay(pal, q, l, eye))); Pic { at, px: d.chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect() } }
pub(super) fn show(s: &mut Stage<'_>, at: [f32; 4], key: &[f32], m: &Model, v: &View, base: Rgb) {
    // Only the part it fills, so that every point counts.
    let (lo, hi) = frame(m, v); let (x0, y0) = (((lo.x - 14.) / 8.).floor() * 8., ((lo.y - 14.) / 8.).floor() * 8.); let (x0, y0) = (x0.max(at[0]), y0.max(at[1])); let at = [x0, y0, (((hi.x + 14. - x0) / 8.).ceil() * 8.).min(at[0] + at[2] - x0).max(16.), (((hi.y + 14. - y0) / 8.).ceil() * 8.).min(at[1] + at[3] - y0).max(16.)]; let pal = ramp(base, 5); let l = sunlight(&v.cam); let eye = v.cam.eye(); light::film(s, at, key, m, v, &|q, _| q.map_or(NONE, |q| clay(&pal, q, l, eye))); }
fn keys(p: &Pose) -> Vec<f32> { let mut v = vec![p.up]; v.extend(p.hips.iter().chain(&p.chest).chain(&p.head).map(|a| a / 20.)); for i in 0..2 { v.extend(p.arms[i].iter().map(|a| a / 20.)); v.extend(p.legs[i].iter().map(|a| a / 20.)); } v }

/// The few lines a figure is caught with.
fn bones(j: &Joints, b: &Build, v: &View) -> (Vec<Part>, Vec<Two>) {
    let on = |p: Vec3| v.on(j.at(b, p)); let seg = |a: Vec3, z: Vec3, of: u16| Part { line: Line::Seg(on(a), on(z)), need: Need::Must, family: 0, of }; let mut o = vec![]; let mut say = vec![];
    let head = Model::default().with(Shape::Ball(1.), Mat4::from_translation(j.at(b, j.head)) * Mat4::from_mat3(j.rk) * Mat4::from_scale(vec3(0.37, 0.5, 0.43) * (2.6 / b.heads.max(3.4)))); for p in head.parts(v) { if p.need == Need::Must { o.push(Part { of: BONE, ..p }); say.push(Two("The head: a round, two turns", "Cái đầu: một vòng tròn, đi hai lượt")); break; } }
    o.push(Part { line: Line::Path(through(&[on(j.neck), on(j.chest), on(j.hips.lerp(j.chest, 0.35)), on(j.hips)], false, 8)), need: Need::Must, family: 0, of: BONE }); say.push(Two("The spine in one swing", "Cột sống, một nét liền"));
    o.push(seg(j.s[0], j.s[1], BONE)); say.push(Two("The shoulders: how do they tilt?", "Đường vai: nghiêng bên nào?")); o.push(seg(j.h[0], j.h[1], BONE)); say.push(Two("The hips, often the other way", "Đường hông, thường nghiêng ngược lại"));
    for i in 0..2 { o.push(seg(j.h[i], j.k[i], BONE)); say.push(Two("Hip to knee", "Hông tới đầu gối")); o.push(seg(j.k[i], j.a[i], BONE)); say.push(Two("Knee to heel", "Đầu gối tới gót")); } for i in 0..2 { o.push(seg(j.s[i], j.e[i], BONE)); say.push(Two("Shoulder to elbow", "Vai tới khuỷu")); o.push(seg(j.e[i], j.w[i], BONE)); say.push(Two("Elbow to wrist", "Khuỷu tới cổ tay")); }
    // What points at us is too short to be measured.
    let keep: Vec<bool> = o.iter().map(|p| long(&p.line.points()) > 26.).collect(); let mut k = keep.iter(); say.retain(|_| *k.next().unwrap()); o.retain(|p| long(&p.line.points()) > 26.); (o, say)
}
/// Marks lines that are drawn in the order they are given.
pub const BONE: u16 = 7777;
fn some(b: &Bag, r: &mut Rng) -> Pose { let v: Vec<&str> = b.text("pose", "stand,contra,walk,run,jump,throw,reach,sneak,hero,think,kick,cheer,carry,push,point").split(',').collect(); let p = named(v[r.below(v.len())]).loosen(r, b.num("loose", 4.)); if r.unit() < 0.5 { p.mirror() } else { p } }

pub fn page(kind: &str, b: &Bag, r: &mut Rng) -> Option<Page> {
    let mut pg = Page::default(); let heads = b.num("heads", 7.5); let bd = build(heads); let pal = ramp(DOLL, 5);
    match kind {
        // A figure, and beside it its few lines.
        "bones" => {
            let (p, v, parts, say) = (0..200).find_map(|_| { let p = some(b, r); let j = joints(&p, &bd); let yaw = b.num("yaw", 0.5); let v = seen(r.to(-yaw, yaw), 0.08, vec2(300., 400.), 240.); let m = j.model(&bd); let (lo, hi) = frame(&m, &v); let k = (680. / (hi.y - lo.y)).min(520. / (hi.x - lo.x)); let v = View { size: v.size * k, at: v.at + (vec2(300., 400.) - (lo + hi) * 0.5) * k, ..v }; let v = View { at: vec2(300., 400.) + (v.at - vec2(300., 400.)), ..v }; let (o, s) = bones(&j, &bd, &v); (o.len() >= 11).then_some(((j, m), v, o, s)) })?;
            let _ = &p.0; pg.pics.push(Rc::new(snap(&p.1, &v, [0, 0, 596, 800], &pal))); if b.on("show") { for q in &parts { pg.set.flats.push(Flat { p: q.line.points(), tone: 0., edge: 0. }); } } pg.hide = !b.on("show"); pg.set.say = say; pg.form = Some(Form { model: Model::default(), view: v, parts, to: vec2(600., 0.), turn: false, place: false });
        }
        // Small figures: one swing through each, or shoulders and hips.
        "action" | "tilt" => {
            let n = b.num("n", 4.) as usize; let w = 1200. / n as f32; let mut used: Vec<Pose> = vec![];
            for i in 0..n { let c = w * (i as f32 + 0.5); let mut p = some(b, r); for _ in 0..20 { if used.iter().all(|u| u.up != p.up || (u.legs[0][0] - p.legs[0][0]).abs() > 12.) { break; } p = some(b, r); } used.push(p);
                let j = joints(&p, &bd); let m = j.model(&bd); let v = seen(r.to(-0.35, 0.35), 0.08, vec2(0., 0.), 200.); let (lo, hi) = frame(&m, &v); let beside = kind == "action" && !b.on("on"); let k = (660. / (hi.y - lo.y)).min(w * if beside { 0.56 } else { 0.9 } / (hi.x - lo.x)); let mid = vec2(c - if beside { w * 0.19 } else { 0. }, 400.); let v = View { size: v.size * k, at: mid - (lo + hi) * 0.5 * k, ..v }; let x0 = (c - w * 0.5).max(0.) as usize; pg.pics.push(Rc::new(snap(&m, &v, [x0, 0, w as usize, 800], &pal))); let on = |p: Vec3| v.on(j.at(&bd, p));
                if kind == "action" { let a: Vec<Vec2> = through(&j.action().iter().map(|p| on(*p)).collect::<Vec<_>>(), false, 10); let a = swing(&a); let d = if beside { vec2(w * 0.42, 0.) } else { Vec2::ZERO }; pg.aims.push(Aim::Curve(a.iter().map(|p| *p + d).collect())); } else { for (a, z) in [(j.s[0], j.s[1]), (j.h[0], j.h[1])] { let (a, z) = (on(a), on(z)); let (a, z) = if a.x < z.x { (a, z) } else { (z, a) }; let d = (z - a).normalize_or(Vec2::X) * 34.; pg.aims.push(Aim::Tilt(a - d, z + d)); } } }
        }
        // Landmarks of a body, measured in heads.
        "heads" => {
            let list: Vec<f32> = b.text("tall", "7.5").split(',').map(|s| s.parse().unwrap()).collect(); let n = list.len(); let w = 1200. / n as f32;
            for (i, h) in list.iter().enumerate() { let bd = build(*h); let j = joints(&STAND, &bd); let unit = 690. / 8.0f32.max(*h) * if *h < 5. { 1.35 } else { 1. }; let c = w * (i as f32 + 0.5); let top = 750. - unit * h; let y = |v: f32| 750. - v * unit;
                pg.set.flats.push(Flat { p: Ell { c: vec2(c, top + unit * 0.5), a: unit * 0.37, b: unit * 0.5, ang: 0. }.all(), tone: 0., edge: 1. }); pg.set.flats.push(Flat { p: vec![vec2(c - w * 0.36, 750.), vec2(c + w * 0.36, 750.)], tone: 0., edge: 1. }); for x in [-0.36f32, 0.36] { pg.set.flats.push(Flat { p: vec![vec2(c + w * x, top), vec2(c + w * x, 750.)], tone: 0., edge: 0.25 }); }
                let marks = [j.s[0].y, j.w[0].y.min(j.h[0].y - 0.06), j.k[0].y]; let marks = if *h < 4. { [marks[0], j.h[0].y - 0.1, marks[2]] } else { marks }; let ys: Vec<f32> = marks.iter().map(|m| y(*m)).collect();
                for (m, q) in ys.iter().enumerate() { let lo = if m == 0 { top + unit * 1.02 } else { (ys[m - 1] + q) * 0.5 }; let hi = if m == 2 { 745. } else { (ys[m + 1] + q) * 0.5 }; pg.aims.push(Aim::Mark(*q, vec2(c - w * 0.46, lo), vec2(c + w * 0.46, hi), unit * 0.17)); }
                let k = unit * bd.heads.max(3.4) / 2.6; let v = seen(0.18, 0.02, vec2(c, 750. - unit * h * 0.5), k); let m = j.model(&bd); pg.late.push(Rc::new(snap(&m, &v, [(c - w * 0.5) as usize, 0, w as usize, 800], &pal))); }
        }
        // Where the weight comes down.
        "plumb" => {
            let n = b.num("n", 3.) as usize; let w = 1200. / n as f32; for i in 0..n { let c = w * (i as f32 + 0.5); let (j, m, v) = loop { let p = some(b, r); if p.up > 0. { continue; } let j = joints(&p, &bd); let m = j.model(&bd); let v = seen(r.to(-0.3, 0.3), 0.1, Vec2::ZERO, 200.); let (lo, hi) = frame(&m, &v); let k = (600. / (hi.y - lo.y)).min(w * 0.86 / (hi.x - lo.x)); let v = View { size: v.size * k, at: vec2(c, 700.) - vec2((lo.x + hi.x) * 0.5, hi.y) * k, ..v }; let d = v.on(j.at(&bd, j.weight())).x - v.on(j.at(&bd, (j.a[0] + j.a[1]) * 0.5)).x; if d.abs() < 150. { break (j, m, v); } };
                pg.pics.push(Rc::new(snap(&m, &v, [(c - w * 0.5) as usize, 0, w as usize, 800], &pal))); let g = j.weight(); let q = v.on(j.at(&bd, vec3(g.x, 0., g.z))); pg.set.flats.push(Flat { p: vec![vec2(c - w * 0.44, q.y), vec2(c + w * 0.44, q.y)], tone: 0., edge: 0.5 }); pg.set.after.push(vec![v.on(j.at(&bd, g)), q]); pg.aims.push(Aim::Find(q, vec2(c - w * 0.5, 0.), vec2(c + w * 0.5, 800.))); }
        }
        // Two of the same: one stands, one falls.
        "choose" if b.text("q", "") == "stands" => {
            let n = 2; let w = 600.; for i in 0..n { let (j, tip) = loop { let p = some(b, r); if p.up > 0. { continue; } let j = joints(&p, &bd); let g = j.weight(); let (lo, hi) = ((j.a[0].x.min(j.a[1].x) - 0.1), (j.a[0].x.max(j.a[1].x) + 0.1)); if g.x > lo && g.x < hi { break (j, r.to(0.2, 0.27) * r.sign()); } }; let left = r.unit() < 0.5; let bad = j.tipped(tip);
                for (z, j) in [if left { &j } else { &bad }, if left { &bad } else { &j }].into_iter().enumerate() { let m = j.model(&bd); let c = vec2(w * i as f32 + 150. + 300. * z as f32, 400.); let v = seen(0., 0.06, c, 100.); let (lo, hi) = frame(&m, &v); let k = (560. / (hi.y - lo.y)).min(268. / (hi.x - lo.x)); let v = View { size: v.size * k, at: c - (lo + hi) * 0.5 * k + c * k, ..v }; pg.pics.push(Rc::new(snap(&m, &v, [(w * i as f32 + 300. * z as f32) as usize, 60, 300, 680], &pal))); let g = j.weight(); pg.set.after.push(vec![v.on(j.at(&bd, g)), v.on(j.at(&bd, vec3(g.x, 0., g.z)))]); let y = v.on(j.at(&bd, vec3(0., 0., 0.))).y; pg.set.flats.push(Flat { p: vec![vec2(c.x - 120., y), vec2(c.x + 120., y)], tone: 0., edge: 0.5 }); }
                let x = w * i as f32 + if left { 0. } else { 300. }; pg.aims.push(Aim::Pick(vec2(x + 8., 100.), vec2(x + 292., 720.), vec2(w * i as f32, 0.), vec2(w * (i + 1) as f32, 800.))); }
            pg.why = Some(Two("Drop a line from the middle of the body. Does it land between the feet? Then it stands.", "Thả một đường thẳng từ giữa thân xuống. Nó rơi vào giữa hai chân thì mới đứng vững."));
        }
        // Where eyes, nose and mouth sit.
        "features" => {
            for i in 0..3 { let c = 200. + i as f32 * 400.; let h = r.to(400., 490.); let top = 400. - h * 0.5; let kid = i == 1 && b.on("kid"); let o = Ell { c: vec2(c, 400.), a: h * 0.36, b: h * 0.5, ang: 0. }; pg.set.flats.push(Flat { p: head_line(&o), tone: 0., edge: 1. }); let ys = if kid { [0.58, 0.76, 0.86] } else { [0.5, 0.71, 0.81] }.map(|u| top + h * u); for (k, y) in ys.iter().enumerate() { let lo = if k == 0 { top } else { (ys[k - 1] + y) * 0.5 }; let hi = if k == 2 { top + h } else { (ys[k + 1] + y) * 0.5 }; pg.aims.push(Aim::Mark(*y, vec2(c - h * 0.4, lo), vec2(c + h * 0.4, hi), h * 0.022)); } let f = Face { kid, ..Face::default() }; for l in f.lines(vec2(c, 400.), h) { pg.set.after.push(l); } }
        }
        // A drawing to copy, in the order it was made.
        "copy" => {
            let v: Vec<&str> = b.text("art", "handopen").split(',').collect(); let name = v[r.below(v.len())]; let (v, m) = super::art::drawing(name); let (lo, hi) = bounds(v.iter().flatten().copied()); let k = (520. / (hi.x - lo.x)).min(680. / (hi.y - lo.y)); let flip = if r.unit() < 0.5 && !b.on("still") { -1. } else { 1. };
            let parts: Vec<Part> = v.iter().skip(m).map(|l| Part { line: Line::Path(l.iter().map(|p| (*p - (lo + hi) * 0.5) * k * vec2(flip, 1.) + vec2(300., 400.)).collect()), need: Need::Must, family: 0, of: BONE }).collect(); pg.set.say = vec![Two("The big outline first", "Đường viền lớn trước"); parts.len()]; for s in pg.set.say.iter_mut().skip(2) { *s = Two("Then what lies inside", "Rồi tới những gì nằm bên trong"); }
            pg.form = Some(Form { model: Model::default(), view: View { cam: Cam::default(), at: vec2(300., 400.), size: 200. }, parts, to: vec2(600., 0.), turn: false, place: false });
        }
        // A face to copy.
        "face" => {
            let v: Vec<&str> = b.text("mood", "happy,sad,angry,afraid,surprised,smug,tired,disgusted").split(',').collect(); let f = face(v[r.below(v.len())]).vary(r); let lines = f.lines(vec2(300., 400.), 560.); let mut parts = vec![Part { line: Line::Path(head_line(&Ell { c: vec2(300., 400.), a: 202., b: 280., ang: 0. })), need: Need::Must, family: 0, of: BONE }]; parts.extend(lines.into_iter().map(|p| Part { line: Line::Path(p), need: Need::Must, family: 0, of: BONE })); pg.set.say = vec![Two("The head first, light", "Cái đầu trước, thật nhẹ"); parts.len()]; for s in pg.set.say.iter_mut().skip(1) { *s = Two("Eyes, brows, then the mouth. Where are they high, where low?", "Mắt, lông mày, rồi miệng. Chỗ nào cao, chỗ nào thấp?"); }
            pg.form = Some(Form { model: Model::default(), view: View { cam: Cam::default(), at: vec2(300., 400.), size: 200. }, parts, to: vec2(600., 0.), turn: false, place: false });
        }
        _ => return None,
    }
    Some(pg)
}
/// The next one of a row of poses to sketch.
pub fn sitter(i: usize, seed: u64, b: &Bag, w: usize, h: usize) -> Vec<u8> {
    let mut r = Rng::new(seed); let bd = build(b.num("heads", 7.5)); let v: Vec<&str> = b.text("pose", "contra,walk,run,jump,throw,reach,sneak,hero,think,kick,cheer,carry,push,point,bow").split(',').collect(); let mut o: Vec<usize> = (0..v.len()).collect(); for k in (1..o.len()).rev() { o.swap(k, r.below(k + 1)); }
    let mut r = Rng::new(seed.wrapping_add(i as u64 * 7919)); let p = named(v[o[i % o.len()]]).loosen(&mut r, 5.); let p = if r.unit() < 0.5 { p.mirror() } else { p }; let m = joints(&p, &bd).model(&bd); let v = seen(r.to(-0.9, 0.9), 0.1, Vec2::ZERO, 200.); let (lo, hi) = frame(&m, &v); let k = (h as f32 * 0.94 / (hi.y - lo.y)).min(w as f32 * 0.94 / (hi.x - lo.x)); let v = View { size: v.size * k, at: vec2(w as f32, h as f32) * 0.5 - (lo + hi) * 0.5 * k, ..v };
    let pal = ramp(DOLL, 5); let l = sunlight(&v.cam); let eye = v.cam.eye(); light::shot(&m, &v, [0., 0., w as f32, h as f32], w, h, &|q, _| q.map_or(NONE, |q| clay(&pal, q, l, eye)))
}
/// One clean swing: only the large bend of a line stays.
fn swing(v: &[Vec2]) -> Vec<Vec2> { let e = even(v, 41); let (a, z) = (e[0], e[40]); let n = (z - a).perp().normalize_or_zero(); let y: Vec<(f32, f32)> = e.iter().enumerate().map(|(i, p)| (i as f32 / 40., (*p - a.lerp(z, i as f32 / 40.)).dot(n))).collect(); let c = super::geo::poly(&y, 3); (0..=40).map(|i| { let u = i as f32 / 40.; a.lerp(z, u) + n * (worth(&c, u) - worth(&c, 0.) * (1. - u) - worth(&c, 1.) * u) }).collect() }
pub(super) fn frame(m: &Model, v: &View) -> (Vec2, Vec2) { bounds(m.solids.iter().flat_map(|s| { let c = s.put; let r: Vec<Vec3> = match &s.shape { Shape::Ball(r) => (0..26).map(|i| { let a = i as f32 * 2.4; let y = 1. - (i as f32 + 0.5) / 13.; let k = (1. - y * y).max(0.).sqrt(); vec3(a.cos() * k, y, a.sin() * k) * *r }).collect(), q => q.outer() }; r.into_iter().map(move |p| c.transform_point3(p)).collect::<Vec<_>>() }).map(|p| v.on(p))) }
/// An egg with a chin.
pub fn head_line(o: &Ell) -> Vec<Vec2> { (0..=72).map(|i| { let t = i as f32 / 72. * TAU - PI * 0.5; let (c, s) = (t.cos(), t.sin()); let k = if s > 0. { 1. - 0.26 * s.powf(1.6) } else { 1. }; o.c + vec2(o.a * c * k, o.b * s) }).collect() }

/// A face in a few numbers.
#[derive(Clone, Copy, Debug)]
pub struct Face { /// Height and slant of the brows; how far the eyes are open; corners of the mouth, its width and how far it is open; lower lids.
    pub brow: f32, pub slant: f32, pub open: f32, pub mouth: f32, pub wide: f32, pub gape: f32, pub lid: f32, /// One side more than the other.
    pub odd: f32, pub kid: bool }
impl Default for Face { fn default() -> Self { Self { brow: 0., slant: 0., open: 0.6, mouth: 0., wide: 1., gape: 0., lid: 0., odd: 0., kid: false } } }
pub fn face(n: &str) -> Face { let d = Face::default(); match n { "happy" => Face { brow: 0.25, slant: -0.1, open: 0.5, mouth: 0.9, wide: 1.25, gape: 0.35, lid: 0.5, ..d }, "sad" => Face { brow: 0.1, slant: -0.8, open: 0.42, mouth: -0.75, wide: 0.85, lid: 0., ..d }, "angry" => Face { brow: -0.75, slant: 0.95, open: 0.5, mouth: -0.55, wide: 1.05, gape: 0.25, lid: 0.35, ..d }, "afraid" => Face { brow: 0.7, slant: -0.65, open: 1., mouth: -0.35, wide: 1.15, gape: 0.4, ..d }, "surprised" => Face { brow: 1., slant: -0.1, open: 1.05, mouth: 0., wide: 0.55, gape: 1., ..d }, "smug" => Face { brow: 0.05, slant: 0.25, open: 0.34, mouth: 0.55, wide: 1., odd: 0.9, lid: 0.25, ..d }, "tired" => Face { brow: 0.05, slant: -0.4, open: 0.22, mouth: -0.2, wide: 0.8, ..d }, "disgusted" => Face { brow: -0.45, slant: 0.45, open: 0.3, mouth: -0.6, wide: 0.9, odd: 0.7, lid: 0.55, ..d }, _ => d } }
impl Face {
    pub fn vary(mut self, r: &mut Rng) -> Self { for v in [&mut self.brow, &mut self.slant, &mut self.mouth] { *v += r.to(-0.12, 0.12); } self.wide *= r.to(0.92, 1.08); if r.unit() < 0.5 { self.odd = -self.odd; } self }
    pub fn mix(&self, o: &Self, u: f32) -> Self { let f = |a: f32, b: f32| a + (b - a) * u; Self { brow: f(self.brow, o.brow), slant: f(self.slant, o.slant), open: f(self.open, o.open), mouth: f(self.mouth, o.mouth), wide: f(self.wide, o.wide), gape: f(self.gape, o.gape), lid: f(self.lid, o.lid), odd: f(self.odd, o.odd), kid: self.kid } }
    /// Which of the lines carry the feeling: brows and mouth.
    fn telling(&self) -> Vec<usize> { let v = self.lines(Vec2::ZERO, 100.); let n = v.len(); let brow = (1..n).find(|i| v[*i].iter().all(|p| p.x > 0.)).unwrap_or(0); vec![0, brow, n - 2, n - 1] }
    /// Brows, eyes, nose, mouth, for a head of this height around `c`.
    pub fn lines(&self, c: Vec2, h: f32) -> Vec<Vec<Vec2>> {
        let u = h / 100.; let y = |v: f32| c.y - h * 0.5 + h * v; let (eye, nose, mouth) = if self.kid { (0.58, 0.76, 0.86) } else { (0.5, 0.71, 0.81) }; let mut o = vec![];
        for s in [-1.0f32, 1.0] { let odd = self.odd * s; let x = c.x + s * 15.5 * u; let e = y(eye); let w = 6.4 * u; let op = self.open * 5.6 * u; let up = 1. - 0.25 * self.slant; let lid = self.lid * 2.2 * u;
            // Brow: the inner end sinks in anger and rises in grief.
            let b = e - op - (6.2 + self.brow * 3.4 + odd.max(0.) * 2.4) * u; let inner = vec2(x - s * 7.4 * u, b + self.slant * 3.8 * u); let outer = vec2(x + s * 8.4 * u, b - self.slant * 1.4 * u + 1.2 * u); o.push(through(&[inner, (inner + outer) * 0.5 - vec2(0., (2.2 + self.brow.max(0.) * 1.2) * u), outer], false, 10));
            let (i, z) = (vec2(x - s * w, e + 0.4 * u), vec2(x + s * w, e)); let top = through(&[i, vec2(x - s * w * 0.35, e - op * up), vec2(x + s * w * 0.4, e - op * (2. - up)), z], false, 10); let under = e + 2.8 * u * self.open.min(0.9) + 0.6 * u - lid; let low = through(&[i, vec2(x, under), z], false, 10);
            // The upper lid covers a little of the iris.
            let r = 3.1 * u; let c = vec2(x, (under - r * 0.94).min(e - op * 0.1)); let above = |p: Vec2| top.windows(2).find(|q| (q[0].x - p.x) * (q[1].x - p.x) <= 0.).map_or(f32::MAX, |q| q[0].lerp(q[1], (p.x - q[0].x) / (q[1].x - q[0].x + 1e-4)).y); let ring: Vec<Vec2> = (0..=48).map(|i| c + Vec2::from_angle(-PI * 0.5 + i as f32 / 48. * TAU) * r).filter(|p| p.y > above(*p) + 0.2 * u).collect(); o.push(top); o.push(low); if ring.len() > 4 { o.push(ring); } }
        o.push(through(&[vec2(c.x - 3.2 * u, y(nose) - 1.2 * u), vec2(c.x, y(nose) + 0.6 * u), vec2(c.x + 3.2 * u, y(nose) - 1.2 * u)], false, 8));
        let (w, m) = (12.5 * u * self.wide, y(mouth)); let lift = self.mouth * 5.2 * u; let l = vec2(c.x - w, m - lift * (1. - self.odd.max(0.) * 0.9)); let r = vec2(c.x + w, m - lift * (1. + self.odd.min(0.) * 0.9)); let top = vec2(c.x, m + lift * 0.42 - self.gape * 2.6 * u); o.push(through(&[l, (l + top) * 0.5 + vec2(0., lift * 0.16), top, (r + top) * 0.5 + vec2(0., lift * 0.16), r], false, 8)); if self.gape > 0.12 { let deep = top.y + self.gape * 11. * u; o.push((0..=30).map(|i| { let t = i as f32 / 30.; let b = l.lerp(r, t); b + Vec2::Y * (deep - (l.y + r.y) * 0.5) * (4. * t * (1. - t)).powf(0.8) }).collect()); } else { o.push(vec![vec2(c.x - 3.5 * u, m + 5.2 * u), vec2(c.x + 3.5 * u, m + 5.2 * u)]); }
        o
    }
}

/// Heads, hands and trunks as forms to build.
pub fn model(name: &str) -> Option<Model> {
    if let Some(n) = name.strip_prefix("doll") { let b = build(n.parse().unwrap_or(7.5)); return Some(joints(&STAND, &b).model(&b)); }
    let at = |x: f32, y: f32, z: f32| Mat4::from_translation(vec3(x, y, z)); let skin = [0.86, 0.68, 0.54];
    Some(match name {
        "head" => {
            // A ball, flat at the sides, and a jaw that hangs from its front.
            let jaw: Vec<(f32, f32, f32)> = vec![(0.62, -0.28, 0.1), (0.52, -0.86, 0.22), (0.2, -1.24, 0.8), (0.56, -0.1, 0.72), (0.3, -0.5, 0.97)]; let p = |i: usize, s: f32| { let q = jaw[i]; vec3(q.0 * s, q.1, q.2) }; let mut t: Vec<[Vec3; 6]> = vec![]; let mut tri = |a: Vec3, b: Vec3, c: Vec3, out: Vec3| { let n = (b - a).cross(c - a).normalize(); let (a, b, c, n) = if n.dot(out) < 0. { (a, c, b, -n) } else { (a, b, c, n) }; t.push([a, b, c, n, n, n]); };
            for s in [-1.0f32, 1.0] { let o = vec3(s, 0., 0.3); tri(p(0, s), p(1, s), p(3, s), o); tri(p(1, s), p(2, s), p(3, s), o); tri(p(2, s), p(4, s), p(3, s), vec3(s * 0.5, 0., 1.)); } let f = Vec3::Z; tri(p(4, 1.), p(4, -1.), p(2, 1.), f); tri(p(4, -1.), p(2, -1.), p(2, 1.), f); tri(p(3, 1.), p(3, -1.), p(4, 1.), f); tri(p(3, -1.), p(4, -1.), p(4, 1.), f); let d = -Vec3::Y; tri(p(1, 1.), p(1, -1.), p(2, 1.), d); tri(p(1, -1.), p(2, -1.), p(2, 1.), d); tri(p(0, 1.), p(0, -1.), p(1, 1.), vec3(0., -0.4, -1.)); tri(p(0, -1.), p(1, -1.), p(1, 1.), vec3(0., -0.4, -1.));
            let mut m = Model::one(Shape::Ball(0.92)).tone(skin).with(Shape::Mesh(std::sync::Arc::new(t)), Mat4::IDENTITY).tone(skin).turned(at(0., 0.2, 0.)); let o = vec3(0., 0.2, 0.); let r = 0.92f32;
            for s in [-1.0f32, 1.0] { let x = 0.62 * s; let q = (r * r - x * x).sqrt(); m = m.mark(ring(o + vec3(x, 0., 0.), vec3(0., 0., q), vec3(0., q, 0.), 72), true); m = m.mark(smooth3(&[p(0, s) + o, p(1, s) + o, p(2, s) + o]), false); }
            m = m.mark(vec![p(2, -1.) + o, p(2, 1.) + o], false); let brow: Vec<Vec3> = (0..=40).map(|i| { let a = -0.74 + 1.48 * i as f32 / 40.; o + vec3(a.sin() * r, 0., a.cos() * r) }).collect(); m = m.mark(brow, false); let mut mid: Vec<Vec3> = (0..=22).map(|i| { let a = 1.1 - 1.1 * i as f32 / 22.; o + vec3(0., a.sin() * r, a.cos() * r) }).collect(); mid.pop(); mid.extend((0..=5).map(|i| { let a = 0.352 * i as f32 / 5.; o + vec3(0., -a.sin() * r, a.cos() * r) })); mid.extend([o + p(4, 0.), o + p(2, 0.)]); m.mark(mid, false)
        }
        "torso" => Model::one(Shape::Box(vec3(0.74, 0.62, 0.42))).tone(skin).turned(at(0.05, 0.62, 0.) * Mat4::from_rotation_z(-0.2) * Mat4::from_rotation_y(-0.25)).with(Shape::Box(vec3(0.6, 0.34, 0.4)), at(-0.05, -0.72, 0.) * Mat4::from_rotation_z(0.16) * Mat4::from_rotation_y(0.2)).tone(skin),
        "arm" => { let r = Mat4::from_rotation_z(-0.5); Model::one(Shape::Drum(0.24, 0.32, 0.62)).tone(skin).turned(at(-0.38, 0.62, 0.) * r).with(Shape::Ball(0.27), at(-0.08, 0.06, 0.)).tone(skin).with(Shape::Drum(0.15, 0.27, 0.6), at(0.32, -0.42, 0.26) * Mat4::from_rotation_x(-0.45) * Mat4::from_rotation_z(0.72)).tone(skin) }
        "hand" => Model::one(Shape::Box(vec3(0.52, 0.55, 0.17))).tone(skin).turned(at(0., -0.45, 0.)).with(Shape::Box(vec3(0.5, 0.33, 0.14)), at(0., 0.38, 0.05) * Mat4::from_rotation_x(0.26)).tone(skin).with(Shape::Box(vec3(0.47, 0.3, 0.12)), at(0., 0.93, 0.32) * Mat4::from_rotation_x(0.72)).tone(skin).with(Shape::Drum(0.17, 0.13, 0.36), at(0.76, -0.26, 0.14) * Mat4::from_rotation_z(-0.62)).tone(skin),
        "foot" => { let w = [(-0.62, -0.32), (1.05, -0.32), (1.05, -0.14), (0.55, 0.0), (-0.1, 0.36), (-0.55, 0.36)]; let v: Vec<Vec2> = w.iter().map(|p| vec2(p.0, p.1)).collect(); Model::one(Shape::Prism(std::sync::Arc::new(v), 0.34)).tone(skin).turned(Mat4::from_rotation_y(-PI * 0.5)).with(Shape::Drum(0.24, 0.32, 0.5), at(0., 0.82, -0.32) * Mat4::from_rotation_x(0.08)).tone(skin) }
        _ => return None,
    })
}
fn smooth3(p: &[Vec3]) -> Vec<Vec3> { let (a, b, c) = (p[0], p[1], p[2]); (0..=30).map(|i| { let u = i as f32 / 30.; if u < 0.5 { a.lerp(b, u * 2.) } else { b.lerp(c, u * 2. - 1.) } }).collect() }

fn says(s: &Stage<'_>, y: f32, x: &str) { super::views::says(s, y, x) }
pub fn draw(name: &str, b: &Bag, s: &mut Stage<'_>) -> Option<f32> {
    let t = s.t; let tall = build(7.5); let wave = |k: f32| 0.5 - 0.5 * (t * k).cos();
    let doll = |s: &mut Stage<'_>, p: &Pose, bd: &Build, yaw: f32, c: Vec2, k: f32, at: [f32; 4]| -> (Joints, View) { let j = joints(p, bd); let v = seen(yaw, 0.08, c, k); let mut key = keys(p); key.push(yaw); key.push(bd.heads); show(s, at, &key, &j.model(bd), &v, DOLL); (j, v) };
    Some(match name {
        "ruler" => {
            let n = [2.5, 3.5, 5., 7.5]; let k = (t / 2.6).min(3.); let i = (k as usize).min(2); let h = n[i] + (n[i + 1] - n[i]) * go(k - i as f32, 0.45, 1.); let bd = build(h); let unit = 88. * if h < 5. { 1. + (5. - h) * 0.2 } else { 1. }; let (j, _) = { let c = vec2(520., 720. - unit * h * 0.5); doll(s, &STAND, &bd, 0.25 + s.turn.x * 0.01, c, unit * h.max(3.4) / 2.6, [320., 20., 400., 740.]) }; let _ = j;
            for i in 0..=h.floor() as usize { let y = 720. - unit * h + i as f32 * unit; s.seg(vec2(300., y), vec2(740., y), 1.6, see(BLUE, 0.55)); if (i as f32) < h - 0.6 { s.ell(&Ell { c: vec2(800., y + unit * 0.5), a: unit * 0.37, b: unit * 0.5, ang: 0. }, 2.4, see(BLUE, 0.8), 1.); s.text(vec2(870., y + unit * 0.5), &format!("{}", i + 1), 18., BLUE); } } s.seg(vec2(300., 720.), vec2(740., 720.), 2.4, INK);
            says(s, 765., if h < 3.2 { say2("Two or three heads: small, cute game figures", "Hai, ba đầu: nhân vật game nhỏ, dễ thương") } else if h < 4.6 { say2("A stylized smaller figure", "Một dáng nhỏ cách điệu") } else if h < 6.8 { say2("Another proportion example", "Một ví dụ tỉ lệ khác") } else { say2("One stylized adult guide: seven and a half heads", "Một mẫu người lớn cách điệu: bảy đầu rưỡi") }); 9.4
        }
        "action" | "bones" => {
            let list = if name == "action" { ["stand", "cheer", "throw", "run"] } else { ["contra", "walk", "sneak", "kick"] }; let k = (t / 2.8).min(3.9); let i = k as usize; let u = k - i as f32; let p = named(list[i.min(3)]); let p = if i > 0 { named(list[i.min(3) - 1]).mix(&p, go(u, 0., 0.18)) } else { p }; let (j, v) = doll(s, &p, &tall, 0.2 + s.turn.x * 0.01, vec2(400., 390.), 252., [90., 20., 620., 720.]); let on = |q: Vec3| v.on(j.at(&tall, q)); let d = vec2(480., 0.);
            let a = swing(&through(&j.action().iter().map(|q| on(*q)).collect::<Vec<_>>(), false, 10)); let g = go(u, 0.24, 0.55);
            if name == "action" { s.line(&a, 7., see(RED, 0.9), g); s.line(&a.iter().map(|q| *q + d).collect::<Vec<_>>(), 7., INK, g); if g > 0. && g < 1. { let e = even(&a, 60); s.pen(e[(59. * g) as usize] + d, 0.); } says(s, 765., [say2("Standing straight: a dead line", "Đứng thẳng: một đường không có sức sống"), say2("One bend, and there is joy", "Cong một chút là thấy vui"), say2("The whole body is one bow before the throw", "Cả người là một cánh cung trước khi ném"), say2("Leaning means going", "Ngả người tức là đang lao đi")][i.min(3)]); }
            else { let (b, _) = bones(&j, &tall, &v); let n = b.len() as f32; for (q, p) in b.iter().enumerate() { let g = go(u, 0.2 + q as f32 / n * 0.4, 0.26 + q as f32 / n * 0.4); if g > 0. { s.line(&p.line.points().iter().map(|q| *q + d).collect::<Vec<_>>(), 5., INK, g); } } says(s, 765., say2("Head, spine, shoulders, hips, legs, arms: twelve lines, one pose", "Đầu, sống lưng, vai, hông, chân, tay: mười hai nét là một dáng")); } 11.2
        }
        "contra" => {
            let u = go(t, 1.2, 2.8) - go(t, 6.6, 8.2) + go(t, 9., 10.); let p = named("stand").mix(&named("contra"), u); let (j, v) = doll(s, &p, &tall, 0.05 + s.turn.x * 0.01, vec2(600., 390.), 255., [330., 20., 540., 730.]); let on = |q: Vec3| v.on(j.at(&tall, q)); for (a, z) in [(j.s[0], j.s[1]), (j.h[0], j.h[1])] { let (a, z) = (on(a), on(z)); let d = (z - a).normalize() * 80.; s.line(&[a - d, z + d], 4.5, see(RED, 0.9), 1.); }
            says(s, 765., if u < 0.5 { say2("Both lines level: like a post", "Hai đường nằm ngang: đứng như cái cọc") } else { say2("The weight on one leg: hips tip, shoulders answer", "Dồn sức lên một chân: hông nghiêng, vai nghiêng ngược lại") }); 11.
        }
        "dress" => {
            // Lines first, then one form after another.
            let p = named(b.text("pose", "contra")); let j = joints(&p, &tall); let v = seen(0.3 + s.turn.x * 0.01, 0.08, vec2(600., 390.), 255.); let mut m = j.model(&tall); let n = ((t - 3.2) / 0.26).max(0.) as usize; m.solids.truncate(n); if n > 0 { let mut k = keys(&p); k.push(n as f32); k.push(v.cam.yaw); show(s, [200., 10., 800., 740.], &k, &m, &v, DOLL); } let (o, _) = bones(&j, &tall, &v); let c = o.len() as f32; for (i, q) in o.iter().enumerate() { let g = go(t, 0.3 + i as f32 / c * 2.2, 0.6 + i as f32 / c * 2.2); s.line(&q.line.points(), 4., see(INK, if n > 0 { 0.35 * (1. - go(t, 11.6, 12.4)) } else { 1. }), g); } if t > 13. { light::outlines(s, &m, &v, 0.5); }
            says(s, 768., if t < 3.2 { say2("The few lines of the pose", "Vài nét của dáng") } else { say2("Then eggs for head, chest and hips, and drums around the lines", "Rồi hình trứng cho đầu, ngực, hông, và khối trụ bọc quanh các nét") }); 14.
        }
        "balance" => {
            let a = ((t * 0.8).sin() * 0.26 + s.turn.x * 0.002).clamp(-0.4, 0.4); let p = named("contra"); let j = joints(&p, &tall).tipped(a); let v = seen(0., 0.06, vec2(600., 390.), 250.); let mut k = keys(&p); k.push(a); show(s, [230., 20., 740., 740.], &k, &j.model(&tall), &v, DOLL); let on = |q: Vec3| v.on(j.at(&tall, q)); let g = j.weight(); let f = on(vec3(g.x, 0., 0.)); let y = on(Vec3::ZERO).y; s.seg(vec2(260., y), vec2(940., y), 2.4, INK); let (l, r) = (on(j.a[0]).x.min(on(j.a[1]).x) - 26., on(j.a[0]).x.max(on(j.a[1]).x) + 26.); let ok = f.x > l && f.x < r; let c = if ok { BLUE } else { RED }; s.seg(vec2(l, y + 8.), vec2(r, y + 8.), 7., c); s.dash(on(g), vec2(f.x, y), c); s.dot(on(g), 10., c); s.dot(vec2(f.x, y), 8., c);
            says(s, 768., if ok { say2("The weight lands between the feet: it stands", "Sức nặng rơi vào giữa hai chân: đứng vững") } else { say2("It lands outside: a fall, or a step to catch it", "Rơi ra ngoài: ngã, hoặc phải bước để đỡ") }); 10.
        }
        "running" => {
            // Eight moments of a run, joined.
            let c = [named("run"), Pose { up: 0., legs: [[-18., 3., 0., 88., 30.], [44., 3., 0., 26., -6.]], arms: [[40., 10., 0., 88.], [-36., 14., 0., 80.]], ..named("run") }, Pose { up: 0., legs: [[24., 3., 0., 104., 20.], [2., 3., 0., 26., 0.]], arms: [[4., 10., 0., 84.], [0., 14., 0., 84.]], ..named("run") }]; let mut all: Vec<Pose> = c.to_vec(); all.extend(c.iter().map(|p| p.mirror())); let all: Vec<Pose> = all.into_iter().map(|mut p| { p.hips[0] = p.hips[0].abs() * 0.5; p }).collect(); let f = (t * 5.2).rem_euclid(6.); let i = f as usize; let p = all[i].mix(&all[(i + 1) % 6], f.fract()); let (j, v) = doll(s, &p, &tall, 1.2 + s.turn.x * 0.01, vec2(560., 380.), 225., [200., 10., 760., 730.]);
            let a = swing(&through(&j.action().iter().take(4).map(|q| v.on(j.at(&tall, *q))).collect::<Vec<_>>(), false, 10)); s.line(&a, 5., see(RED, 0.75), 1.); let y = v.on(j.at(&tall, Vec3::ZERO)).y; for k in 0..9 { let x = (t * 320. + k as f32 * 160.).rem_euclid(1440.) - 120.; s.seg(vec2(x, y + 14.), vec2(x + 70., y + 14.), 3., see(INK, 0.3)); } says(s, 768., say2("Arms swing against the legs. The trunk leans into the way", "Tay vung ngược với chân. Thân ngả về hướng chạy")); 9.
        }
        "torso" => { let u = (t * 0.7).sin(); let m = |a: f32| Model::one(Shape::Box(vec3(0.74, 0.62, 0.42))).turned(Mat4::from_translation(vec3(0.05 * a, 0.62, 0.)) * Mat4::from_rotation_z(-0.26 * a) * Mat4::from_rotation_y(-0.5 * a)).with(Shape::Box(vec3(0.6, 0.34, 0.4)), Mat4::from_translation(vec3(-0.05 * a, -0.74, 0.)) * Mat4::from_rotation_z(0.2 * a) * Mat4::from_rotation_y(0.4 * a)); let v = light::view(0.4 + s.turn.x * 0.01, 0.2, vec2(600., 390.), 200.); let m = m(u); show(s, [260., 60., 680., 670.], &[u, s.turn.x], &m, &v, DOLL); light::outlines(s, &m, &v, 0.8); let on = |x: f32, y: f32, i: usize| v.on(m.solids[i].put.transform_point3(vec3(x, y, if i == 0 { 0.42 } else { 0.4 }))); let l = through(&[on(0., 0.62, 0), on(0., -0.62, 0), on(0., 0.34, 1), on(0., -0.34, 1)], false, 10); s.line(&l, 4.5, RED, 1.); for x in [-1.0f32, 1.] { s.line(&[on(0.74 * x, -0.62, 0), on(0.6 * x, 0.34, 1)], 3., see(BLUE, 0.9), 1.); } says(s, 760., say2("Two boxes that tip and twist against each other. One side folds, the other stretches", "Hai cái hộp nghiêng và xoay ngược nhau. Một bên gập lại, bên kia căng ra")); 9.5 }
        "headbuild" => {
            let m = model("head").unwrap(); let v = View { ..light::view(0.62 + s.turn.x * 0.012 + if t > 6. { (t - 6.).min(6.) * 0.25 } else { 0. }, 0.12 - s.turn.y * 0.006, vec2(600., 420.), 215.) }; let n = if t < 2. { 1 } else { 2 }; let part = Model { solids: m.solids[..n].to_vec(), marks: vec![] }; show(s, [330., 90., 540., 620.], &[v.cam.yaw, v.cam.pitch, n as f32], &part, &v, DOLL); let when = [1., 3., 1., 3., 3.4, 4.2, 5.]; let eye = v.cam.eye(); for (i, k) in m.marks.iter().enumerate() { let g = go(t, when[i.min(6)], when[i.min(6)] + 0.7); if g <= 0. { continue; } let mut run: Vec<Vec2> = vec![]; let c = if i > 4 { RED } else { INK }; for (h, p) in k.p.iter().enumerate() { if h as f32 > g * k.p.len() as f32 { break; } if m.seen(eye, *p + (eye - *p).normalize() * 0.02, 0.03) { run.push(v.on(*p)); } else if run.len() > 1 { s.line(&run, 3.4, c, 1.); run.clear(); } else { run.clear(); } } if run.len() > 1 { s.line(&run, 3.4, c, 1.); } }
            says(s, 765., if t < 2. { say2("A ball, flat at the sides", "Quả cầu, dẹt hai bên") } else if t < 4.2 { say2("The jaw hangs from the front", "Hàm treo ở phía trước") } else { say2("Brow line and middle line tell where it looks", "Đường lông mày và đường giữa cho biết nó nhìn đi đâu") }); 11.
        }
        "features" => {
            let c = vec2(600., 385.); let h = 640.; s.line(&head_line(&Ell { c, a: h * 0.36, b: h * 0.5, ang: 0. }), 5., INK, 1.); let top = c.y - h * 0.5; for (i, (u, w)) in [(0.5, say2("eyes: exactly halfway", "mắt: đúng chính giữa")), (0.71, say2("nose: nearer the eyes", "mũi: gần mắt hơn cằm")), (0.81, say2("mouth: close to the nose", "miệng: sát dưới mũi"))].into_iter().enumerate() { let g = go(t, 0.6 + i as f32 * 1.5, 1.2 + i as f32 * 1.5); let y = top + h * u; s.seg(vec2(330., y), vec2(330. + 540. * g, y), 2.6, see(BLUE, 0.85)); if g > 0.5 { let y = y + if i == 1 { -14. } else { 14. } * if i == 0 { 0. } else { 1. }; s.text(vec2(1010., y), w, 16.5, see(INK, g)); } }
            let g = go(t, 5., 5.8); if g > 0. { for l in Face::default().lines(c, h) { s.line(&l, 4.6, INK, g); } } says(s, 765., if t < 5. { say2("Most people draw the eyes too high", "Đa số người vẽ mắt cao quá") } else { say2("There is much more forehead than one thinks", "Trán rộng hơn ta tưởng nhiều") }); 8.
        }
        "feelings" => {
            let list = [("calm", "", ""), ("happy", "Joy: cheeks push the lower lids up", "Vui: má đẩy mí dưới lên"), ("sad", "Grief: the inner ends of the brows rise", "Buồn: đầu trong lông mày nhướng lên"), ("angry", "Anger: brows down and together", "Giận: lông mày hạ xuống, chụm vào"), ("afraid", "Fear: eyes wide, brows high and slanted", "Sợ: mắt mở to, lông mày cao và xếch"), ("surprised", "Surprise: everything opens", "Ngạc nhiên: cái gì cũng mở ra"), ("smug", "Smugness: one side does more than the other", "Đắc ý: một bên nhếch hơn bên kia")]; let k = (t / 2.3).min(5.95); let i = (k as usize).min(5); let u = go(k - i as f32, 0., 0.3); let f = face(list[i].0).mix(&face(list[i + 1].0), u); let c = vec2(600., 375.); let v = f.telling(); s.line(&head_line(&Ell { c, a: 230., b: 320., ang: 0. }), 5., INK, 1.); for (n, l) in f.lines(c, 640.).iter().enumerate() { let r = v.contains(&n); s.line(l, if r { 6.5 } else { 4.6 }, if r { RED } else { INK }, 1.); } says(s, 760., say2(list[i + 1].1, list[i + 1].2)); 13.8
        }
        "handbuild" => { let v = light::view(0.35 + (t * 0.5).sin() * 0.7 + s.turn.x * 0.012, 0.25 - s.turn.y * 0.006, vec2(600., 420.), 190.); let m = model("hand").unwrap(); let n = 1 + (t / 1.3) as usize; let m = Model { solids: m.solids.into_iter().take(n).collect(), marks: vec![] }; show(s, [280., 60., 640., 680.], &[v.cam.yaw, v.cam.pitch, n as f32], &m, &v, DOLL); light::outlines(s, &m, &v, 0.8); says(s, 765., [say2("The palm: a flat box", "Lòng bàn tay: cái hộp dẹt"), say2("The fingers together: a second box, bent", "Các ngón chung lại: cái hộp thứ hai, gập xuống"), say2("Their tips: a third one", "Đầu ngón: cái hộp thứ ba"), say2("The thumb comes from the side, on its own", "Ngón cái đi ra từ bên cạnh, một mình một kiểu")][(n - 1).min(3)]); 11. }
        "hairs" => {
            let c = vec2(600., 400.); let h = 460.; let e = Ell { c, a: h * 0.36, b: h * 0.5, ang: 0. }; s.line(&head_line(&e), 4., see(INK, 0.6), 1.); for l in Face::default().lines(c, h) { s.line(&l, 3., see(INK, 0.45), 1.); }
            let k = |v: &[(f32, f32)]| -> Vec<Vec2> { v.iter().map(|q| c + vec2(q.0, q.1) * h / 100.).collect() }; let mass = through(&k(&[(-41., 24.), (-45., -8.), (-38., -42.), (-12., -62.), (18., -61.), (40., -40.), (45., -6.), (42., 26.), (34., 20.), (35., -6.), (24., -24.), (4., -20.), (-14., -27.), (-32., -8.), (-34., 18.)]), true, 8); let g = go(t, 0.6, 1.8); if g > 0. { if t > 1.8 { super::ink::fill(s.p, &mass, s.to, see(Color32::from_rgb(126, 84, 66), go(t, 1.8, 2.4))); } s.line(&mass, 5.5, INK, g); }
            for (i, v) in [&[(-14., -27.), (-4., -44.), (12., -60.)][..], &[(4., -20.), (12., -40.), (18., -60.)], &[(24., -24.), (32., -34.), (36., -46.)], &[(-32., -8.), (-34., -30.), (-24., -52.)], &[(-38., 12.), (-41., -10.), (-36., -30.)], &[(38., 14.), (41., -8.), (37., -28.)]].into_iter().enumerate() { let g = go(t, 3. + i as f32 * 0.35, 3.4 + i as f32 * 0.35); if g > 0. { s.line(&through(&k(v), false, 10), 4., INK, g); } } let g = go(t, 6., 7.); if g > 0. { let v = through(&k(&[(-24., -46.), (-8., -53.), (10., -53.)]), false, 10); s.line(&v, 14., see(Color32::from_rgb(214, 172, 146), 0.9 * g), g); }
            says(s, 765., if t < 3. { say2("Hair is one mass that sits on the skull, a little higher than it", "Tóc là một khối ôm lấy sọ, cao hơn sọ một chút") } else if t < 6. { say2("Then a few large strands, all from the parting", "Rồi vài lọn lớn, cùng tỏa ra từ đường ngôi") } else { say2("One band of light, across the strands", "Một dải sáng vắt ngang các lọn") }); 8.5
        }
        "folds" => {
            let a = 0.35 + 0.85 * wave(0.7) + s.turn.x * 0.004; let (sh, el) = (vec2(330., 330.), vec2(600., 410.)); let d = Vec2::from_angle(0.29 - a * 1.5); let w = el + d * 300.; let n1 = (el - sh).perp().normalize(); let n2 = d.perp(); let up = [sh - n1 * 78., el - n1 * 62. , el - n2 * 60., w - n2 * 46.]; let low = [sh + n1 * 78., el + n1 * 66., el + n2 * 66., w + n2 * 50.]; let inner = if a > 0. { up } else { low }; let outer = low; s.line(&through(&[outer[0], outer[1].lerp(outer[2], 0.4) + (n1 + n2) * 8., outer[3]], false, 14), 5.5, INK, 1.); let (p, q) = (inner[1] - inner[0], inner[2] - inner[3]); let x = p.perp_dot(q); let meet = if x.abs() > 1. { inner[0] + p * ((inner[3] - inner[0]).perp_dot(q) / x) } else { inner[1] }; s.line(&[inner[0], meet], 5.5, INK, 1.); s.line(&[meet, inner[3]], 5.5, INK, 1.); s.ell(&Ell { c: w, a: 48., b: 15., ang: n2.to_angle() }, 5., INK, 1.); s.ell(&Ell { c: sh, a: 78., b: 24., ang: n1.to_angle() }, 5., INK, 1.);
            // Folds fan out from where the cloth is squeezed.
            let pin = meet + (n1 + n2) * 6.; let far = outer[1].lerp(outer[2], 0.5); let n = 5; for i in 0..n { let u = (i as f32 / (n - 1) as f32 - 0.5) * 2.; let e = far + (el - sh).normalize() * u.min(0.) * 120. + d * u.max(0.) * 120. - (n1 + n2) * 26.; let l = go(a, 0.45, 1.1) * (1. - 0.2 * u.abs()); let c = pin.lerp(e, 0.5) + (e - pin).perp() * 0.12 * u; s.line(&bezier(pin.lerp(e, 0.1), c, c, pin.lerp(e, 0.1 + 0.72 * l), 20), 3.6, see(BLUE, 0.9 * l), 1.); } s.dot(pin, 7., RED); says(s, 700., if a > 0.75 { say2("Where the arm bends, folds fan out from the inside of the elbow", "Chỗ tay gập, nếp vải tỏa ra từ phía trong khuỷu") } else { say2("A straight arm: hardly a fold", "Tay duỗi: gần như không có nếp") }); 9.5
        }
        "crowd" => { for (i, (h, p)) in [(2.5, "cheer"), (3.5, "walk"), (5., "point"), (7.5, "hero")].into_iter().enumerate() { let g = go(t, i as f32 * 0.7, i as f32 * 0.7 + 0.5); if g <= 0. { continue; } let bd = build(h); let x = [170., 430., 690., 990.][i]; let j = joints(&named(p), &bd); let high = [330., 420., 500., 600.][i]; let v = seen(0.25 + s.turn.x * 0.01, 0.08, vec2(x, 0.), high / h * h.max(3.4) / 2.6); let y = v.on(j.at(&bd, Vec3::ZERO)).y; let v = View { at: vec2(x, 680. - y + (1. - g) * 20.), ..v }; let mut key = keys(&named(p)); key.push(h); key.push(g); key.push(s.turn.x); show(s, [x - 200., 10., 400., 720.], &key, &j.model(&bd), &v, [DOLL, [150, 190, 160], [190, 160, 200], [160, 178, 206]][i]); } says(s, 760., say2("The same joints, other lengths: another person", "Vẫn các khớp đó, chỉ khác độ dài: ra một người khác")); 5. }
        _ => { let _ = (b, depth_of as fn(&Model, &Spot, Vec3, usize) -> f32, drills::PAGE); return None }
    })
}
