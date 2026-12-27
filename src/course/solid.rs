//! Forms in space: the models people draw from. Gives the lines a drawing of them has to have, worked out
//! from the real shape, and a shaded picture of them.
use super::geo::{Ell, bounds};
use glam::{Mat4, Vec2, Vec3, vec2, vec3};
use std::{f32::consts::{PI, TAU}, sync::Arc};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cam { pub yaw: f32, pub pitch: f32, pub dist: f32, pub fov: f32 }
impl Default for Cam { fn default() -> Self { Self { yaw: 0.62, pitch: 0.42, dist: 6.0, fov: 0.62 } } }
impl Cam {
    pub fn eye(&self) -> Vec3 { vec3(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), self.yaw.cos() * self.pitch.cos()) * self.dist }
    pub fn axes(&self) -> (Vec3, Vec3, Vec3) { let f = -self.eye().normalize(); let r = vec3(self.yaw.cos(), 0.0, -self.yaw.sin()); (r, r.cross(f), f) }
    /// Right, up and how far away, seen from the eye.
    pub fn see(&self, p: Vec3) -> Vec3 { let (r, u, f) = self.axes(); let d = p - self.eye(); vec3(d.dot(r), d.dot(u), d.dot(f)) }
}
/// How the space lies on the page.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View { pub cam: Cam, pub at: Vec2, pub size: f32 }
impl View {
    pub fn on(&self, p: Vec3) -> Vec2 { let q = self.cam.see(p); let k = self.size / (self.cam.fov * 0.5).tan() / q.z.max(0.05); self.at + vec2(q.x, -q.y) * k }
    pub fn depth(&self, p: Vec3) -> f32 { self.cam.see(p).z }
    pub fn ray(&self, p: Vec2) -> Vec3 { let (r, u, f) = self.cam.axes(); let k = (self.cam.fov * 0.5).tan() / self.size; let d = p - self.at; (f + r * d.x * k - u * d.y * k).normalize() }
}

#[derive(Clone, Debug)]
pub enum Shape {
    /// Half its width, height and depth.
    Box(Vec3),
    /// Radius below, radius above, half the height. The same radius twice is a cylinder, none above a cone.
    Drum(f32, f32, f32),
    Ball(f32),
    /// An outline (seen from +z, turning left) pushed out to both sides by this much: roofs, stairs, cars.
    Prism(Arc<Vec<Vec2>>, f32),
    /// Triangles with a normal at each corner.
    Mesh(Arc<Vec<[Vec3; 6]>>),
}
#[derive(Clone, Debug)]
pub struct Solid { pub shape: Shape, pub put: Mat4, pub tone: [f32; 3] }
/// A line drawn on the surface, such as a belt around a ball.
#[derive(Clone, Debug)]
pub struct Mark { pub p: Vec<Vec3>, pub round: bool }
#[derive(Clone, Debug, Default)]
pub struct Model { pub solids: Vec<Solid>, pub marks: Vec<Mark> }

pub const CLAY: [f32; 3] = [0.80, 0.76, 0.70];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Need { Must, /// Hidden behind the form: right when drawn, not missed when left out.
    Behind, /// Only there to be drawn over.
    Extra }
#[derive(Clone, PartialEq, Debug)]
pub enum Line { Seg(Vec2, Vec2), /// From one turn to another.
    Round(Ell, f32, f32), Path(Vec<Vec2>) }
impl Line {
    pub fn points(&self) -> Vec<Vec2> { match self { Line::Seg(a, b) => vec![*a, *b], Line::Round(e, a, b) => e.arc(*a, *b), Line::Path(p) => p.clone() } }
}
/// One line of the right drawing.
#[derive(Clone, PartialEq, Debug)]
pub struct Part { pub line: Line, pub need: Need,
    /// Edges that run the same way in space share a number (1, 2, 3); 0: none.
    pub family: u8,
    /// Which solid it belongs to.
    pub of: u16 }

