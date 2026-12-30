//! Tones: a sheet to paint on, forms in the light, and how well a painting tells where the light is.
use super::{drills::{self, Page}, geo::*, judge::*, plan::Bag, solid::*};
use glam::{Mat4, Vec2, Vec3, vec2, vec3};
use std::{f32::consts::{PI, TAU}, rc::Rc};

pub const W: usize = 1200;
pub const H: usize = 800;
pub type Rgb = [u8; 3];

/// What a stroke does on the sheet; 0 is a line of ink above it.
pub const BRUSH: u8 = 1;
pub const BLEND: u8 = 2;
pub const FILL: u8 = 3;
pub const RUB: u8 = 4;

/// Greys from light to dark.
pub fn greys(n: usize) -> Vec<Rgb> {
    match n { 2 => vec![[226, 221, 211], [92, 88, 90]], 3 => vec![[226, 221, 211], [158, 152, 146], [80, 76, 79]], _ => (0..n).map(|i| { let u = i as f32 / (n as f32 - 1.0); let v = 230.0 + (46.0 - 230.0) * u; [v as u8, (v - 5.0 + 3.0 * u) as u8, (v - 14.0 + 16.0 * u) as u8] }).collect() }
}
/// The colours a free page offers.
pub fn palette(b: &Bag) -> Vec<Rgb> { match b.get("set") { Some(s) => super::color::palette(s), None => greys(b.num("tones", 5.0) as usize) } }
pub fn palette_of(n: &str) -> Vec<Rgb> { super::color::palette(n) }
/// How light a colour looks, 0 to 1.
pub fn light(c: Rgb) -> f32 { let f = |v: u8| (v as f32 / 255.0).powf(2.2); (0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])).powf(1.0 / 2.2) }

/// The sheet: colours that cover each other, as paint does.
pub struct Sheet { pub px: Vec<[u8; 4]>, /// Paint stays inside this.
    pub mask: Option<Rc<Vec<bool>>>, /// Changed since it was last shown: left, top, right, bottom.
    pub dirty: Option<[usize; 4]>, back: Vec<([usize; 4], Vec<u8>)>, before: Vec<[u8; 4]>, touched: Option<[usize; 4]>, gone: f32 }
fn join(a: Option<[usize; 4]>, b: [usize; 4]) -> Option<[usize; 4]> { Some(match a { None => b, Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])] }) }
impl Sheet {
    pub fn new(mask: Option<Rc<Vec<bool>>>) -> Self { Self { px: vec![[0; 4]; W * H], mask, dirty: Some([0, 0, W, H]), back: vec![], before: vec![], touched: None, gone: 0.0 } }
    pub fn is_empty(&self) -> bool { self.px.iter().all(|p| p[3] == 0) }
    fn dab(&mut self, kind: u8, c: Rgb, p: Vec2, r: f32) {
        let e = r + 1.5; let b = [(p.x - e).max(0.0) as usize, (p.y - e).max(0.0) as usize, ((p.x + e).max(0.0) as usize + 1).min(W), ((p.y + e).max(0.0) as usize + 1).min(H)];
        if b[0] >= b[2] || b[1] >= b[3] { return; }
        let old: Vec<[u8; 4]> = if kind == BLEND { (b[1]..b[3]).flat_map(|y| self.px[y * W + b[0]..y * W + b[2]].to_vec()).collect() } else { vec![] };
        let (bw, bh) = (b[2] - b[0], b[3] - b[1]);
        for y in b[1]..b[3] { for x in b[0]..b[2] {
            let i = y * W + x; if self.mask.as_ref().is_some_and(|m| !m[i]) { continue; }
            let d = vec2(x as f32 + 0.5, y as f32 + 0.5).distance(p); let a = (r + 0.5 - d).clamp(0.0, 1.0); if a <= 0.0 { continue; }
            let q = &mut self.px[i];
            match kind {
                RUB => q[3] = (q[3] as f32 * (1.0 - a)) as u8,
                BLEND => {
                    if q[3] == 0 { continue; }
                    // Each point takes on some of what lies around it.
                    let s = (r * 0.42).max(2.0); let mut m = [0f32; 4];
                    for k in 0..8 { let t = k as f32 * TAU / 8.0 + (x % 3) as f32; let (u, v) = ((x as f32 + t.cos() * s) as i32 - b[0] as i32, (y as f32 + t.sin() * s) as i32 - b[1] as i32); if u < 0 || v < 0 || u >= bw as i32 || v >= bh as i32 { continue; } let o = old[v as usize * bw + u as usize]; if o[3] < 128 { continue; } for j in 0..3 { m[j] += o[j] as f32; } m[3] += 1.0; }
                    if m[3] > 0.0 { let k = 0.42 * (1.0 - (d / r).powi(2)).max(0.0); for j in 0..3 { q[j] = (q[j] as f32 + (m[j] / m[3] - q[j] as f32) * k).round() as u8; } }
                }
                _ => { let old = q[3] as f32 / 255.0; let all = a + old * (1.0 - a); for j in 0..3 { q[j] = ((c[j] as f32 * a + q[j] as f32 * old * (1.0 - a)) / all).round() as u8; } q[3] = (all * 255.0) as u8; }
            }
        } }
        self.dirty = join(self.dirty, b); self.touched = join(self.touched, b);
    }
    /// Takes in what is new of a stroke; `from`: how many of its points were there before.
    pub fn go(&mut self, s: &Stroke, from: usize) {
        let Some((kind, c)) = s.paint else { return };
        if from == 0 { self.before = self.px.clone(); self.touched = None; self.gone = 0.0; }
        if kind == FILL || s.dots.is_empty() { return; }
        let r = |d: &Dot| s.fat() * 0.5 * if s.mouse { 1.0 } else { 0.62 + 0.5 * d.k };
        if from == 0 { self.dab(kind, c, s.dots[0].p, r(&s.dots[0])); }
        for i in from.max(1)..s.dots.len() { let (a, b) = (s.dots[i - 1], s.dots[i]); let l = a.p.distance(b.p); let step = (s.fat() * if kind == BLEND { 0.16 } else { 0.1 }).max(1.2); let mut t = step - self.gone; while t <= l { let u = t / l; self.dab(kind, c, a.p.lerp(b.p, u), r(&a) + (r(&b) - r(&a)) * u); t += step; } self.gone = l - (t - step); }
    }
    /// Pours colour into a place that is closed by `wall`.
    pub fn pour(&mut self, s: &Stroke, wall: &dyn Fn(usize) -> u16) {
        let Some((_, c)) = s.paint else { return }; let p = s.dots[0].p; if p.x < 0.0 || p.y < 0.0 || p.x >= W as f32 || p.y >= H as f32 { return; }
        let from = p.y as usize * W + p.x as usize; let id = wall(from); if id == u16::MAX { return; }
        let mut seen = vec![false; W * H]; let mut todo = vec![from]; seen[from] = true; let mut b = [W, H, 0, 0];
        while let Some(i) = todo.pop() { let (x, y) = (i % W, i / W); b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)]; for j in [(x > 0).then(|| i - 1), (x + 1 < W).then(|| i + 1), (y > 0).then(|| i - W), (y + 1 < H).then(|| i + W)].into_iter().flatten() { if !seen[j] && wall(j) == id { seen[j] = true; todo.push(j); } } }
        // A little under the lines around it, so that no light gap stays.
        for _ in 0..2 { let was = seen.clone(); for y in b[1].max(1) - 1..(b[3] + 1).min(H) { for x in b[0].max(1) - 1..(b[2] + 1).min(W) { let i = y * W + x; if !was[i] && wall(i) == u16::MAX && (x > 0 && was[i - 1] || x + 1 < W && was[i + 1] || y > 0 && was[i - W] || y + 1 < H && was[i + W]) { seen[i] = true; } } } b = [b[0].max(1) - 1, b[1].max(1) - 1, (b[2] + 1).min(W), (b[3] + 1).min(H)]; }
        for y in b[1]..b[3] { for x in b[0]..b[2] { let i = y * W + x; if seen[i] && self.mask.as_ref().is_none_or(|m| m[i]) { self.px[i] = [c[0], c[1], c[2], 255]; } } }
        self.dirty = join(self.dirty, b); self.touched = join(self.touched, b);
    }
    /// The stroke is done; keeps what it covered, for taking it back.
    pub fn done(&mut self) {
        let b = self.touched.take().unwrap_or([0; 4]);
        let v: Vec<u8> = (b[1]..b[3]).flat_map(|y| self.before[y * W + b[0]..y * W + b[2]].iter().flatten().copied().collect::<Vec<u8>>()).collect();
        self.back.push((b, lz4_flex::compress_prepend_size(&v))); self.before = vec![];
    }
    pub fn undo(&mut self) {
        let Some((b, v)) = self.back.pop() else { return }; let Ok(v) = lz4_flex::decompress_size_prepended(&v) else { return };
        if b[2] > b[0] { for (n, c) in v.chunks(4).enumerate() { let (x, y) = (b[0] + n % (b[2] - b[0]), b[1] + n / (b[2] - b[0])); self.px[y * W + x] = [c[0], c[1], c[2], c[3]]; } self.dirty = join(self.dirty, b); }
    }
    /// Nothing before this can be taken back.
    pub fn forget(&mut self) { self.back.clear(); }
    /// Everything once more, from a kept drawing.
    pub fn of(strokes: &[Stroke], walls: Option<&[u16]>, mask: Option<Rc<Vec<bool>>>) -> Self {
        let mut s = Self::new(mask); let ink: Vec<u16>;
        let w: &[u16] = match walls { Some(w) => w, None => { ink = lines(strokes.iter().filter(|s| s.paint.is_none())); &ink } };
        for q in strokes.iter().filter(|q| q.paint.is_some()) { s.go(q, 0); if q.paint.unwrap().0 == FILL { s.pour(q, &|i| w[i]); } s.touched = None; } s.before = vec![]; s
    }
    /// The colour at a place, on paper.
    pub fn at(&self, i: usize, paper: Rgb) -> Rgb { let p = self.px[i]; let a = p[3] as f32 / 255.0; [0, 1, 2].map(|j| (p[j] as f32 * a + paper[j] as f32 * (1.0 - a)).round() as u8) }
}
/// Lines of ink as walls that stop poured colour.
pub fn lines<'a>(strokes: impl Iterator<Item = &'a Stroke>) -> Vec<u16> {
    let mut w = vec![0u16; W * H];
    for s in strokes { for d in s.dots.windows(2) { let l = d[0].p.distance(d[1].p); let n = (l / 0.8).ceil().max(1.0) as usize; let r = (s.fat() * 0.32).max(0.9); for i in 0..=n { let p = d[0].p.lerp(d[1].p, i as f32 / n as f32); for y in (p.y - r).floor() as i32..=(p.y + r).ceil() as i32 { for x in (p.x - r).floor() as i32..=(p.x + r).ceil() as i32 { if x >= 0 && y >= 0 && x < W as i32 && y < H as i32 && vec2(x as f32 + 0.5, y as f32 + 0.5).distance(p) <= r + 0.3 { w[y as usize * W + x as usize] = u16::MAX; } } } } } }
    w
}

