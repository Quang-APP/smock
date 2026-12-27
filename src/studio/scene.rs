//! Perspective: a horizon with its vanishing points, strokes that follow them, and simple solids to
//! draw over. All of it lies in one space: where the vanishing points are says how the eye looks at the
//! solids. Lengths there are counted in heights of the eye above the ground.
use super::*;
use glam::Vec3;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Solid { Cube, Cylinder, Cone, Ball, Wedge }
impl Solid { pub const ALL: [Solid; 5] = [Solid::Cube, Solid::Cylinder, Solid::Cone, Solid::Ball, Solid::Wedge]; }

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Block {
    pub id: u32,
    pub solid: Solid,
    /// The middle of its underside: to the right, above the ground, into the distance.
    pub at: [f32; 3],
    pub size: [f32; 3],
    /// About the upright axis, then tipped forwards and sideways.
    pub turn: f32,
    pub tip: f32,
    pub roll: f32,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Scene {
    /// How many vanishing points: 1 to 3.
    pub points: u8,
    /// Left and right on the horizon, and the one of the uprights. With one point only the first counts.
    pub v: [[f32; 2]; 3],
    /// How far the eye is from the picture, for one point; with more of them they say it themselves.
    pub depth: f32,
    pub blocks: Vec<Block>,
    /// The solids lie on the paint, not below it.
    pub over: bool,
    /// Edges at the back are shown as well.
    pub through: bool,
    pub strength: f32,
}

/// The eye: where the solids' directions point to as seen by it.
#[derive(Clone, Copy, Debug)]
pub struct Eye { pub p: Vec2, pub f: f32, pub x: Vec3, pub y: Vec3, pub z: Vec3 }
const NEAR: f32 = 0.05;
impl Eye {
    fn turned(&self, w: Vec3) -> Vec3 { self.x * w.x + self.y * w.y + self.z * w.z }
    pub fn see(&self, w: Vec3) -> Option<Vec2> { let c = self.turned(w); (c.z > NEAR).then(|| self.p + vec2(c.x, c.y) * (self.f / c.z)) }
    /// The direction in which a point of the picture is looked at.
    pub fn ray(&self, q: Vec2) -> Vec3 { let d = Vec3::new(q.x - self.p.x, q.y - self.p.y, self.f); Vec3::new(d.dot(self.x), d.dot(self.y), d.dot(self.z)).normalize() }
    /// Where that look meets a level plane. The ground is at -1.
    pub fn level(&self, q: Vec2, y: f32) -> Option<Vec3> { let r = self.ray(q); let t = y / r.y; (t > 0.0 && t < 400.0).then(|| r * t) }
}
/// How far along a line one is closest to a look.
fn along(o: Vec3, d: Vec3, r: Vec3) -> Option<f32> { let (b, e, c) = (d.dot(r), r.dot(o), d.dot(o)); let k = 1.0 - b * b; (k > 1e-4).then(|| (b * e - c) / k) }

impl Block {
    pub fn axes(&self) -> [Vec3; 3] { let m = glam::Mat3::from_rotation_y(self.turn) * glam::Mat3::from_rotation_x(self.tip) * glam::Mat3::from_rotation_z(self.roll); [m.x_axis, m.y_axis, m.z_axis] }
    pub fn half(&self) -> Vec3 { Vec3::from(self.size) * 0.5 }
    pub fn mid(&self) -> Vec3 { Vec3::new(self.at[0], self.at[1] - 1.0 + self.size[1] * 0.5, self.at[2]) }
    fn put_mid(&mut self, m: Vec3) { self.at = [m.x, m.y + 1.0 - self.size[1] * 0.5, m.z]; }
}

impl Scene {
    pub fn new(size: Vec2, points: u8, over: bool) -> Self {
        let mut s = Self { points: 2, v: [[-0.36 * size.x, 0.42 * size.y], [1.36 * size.x, 0.42 * size.y], [0.5 * size.x, 2.6 * size.y]], depth: size.max_element() * 1.1, blocks: vec![], over, through: false, strength: 0.6 };
        if points != 2 { s.set_points(points, size); }
        s
    }
    pub fn p(&self, i: usize) -> Vec2 { self.v[i].into() }
    /// Along the horizon, and across it, downwards.
    pub fn level(&self) -> (Vec2, Vec2) { let d = if self.points == 1 { Vec2::X } else { let d = (self.p(1) - self.p(0)).normalize_or(Vec2::X); if d.x < 0.0 { -d } else { d } }; (d, vec2(-d.y, d.x)) }
    /// Keeps the look of things when their number changes.
    pub fn set_points(&mut self, n: u8, size: Vec2) {
        if n == self.points { return; }
        let e = self.eye(size);
        let (d, down) = self.level();
        let foot = if self.points == 1 { self.p(0) } else { self.foot(size) };
        if n == 1 { self.depth = (-(self.p(0) - foot).dot(self.p(1) - foot)).max(0.0).sqrt().max(size.x * 0.3); self.v[0] = foot.into(); }
        else if self.points == 1 { let w = self.depth.max(size.x * 0.3); self.v[0] = (e.p - d * w).into(); self.v[1] = (e.p + d * w).into(); }
        if n == 3 { self.v[2] = (foot + down * size.max_element() * 1.9).into(); }
        self.points = n;
        // The solids stay where they are seen; their sides follow the new points.
        let to = self.eye(size);
        for b in &mut self.blocks { let w = e.x * b.at[0] + e.z * b.at[2]; let k = vec2(w.dot(to.x), w.dot(to.z)); let l = vec2(b.at[0], b.at[2]).length() / k.length().max(1e-3); (b.at[0], b.at[2]) = (k.x * l, k.y * l); }
    }
    fn foot(&self, size: Vec2) -> Vec2 {
        let (a, b) = (self.p(0), self.p(1));
        let d = b - a;
        let k = (size * 0.5 - a).dot(d) / d.length_squared().max(1e-3);
        a + d * k.clamp(0.08, 0.92)
    }
    pub fn eye(&self, size: Vec2) -> Eye {
        let least = size.max_element() * 0.12;
        let (p, f) = match self.points {
            1 => (self.p(0), self.depth.max(least)),
            2 => { let p = self.foot(size); (p, (-(self.p(0) - p).dot(self.p(1) - p)).max(0.0).sqrt().max(least)) }
            _ => {
                // The point the eye looks at is where the three heights of the triangle meet.
                let (a, b, c) = (self.p(0), self.p(1), self.p(2));
                let foot = a + (b - a) * ((c - a).dot(b - a) / (b - a).length_squared().max(1e-3));
                let up = foot - c;
                let t = -(a - foot).dot(b - foot) / up.length_squared().max(1e-3);
                let p = foot - up * t.clamp(0.0, 0.95);
                (p, (-(a - p).dot(b - p)).max(0.0).sqrt().max(least))
            }
        };
        let to = |v: Vec2| Vec3::new(v.x - p.x, v.y - p.y, f).normalize();
        if self.points == 1 { return Eye { p, f, x: Vec3::X, y: -Vec3::Y, z: Vec3::Z }; }
        // Right-hand point: x, left-hand one: z; made square again where the points allow no such eye.
        let (l, r) = if self.p(0).x <= self.p(1).x { (0, 1) } else { (1, 0) };
        let x = to(self.p(r));
        let mut y = x.cross(to(self.p(l))).normalize_or(-Vec3::Y);
        if y.y > 0.0 { y = -y; }
        let z = { let z = x.cross(y); if z.dot(to(self.p(l))) < 0.0 { -z } else { z } };
        Eye { p, f, x, y, z }
    }
    /// The ways a line can go from a point.
    pub fn ways(&self, q: Vec2) -> Vec<(Vec2, usize)> {
        let (d, down) = self.level();
        let mut out: Vec<(Vec2, usize)> = (0..self.points as usize).filter_map(|i| (self.p(i) - q).try_normalize().map(|w| (w, i))).collect();
        if self.points == 1 { out.push((d, 3)); }
        if self.points < 3 { out.push((down, 4)); }
        out
    }
    /// The way that is closest to a direction.
    pub fn way(&self, q: Vec2, d: Vec2) -> Option<Vec2> { self.ways(q).into_iter().max_by(|a, b| a.0.dot(d).abs().total_cmp(&b.0.dot(d).abs())).map(|w| w.0) }
    /// Lines that run to a vanishing point, cut off at the picture's edge; the last number is how strong each one is.
    pub fn fan(&self, i: usize, size: Vec2, many: f32) -> Vec<(Vec2, Vec2, f32)> {
        use std::f32::consts::{PI, TAU};
        let q = self.p(i);
        let zero = self.level().0.to_angle();
        let wrap = |a: f32| (a + PI).rem_euclid(TAU) - PI;
        let inside = q.cmpge(Vec2::ZERO).all() && q.cmple(size).all();
        let mid = (size * 0.5 - q).to_angle();
        let (lo, hi) = if inside { (mid - PI, mid + PI) } else { [Vec2::ZERO, vec2(size.x, 0.0), size, vec2(0.0, size.y)].iter().map(|c| wrap((*c - q).to_angle() - mid)).fold((mid, mid), |(l, h), a| (l.min(mid + a), h.max(mid + a))) };
        let want = (hi - lo) / if inside { many * 2.4 } else { many };
        // Halves a quarter turn until the lines are close enough; the newest half of them fades in.
        let n = (std::f32::consts::FRAC_PI_2 / want.max(1e-4)).log2().max(0.0);
        let step = std::f32::consts::FRAC_PI_2 / 2f32.powf(n.ceil());
        let part = if n.fract() == 0.0 { 1.0 } else { n.fract() };
        let (a, b) = (((lo - zero) / step).ceil() as i32, ((hi - zero) / step).floor() as i32);
        (a..=b).filter(|k| !inside || k - a < (TAU / step).round() as i32).filter_map(|k| { let d = Vec2::from_angle(zero + k as f32 * step); let (s, e) = cut(q, d, size)?; Some((s, e, if k % 2 == 0 { 1.0 } else { part })) }).collect()
    }
}
/// The part of a ray that lies over the picture.
fn cut(q: Vec2, d: Vec2, size: Vec2) -> Option<(Vec2, Vec2)> {
    let (mut a, mut b) = (0.0f32, f32::MAX);
    for (o, v, s) in [(q.x, d.x, size.x), (q.y, d.y, size.y)] {
        if v.abs() < 1e-6 { if o < 0.0 || o > s { return None; } continue; }
        let (t0, t1) = ((0.0 - o) / v, (s - o) / v);
        a = a.max(t0.min(t1)); b = b.min(t0.max(t1));
    }
    (b > a + 1e-3 && b < f32::MAX).then(|| (q + d * a, q + d * b))
}

// ---- the solids as triangles and lines ----

/// A corner list with, for round sides, the direction each corner faces.
struct Face { v: Vec<usize>, round: Option<Vec<Vec3>> }
struct Body { v: Vec<Vec3>, faces: Vec<Face>, rings: Vec<Vec<Vec3>> }
fn body(s: Solid) -> Body {
    use std::f32::consts::{PI, TAU};
    let flat = |v: &[usize]| Face { v: v.to_vec(), round: None };
    match s {
        Solid::Cube => Body { v: (0..8).map(|i| Vec3::new(if i & 1 > 0 { 1.0 } else { -1.0 }, if i & 2 > 0 { 1.0 } else { -1.0 }, if i & 4 > 0 { 1.0 } else { -1.0 })).collect(), faces: [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]].iter().map(|f| flat(f)).collect(), rings: vec![] },
        // Rises towards the back.
        Solid::Wedge => Body { v: vec![Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.0, -1.0, -1.0), Vec3::new(1.0, -1.0, 1.0), Vec3::new(-1.0, -1.0, 1.0), Vec3::new(-1.0, 1.0, 1.0), Vec3::new(1.0, 1.0, 1.0)], faces: [&[0usize, 1, 2, 3][..], &[0, 1, 5, 4], &[2, 3, 4, 5], &[0, 3, 4], &[1, 2, 5]].iter().map(|f| flat(f)).collect(), rings: vec![] },
        Solid::Cylinder => {
            const N: usize = 48;
            let at = |i: usize| Vec2::from_angle(i as f32 / N as f32 * TAU);
            let v = (0..N * 2).map(|i| { let a = at(i % N); Vec3::new(a.x, if i < N { -1.0 } else { 1.0 }, a.y) }).collect();
            let mut faces: Vec<Face> = (0..N).map(|i| { let j = (i + 1) % N; let (a, b) = (at(i), at(j)); let (a, b) = (Vec3::new(a.x, 0.0, a.y), Vec3::new(b.x, 0.0, b.y)); Face { v: vec![i, j, j + N, i + N], round: Some(vec![a, b, b, a]) } }).collect();
            faces.push(Face { v: (0..N).collect(), round: None }); faces.push(Face { v: (N..N * 2).collect(), round: None });
            Body { v, faces, rings: vec![] }
        }
        Solid::Cone => {
            const N: usize = 48;
            let at = |i: usize| Vec2::from_angle(i as f32 / N as f32 * TAU);
            let mut v: Vec<Vec3> = (0..N).map(|i| { let a = at(i); Vec3::new(a.x, -1.0, a.y) }).collect();
            v.push(Vec3::Y);
            let side = |a: Vec2| Vec3::new(a.x, 0.5, a.y).normalize();
            let mut faces: Vec<Face> = (0..N).map(|i| { let j = (i + 1) % N; Face { v: vec![i, j, N], round: Some(vec![side(at(i)), side(at(j)), side((at(i) + at(j)).normalize())]) } }).collect();
            faces.push(Face { v: (0..N).collect(), round: None });
            Body { v, faces, rings: vec![] }
        }
        Solid::Ball => {
            const N: usize = 48; const M: usize = 24;
            let p = |i: usize, j: usize| { let (a, b) = (i as f32 / N as f32 * TAU, j as f32 / M as f32 * PI); Vec3::new(a.cos() * b.sin(), b.cos(), a.sin() * b.sin()) };
            let mut v = vec![Vec3::Y, -Vec3::Y];
            for j in 1..M { for i in 0..N { v.push(p(i, j)); } }
            let k = |i: usize, j: usize| if j == 0 { 0 } else if j == M { 1 } else { 2 + (j - 1) * N + i % N };
            let faces = (0..M).flat_map(|j| (0..N).map(move |i| (i, j))).map(|(i, j)| { let mut c = vec![k(i, j), k(i + 1, j), k(i + 1, j + 1), k(i, j + 1)]; c.dedup(); if c.first() == c.last() { c.pop(); } let r = c.iter().map(|c| v[*c]).collect(); Face { v: c, round: Some(r) } }).collect();
            let ring = |f: &dyn Fn(Vec2) -> Vec3| (0..=N).map(|i| f(Vec2::from_angle(i as f32 / N as f32 * TAU))).collect();
            Body { v: v.clone(), faces, rings: vec![ring(&|a| Vec3::new(a.x, 0.0, a.y)), ring(&|a| Vec3::new(a.x, a.y, 0.0)), ring(&|a| Vec3::new(0.0, a.y, a.x))] }
        }
    }
}
thread_local!(static BODIES: [Body; 5] = Solid::ALL.map(body));