impl Model {
    pub fn one(shape: Shape) -> Self { Self { solids: vec![Solid { shape, put: Mat4::IDENTITY, tone: CLAY }], marks: vec![] } }
    pub fn with(mut self, shape: Shape, put: Mat4) -> Self { self.solids.push(Solid { shape, put, tone: CLAY }); self }
    pub fn tone(mut self, c: [f32; 3]) -> Self { self.solids.last_mut().unwrap().tone = c; self }
    pub fn turned(mut self, m: Mat4) -> Self { for s in &mut self.solids { s.put = m * s.put; } for k in &mut self.marks { for p in &mut k.p { *p = m.transform_point3(*p); } } self }
    pub fn mark(mut self, p: Vec<Vec3>, round: bool) -> Self { self.marks.push(Mark { p, round }); self }
    /// Whether the way from the eye to a point is free.
    pub fn seen(&self, eye: Vec3, p: Vec3, slack: f32) -> bool {
        let d = p - eye; let l = d.length(); let d = d / l;
        self.solids.iter().all(|s| s.hit(eye, d).is_none_or(|t| t > l - slack))
    }
    /// All points that matter for fitting it on the page.
    pub fn reach(&self) -> f32 { self.solids.iter().flat_map(|s| s.shape.outer().into_iter().map(|p| s.put.transform_point3(p).length())).fold(0.0, f32::max) }

    /// The lines of the right drawing.
    pub fn parts(&self, v: &View) -> Vec<Part> {
        let eye = v.cam.eye();
        let mut out = vec![];
        let single = self.solids.len() == 1 && !matches!(self.solids[0].shape, Shape::Prism(..));
        for (n, s) in self.solids.iter().enumerate() {
            for (curve, behind, family) in s.curves(eye) {
                if single { out.push(make(v, &curve, if behind { Need::Behind } else { Need::Must }, family, n)); continue; }
                self.pieces(v, eye, &curve, family, n, &mut out);
            }
        }
        for m in &self.marks { self.pieces(v, eye, &Curve { p: m.p.clone(), round: m.round, seg: false, out: None }, 0, usize::MAX, &mut out); }
        out
    }
    /// Cuts a line in space where something hides it.
    fn pieces(&self, v: &View, eye: Vec3, c: &Curve, family: u8, n: usize, out: &mut Vec<Part>) {
        let pts: Vec<Vec3> = if c.seg { (0..=80).map(|i| c.p[0].lerp(c.p[1], i as f32 / 80.0)).collect() } else { c.p.clone() };
        let r = self.reach();
        let free: Vec<bool> = pts.iter().enumerate().map(|(i, p)| { let o = c.out.as_ref().map_or(Vec3::ZERO, |o| if c.seg { o[0] } else { o[i] }); self.seen(eye, *p + o * r * 0.004 + (eye - *p).normalize() * r * 0.004, r * 0.006) }).collect();
        let ring = c.round && pts[0].distance(*pts.last().unwrap()) < 1e-3;
        let mut i = 0;
        let mut runs: Vec<(usize, usize, bool)> = vec![];
        while i < pts.len() { let mut j = i; while j + 1 < pts.len() && free[j + 1] == free[i] { j += 1; } runs.push((i, j, free[i])); i = j + 1; }
        // Specks that come from rounding go to their neighbour.
        let least = (pts.len() / 26).max(2);
        for k in 0..runs.len() { if runs[k].1 - runs[k].0 < least && runs.len() > 1 { let b = if k > 0 { runs[k - 1].2 } else { runs[k + 1].2 }; runs[k].2 = b; } }
        let mut all: Vec<(usize, usize, bool)> = vec![];
        for r in runs { match all.last_mut() { Some(l) if l.2 == r.2 => l.1 = r.1, _ => all.push(r) } }
        // A round line starts somewhere; the two ends belong together.
        if ring && all.len() > 2 && all[0].2 == all.last().unwrap().2 { let a = all.remove(0); let l = all.last_mut().unwrap(); l.1 = pts.len() - 1 + a.1; }
        for (a, b, f) in all {
            let q: Vec<Vec3> = (a..=(b + 1).min(if ring { b + 1 } else { pts.len() - 1 })).map(|i| pts[if i >= pts.len() { (i + 1) % pts.len() } else { i }]).collect();
            if q.len() < 2 { continue; }
            let whole = a == 0 && b + 1 >= pts.len();
            let k = Curve { p: if c.seg { vec![q[0], *q.last().unwrap()] } else { q }, round: c.round, seg: c.seg, out: None };
            let mut p = make_part(v, &k, if f { Need::Must } else { Need::Behind }, family, n, !(whole && ring), &pts);
            if let Line::Round(_, a, b) = &mut p.line && whole && ring { *a = 0.0; *b = TAU; }
            out.push(p);
        }
    }
}
/// A line in space. `out`: away from the surface, so that the surface itself doesn't hide it.
struct Curve { p: Vec<Vec3>, round: bool, seg: bool, out: Option<Vec<Vec3>> }
fn make(v: &View, c: &Curve, need: Need, family: u8, n: usize) -> Part { make_part(v, c, need, family, n, true, &c.p) }
fn make_part(v: &View, c: &Curve, need: Need, family: u8, n: usize, arc: bool, all: &[Vec3]) -> Part {
    let p: Vec<Vec2> = c.p.iter().map(|p| v.on(*p)).collect();
    let line = if c.seg { Line::Seg(p[0], p[1]) } else if c.round {
        let full: Vec<Vec2> = all.iter().map(|p| v.on(*p)).collect();
        match Ell::fit(&full) {
            Some(e) if e.ratio() > 0.02 => {
                let closed = c.p[0].distance(*c.p.last().unwrap()) < 1e-3;
                if closed || !arc && c.p.len() >= all.len() { Line::Round(e, 0.0, TAU) } else {
                    // Follows the turn so that it goes the short way between neighbours.
                    let mut t = e.when(p[0]); let from = t;
                    for q in &p[1..] { let n = e.when(*q); t += (n - t + PI).rem_euclid(TAU) - PI; }
                    Line::Round(e, from, t)
                }
            }
            _ => { let (a, b) = far(&p); Line::Seg(a, b) }
        }
    } else { Line::Path(p) };
    Part { line, need, family, of: n as u16 }
}
fn far(p: &[Vec2]) -> (Vec2, Vec2) { let c = p[0]; let a = *p.iter().max_by(|a, b| a.distance(c).total_cmp(&b.distance(c))).unwrap(); (a, *p.iter().max_by(|x, y| x.distance(a).total_cmp(&y.distance(a))).unwrap()) }

