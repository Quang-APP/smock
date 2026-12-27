//! Rooms and streets seen from one pair of eyes: what is there, and which lines a right drawing of it has.
//! All of it is worked out in space first (metres, the eye at nought) and then put on the page.
use super::{drills::{Form, Page, PAGE}, geo::*, judge::Aim, plan::{Bag, Two}, solid::*};
use glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Part of a picture: a face with its tone (0 paper, 1 dark), with or without its outline; or only a line.
#[derive(Clone, PartialEq, Debug)]
pub struct Flat { pub p: Vec<Vec2>, pub tone: f32, pub edge: f32 }
/// Things of a page that are given and not drawn by the person.
#[derive(Clone, Default)]
pub struct Set {
    pub flats: Vec<Flat>,
    /// Dots that say how far something goes.
    pub marks: Vec<Vec2>,
    pub vps: Vec<Vec2>,
    /// The height of the eyes, from here to there.
    pub level: Option<(f32, f32, f32)>,
    /// Shown with the result: where lines meet, how it is worked out.
    pub after: Vec<Vec<Vec2>>,
    pub say: Vec<Two>,
}

/// An eye. x goes right, y up, z away; nought is the eye itself. `f`: how many units of the page a thing as large
/// as its distance takes. `look`: how far up it looks.
#[derive(Clone, Copy, Debug)]
pub struct Eye { pub view: View, pub f: f32 }
impl Eye {
    pub fn new(f: f32, at: Vec2, look: f32) -> Self { let fov = 1.0f32; Self { f, view: View { cam: Cam { yaw: 0.0, pitch: -look, dist: 1.0, fov }, at, size: f * (fov * 0.5).tan() } } }
    pub fn w(&self, p: Vec3) -> Vec3 { self.view.cam.eye() + vec3(p.x, p.y, -p.z) }
    pub fn on(&self, p: Vec3) -> Vec2 { self.view.on(self.w(p)) }
    pub fn deep(&self, p: Vec3) -> f32 { self.view.depth(self.w(p)) }
    /// Where all lines meet that run this way.
    pub fn vp(&self, d: Vec3) -> Vec2 { self.on(d.normalize() * 1e5) }
    pub fn level(&self) -> f32 { self.vp(Vec3::Z).y }
    /// A face in space on the page, cut off just in front of the eye.
    pub fn face(&self, p: &[Vec3]) -> Vec<Vec2> {
        let near = 0.12; let n = p.len(); let mut o = vec![];
        for i in 0..n { let (a, b) = (p[i], p[(i + 1) % n]); let (x, y) = (self.deep(a) - near, self.deep(b) - near); if x >= 0.0 { o.push(self.on(a)); } if (x < 0.0) != (y < 0.0) { o.push(self.on(a.lerp(b, x / (x - y)))); } }
        o
    }
}
pub fn way(turn: f32) -> Vec3 { vec3(turn.sin(), 0.0, turn.cos()) }
/// Cuts a face to a rectangle of the page.
pub fn cut(p: &[Vec2], lo: Vec2, hi: Vec2) -> Vec<Vec2> {
    let mut v = p.to_vec();
    for s in 0..4 { let d = |q: Vec2| match s { 0 => q.x - lo.x, 1 => hi.x - q.x, 2 => q.y - lo.y, _ => hi.y - q.y }; let n = v.len(); let mut o = vec![]; for i in 0..n { let (a, b) = (v[i], v[(i + 1) % n]); let (x, y) = (d(a), d(b)); if x >= 0.0 { o.push(a); } if (x < 0.0) != (y < 0.0) { o.push(a.lerp(b, x / (x - y))); } } v = o; }
    v
}
/// The part of a straight line inside a rectangle.
pub fn cut_line(a: Vec2, b: Vec2, lo: Vec2, hi: Vec2) -> Option<(Vec2, Vec2)> {
    let (mut u, mut v) = (0f32, 1f32); let d = b - a;
    for (p, q) in [(-d.x, a.x - lo.x), (d.x, hi.x - a.x), (-d.y, a.y - lo.y), (d.y, hi.y - a.y)] { if p.abs() < 1e-6 { if q < 0.0 { return None; } } else { let r = q / p; if p < 0.0 { u = u.max(r); } else { v = v.min(r); } } }
    (u < v).then(|| (a + d * u, a + d * v))
}

/// A box that stands: the middle of its foot, half its size, how far it is turned.
#[derive(Clone, Copy, Debug)]
pub struct Block { pub at: Vec3, pub half: Vec3, pub turn: f32, pub tone: f32 }
impl Block {
    pub fn new(at: Vec3, half: Vec3, turn: f32) -> Self { Self { at, half, turn, tone: 0.0 } }
    pub fn tone(self, tone: f32) -> Self { Self { tone, ..self } }
    fn axes(&self) -> (Vec3, Vec3) { (vec3(self.turn.cos(), 0.0, -self.turn.sin()), way(self.turn)) }
    /// A corner: each of x, z is -1 or 1, y 0 or 1.
    pub fn corner(&self, x: f32, y: f32, z: f32) -> Vec3 { let (e, d) = self.axes(); self.at + e * self.half.x * x + d * self.half.z * z + Vec3::Y * self.half.y * 2.0 * y }
    pub fn solid(&self, e: &Eye) -> (Shape, Mat4) { let (x, z) = self.axes(); let c = e.w(self.at + Vec3::Y * self.half.y); let (x, z) = (vec3(x.x, 0.0, -x.z), vec3(z.x, 0.0, -z.z)); (Shape::Box(self.half), Mat4::from_cols(x.extend(0.0), Vec4::Y, (-z).extend(0.0), c.extend(1.0))) }
    /// The faces turned to the eye, with a tone each: light from above and left.
    pub fn faces(&self, e: &Eye, edge: f32) -> Vec<Flat> {
        let c = |x, y, z| self.corner(x, y, z); let (ex, ez) = self.axes(); let mid = self.at + Vec3::Y * self.half.y;
        let l = vec3(-0.45, 0.8, -0.4).normalize();
        [([c(-1., 1., -1.), c(1., 1., -1.), c(1., 1., 1.), c(-1., 1., 1.)], Vec3::Y, self.half.y), ([c(-1., 0., -1.), c(1., 0., -1.), c(1., 0., 1.), c(-1., 0., 1.)], -Vec3::Y, self.half.y), ([c(1., 0., -1.), c(1., 1., -1.), c(1., 1., 1.), c(1., 0., 1.)], ex, self.half.x), ([c(-1., 0., -1.), c(-1., 1., -1.), c(-1., 1., 1.), c(-1., 0., 1.)], -ex, self.half.x), ([c(-1., 0., 1.), c(1., 0., 1.), c(1., 1., 1.), c(-1., 1., 1.)], ez, self.half.z), ([c(-1., 0., -1.), c(1., 0., -1.), c(1., 1., -1.), c(-1., 1., -1.)], -ez, self.half.z)]
            .into_iter().filter(|(_, n, h)| (mid + *n * *h).dot(*n) < 0.0).map(|(p, n, _)| Flat { p: e.face(&p), tone: (0.34 - 0.27 * n.dot(l) + self.tone).clamp(0.04, 0.9), edge }).collect()
    }
}
/// Several boxes as a picture, the far ones first.
pub fn blocks(e: &Eye, b: &[Block], edge: f32) -> Vec<Flat> { let mut v = b.to_vec(); v.sort_by(|a, b| (b.at.length()).total_cmp(&a.at.length())); v.iter().flat_map(|b| b.faces(e, edge)).collect() }
/// The lines of boxes that stand together. Family 1 and 2 run away, 3 goes up, 0 runs across.
pub fn lines(e: &Eye, b: &[Block]) -> Vec<Part> {
    let mut m = Model::default(); for b in b { let (s, p) = b.solid(e); m = m.with(s, p); }
    let mut v = super::drills::parts(&m, &e.view);
    for p in &mut v { let t = b.get(p.of as usize).map_or(0.0, |b| b.turn); let flat = |t: f32| t.sin().abs() < 1e-3 || t.cos().abs() < 1e-3 && false; p.family = match p.family { 2 => 3, 1 => if flat(t) { 0 } else { 1 }, 3 => 2, f => f }; }
    v
}
/// A person as two outlines: body and head.
pub fn pawn(foot: Vec2, h: f32) -> Vec<Vec<Vec2>> {
    let s = |x: f32, y: f32| foot + vec2(x, -y) * h;
    let r = bezier(s(0.0, 0.76), s(0.13, 0.76), s(0.13, 0.62), s(0.105, 0.42), 14); let mut body = r.clone(); body.push(s(0.075, 0.0)); body.push(s(-0.075, 0.0)); body.extend(r.iter().rev().map(|p| vec2(2.0 * foot.x - p.x, p.y))); body.push(body[0]);
    vec![body, Ell::circle(s(0.0, 0.885), h * 0.115).all()]
}
fn man(foot: Vec2, h: f32, tone: f32) -> Vec<Flat> { pawn(foot, h).into_iter().map(|p| Flat { p, tone, edge: 1.0 }).collect() }