/// What a point of a picture shows.
#[derive(Clone, Copy)]
pub struct Spot { pub n: Vec3, pub p: Vec3, pub of: u16, /// Flat sides are counted; 0 is a round one.
    pub face: u8 }
/// Looks through every point of a part of the page: left, top, width, height.
pub fn look_at(m: &Model, v: &View, at: [usize; 4]) -> Vec<Option<Spot>> {
    // First only which piece is in front; what it looks like is worked out once for each point.
    struct Bit { q: [Vec2; 3], iz: [f32; 3], p: [Vec3; 3], n: [Vec3; 3], of: u16, face: u8 }
    let [x0, y0, w, h] = at; let mut z = vec![0f32; w * h]; let mut top = vec![u32::MAX; w * h]; let mut bits: Vec<Bit> = vec![]; let o = vec2(x0 as f32, y0 as f32); let eye = v.cam.eye(); const OF_BALL: u32 = 1 << 31;
    let (right, up, f) = v.cam.axes(); let kk = (v.cam.fov * 0.5).tan() / v.size; let dir = |p: Vec2| { let d = (p + o - v.at) * kk; f + right * d.x - up * d.y };
    for (of, s) in m.solids.iter().enumerate() {
        let back = s.put.inverse(); let r = back.transpose(); let mut faces: Vec<Vec3> = vec![];
        if let Shape::Ball(size) = &s.shape {
            // A ball needs no pieces: a ray meets it or not.
            let (a, b) = { let c = s.put.transform_point3(Vec3::ZERO); let far = (0..3).map(|i| s.put.col(i).truncate().length()).fold(0.0, f32::max) * size; let d = v.depth(c); let q = v.on(c) - o; let r = far / (d * d - far * far).max(0.01).sqrt() * v.size / (v.cam.fov * 0.5).tan() * 1.35 + 2.0; (q - r, q + r) };
            let (o_, base) = (back.transform_point3(eye), OF_BALL | of as u32); let cc = o_.length_squared() - size * size;
            for y in a.y.max(0.0) as usize..(b.y.max(0.0) as usize).min(h) { for x in a.x.max(0.0) as usize..(b.x.max(0.0) as usize).min(w) { let d = back.transform_vector3(dir(vec2(x as f32 + 0.5, y as f32 + 0.5))); let (aa, bb) = (d.length_squared(), d.dot(o_)); let e = bb * bb - aa * cc; if e < 0.0 { continue; } let t = (-bb - e.sqrt()) / aa; let i = y * w + x; if t > 0.0 && 1.0 / t > z[i] { z[i] = 1.0 / t; top[i] = base; } } }
            continue;
        }
        for t in s.shape.mesh() {
            let p = [0, 1, 2].map(|i| s.put.transform_point3(t[i])); let n = [3, 4, 5].map(|i| r.transform_vector3(t[i]).normalize_or_zero());
            let face = if n[0].distance(n[1]) + n[1].distance(n[2]) < 1e-4 { match faces.iter().position(|f| f.distance(n[0]) < 0.02) { Some(i) => i as u8 + 1, None => { faces.push(n[0]); faces.len() as u8 } } } else { 0 };
            // The far side of a closed form.
            if (0..3).all(|i| n[i].dot(eye - p[i]) < -0.02) { continue; }
            let q = p.map(|p| v.on(p) - o); let iz = p.map(|p| 1.0 / v.depth(p).max(0.05)); let area = (q[1] - q[0]).perp_dot(q[2] - q[0]); if area.abs() < 1e-6 { continue; }
            let (lo, hi) = bounds(q); if hi.x < 0.0 || hi.y < 0.0 || lo.x > w as f32 || lo.y > h as f32 { continue; } let id = bits.len() as u32;
            // One over the depth runs evenly over the page.
            let side = |i: usize| { let (a, b) = (q[(i + 1) % 3], q[(i + 2) % 3]); let e = (b - a) / area; (vec2(-e.y, e.x), -(e.x * a.y - e.y * a.x)) }; let e = [side(0), side(1), side(2)];
            let slope: f32 = (0..3).map(|i| e[i].0.x * iz[i]).sum();
            for y in lo.y.floor().max(0.0) as usize..(hi.y.ceil() as usize).min(h) { let (a, b) = span(&q, y as f32 + 0.5, lo.x.floor().max(0.0) as usize, (hi.x.ceil() as usize).min(w)); if a >= b { continue; }
                let c = vec2(a as f32 + 0.5, y as f32 + 0.5); let mut k = [0, 1, 2].map(|i| e[i].0.dot(c) + e[i].1); let mut d = k[0] * iz[0] + k[1] * iz[1] + k[2] * iz[2];
                for i in y * w + a..y * w + b { if k[0] >= -1e-3 && k[1] >= -1e-3 && k[2] >= -1e-3 && d > z[i] { z[i] = d; top[i] = id; } for j in 0..3 { k[j] += e[j].0.x; } d += slope; }
            }
            bits.push(Bit { q, iz, p, n, of: of as u16, face });
        }
    }
    let turned: Vec<(Mat4, Mat4)> = m.solids.iter().map(|s| { let b = s.put.inverse(); (b, b.transpose()) }).collect();
    top.iter().enumerate().map(|(i, t)| { if *t != u32::MAX && t & OF_BALL != 0 { let of = (t & 0xffff) as usize; let p = eye + dir(vec2((i % w) as f32 + 0.5, (i / w) as f32 + 0.5)) / z[i]; let (b, r) = &turned[of]; return Some(Spot { n: r.transform_vector3(b.transform_point3(p)).normalize_or_zero(), p, of: of as u16, face: 0 }); }
        let b = bits.get(*t as usize)?; let c = vec2((i % w) as f32 + 0.5, (i / w) as f32 + 0.5); let area = (b.q[1] - b.q[0]).perp_dot(b.q[2] - b.q[0]); let mut k = [0f32; 3]; for j in 0..3 { let (p, q) = (b.q[(j + 1) % 3], b.q[(j + 2) % 3]); k[j] = (q - p).perp_dot(c - p) / area * b.iz[j]; } let d = k[0] + k[1] + k[2]; let k = k.map(|k| k / d);
        Some(Spot { n: if b.face > 0 { b.n[0] } else { (b.n[0] * k[0] + b.n[1] * k[1] + b.n[2] * k[2]).normalize_or_zero() }, p: b.p[0] * k[0] + b.p[1] * k[1] + b.p[2] * k[2], of: b.of, face: b.face }) }).collect()
}
/// How dark a point is, counted from 1 (light) in steps of the scale `n`, before it is rounded.
pub fn depth_of(m: &Model, s: &Spot, sun: Vec3, n: usize) -> f32 {
    let mut d = s.n.dot(sun);
    // Something stands between it and the light.
    if d > 0.0 && m.solids.len() > 1 && m.solids.iter().enumerate().any(|(i, q)| i as u16 != s.of && q.hit(s.p + s.n * 0.01, sun).is_some_and(|t| t > 0.01)) { d = -0.12; }
    let f = |a: &[(f32, f32)]| { if d >= a[0].0 { return a[0].1; } for w in a.windows(2) { if d >= w[1].0 { return w[1].1 + (w[0].1 - w[1].1) * (d - w[1].0) / (w[0].0 - w[1].0); } } a[a.len() - 1].1 };
    match n {
        2 => f(&[(0.35, 1.0), (0.08, 1.5), (-0.12, 2.0)]),
        3 => f(&[(0.95, 1.0), (0.5, 1.5), (0.3, 2.0), (0.08, 2.5), (-0.1, 3.0)]),
        // Five steps: light, half light, quarter light, light thrown back, and the darkest, which lies beside the edge of the light.
        _ => { if d > -0.1 { f(&[(1.0, 1.0), (0.8, 1.5), (0.62, 2.0), (0.45, 2.5), (0.26, 3.0), (0.1, 3.6), (0.02, 4.5), (-0.1, 5.0)]) } else { let b = (-d - 0.42).max(-s.n.y - 0.35); 5.0 - ((b + 0.12) / 0.24).clamp(0.0, 1.0) } }
    }
}
pub fn tint(pal: &[Rgb], f: f32, soft: bool) -> Rgb {
    let f = f.clamp(1.0, pal.len() as f32) - 1.0; let f = if soft { f } else { let i = (f + 0.5) as i32 as f32; let e = f + 0.5 - i; let w = 0.04; if e < w && i > 0.0 { i - 0.5 + 0.5 * e / w } else if e > 1.0 - w { i + 0.5 * (e - 1.0 + w) / w } else { i } };
    let i = (f as usize).min(pal.len() - 1); let j = (i + 1).min(pal.len() - 1); let u = f - i as f32; [0, 1, 2].map(|k| (pal[i][k] as f32 + (pal[j][k] as f32 - pal[i][k] as f32) * u + 0.5) as u8)
}