pub fn ring(c: Vec3, x: Vec3, y: Vec3, n: usize) -> Vec<Vec3> { (0..=n).map(|i| { let t = i as f32 / n as f32 * TAU; c + x * t.cos() + y * t.sin() }).collect() }
/// A belt on a ball: the circle where a plane cuts it. `n` points along the axis, `h` how far up (-1..1).
pub fn belt(r: f32, n: Vec3, h: f32) -> Vec<Vec3> { let n = n.normalize(); let x = n.any_orthonormal_vector(); let y = n.cross(x); let k = (1.0 - h * h).max(0.0).sqrt() * r; ring(n * h * r, x * k, y * k, 72) }

impl Shape {
    pub fn outer(&self) -> Vec<Vec3> {
        match self {
            Shape::Box(h) => (0..8).map(|i| corner(*h, i)).collect(),
            Shape::Drum(a, b, h) => (0..12).flat_map(|i| { let t = i as f32 / 12.0 * TAU; [vec3(a * t.cos(), -h, a * t.sin()), vec3(b * t.cos(), *h, b * t.sin())] }).collect(),
            Shape::Prism(o, h) => o.iter().flat_map(|p| [p.extend(-h), p.extend(*h)]).collect(),
            Shape::Ball(r) => [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z].map(|v| v * *r).to_vec(),
            Shape::Mesh(t) => t.iter().map(|t| t[0]).collect(),
        }
    }
    /// Triangles, with a normal at each corner.
    pub fn mesh(&self) -> Vec<[Vec3; 6]> {
        let quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, n: [Vec3; 4]| [[a, b, c, n[0], n[1], n[2]], [a, c, d, n[0], n[2], n[3]]];
        match self {
            Shape::Box(h) => FACES.iter().flat_map(|(f, n)| { let c = f.map(|i| corner(*h, i)); quad(c[0], c[1], c[2], c[3], [*n; 4]) }).collect(),
            Shape::Drum(a, b, h) => {
                let n = 72;
                let slope = (a - b) / (2.0 * h);
                let mut o = vec![];
                for i in 0..n {
                    let (t, u) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU);
                    let (d, e) = (vec3(t.cos(), 0.0, t.sin()), vec3(u.cos(), 0.0, u.sin()));
                    let nn = |d: Vec3| (d + Vec3::Y * slope).normalize();
                    let (lo, hi) = (vec3(0.0, -h, 0.0), vec3(0.0, *h, 0.0));
                    o.extend(quad(lo + d * *a, hi + d * *b, hi + e * *b, lo + e * *a, [nn(d), nn(d), nn(e), nn(e)]));
                    if *b > 0.0 { o.push([hi, hi + e * *b, hi + d * *b, Vec3::Y, Vec3::Y, Vec3::Y]); }
                    if *a > 0.0 { o.push([lo, lo + d * *a, lo + e * *a, -Vec3::Y, -Vec3::Y, -Vec3::Y]); }
                }
                o
            }
            Shape::Prism(o, h) => {
                let n = o.len(); let mut v: Vec<[Vec3; 6]> = (0..n).flat_map(|i| { let (a, b) = (o[i], o[(i + 1) % n]); let m = side(o, i); quad(a.extend(-h), b.extend(-h), b.extend(*h), a.extend(*h), [m; 4]) }).collect();
                for t in ears(o) { for (z, m) in [(*h, Vec3::Z), (-h, Vec3::NEG_Z)] { v.push([o[t[0]].extend(z), o[t[1]].extend(z), o[t[2]].extend(z), m, m, m]); } }
                v
            }
            Shape::Ball(r) => {
                let (n, m) = (48, 28);
                let p = |i: usize, j: usize| { let (t, f) = (i as f32 / n as f32 * TAU, j as f32 / m as f32 * PI); vec3(t.cos() * f.sin(), f.cos(), t.sin() * f.sin()) };
                (0..m).flat_map(|j| (0..n).flat_map(move |i| { let q = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)]; quad(q[0] * *r, q[1] * *r, q[2] * *r, q[3] * *r, q) })).collect()
            }
            Shape::Mesh(t) => t.to_vec(),
        }
    }
}
/// Which way the side after corner `i` of an outline faces.
fn side(o: &[Vec2], i: usize) -> Vec3 { let d = o[(i + 1) % o.len()] - o[i]; vec3(d.y, -d.x, 0.0).normalize_or_zero() }
/// Cuts an outline into triangles.
fn ears(o: &[Vec2]) -> Vec<[usize; 3]> {
    let mut v: Vec<usize> = (0..o.len()).collect(); let mut t = vec![];
    let x = |a: usize, b: usize, c: usize| (o[b] - o[a]).perp_dot(o[c] - o[a]);
    while v.len() > 2 { let n = v.len(); let Some(i) = (0..n).find(|i| { let (a, b, c) = (v[(i + n - 1) % n], v[*i], v[(i + 1) % n]); x(a, b, c) > 1e-9 && v.iter().all(|p| [a, b, c].contains(p) || x(a, b, *p) < 0.0 || x(b, c, *p) < 0.0 || x(c, a, *p) < 0.0) }) else { break }; t.push([v[(i + n - 1) % n], v[i], v[(i + 1) % n]]); v.remove(i); }
    t
}
fn within(o: &[Vec2], p: Vec2) -> bool { let mut c = false; for i in 0..o.len() { let (a, b) = (o[i], o[(i + 1) % o.len()]); if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) { c = !c; } } c }
fn corner(h: Vec3, i: usize) -> Vec3 { vec3(if i & 1 == 0 { -h.x } else { h.x }, if i & 2 == 0 { -h.y } else { h.y }, if i & 4 == 0 { -h.z } else { h.z }) }
const FACES: [([usize; 4], Vec3); 6] = [([4, 5, 7, 6], Vec3::Z), ([1, 0, 2, 3], Vec3::NEG_Z), ([5, 1, 3, 7], Vec3::X), ([0, 4, 6, 2], Vec3::NEG_X), ([6, 7, 3, 2], Vec3::Y), ([0, 1, 5, 4], Vec3::NEG_Y)];
/// The two corners of each edge, the two faces that meet there, and which way it runs.
const EDGES: [(usize, usize, usize, usize, u8); 12] = [(0, 1, 1, 5, 1), (2, 3, 1, 4, 1), (4, 5, 0, 5, 1), (6, 7, 0, 4, 1), (0, 2, 1, 3, 2), (1, 3, 1, 2, 2), (4, 6, 0, 3, 2), (5, 7, 0, 2, 2), (0, 4, 3, 5, 3), (1, 5, 2, 5, 3), (2, 6, 3, 4, 3), (3, 7, 2, 4, 3)];