fn must(a: Vec2, b: Vec2, family: u8) -> Part { Part { line: Line::Seg(a, b), need: Need::Must, family, of: 0 } }
fn may(a: Vec2, b: Vec2) -> Part { Part { line: Line::Seg(a, b), need: Need::Behind, family: 0, of: 0 } }
fn edge(a: Vec2, b: Vec2) -> Flat { Flat { p: vec![a, b], tone: 0.0, edge: 1.0 } }
fn inside(v: impl IntoIterator<Item = Vec2>, lo: Vec2, hi: Vec2) -> bool { v.into_iter().all(|p| p.x > lo.x && p.x < hi.x && p.y > lo.y && p.y < hi.y) }
fn meet(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Vec2 { let (u, v) = (b - a, d - c); a + u * ((c - a).perp_dot(v) / u.perp_dot(v)) }
const AWAY: Two = Two("This one runs to the vanishing point", "Nét này chạy về điểm tụ");
const UP: Two = Two("Upright lines stay upright", "Nét đứng thì cứ thẳng đứng");
const ACROSS: Two = Two("This side faces you: it stays level", "Mặt này quay thẳng về bạn: nét vẫn nằm ngang");
const HELP: Two = Two("A light helper line first", "Một nét phụ thật nhẹ trước");

/// The page for a drill of this stage. `None`: another kind of drill.
pub fn page(kind: &str, b: &Bag, r: &mut Rng) -> Option<Page> {
    let mut p = Page::default();
    match kind {
        "toward" => {
            let n = b.num("n", 8.0) as usize; let two = b.num("vp", 1.0) > 1.5;
            let y = r.to(330.0, 470.0);
            let vps = if two { vec![vec2(r.to(24.0, 60.0), y), vec2(r.to(1140.0, 1176.0), y)] } else { vec![vec2(r.to(380.0, 820.0), y)] };
            let mut from: Vec<Vec2> = vec![];
            if two {
                // Upright edges of boxes that stand around: from each end one line to either side.
                let m = n.div_ceil(4); let gap = 700.0 / m as f32;
                for i in 0..m { let x = 250.0 + (i as f32 + 0.5) * gap + r.to(-20.0, 20.0); let (t, u) = match i % 3 { 0 => (y - r.to(170.0, 230.0), y + r.to(140.0, 220.0)), 1 => (y + r.to(80.0, 110.0), y + r.to(210.0, 280.0)), _ => (y - r.to(230.0, 280.0), y - r.to(80.0, 110.0)) }; p.set.flats.push(edge(vec2(x, t), vec2(x, u))); from.push(vec2(x, t)); from.push(vec2(x, u)); }
                for f in &from { for v in &vps { let l = f.distance(*v); p.aims.push(Aim::Toward(*f, *v, (l * 0.4).clamp(120.0, 230.0))); } }
            } else {
                let mut tries = 0;
                while from.len() < n { tries += 1; let q = vec2(r.to(70.0, 1130.0), r.to(60.0, 740.0)); if tries < 4000 && (q.distance(vps[0]) < 300.0 || (q.y - y).abs() < 36.0 || from.iter().any(|f| f.distance(q) < 130.0 - tries as f32 * 0.03 || turn(*f - vps[0], q - vps[0]).abs() < 9.0)) { continue; } from.push(q); }
                for f in &from { p.aims.push(Aim::Toward(*f, vps[0], (f.distance(vps[0]) * 0.62).clamp(150.0, 420.0))); }
            }
            p.set.vps = vps; p.set.level = Some((y, 20.0, 1180.0));
        }
        "level" | "meet" => {
            let n = b.num("n", 4.0) as usize;
            for i in 0..n {
                let (lo, hi) = (vec2(if i % 2 == 0 { 24.0 } else { 612.0 }, if i / 2 == 0 { 20.0 } else { 410.0 }), vec2(if i % 2 == 0 { 588.0 } else { 1176.0 }, if i / 2 == 0 { 390.0 } else { 780.0 }));
                let mut best = None;
                for _ in 0..300 { if let Some(c) = cell(kind == "meet", lo, hi, i, r) { best = Some(c); break; } }
                let (flats, aim, after) = best?;
                p.set.flats.extend(flats); p.aims.push(aim); p.set.after.extend(after);
                p.set.flats.push(Flat { p: vec![lo, vec2(hi.x, lo.y), hi, vec2(lo.x, hi.y), lo], tone: 0.0, edge: 0.3 });
            }
        }
        "wheel" => { for i in 0..b.num("n", 4.0) as usize { let c = vec2(if i % 2 == 0 { 310.0 } else { 890.0 }, if b.num("n", 4.0) < 3.0 { 400.0 } else if i / 2 == 0 { 215.0 } else { 595.0 }); loop {
            // A square in space with its middle found, and the real circle that touches it.
            let floor = i % 3 == 2; let e = Eye::new(620.0, vec2(600.0, 400.0), 0.0); let t = r.to(0.25, 1.15) * r.sign(); let s = if floor { r.to(0.5, 0.75) } else { r.to(0.5, 0.65) };
            let (x, y) = if floor { (way(t), way(t + PI * 0.5)) } else { (way(t + PI * 0.5), Vec3::Y) };
            let o = vec3((c.x - 600.0) / 620.0 * 3.0, if floor { r.to(-1.6, -0.9) } else { (400.0 - c.y) / 620.0 * 3.0 }, 3.0);
            let q = |u: f32, v: f32| e.on(o + (x * u + y * v) * s);
            let ring: Vec<Vec2> = (0..72).map(|i| { let a = i as f32 / 72.0 * TAU; q(a.cos(), a.sin()) }).collect(); let Some(l) = Ell::fit(&ring) else { continue };
            let d = c - l.c; let sq = [q(-1., -1.), q(1., -1.), q(1., 1.), q(-1., 1.)].map(|p| p + d);
            if l.ratio() < 0.24 || l.a < 75.0 || !inside(sq, c - vec2(270.0, 182.0), c + vec2(270.0, 182.0)) { continue; }
            let m = [sq[0], sq[1], sq[2], sq[3], sq[0]]; p.set.flats.push(Flat { p: m.to_vec(), tone: 0.1, edge: 1.0 });
            let g = |a: Vec2, z: Vec2| Flat { p: vec![a + d, z + d], tone: 0.0, edge: 0.35 };
            p.set.flats.extend([g(q(-1., -1.), q(1., 1.)), g(q(-1., 1.), q(1., -1.)), g(q(-1., 0.), q(1., 0.)), g(q(0., -1.), q(0., 1.))]);
            for z in [q(-1., 0.), q(1., 0.), q(0., -1.), q(0., 1.)] { p.set.marks.push(z + d); }
            p.aims.push(Aim::Wheel(Ell { c: l.c + d, ..l })); break;
        } } }
        "people" => {
            let n = b.num("n", 5.0) as usize; let h = r.to(1.55, 1.7);
            // Seen from a chair, standing, or from a wall.
            let up = match b.text("from", "any") { "stand" => h * 0.94, "low" => 0.95, "high" => r.to(2.6, 3.4), _ => [h * 0.94, 0.95, 2.8][r.below(3)] };
            let e = Eye::new(760.0, vec2(600.0, if up > 2.0 { 170.0 } else { 330.0 }), 0.0);
            let y = e.level(); p.set.level = Some((y, 0.0, 1200.0));
            let one = |q: Vec3| { let f = e.on(q); (f, f.y - e.on(q + Vec3::Y * h).y) };
            let near = vec3(r.to(-1.9, -1.3) * r.sign(), -up, r.to(3.0, 3.4)); let (f, k) = one(near); p.set.flats.extend(man(f, k, 0.42));
            let mut have = vec![(f, k)]; let mut tries = 0;
            while p.aims.len() < n { tries += 1; if tries > 6000 { break; } let q = vec3(r.to(-4.5, 4.5), -up, r.to(3.2, 13.0)); let (f, k) = one(q); if !inside([f, f - Vec2::Y * k], vec2(60.0, 40.0), vec2(1140.0, 760.0)) || have.iter().any(|h| (h.0.x - f.x).abs() < 95.0 || (h.1 / k - 1.0).abs() < 0.12) { continue; } have.push((f, k)); p.aims.push(Aim::Tall(f, f - Vec2::Y * k)); p.set.after.extend(pawn(f, k)); }
        }
        "place" => { for _ in 0..400 { let mut q = Page::default(); if place(b.text("shape", "front"), b, r, &mut q).is_some() { return Some(q); } } return None; }
        _ => return None,
    }
    Some(p)
}

/// A small picture to look for the height of the eyes or the vanishing point in.
fn cell(meet_: bool, lo: Vec2, hi: Vec2, i: usize, r: &mut Rng) -> Option<(Vec<Flat>, Aim, Vec<Vec<Vec2>>)> {
    let up = if meet_ { r.to(1.1, 2.2) } else { [0.7, 1.6, 2.6, 4.0][(i + r.below(2)) % 4] * r.to(0.9, 1.1) };
    let c = (lo + hi) * 0.5; let f = r.to(330.0, 420.0);
    let at = vec2(if meet_ { r.to(lo.x + 130.0, hi.x - 130.0) } else { c.x }, r.to(lo.y + 70.0, lo.y + 200.0));
    let e = Eye::new(f, at, 0.0);
    let (a, z) = (lo + 14.0, hi - 14.0);
    let mut flats = vec![]; let mut after = vec![]; let vp = e.vp(Vec3::Z);
    let keep = |v: Vec<Flat>| -> Vec<Flat> { v.into_iter().map(|q| if q.p.len() > 2 { Flat { p: cut(&q.p, lo, hi), ..q } } else { q }).collect() };
    if meet_ {
        let kind = (i + r.below(2)) % 3;
        match kind {
            // A road with a fence.
            0 => { let (x, w) = (r.to(-1.5, 0.5), r.to(2.0, 3.0)); let g = |x: f32, z: f32| e.on(vec3(x, -up, z)); let far = 7.0; flats.push(Flat { p: cut(&e.face(&[vec3(x, -up, 0.2), vec3(x + w, -up, 0.2), vec3(x + w, -up, far), vec3(x, -up, far)]), lo, hi), tone: 0.14, edge: 1.0 }); let s = x - 0.5; for j in 0..5 { let z = 1.8 + j as f32 * 1.2; let (p, q) = (g(s, z), e.on(vec3(s, 0.9 - up, z))); if let Some((p, q)) = cut_line(p, q, lo, hi) { flats.push(edge(p, q)); } } for h in [0.45, 0.9] { let (p, q) = (e.on(vec3(s, h - up, 0.5)), e.on(vec3(s, h - up, far))); if let Some((p, q)) = cut_line(p, q, lo, hi) { flats.push(edge(p, q)); after.push(vec![p, vp]); } } for x in [x, x + w] { if let Some((p, _)) = cut_line(g(x, 0.3), g(x, 9.0), lo, hi) { after.push(vec![p, vp]); } } }
            // Boxes that face us.
            1 => { let mut have: Vec<Block> = vec![]; for j in 0..3 { let half = vec3(r.to(0.3, 0.6), r.to(0.25, 0.8), r.to(0.5, 1.1)); let b = Block::new(vec3([-1.5, 1.4, 0.1][j] + r.to(-0.3, 0.3), -up, r.to(2.6, 4.4)), half, 0.0); have.push(b); } for b in &have { for (x, y) in [(-1., 1.), (1., 1.), (if b.at.x > 0.0 { -1. } else { 1. }, 0.)] { let q = e.on(b.corner(x, y, -1.)); if !inside([q], a, z) { return None; } after.push(vec![q, vp]); } } flats.extend(blocks(&e, &have, 1.0)); if flats.iter().any(|f| !inside(f.p.iter().copied(), a, z)) { return None; } }
            // A room without its back wall drawn to the point: floor boards.
            _ => { let (w, h, d) = (r.to(1.4, 2.0), 2.6, r.to(3.4, 4.6)); let x = r.to(-0.6, 0.6); let k = |x: f32, y: f32, z: f32| vec3(x, y - up, z); let (l, q) = (x - w, x + w); let side = |v: [Vec3; 4], t: f32| Flat { p: cut(&e.face(&v), lo, hi), tone: t, edge: 1.0 }; flats.push(side([k(l, 0., 0.2), k(q, 0., 0.2), k(q, 0., d), k(l, 0., d)], 0.12)); flats.push(side([k(l, 0., 0.2), k(l, h, 0.2), k(l, h, d), k(l, 0., d)], 0.24)); flats.push(side([k(q, 0., 0.2), k(q, h, 0.2), k(q, h, d), k(q, 0., d)], 0.3)); flats.push(side([k(l, 0., d), k(q, 0., d), k(q, h, d), k(l, h, d)], 0.05)); if h < up + 0.3 { return None; } for (x, y) in [(l, 0.), (q, 0.), (l, h), (q, h)] { if let Some((p, _)) = cut_line(e.on(k(x, y, 0.4)), e.on(k(x, y, d)), lo, hi) { after.push(vec![p, vp]); } } for j in 1..4 { let x = l + (q - l) * j as f32 / 4.0; if let Some((p, t)) = cut_line(e.on(k(x, 0., 0.4)), e.on(k(x, 0., d)), lo, hi) { flats.push(Flat { edge: 0.5, ..edge(p, t) }); after.push(vec![p, vp]); } } }
        }
        if !inside([vp], lo + 60.0, hi - 60.0) { return None; }
        return Some((keep(flats), Aim::Find(vp, lo, hi), after));
    }
    let y = e.level(); let mut have: Vec<Block> = vec![];
    for j in 0..3 { let half = vec3(r.to(0.35, 0.6), r.to(0.3, 1.1), r.to(0.35, 0.6)); let t = if i % 2 == 0 { 0.0 } else { r.to(0.4, 1.1) }; have.push(Block::new(vec3([-1.7, 1.6, 0.0][j] * (0.9 + up * 0.12) + r.to(-0.2, 0.2), -up, 3.0 + up * 0.7 + [0.3, 0.0, 1.6][j] + r.to(0.0, 0.8)), half, t)); }
    let f = blocks(&e, &have, 1.0);
    if f.iter().any(|f| !inside(f.p.iter().copied(), a, z)) || y < lo.y + 30.0 || y > hi.y - 30.0 { return None; }
    // Two edges of the first box, followed until they meet.
    for b in &have[..2] { for (d, q) in [(way(b.turn), [b.corner(-1., 1., -1.), b.corner(1., 0., -1.), b.corner(1., 1., -1.)]), (way(b.turn + PI * 0.5), [b.corner(-1., 1., -1.), b.corner(-1., 0., -1.), b.corner(-1., 1., 1.)])] { if b.turn == 0.0 && d.z.abs() < 0.1 { continue; } let v = e.vp(d); for q in q { if let Some((s, t)) = cut_line(e.on(q), v, lo, hi) { after.push(vec![s, t]); } } } }
    flats.extend(f);
    Some((flats, Aim::Level(y, lo, hi), after))
}

/// One scene to finish, on the page itself.
fn place(shape: &str, b: &Bag, r: &mut Rng, p: &mut Page) -> Option<()> {
    let (lo, hi) = (vec2(30.0, 30.0), vec2(1170.0, 770.0));
    let mut parts: Vec<Part> = vec![]; let mut say: Vec<Two> = vec![];
    // Lines that run away may be drawn all the way as helper lines, too.
    let mut rays: Vec<Part> = vec![];
    match shape {
        "room" => {
            let (w, h, up) = (r.to(1.7, 2.6), r.to(2.5, 2.9), r.to(1.2, 1.7)); let x = r.to(-0.8, 0.8); let e = Eye::new(620.0, vec2(600.0 - x * 60.0, r.to(330.0, 430.0)), 0.0);
            let d = r.to(4.6, 5.6); let k = |a: f32, y: f32, z: f32| vec3(x + w * a, h * y - up, z);
            let back = [k(-1., 0., d), k(1., 0., d), k(1., 1., d), k(-1., 1., d)].map(|q| e.on(q)); if !inside(back, vec2(280.0, 170.0), vec2(920.0, 640.0)) { return None; }
            let vp = e.vp(Vec3::Z);
            p.set.flats.push(Flat { p: back.to_vec(), tone: 0.07, edge: 1.0 });
            p.set.flats.push(Flat { p: vec![lo, vec2(hi.x, lo.y), hi, vec2(lo.x, hi.y), lo], tone: 0.0, edge: 0.5 });
            for q in back { let (_, z) = cut_line(q, vp + (q - vp) * 9.0, lo, hi)?; parts.push(must(q, z, 1)); say.push(AWAY); }
            // A door on one side: how far along the floor and how high is given.
            if b.on("door") { let s = if back[0].x > 380.0 || back[1].x > 820.0 { -1.0 } else { 1.0 }; let (z0, z1) = (3.1, 3.95); let (a0, a1, t0, t1) = (e.on(k(s, 0., z0)), e.on(k(s, 0., z1)), e.on(k(s, 0.76, z0)), e.on(k(s, 0.76, z1))); if !inside([a0, a1, t0, t1], lo + 20.0, hi - 20.0) || a0.distance(a1) < 60.0 { return None; } p.set.marks.extend([a0, a1, t0]); for (u, v, f, t) in [(a0, t0, 3, UP), (t0, t1, 1, AWAY), (a1, t1, 3, UP)] { parts.push(must(u, v, f)); say.push(t); } rays.push(may(t0, vp)); }
            for q in back { rays.push(may(cut_line(q, vp + (q - vp) * 9.0, lo, hi)?.1, vp)); }
            p.set.vps = vec![vp]; p.set.level = Some((vp.y, back[3].x.min(vp.x), back[1].x.max(vp.x)));
        }
        "front" | "stand" => {
            let n = b.num("n", 3.0) as usize; let up = r.to(1.3, 1.9); let e = Eye::new(640.0, vec2(r.to(420.0, 780.0), r.to(330.0, 420.0)), 0.0); let vp = e.vp(Vec3::Z);
            let mut have: Vec<(Vec2, Vec2)> = vec![];
            for i in 0..n {
                let mut ok = false;
                for _ in 0..200 {
                    let hang = shape == "front" && i % 3 == 1; let half = vec3(r.to(0.35, 0.7), r.to(0.25, 0.6), r.to(0.4, 0.8)); let half = if hang { vec3(half.x, half.y * 0.75, half.z) } else { half }; let bl = Block::new(vec3(r.to(-2.4, 2.4), if hang { r.to(0.25, 0.6) } else { -up }, r.to(3.2, 4.4)), half, 0.0);
                    let l = lines(&e, &[bl]); let all: Vec<Vec2> = l.iter().filter(|q| q.need == Need::Must).flat_map(|q| q.line.points()).collect(); let (a, z) = bounds(all.iter().copied());
                    if !inside(all.iter().copied(), lo + 10.0, hi - 10.0) || (z - a).min_element() < 100.0 || have.iter().any(|h| a.x < h.1.x + 40.0 && z.x > h.0.x - 40.0 && a.y < h.1.y + 40.0 && z.y > h.0.y - 40.0) { continue; }
                    let c = |x, y, z| e.on(bl.corner(x, y, z)); let front = [c(-1., 0., -1.), c(1., 0., -1.), c(1., 1., -1.), c(-1., 1., -1.)]; let foot = [c(-1., 0., -1.), c(1., 0., -1.), c(1., 0., 1.), c(-1., 0., 1.)];
                    let given: Vec<Vec2> = if shape == "front" { front.to_vec() } else { foot.to_vec() };
                    let is = |q: &Part| { let w = q.line.points(); w.iter().all(|w| given.iter().any(|g| g.distance(*w) < 1.0)) };
                    let v: Vec<Part> = l.into_iter().filter(|q| !is(q)).collect();
                    // Too short to be drawn well.
                    if v.iter().any(|q| q.need == Need::Must && long(&q.line.points()) < 34.0) || v.iter().filter(|q| q.need == Need::Must).count() < 4 { continue; }
                    p.set.flats.push(Flat { p: given.clone(), tone: 0.13, edge: 1.0 });
                    let mark = if shape == "front" { v.iter().filter(|q| q.need == Need::Must && q.family == 2).map(|q| { let w = q.line.points(); if front.iter().any(|f| f.distance(w[0]) < 1.0) { w[1] } else { w[0] } }).next()? } else { let s = front[2]; if v.iter().any(|q| q.line.points().iter().any(|w| w.distance(s) < 1.0)) { s } else { front[3] } };
                    p.set.marks.push(mark);
                    let mut v = v; v.sort_by_key(|q| match (q.need, q.family) { (Need::Must, 3) if shape == "stand" => 0, (Need::Must, 2) => 1, (Need::Must, 0) if shape == "stand" => 0, (Need::Must, _) => 2, _ => 9 });
                    for q in v { let w = q.line.points(); if q.family == 2 { let s = if w[0].distance(vp) > w[1].distance(vp) { w[0] } else { w[1] }; rays.push(may(s, vp)); } say.push(match q.family { 2 => AWAY, 3 => UP, _ => ACROSS }); parts.push(Part { family: if q.family == 2 { 1 } else { q.family }, of: i as u16, ..q }); }
                    have.push((a, z)); ok = true; break;
                }
                if !ok { return None; }
            }
            p.set.vps = vec![vp]; p.set.level = Some((vp.y, 0.0, 1200.0));
        }
        "corner" => {
            let n = b.num("n", 1.0) as usize; let t = r.to(0.5, 1.07); let (x0, x1) = (r.to(-20.0, 30.0), r.to(1170.0, 1220.0)); let k = t.tan(); let f = (x1 - x0) / (k + 1.0 / k); let at = vec2(x1 - f * k, r.to(300.0, 430.0)); let e = Eye::new(f, at, 0.0);
            let (vr, vl) = (e.vp(way(t)), e.vp(way(t - PI * 0.5))); let mut have: Vec<(Vec2, Vec2)> = vec![];
            for i in 0..n { let mut ok = false; for _ in 0..300 {
                let half = vec3(r.to(0.3, 0.75), r.to(0.3, 0.75), r.to(0.3, 0.75)) * if n == 1 { 1.35 } else { 1.0 }; let mid = i % 3 == 0; let y = if mid { -half.y * r.to(0.8, 1.4) } else if i % 3 == 1 { -half.y * 2.0 - r.to(0.35, 0.6) } else { r.to(0.3, 0.6) }; let bl = Block::new(vec3(r.to(-1.6, 1.6), y, r.to(2.6, 3.8)), half, t);
                let l = lines(&e, &[bl]); let all: Vec<Vec2> = l.iter().filter(|q| q.need == Need::Must).flat_map(|q| q.line.points()).collect(); let (a, z) = bounds(all.iter().copied());
                // Near the vanishing points everything looks torn; a careful draughtsman stays away from them.
                if a.x < 190.0 || z.x > 1010.0 || a.y < 40.0 || z.y > 760.0 || (z - a).min_element() < if n == 1 { 240.0 } else { 120.0 } || have.iter().any(|h| a.x < h.1.x + 30.0 && z.x > h.0.x - 30.0 && a.y < h.1.y + 30.0 && z.y > h.0.y - 30.0) { continue; }
                if l.iter().any(|q| q.need == Need::Must && long(&q.line.points()) < 36.0) { continue; }
                let near = l.iter().filter(|q| q.need == Need::Must && q.family == 3).max_by(|a, b| long(&a.line.points()).total_cmp(&long(&b.line.points())))?.clone(); let nw = near.line.points();
                p.set.flats.push(edge(nw[0], nw[1]));
                let touch = |q: &Part, w: Vec2| q.need == Need::Must && (q.family == 1 || q.family == 2) && q.line.points().iter().any(|z| z.distance(w) < 1.0);
                let s = *nw.iter().max_by_key(|w| (l.iter().filter(|q| touch(q, **w)).count(), w.y as i32))?;
                for q in l.iter().filter(|q| touch(q, s)) { let w = q.line.points(); p.set.marks.push(if w[0].distance(s) < 1.0 { w[1] } else { w[0] }); }
                let mut v: Vec<Part> = l.into_iter().filter(|q| q.line != near.line).collect(); v.sort_by_key(|q| match (q.need, q.family) { (Need::Must, 3) => 1, (Need::Must, _) => if q.line.points().iter().any(|w| nw.iter().any(|n| n.distance(*w) < 1.0)) { 0 } else { 2 }, _ => 9 });
                for q in v { let w = q.line.points(); if q.family == 1 || q.family == 2 { let vp = if turn(w[1] - w[0], vl - w[0]).abs() % 180.0 < 2.0 || turn(w[1] - w[0], vl - w[0]).abs() > 178.0 { vl } else { vr }; let s = if w[0].distance(vp) > w[1].distance(vp) { w[0] } else { w[1] }; rays.push(may(s, vp)); } say.push(if q.family == 3 { UP } else { AWAY }); parts.push(Part { of: i as u16, ..q }); }
                have.push((a, z)); ok = true; break;
            } if !ok { return None; } }
            if !b.on("blind") { p.set.vps = vec![vl, vr]; p.set.level = Some((vl.y, 0.0, 1200.0)); } else { p.set.level = Some((vl.y, 0.0, 1200.0)); for q in rays.iter().take(8) { p.set.after.push(q.line.points()); } }
        }
        "middle" => {
            // Two walls that run away; the middle is where the diagonals cross.
            let e = Eye::new(600.0, vec2(r.to(480.0, 720.0), r.to(330.0, 430.0)), 0.0); let vp = e.vp(Vec3::Z); let up = r.to(1.2, 1.8);
            for s in [-1.0f32, 1.0] { let (x, z, l, h) = (r.to(1.5, 2.1) * s, r.to(2.2, 2.6), r.to(1.6, 3.0), r.to(1.8, 2.6)); let q = |u: f32, v: f32| e.on(vec3(x, h * v - up, z + l * u)); let c = [q(0., 0.), q(1., 0.), q(1., 1.), q(0., 1.)]; if !inside(c, lo, hi) || (c[0].x - c[1].x).abs() < 150.0 { return None; } p.set.flats.push(Flat { p: c.to_vec(), tone: if s < 0.0 { 0.1 } else { 0.18 }, edge: 1.0 }); for (a, z) in [(c[0], c[2]), (c[3], c[1])] { parts.push(must(a, z, 0)); say.push(Two("From corner to corner", "Từ góc này sang góc kia")); } parts.push(must(q(0.5, 0.0), q(0.5, 1.0), 3)); say.push(Two("Straight up through the crossing: this is the middle", "Kẻ thẳng đứng qua chỗ cắt: đó là điểm giữa")); let m = meet(c[0], c[2], c[3], c[1]); rays.push(may(m, vp)); rays.push(may(c[0].lerp(c[3], 0.5), vp)); }
            p.set.vps = vec![vp]; p.set.level = Some((vp.y, 0.0, 1200.0));
        }
        "posts" => {
            let s = r.sign(); let e = Eye::new(640.0, vec2(600.0 + 330.0 * s, r.to(320.0, 420.0)), 0.0); let vp = e.vp(Vec3::Z); let (up, h, x) = (r.to(1.1, 1.7), r.to(1.5, 2.3), -r.to(2.6, 3.2) * s); let (z0, g) = (2.35, r.to(0.75, 1.05)); let n = b.num("n", 4.0) as usize;
            let q = |i: f32, v: f32| e.on(vec3(x, h * v - up, z0 + g * i)); if !inside([q(0., 0.), q(0., 1.)], lo, hi) || (q(n as f32, 0.).x - q(n as f32 + 1.0, 0.).x).abs() < 17.0 { return None; }
            for v in [0.0, 1.0] { p.set.flats.push(edge(q(0., v), q(9., v))); }
            for i in 0..2 { p.set.flats.push(edge(q(i as f32, 0.), q(i as f32, 1.))); }
            for i in 0..n { let i = i as f32; let a = [q(i, 0.), q(i + 2., 1.)]; let z = [q(i, 1.), q(i + 2., 0.)]; rays.push(may(a[0], a[1])); rays.push(may(z[0], z[1])); p.set.after.push(vec![q(i, 1.), q(i + 2., 0.)]); }
            for i in 2..n + 2 { let i = i as f32; parts.push(may(q(i - 2., 1.), q(i, 0.))); say.push(Two("From the top of a post, through the middle of the next, down to the ground", "Từ đỉnh một cọc, qua điểm giữa cọc kế tiếp, xuống tới đất")); parts.push(must(q(i, 0.), q(i, 1.), 3)); say.push(Two("There stands the next one", "Cọc tiếp theo đứng ở đó")); }
            rays.push(may(q(0., 0.5), vp)); p.set.after.push(vec![q(0., 0.5), vp]); p.set.marks.extend([q(0., 0.5), q(1., 0.5)]);
            p.set.vps = vec![vp]; p.set.level = Some((vp.y, 0.0, 1200.0));
        }
        "tiles" => {
            let e = Eye::new(600.0, vec2(r.to(460.0, 740.0), r.to(150.0, 230.0)), 0.0); let vp = e.vp(Vec3::Z); let up = r.to(1.4, 1.8); let (n, m) = (b.num("n", 4.0) as i32, 4); let g = r.to(0.55, 0.7); let z0 = 1.75; let x0 = -g * 2.0 + r.to(-0.25, 0.25);
            let q = |i: f32, j: f32| e.on(vec3(x0 + g * i, -up, z0 + g * j)); let all = [q(0., 0.), q(m as f32, 0.)]; if !inside(all, lo, hi) { return None; }
            p.set.flats.push(Flat { p: vec![q(0., 0.), q(m as f32, 0.), q(m as f32, n as f32 + 1.0), q(0., n as f32 + 1.0)], tone: 0.09, edge: 0.0 });
            for i in 0..=m { p.set.flats.push(edge(q(i as f32, 0.), q(i as f32, n as f32 + 1.0))); } for j in 0..2 { p.set.flats.push(edge(q(0., j as f32), q(m as f32, j as f32))); }
            parts.push(may(q(0., 0.), q(m as f32, m as f32))); say.push(Two("One slanting line through the corners of the first tile and on", "Một đường chéo qua hai góc viên gạch đầu, rồi kéo tiếp"));
            for j in 2..=n + 1 { let j = j as f32; if q(0., j - 1.).y - q(0., j).y < 15.0 { return None; } parts.push(must(q(0., j), q(m as f32, j), 0)); say.push(Two("Where it crosses the next line, the next row begins", "Nó cắt đường kế tiếp ở đâu, hàng gạch mới bắt đầu ở đó")); }
            rays.push(may(q(m as f32, 0.), q(0., m as f32))); p.set.after.push(vec![q(0., 0.), q(m as f32, m as f32)]);
            p.set.vps = vec![vp]; p.set.level = Some((vp.y, 0.0, 1200.0));
        }
        "roof" | "wall" => {
            let t = r.to(0.45, 1.1); let (x0, x1) = (r.to(-20.0, 20.0), r.to(1180.0, 1220.0)); let k = t.tan(); let f = (x1 - x0) / (k + 1.0 / k); let e = Eye::new(f, vec2(x1 - f * k, r.to(430.0, 500.0)), 0.0); let (vr, vl) = (e.vp(way(t)), e.vp(way(t - PI * 0.5))); let up = r.to(1.3, 1.7);
            let half = if shape == "roof" { vec3(r.to(0.9, 1.4), r.to(0.9, 1.2), r.to(0.9, 1.4)) } else { vec3(r.to(1.2, 1.5), r.to(1.2, 1.5), r.to(1.2, 1.5)) }; let bl = Block::new(vec3(r.to(-0.6, 0.6), -up, r.to(4.2, 5.0)), half, t);
            let c = |x: f32, y: f32, z: f32| e.on(bl.corner(x, y, z)); let l = lines(&e, &[bl]); let all: Vec<Vec2> = l.iter().filter(|q| q.need == Need::Must).flat_map(|q| q.line.points()).collect();
            if !inside(all.iter().copied(), vec2(190.0, if shape == "roof" { 230.0 } else { 70.0 }), vec2(1010.0, 750.0)) { return None; }
            p.set.flats.extend(blocks(&e, &[bl], 1.0));
            // The near corner is where both seen walls begin: they face -z and, with this turn, -x or +x.
            let sx = if (bl.corner(1., 0., 0.) - bl.at).dot(-bl.at) > 0.0 { 1.0 } else { -1.0 };
            if shape == "roof" {
                let ridge = r.to(0.35, 0.6); let top = |z: f32| e.on(bl.corner(0., 1., z) + Vec3::Y * ridge * bl.half.y * 2.0 * 0.8); let (a, z, m, n) = (c(-1., 1., -1.), c(1., 1., -1.), top(-1.), top(1.)); if m.y < 50.0 || c(-1., 1., -1.).distance(z) < 170.0 || c(sx, 1., -1.).distance(c(sx, 1., 1.)) < 150.0 { return None; }
                let far = c(sx, 1., 1.); let foot = [c(-1., 0., -1.), c(1., 0., -1.)];
                rays.extend([may(foot[0], z), may(foot[1], a), may(e.on(bl.corner(0., 0., -1.)), m), may(m, vr)]); p.set.after.extend([vec![foot[0], z], vec![foot[1], a], vec![e.on(bl.corner(0., 0., -1.)), m], vec![m, vr]]); p.set.marks.push(m);
                for (u, v, f, s) in [(a, m, 0, Two("From the corner of the wall to the peak", "Từ góc tường lên đỉnh")), (m, z, 0, Two("And down the other side", "Rồi xuống phía bên kia")), (m, n, 2, Two("The ridge runs with the wall below it", "Nóc nhà chạy cùng hướng với bức tường bên dưới")), (n, far, 0, Two("The far slope closes the roof", "Mái dốc phía xa khép mái lại"))] { parts.push(must(u, v, f)); say.push(s); }
                // Seen from below the far slope can vanish behind the roof.
                if (n - m).perp_dot(far - n) * (n - m).perp_dot(c(sx, 1., -1.) - n) <= 0.0 { return None; }
                if [(a, m), (m, z), (m, n), (n, far)].iter().any(|(a, b)| a.distance(*b) < 60.0) { return None; }
            } else {
                // A door in the middle of one wall, a window in the other.
                for (w, wide, y0, y1) in [(0, 0.3, 0.0, 0.62), (1, 0.42, 0.42, 0.78)] { let q = |u: f32, y: f32| if w == 0 { c(u, y, -1.) } else { c(sx, y, u) }; let (a, z, m, n) = (q(-wide, y0), q(wide, y0), q(wide, y1), q(-wide, y1)); if a.distance(z) < 70.0 { return None; } p.set.marks.extend([a, m]); let vp = if w == 0 { if a.x < z.x { vr } else { vl } } else { vr }; let vp = if turn(z - a, vl - a).abs() % 180.0 < 3.0 || turn(z - a, vl - a).abs() > 177.0 { vl } else { let _ = vp; vr };
                    parts.push(must(a, n, 3)); say.push(UP); parts.push(must(z, m, 3)); say.push(UP); parts.push(must(n, m, 1 + w)); say.push(AWAY); if w == 1 { parts.push(must(a, z, 1 + w)); say.push(AWAY); }
                    for q in [a, z, m, n] { rays.push(may(q, vp)); } }
            }
            p.set.vps = vec![vl, vr]; p.set.level = Some((vl.y, 0.0, 1200.0));
        }
        "street" => {
            let e = Eye::new(560.0, vec2(r.to(480.0, 720.0), r.to(440.0, 520.0)), 0.0); let vp = e.vp(Vec3::Z); let up = 1.6; let mut houses: Vec<Block> = vec![];
            for s in [-1.0f32, 1.0] { let mut z = r.to(3.4, 4.2); for i in 0..3 { let l = r.to(1.6, 2.6); let h = [r.to(2.8, 3.6), r.to(4.2, 5.2), r.to(2.8, 3.8)][(i + (s > 0.0) as usize) % 3]; let x = 3.0; houses.push(Block::new(vec3(s * (x + 1.2), -up, z + l * 0.5), vec3(1.2, h * 0.5, l * 0.5), 0.0).tone(if s > 0.0 { 0.05 } else { 0.0 })); z += l; } }
            // Of each house the upright corner on the street is there; roofs and feet are missing.
            for (i, h) in houses.iter().enumerate() { let s = if i < 3 { 1.0 } else { -1.0 }; let q = |y: f32, z: f32| e.on(h.corner(s, y, z)); let (a, b, c, d) = (q(0., -1.), q(1., -1.), q(1., 1.), q(0., 1.)); if !inside([a, b, c, d], lo, hi) || b.distance(c) < 40.0 { return None; }
                p.set.flats.push(Flat { p: vec![a, b, c, d], tone: if s > 0.0 { 0.17 } else { 0.1 }, edge: 0.0 }); p.set.flats.push(edge(a, b)); if i % 3 == 2 { p.set.flats.push(edge(d, c)); }
                parts.push(must(b, c, 1)); say.push(AWAY); rays.push(may(b, vp)); rays.push(may(a, vp)); if a.distance(d) > 40.0 { parts.push(must(a, d, 1)); say.push(AWAY); }
                // The front of the first house on each side.
                if i % 3 == 0 { let w = e.on(h.corner(-s, 1., -1.)); let g = e.on(h.corner(-s, 0., -1.)); let f = cut(&[a, b, w, g], vec2(0.0, 0.0), PAGE); p.set.flats.push(Flat { p: f, tone: 0.05, edge: 0.6 }); } }
            p.set.vps = vec![vp]; p.set.level = Some((vp.y, houses.iter().map(|_| 0.0).fold(0.0, f32::max), 1200.0)); p.set.level = Some((vp.y, vp.x - 60.0, vp.x + 60.0));
        }
        "shadow" => {
            // The sun, or a lamp close by. Each upper corner throws its shadow along the light down to the ground.
            let lamp = b.on("lamp"); let t = r.to(0.4, 1.1); let e = Eye::new(560.0, vec2(600.0, r.to(210.0, 270.0)), 0.0); let up = r.to(1.7, 2.1); let half = vec3(r.to(0.35, 0.55), r.to(0.35, 0.6), r.to(0.35, 0.55)); let bl = Block::new(vec3(r.to(-0.7, 0.7), -up, r.to(3.5, 4.1)), half, t); let h = half.y * 2.0; let s = r.sign();
            let sun = vec3(s * r.to(0.7, 1.25), -1.0, r.to(-0.75, 0.15)); let at = bl.at + vec3(-s * r.to(0.9, 1.3), h + r.to(0.55, 0.9), r.to(0.2, 0.9)); let throw = |c: Vec3| if lamp { at + (c - at) * ((at.y - bl.at.y) / (at.y - c.y)) } else { c + sun * h };
            let base: Vec<Vec3> = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].iter().map(|(x, z)| bl.corner(*x, 0., *z)).collect(); let tips: Vec<Vec3> = base.iter().map(|q| throw(*q + Vec3::Y * h)).collect();
            // The outline of the shadow: what lies outermost of the foot and the thrown corners.
            let mut all: Vec<(Vec3, usize)> = base.iter().chain(&tips).copied().enumerate().map(|(i, p)| (p, i)).collect(); all.sort_by(|a, b| a.0.x.total_cmp(&b.0.x).then(a.0.z.total_cmp(&b.0.z)));
            let half_of = |it: Vec<(Vec3, usize)>| { let mut o: Vec<(Vec3, usize)> = vec![]; for x in it { while o.len() > 1 { let (a, b) = (o[o.len() - 2].0, o[o.len() - 1].0); if (b.x - a.x) * (x.0.z - b.z) - (b.z - a.z) * (x.0.x - b.x) <= 1e-6 { o.pop(); } else { break; } } o.push(x); } o.pop(); o };
            let mut hull = half_of(all.clone()); all.reverse(); hull.extend(half_of(all)); if !inside(tips.iter().map(|q| e.on(*q)), lo + 20.0, hi - 20.0) { return None; }
            let mut m = Model::default(); let (sh, pu) = bl.solid(&e); m = m.with(sh, pu); let eye = e.view.cam.eye(); let free = |q: Vec3| m.seen(eye, e.w(q + Vec3::Y * 0.004), 0.02);
            p.set.flats.push(Flat { p: hull.iter().map(|q| e.on(q.0)).collect(), tone: 0.0, edge: 0.0 }); p.set.flats.extend(blocks(&e, &[bl], 1.0));
            let mut lines_: Vec<(Vec3, Vec3, usize, usize)> = vec![];
            for i in 0..hull.len() { let ((a, u), (z, v)) = (hull[i], hull[(i + 1) % hull.len()]); if u < 4 && v < 4 { continue; } let k: Vec<bool> = (0..=40).map(|j| free(a.lerp(z, j as f32 / 40.0))).collect(); let (Some(x), Some(y)) = (k.iter().position(|k| *k), k.iter().rposition(|k| *k)) else { continue }; if k[x..=y].iter().any(|k| !*k) { return None; } lines_.push((a.lerp(z, x as f32 / 40.0), a.lerp(z, y as f32 / 40.0), u, v)); }
            if lines_.len() < 3 { return None; }
            for (a, z, u, v) in lines_ { let (a, z) = (e.on(a), e.on(z)); if a.distance(z) < 55.0 { return None; } let foot = u < 4 || v < 4; parts.push(must(a, z, 0)); say.push(if foot { Two("From the foot of the box, away from the light", "Từ chân hộp, đi ra phía ngược nguồn sáng") } else { Two("The shadow of a top edge runs along with that edge", "Bóng của cạnh trên chạy theo chính cạnh đó") }); }
            for (i, q) in tips.iter().enumerate() { let shown = hull.iter().any(|h| h.1 == i + 4) && free(*q); if !shown { continue; } let top = base[i] + Vec3::Y * h; let from = if lamp { at } else { top - sun * h * 0.9 }; p.set.after.push(vec![e.on(from), e.on(*q)]); rays.push(may(e.on(top), e.on(*q))); rays.push(may(e.on(base[i]), e.on(*q))); p.set.marks.push(e.on(*q)); }
            // One tip is given with little help, the others follow from it.
            if b.text("help", "none") == "none" { p.set.marks.truncate(1); } if p.set.marks.is_empty() { return None; }
            if lamp { let q = e.on(at); if !inside([q], lo + 30.0, hi - 30.0) || blocks(&e, &[bl], 1.0).iter().any(|f| { let (a, z) = bounds(f.p.iter().copied()); inside([q], a - 34.0, z + 34.0) }) { return None; } p.sun = Some((q, Vec2::ZERO, false, false)); p.set.flats.insert(0, edge(e.on(vec3(at.x, bl.at.y, at.z)), q)); } else { let f = e.on(bl.at + Vec3::Y * h); let d = (e.on(bl.at + Vec3::Y * h - sun * 0.3) - f).normalize_or_zero(); p.sun = Some((vec2(if s > 0.0 { 130.0 } else { 1070.0 }, 120.0), d, false, false)); }
            p.set.level = Some((e.level(), 0.0, 1200.0));
        }
        "tower" => {
            let down = b.on("down"); let look = r.to(0.42, 0.56) * if down { -1.0 } else { 1.0 }; let t = r.to(0.55, 1.0); let e = Eye::new(820.0, vec2(600.0, 400.0), look);
            let half = vec3(r.to(0.8, 1.1), r.to(1.2, 1.9), r.to(0.8, 1.1)); let bl = Block::new(vec3(r.to(-0.5, 0.5), if down { -r.to(3.4, 4.0) - half.y } else { r.to(0.0, 0.4) }, r.to(4.4, 5.4)), half, t);
            let l = lines(&e, &[bl]); let all: Vec<Vec2> = l.iter().filter(|q| q.need == Need::Must).flat_map(|q| q.line.points()).collect(); let (a, z) = bounds(all.iter().copied()); if !inside(all.iter().copied(), vec2(120.0, 60.0), vec2(1080.0, 740.0)) || (z - a).y < 330.0 || l.iter().any(|q| q.need == Need::Must && long(&q.line.points()) < 60.0) { return None; }
            let near = l.iter().filter(|q| q.need == Need::Must && q.family == 3).max_by(|a, b| long(&a.line.points()).total_cmp(&long(&b.line.points())))?.clone(); let nw = near.line.points(); p.set.flats.push(edge(nw[0], nw[1]));
            // The far corners of the seen end face are given; the rest follows.
            let s = if down { if nw[0].y < nw[1].y { nw[0] } else { nw[1] } } else if nw[0].y > nw[1].y { nw[0] } else { nw[1] };
            let touch: Vec<Vec2> = l.iter().filter(|q| q.need == Need::Must && q.family != 3).filter_map(|q| { let w = q.line.points(); if w[0].distance(s) < 1.0 { Some(w[1]) } else if w[1].distance(s) < 1.0 { Some(w[0]) } else { None } }).collect(); if touch.len() != 2 { return None; } p.set.marks.extend(touch);
            let v3 = e.vp(if down { -Vec3::Y } else { Vec3::Y }); if (z.x - a.x) < 260.0 { return None; }
            let mut v: Vec<Part> = l.into_iter().filter(|q| q.line != near.line).collect(); v.sort_by_key(|q| match (q.need, q.family) { (Need::Must, 3) => 1, (Need::Must, _) => if q.line.points().iter().any(|w| w.distance(s) < 1.0) { 0 } else { 2 }, _ => 9 });
            for q in v { say.push(if q.family == 3 { Two("Upright edges come together too now", "Giờ cả cạnh đứng cũng chụm lại") } else { AWAY }); parts.push(q); }
            for x in [-1.0f32, 1.0] { for z in [-1.0f32, 1.0] { let q = e.on(bl.corner(x, 0.5, z)); let d = (v3 - q).normalize(); if let Some((a, b)) = cut_line(q - d * 900.0, q + d * 900.0, vec2(0.0, 0.0), PAGE) { p.set.after.push(vec![a, b]); } } }
        }
        _ => return None,
    }
    let good = |q: &Part| { let w = q.line.points(); w.iter().all(|w| w.is_finite()) && (q.need != Need::Must || inside(w.iter().copied(), vec2(8.0, 8.0), vec2(1192.0, 792.0)) || shape == "room" && inside(w, lo - 1.0, hi + 1.0)) };
    if !parts.iter().all(good) { return None; }
    let n = parts.len(); parts.extend(rays.into_iter().filter(|q| long(&q.line.points()) > 30.0)); say.truncate(n);
    for (i, q) in parts[..n].iter().enumerate() { if q.need == Need::Behind && say[i] == AWAY { say[i] = HELP; } }
    p.set.say = say;
    p.form = Some(Form { model: Model::default(), view: View { cam: Cam::default(), at: vec2(600.0, 400.0), size: 200.0 }, parts, to: Vec2::ZERO, turn: false, place: true });
    Some(())
}

