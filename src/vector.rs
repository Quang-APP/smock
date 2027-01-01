//! Shapes that stay editable: rectangles, ellipses, stars and free curves. Drawn on the processor
//! into the same tiles as paint, only where something changed.
use crate::engine::{doc::State, pool::{BYTES, Cel, Pool, TILE}};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use tiny_skia as sk;

/// How a box with everything in it went from one place to another: where it was (middle and half its size), and where it is now.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Going { pub c0: Vec2, pub h0: Vec2, pub c: Vec2, pub half: Vec2, pub angle: f32 }
impl Going {
    pub fn grow(&self) -> Vec2 { self.half / self.h0 }
    pub fn arm(&self, v: Vec2) -> Vec2 { Vec2::from_angle(self.angle).rotate(v * self.grow()) }
    pub fn point(&self, p: Vec2) -> Vec2 { self.c + self.arm(p - self.c0) }
    /// Where a box inside it goes. Exact unless that box stands askew and is pulled one way only.
    pub fn frame(&self, c: Vec2, half: Vec2, angle: f32) -> (Vec2, Vec2, f32) {
        let k = self.grow();
        if angle == 0.0 { return (self.point(c), half * k, self.angle); }
        let (x, y) = (Vec2::from_angle(angle) * k, Vec2::from_angle(angle).perp() * k);
        let turned = if k.x * k.y < 0.0 { -1.0 } else { 1.0 };
        (self.point(c), vec2(half.x * x.length(), half.y * y.length() * turned), x.to_angle() + self.angle)
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Node { pub p: [f32; 2], /// Handles, measured from the point itself; zero = a corner.
    pub a: [f32; 2], pub b: [f32; 2] }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Geo {
    Rect { round: f32 },
    Ellipse,
    /// `inner` below 1 makes it a star.
    Poly { sides: u32, inner: f32 },
    /// Points lie in the picture itself; the box of the shape follows them.
    Path { nodes: Vec<Node>, closed: bool },
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Shape {
    pub geo: Geo,
    pub c: [f32; 2],
    pub half: [f32; 2],
    pub angle: f32,
    pub fill: Option<[f32; 3]>,
    pub line: Option<[f32; 3]>,
    pub width: f32,
    pub alpha: f32,
}

impl Shape {
    pub fn new(geo: Geo, fill: Option<[f32; 3]>, line: Option<[f32; 3]>, width: f32) -> Self { Self { geo, c: [0.0; 2], half: [0.0; 2], angle: 0.0, fill, line, width, alpha: 1.0 } }

    /// From the shape's own box (-1..1) to the picture.
    pub fn at(&self, q: Vec2) -> Vec2 { Vec2::from(self.c) + Vec2::from_angle(self.angle).rotate(q * Vec2::from(self.half)) }

    /// Its outline in the picture.
    pub fn outline(&self) -> Option<sk::Path> {
        let mut b = sk::PathBuilder::new();
        let h = Vec2::from(self.half);
        let to = |q: Vec2| Vec2::from(self.c) + Vec2::from_angle(self.angle).rotate(q);
        match &self.geo {
            Geo::Rect { round } => {
                let h = h.abs();
                let r = round.clamp(0.0, h.min_element());
                // How far handles reach so that four curves make a circle.
                let k = r * (1.0 - 0.552_284_8);
                let p = |x: f32, y: f32| to(vec2(x, y));
                let m = |b: &mut sk::PathBuilder, q: Vec2| b.move_to(q.x, q.y);
                let l = |b: &mut sk::PathBuilder, q: Vec2| b.line_to(q.x, q.y);
                let c = |b: &mut sk::PathBuilder, a: Vec2, d: Vec2, q: Vec2| b.cubic_to(a.x, a.y, d.x, d.y, q.x, q.y);
                m(&mut b, p(-h.x + r, -h.y));
                l(&mut b, p(h.x - r, -h.y));
                if r > 0.0 { c(&mut b, p(h.x - k, -h.y), p(h.x, -h.y + k), p(h.x, -h.y + r)); }
                l(&mut b, p(h.x, h.y - r));
                if r > 0.0 { c(&mut b, p(h.x, h.y - k), p(h.x - k, h.y), p(h.x - r, h.y)); }
                l(&mut b, p(-h.x + r, h.y));
                if r > 0.0 { c(&mut b, p(-h.x + k, h.y), p(-h.x, h.y - k), p(-h.x, h.y - r)); }
                l(&mut b, p(-h.x, -h.y + r));
                if r > 0.0 { c(&mut b, p(-h.x, -h.y + k), p(-h.x + k, -h.y), p(-h.x + r, -h.y)); }
                b.close();
            }
            Geo::Ellipse => {
                let k = 0.552_284_8;
                let p = |x: f32, y: f32| to(vec2(x, y) * h);
                let s = p(1.0, 0.0);
                b.move_to(s.x, s.y);
                for (a, d, q) in [((1.0, k), (k, 1.0), (0.0, 1.0)), ((-k, 1.0), (-1.0, k), (-1.0, 0.0)), ((-1.0, -k), (-k, -1.0), (0.0, -1.0)), ((k, -1.0), (1.0, -k), (1.0, 0.0))] {
                    let (a, d, q) = (p(a.0, a.1), p(d.0, d.1), p(q.0, q.1));
                    b.cubic_to(a.x, a.y, d.x, d.y, q.x, q.y);
                }
                b.close();
            }
            Geo::Poly { sides, inner } => {
                let n = (*sides).clamp(3, 64);
                let star = *inner < 0.999;
                let m = if star { n * 2 } else { n };
                for i in 0..m {
                    let a = i as f32 / m as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                    let r = if star && i % 2 == 1 { inner.max(0.02) } else { 1.0 };
                    let q = to(Vec2::from_angle(a) * r * h);
                    if i == 0 { b.move_to(q.x, q.y); } else { b.line_to(q.x, q.y); }
                }
                b.close();
            }
            Geo::Path { nodes, closed } => {
                let f = nodes.first()?;
                b.move_to(f.p[0], f.p[1]);
                let n = nodes.len();
                for i in 1..n + *closed as usize {
                    let (a, c) = (&nodes[i - 1], &nodes[i % n]);
                    if a.b == [0.0; 2] && c.a == [0.0; 2] { b.line_to(c.p[0], c.p[1]); } else { b.cubic_to(a.p[0] + a.b[0], a.p[1] + a.b[1], c.p[0] + c.a[0], c.p[1] + c.a[1], c.p[0], c.p[1]); }
                }
                if *closed { b.close(); }
            }
        }
        b.finish()
    }

    /// Makes it a free curve with points to pull at. It looks the same.
    pub fn loosen(&mut self) {
        if matches!(self.geo, Geo::Path { .. }) { return; }
        let Some(path) = self.outline() else { return };
        let mut v: Vec<Node> = vec![];
        let v2 = |p: sk::Point| vec2(p.x, p.y);
        for s in path.segments() { match s {
            sk::PathSegment::MoveTo(p) | sk::PathSegment::LineTo(p) => v.push(Node { p: v2(p).into(), a: [0.0; 2], b: [0.0; 2] }),
            sk::PathSegment::CubicTo(a, b, p) => { if let Some(l) = v.last_mut() { l.b = (v2(a) - Vec2::from(l.p)).into(); } v.push(Node { p: v2(p).into(), a: (v2(b) - v2(p)).into(), b: [0.0; 2] }); }
            _ => {}
        } }
        // The last point may lie on the first.
        if v.len() > 2 && Vec2::from(v[0].p).distance(Vec2::from(v[v.len() - 1].p)) < 0.01 { let l = v.pop().unwrap(); v[0].a = l.a; }
        self.geo = Geo::Path { nodes: v, closed: true };
        self.fit();
    }
    /// Puts a new point on the curve near `p`, without changing how it looks. Answers which one it is.
    pub fn add_point(&mut self, p: Vec2, reach: f32) -> Option<usize> {
        let Geo::Path { nodes, closed } = &mut self.geo else { return None };
        let n = nodes.len();
        let mut best = (reach, 0, 0.0);
        let four = |a: &Node, c: &Node| { let (p, q) = (Vec2::from(a.p), Vec2::from(c.p)); [p, p + Vec2::from(a.b), q + Vec2::from(c.a), q] };
        let at = |k: [Vec2; 4], t: f32| { let u = 1.0 - t; k[0] * (u * u * u) + k[1] * (3.0 * u * u * t) + k[2] * (3.0 * u * t * t) + k[3] * (t * t * t) };
        for i in 1..n + *closed as usize {
            let k = four(&nodes[i - 1], &nodes[i % n]);
            for j in 1..64 { let t = j as f32 / 64.0; let d = at(k, t).distance(p); if d < best.0 { best = (d, i, t); } }
        }
        let (_, i, t) = best;
        if i == 0 { return None; }
        let k = four(&nodes[i - 1], &nodes[i % n]);
        if nodes[i - 1].b == [0.0; 2] && nodes[i % n].a == [0.0; 2] { nodes.insert(i, Node { p: k[0].lerp(k[3], t).into(), a: [0.0; 2], b: [0.0; 2] }); return Some(i); }
        let (a, b, c) = (k[0].lerp(k[1], t), k[1].lerp(k[2], t), k[2].lerp(k[3], t));
        let (d, e) = (a.lerp(b, t), b.lerp(c, t));
        let m = d.lerp(e, t);
        nodes[i - 1].b = (a - k[0]).into();
        nodes[i % n].a = (c - k[3]).into();
        nodes.insert(i, Node { p: m.into(), a: (d - m).into(), b: (e - m).into() });
        Some(i)
    }
    /// A corner becomes round, a round point becomes a corner.
    pub fn round_point(&mut self, i: usize) {
        let Geo::Path { nodes, closed } = &mut self.geo else { return };
        let n = nodes.len();
        if i >= n || n < 2 { return; }
        if nodes[i].a != [0.0; 2] || nodes[i].b != [0.0; 2] { (nodes[i].a, nodes[i].b) = ([0.0; 2], [0.0; 2]); }
        else {
            let near = |k: Option<usize>| k.map(|k| Vec2::from(nodes[k].p));
            let p = Vec2::from(nodes[i].p);
            let (l, r) = (near(if i > 0 { Some(i - 1) } else { closed.then_some(n - 1) }), near(if i + 1 < n { Some(i + 1) } else { closed.then_some(0) }));
            let d = (r.unwrap_or(p) - l.unwrap_or(p)).normalize_or_zero();
            let (a, b) = (l.map_or(0.0, |l| l.distance(p)) / 3.0, r.map_or(0.0, |r| r.distance(p)) / 3.0);
            (nodes[i].a, nodes[i].b) = ((-d * a).into(), (d * b).into());
        }
        self.fit();
    }

    /// Fits the box around the points of a free curve.
    pub fn fit(&mut self) {
        if !matches!(self.geo, Geo::Path { .. }) { return; }
        self.angle = 0.0;
        let Some(r) = self.outline().and_then(|p| p.compute_tight_bounds()) else { return };
        self.c = [(r.left() + r.right()) * 0.5, (r.top() + r.bottom()) * 0.5];
        self.half = [(r.width() * 0.5).max(0.01), (r.height() * 0.5).max(0.01)];
    }

    /// Moves, stretches and turns: the box goes from where it is to another one.
    pub fn place(&mut self, c: Vec2, half: Vec2, angle: f32) {
        if let Geo::Path { nodes, .. } = &mut self.geo {
            let (c0, h0) = (Vec2::from(self.c), Vec2::from(self.half));
            let k = half / vec2(if h0.x.abs() < 1e-3 { 1.0 } else { h0.x }, if h0.y.abs() < 1e-3 { 1.0 } else { h0.y });
            let back = Vec2::from_angle(-self.angle);
            let on = Vec2::from_angle(angle);
            let v = |p: [f32; 2]| -> [f32; 2] { on.rotate(back.rotate(Vec2::from(p)) * k).into() };
            for n in nodes { n.p = (c + Vec2::from(v((Vec2::from(n.p) - c0).into()))).into(); n.a = v(n.a); n.b = v(n.b); }
        }
        self.c = c.into(); self.half = half.into(); self.angle = angle;
    }

    /// Goes along with everything around it, when several layers are moved at once. Lines grow with the shape.
    pub fn carry(&mut self, g: &Going) {
        let k = g.grow();
        let even = (k.x.abs() - k.y.abs()).abs() < 1e-4 * k.abs().max_element();
        // Pulled only one way while it stands askew, a box would no longer be a box.
        let askew = (self.angle / std::f32::consts::FRAC_PI_2).fract().abs();
        if !even && askew.min(1.0 - askew) > 1e-4 { self.loosen(); }
        self.width *= (k.x * k.y).abs().sqrt();
        if let Geo::Rect { round } = &mut self.geo { *round *= k.abs().min_element(); }
        if let Geo::Path { nodes, .. } = &mut self.geo {
            for n in nodes { n.p = g.point(n.p.into()).into(); n.a = g.arm(n.a.into()).into(); n.b = g.arm(n.b.into()).into(); }
            self.fit();
            return;
        }
        let (c, h, a) = g.frame(self.c.into(), self.half.into(), self.angle);
        (self.c, self.half, self.angle) = (c.into(), h.into(), a);
    }

    /// The box around everything it draws: x0, y0, x1, y1.
    pub fn bounds(&self) -> [f32; 4] {
        let Some(r) = self.outline().and_then(|p| p.compute_tight_bounds()) else { return [0.0; 4] };
        let w = if self.line.is_some() { self.width * 0.5 * 1.5 } else { 0.0 } + 1.0;
        [r.left() - w, r.top() - w, r.right() + w, r.bottom() + w]
    }

    fn stroke(&self) -> sk::Stroke { sk::Stroke { width: self.width.max(0.1), line_cap: sk::LineCap::Round, line_join: sk::LineJoin::Round, ..Default::default() } }
    fn is_open(&self) -> bool { matches!(&self.geo, Geo::Path { closed: false, .. }) }

    pub fn draw(&self, to: &mut sk::PixmapMut<'_>, t: sk::Transform) {
        let Some(path) = self.outline() else { return };
        let paint = |c: [f32; 3]| { let mut p = sk::Paint { anti_alias: true, ..Default::default() }; p.set_color(sk::Color::from_rgba(c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0), self.alpha.clamp(0.0, 1.0)).unwrap()); p };
        if let Some(c) = self.fill && !self.is_open() { to.fill_path(&path, &paint(c), sk::FillRule::Winding, t, None); }
        if let Some(c) = self.line { to.stroke_path(&path, &paint(c), &self.stroke(), t, None); }
    }

    /// Whether a point lies on it. `slack` widens thin lines, so that they are easy to hit.
    pub fn hit(&self, p: Vec2, slack: f32) -> bool {
        let Some(path) = self.outline() else { return false };
        let mut m = sk::Pixmap::new(1, 1).unwrap();
        let t = sk::Transform::from_translate(0.5 - p.x, 0.5 - p.y);
        let paint = sk::Paint { anti_alias: false, ..Default::default() };
        if self.fill.is_some() && !self.is_open() { m.as_mut().fill_path(&path, &paint, sk::FillRule::Winding, t, None); }
        m.as_mut().stroke_path(&path, &paint, &sk::Stroke { width: if self.line.is_some() { self.width } else { 0.0 } + slack * 2.0, ..self.stroke() }, t, None);
        m.pixels()[0].alpha() > 0
    }

    pub(crate) fn svg(&self) -> String {
        let f = |v: f32| { let s = format!("{v:.2}"); s.trim_end_matches('0').trim_end_matches('.').to_string() };
        let mut d = String::new();
        if let Some(p) = self.outline() {
            use sk::PathSegment as S;
            for s in p.segments() { match s {
                S::MoveTo(p) => d += &format!("M{} {}", f(p.x), f(p.y)),
                S::LineTo(p) => d += &format!("L{} {}", f(p.x), f(p.y)),
                S::QuadTo(a, p) => d += &format!("Q{} {} {} {}", f(a.x), f(a.y), f(p.x), f(p.y)),
                S::CubicTo(a, b, p) => d += &format!("C{} {} {} {} {} {}", f(a.x), f(a.y), f(b.x), f(b.y), f(p.x), f(p.y)),
                S::Close => d.push('Z'),
            } }
        }
        let fill = match self.fill { Some(c) if !self.is_open() => hex(c), _ => "none".into() };
        let mut o = format!("<path d=\"{d}\" fill=\"{fill}\"");
        if let Some(c) = self.line { o += &format!(" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"", hex(c), f(self.width)); }
        if self.alpha < 1.0 { o += &format!(" opacity=\"{}\"", f(self.alpha)); }
        o + "/>"
    }
}

pub fn hex(c: [f32; 3]) -> String { let [r, g, b, _] = crate::engine::byte(c); format!("#{r:02x}{g:02x}{b:02x}") }

/// All shapes of some layers as one drawing.
pub fn svg(w: u32, h: u32, layers: &[(&str, f32, &[Shape])]) -> String {
    let mut o = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n");
    for (name, alpha, shapes) in layers {
        let name: String = name.chars().filter(|c| !c.is_control()).map(|c| match c { '&' => "&amp;".to_string(), '<' => "&lt;".into(), '>' => "&gt;".into(), '"' => "&quot;".into(), c => c.to_string() }).collect();
        o += &format!("  <g id=\"{name}\"{}>\n", if *alpha < 1.0 { format!(" opacity=\"{alpha:.2}\"") } else { String::new() });
        for s in *shapes { o += &format!("    {}\n", s.svg()); }
        o += "  </g>\n";
    }
    o + "</svg>\n"
}

/// What is needed to draw a shape many times: its outlines, once.
struct Ready { fill: Option<(sk::Path, sk::Paint<'static>)>, line: Option<(sk::Path, sk::Paint<'static>, bool)>, stroke: sk::Stroke, bounds: [f32; 4], reach: f32, edges: Vec<[Vec2; 2]> }
impl Ready {
    fn new(s: &Shape) -> Option<Self> {
        let path = s.outline()?;
        let paint = |c: [f32; 3]| { let mut p = sk::Paint { anti_alias: true, ..Default::default() }; p.set_color(sk::Color::from_rgba(c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0), s.alpha.clamp(0.0, 1.0)).unwrap()); p };
        let v = |p: sk::Point| vec2(p.x, p.y);
        let (mut edges, mut from, mut start) = (vec![], Vec2::ZERO, Vec2::ZERO);
        for g in path.segments() { match g {
            sk::PathSegment::MoveTo(p) => (from, start) = (v(p), v(p)),
            sk::PathSegment::LineTo(p) => { edges.push([from, v(p)]); from = v(p); }
            sk::PathSegment::QuadTo(a, p) => { let (a, p, f) = (v(a), v(p), from); for i in 1..=24 { let t = i as f32 / 24.0; let q = f.lerp(a, t).lerp(a.lerp(p, t), t); edges.push([from, q]); from = q; } }
            sk::PathSegment::CubicTo(a, b, p) => {
                let (a, b, p, f) = (v(a), v(b), v(p), from);
                let n = ((f.distance(a) + a.distance(b) + b.distance(p)) / 24.0).clamp(4.0, 96.0) as usize;
                for i in 1..=n { let t = i as f32 / n as f32; let (x, y, z) = (f.lerp(a, t), a.lerp(b, t), b.lerp(p, t)); let q = x.lerp(y, t).lerp(y.lerp(z, t), t); edges.push([from, q]); from = q; }
            }
            sk::PathSegment::Close => { edges.push([from, start]); from = start; }
        } }
        let open = s.is_open();
        // An open curve that is filled nowhere has no inside.
        let fill = s.fill.filter(|_| !open).map(|c| (path.clone(), paint(c)));
        let stroke = s.stroke();
        // The outline of a wide line is worked out once, and not again for every tile.
        let line = s.line.map(|c| match (s.width >= 1.0).then(|| path.stroke(&stroke, 1.0)).flatten() { Some(p) => (p, paint(c), true), None => (path.clone(), paint(c), false) });
        Some(Self { fill, line, stroke, bounds: s.bounds(), reach: if s.line.is_some() { s.width * 0.5 } else { 0.0 } + 2.5, edges })
    }
    fn draw(&self, to: &mut sk::PixmapMut<'_>, t: sk::Transform) {
        if let Some((p, c)) = &self.fill { to.fill_path(p, c, sk::FillRule::Winding, t, None); }
        if let Some((p, c, wide)) = &self.line { if *wide { to.fill_path(p, c, sk::FillRule::Winding, t, None); } else { to.stroke_path(p, c, &self.stroke, t, None); } }
    }
}

fn straight(m: &sk::Pixmap, out: &mut [u8]) {
    for (p, o) in m.data().chunks_exact(4).zip(out.chunks_exact_mut(4)) {
        match p[3] { 255 => o.copy_from_slice(p), 0 => o.fill(0), a => { let c = sk::PremultipliedColorU8::from_rgba(p[0], p[1], p[2], a).unwrap().demultiply(); o.copy_from_slice(&[c.red(), c.green(), c.blue(), a]); } }
    }
}

/// Draws shapes into tiles; only those that are marked, if marks are given.
/// Most of a large shape is one flat colour. Pixels are worked out only where an edge runs.
pub fn raster(pool: &Pool, st: &State, shapes: &[Shape], cels: &mut [Cel], only: Option<&[bool]>) {
    tiles(st, shapes, only, &mut |i, t| cels[i] = match t { Look::Empty => Cel::Empty, Look::Flat(c) => Cel::Solid(c), Look::Drawn(p) => pool.from_new(&p) });
}
#[derive(Clone)]
enum Look { Empty, Flat([u8; 4]), Drawn(Vec<u8>) }
fn tiles(st: &State, shapes: &[Shape], only: Option<&[bool]>, put: &mut dyn FnMut(usize, Look)) {
    let ready: Vec<Ready> = shapes.iter().filter_map(Ready::new).collect();
    let (cols, rows, n) = (st.cols() as usize, st.rows() as usize, st.count());
    let t = TILE as f32;
    let wanted = |i: usize| only.is_none_or(|o| o.get(i).copied().unwrap_or(false));
    let shifts: &[f32] = if st.tiling { &[-1.0, 0.0, 1.0] } else { &[0.0] };
    let mut placed: Vec<(usize, Vec2)> = vec![];
    for (k, r) in ready.iter().enumerate() { for dy in shifts { for dx in shifts {
        let d = vec2(dx * st.w as f32, dy * st.h as f32);
        if r.bounds[2] + d.x > 0.0 && r.bounds[3] + d.y > 0.0 && r.bounds[0] + d.x < st.w as f32 && r.bounds[1] + d.y < st.h as f32 { placed.push((k, d)); }
    } } }
    // Where the edges run. A tile that sticks out over the border of the picture counts as well.
    let mut edge: Vec<bool> = (0..n).map(|i| { let r = st.tile_rect(i); r[2] - r[0] < TILE || r[3] - r[1] < TILE }).collect();
    let cell = |v: f32, n: usize| (v / t).floor().clamp(0.0, n as f32 - 1.0) as usize;
    for (k, d) in &placed { let r = &ready[*k]; for [a, b] in &r.edges {
        let (a, b) = (*a + *d, *b + *d);
        let steps = (a.distance(b) / 48.0).ceil().max(1.0);
        for i in 0..steps as usize {
            let (p, q) = (a.lerp(b, i as f32 / steps), a.lerp(b, (i + 1) as f32 / steps));
            let (lo, hi) = (p.min(q) - r.reach, p.max(q) + r.reach);
            if hi.x < 0.0 || hi.y < 0.0 || lo.x >= st.w as f32 || lo.y >= st.h as f32 { continue; }
            for y in cell(lo.y, rows)..=cell(hi.y, rows) { for x in cell(lo.x, cols)..=cell(hi.x, cols) { edge[y * cols + x] = true; } }
        }
    } }
    // The others lie wholly inside or outside of each shape.
    let mut flat: std::collections::HashMap<Vec<usize>, Look> = Default::default();
    for y in 0..rows {
        if !(0..cols).any(|x| wanted(y * cols + x) && !edge[y * cols + x]) { continue; }
        let cy = (y as f32 + 0.5) * t;
        let cross: Vec<(usize, Vec<(f32, i32)>)> = placed.iter().filter(|(k, _)| ready[*k].fill.is_some()).map(|(k, d)| (*k, ready[*k].edges.iter().filter_map(|[a, b]| {
            let (a, b) = (*a + *d, *b + *d);
            if (a.y <= cy) == (b.y <= cy) { return None; }
            Some((a.x + (b.x - a.x) * (cy - a.y) / (b.y - a.y), if a.y < b.y { 1 } else { -1 }))
        }).collect())).collect();
        for x in 0..cols {
            let i = y * cols + x;
            if !wanted(i) || edge[i] { continue; }
            let cx = (x as f32 + 0.5) * t;
            let inside: Vec<usize> = cross.iter().filter(|(_, c)| c.iter().filter(|c| c.0 < cx).map(|c| c.1).sum::<i32>() != 0).map(|c| c.0).collect();
            put(i, if inside.is_empty() { Look::Empty } else { flat.entry(inside).or_insert_with_key(|v| {
                let mut m = sk::Pixmap::new(1, 1).unwrap();
                for k in v { m.fill_rect(sk::Rect::from_xywh(0.0, 0.0, 1.0, 1.0).unwrap(), &ready[*k].fill.as_ref().unwrap().1, sk::Transform::identity(), None); }
                let mut c = [0; 4]; straight(&m, &mut c); Look::Flat(c)
            }).clone() });
        }
    }
    let busy: Vec<(usize, [u32; 4])> = (0..n).filter(|i| wanted(*i) && edge[*i]).map(|i| (i, st.tile_rect(i))).collect();
    let (ready, placed) = (&ready, &placed);
    let draw = move |part: &[(usize, [u32; 4])]| -> Vec<(usize, Look)> {
        let mut m = sk::Pixmap::new(TILE, TILE).unwrap();
        part.iter().map(|&(i, [x0, y0, x1, y1])| {
            let o = vec2(x0 as f32, y0 as f32);
            let mut any = false;
            for (k, d) in placed {
                let (r, d) = (&ready[*k], *d - o);
                if r.bounds[0] + d.x >= t || r.bounds[2] + d.x <= 0.0 || r.bounds[1] + d.y >= t || r.bounds[3] + d.y <= 0.0 { continue; }
                if !any { m.fill(sk::Color::TRANSPARENT); any = true; }
                r.draw(&mut m.as_mut(), sk::Transform::from_translate(d.x, d.y));
            }
            if !any { return (i, Look::Empty); }
            let mut px = vec![0; BYTES];
            straight(&m, &mut px);
            if x1 - x0 < TILE || y1 - y0 < TILE { for (n, p) in px.chunks_exact_mut(4).enumerate() { if n as u32 % TILE >= x1 - x0 || n as u32 / TILE >= y1 - y0 { p.fill(0); } } }
            (i, Look::Drawn(px))
        }).collect()
    };
    let hands = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(busy.len().div_ceil(4)).max(1);
    let mut all = |v: Vec<(usize, Look)>| for (i, l) in v { put(i, l); };
    if hands == 1 { all(draw(&busy)); return; }
    // Neighbours cost about the same, so every hand takes each n-th tile.
    let parts: Vec<Vec<_>> = (0..hands).map(|h| busy.iter().copied().skip(h).step_by(hands).collect()).collect();
    let done: Vec<_> = std::thread::scope(|s| { let l: Vec<_> = parts[1..].iter().map(|p| s.spawn(move || draw(p))).collect(); let first = draw(&parts[0]); std::iter::once(first).chain(l.into_iter().map(|h| h.join().unwrap())).collect() });
    for v in done { all(v); }
}

/// Shapes as a picture that fits closely around them.
pub fn picture(shapes: &[Shape], side: u32) -> Option<(u32, u32, Vec<u8>)> {
    let b = shapes.iter().map(Shape::bounds).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])?;
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    if w <= 0.0 || h <= 0.0 { return None; }
    let k = side as f32 / w.max(h);
    let (pw, ph) = (((w * k).round() as u32).clamp(1, side), ((h * k).round() as u32).clamp(1, side));
    let mut m = sk::Pixmap::new(pw, ph)?;
    for s in shapes { s.draw(&mut m.as_mut(), sk::Transform::from_translate(-b[0], -b[1]).post_scale(k, k)); }
    Some((pw, ph, m.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect()))
}

/// Turns a hand-drawn line into a few smooth curves (Schneider's method).
pub fn smooth(pts: &[Vec2], err: f32) -> Vec<Node> {
    let mut p: Vec<Vec2> = vec![];
    for q in pts { if p.last().is_none_or(|l| l.distance(*q) > 0.5) { p.push(*q); } }
    let n0 = |p: Vec2| Node { p: p.into(), a: [0.0; 2], b: [0.0; 2] };
    if p.len() < 3 { return p.into_iter().map(n0).collect(); }
    let mut out = vec![n0(p[0])];
    let dir = |a: Vec2, b: Vec2| (b - a).normalize_or(Vec2::X);
    let k = (p.len() - 1).min(3);
    fit(&p, dir(p[0], p[k]), dir(p[p.len() - 1], p[p.len() - 1 - k]), err * err, &mut out, 0);
    out
}
fn fit(p: &[Vec2], t1: Vec2, t2: Vec2, err: f32, out: &mut Vec<Node>, deep: u32) {
    let end = |out: &mut Vec<Node>, a: Vec2, b: Vec2, q: Vec2| { out.last_mut().unwrap().b = a.into(); out.push(Node { p: q.into(), a: b.into(), b: [0.0; 2] }); };
    let (first, last) = (p[0], p[p.len() - 1]);
    let d = first.distance(last) / 3.0;
    if p.len() == 2 { end(out, t1 * d, t2 * d, last); return; }
    let mut u = vec![0.0f32];
    for w in p.windows(2) { u.push(u.last().unwrap() + w[0].distance(w[1])); }
    let l = *u.last().unwrap();
    for v in &mut u { *v /= l.max(1e-6); }
    let bez = |c: &[Vec2; 4], t: f32| { let s = 1.0 - t; c[0] * s * s * s + c[1] * 3.0 * s * s * t + c[2] * 3.0 * s * t * t + c[3] * t * t * t };
    let mut split = p.len() / 2;
    for round in 0..4 {
        let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (q, &t) in p.iter().zip(&u) {
            let s = 1.0 - t;
            let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
            let (a1, a2) = (t1 * b1, t2 * b2);
            c00 += a1.dot(a1); c01 += a1.dot(a2); c11 += a2.dot(a2);
            let r = *q - (first * (b0 + b1) + last * (b2 + b3));
            x0 += a1.dot(r); x1 += a2.dot(r);
        }
        let det = c00 * c11 - c01 * c01;
        let (mut a, mut b) = if det.abs() > 1e-9 { ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det) } else { (d, d) };
        if a < d * 0.05 || b < d * 0.05 || a > d * 20.0 || b > d * 20.0 { a = d; b = d; }
        let c = [first, first + t1 * a, last + t2 * b, last];
        let (mut worst, mut at) = (0.0, p.len() / 2);
        for (i, (q, &t)) in p.iter().zip(&u).enumerate() { let e = bez(&c, t).distance_squared(*q); if e > worst { worst = e; at = i; } }
        split = at.clamp(1, p.len() - 2);
        if worst < err { end(out, t1 * a, t2 * b, last); return; }
        if worst > err * 16.0 || round == 3 { break; }
        for (q, t) in p.iter().zip(&mut u) {
            let s = 1.0 - *t;
            let v = bez(&c, *t) - *q;
            let d1 = (c[1] - c[0]) * 3.0 * s * s + (c[2] - c[1]) * 6.0 * s * *t + (c[3] - c[2]) * 3.0 * *t * *t;
            let d2 = (c[2] - c[1] * 2.0 + c[0]) * 6.0 * s + (c[3] - c[2] * 2.0 + c[1]) * 6.0 * *t;
            let k = d1.length_squared() + v.dot(d2);
            if k.abs() > 1e-9 { *t = (*t - v.dot(d1) / k).clamp(0.0, 1.0); }
        }
    }
    if deep > 24 { end(out, t1 * d, t2 * d, last); return; }
    let t = (p[split - 1] - p[split + 1]).normalize_or(Vec2::X);
    fit(&p[..=split], t1, t, err, out, deep + 1);
    fit(&p[split..], -t, t2, err, out, deep + 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn star() -> Shape { let mut s = Shape::new(Geo::Poly { sides: 5, inner: 0.45 }, Some([1.0, 0.0, 0.0]), None, 4.0); (s.c, s.half) = ([300.0, 200.0], [100.0, 80.0]); s }
    #[test] fn hits() { let s = star(); assert!(s.hit(vec2(300.0, 200.0), 2.0)); assert!(!s.hit(vec2(210.0, 270.0), 2.0)); }
    #[test] fn points_keep_the_look() {
        for g in [Geo::Rect { round: 0.0 }, Geo::Rect { round: 20.0 }, Geo::Ellipse, Geo::Poly { sides: 5, inner: 0.4 }] {
            let mut s = star(); s.geo = g; s.angle = 0.4;
            let pic = |s: &Shape| { let mut m = sk::Pixmap::new(600, 400).unwrap(); s.draw(&mut m.as_mut(), sk::Transform::identity()); m };
            let was = pic(&s);
            s.loosen();
            let far = |a: &sk::Pixmap, b: &sk::Pixmap| a.data().iter().zip(b.data()).filter(|(a, b)| a.abs_diff(**b) > 24).count();
            assert!(far(&was, &pic(&s)) < 40);
            let Geo::Path { nodes, .. } = &s.geo else { panic!() };
            let (n, p) = (nodes.len(), Vec2::from(nodes[0].p).lerp(Vec2::from(nodes[1].p), 0.5));
            assert!(s.add_point(p, 60.0).is_some());
            assert!(far(&was, &pic(&s)) < 60);
            let Geo::Path { nodes, .. } = &s.geo else { panic!() };
            assert_eq!(nodes.len(), n + 1);
            s.round_point(1); s.round_point(1);
        }
    }
    /// The quick way must give the same picture as drawing each shape over the whole of it.
    #[test] fn tiles_match() {
        let mut list = vec![];
        for (k, g) in [Geo::Rect { round: 0.0 }, Geo::Rect { round: 40.0 }, Geo::Ellipse, Geo::Poly { sides: 5, inner: 0.4 }, Geo::Poly { sides: 6, inner: 1.0 }].into_iter().enumerate() {
            for (n, half) in [[20.0, 9.0], [310.0, 240.0], [900.0, 700.0]].into_iter().enumerate() {
                for loose in [false, true] {
                    let mut s = Shape::new(g.clone(), (n != 1 || k != 2).then_some([0.8, 0.3, 0.1 * k as f32]), (n != 2).then_some([0.1, 0.2, 0.9]), [0.6, 7.0, 90.0][(n + k) % 3]);
                    (s.c, s.half, s.angle, s.alpha) = ([380.0 + 60.0 * k as f32, 330.0 - 40.0 * n as f32], half, 0.3 * k as f32, [1.0, 0.6][k % 2]);
                    if loose { s.loosen(); s.round_point(1); if let Geo::Path { nodes, .. } = &mut s.geo && k == 3 { nodes[0].p = [nodes[5].p[0] + 150.0, nodes[5].p[1] + 80.0]; s.fit(); } }
                    list.push(vec![s]);
                }
            }
        }
        list.push(list.iter().flatten().take(9).cloned().collect());
        for (w, h, tiling) in [(1024, 1024, false), (900, 700, true)] {
            let mut st = State::new(w, h); st.tiling = tiling;
            for (n, v) in list.iter().enumerate() {
                let mut m = sk::Pixmap::new(w, h).unwrap();
                let shifts: &[f32] = if tiling { &[-1.0, 0.0, 1.0] } else { &[0.0] };
                for s in v { for y in shifts { for x in shifts { s.draw(&mut m.as_mut(), sk::Transform::from_translate(x * w as f32, y * h as f32)); } } }
                let (mut far, mut count) = (0, 0);
                tiles(&st, v, None, &mut |i, l| {
                    count += 1;
                    let [x0, y0, x1, y1] = st.tile_rect(i);
                    for y in y0..y1 { for x in x0..x1 {
                        let p = m.pixel(x, y).unwrap().demultiply();
                        let k = (((y - y0) * TILE + x - x0) * 4) as usize;
                        let q: [u8; 4] = match &l { Look::Empty => [0; 4], Look::Flat(c) => *c, Look::Drawn(d) => d[k..k + 4].try_into().unwrap() };
                        // Colours of nearly clear pixels are rounded coarsely, so compare what is seen.
                        let see = |c: u8, a: u8| c as i32 * a as i32 / 255;
                        // The softness of an edge depends a little on where a tile starts.
                        let much = if matches!(l, Look::Drawn(_)) { 110 } else { 2 };
                        if (p.alpha() as i32 - q[3] as i32).abs() > much || (see(p.red(), p.alpha()) - see(q[0], q[3])).abs() > much { far += 1; }
                    } }
                });
                assert_eq!(count, st.count());
                // Hairlines may sit half a pixel off.
                assert!(far < if v.len() == 1 && v[0].width < 1.0 { 20 } else { 6 }, "{n} {tiling}: {far}");
            }
        }
    }
}