/// A page to paint: what is right where.
#[derive(Clone, Default)]
pub struct Task {
    pub pal: Vec<Rgb>, /// For each point 0: nothing, otherwise the place in the palette, from 1.
    pub want: Rc<Vec<u8>>, /// Areas that belong together.
    pub area: Rc<Vec<u16>>, /// Where poured colour stops.
    pub walls: Rc<Vec<u16>>, pub mask: Option<Rc<Vec<bool>>>,
    pub soft: bool, /// Edges between two steps on round forms: a point, and which way it gets darker.
    pub edge: Vec<(Vec2, Vec2, bool)>,
    /// The palette can be asked for a colour of the page.
    pub pick: bool, /// The answer, to put beside the painting at the end.
    pub answer: Option<Rc<Pic>>, pub floor: bool, /// Colours are mixed, not taken from a set.
    pub mix: bool }
/// What to say about a wrong place: squares of 8, or for plain patches the right colour in the middle of each.
pub type Wrong = (Vec<Vec2>, Vec<(Vec2, Rgb)>);
/// A picture that lies on the page.
#[derive(Clone, Default)]
pub struct Pic { pub at: [usize; 4], pub px: Vec<[u8; 4]> }

fn sun_for(b: &Bag, cam: &Cam, r: &mut Rng) -> Vec3 {
    let (right, up, f) = cam.axes(); let s = r.sign(); let side = r.to(0.5, 1.15); let high = match b.text("sun", "any") { "low" => r.to(0.25, 0.4), "back" => r.to(0.7, 0.95), _ => r.to(0.55, 0.95) };
    let front = if b.text("sun", "any") == "back" { -r.to(0.35, 0.6) } else { r.to(0.15, 0.85) };
    (right * s * side + up * high - f * front).normalize()
}
/// A form in the light, painted beside its model.
fn shade(b: &Bag, r: &mut Rng) -> Option<Page> {
    let n = b.num("n", 3.0) as usize; let shown = b.on("show"); let soft = b.on("soft"); let floor = b.on("floor");
    let name = { let v: Vec<&str> = b.text("shape", "box").split(',').collect(); v[r.below(v.len())] };
    let (cam, turn) = drills::pose(b, r); let cam = Cam { pitch: if floor { r.to(0.42, 0.6) } else { cam.pitch }, ..cam }; let cam = if name == "slime" || name == "ball" { Cam { yaw: r.to(0.2, 0.6) * r.sign(), ..cam } } else { cam };
    let kind = b.get("stuff").map(|k| { let v: Vec<&str> = k.split(',').collect(); v[r.below(v.len())] });
    let mut m = drills::model(name, r).turned(turn); if name == "ball" { m.marks.clear(); }
    let sun = sun_for(b, &cam, r); if sun.y < 0.28 { return None; }
    let low = m.solids.iter().flat_map(|s| s.shape.mesh().into_iter().map(move |t| s.put.transform_point3(t[0]).y)).fold(f32::MAX, f32::min);
    let v = drills::fit(&m, cam, vec2(300.0, if floor { 360.0 } else { 400.0 }), if floor { 165.0 } else { 225.0 });
    let pal = match b.get("c") { Some(c) => { let v: Vec<&str> = c.split(',').collect(); let base = super::color::named(v[r.below(v.len())]); let context = match b.text("lighting","neutral") { "warm_cool" => super::color::RampLight::WarmCool, "cool_warm" => super::color::RampLight::CoolWarm, _ => super::color::RampLight::Neutral }; if n == 2 { let p = super::color::ramp_in(base, 5, context); vec![p[1], p[4]] } else if n == 3 { let p = super::color::ramp_in(base, 5, context); vec![p[1], p[2], p[4]] } else { super::color::ramp_in(base, n, context) } } None => greys(n) }; let at = [0, 0, 600, H]; let spots = look_at(&m, &v, at);
    let deep: Vec<Option<f32>> = spots.iter().map(|s| s.as_ref().map(|s| match kind { Some(k) => 1.0 + (1.0 - super::light::stuff(k, s, v.cam.eye(), sun)) * (n - 1) as f32, None => depth_of(&m, s, sun, n) })).collect();
    // Flat sides have to be told apart easily; a side that is nearly between two tones only confuses.
    let mut flat: std::collections::HashMap<(u16, u8), (f32, u32)> = Default::default(); let mut all = 0u32; let mut seen = vec![0u32; n + 1];
    for (s, d) in spots.iter().zip(&deep) { if let (Some(s), Some(d)) = (s, d) { all += 1; seen[(d + 0.5) as usize] += 1; if s.face > 0 && s.n.dot(sun) > -0.05 { let e = flat.entry((s.of, s.face)).or_insert((s.n.dot(sun), 0)); e.1 += 1; } } }
    let near = |d: f32| match n { 2 => (d - 0.08).abs() < 0.1, 3 => (d - 0.5).abs() < 0.09 || (d - 0.08).abs() < 0.08, _ => [0.8, 0.45, 0.13, 0.02].iter().any(|t| (d - t).abs() < 0.07) };
    if kind.is_none() && flat.values().any(|(d, k)| *k > 1500 && near(*d)) { return None; }
    let need = if n == 2 { 2 } else { 3 }; if seen.iter().filter(|k| **k * 25 > all).count() < need { return None; }
    let mut pg = Page::default(); let to = 600usize;
    let mut want = vec![0u8; W * H]; let mut area = vec![0u16; W * H]; let mut walls = vec![u16::MAX; W * H]; let mut mask = vec![false; W * H];
    let mut pic = vec![[0u8; 4]; 600 * H]; let mut plain = vec![[0u8; 4]; 600 * H];
    for i in 0..600 * H { let (x, y) = (i % 600, i / 600); let j = y * W + x + to; if let (Some(s), Some(d)) = (&spots[i], deep[i]) { let l = (d + 0.5).floor().clamp(1.0, n as f32); want[j] = l as u8; area[j] = 1 + s.of * 40 + if s.face > 0 { s.face as u16 } else { 20 + l as u16 }; walls[j] = 1 + s.of * 40 + s.face as u16; mask[j] = true; let c = tint(&pal, d, soft || kind.is_some()); pic[i] = [c[0], c[1], c[2], 255]; plain[i] = [236, 232, 224, 255]; } }
    if floor {
        // The ground: where the light can't reach it because the form is in the way.
        let eye = v.cam.eye(); let mut count = 0; let mut edge = false; let dark = n as u8;
        for i in 0..600 * H { if spots[i].is_some() { continue; } let (x, y) = (i % 600, i / 600); let d = v.ray(vec2(x as f32 + 0.5, y as f32 + 0.5)); let j = y * W + x + to; walls[j] = 60000; mask[j] = true; if d.y > -1e-3 { continue; } let p = eye + d * ((low - eye.y) / d.y); if m.solids.iter().any(|s| s.hit(p + Vec3::Y * 0.002, sun).is_some()) { want[j] = dark; area[j] = 60001; walls[j] = 60001; count += 1; edge |= x < 14 || x > 585 || y > H - 14; let c = pal[n - 1]; pic[i] = [c[0], c[1], c[2], 255]; } }
        if edge || count < 6000 || count > 60000 { return None; }
        // Colour that is poured can't know where the shadow ends.
        for w in walls.iter_mut() { if *w == 60001 { *w = 60000; } }
    }
    // Lines are walls, too.
    let parts = drills::parts(&m, &v);
    for p in parts.iter().filter(|p| p.need == Need::Must) { let w = p.line.points(); let t: Vec<Vec2> = w.iter().map(|q| *q + vec2(600.0, 0.0)).collect(); pg.set.flats.push(super::place::Flat { p: w, tone: 0.0, edge: 0.8 }); pg.set.flats.push(super::place::Flat { p: t, tone: 0.0, edge: 0.8 }); }
    let edge = if soft { edges(&deep, &spots, n) } else { vec![] };
    let small = Model::one(if matches!(name, "ball" | "slime") { Shape::Box(Vec3::splat(0.62)) } else { Shape::Ball(0.9) }); let sv = View { cam: Cam { pitch: 0.4, yaw: cam.yaw, ..cam }, at: vec2(128.0, 128.0), size: 40.0 / 0.9 * (cam.fov * 0.5).tan() * cam.dist };
    let mut hint = Pic { at: [68, 68, 120, 120], px: vec![[0; 4]; 120 * 120] }; let sp = look_at(&small, &sv, hint.at); for (i, s) in sp.iter().enumerate() { if let Some(s) = s { let c = tint(&pal, depth_of(&small, s, sun, n), soft); hint.px[i] = [c[0], c[1], c[2], 255]; } }
    // Where the light comes from, as an arrow beside the small form.
    let tip = v.cam.see(v.cam.eye() + sun); let d = vec2(tip.x, -tip.y).normalize_or_zero(); pg.sun = Some((sv.at, d, tip.z < -0.15, tip.z > 0.15));
    let pic = Rc::new(Pic { at, px: pic }); pg.pics.push(if shown { pic.clone() } else { Rc::new(Pic { at, px: plain }) }); if !shown { pg.pics.push(Rc::new(hint)); }
    pg.task = Some(Task { pal, want: Rc::new(want), area: Rc::new(area), walls: Rc::new(walls), mask: Some(Rc::new(mask)), soft, edge, pick: shown, answer: (!shown).then_some(pic), floor, mix: false });
    Some(pg)
}
/// Points on the edge between light and shadow of round forms, and on edges between flat sides.
fn edges(deep: &[Option<f32>], spots: &[Option<Spot>], n: usize) -> Vec<(Vec2, Vec2, bool)> {
    let mut o = vec![]; let at = if n > 3 { 4.5 } else { n as f32 - 0.5 }; let g = |x: usize, y: usize| deep.get(y * 600 + x).copied().flatten();
    for flat in [false, true] { let (dx, dy) = if flat { (0, 1) } else { (1, 0) }; for u in (40..if flat { 560 } else { H - 40 }).step_by(9) { for w in 40..if flat { H - 40 } else { 560 } {
        let (x, y) = if flat { (u, w) } else { (w, u) }; let (Some(a), Some(b)) = (g(x, y), g(x + dx, y + dy)) else { continue }; if (a < at) == (b < at) { continue; }
        // Only the way that goes more squarely across.
        if let (Some(c), Some(d)) = (g(x + 2, y).zip(g(x - 2, y)), g(x, y + 2).zip(g(x, y - 2))) && ((c.0 - c.1).abs() < (d.0 - d.1).abs()) != flat { continue; }
        let (p, q) = (spots[y * 600 + x].unwrap(), spots[(y + dy) * 600 + x + dx].unwrap()); let hard = p.of != q.of || p.face != q.face || (a - b).abs() > 0.4; let s = if b > a { 1.0 } else { -1.0 }; let (fx, fy) = (34 * dx, 34 * dy);
        if g(x - fx, y - fy).is_some() && g(x + fx, y + fy).is_some() && (hard || p.face == 0) { o.push((vec2(x as f32 + 600.5, y as f32 + 0.5), vec2(dx as f32, dy as f32) * s, hard)); }
    } } }
    o
}