impl Solid {
    /// Its lines: edges, rims and the outline that the eye sees. With whether they lie on the far side.
    fn curves(&self, eye: Vec3) -> Vec<(Curve, bool, u8)> {
        let e = self.put.inverse().transform_point3(eye);
        let to = |p: Vec3| self.put.transform_point3(p);
        let dir = |p: Vec3| self.put.transform_vector3(p).normalize_or_zero();
        let seg = |a: Vec3, b: Vec3, o: Vec3| Curve { p: vec![to(a), to(b)], round: false, seg: true, out: Some(vec![dir(o)]) };
        match &self.shape {
            Shape::Box(h) => {
                let front = |f: usize| { let (c, n) = &FACES[f]; (e - corner(*h, c[0])).dot(*n) > 0.0 };
                EDGES.iter().map(|&(a, b, f, g, k)| (seg(corner(*h, a), corner(*h, b), FACES[f].1 + FACES[g].1), !front(f) && !front(g), k)).collect()
            }
            &Shape::Drum(a, b, h) => {
                let mut o = vec![];
                let s = a - b;
                // Where the surface turns away from the eye.
                let k = a - s * (e.y + h) / (2.0 * h);
                let flat = vec2(e.x, e.z).length();
                let outline = (flat > k.abs()).then(|| { let m = e.z.atan2(e.x); let w = (k / flat).acos(); (m, w) });
                for (r, y, up) in [(a, -h, -1.0f32), (b, h, 1.0)] {
                    if r <= 1e-4 { continue; }
                    let open = (e.y - y) * up > 0.0;
                    let p = |t: f32| vec3(r * t.cos(), y, r * t.sin());
                    let out = |t: f32| dir(vec3(t.cos(), up, t.sin()));
                    let arc = |from: f32, to_: f32| { let n = 72; let v: Vec<f32> = (0..=n).map(|i| from + (to_ - from) * i as f32 / n as f32).collect(); Curve { p: v.iter().map(|t| to(p(*t))).collect(), round: true, seg: false, out: Some(v.iter().map(|t| out(*t)).collect()) } };
                    match outline { Some((m, w)) if !open => { o.push((arc(m - w, m + w), false, 0)); o.push((arc(m + w, m - w + TAU), true, 0)); } _ => o.push((arc(0.0, TAU), !open && outline.is_none(), 0)) }
                }
                if let Some((m, w)) = outline { for t in [m - w, m + w] { let d = vec3(t.cos(), 0.0, t.sin()); o.push((seg(d * a - Vec3::Y * h, d * b + Vec3::Y * h, d), false, 1)); } }
                o
            }
            Shape::Ball(r) => {
                let d = e.length();
                let n = e / d;
                let (c, k) = (n * r * r / d, r * (1.0 - r * r / (d * d)).max(0.0).sqrt());
                let x = n.any_orthonormal_vector(); let y = n.cross(x);
                let p = ring(c, x * k, y * k, 72);
                vec![(Curve { out: Some(p.iter().map(|q| dir(*q)).collect()), p: p.into_iter().map(to).collect(), round: true, seg: false }, false, 0)]
            }
            Shape::Prism(o, h) => {
                let n = o.len(); let mut v = vec![];
                let front = |i: usize| (e - o[i].extend(0.0)).dot(side(o, i)) > 0.0;
                for i in 0..n {
                    let j = (i + 1) % n; let k = (i + n - 1) % n; let d = (o[j] - o[i]).abs(); let f = if d.y < 1e-3 { 1 } else if d.x < 1e-3 { 2 } else { 0 };
                    // A bend that is hardly one is drawn as part of a curve.
                    if side(o, k).dot(side(o, i)) < 0.97 { v.push((seg(o[i].extend(-h), o[i].extend(*h), side(o, k) + side(o, i)), !front(i) && !front(k), 3)); }
                    for z in [-1.0f32, 1.0] { v.push((seg(o[i].extend(z * h), o[j].extend(z * h), side(o, i) + Vec3::Z * z), !front(i) && (e.z * z) < *h, f)); }
                }
                v
            }
            Shape::Mesh(_) => vec![],
        }
    }
    /// How far away a ray meets it.
    pub fn hit(&self, eye: Vec3, dir: Vec3) -> Option<f32> {
        let inv = self.put.inverse();
        let (o, d) = (inv.transform_point3(eye), inv.transform_vector3(dir));
        let mut best = f32::MAX;
        match &self.shape {
            Shape::Box(h) => { let (a, b) = ((-*h - o) / d, (*h - o) / d); let (lo, hi) = (a.min(b).max_element(), a.max(b).min_element()); if lo <= hi && lo > 0.0 { best = lo; } }
            Shape::Ball(r) => { let (a, b, c) = (d.dot(d), o.dot(d), o.dot(o) - r * r); let q = b * b - a * c; if q >= 0.0 { let t = (-b - q.sqrt()) / a; if t > 0.0 { best = t; } } }
            &Shape::Drum(ra, rb, h) => {
                for (r, y) in [(ra, -h), (rb, h)] { let t = (y - o.y) / d.y; if t > 0.0 && vec2(o.x + d.x * t, o.z + d.z * t).length() <= r { best = best.min(t); } }
                let k = (rb - ra) / (2.0 * h); let r0 = ra + k * (o.y + h);
                let (a, b, c) = (d.x * d.x + d.z * d.z - k * k * d.y * d.y, o.x * d.x + o.z * d.z - k * r0 * d.y, o.x * o.x + o.z * o.z - r0 * r0);
                let q = b * b - a * c;
                if q >= 0.0 && a.abs() > 1e-9 { for s in [-1.0, 1.0] { let t = (-b + s * q.sqrt()) / a; let y = o.y + d.y * t; if t > 0.0 && y.abs() <= h { best = best.min(t); } } }
            }
            Shape::Prism(v, h) => {
                for z in [-h, *h] { let t = (z - o.z) / d.z; if t > 1e-4 && t < best && within(v, (o + d * t).truncate()) { best = t; } }
                for i in 0..v.len() { let m = side(v, i); let k = d.dot(m); if k.abs() < 1e-9 { continue; } let t = (v[i].extend(0.0) - o).dot(m) / k; if t <= 1e-4 || t >= best { continue; } let p = o + d * t; let (a, l) = (v[i], v[(i + 1) % v.len()] - v[i]); let u = (p.truncate() - a).dot(l) / l.length_squared(); if p.z.abs() <= *h && (0.0..=1.0).contains(&u) { best = t; } }
            }
            Shape::Mesh(t) => for [a, b, c, ..] in t.iter() {
                let (e1, e2) = (*b - *a, *c - *a); let p = d.cross(e2); let det = e1.dot(p); if det.abs() < 1e-12 { continue; }
                let s = (o - *a) / det; let u = s.dot(p); if !(0.0..=1.0).contains(&u) { continue; }
                let q = s.cross(e1); let v = d.dot(q); if v < 0.0 || u + v > 1.0 { continue; }
                let t = e2.dot(q); if t > 1e-4 { best = best.min(t); }
            },
        }
        (best < f32::MAX).then_some(best)
    }
}

