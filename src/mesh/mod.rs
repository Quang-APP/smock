//! The model: triangles with their place in the picture, and quick answers about them.
pub mod bake;
pub mod glb;
pub mod transfer;
pub mod unwrap;

use glam::{Vec2, Vec3};
use std::sync::{Arc, OnceLock};

#[derive(Clone, Default)]
pub struct Mesh {
    pub name: String,
    pub pos: Arc<Vec<Vec3>>,
    pub tri: Arc<Vec<[u32; 3]>>,
    /// For each triangle's corners: place in the picture, 0..1 from its top left.
    pub uv: Arc<Vec<[Vec2; 3]>>,
    pub normal: Arc<Vec<[Vec3; 3]>>,
    /// Which object of the file each triangle belongs to.
    pub part: Arc<Vec<u16>>,
    pub parts: Arc<Vec<String>>,
    pub from: Source,
    extra: Arc<Extra>,
}

/// Where the model came from, so that it can go back there with its new places.
#[derive(Clone, Default)]
pub enum Source {
    #[default]
    None,
    /// The file as it was, for writing it out again with everything this app does not know.
    Glb(Arc<glb::Origin>),
    /// From Blender: how many corners each object has, in the order the triangles use them.
    Blender(Arc<Vec<BlenderPart>>),
}
#[derive(Clone, Debug)]
pub struct BlenderPart { pub name: String, pub loops: u32, /// Blender's corner for each corner of our triangles.
    pub corner: Vec<u32>, pub first_tri: u32 }

#[derive(Default)]
struct Extra { typical: OnceLock<f32>, bvh: OnceLock<Bvh>, frame: OnceLock<(Vec3, Vec3)>, islands: OnceLock<(Vec<u32>, u32)>, pieces: OnceLock<(Vec<u32>, u32)> }

impl Mesh {
    /// Nothing about it changed that anybody could see.
    pub fn same(&self, o: &Mesh) -> bool {
        let (lo, hi) = self.bounds();
        let near = (hi - lo).max_element() * 1e-5;
        self.pos.len() == o.pos.len() && self.tri == o.tri && self.part == o.part && self.parts == o.parts
            && self.pos.iter().zip(o.pos.iter()).all(|(a, b)| a.abs_diff_eq(*b, near))
            && self.uv.len() == o.uv.len() && self.uv.iter().flatten().zip(o.uv.iter().flatten()).all(|(a, b)| a.abs_diff_eq(*b, 1e-5))
            && self.normal.iter().flatten().zip(o.normal.iter().flatten()).all(|(a, b)| a.abs_diff_eq(*b, 1e-3))
    }
    pub fn new(name: String, pos: Vec<Vec3>, tri: Vec<[u32; 3]>, uv: Vec<[Vec2; 3]>, normal: Vec<[Vec3; 3]>, part: Vec<u16>, parts: Vec<String>, from: Source) -> Self {
        Self { name, pos: pos.into(), tri: tri.into(), uv: uv.into(), normal: normal.into(), part: part.into(), parts: parts.into(), from, extra: Arc::default() }
    }
    pub fn with_uv(&self, uv: Vec<[Vec2; 3]>) -> Self { Self { uv: uv.into(), extra: Arc::default(), ..self.clone() } }
    /// Pairs of pixels on both sides of every cut in the picture, where the surface itself goes on.
    pub fn joints(&self, w: u32, h: u32) -> Vec<[usize; 2]> {
        let size = Vec2::new(w as f32, h as f32);
        let mut open: std::collections::HashMap<([u32; 3], [u32; 3]), (usize, usize, bool)> = Default::default();
        let mut out = vec![];
        let bits = |p: Vec3| [(p.x + 0.0).to_bits(), (p.y + 0.0).to_bits(), (p.z + 0.0).to_bits()];
        for t in 0..self.len() {
            let c = self.corners(t).map(bits);
            for e in 0..3 {
                let (a, b) = (c[e], c[(e + 1) % 3]);
                let (key, turned) = if a < b { ((a, b), false) } else { ((b, a), true) };
                let Some((o, oe, ot)) = open.remove(&key) else { open.insert(key, (t, e, turned)); continue };
                let ends = |t: usize, e: usize, turned: bool| { let u = self.uv[t]; let (a, b) = (u[e] * size, u[(e + 1) % 3] * size); (if turned { (b, a) } else { (a, b) }, (u[0] + u[1] + u[2]) * size / 3.0) };
                let (((a0, a1), am), ((b0, b1), bm)) = (ends(t, e, turned), ends(o, oe, ot));
                if a0.distance_squared(b0) + a1.distance_squared(b1) < 0.01 { continue; }
                let n = (a0.distance(a1).max(b0.distance(b1)) * 0.5).ceil().clamp(1.0, 4096.0) as usize;
                for i in 0..n {
                    let k = (i as f32 + 0.5) / n as f32;
                    // A step into the triangle, so that the pixel surely belongs to it.
                    let put = |p: Vec2, m: Vec2| { let q = p + (m - p).clamp_length_max(1.2); (q.y.clamp(0.0, size.y - 1.0) as usize) * w as usize + q.x.clamp(0.0, size.x - 1.0) as usize };
                    out.push([put(a0.lerp(a1, k), am), put(b0.lerp(b1, k), bm)]);
                }
            }
        }
        out
    }
    pub fn len(&self) -> usize { self.tri.len() }
    pub fn is_empty(&self) -> bool { self.tri.is_empty() }