/// Small lit things: say where the light comes from, where it is brightest, or where it ends.
fn cells(kind: &str, b: &Bag, r: &mut Rng) -> Page {
    let mut pg = Page::default(); let n = b.num("n", 4.0) as usize;
    for i in 0..n {
        let c = vec2(if i % 2 == 0 { 306.0 } else { 894.0 }, if n < 3 { 400.0 } else if i / 2 == 0 { 205.0 } else { 595.0 }); let (lo, hi) = (c - vec2(282.0, 185.0), c + vec2(282.0, 185.0));
        pg.set.flats.push(super::place::Flat { p: vec![lo, vec2(hi.x, lo.y), hi, vec2(lo.x, hi.y), lo], tone: 0.0, edge: 0.3 });
        for _ in 0..400 {
            let cam = Cam { yaw: r.to(-1.0, 1.0), pitch: r.to(0.25, 0.5), ..Cam::default() }; let sun = sun_for(b, &cam, r); if sun.y < 0.25 { continue; }
            let name = match kind { "sun" => ["ball", "box", "drum", "cone", "chest", "potion"][(i + r.below(2) * 3) % 6], "spot" => ["ball", "ball", "egg", "ball"][i % 4], _ => ["ball", "drum", "ball", "egg"][(i + r.below(2)) % 4] };
            let mut m = if name == "egg" { Model::one(Shape::Ball(0.9)).turned(Mat4::from_scale(vec3(0.85, 1.25, 0.85))) } else { drills::model(name, r) }; if name == "ball" { m.marks.clear(); }
            let v = if name == "egg" { View { cam, at: c, size: 125.0 * (cam.fov * 0.5).tan() * cam.dist } } else { drills::fit(&m, cam, c, 125.0) }; let at = [lo.x as usize, lo.y as usize, 564, 370];
            let tip = cam.see(cam.eye() + sun); let d = vec2(tip.x, -tip.y);
            // What can't work out anyway need not be looked at point by point.
            if match kind { "sun" => d.length() < 0.55, "spot" => { let far = v.on((sun + cam.eye().normalize()).normalize() * 1.1).distance(c); !(20.0..92.0).contains(&far) } _ => d.x.abs() < d.y.abs() * 0.5 } { continue; }
            let sp = look_at(&m, &v, at);
            let pal = greys(if kind == "sun" { 3 } else { 5 }); let mut px = vec![[0u8; 4]; 564 * 370];
            for (i, s) in sp.iter().enumerate() { if let Some(s) = s { let q = match kind { "sun" => tint(&pal, depth_of(&m, s, sun, 3), true), "spot" => tint(&pal, depth_of(&m, s, sun, 3) * 0.6 + 1.2, true), _ => [232, 228, 219] }; px[i] = [q[0], q[1], q[2], 255]; } }
            match kind {
                "sun" => { pg.aims.push(Aim::Ray(d.normalize(), lo, hi)); }
                "spot" => {
                    // It mirrors the light into the eye: halfway between both.
                    let best = sp.iter().enumerate().filter_map(|(i, s)| s.as_ref().map(|s| (i, s.n.dot((sun + (cam.eye() - s.p).normalize()).normalize())))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap(); let p = lo + vec2((best.0 % 564) as f32, (best.0 / 564) as f32); if best.1 < 0.995 || p.distance(c) < 25.0 || p.distance(c) > 85.0 { continue; } pg.aims.push(Aim::Find(p, lo, hi));
                }
                _ => {
                    // The line where the light just grazes the form.
                    let mut line: Vec<Vec2> = vec![]; for y in (0..370).step_by(4) { for x in 0..563 { let (Some(a), Some(b)) = (sp[y * 564 + x], sp[y * 564 + x + 1]) else { continue }; if a.face == 0 && b.face == 0 && (a.n.dot(sun) > 0.0) != (b.n.dot(sun) > 0.0) { line.push(lo + vec2(x as f32 + 1.0, y as f32 + 0.5)); } } }
                    // Only shapes where it runs from top to bottom in one go.
                    if line.len() < 22 || line.windows(2).any(|w| (w[0].y - w[1].y).abs() > 9.0 || w[0].y == w[1].y || w[0].distance(w[1]) > 26.0) || line.iter().map(|p| (p.x - c.x).abs()).fold(0.0, f32::max) > 110.0 { continue; }
                    pg.aims.push(Aim::Edge(line, lo, hi));
                }
            }
            if kind != "sun" { let hint = lo + vec2(66.0, 58.0); pg.suns.push((hint, d.normalize_or_zero(), tip.z < -0.15, tip.z > 0.15)); }
            for p in drills::parts(&m, &v).iter().filter(|p| p.need == Need::Must) { pg.set.flats.push(super::place::Flat { p: p.line.points(), tone: 0.0, edge: 0.75 }); }
            if kind == "term" { let mut a = vec![[0u8; 4]; 564 * 370]; for (i, s) in sp.iter().enumerate() { if let Some(s) = s { let q = tint(&greys(3), depth_of(&m, s, sun, 3), false); a[i] = [q[0], q[1], q[2], 255]; } } pg.late.push(Rc::new(Pic { at, px: a })); }
            pg.pics.push(Rc::new(Pic { at, px })); break;
        }
    }
    pg
}
/// Patches of plain tone: match one, or fill in the steps between two.
fn greymood(b: &Bag, r: &mut Rng) -> Page { let v: Vec<&str> = b.text("m", "fog").split(',').collect(); let m = v[r.below(v.len())]; let m = super::light::MOODS.iter().find(|q| q.0 == m).unwrap(); mood(greys(5), m.1.map(|k| 1 + ((1.0 - k) * 4.0).round() as u8), false, r) }
/// A place in layers, and beside it, small, how it should look. `step`: which colour of the palette belongs to each layer.
pub fn mood(mut pal: Vec<Rgb>, mut step: [u8; 5], mix: bool, r: &mut Rng) -> Page {
    if parts_of(&pal) && !mix { let mut o: Vec<usize> = (0..pal.len()).collect(); r.mix(&mut o); let p: Vec<Rgb> = o.iter().map(|i| pal[*i]).collect(); step = step.map(|s| o.iter().position(|i| *i == s as usize - 1).unwrap() as u8 + 1); pal = p; }
    let mut pg = Page::default(); let mut want = vec![0u8; W * H]; let mut area = vec![0u16; W * H]; let (at, small) = ([410usize, 60usize, 750usize, 700usize], [30usize, 60usize, 340usize, 317usize]); let mut px = vec![[0u8; 4]; small[2] * small[3]];
    let inside = |p: &[Vec2], q: Vec2| { let mut on = false; let mut j = p.len() - 1; for i in 0..p.len() { if (p[i].y > q.y) != (p[j].y > q.y) && q.x < (p[j].x - p[i].x) * (q.y - p[i].y) / (p[j].y - p[i].y) + p[i].x { on = !on; } j = i; } on };
    let land = super::light::land(); let edge: Vec<(Vec2, Vec2)> = land.iter().map(|(p, _)| bounds(p.iter().copied())).collect(); let find = |q: Vec2| land.iter().zip(&edge).rev().find(|((p, _), (a, z))| q.x >= a.x && q.x <= z.x && q.y >= a.y && q.y <= z.y && inside(p, q)).map_or(0, |((_, l), _)| *l);
    for y in 0..at[3] { for x in 0..at[2] { let l = find(vec2((x as f32 + 0.5) / 1.25, (y as f32 + 0.5) / 1.25)); let i = (y + at[1]) * W + x + at[0]; want[i] = step[l]; area[i] = l as u16 + 1; } }
    for y in 0..small[3] { for x in 0..small[2] { let mut c = [0u32; 3]; for d in 0..4 { let l = find(vec2((x as f32 + 0.25 + (d % 2) as f32 * 0.5) * 600.0 / small[2] as f32, (y as f32 + 0.25 + (d / 2) as f32 * 0.5) * 560.0 / small[3] as f32)); for j in 0..3 { c[j] += pal[step[l] as usize - 1][j] as u32; } } px[y * small[2] + x] = [(c[0] / 4) as u8, (c[1] / 4) as u8, (c[2] / 4) as u8, 255]; } }
    // Lines only where two layers meet.
    let mut lines = vec![[0u8; 4]; at[2] * at[3]]; for y in 0..at[3] { for x in 0..at[2] { let g = |x: usize, y: usize| area[(y.min(at[3] - 1) + at[1]) * W + x.min(at[2] - 1) + at[0]]; let c = g(x, y); if c != g(x + 1, y) || c != g(x, y + 1) || c != g(x + 1, y + 1) || x == 0 || y == 0 || x + 1 == at[2] || y + 1 == at[3] { for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { let j = (y + dy).min(at[3] - 1) * at[2] + (x + dx).min(at[2] - 1); lines[j] = [84, 79, 82, if dx + dy == 0 { 255 } else { lines[j][3].max(150) }]; } } } }
    pg.pics.push(Rc::new(Pic { at: small, px })); pg.over = Some(Rc::new(Pic { at, px: lines }));
    let mask: Vec<bool> = want.iter().map(|w| *w > 0).collect(); pg.task = Some(Task { pal, want: Rc::new(want), walls: Rc::new(area.clone()), area: Rc::new(area), mask: Some(Rc::new(mask)), mix, ..Task::default() }); pg
}
/// Whether there is any colour in it.
fn parts_of(p: &[Rgb]) -> bool { p.iter().any(|c| super::color::parts(*c).1 > 0.03) }
fn patches(kind: &str, b: &Bag, r: &mut Rng) -> Page {
    let mut pg = Page::default(); let n = b.num("n", 6.0) as usize;
    let mut base = greys(9); let mut want = vec![0u8; W * H]; let mut area = vec![0u16; W * H]; let mut walls = vec![u16::MAX; W * H]; let mut mask = vec![false; W * H];
    // Not in order, so that the eye has to compare.
    if !b.on("sorted") { r.mix(&mut base); }
    let mut put = |x0: f32, y0: f32, w: f32, h: f32, id: u16, tone: u8| for y in y0 as usize..(y0 + h) as usize { for x in x0 as usize..(x0 + w) as usize { let i = y * W + x; want[i] = tone; area[i] = id; walls[i] = id; mask[i] = true; } };
    let boxed = |x: f32, y: f32, w: f32, h: f32| vec![vec2(x, y), vec2(x + w, y), vec2(x + w, y + h), vec2(x, y + h), vec2(x, y)];
    let solid = |x: f32, y: f32, w: f32, h: f32, c: Rgb| Rc::new(Pic { at: [x as usize, y as usize, w as usize, h as usize], px: vec![[c[0], c[1], c[2], 255]; w as usize * h as usize] });
    if kind == "match" {
        for i in 0..n { let (x, y) = (40.0 + (i % 3) as f32 * 380.0, if n > 3 { 40.0 + (i / 3) as f32 * 370.0 } else { 230.0 }); let t = r.below(9); let mut g; loop { g = r.below(9); if (light(base[g]) - light(base[t])).abs() > 0.16 { break; } }
            pg.pics.push(solid(x, y, 360.0, 340.0, base[g])); let mut o; loop { o = r.below(9); if (light(base[o]) - light(base[t])).abs() > 0.16 && o != g { break; } }
            // The two lie on different grounds, which is what fools the eye.
            pg.pics.push(solid(x + 180.0, y, 180.0, 340.0, base[o])); pg.pics.push(solid(x + 45.0, y + 110.0, 90.0, 120.0, base[t])); put(x + 225.0, y + 110.0, 90.0, 120.0, i as u16 + 1, t as u8 + 1); pg.set.flats.push(super::place::Flat { p: boxed(x + 225.0, y + 110.0, 90.0, 120.0), tone: 0.0, edge: 1.0 }); }
    } else {
        // An even walk from light to dark.
        let k = b.num("steps", 5.0) as usize; let mut order: Vec<usize> = (0..9).collect(); order.sort_by(|a, c| light(base[*c]).total_cmp(&light(base[*a]))); let gap = 8 / (k - 1); let w = 1120.0 / k as f32;
        for row in 0..n { let h = 640.0 / n as f32; let y = 80.0 + row as f32 * h; let up = row % 2 == 1; for i in 0..k { let j = if up { k - 1 - i } else { i }; let t = order[j * gap]; let x = 40.0 + i as f32 * w; if i == 0 || i == k - 1 { pg.pics.push(solid(x, y, w, h - 60.0, base[t])); } else { put(x, y, w, h - 60.0, (row * 20 + i) as u16 + 1, t as u8 + 1); } pg.set.flats.push(super::place::Flat { p: boxed(x, y, w, h - 60.0), tone: 0.0, edge: 0.8 }); } }
    }
    pg.task = Some(Task { pal: base, want: Rc::new(want), area: Rc::new(area), walls: Rc::new(walls), mask: Some(Rc::new(mask)), ..Task::default() });
    pg
}
pub fn page(kind: &str, b: &Bag, r: &mut Rng) -> Option<Page> {
    match kind { "shade" => (0..600).find_map(|_| shade(b, r)), "match" | "scale" => Some(patches(kind, b, r)), "mood" => Some(greymood(b, r)), "sun" | "spot" | "term" => Some(cells(kind, b, r)), _ => None }
}

/// Compares a painting with the light that was there. Also answers which places are wrong, as squares of 8.
pub fn judge(t: &Task, s: &Sheet, band: f32) -> (Verdict, Wrong) {
    let n = t.pal.len(); let paper = t.pal[0]; let plain = t.answer.is_none() && !t.pick; let m = if plain { 6 } else { (8.0 * band) as usize };
    let steps: Vec<f32> = t.pal.iter().map(|c| light(*c)).collect();
    use super::color::lab; let labs: Vec<Vec3> = t.pal.iter().map(|c| lab(*c)).collect(); let colour = parts_of(&t.pal); if t.mix { return mixed(t, s, band); }
    // Tones that are next to each other in lightness, whatever order the palette has.
    let mut rank: Vec<usize> = (0..n).collect(); rank.sort_by(|a, b| steps[*b].total_cmp(&steps[*a])); let mut place = vec![0i32; n]; for (i, r) in rank.iter().enumerate() { place[*r] = i as i32; }
    let mut per: std::collections::HashMap<u16, (u32, u32, f32)> = Default::default(); let mut wrong = vec![]; let (mut all, mut right, mut any) = (0u32, 0u32, 0u32); let (mut sx, mut sy, mut sxy, mut sxx, mut syy) = (0f64, 0f64, 0f64, 0f64, 0f64); let mut used = vec![0u32; n];
    for y in (4..H).step_by(8) { for x in (4..W).step_by(8) {
        let i = y * W + x; let w = t.want[i]; let on = t.mask.as_ref().is_none_or(|k| k[i]); if !on { continue; }
        let p = s.px[i]; if p[3] > 60 { any += 1; }
        // Close to an edge nobody is held to a hair's breadth.
        let same = |j: usize| t.want[j] == w; if x < m || y < m || x + m >= W || y + m >= H || !(same(i - m) && same(i + m) && same(i - m * W) && same(i + m * W)) { continue; }
        if w == 0 { if t.floor { all += 1; let c = light(s.at(i, [244, 241, 234])); if c < light(paper) - 0.12 { wrong.push(vec2(x as f32 - 4.0, y as f32 - 4.0)); let e = per.entry(60002).or_default(); e.0 += 1; e.1 += 1; e.2 += 1.0; } else { right += 1; per.entry(60002).or_default().0 += 1; } } continue; }
        let c = light(s.at(i, if plain { [244, 241, 234] } else { paper })); let got = if plain || colour { let c = lab(s.at(i, if plain { [244, 241, 234] } else { paper })); (0..n).min_by(|a, b| labs[*a].distance(c).total_cmp(&labs[*b].distance(c))).unwrap() } else { (0..n).min_by(|a, b| (steps[*a] - c).abs().total_cmp(&(steps[*b] - c).abs())).unwrap() };
        let empty = plain && p[3] < 128; let e = place[got] - place[w as usize - 1]; used[place[got] as usize] += 1;
        let ok = !empty && if n > 3 && !plain { e.abs() <= 1 } else { e == 0 || colour && labs[got].distance(labs[w as usize - 1]) < 0.06 }; all += 1; let q = per.entry(t.area[i]).or_default(); q.0 += 1;
        if ok { right += 1; } else { q.1 += 1; q.2 += e as f32; wrong.push(vec2(x as f32 - 4.0, y as f32 - 4.0)); }
        if t.area[i] < 60000 { let (a, b) = (place[w as usize - 1] as f64, place[got] as f64); sx += a; sy += b; sxy += a * b; sxx += a * a; syy += b * b; }
    } }
    let share = right as f32 / all.max(1) as f32; let k = (all as f64).max(1.0); let cov = sxy / k - sx / k * (sy / k); let (va, vb) = ((sxx / k - (sx / k).powi(2)).max(0.0).sqrt(), (syy / k - (sy / k).powi(2)).max(0.0).sqrt());
    let areas = per.iter().filter(|(_, v)| v.0 * 40 > all || plain).count().max(1); let fine = per.values().filter(|v| (v.0 * 40 > all || plain) && v.1 * 10 <= v.0 * 4).count();
    let floor_right = t.floor.then(|| { let d = per.get(&60001).copied().unwrap_or_default(); let l = per.get(&60002).copied().unwrap_or_default(); (d.1 as f32 / d.0.max(1) as f32, l.1 as f32 / d.0.max(1) as f32) });
    let mut found: Vec<(f32, Fault)> = vec![];
    if plain {
        let mut fix = vec![]; for (a, _) in per.iter().filter(|(_, v)| v.1 * 10 > v.0 * 4) { let (mut m, mut n, mut c) = (Vec2::ZERO, 0.0, 0); for y in (4..H).step_by(8) { for x in (4..W).step_by(8) { let i = y * W + x; if t.area[i] == *a { m += vec2(x as f32, y as f32); n += 1.0; c = t.want[i]; } } } fix.push((m / n, t.pal[c as usize - 1])); }
        let off = areas - fine; let miss = off as f32 / areas as f32 / 0.3;
        let level = if off * 5 <= areas { Level::Good } else if off * 2 <= areas { Level::Near } else { Level::Off };
        return (Verdict { level, good: fine, all: areas, fault: (off > 0).then_some(if any == 0 { Fault::Bare } else { Fault::Patch }), right: vec![], wrong: vec![], again: vec![], miss }, (vec![], fix));
    }
    let miss = (1.0 - share) / (0.13 * band.sqrt());
    if any < 20 { found.push((99.0, Fault::Bare)); }
    if va > 0.2 && vb > 0.1 && cov / (va * vb) < 0.1 { found.push((2.6, Fault::Against)); }
    if va > 0.2 && vb < va * 0.45 && any >= 20 { found.push((1.8, Fault::Weak)); }
    if let Some((lost, more)) = floor_right { if lost > 0.35 { found.push((1.0 + lost, Fault::NoShadow)); } else if more > 0.35 { found.push((1.0 + more, Fault::ShadowOff)); } }
    if miss > 1.0 && let Some((a, v)) = per.iter().filter(|(a, _)| **a < 60000).max_by_key(|(_, v)| v.1) { let part = v.1 as f32 / v.0.max(1) as f32; let round = (a - 1) % 40 >= 20; found.push((miss, if round && part < 0.75 { Fault::Border } else if v.2 > 0.0 { Fault::TooDark } else { Fault::TooLight })); }
    if t.soft {
        // How sudden the change is: what happens within a few points, beside what happens over many.
        let g = |p: Vec2| light(s.at((p.y as usize).min(H - 1) * W + (p.x as usize).min(W - 1), paper)); let (mut hard, mut soft) = (vec![], vec![]);
        for (p, d, sharp) in &t.edge { if (-31..=31).step_by(3).any(|o| { let q = *p + *d * o as f32; s.px[(q.y as usize).min(H - 1) * W + (q.x as usize).min(W - 1)][3] < 128 }) { continue; } let far = g(*p - *d * 30.0) - g(*p + *d * 30.0); if far < 0.09 { continue; } let k = (-26..=26).step_by(4).map(|o| { let q = *p + *d * o as f32; (g(q - *d * 5.0) - g(q + *d * 5.0)) / far }).fold(0.0, f32::max); if *sharp { hard.push(k); } else { soft.push(k); } }
        let mid = |v: &mut Vec<f32>| { v.sort_by(f32::total_cmp); v[v.len() / 2] }; if soft.len() > 5 { let k = mid(&mut soft); if k > 0.85 { found.push((1.2 + k * 0.5, Fault::HardEdge)); } } if hard.len() > 5 { let k = mid(&mut hard); if k < 0.55 { found.push((1.5, Fault::SoftEdge)); } }
    }
    let top = found.iter().map(|f| f.0).fold(0.0, f32::max); let level = if miss <= 1.0 && top <= 1.0 { Level::Good } else if miss <= 2.4 && top < 2.5 { Level::Near } else { Level::Off };
    let fault = found.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).map(|f| f.1);
    (Verdict { level, good: (share * 100.0).round() as usize, all: 100, fault, right: vec![], wrong: vec![], again: vec![], miss: miss.max(if top > 1.0 { top.min(1.6) } else { 0.0 }) }, (wrong, vec![]))
}