/// How bright each part of a picture is, for the lessons on light.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Light { pub dir: Vec3, pub fill: f32, /// 0: smooth. Otherwise that many even steps.
    pub steps: u8, /// A shadow on the ground at this height.
    pub floor: Option<f32> }
impl Default for Light { fn default() -> Self { Self { dir: vec3(-0.5, 0.9, 0.62), fill: 0.54, steps: 0, floor: None } } }

/// A picture of the model, on nothing. Drawn on the processor; it is small and only drawn when something moved.
pub fn picture(m: &Model, v: &View, light: &Light, w: usize, h: usize) -> Vec<u8> {
    // Twice as fine, then made smaller, for smooth edges.
    let (ww, hh) = (w * 2, h * 2);
    let mut z = vec![f32::MAX; ww * hh];
    let mut col = vec![[0f32; 3]; ww * hh];
    // For drawing from, the light stands behind the left shoulder, wherever one looks from.
    let l = if light.floor.is_none() && light.steps == 0 { let (r, u, f) = v.cam.axes(); (u * 0.72 - r * 0.42 - f * 0.62).normalize() } else { light.dir.normalize() };
    let eye = v.cam.eye();
    let shade = |n: Vec3, p: Vec3, tone: [f32; 3]| {
        let n = if n.dot(eye - p) < 0.0 { -n } else { n };
        let d = n.dot(l).max(0.0);
        // The sky lights from above, the ground sends a little back.
        let mut k = light.fill * (0.72 + 0.28 * n.y) + d * (1.0 - light.fill) * 1.04;
        if light.steps > 0 { let s = light.steps as f32; k = ((k * s).floor() + 0.5).min(s - 0.5) / s; }
        tone.map(|c| c * k)
    };
    let mut put = |t: [Vec3; 6], tone: [f32; 3]| {
        let s: [Vec3; 3] = [0, 1, 2].map(|i| { let q = v.on(t[i]) * 2.0; vec3(q.x, q.y, 1.0 / v.depth(t[i]).max(0.05)) });
        let area = (s[1] - s[0]).truncate().perp_dot((s[2] - s[0]).truncate());
        if area.abs() < 1e-6 { return; }
        let (lo, hi) = bounds(s.iter().map(|s| s.truncate()));
        let (x0, x1, y0, y1) = (lo.x.floor().max(0.0) as usize, (hi.x.ceil().max(0.0) as usize).min(ww), lo.y.floor().max(0.0) as usize, (hi.y.ceil().max(0.0) as usize).min(hh));
        for y in y0..y1 { let (x0, x1) = span(&[s[0].truncate(), s[1].truncate(), s[2].truncate()], y as f32 + 0.5, x0, x1); for x in x0..x1 {
            let p = vec2(x as f32 + 0.5, y as f32 + 0.5);
            let b = [0, 1, 2].map(|i| { let (a, c) = (s[(i + 1) % 3].truncate(), s[(i + 2) % 3].truncate()); (c - a).perp_dot(p - a) / area });
            if b.iter().any(|b| *b < -1e-4) { continue; }
            let q = b[0] * s[0].z + b[1] * s[1].z + b[2] * s[2].z;
            let i = y * ww + x;
            if 1.0 / q >= z[i] { continue; }
            z[i] = 1.0 / q;
            let k = [0, 1, 2].map(|i| b[i] * s[i].z / q);
            let n = (t[3] * k[0] + t[4] * k[1] + t[5] * k[2]).normalize_or_zero();
            col[i] = shade(n, t[0] * k[0] + t[1] * k[1] + t[2] * k[2], tone);
        } }
    };
    let mut shadow: Vec<[Vec3; 3]> = vec![];
    for s in &m.solids {
        let nm = glam::Mat3::from_mat4(s.put).inverse().transpose();
        for t in s.shape.mesh() {
            let q = [0, 1, 2].map(|i| s.put.transform_point3(t[i]));
            put([q[0], q[1], q[2], (nm * t[3]).normalize_or_zero(), (nm * t[4]).normalize_or_zero(), (nm * t[5]).normalize_or_zero()], s.tone);
            if let Some(f) = light.floor { shadow.push(q.map(|p| p - l * ((p.y - f) / l.y.max(0.05)))); }
        }
    }
    let mut dark = vec![false; if shadow.is_empty() { 0 } else { ww * hh }];
    for t in shadow {
        let s = t.map(|p| (v.on(p) * 2.0, v.depth(p)));
        let area = (s[1].0 - s[0].0).perp_dot(s[2].0 - s[0].0);
        if area.abs() < 1e-6 { continue; }
        let (lo, hi) = bounds(s.iter().map(|s| s.0));
        for y in lo.y.floor().max(0.0) as usize..(hi.y.ceil().max(0.0) as usize).min(hh) { let (x0, x1) = span(&[s[0].0, s[1].0, s[2].0], y as f32 + 0.5, lo.x.floor().max(0.0) as usize, (hi.x.ceil().max(0.0) as usize).min(ww)); for x in x0..x1 {
            let i = y * ww + x;
            if dark[i] || z[i] < f32::MAX { continue; }
            let p = vec2(x as f32 + 0.5, y as f32 + 0.5);
            if [0, 1, 2].iter().all(|i| (s[(i + 2) % 3].0 - s[(i + 1) % 3].0).perp_dot(p - s[(i + 1) % 3].0) / area >= -1e-4) { dark[i] = true; }
        } }
    }
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h { for x in 0..w {
        let (mut c, mut n, mut d) = ([0f32; 3], 0.0f32, 0.0f32);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { let i = (y * 2 + dy) * ww + x * 2 + dx; if z[i] < f32::MAX { n += 1.0; for k in 0..3 { c[k] += col[i][k]; } } else if !dark.is_empty() && dark[i] { d += 1.0; } }
        let o = (y * w + x) * 4;
        let a = n / 4.0 + d / 4.0 * SHADOW_A;
        if a <= 0.0 { continue; }
        for k in 0..3 { out[o + k] = (((c[k] / 4.0 + d / 4.0 * SHADOW_A * SHADOW[k]) / a).clamp(0.0, 1.0) * 255.0) as u8; }
        out[o + 3] = (a * 255.0) as u8;
    } }
    out
}
/// The part of a row that a triangle covers.
pub fn span(t: &[Vec2; 3], y: f32, lo: usize, hi: usize) -> (usize, usize) {
    let (mut a, mut b) = (f32::MAX, f32::MIN);
    for i in 0..3 { let (p, q) = (t[i], t[(i + 1) % 3]); if (p.y - y) * (q.y - y) <= 0.0 { let x = if (q.y - p.y).abs() < 1e-6 { a = a.min(p.x.min(q.x)); b = b.max(p.x.max(q.x)); continue } else { p.x + (q.x - p.x) * (y - p.y) / (q.y - p.y) }; a = a.min(x); b = b.max(x); } }
    if a > b { return (0, 0); }
    (((a - 1.0).max(0.0) as usize).max(lo), ((b + 2.0).max(0.0) as usize).min(hi))
}
const SHADOW: [f32; 3] = [0.16, 0.15, 0.18];
const SHADOW_A: f32 = 0.55;