    pub fn corners(&self, t: usize) -> [Vec3; 3] { self.tri[t].map(|i| self.pos[i as usize]) }
    pub fn face_normal(&self, t: usize) -> Vec3 { let [a, b, c] = self.corners(t); (b - a).cross(c - a).normalize_or_zero() }
    /// Lowest and highest corner of the box around it.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        *self.extra.frame.get_or_init(|| self.tri.iter().flatten().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), &i| { let p = self.pos[i as usize]; (a.min(p), b.max(p)) }))
    }
    /// Where the left and the right half meet: x = 0 as in Blender, unless the model stands beside it.
    pub fn middle(&self) -> f32 {
        let (a, b) = self.bounds();
        let c = (a.x + b.x) * 0.5;
        if c.abs() < (b.x - a.x) * 0.12 { 0.0 } else { c }
    }

    pub fn weights(&self, t: usize, p: Vec3) -> Vec3 {
        let [a, b, c] = self.corners(t);
        let (u, v, w) = (b - a, c - a, p - a);
        let (d00, d01, d11, d20, d21) = (u.dot(u), u.dot(v), v.dot(v), w.dot(u), w.dot(v));
        let d = d00 * d11 - d01 * d01;
        if d.abs() < 1e-20 { return Vec3::X; }
        let (y, z) = ((d11 * d20 - d01 * d21) / d, (d00 * d21 - d01 * d20) / d);
        Vec3::new(1.0 - y - z, y, z)
    }
    pub fn uv_at(&self, t: usize, p: Vec3) -> Vec2 { let w = self.weights(t, p); let u = self.uv[t]; u[0] * w.x + u[1] * w.y + u[2] * w.z }
    pub fn pos_at(&self, t: usize, q: Vec2) -> Vec3 {
        let w = weights2(self.uv[t], q);
        let c = self.corners(t);
        c[0] * w.x + c[1] * w.y + c[2] * w.z
    }
    pub fn normal_at(&self, t: usize, p: Vec3) -> Vec3 { let w = self.weights(t, p); let n = self.normal[t]; (n[0] * w.x + n[1] * w.y + n[2] * w.z).normalize_or(self.face_normal(t)) }

    /// How many pixels of the picture one unit of the model gets at a triangle.
    pub fn density(&self, t: usize, size: Vec2) -> f32 {
        let [a, b, c] = self.corners(t);
        let u = self.uv[t];
        let world = (b - a).cross(c - a).length();
        let flat = ((u[1] - u[0]) * size).perp_dot((u[2] - u[0]) * size).abs();
        if world < 1e-14 || flat < 1e-9 { return self.common_density(size); }
        (flat / world).sqrt()
    }
    /// The same for the model as a whole.
    pub fn typical(&self, size: Vec2) -> f32 {
        let k = *self.extra.typical.get_or_init(|| {
            let (mut flat, mut world) = (0.0f64, 0.0f64);
            for t in 0..self.len() { let [a, b, c] = self.corners(t); let u = self.uv[t]; world += (b - a).cross(c - a).length() as f64; flat += (u[1] - u[0]).perp_dot(u[2] - u[0]).abs() as f64; }
            if flat < 1e-9 || world <= 0.0 { 0.0 } else { (flat / world).sqrt() as f32 }
        });
        if k > 0.0 { k * (size.x * size.y).sqrt() } else { self.common_density(size) }
    }
    fn common_density(&self, size: Vec2) -> f32 { let (a, b) = self.bounds(); size.x * 0.5 / (b - a).max_element().max(1e-6) }

    /// Which way on the model the picture's x axis runs at a triangle.
    pub fn tangent(&self, t: usize) -> Vec3 {
        let [a, b, c] = self.corners(t);
        let u = self.uv[t];
        let (e1, e2, d1, d2) = (b - a, c - a, u[1] - u[0], u[2] - u[0]);
        let det = d1.perp_dot(d2);
        let n = self.face_normal(t);
        let v = if det.abs() < 1e-14 { e1 } else { (e1 * d2.y - e2 * d1.y) / det };
        (v - n * v.dot(n)).normalize_or(n.any_orthonormal_vector())
    }

    /// The box in the picture that a ball around `at` can touch within a triangle.
    pub fn reach(&self, t: usize, at: Vec3, r: f32, size: Vec2) -> Option<[f32; 4]> {
        let [a, b, c] = self.corners(t);
        let (e1, e2) = (b - a, c - a);
        let n = e1.cross(e2);
        let nn = n.length_squared();
        if nn < 1e-24 { return None; }
        let off = (at - a).dot(n) / nn.sqrt();
        if off.abs() >= r { return None; }
        let rho = (r * r - off * off).sqrt();
        let u = self.uv[t].map(|u| u * size);
        // How x and y in the picture change along the triangle.
        let (g1, g2) = (e2.cross(n) / nn, n.cross(e1) / nn);
        let (gx, gy) = (g1 * (u[1].x - u[0].x) + g2 * (u[2].x - u[0].x), g1 * (u[1].y - u[0].y) + g2 * (u[2].y - u[0].y));
        let d = at - a;
        let c = u[0] + Vec2::new(d.dot(gx), d.dot(gy));
        let e = Vec2::new(gx.length(), gy.length()) * rho + 1.0;
        let lo = u[0].min(u[1]).min(u[2]).max(c - e);
        let hi = u[0].max(u[1]).max(u[2]).min(c + e);
        (lo.x <= hi.x && lo.y <= hi.y).then(|| [lo.x - 1.0, lo.y - 1.0, hi.x + 1.0, hi.y + 1.0])
    }

    fn bvh(&self) -> &Bvh { self.extra.bvh.get_or_init(|| Bvh::new(self)) }
    /// First triangle a ray meets: which one and how far.
    pub fn ray(&self, o: Vec3, d: Vec3) -> Option<(usize, f32)> { self.bvh().ray(o, d, f32::MAX) }
    pub fn touch(&self, p: Vec3, r: f32, out: &mut Vec<u32>) { self.bvh().touch(p, r, out) }
    /// The nearest point of the surface: triangle, place, distance.
    pub fn nearest(&self, p: Vec3) -> Option<(usize, Vec3, f32)> { self.nearest_if(p, &|_| true) }
    pub fn nearest_if(&self, p: Vec3, ok: &dyn Fn(usize) -> bool) -> Option<(usize, Vec3, f32)> { self.bvh().nearest(self, p, ok) }

    /// Pieces of the unfolded surface: the number of the piece for every triangle, and how many there are.
    pub fn islands(&self) -> &(Vec<u32>, u32) {
        self.extra.islands.get_or_init(|| {
            let q = |v: Vec2| ((v.x * 65536.0).round() as i32, (v.y * 65536.0).round() as i32);
            self.join(|t, c| (self.key(self.pos[self.tri[t][c] as usize]), q(self.uv[t][c])))
        })
    }
    /// Pieces that hang together on the model itself.
    pub fn pieces(&self) -> &(Vec<u32>, u32) { self.extra.pieces.get_or_init(|| self.join(|t, c| (self.key(self.pos[self.tri[t][c] as usize]), self.part[t] as i32))) }
    fn key(&self, p: Vec3) -> (i32, i32, i32) {
        let (a, b) = self.bounds();
        let k = 100_000.0 / (b - a).max_element().max(1e-9);
        let q = (p - a) * k;
        (q.x.round() as i32, q.y.round() as i32, q.z.round() as i32)
    }
    fn join<K: std::hash::Hash + Eq + Copy>(&self, key: impl Fn(usize, usize) -> K) -> (Vec<u32>, u32) {
        let n = self.len();
        let mut root: Vec<u32> = (0..n as u32).collect();
        fn find(r: &mut [u32], mut i: u32) -> u32 { while r[i as usize] != i { r[i as usize] = r[r[i as usize] as usize]; i = r[i as usize]; } i }
        let mut seen = std::collections::HashMap::with_capacity(n * 2);
        // Two triangles belong together if they share an edge: two corners, in either order.
        let mut ids = std::collections::HashMap::with_capacity(n);
        for t in 0..n {
            let k: [u32; 3] = std::array::from_fn(|c| { let next = ids.len() as u32; *ids.entry(key(t, c)).or_insert(next) });
            for e in 0..3 {
                let (a, b) = (k[e], k[(e + 1) % 3]);
                if let Some(&o) = seen.get(&(a.min(b), a.max(b))) { let (x, y) = (find(&mut root, t as u32), find(&mut root, o)); root[x as usize] = y; } else { seen.insert((a.min(b), a.max(b)), t as u32); }
            }
        }
        let mut names = std::collections::HashMap::new();
        let out = (0..n as u32).map(|i| { let r = find(&mut root, i); let k = names.len() as u32; *names.entry(r).or_insert(k) }).collect();
        (out, names.len() as u32)
    }

    /// Whether the places in the picture can be painted on: they exist, lie inside, and hardly overlap.
    pub fn uv_state(&self) -> UvState {
        let n = 256usize;
        let mut hit = vec![0u8; n * n];
        let (mut out, mut area) = (0usize, 0.0f64);
        // Faces without any place of their own, as after pulling out a new part: nothing can be painted on them.
        let (mut flat, mut all) = (0.0f32, 0.0f32);
        for t in 0..self.len() {
            let u = self.uv[t];
            if u.iter().any(|p| !(-0.001..=1.001).contains(&p.x) || !(-0.001..=1.001).contains(&p.y)) { out += 1; }
            let a = (u[1] - u[0]).perp_dot(u[2] - u[0]).abs();
            area += a as f64 * 0.5;
            let real = { let [a, b, c] = self.corners(t); (b - a).cross(c - a).length() };
            all += real;
            if a < 1e-8 { flat += real; }
            raster(u.map(|p| p * n as f32), 0, n as i32, n as i32, |x, y| { let h = &mut hit[y as usize * n + x as usize]; *h = h.saturating_add(1); });
        }
        let used = hit.iter().filter(|h| **h > 0).count();
        let twice = hit.iter().filter(|h| **h > 1).count();
        if area < 1e-6 || used < 3 { return UvState::Missing; }
        if out * 50 > self.len() { return UvState::Outside; }
        if twice * 12 > used || flat > all * 0.002 { return UvState::Overlapping; }
        UvState::Good
    }

    /// For each pixel: where on the model it sits. See `unpack_place` in shaders/common.wgsl.
    pub fn places(&self, w: u32, h: u32) -> Vec<[u32; 2]> {
        let (a, b) = self.bounds();
        let k = 1.0 / (b - a).max_element().max(1e-9);
        let c = (Vec3::ONE - (b - a) * k) * 0.5;
        self.bake(w, h, [0; 2], |t, wt| {
            let p = self.corners(t);
            let q = ((p[0] * wt.x + p[1] * wt.y + p[2] * wt.z - a) * k + c).clamp(Vec3::ZERO, Vec3::ONE) * 1_048_575.0;
            let n = self.face_normal(t).abs();
            // Prefer the front, and only leave it for faces that clearly look elsewhere.
            let axis = if n.z * 1.15 >= n.x && n.z * 1.15 >= n.y { 2 } else if n.x >= n.y { 0 } else { 1 };
            let (x, y, z) = (q.x as u32, q.y as u32, q.z as u32);
            [x | (y & 0xfff) << 20, y >> 12 | z << 8 | axis << 28]
        })
    }
    /// Runs `f` for every pixel whose middle lies in a triangle, on all cores.
    pub fn bake<T: Copy + Send + Sync>(&self, w: u32, h: u32, empty: T, f: impl Fn(usize, Vec3) -> T + Sync) -> Vec<T> {
        let mut out = vec![empty; (w * h) as usize];
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get()).min(16);
        let rows = (h as usize).div_ceil(cores).max(1);
        let size = Vec2::new(w as f32, h as f32);
        std::thread::scope(|s| {
            for (n, part) in out.chunks_mut(rows * w as usize).enumerate() {
                let (f, m) = (&f, self);
                s.spawn(move || {
                    let y0 = (n * rows) as i32;
                    let y1 = y0 + (part.len() / w as usize) as i32;
                    for t in 0..m.uv.len() {
                        let u = m.uv[t].map(|p| p * size);
                        raster(u, y0, y1, w as i32, |x, y| part[((y - y0) * w as i32 + x) as usize] = f(t, weights2(u, Vec2::new(x as f32 + 0.5, y as f32 + 0.5))));
                    }
                });
            }
        });
        out
    }
    /// Which triangle each pixel belongs to; `u32::MAX` for none.
    pub fn owners(&self, w: u32, h: u32) -> Vec<u32> { self.bake(w, h, u32::MAX, |t, _| t as u32) }

    /// For pixels just outside of the model's area: how far away the nearest pixel inside is.
    /// Reading from there keeps the seams clean when the picture is made smaller or bent.
    pub fn seams(&self, w: u32, h: u32) -> Vec<[i8; 2]> {
        const FAR: i32 = 20;
        let inside = self.bake(w, h, false, |_, _| true);
        let (w, h) = (w as i32, h as i32);
        let none = (99i32, 99i32);
        let mut d: Vec<(i32, i32)> = inside.iter().map(|i| if *i { (0, 0) } else { none }).collect();
        let look = |d: &mut Vec<(i32, i32)>, x: i32, y: i32, dx: i32, dy: i32| {
            let (a, b) = (x + dx, y + dy);
            if a < 0 || b < 0 || a >= w || b >= h { return; }
            let o = d[(b * w + a) as usize];
            if o == none { return; }
            let c = (o.0 + dx, o.1 + dy);
            let i = (y * w + x) as usize;
            if c.0 * c.0 + c.1 * c.1 < d[i].0 * d[i].0 + d[i].1 * d[i].1 { d[i] = c; }
        };
        for y in 0..h {
            for x in 0..w { for (a, b) in [(-1, 0), (0, -1), (-1, -1), (1, -1)] { look(&mut d, x, y, a, b); } }
            for x in (0..w).rev() { look(&mut d, x, y, 1, 0); }
        }
        for y in (0..h).rev() {
            for x in (0..w).rev() { for (a, b) in [(1, 0), (0, 1), (-1, 1), (1, 1)] { look(&mut d, x, y, a, b); } }
            for x in 0..w { look(&mut d, x, y, -1, 0); }
        }
        d.into_iter().map(|(x, y)| if x * x + y * y > FAR * FAR { [0, 0] } else { [x as i8, y as i8] }).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UvState { Good, Missing, Overlapping, Outside }

pub fn weights2(u: [Vec2; 3], q: Vec2) -> Vec3 {
    let (a, b, c) = (u[1] - u[0], u[2] - u[0], q - u[0]);
    let d = a.perp_dot(b);
    if d.abs() < 1e-20 { return Vec3::X; }
    let (y, z) = (c.perp_dot(b) / d, a.perp_dot(c) / d);
    Vec3::new(1.0 - y - z, y, z)
}

/// The pixels whose middle lies in a triangle, for rows y0..y1. Shared edges give each pixel to one side only.
pub fn raster(u: [Vec2; 3], y0: i32, y1: i32, w: i32, mut f: impl FnMut(i32, i32)) {
    let area = (u[1] - u[0]).perp_dot(u[2] - u[0]);
    if area == 0.0 || !area.is_finite() { return; }
    let u = if area < 0.0 { [u[0], u[2], u[1]] } else { u };
    let lo = u[0].min(u[1]).min(u[2]);
    let hi = u[0].max(u[1]).max(u[2]);
    let (ya, yb) = (((lo.y - 0.5).ceil() as i32).max(y0), ((hi.y - 0.5).floor() as i32 + 1).min(y1));
    for y in ya..yb {
        let cy = y as f64 + 0.5;
        // The span of this row, from the edges it crosses.
        let (mut xa, mut xb) = (f64::MIN, f64::MAX);
        for i in 0..3 {
            let (a, b) = (u[i].as_dvec2(), u[(i + 1) % 3].as_dvec2());
            let d = b - a;
            if d.y == 0.0 { if (cy - a.y) * d.x < 0.0 { xb = f64::MIN; } continue; }
            let x = a.x + (cy - a.y) * d.x / d.y;
            // y grows downwards: an edge going up bounds the right side, one going down the left.
            if d.y > 0.0 { xb = xb.min(x); } else { xa = xa.max(x); }
        }
        if xa > xb { continue; }
        let (a, b) = (((xa - 0.5).ceil() as i32).max(0), ((xb - 0.5).ceil() as i32).min(w));
        for x in a..b { f(x, y); }
    }
}

struct Node { lo: Vec3, hi: Vec3, /// First triangle and count, or the second child with count 0.
    at: u32, n: u32 }
struct Bvh { nodes: Vec<Node>, order: Vec<u32>, lo: Vec<(Vec3, Vec3)>, /// The triangles in the order of the leaves: a corner and two sides.
    fast: Vec<[Vec3; 3]> }

impl Bvh {
    fn new(m: &Mesh) -> Self {
        let lo: Vec<(Vec3, Vec3)> = (0..m.len()).map(|t| { let [a, b, c] = m.corners(t); (a.min(b).min(c), a.max(b).max(c)) }).collect();
        let mut b = Self { nodes: vec![], order: (0..m.len() as u32).collect(), lo, fast: vec![] };
        if !m.is_empty() { b.build(0, m.len()); }
        b.fast = b.order.iter().map(|t| { let [a, b, c] = m.corners(*t as usize); [a, b - a, c - a] }).collect();
        b
    }
    fn build(&mut self, from: usize, to: usize) {
        let (mut lo, mut hi, mut cl, mut ch) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN), Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for &t in &self.order[from..to] { let (a, b) = self.lo[t as usize]; lo = lo.min(a); hi = hi.max(b); let c = a + b; cl = cl.min(c); ch = ch.max(c); }
        let me = self.nodes.len();
        let e = ch - cl;
        if to - from <= 4 || e.max_element() <= 0.0 { self.nodes.push(Node { lo, hi, at: from as u32, n: (to - from) as u32 }); return; }
        self.nodes.push(Node { lo, hi, at: 0, n: 0 });
        let k = if e.x >= e.y && e.x >= e.z { 0 } else if e.y >= e.z { 1 } else { 2 };
        let mid = (from + to) / 2;
        let b = &self.lo;
        self.order[from..to].select_nth_unstable_by(mid - from, |x, y| { let (x, y) = (b[*x as usize], b[*y as usize]); (x.0[k] + x.1[k]).total_cmp(&(y.0[k] + y.1[k])) });
        self.build(from, mid);
        self.nodes[me].at = self.nodes.len() as u32;
        self.build(mid, to);
    }
    fn hit(n: &Node, o: Vec3, inv: Vec3, far: f32) -> Option<f32> {
        let (a, b) = ((n.lo - o) * inv, (n.hi - o) * inv);
        let (t0, t1) = (a.min(b).max_element().max(0.0), a.max(b).min_element().min(far));
        // A little slack, so that flat boxes are not missed.
        (t0 <= t1 * 1.000_001 + 1e-9).then_some(t0)
    }
    #[inline]
    fn tri([a, e1, e2]: [Vec3; 3], o: Vec3, d: Vec3) -> Option<f32> {
        let p = d.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-20 { return None; }
        let s = (o - a) / det;
        let u = s.dot(p);
        let q = s.cross(e1);
        let v = d.dot(q);
        const E: f32 = -1e-6;
        if u < E || v < E || u + v > 1.0 - E { return None; }
        let t = e2.dot(q);
        (t > 0.0).then_some(t)
    }
    fn ray(&self, o: Vec3, d: Vec3, far: f32) -> Option<(usize, f32)> {
        if self.nodes.is_empty() { return None; }
        let inv = d.recip();
        let mut best = (usize::MAX, far);
        // Halving the triangles each time keeps the tree far shallower than this.
        let mut stack = [(0u32, 0.0f32); 64];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let (i, t0) = stack[top];
            if t0 > best.1 { continue; }
            let n = &self.nodes[i as usize];
            if n.n > 0 {
                for j in n.at as usize..(n.at + n.n) as usize { if let Some(k) = Self::tri(self.fast[j], o, d) && k < best.1 { best = (self.order[j] as usize, k); } }
            } else {
                let (a, b) = (i + 1, n.at);
                let (x, y) = (Self::hit(&self.nodes[a as usize], o, inv, best.1), Self::hit(&self.nodes[b as usize], o, inv, best.1));
                let mut put = |i: u32, t: Option<f32>| if let Some(t) = t { stack[top] = (i, t); top += 1; };
                if x.unwrap_or(f32::MAX) < y.unwrap_or(f32::MAX) { put(b, y); put(a, x); } else { put(a, x); put(b, y); }
            }
        }
        (best.0 != usize::MAX).then_some(best)
    }
    fn gap(n: &Node, p: Vec3) -> f32 { (n.lo - p).max(p - n.hi).max(Vec3::ZERO).length_squared() }
    fn touch(&self, p: Vec3, r: f32, out: &mut Vec<u32>) {
        if self.nodes.is_empty() { return; }
        let mut stack = vec![0u32];
        while let Some(i) = stack.pop() {
            let n = &self.nodes[i as usize];
            if Self::gap(n, p) > r * r { continue; }
            if n.n > 0 {
                for &t in &self.order[n.at as usize..(n.at + n.n) as usize] { let (a, b) = self.lo[t as usize]; if (a - p).max(p - b).max(Vec3::ZERO).length_squared() <= r * r { out.push(t); } }
            } else { stack.push(i + 1); stack.push(n.at); }
        }
        out.sort_unstable();
    }
    fn nearest(&self, m: &Mesh, p: Vec3, ok: &dyn Fn(usize) -> bool) -> Option<(usize, Vec3, f32)> {
        if self.nodes.is_empty() { return None; }
        let mut best = (usize::MAX, Vec3::ZERO, f32::MAX);
        let mut stack = vec![0u32];
        while let Some(i) = stack.pop() {
            let n = &self.nodes[i as usize];
            if Self::gap(n, p) >= best.2 { continue; }
            if n.n > 0 {
                for &t in &self.order[n.at as usize..(n.at + n.n) as usize] {
                    if !ok(t as usize) { continue; }
                    let q = closest(m.corners(t as usize), p);
                    let d = q.distance_squared(p);
                    if d < best.2 { best = (t as usize, q, d); }
                }
            } else {
                let (a, b) = (i + 1, n.at);
                if Self::gap(&self.nodes[a as usize], p) < Self::gap(&self.nodes[b as usize], p) { stack.push(b); stack.push(a); } else { stack.push(a); stack.push(b); }
            }
        }
        (best.0 != usize::MAX).then(|| (best.0, best.1, best.2.sqrt()))
    }
}

/// The point of a triangle nearest to `p`.
pub fn closest([a, b, c]: [Vec3; 3], p: Vec3) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 { return a; }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 { return b; }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 { return a + ab * (d1 / (d1 - d3)); }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 { return c; }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 { return a + ac * (d2 / (d2 - d6)); }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 { return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6))); }
    let k = 1.0 / (va + vb + vc);
    a + ab * (vb * k) + ac * (vc * k)
}