/// Mixed colours: how far each patch is from the one that was asked for, and which way.
fn mixed(t: &Task, s: &Sheet, band: f32) -> (Verdict, Wrong) {
    use super::color::{lab, parts}; let mut per: std::collections::BTreeMap<u16, (Vec3, f32, f32, Vec2)> = Default::default(); let mut goal: std::collections::HashMap<u16, u8> = Default::default();
    for y in (4..H).step_by(8) { for x in (4..W).step_by(8) { let i = y * W + x; let a = t.area[i]; if t.want[i] == 0 || x < 6 || y < 6 || x + 6 >= W || y + 6 >= H || [i - 6, i + 6, i - 6 * W, i + 6 * W].iter().any(|j| t.area[*j] != a) { continue; } let e = per.entry(a).or_insert((Vec3::ZERO, 0.0, 0.0, Vec2::ZERO)); goal.insert(a, t.want[i]); e.2 += 1.0; e.3 += vec2(x as f32, y as f32); if s.px[i][3] > 128 { e.0 += lab([s.px[i][0], s.px[i][1], s.px[i][2]]); e.1 += 1.0; } } }
    let (mut worst, mut fault, mut good, mut fix, mut some) = (0.0f32, None, 0, vec![], false);
    for (a, (sum, n, all, at)) in &per { let want = t.pal[goal[a] as usize - 1]; let (miss, f) = if *n < all * 0.5 { (3.0, Fault::Bare) } else { some = true; let got = *sum / *n; let w = lab(want); let d = got - w; let (l, c) = (d.x, glam::vec2(got.y, got.z).length() - parts(want).1); let turn = (d.y * d.y + d.z * d.z - c * c).max(0.0).sqrt(); let miss = (d.x * d.x * 1.4 + d.y * d.y + d.z * d.z).sqrt() / (0.055 * band);
            (miss, if l.abs() * 1.2 >= c.abs() && l.abs() * 1.2 >= turn { if l > 0.0 { Fault::MixLight } else { Fault::MixDark } } else if c.abs() >= turn { if c > 0.0 { Fault::MixLoud } else { Fault::MixGrey } } else { Fault::MixHue }) };
        if miss <= 1.0 { good += 1; } else { fix.push((*at / *all, want)); } if miss > worst { worst = miss; fault = Some(f); } }
    let n = per.len().max(1); if !some { fault = Some(Fault::Bare); } let level = if worst <= 1.0 || good * 4 >= n * 3 && worst <= 1.6 { Level::Good } else if worst <= 2.4 && some { Level::Near } else { Level::Off };
    (Verdict { level, good, all: n, fault: fault.filter(|_| worst > 1.0), right: vec![], wrong: vec![], again: vec![], miss: worst }, (vec![], fix))
}
/// The soft borders as lines to go along with the blender.
pub fn borders(t: &Task) -> Vec<Vec<Vec2>> {
    let mut o: Vec<(u8, Vec<Vec2>)> = vec![]; let round = |i: usize| t.area[i] < 60000 && (t.area[i].max(1) - 1) % 40 >= 20;
    // Steep borders are found row by row, flat ones column by column.
    for flat in [false, true] {
        let first = o.len(); let (n, m) = if flat { (W, H) } else { (H, W) }; let id = |u: usize, w: usize| if flat { w * W + u } else { u * W + w };
        for u in (12..n - 12).step_by(9) { for w in 12..m - 12 { let (i, j) = (id(u, w), id(u, w + 1)); let (a, b) = (t.want[i], t.want[j]); if a == b || a == 0 || b == 0 || a.abs_diff(b) != 1 || !round(i) || !round(j) { continue; } let (p, l) = (vec2(u as f32 + 0.5, w as f32 + 1.0), a.min(b)); let near = |w: &Vec<Vec2>| { let q = w[w.len() - 1]; (p.y - q.y).abs() + if p.x - q.x > 20.0 || p.x <= q.x { 999.0 } else { 0.0 } }; match o[first..].iter_mut().filter(|(k, w)| *k == l && near(w) < 14.0).min_by(|a, b| near(&a.1).total_cmp(&near(&b.1))) { Some(w) => w.1.push(p), None => o.push((l, vec![p])) } } }
        if !flat { for w in &mut o { for p in &mut w.1 { *p = vec2(p.y, p.x); } } }
    }
    o.retain(|w| w.1.len() > 4); o.sort_by_key(|w| 9 - w.0); o.into_iter().map(|w| w.1).collect()
}
/// Where each step of the palette belongs.
pub fn places(t: &Task) -> Vec<Rc<Vec<bool>>> { (1..=t.pal.len() as u8).map(|l| Rc::new(t.want.iter().map(|w| *w == l).collect())).collect() }
/// Rows of strokes that would paint it right: for trying it out. `off`: how unsteady the ends are; `other`: tones swapped.
pub fn rows(t: &Task, wide: f32, off: f32, other: &dyn Fn(u8) -> u8, r: &mut Rng) -> Vec<(u8, Rgb, Vec<Vec2>)> {
    let mut o = vec![]; let step = (wide * 0.72) as usize;
    for y in (step / 2..H).step_by(step.max(2)) { let mut x = 0; while x < W { let i = y * W + x; let w = t.want[i]; if w == 0 { x += 1; continue; } let from = x; while x < W && t.want[y * W + x] == w { x += 1; } let k = other(w); if x - from < 6 { continue; } let h = wide * 0.42; let (a, b) = (from as f32 + h + r.bell() * off, x as f32 - h + r.bell() * off); let (a, b) = if b < a { ((a + b) * 0.5, (a + b) * 0.5 + 0.6) } else { (a, b) }; o.push((BRUSH, t.pal[k as usize - 1], vec![vec2(a, y as f32 + r.bell() * off * 0.3), vec2(b, y as f32 + r.bell() * off * 0.3)])); } }
    let _ = PI; o
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bag(s: &str) -> Bag { let l: &'static str = Box::leak(s.to_string().into_boxed_str()); crate::course::plan::bag(l.split_whitespace()) }
    fn painted(t: &Task, off: f32, other: &dyn Fn(u8) -> u8, r: &mut Rng) -> Sheet {
        let mut s = Sheet::new(t.mask.clone()); for (k, c, w) in rows(t, 24.0, off, other, r) { let q = Stroke { dots: super::super::geo::even(&w, 30).iter().map(|p| super::super::judge::Dot { p: *p, k: 0.5, t: 0.0 }).collect(), mouse: true, wide: 24.0, paint: Some((k, c)), ..Default::default() }; s.go(&q, 0); s.done(); } s
    }
    /// Right paintings pass, wrong ones don't, whatever the light and the form.
    #[test] fn paintings_are_judged() {
        for (kind, w) in [("shade", "shape=box,cube,house,stairs n=3"), ("shade", "shape=ball,drum,cone n=3"), ("shade", "shape=ball,drum n=5"), ("shade", "shape=stack,mushroom,chest n=2"), ("shade", "shape=box,ball n=3 floor=1"), ("shade", "shape=ball n=5 stuff=metal,glass,cloth show=1"), ("mood", "m=fog,noon,evening,night")] {
            for seed in 0..5 { let mut r = Rng::new(seed * 7 + 1); let p = page(kind, &bag(w), &mut r).unwrap_or_else(|| panic!("no page for {kind} {w}")); let t = p.task.unwrap(); let n = t.pal.len() as u8;
                let (v, _) = judge(&t, &painted(&t, 1.0, &|w| w, &mut r), 1.0); assert_eq!(v.level, Level::Good, "{kind} {w} {seed}: {} {:?}", v.good, v.fault);
                let (v, _) = judge(&t, &painted(&t, 1.0, &|w| n + 1 - w, &mut r), 1.5); assert_ne!(v.level, Level::Good, "{kind} {w} {seed} turned round");
                let (v, _) = judge(&t, &Sheet::new(t.mask.clone()), 1.5); assert_eq!((v.level, v.fault), (Level::Off, Some(Fault::Bare)), "{kind} {w} {seed}"); }
        }
    }
    /// A step back leaves the sheet as it was.
    #[test] fn paint_can_be_taken_back() {
        let mut s = Sheet::new(None); let q = |y: f32, k: u8| Stroke { dots: (0..40).map(|i| super::super::judge::Dot { p: vec2(200.0 + i as f32 * 12.0, y), k: 0.5, t: 0.0 }).collect(), mouse: true, wide: 60.0, paint: Some((k, [90, 40, 30])), ..Default::default() };
        s.go(&q(300.0, BRUSH), 0); s.done(); let a = s.px.clone(); for (y, k) in [(320.0, BRUSH), (300.0, RUB)] { s.go(&q(y, k), 0); s.done(); assert!(s.px != a); s.undo(); assert!(s.px == a, "{k}"); }
        let f = q(300.0, FILL); s.go(&f, 0); s.pour(&f, &|_| 0); s.done(); assert!(s.px.iter().all(|p| p[3] > 0)); s.undo(); assert!(s.px == a);
    }
    /// The ball that is worked out agrees with rays.
    #[test] fn a_ball_is_where_it_should_be() {
        let m = Model::one(Shape::Ball(1.0)).turned(Mat4::from_translation(vec3(0.3, 0.2, 0.1)) * Mat4::from_scale(vec3(0.8, 1.2, 0.9))); let v = View { cam: Cam { yaw: 0.4, pitch: 0.3, ..Cam::default() }, at: vec2(200.0, 200.0), size: 300.0 }; let s = look_at(&m, &v, [0, 0, 400, 400]); let mut n = 0;
        for y in (0..400).step_by(7) { for x in (0..400).step_by(7) { let d = v.ray(vec2(x as f32 + 0.5, y as f32 + 0.5)); let h = m.solids[0].hit(v.cam.eye(), d); assert_eq!(h.is_some(), s[y * 400 + x].is_some(), "{x} {y}"); if let (Some(h), Some(q)) = (h, &s[y * 400 + x]) { n += 1; assert!((v.cam.eye() + d * h).distance(q.p) < 0.01 && q.n.dot(d) < 0.05); } } } assert!(n > 200);
    }
}