#[cfg(test)]
mod tests {
    use super::*;
    fn views() -> Vec<View> { let mut o = vec![]; for y in 0..12 { for p in [-0.7, -0.3, 0.2, 0.5, 0.9] { o.push(View { cam: Cam { yaw: y as f32 * 0.53 + 0.2, pitch: p, ..Cam::default() }, at: vec2(500.0, 400.0), size: 300.0 }); } } o }
    #[test] fn a_box_has_nine_edges_to_see() { for v in views() { let p = Model::one(Shape::Box(vec3(1.0, 0.7, 0.8))).parts(&v); let n = p.iter().filter(|p| p.need == Need::Must).count(); assert_eq!(p.len(), 12); assert!(n == 9 || n == 7, "{n} {v:?}"); } }
    /// What the rays say has to agree with what the shape knows about itself.
    #[test] fn hidden_lines_agree() {
        for v in views() { for s in [Shape::Box(vec3(1.0, 0.7, 0.8)), Shape::Drum(0.8, 0.8, 1.0), Shape::Drum(0.9, 0.4, 0.8), Shape::Drum(1.0, 0.0, 0.9)] {
            let m = Model::one(s);
            let eye = v.cam.eye();
            for (c, behind, _) in m.solids[0].curves(eye) {
                let mut p = vec![]; m.pieces(&v, eye, &c, 0, 0, &mut p);
                let len = |n: Need| p.iter().filter(|p| p.need == n).map(|p| super::super::geo::long(&p.line.points())).sum::<f32>();
                let (a, b) = (len(Need::Must), len(Need::Behind));
                if a + b < 20.0 { continue; }
                assert!(if behind { b > a * 2.5 } else { a > b * 2.5 }, "{:?} {v:?} behind {behind}: {a} {b}", m.solids[0].shape);
            }
        } }
    }
    /// The outline touches the rims: a side of a drum ends on both ellipses.
    #[test] fn sides_touch_the_rims() {
        for v in views() {
            let p = Model::one(Shape::Drum(0.8, 0.5, 1.0)).parts(&v);
            let rims: Vec<Ell> = p.iter().filter_map(|p| if let Line::Round(e, ..) = p.line { Some(e) } else { None }).collect();
            for q in &p { if let Line::Seg(a, b) = q.line && q.family == 1 { for x in [a, b] { let d = rims.iter().map(|e| e.off(x).abs()).fold(f32::MAX, f32::min); assert!(d < 1.0, "{d}"); } } }
        }
    }
}