/// Ready to be drawn: the corners as x, y, depth and colour, first the filled parts, then the edges at the back, then those in front.
#[derive(Default, PartialEq, Clone)]
pub struct Drawn { pub v: Vec<[f32; 7]>, pub fills: u32, pub hidden: u32 }
struct Pencil<'a> { eye: Eye, map: &'a dyn Fn(Vec2) -> Vec2, size: Vec2 }
impl Pencil<'_> {
    fn dot(&self, c: Vec3) -> (Vec2, f32) { ((self.map)(self.eye.p + vec2(c.x, c.y) * (self.eye.f / c.z)), 1.0 - NEAR / c.z) }
    fn out(&self, p: Vec2, d: f32, c: [f32; 4]) -> [f32; 7] { [p.x / self.size.x * 2.0 - 1.0, 1.0 - p.y / self.size.y * 2.0, d, c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]] }
    fn line(&self, out: &mut Vec<[f32; 7]>, mut a: Vec3, mut b: Vec3, wide: f32, c: [f32; 4]) {
        if a.z < NEAR && b.z < NEAR { return; }
        if a.z < NEAR { a = a.lerp(b, (NEAR * 1.01 - a.z) / (b.z - a.z)); } else if b.z < NEAR { b = b.lerp(a, (NEAR * 1.01 - b.z) / (a.z - b.z)); }
        // A little nearer than the sides they belong to.
        let ((p, d), (q, e)) = (self.dot(a), self.dot(b));
        let (d, e) = (1.0 - (1.0 - d) * 1.006, 1.0 - (1.0 - e) * 1.006);
        let along = (q - p).try_normalize().unwrap_or(Vec2::X) * wide * 0.5;
        let n = along.perp();
        let (p, q) = (p - along * 0.6, q + along * 0.6);
        let k = [self.out(p - n, d, c), self.out(p + n, d, c), self.out(q + n, e, c), self.out(q - n, e, c)];
        out.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
    }
}
/// `map`: from the picture to where it is drawn, in pixels; `grow`: a solid that has only just come.
pub fn draw(s: &Scene, size: Vec2, map: &dyn Fn(Vec2) -> Vec2, to: Vec2, wide: f32, grow: Option<(u32, f32)>) -> Drawn {
    let eye = s.eye(size);
    let pen = Pencil { eye, map, size: to };
    let (mut fills, mut hidden, mut front) = (vec![], vec![], vec![]);
    let light = Vec3::new(-0.48, -0.76, -0.44).normalize();
    let ink = [0.13, 0.13, 0.15];
    BODIES.with(|bodies| for b in &s.blocks {
        let k = grow.filter(|g| g.0 == b.id).map_or(1.0, |g| g.1);
        let body = &bodies[b.solid as usize];
        let ax = b.axes().map(|a| eye.turned(a));
        let h = b.half() * k;
        let mid = { let mut m = b.mid(); m.y -= b.size[1] * 0.5 * (1.0 - k); eye.turned(m) };
        let to = |p: Vec3| mid + ax[0] * p.x * h.x + ax[1] * p.y * h.y + ax[2] * p.z * h.z;
        let toward = |n: Vec3| (ax[0] * (n.x / h.x) + ax[1] * (n.y / h.y) + ax[2] * (n.z / h.z)).normalize();
        let v: Vec<Vec3> = body.v.iter().map(|p| to(*p)).collect();
        let tone = |n: Vec3| { let l = 0.50 + 0.44 * n.dot(light).max(0.0) + 0.08 * (-n.y).max(0.0); [l * 1.0, l * 0.995, l * 0.985, 1.0] };
        let mut edges: HashMap<(usize, usize), Vec<(Vec3, bool)>> = HashMap::new();
        for f in &body.faces {
            let c = f.v.iter().map(|i| v[*i]).sum::<Vec3>() / f.v.len() as f32;
            let mut n = (v[f.v[1]] - v[f.v[0]]).cross(v[f.v[2]] - v[f.v[0]]).normalize_or(Vec3::Z);
            if n.dot(c - mid) < 0.0 { n = -n; }
            let seen = n.dot(c) < 0.0;
            for i in 0..f.v.len() { let (x, y) = (f.v[i], f.v[(i + 1) % f.v.len()]); edges.entry((x.min(y), x.max(y))).or_default().push((n, seen)); }
            if !seen { continue; }
            // What is behind the eye is cut off.
            let all: Vec<(Vec3, [f32; 4])> = f.v.iter().enumerate().map(|(i, j)| (v[*j], tone(f.round.as_ref().map_or(n, |r| toward(r[i]))))).collect();
            let mut poly: Vec<(Vec3, [f32; 4])> = Vec::with_capacity(all.len() + 2);
            for i in 0..all.len() {
                let (a, b) = (all[i], all[(i + 1) % all.len()]);
                if a.0.z >= NEAR { poly.push(a); }
                if (a.0.z >= NEAR) != (b.0.z >= NEAR) { let t = (NEAR - a.0.z) / (b.0.z - a.0.z); poly.push((a.0.lerp(b.0, t).with_z(NEAR), a.1)); }
            }
            let p: Vec<[f32; 7]> = poly.iter().map(|(q, c)| { let (at, d) = pen.dot(*q); pen.out(at, d, *c) }).collect();
            for i in 2..p.len() { fills.extend([p[0], p[i - 1], p[i]]); }
        }
        for ((x, y), f) in &edges {
            let sharp = f.len() < 2 || f[0].0.dot(f[1].0) < 0.86;
            let seen = f.iter().any(|f| f.1);
            let outline = f.len() == 2 && f[0].1 != f[1].1;
            if !(sharp || outline) { continue; }
            if seen { pen.line(&mut front, v[*x], v[*y], wide * if outline { 1.5 } else { 1.0 }, [ink[0], ink[1], ink[2], 0.92]); }
            if s.through && !(seen && outline) { pen.line(&mut hidden, v[*x], v[*y], wide * 0.8, [ink[0], ink[1], ink[2], 0.3]); }
        }
        for r in &body.rings { for w in r.windows(2) {
            let (a, c) = (to(w[0]), to(w[1]));
            if toward(w[0]).dot(a) < 0.0 { pen.line(&mut front, a, c, wide * 0.7, [ink[0], ink[1], ink[2], 0.45]); } else if s.through { pen.line(&mut hidden, a, c, wide * 0.6, [ink[0], ink[1], ink[2], 0.18]); }
        } }
    });
    let (a, b) = (fills.len() as u32, hidden.len() as u32);
    fills.extend(hidden); fills.extend(front);
    Drawn { v: fills, fills: a, hidden: b }
}