/// Faint lines to draw along on a free page.
pub fn grid(kind: &str) -> (Vec<Vec<Vec2>>, Vec<Vec2>, f32) {
    let (lo, hi) = (Vec2::ZERO, PAGE); let mut o = vec![]; let y = 340.0;
    let fan = |v: Vec2, n: usize, o: &mut Vec<Vec<Vec2>>| for i in 0..n { let d = Vec2::from_angle(i as f32 / n as f32 * PI + 0.0001) * 3000.0; if let Some((a, b)) = cut_line(v - d, v + d, lo, hi) { o.push(vec![a, b]); } };
    let v = match kind { "one" => vec![vec2(600.0, y)], "two" => vec![vec2(-60.0, y), vec2(1260.0, y)], "up" => vec![vec2(-160.0, 660.0), vec2(1360.0, 660.0), vec2(600.0, -1100.0)], "down" => vec![vec2(-160.0, 130.0), vec2(1360.0, 130.0), vec2(600.0, 1900.0)], _ => vec![] };
    for (i, v) in v.iter().enumerate() { fan(*v, if kind == "one" { 24 } else if i == 2 { 90 } else { 44 }, &mut o); }
    // Heights that run across, and the middles of a front and a side view.
    if kind == "lines" { for i in 0..9 { o.push(vec![vec2(40.0, 60.0 + i as f32 * 85.0), vec2(1160.0, 60.0 + i as f32 * 85.0)]); } for x in [330.0, 870.0] { o.push(vec![vec2(x, 40.0), vec2(x, 760.0)]); } return (o, vec![], -1.0); }
    if kind == "game" { for s in [-1.0f32, 1.0] { let d = vec2(2.0, s).normalize(); for i in -14..=14 { let c = vec2(600.0, 400.0 + i as f32 * 80.0); if let Some((a, b)) = cut_line(c - d * 2000.0, c + d * 2000.0, lo, hi) { o.push(vec![a, b]); } } } for i in 0..15 { o.push(vec![vec2(40.0 + i as f32 * 80.0, 0.0), vec2(40.0 + i as f32 * 80.0, 800.0)]); } return (o, vec![], -1.0); }
    let l = v.first().map_or(-1.0, |v| v.y); (o, v, l)
}

/// Signs for the lessons, on a board of 100 by 100, made with the same eye.
fn head_oval() -> Vec<Vec2> { super::body::head_line(&Ell { c: vec2(50., 50.), a: 28., b: 40., ang: 0. }) }
pub fn sign(n: &str) -> Option<Vec<Vec<Vec2>>> {
    // The list of lessons asks for them again with every picture.
    thread_local! { static MADE: std::cell::RefCell<std::collections::HashMap<String, Option<Vec<Vec<Vec2>>>>> = Default::default(); }
    if let Some(v) = MADE.with(|m| m.borrow().get(n).cloned()) { return v; }
    let v = make_sign(n); MADE.with(|m| m.borrow_mut().insert(n.into(), v.clone())); v
}
fn make_sign(n: &str) -> Option<Vec<Vec<Vec2>>> {
    let e = Eye::new(70.0, vec2(50.0, 44.0), 0.0); let mut o: Vec<Vec<Vec2>> = vec![];
    let q = |x: f32, y: f32, z: f32| e.on(vec3(x, y, z));
    let solid = |e: &Eye, b: &[Block], o: &mut Vec<Vec<Vec2>>| o.extend(lines(e, b).into_iter().filter(|p| p.need == Need::Must).map(|p| p.line.points()));
    match n {
        "horizon" => { o.push(vec![vec2(8., 44.), vec2(92., 44.)]); solid(&Eye::new(70., vec2(50., 44.), 0.), &[Block::new(vec3(-1., -0.9, 3.2), vec3(0.4, 0.7, 0.35), 0.5), Block::new(vec3(1., -0.9, 3.4), vec3(0.45, 0.24, 0.4), 0.5)], &mut o); }
        "road" => { o.push(vec![vec2(8., 40.), vec2(92., 40.)]); for x in [14., 86.] { o.push(vec![vec2(x, 90.), vec2(50., 40.)]); } for (a, b) in [(0.0, 0.2), (0.36, 0.5), (0.62, 0.7)] { let p = |u: f32| vec2(50., 90. - 50. * u); o.push(vec![p(a), p(b)]); } }
        "room" => { let c = [vec2(34., 32.), vec2(70., 32.), vec2(70., 64.), vec2(34., 64.)]; let v = vec2(54., 46.); for i in 0..4 { o.push(vec![c[i], c[(i + 1) % 4]]); let d = c[i] + (c[i] - v) * 1.35; o.push(vec![c[i], vec2(d.x.clamp(6., 94.), d.y.clamp(6., 94.))]); } }
        "front" => solid(&e, &[Block::new(vec3(-0.55, -1.1, 3.), vec3(0.6, 0.45, 0.6), 0.), Block::new(vec3(0.85, 0.45, 3.4), vec3(0.45, 0.3, 0.5), 0.)], &mut o),
        "corner" => solid(&e, &[Block::new(vec3(0., -0.95, 2.6), vec3(0.62, 0.45, 0.62), 0.72)], &mut o),
        "halves" => { let c = [vec2(16., 16.), vec2(82., 32.), vec2(82., 70.), vec2(16., 86.)]; for i in 0..4 { o.push(vec![c[i], c[(i + 1) % 4]]); } o.push(vec![c[0], c[2]]); o.push(vec![c[1], c[3]]); let m = meet(c[0], c[2], c[1], c[3]); o.push(vec![vec2(m.x, meet(c[0], c[1], m, m + Vec2::Y).y), vec2(m.x, meet(c[3], c[2], m, m + Vec2::Y).y)]); }
        "posts" => { let e = Eye::new(80., vec2(88., 42.), 0.); let p = |i: f32, y: f32| e.on(vec3(-2.5, y, 2.6 + i * 1.05)); for i in 0..6 { o.push(vec![p(i as f32, -1.1), p(i as f32, 0.8)]); } for y in [-1.1, 0.8] { o.push(vec![p(0., y), p(7.5, y)]); } }
        "tiles" => { let e = Eye::new(80., vec2(50., 14.), 0.); let p = |i: f32, j: f32| e.on(vec3(-1.6 + i * 0.8, -1.7, 1.95 + j * 0.72)); for i in 0..5 { o.push(vec![p(i as f32, 0.), p(i as f32, 4.)]); o.push(vec![p(0., i as f32), p(4., i as f32)]); } }
        "people" => { o.push(vec![vec2(6., 34.), vec2(94., 34.)]); for (x, k) in [(24., 62.0f32), (56., 40.), (78., 25.)] { o.extend(pawn(vec2(x, 34. + k * 0.88), k)); } }
        "house" => { let b = Block::new(vec3(0., -1.0, 3.5), vec3(0.75, 0.55, 0.9), 0.72); solid(&e, &[b], &mut o); let t = |z: f32| e.on(b.corner(0., 1., z) + Vec3::Y * 0.75); let c = |x: f32, z: f32| e.on(b.corner(x, 1., z)); let s = if c(1., -1.).distance(c(1., 1.)) > 0. && (b.corner(1., 0., 0.) - b.at).dot(-b.at) > 0. { 1. } else { -1. }; o.extend([vec![c(-1., -1.), t(-1.)], vec![t(-1.), c(1., -1.)], vec![t(-1.), t(1.)], vec![t(1.), c(s, 1.)]]); }
        "street" => { let v = vec2(52., 60.); for (x, y, u) in [(8., 14., 90.), (30., 22., 77.), (94., 26., 86.), (74., 20., 75.)] { let k = if x < 50. { x + 20. } else { x - 18. }; let f = |y: f32| y + (v.y - y) * ((k - x) / (v.x - x)); o.extend([vec![vec2(x, y), vec2(x, u)], vec![vec2(x, y), vec2(k, f(y))], vec![vec2(x, u), vec2(k, f(u))], vec![vec2(k, f(y)), vec2(k, f(u))]]); } }
        "shadowman" => { o.push(Ell::circle(vec2(34., 22.), 8.).all()); o.push(vec![vec2(34., 30.), vec2(34., 56.)]); o.push(vec![vec2(14., 28.), vec2(34., 38.), vec2(54., 30.)]); o.push(vec![vec2(20., 86.), vec2(34., 56.), vec2(48., 86.)]); o.push(Ell::circle(vec2(78., 60.), 4.).all()); o.push(vec![vec2(78., 64.), vec2(78., 75.)]); o.push(vec![vec2(70., 63.), vec2(78., 68.), vec2(86., 63.)]); o.push(vec![vec2(72., 86.), vec2(78., 75.), vec2(84., 86.)]); }
        "views4" => { for (x, w) in [(20., 9.), (50., 6.), (80., 9.)] { o.push(Ell { c: vec2(x, 26.), a: w, b: 10., ang: 0. }.all()); o.push(vec![vec2(x - w, 42.), vec2(x + w, 42.), vec2(x + w, 84.), vec2(x - w, 84.), vec2(x - w, 42.)]); } o.push(vec![vec2(6., 42.), vec2(94., 42.)]); }
        "netsign" => { let s = 20.; for (x, y) in [(1, 0), (0, 1), (1, 1), (2, 1), (3, 1), (1, 2)] { let a = vec2(10. + x as f32 * s, 20. + y as f32 * s); o.push(vec![a, a + vec2(s, 0.), a + vec2(s, s), a + vec2(0., s), a]); } }
        "gradsign" => { o.push(vec![vec2(24., 14.), vec2(76., 14.), vec2(76., 86.), vec2(24., 86.), vec2(24., 14.)]); for (i, y) in [40., 56., 66., 73., 79.].into_iter().enumerate() { let _ = i; o.push(vec![vec2(24., y), vec2(76., y)]); } }
        "wearsign" => { o.push(vec![vec2(20., 36.), vec2(50., 20.), vec2(82., 32.), vec2(80., 70.), vec2(52., 86.), vec2(22., 74.), vec2(20., 36.)]); o.push(vec![vec2(27., 42.), vec2(47., 50.)]); o.push(vec![vec2(75., 37.), vec2(57., 49.)]); o.push(vec![vec2(52., 58.), vec2(52., 78.)]); }
        "tilesign" => { for i in 0..4 { let v = 14. + i as f32 * 24.; o.push(vec![vec2(14., v), vec2(86., v)]); o.push(vec![vec2(v, 14.), vec2(v, 86.)]); } for x in 0..3 { for y in 0..3 { o.push(Ell::circle(vec2(26. + x as f32 * 24., 26. + y as f32 * 24.), 5.).all()); } } }
        "flasksign" => o.extend(super::art::drawing("flask").0.into_iter().take(3)),
        "swordsign" => o.extend(super::art::drawing("sword").0),
        "stairsign" => { let mut v = vec![]; for i in 0..5 { let (x, y) = (12. + i as f32 * 16., 18. + i as f32 * 13.); v.extend([vec2(x, y), vec2(x + 16., y)]); } v.push(vec2(92., 83.)); o.push(v); }
        "samesign" => { for x in [22., 50., 78.] { o.push(Ell::circle(vec2(x, 50.), 12.).all()); o.push(Ell::circle(vec2(x, 50.), 12.).arc(0.2, 1.8).iter().map(|p| *p * 1. + vec2(-3., -3.)).collect()); } }
        "arcsign" => { let c = vec2(50., 84.); for a in [-2.7f32, -2.1, -1.57, -1.04, -0.45] { o.push(vec![c + Vec2::from_angle(a) * 12., c + Vec2::from_angle(a) * 56.]); } }
        "hopsign" => { o.push(Ell { c: vec2(20., 80.), a: 16., b: 8., ang: 0. }.all()); o.push(Ell { c: vec2(48., 34.), a: 9., b: 16., ang: 0. }.all()); o.push(Ell { c: vec2(80., 78.), a: 14., b: 10., ang: 0. }.all()); o.push(vec![vec2(6., 90.), vec2(94., 90.)]); }
        "waysign" => { for x in [18., 50., 82.] { o.push(vec![vec2(x - 10., 40.), vec2(x + 10., 40.), vec2(x + 10., 60.), vec2(x - 10., 60.), vec2(x - 10., 40.)]); } for x in [30., 62.] { o.push(vec![vec2(x, 50.), vec2(x + 8., 50.)]); } }
        "onsign" => { o.push(through(&[vec2(14., 82.), vec2(34., 66.), vec2(52., 58.), vec2(70., 36.), vec2(86., 16.)], false, 10)); o.push(vec![vec2(70., 16.), vec2(86., 16.), vec2(86., 32.)]); }
        "stack" => { for i in 0..5 { let y = 14. + i as f32 * 18.; o.push(vec![vec2(52., y), vec2(82., y)]); } o.push(Ell { c: vec2(30., 23.), a: 7., b: 9., ang: 0. }.all()); o.push(vec![vec2(30., 32.), vec2(30., 56.)]); o.push(vec![vec2(20., 86.), vec2(30., 56.), vec2(40., 86.)]); }
        "bow" => { o.push(through(&[vec2(62., 10.), vec2(40., 34.), vec2(36., 60.), vec2(52., 90.)], false, 10)); o.push(Ell::circle(vec2(70., 18.), 9.).all()); }
        "stick" => { o.push(Ell { c: vec2(54., 18.), a: 8., b: 10., ang: 0.2 }.all()); o.push(vec![vec2(52., 28.), vec2(47., 56.)]); o.push(vec![vec2(24., 48.), vec2(38., 36.), vec2(62., 32.), vec2(80., 44.)]); o.push(vec![vec2(34., 90.), vec2(40., 58.), vec2(55., 55.), vec2(66., 72.), vec2(64., 92.)]); }
        "tilts" => { o.push(vec![vec2(20., 38.), vec2(80., 24.)]); o.push(vec![vec2(28., 64.), vec2(72., 78.)]); o.push(through(&[vec2(50., 31.), vec2(44., 50.), vec2(50., 71.)], false, 10)); }
        "plumb" => { o.push(vec![vec2(50., 12.), vec2(50., 62.)]); o.push(vec![vec2(50., 62.), vec2(42., 72.), vec2(50., 84.), vec2(58., 72.), vec2(50., 62.)]); o.push(vec![vec2(20., 90.), vec2(80., 90.)]); }
        "runner" => { o.push(Ell::circle(vec2(62., 18.), 8.).all()); o.push(vec![vec2(58., 27.), vec2(46., 54.)]); o.push(vec![vec2(80., 44.), vec2(66., 46.), vec2(56., 32.), vec2(38., 36.), vec2(30., 50.)]); o.push(vec![vec2(20., 78.), vec2(38., 74.), vec2(46., 54.), vec2(66., 60.), vec2(62., 82.), vec2(72., 86.)]); }
        "boxes2" => { o.push(vec![vec2(26., 18.), vec2(74., 12.), vec2(78., 46.), vec2(30., 52.), vec2(26., 18.)]); o.push(vec![vec2(32., 64.), vec2(70., 70.), vec2(66., 90.), vec2(28., 84.), vec2(32., 64.)]); }
        "limb" => { o.push(vec![vec2(20., 22.), vec2(44., 60.)]); o.push(vec![vec2(38., 12.), vec2(58., 46.)]); o.push(Ell { c: vec2(29., 17.), a: 10., b: 5., ang: -0.5 }.all()); o.push(vec![vec2(46., 62.), vec2(82., 62.)]); o.push(vec![vec2(60., 46.), vec2(84., 48.)]); o.push(Ell { c: vec2(83., 55.), a: 3.5, b: 7., ang: 0. }.all()); }
        "doll" => { for (c, a, b) in [((50., 16.), 9., 11.), ((50., 42.), 17., 14.), ((50., 64.), 13., 9.)] { o.push(Ell { c: vec2(c.0, c.1), a, b, ang: 0. }.all()); } for x in [-1.0f32, 1.] { o.push(vec![vec2(50. + x * 19., 36.), vec2(50. + x * 26., 62.)]); o.push(vec![vec2(50. + x * 8., 73.), vec2(50. + x * 12., 94.)]); } }
        "headball" => { o.push(Ell::circle(vec2(46., 38.), 26.).all()); o.push(Ell { c: vec2(36., 40.), a: 11., b: 19., ang: 0. }.all()); o.push(vec![vec2(72., 42.), vec2(76., 66.), vec2(66., 86.), vec2(44., 70.), vec2(40., 60.)]); }
        "headaim" => { o.push(head_oval()); o.push(through(&[vec2(24., 44.), vec2(50., 52.), vec2(76., 42.)], false, 10)); o.push(through(&[vec2(50., 10.), vec2(62., 46.), vec2(52., 90.)], false, 10)); }
        "facelines" => { o.push(head_oval()); for (y, w) in [(50., 24.), (66., 9.), (76., 14.)] { o.push(vec![vec2(50. - w, y), vec2(50. + w, y)]); } }
        "smile" => { o.push(Ell::circle(vec2(50., 50.), 38.).all()); o.push(through(&[vec2(30., 60.), vec2(50., 74.), vec2(70., 60.)], false, 10)); for x in [36., 64.] { o.push(vec![vec2(x, 36.), vec2(x, 46.)]); } }
        "handsign" => o.extend(super::art::drawing("handopen").0),
        "bootsign" => o.extend(super::art::drawing("boot").0.into_iter().take(3)),
        "hairsign" => o.extend(super::art::drawing("bob").0.into_iter().take(5)),
        "tunicsign" => o.extend(super::art::drawing("tunic").0.into_iter().take(8)),
        "chibi" => { o.push(Ell { c: vec2(50., 34.), a: 26., b: 24., ang: 0. }.all()); o.push(through(&[vec2(38., 56.), vec2(34., 80.), vec2(50., 84.), vec2(66., 80.), vec2(62., 56.)], false, 10)); for x in [40., 60.] { o.push(vec![vec2(x, 34.), vec2(x, 42.)]); o.push(vec![vec2(x, 83.), vec2(x, 93.)]); } }
        "others" => { for (x, h, r) in [(20., 34., 11.), (46., 56., 10.), (76., 80., 8.)] { let y = 92. - h; o.push(Ell::circle(vec2(x, y + r), r).all()); o.push(vec![vec2(x, y + 2. * r), vec2(x, 78.)]); o.push(vec![vec2(x - 7., 92.), vec2(x, 78.), vec2(x + 7., 92.)]); } }
        "herosign" => { o.push(Ell { c: vec2(50., 20.), a: 9., b: 11., ang: 0. }.all()); o.push(through(&[vec2(36., 34.), vec2(24., 62.), vec2(14., 90.)], false, 8)); o.push(through(&[vec2(64., 34.), vec2(78., 60.), vec2(88., 88.)], false, 8)); o.push(vec![vec2(36., 34.), vec2(64., 34.)]); o.push(vec![vec2(14., 90.), vec2(88., 88.)]); o.push(vec![vec2(40., 62.), vec2(60., 62.)]); o.push(vec![vec2(50., 34.), vec2(50., 62.)]); }
        "sun" => { o.push(Ell::circle(vec2(50., 50.), 17.).all()); for i in 0..8 { let d = Vec2::from_angle(i as f32 * TAU / 8.); o.push(vec![vec2(50., 50.) + d * 26., vec2(50., 50.) + d * 38.]); } }
        "greys" => for i in 0..3 { let x = 6. + i as f32 * 30.; o.push(vec![vec2(x, 26.), vec2(x + 28., 26.), vec2(x + 28., 74.), vec2(x, 74.), vec2(x, 26.)]); for j in 0..i * 4 { let u = (j as f32 + 0.7) / (i * 4) as f32; o.push(vec![vec2(x, 26. + 48. * u), vec2(x + 28., 26. + 48. * u)]); } },
        // A lit ball: the edge of the light, and strokes on the far side of it.
        "litball" | "ballshadow" | "bounce" | "shine" => { let c = Ell::circle(vec2(48., 44.), 34.); o.push(c.all()); let a = 0.7f32; let t = Ell { c: c.c, a: 34., b: 12., ang: a - PI * 0.5 }; o.push(t.arc(0., PI)); if n != "shine" { for i in 1..5 { let u = i as f32 / 5.; let y = Ell { b: 12. + 22. * u, ..t }; let g = (1. - u) * 0.5 + 0.25; o.push(y.arc(g, PI - g)); } } if n == "ballshadow" { o.push(Ell { c: vec2(72., 80.), a: 26., b: 8., ang: 0. }.arc(-1.9, 2.6)); } if n == "bounce" { o.push(vec![vec2(6., 92.), vec2(94., 92.)]); o.push(vec![vec2(82., 90.), vec2(72., 76.)]); o.push(vec![vec2(72., 84.), vec2(72., 76.), vec2(80., 78.)]); } if n == "shine" { o.push(Ell::circle(vec2(36., 31.), 5.).all()); } }
        "shadow" | "lampshadow" => { let e = Eye::new(70., vec2(50., 30.), 0.); let b = Block::new(vec3(-0.35, -1.2, 3.1), vec3(0.42, 0.5, 0.42), 0.72); solid(&e, &[b], &mut o); let far = if n == "shadow" { 1.25 } else { 1.7 }; let d = vec3(far, 0., 0.15); let p = |x: f32, z: f32, k: f32| e.on(b.corner(x, 0., z) + d * k + (b.corner(x, 0., z) - b.at) * if n == "shadow" { 0. } else { 0.6 * k }); let (a, z) = (p(1., -1., 0.), p(1., -1., 1.)); o.push(vec![a, z, p(1., 1., 1.), p(-1., 1., 1.), p(-1., 1., 1.).lerp(p(-1., 1., 0.), 0.45)]); if n == "lampshadow" { o.push(Ell::circle(vec2(16., 8.), 5.).all()); o.push(vec![vec2(16., 13.), vec2(16., 52.)]); } }
        "edges" => { o.push(vec![vec2(8., 20.), vec2(44., 20.), vec2(44., 80.), vec2(8., 80.), vec2(8., 20.)]); o.push(vec![vec2(26., 20.), vec2(26., 80.)]); for i in 0..7 { let y = 26. + i as f32 * 8.; o.push(vec![vec2(26., y), vec2(44., y)]); } o.push(Ell::circle(vec2(74., 50.), 21.).all()); for i in 0..5 { let y = 38. + i as f32 * 6.; let r = (21.0f32.powi(2) - (y - 50.).powi(2)).sqrt(); o.push(vec![vec2(76. - (i % 2) as f32 * 4., y), vec2(74. + r, y)]); } }
        "two" => { o.push(Ell::circle(vec2(50., 50.), 36.).all()); o.push(vec![vec2(50., 14.), vec2(50., 86.)]); for i in 0..8 { let y = 20. + i as f32 * 8.6; let r = (36.0f32.powi(2) - (y - 50.).powi(2)).max(0.).sqrt(); o.push(vec![vec2(50., y), vec2(50. + r, y)]); } }
        "night" => { let c = vec2(50., 50.); o.push(Ell::circle(c, 34.).arc(-0.9, 4.0)); let (a, z) = (c + Vec2::from_angle(-0.9) * 34., c + Vec2::from_angle(4.0) * 34.); let _ = z; o.push(through(&[a, c + vec2(4., -8.), c + vec2(-2., 6.), c + Vec2::from_angle(0.55) * 14. + vec2(8., 4.), c + Vec2::from_angle(0.35) * 34.], false, 12)); o.pop(); let k = Ell::circle(c + vec2(17., -13.), 27.); o[0] = Ell::circle(c, 34.).all().into_iter().filter(|p| p.distance(k.c) > 27.).collect::<Vec<_>>(); let mut v = o[0].clone(); let cut = v.windows(2).position(|w| w[0].distance(w[1]) > 8.0).map_or(0, |i| i + 1); v.rotate_left(cut); let (s, f) = (v[v.len() - 1], v[0]); let (u, w) = ((s - k.c).to_angle(), (f - k.c).to_angle()); let mut w = w; while w > u { w -= TAU; } if u - w > PI { w += TAU; } v.extend(k.arc(u, w)); o[0] = v; }
        "glass" => { o.push(vec![vec2(24., 12.), vec2(30., 88.), vec2(70., 88.), vec2(76., 12.)]); o.push(Ell { c: vec2(50., 12.), a: 26., b: 7., ang: 0. }.all()); o.push(Ell { c: vec2(50., 42.), a: 23.5, b: 6., ang: 0. }.all()); o.push(vec![vec2(34., 52.), vec2(37., 78.)]); }
        "hues" => { let c = vec2(50., 50.); o.push(Ell::circle(c, 40.).all()); o.push(Ell::circle(c, 31.).all()); for i in 0..12 { let d = Vec2::from_angle(i as f32 * TAU / 12.); o.push(vec![c + d * 31., c + d * 40.]); } o.push(vec![vec2(35., 35.), vec2(65., 35.), vec2(65., 65.), vec2(35., 65.), vec2(35., 35.)]); }
        "swatches" => for (x, y) in [(8., 14.), (30., 32.), (52., 50.)] { o.push(vec![vec2(x, y), vec2(x + 36., y), vec2(x + 36., y + 36.), vec2(x, y + 36.), vec2(x, y)]); },
        "halves2" => { let c = vec2(50., 50.); o.push(Ell::circle(c, 36.).all()); let d = Vec2::from_angle(-1.1) * 36.; o.push(vec![c - d, c + d]); for i in 1..5 { let u = i as f32 / 5.; let n = d.perp().normalize() * 36. * u; let w = d * (1. - u * u).sqrt(); o.push(vec![c + n - w, c + n + w]); } }
        "ladder" => for i in 0..5 { let x = 8. + i as f32 * 17.; let y = 74. - i as f32 * 14.; o.push(vec![vec2(x, 88.), vec2(x, y), vec2(x + 14., y), vec2(x + 14., 88.), vec2(x, 88.)]); },
        "bulb" => { o.push(Ell::circle(vec2(50., 38.), 26.).arc(2.2, 7.22)); let a = Ell::circle(vec2(50., 38.), 26.); let (p, q) = (a.at(2.2), a.at(7.22)); o.push(vec![p, vec2(40., 72.), vec2(60., 72.), q]); for y in [79., 86.] { o.push(vec![vec2(42., y), vec2(58., y)]); } }
        "sunset" => { o.push(vec![vec2(6., 64.), vec2(94., 64.)]); let e = Ell::circle(vec2(50., 64.), 20.); o.push(e.arc(PI, TAU)); for i in 0..5 { let d = Vec2::from_angle(PI + PI * (i as f32 + 0.5) / 5.); o.push(vec![vec2(50., 64.) + d * 28., vec2(50., 64.) + d * 40.]); } for (y, w) in [(74., 28.), (84., 16.)] { o.push(vec![vec2(50. - w, y), vec2(50. + w, y)]); } }
        "one" => for i in 0..9 { let c = vec2(22. + (i % 3) as f32 * 28., 22. + (i / 3) as f32 * 28.); o.push(Ell::circle(c, 9.).all()); if i == 5 { for j in 1..4 { o.push(Ell::circle(c, 9. - j as f32 * 2.2).all()); } } },
        "stairs" | "car" | "cart" => return sign(&format!("m-{n}")),
        n if n.starts_with("m-") => { let n = &n[2..]; let m = super::drills::model(n, &mut Rng::new(1)); let v = super::drills::fit(&m, Cam { yaw: if n == "stairs" { 0.7 } else { 0.55 }, pitch: 0.45, ..Cam::default() }, vec2(50., 50.), 42.); o = super::drills::parts(&m, &v).into_iter().filter(|p| p.need == Need::Must).map(|p| p.line.points()).collect(); }
        "wheel" => { let s = |x: f32, y: f32| q(x * 0.9 * 0.75, y * 0.9, 2.5 + (x + 1.) * 0.9 * 0.66); for (a, b) in [((-1., -1.), (1., -1.)), ((1., -1.), (1., 1.)), ((1., 1.), (-1., 1.)), ((-1., 1.), (-1., -1.))] { o.push(vec![s(a.0, a.1), s(b.0, b.1)]); } o.push((0..=60).map(|i| { let a = i as f32 / 60. * TAU; s(a.cos(), a.sin()) }).collect()); }
        "tower" => solid(&Eye::new(70., vec2(50., 50.), 0.6), &[Block::new(vec3(0., -0.6, 3.4), vec3(0.7, 1.9, 0.7), 0.7)], &mut o),
        "game" => { let c = vec2(50., 52.); let (a, b, u) = (vec2(30., 15.), vec2(-30., 15.), vec2(0., -30.)); let t = c - (a + b) * 0.5 + u * 0.4; let p = [t, t + a, t + a + b, t + b]; for i in 0..4 { o.push(vec![p[i], p[(i + 1) % 4]]); } for i in 1..4 { o.push(vec![p[i], p[i] - u]); } o.push(vec![p[1] - u, p[2] - u]); o.push(vec![p[2] - u, p[3] - u]); }
        "layers" => { o.push(bezier(vec2(6., 60.), vec2(26., 14.), vec2(44., 30.), vec2(60., 60.), 30)); o.push(bezier(vec2(44., 42.), vec2(62., 20.), vec2(82., 34.), vec2(94., 60.), 30)); o.push(vec![vec2(6., 60.), vec2(94., 60.)]); o.push(vec![vec2(22., 94.), vec2(26., 6.)]); o.push(vec![vec2(38., 94.), vec2(34., 6.)]); }
        _ => return None,
    }
    // As large as the board allows.
    let (lo, hi) = bounds(o.iter().flatten().copied()); let k = 84.0 / (hi - lo).max_element(); for v in &mut o { for p in v { *p = (*p - (lo + hi) * 0.5) * k + vec2(50.0, 50.0); } }
    Some(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{judge::*, sim::*};
    pub const SHAPES: [(&str, &str); 16] = [("room", ""), ("room", "door"), ("front", ""), ("stand", ""), ("corner", ""), ("corner", "n=3"), ("middle", ""), ("posts", ""), ("tiles", ""), ("roof", ""), ("wall", ""), ("street", ""), ("tower", ""), ("tower", "down"), ("shadow", ""), ("shadow", "lamp")];
    fn bag(s: &str, more: &str) -> Bag { let l: &'static str = Box::leak(format!("shape={s} {more}").into_boxed_str()); crate::course::plan::bag(l.split_whitespace()) }
    #[test] fn lines_meet_where_they_should() {
        let e = Eye::new(500.0, vec2(600.0, 350.0), 0.0); let mut r = Rng::new(3);
        for _ in 0..200 { let t = r.to(-1.2, 1.2); let a = vec3(r.to(-2., 2.), r.to(-2., 2.), 3.0); let v = e.vp(way(t)); let (p, q) = (e.on(a), e.on(a + way(t) * 1.5)); assert!((v.y - 350.0).abs() < 0.2); assert!(turn(q - p, v - p).abs() < 0.2, "{t}"); }
        // Someone as tall as the eye is high touches the horizon, wherever they stand.
        for z in [2.0, 5.0, 20.0] { assert!((e.on(vec3(1.0, 0.0, z)).y - e.level()).abs() < 0.1); }
        // Lines agree with the faces.
        let b = Block::new(vec3(0.4, -1.5, 4.0), vec3(0.5, 0.6, 0.8), 0.7); let l = lines(&e, &[b]); assert_eq!(l.iter().filter(|p| p.need == Need::Must).count(), 9);
        let f: Vec<Vec2> = b.faces(&e, 1.0).into_iter().flat_map(|f| f.p).collect(); for p in l.iter().filter(|p| p.need == Need::Must) { for q in p.line.points() { assert!(f.iter().any(|g| g.distance(q) < 0.6), "{q} {f:?}"); } }
    }
    #[test] fn scenes_are_told_apart() {
        for (s, m) in SHAPES {
            let b = bag(s, m); let mut r = Rng::new(21); let mut t = [[0; 3]; 5]; let mut faults = vec![];
            for _ in 0..30 {
                let Some(p) = page("place", &b, &mut r) else { if std::env::var_os("LOOK").is_some() { eprintln!("NO PAGE {s} {m}"); break; } panic!("no page for {s} {m}") }; let f = p.form.as_ref().unwrap();
                let go = |hand: Hand, rays: bool, off: f32, r: &mut Rng, band: f32| { let mut o: Vec<Stroke> = vec![]; for q in &f.parts { let mut w = q.line.points(); if q.need == Need::Must { if off != 0.0 && matches!(q.family, 1 | 2) { w[1] = w[0] + Vec2::from_angle(off).rotate(w[1] - w[0]); } o.push(hand.draw(&w, r)); } else if rays { o.push(hand.draw(&w, r)); } } r.mix(&mut o); scene(&f.parts, &o.iter().collect::<Vec<_>>(), band) };
                let v = [go(SURE, false, 0.0, &mut r, 1.0), go(SURE, true, 0.0, &mut r, 1.0), go(LEARNER, false, 0.0, &mut r, 1.4), go(Hand { miss: 34.0, ..POOR }, false, 0.0, &mut r, 1.4), go(SURE, false, 0.14, &mut r, 1.4)];
                for (i, v) in v.iter().enumerate() { t[i][v.level as usize] += 1; } if v[0].level != Level::Good { faults.push(v[0].fault); } if v[1].level != Level::Good { faults.push(v[1].fault); }
            }
            eprintln!("{s} {m}: sure {:?} with helpers {:?} learner {:?} poor {:?} turned {:?} {:?}", t[0], t[1], t[2], t[3], t[4], &faults[..faults.len().min(6)]);
            if std::env::var_os("LOOK").is_some() { continue; }
            assert!(t[0][2] >= 25 && t[1][2] >= 25 && t[2][2] + t[2][1] >= 27 && t[3][2] <= if s == "tiles" { 15 } else { 5 }, "{s} {m}");
            if !matches!(s, "middle" | "posts" | "tiles" | "roof" | "shadow") { assert!(t[4][2] <= if s == "wall" { 14 } else { 5 }, "{s} {m} turned"); }
        }
    }
    #[test] fn seen_right() {
        for (kind, more) in [("toward", "n=8"), ("toward", "n=8 vp=2"), ("level", ""), ("meet", ""), ("wheel", ""), ("people", "")] {
            let b = bag("x", more); let mut r = Rng::new(5); let (mut n, mut good, mut poor, mut own) = (0, 0, 0, 0);
            for _ in 0..40 { let p = page(kind, &b, &mut r).unwrap(); for (i, a) in p.aims.iter().enumerate() { n += 1; let w = a.points(); let w = match a { Aim::Wheel(e) => e.arc(0.3, 12.9), _ if w.len() == 1 => vec![w[0], w[0] + 0.5], _ => w }; let s = SURE.draw(&w, &mut r); good += look(a, &s, 1.0).good() as i32; let off = if matches!(a, Aim::Level(..) | Aim::Find(..)) { vec2(0.0, 40.0 * r.sign()) } else { Vec2::ZERO }; poor += look(a, &Hand { miss: 60.0, ..POOR }.draw(&w.iter().map(|q| *q + off).collect::<Vec<_>>(), &mut r), 1.4).good() as i32; let best = (0..p.aims.len()).min_by(|x, y| p.aims[*x].far(&s).total_cmp(&p.aims[*y].far(&s))).unwrap(); own += (best == i) as i32; } }
            println!("{kind} {more}: {n} good {good} poor {poor} own {own}"); assert!(good * 100 >= n * 90 && poor * 100 <= n * 20 && own * 100 >= n * 98, "{kind} {more}");
        }
    }
}