// ---- in the hand ----

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part { Point(usize), Horizon, Body(u32), /// One side of the solid in hand: which axis, and which way.
    Side(usize, f32), /// Its turning, and the angle of the knob on it.
    Turn(f32) }
/// How the lines are used just now; kept with the file, but no step of the painting.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Guide { pub show: bool, pub snap: bool }
impl Default for Guide { fn default() -> Self { Self { show: true, snap: true } } }
/// A stroke that follows the lines: where it began, where it goes, and what came before that was clear.
pub struct Rail { from: Vec2, way: Option<Vec2>, held: Vec<crate::engine::brush::Touch> }

pub const HUES: [[u8; 3]; 3] = [[88, 160, 226], [232, 140, 78], [122, 188, 112]];

impl Studio {
    pub fn scene(&self) -> Option<&Rc<Scene>> { self.engine.state.scene.as_ref() }
    /// The ground is painted all over, so that nothing below it would be seen.
    pub(super) fn covered(&self) -> bool { self.has_model() || self.engine.state.layers.iter().any(|l| l.visible && l.opacity >= 1.0 && l.cels.iter().all(|c| matches!(c, crate::engine::pool::Cel::Solid([_, _, _, 255])))) }
    pub fn begin_scene(&mut self) {
        if self.scene().is_none() {
            let s = Scene::new(self.size(), 2, self.covered());
            self.engine.change("Perspective", |t| t.scene = Some(Rc::new(s)));
            self.guide = Guide::default();
            self.fit_scene(false);
        }
        if self.pane() == Pane::Model { self.set.pane = Pane::Both; }
    }
    pub fn drop_scene(&mut self) { self.block = None; self.engine.change("Remove perspective", |t| t.scene = None); self.go(Tool::Brush); }
    pub fn edit_scene(&mut self, label: &'static str, again: bool, f: impl FnOnce(&mut Scene)) {
        let Some(s) = self.scene() else { return };
        let mut n = (**s).clone();
        f(&mut n);
        if n != **self.scene().unwrap() { self.engine.adjust(label, again, |t| t.scene = Some(Rc::new(n))); }
    }
    /// Shows the picture together with its vanishing points.
    pub fn fit_scene(&mut self, all: bool) {
        let (Some(s), Some(a)) = (self.scene().cloned(), self.sheet_area) else { return };
        let size = self.size();
        let (mut lo, mut hi) = (Vec2::ZERO, size);
        for i in 0..(s.points as usize).min(if all { 3 } else { 2 }) { let q = s.p(i).clamp(-size * 2.5, size * 3.5); lo = lo.min(q); hi = hi.max(q); }
        let room = vec2(a[2] - 150.0 * self.scale, a[3] - 150.0 * self.scale).max(Vec2::splat(60.0));
        let z = (room / (hi - lo)).min_element();
        // `pan` is how far the picture's middle is from the middle of the view.
        let mut d = (size * 0.5 - (lo + hi) * 0.5) * z;
        if self.sheet.flip { d.x = -d.x; }
        let to = Sheet { pan: d + vec2(20.0, 10.0) * self.scale, zoom: z, angle: 0.0, flip: self.sheet.flip };
        self.sheet_to = Some((self.sheet, to, Instant::now()));
    }
    pub fn block_now(&self) -> Option<Block> { let id = self.block?; self.scene()?.blocks.iter().find(|b| b.id == id).copied() }
    pub fn edit_block(&mut self, label: &'static str, again: bool, f: impl FnOnce(&mut Block)) { if let Some(id) = self.block { self.edit_scene(label, again, |s| if let Some(b) = s.blocks.iter_mut().find(|b| b.id == id) { f(b); }); } }
    pub fn add_block(&mut self, solid: Solid) {
        let Some(s) = self.scene().cloned() else { return };
        let size = self.size();
        let eye = s.eye(size);
        let (_, down) = s.level();
        // In the middle of the ground that can be seen, beside what stands there already.
        let mid = self.sheet_area.map_or(size * 0.5, |a| self.to_sheet(vec2(a[0] + a[2] * 0.5, a[1] + a[3] * 0.5))).clamp(size * 0.2, size * 0.8);
        let hy = (s.p(0) - size * 0.5).dot(down);
        let deep = ((size.y * 0.5 - hy) * 0.55).max(size.y * 0.12);
        let q = mid + down * (hy + deep - (mid - size * 0.5).dot(down));
        let at = eye.level(q, -1.0).unwrap_or(eye.z * 4.0 + eye.x * 4.0 - Vec3::Y);
        let tall = size.y * 0.17 * eye.turned(at).z / eye.f;
        let mut at = Vec3::new(at.x, 0.0, at.z);
        let r = Vec3::new(eye.x.x, 0.0, eye.z.x);
        let r = Vec3::new(r.x, 0.0, r.z).normalize_or(Vec3::X) * tall * 1.5;
        let first = at;
        for k in [0.0f32, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0] { at = first + r * k; if !s.blocks.iter().any(|b| (Vec3::from(b.at) - at).length() < tall * 1.1) { break; } }
        let id = s.blocks.iter().map(|b| b.id).max().unwrap_or(0) + 1;
        let b = Block { id, solid, at: at.into(), size: [tall; 3], turn: 0.0, tip: 0.0, roll: 0.0 };
        self.edit_scene("Add solid", false, |s| s.blocks.push(b));
        (self.block, self.grown) = (Some(id), Some((id, Instant::now())));
    }
    pub fn copy_block(&mut self) {
        let (Some(b), Some(s)) = (self.block_now(), self.scene()) else { return };
        let id = s.blocks.iter().map(|b| b.id).max().unwrap_or(0) + 1;
        let x = b.axes()[0] * b.size[0] * 1.15;
        let n = Block { id, at: [b.at[0] + x.x, b.at[1], b.at[2] + x.z], ..b };
        self.edit_scene("Duplicate solid", false, |s| s.blocks.push(n));
        (self.block, self.grown) = (Some(id), Some((id, Instant::now())));
    }
    pub fn drop_block(&mut self) { if let Some(id) = self.block.take() { self.edit_scene("Remove solid", false, |s| s.blocks.retain(|b| b.id != id)); } }
    /// How far a new solid has grown: a moment past its size and back.
    pub fn growing(&mut self) -> Option<(u32, f32)> {
        let (id, t) = self.grown?;
        let u = t.elapsed().as_secs_f32() / 0.3;
        if u >= 1.0 || crate::ui::motion::calm() { self.grown = None; return None; }
        let v = u - 1.0;
        Some((id, (1.0 + 2.4 * v * v * v + 1.4 * v * v).max(0.02)))
    }
    /// The solids as they are seen in the window.
    pub fn solids(&mut self, area: [f32; 4]) -> Option<Drawn> {
        let grow = self.growing();
        let s = self.scene().filter(|s| !s.blocks.is_empty() && self.guide.show)?.clone();
        let m = self.sheet.matrix(area, self.size());
        let o = vec2(area[0], area[1]);
        Some(draw(&s, self.size(), &|q| m.transform_point2(q) - o, vec2(area[2], area[3]), 1.3 * self.scale, grow))
    }
    /// Turns the solids, or the lines, into a layer of the painting.
    pub fn scene_to_layer(&mut self, lines: bool) {
        let Some(s) = self.scene().cloned() else { return };
        let size = self.size();
        let (w, h) = (self.engine.state.w, self.engine.state.h);
        let wide = (size.max_element() / 640.0).max(1.0);
        let px = if lines {
            let mut m = tiny_skia::Pixmap::new(w, h).unwrap();
            for i in 0..s.points as usize { let [r, g, b] = HUES[i]; let mut p = tiny_skia::PathBuilder::new(); for (a, e, k) in s.fan(i, size, 14.0) { if k > 0.5 { p.move_to(a.x, a.y); p.line_to(e.x, e.y); } } let mut c = tiny_skia::Paint::default(); c.set_color_rgba8(r, g, b, 170); if let Some(p) = p.finish() { m.stroke_path(&p, &c, &tiny_skia::Stroke { width: wide, ..Default::default() }, Default::default(), None); } }
            if s.points > 0 { let (d, _) = s.level(); let q = s.p(0); let far = size.length() * 4.0; let mut p = tiny_skia::PathBuilder::new(); let (a, e) = (q - d * far, q + d * far); p.move_to(a.x, a.y); p.line_to(e.x, e.y); let mut c = tiny_skia::Paint::default(); c.set_color_rgba8(40, 40, 44, 220); if let Some(p) = p.finish() { m.stroke_path(&p, &c, &tiny_skia::Stroke { width: wide * 1.4, ..Default::default() }, Default::default(), None); } }
            m.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect::<Vec<u8>>()
        } else { self.view.solids_flat(&|x, y, tw, th| draw(&s, size, &|q| q - vec2(x, y), vec2(tw, th), wide * 1.2, None), w, h) };
        self.settle_down();
        let name = if lines { tr("Perspective lines") } else { tr("Solids") };
        self.paste(name, w, h, &px);
        self.go(Tool::Brush);
        self.guide.show = false;
        self.say(tr("Added as a new layer"));
    }

    /// The knobs of the solid in hand, in pixels of the window.
    pub fn knobs(&self) -> Vec<(Part, Vec2)> {
        let (Some(b), Some(s)) = (self.block_now(), self.scene()) else { return vec![] };
        let eye = s.eye(self.size());
        let (ax, h, mid) = (b.axes(), b.half(), b.mid());
        let held = if let hand::Drag::Scene { part, .. } = &self.hand.drag { Some(*part) } else { None };
        let mut out = vec![];
        for i in 0..3 {
            let mut k = if ax[i].dot(-mid) >= 0.0 { 1.0 } else { -1.0 };
            if i == 1 && b.tip.abs() + b.roll.abs() < 0.01 { k = 1.0; }
            if let Some(Part::Side(j, s)) = held && j == i { k = s; }
            if let Some(q) = eye.see(mid + ax[i] * h[i] * k) { out.push((Part::Side(i, k), self.from_sheet(q))); }
        }
        let a = if let Some(Part::Turn(a)) = held { a } else { self.knob_angle(&b) };
        if let Some(q) = eye.see(self.on_ring(&b, a + b.turn)) { out.push((Part::Turn(a), self.from_sheet(q))); }
        out
    }
    /// The corner of the underside that is closest to the eye.
    fn knob_angle(&self, b: &Block) -> f32 { let c = b.mid(); let look = vec2(-c.x, -c.z).to_angle(); let q = std::f32::consts::FRAC_PI_2; ((-look - b.turn - q * 0.5) / q).round() * q + q * 0.5 }
    /// A place on the ring around a solid. Angles run as the solid turns.
    pub fn on_ring(&self, b: &Block, a: f32) -> Vec3 { let r = vec2(b.size[0], b.size[2]).length() * 0.5 * 1.22; let c = b.mid(); Vec3::new(c.x + a.cos() * r, b.at[1] - 1.0, c.z - a.sin() * r) }
    /// Vanishing points that are out of view: where at the edge a sign stands for each.
    pub fn signs(&self) -> Vec<(usize, Vec2, Vec2)> {
        let (Some(s), Some(a)) = (self.scene(), self.sheet_area) else { return vec![] };
        let m = 26.0 * self.scale;
        let top = 74.0 * self.scale;
        let (lo, hi) = (vec2(a[0] + m + 58.0 * self.scale, a[1] + top), vec2(a[0] + a[2] - m, a[1] + a[3] - m));
        if hi.x < lo.x || hi.y < lo.y { return vec![]; }
        (0..s.points as usize).filter_map(|i| {
            let q = self.from_sheet(s.p(i));
            let inside = q.x > a[0] + 6.0 && q.y > a[1] + 6.0 && q.x < a[0] + a[2] - 6.0 && q.y < a[1] + a[3] - 6.0;
            if inside { return None; }
            let c = q.clamp(lo, hi);
            Some((i, c, (q - c).normalize_or(Vec2::X)))
        }).collect()
    }
    pub fn part_at(&self, at: Vec2) -> Option<Part> {
        let s = self.scene()?;
        let near = |q: Vec2, r: f32| q.distance(at) < r * self.scale;
        if let Some(k) = self.knobs().into_iter().filter(|k| near(k.1, 11.0)).min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at))) { return Some(k.0); }
        if let Some(i) = (0..s.points as usize).find(|i| near(self.from_sheet(s.p(*i)), 14.0)) { return Some(Part::Point(i)); }
        if let Some(id) = self.block_at(self.to_sheet(at)) { return Some(Part::Body(id)); }
        let (_, down) = s.level();
        ((self.to_sheet(at) - s.p(0)).dot(down).abs() * self.sheet.zoom < 8.0 * self.scale).then_some(Part::Horizon)
    }
    /// The nearest solid under a point of the picture.
    fn block_at(&self, q: Vec2) -> Option<u32> {
        let s = self.scene()?;
        let eye = s.eye(self.size());
        BODIES.with(|bodies| s.blocks.iter().filter_map(|b| {
            let (ax, h, mid) = (b.axes(), b.half(), b.mid());
            let v: Option<Vec<Vec2>> = bodies[b.solid as usize].v.iter().map(|p| eye.see(mid + ax[0] * p.x * h.x + ax[1] * p.y * h.y + ax[2] * p.z * h.z)).collect();
            let v = v?;
            let hit = bodies[b.solid as usize].faces.iter().any(|f| { let c = f.v.iter().map(|i| v[*i]).collect::<Vec<_>>(); let mut inn = false; for i in 0..c.len() { let (a, b) = (c[i], c[(i + 1) % c.len()]); if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x { inn = !inn; } } inn });
            hit.then(|| (b.id, eye.turned(mid).z))
        }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|b| b.0))
    }

    pub(super) fn press_scene(&mut self, at: Vec2) {
        if self.scene().is_none() { self.begin_scene(); return; }
        if self.signs().iter().any(|s| s.1.distance(at) < 18.0 * self.scale) { self.fit_scene(true); return; }
        match self.part_at(at) {
            Some(p) => { if let Part::Body(id) = p { self.block = Some(id); } else if matches!(p, Part::Point(_) | Part::Horizon) { self.block = None; } self.hand.drag = hand::Drag::Scene { part: p, from: self.scene().unwrap().clone(), at: self.to_sheet(at), again: false }; }
            None => { if self.block.take().is_none() { self.hand.drag = hand::Drag::Pan; } }
        }
    }
    pub(super) fn drag_scene(&mut self, part: Part, from: &Rc<Scene>, start: Vec2, at: Vec2, again: bool) -> bool {
        let now = self.to_sheet(at);
        let by = now - start;
        let (size, m) = (self.size(), self.hand.mods);
        let eye = from.eye(size);
        let mut n = (**from).clone();
        let label = match part {
            Part::Point(i) => {
                let q = from.p(i) + by;
                let (d, down) = from.level();
                if i == 2 { n.v[2] = q.into(); }
                else if from.points == 1 || m.shift { n.v[i] = q.into(); }
                else {
                    // Along the horizon alone; up and down all of it goes along.
                    let up = down * by.dot(down);
                    for v in &mut n.v[..2] { *v = (Vec2::from(*v) + up).into(); }
                    n.v[i] = (Vec2::from(n.v[i]) + d * by.dot(d)).into();
                    if from.points == 3 { n.v[2] = (Vec2::from(n.v[2]) + up).into(); }
                }
                if n.points > 1 && (n.p(1) - n.p(0)).length() < size.max_element() * 0.15 { return again; }
                "Move vanishing point"
            }
            Part::Horizon => { let (_, down) = from.level(); let up = down * by.dot(down); for v in &mut n.v { *v = (Vec2::from(*v) + up).into(); } "Move horizon" }
            _ => {
                let Some(id) = self.block else { return again };
                let Some(b) = n.blocks.iter_mut().find(|b| b.id == id) else { return again };
                let (ax, h, mid) = (b.axes(), b.half(), b.mid());
                let ray = eye.ray(now);
                match part {
                    Part::Body(_) if m.shift => { let (Some(s), Some(s0)) = (along(mid, Vec3::Y, ray), along(mid, Vec3::Y, eye.ray(start))) else { return again }; b.at[1] = (b.at[1] + s - s0).clamp(-20.0, 20.0); if b.at[1].abs() < 0.03 * b.size[1] { b.at[1] = 0.0; } }
                    Part::Body(_) => {
                        let y = b.at[1] - 1.0;
                        if y.abs() < 0.04 { return again; }
                        let foot = Vec3::new(b.at[0], y, b.at[2]);
                        let Some(q) = eye.see(foot) else { return again };
                        let (_, down) = from.level();
                        let mut q = q + by;
                        // Never over the horizon, where the ground ends.
                        let room = (q - from.p(0)).dot(down) * -y.signum();
                        let least = size.y * 0.012;
                        if room < least { q += down * (least - room) * -y.signum(); }
                        let Some(p) = eye.level(q, y) else { return again };
                        (b.at[0], b.at[2]) = (p.x, p.z);
                    }
                    Part::Side(i, k) => {
                        let (Some(s), Some(s0)) = (along(mid, ax[i] * k, ray), along(mid, ax[i] * k, eye.ray(start))) else { return again };
                        let l = (h[i] * 2.0 + s - s0).clamp(0.02, 200.0);
                        let even = m.shift != (b.solid == Solid::Ball);
                        let foot = b.at;
                        if even { let r = l / b.size[i]; for v in &mut b.size { *v = (*v * r).clamp(0.02, 200.0); } b.at = foot; }
                        else { b.size[i] = l; b.put_mid(mid + ax[i] * k * (l - h[i] * 2.0) * 0.5); }
                    }
                    Part::Turn(_) => {
                        let Some(p) = eye.level(now, b.at[1] - 1.0) else { return again };
                        let Some(p0) = eye.level(start, b.at[1] - 1.0) else { return again };
                        let ang = |p: Vec3| -vec2(p.x - mid.x, p.z - mid.z).to_angle();
                        let a = b.turn + ang(p) - ang(p0);
                        let k = std::f32::consts::PI / 12.0;
                        b.turn = if m.shift { (a / k).round() * k } else { a };
                    }
                    _ => {}
                }
                match part { Part::Body(_) => "Move solid", Part::Turn(_) => "Turn solid", _ => "Resize solid" }
            }
        };
        if self.scene().is_none_or(|s| **s == n) { return again; }
        self.engine.adjust(label, again, |t| t.scene = Some(Rc::new(n)));
        true
    }

    /// Whether strokes follow the lines just now.
    pub fn on_rails(&self) -> bool { self.guide.snap && self.guide.show && self.scene().is_some() && !self.hand.mods.ctrl }
    pub(super) fn rail_begin(&mut self, at: Vec2) { self.hand.rail = self.on_rails().then(|| Rail { from: self.to_sheet(at), way: None, held: vec![] }); }
    /// Puts a touch of the pen on its line. While it is not clear yet which line is meant, it waits.
    pub(super) fn rail(&mut self, t: crate::engine::brush::Touch) {
        let Some(mut r) = self.hand.rail.take() else { self.hand.touches.push(t); return };
        let p = self.to_sheet(t.at);
        if r.way.is_none() && self.from_sheet(r.from).distance(t.at) > 5.0 * self.scale { r.way = self.scene().and_then(|s| s.way(r.from, (p - r.from).normalize_or(Vec2::X))); }
        r.held.push(t);
        if let Some(w) = r.way { for t in std::mem::take(&mut r.held) { let p = self.to_sheet(t.at); let q = r.from + w * (p - r.from).dot(w); let at = self.from_sheet(q); self.hand.touches.push(crate::engine::brush::Touch { at, ..t }); } }
        self.hand.rail = Some(r);
    }
    pub(super) fn rail_end(&mut self) { if let Some(r) = self.hand.rail.take() && r.way.is_none() && let Some(t) = r.held.into_iter().next() { self.hand.touches.push(t); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The solids' edges run to the very points that were set.
    #[test]
    fn eye_and_points_agree() {
        let size = vec2(1000.0, 800.0);
        for n in 1..=3u8 {
            let mut s = Scene::new(size, n, false);
            if n == 2 { s.v[0] = [-300.0, 380.0]; s.v[1] = [1500.0, 300.0]; }
            let e = s.eye(size);
            assert!((e.x.length() - 1.0).abs() < 1e-3 && e.x.dot(e.y).abs() < 1e-3 && e.z.dot(e.y).abs() < 2e-3, "{n}: {e:?}");
            let far = |d: Vec3| e.see(d * 1e5 - Vec3::Y).unwrap();
            if n == 1 { assert!(far(Vec3::Z).distance(s.p(0)) < 1.0); }
            else { assert!(far(Vec3::X).distance(s.p(1)) < 3.0, "{n} {:?}", far(Vec3::X)); assert!(far(Vec3::Z).distance(s.p(0)) < 3.0, "{n} {:?}", far(Vec3::Z)); }
            if n == 3 { assert!(e.see(-Vec3::Y * 1e5).unwrap().distance(s.p(2)) < 8.0); }
            // A place on the ground is found again.
            let q = vec2(520.0, 700.0);
            let g = e.level(q, -1.0).unwrap();
            assert!((g.y + 1.0).abs() < 1e-3 && e.see(g).unwrap().distance(q) < 0.05);
        }
    }
    #[test]
    fn strokes_find_their_way() {
        let s = Scene::new(vec2(1000.0, 1000.0), 2, false);
        let q = vec2(500.0, 800.0);
        assert!(s.way(q, vec2(0.05, 1.0).normalize()).unwrap().x.abs() < 1e-3);
        let w = s.way(q, vec2(1.0, -0.3).normalize()).unwrap();
        assert!((q + w * ((s.v[1][0] - q.x) / w.x)).distance(s.p(1)) < 0.1);
    }
    #[test]
    fn draws_every_solid() {
        let size = vec2(800.0, 600.0);
        let mut s = Scene::new(size, 2, false);
        s.through = true;
        for (i, k) in Solid::ALL.into_iter().enumerate() { s.blocks.push(Block { id: i as u32, solid: k, at: [3.0 + i as f32, 0.0, 4.0], size: [1.0; 3], turn: 0.3, tip: 0.1, roll: 0.0 }); }
        let d = draw(&s, size, &|q| q, size, 1.0, None);
        assert!(d.fills > 300 && d.hidden > 0 && d.v.iter().flatten().all(|v| v.is_finite()));
        // The eye inside a solid must not break anything.
        s.blocks[0].at = [0.0, 0.0, 0.0]; s.blocks[0].size = [4.0; 3];
        assert!(draw(&s, size, &|q| q, size, 1.0, None).v.iter().flatten().all(|v| v.is_finite()));
    }
}
