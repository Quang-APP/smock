//! Lines, curves and ellipses, and how to find them in what a hand drew. Lengths are in units of the page.
use glam::{DMat3, DVec3, Vec2, vec2};

pub fn long(v: &[Vec2]) -> f32 { v.windows(2).map(|w| w[0].distance(w[1])).sum() }
/// `n` points, evenly spaced along the way.
pub fn even(v: &[Vec2], n: usize) -> Vec<Vec2> {
    let Some(first) = v.first().copied() else { return vec![] };
    let all = long(v);
    if all <= 1e-6 || n < 2 { return vec![first; n]; }
    let mut out = Vec::with_capacity(n);
    let (mut i, mut done) = (1, 0.0);
    for k in 0..n {
        let want = all * k as f32 / (n - 1) as f32;
        while i + 1 < v.len() && done + v[i - 1].distance(v[i]) < want { done += v[i - 1].distance(v[i]); i += 1; }
        let d = v[i - 1].distance(v[i]);
        out.push(v[i - 1].lerp(v[i], if d > 1e-9 { ((want - done) / d).clamp(0.0, 1.0) } else { 0.0 }));
    }
    out
}
pub fn bounds(v: impl IntoIterator<Item = Vec2>) -> (Vec2, Vec2) { v.into_iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(a, b), p| (a.min(p), b.max(p))) }
/// The nearest point of the way, and how far along it lies (0..1).
pub fn nearest(v: &[Vec2], p: Vec2) -> (Vec2, f32) {
    let all = long(v).max(1e-6);
    let (mut best, mut at, mut done) = ((f32::MAX, v[0]), 0.0, 0.0);
    for w in v.windows(2) {
        let d = w[1] - w[0];
        let l = d.length();
        let k = if l > 1e-9 { ((p - w[0]).dot(d) / (l * l)).clamp(0.0, 1.0) } else { 0.0 };
        let q = w[0] + d * k;
        if q.distance(p) < best.0 { best = (q.distance(p), q); at = (done + l * k) / all; }
        done += l;
    }
    (best.1, at)
}
/// A turn between two directions, -180..180 degrees.
pub fn turn(a: Vec2, b: Vec2) -> f32 { a.perp_dot(b).atan2(a.dot(b)).to_degrees() }
/// The same for lines, which have no front and back: -90..90.
pub fn slant(a: Vec2, b: Vec2) -> f32 { let t = turn(a, b); if t > 90.0 { t - 180.0 } else if t < -90.0 { t + 180.0 } else { t } }

pub fn bezier(a: Vec2, b: Vec2, c: Vec2, d: Vec2, n: usize) -> Vec<Vec2> { (0..=n).map(|i| { let t = i as f32 / n as f32; let s = 1.0 - t; a * s * s * s + b * 3.0 * s * s * t + c * 3.0 * s * t * t + d * t * t * t }).collect() }
/// A soft curve through all points.
pub fn through(p: &[Vec2], closed: bool, each: usize) -> Vec<Vec2> {
    let n = p.len();
    if n < 3 { return p.to_vec(); }
    let at = |i: isize| if closed { p[i.rem_euclid(n as isize) as usize] } else { p[i.clamp(0, n as isize - 1) as usize] };
    let mut out = vec![at(0)];
    for i in 0..(if closed { n } else { n - 1 }) as isize {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        // Knots by the root of the distance: no loops and no overshoot.
        let k = |a: Vec2, b: Vec2| a.distance(b).sqrt().max(1e-3);
        let (t1, t2, t3) = (k(a, b), k(b, c), k(c, d));
        let m1 = if a == b { (c - b) * 0.5 } else { ((b - a) / t1 - (c - a) / (t1 + t2) + (c - b) / t2) * t2 };
        let m2 = if c == d { (c - b) * 0.5 } else { ((c - b) / t2 - (d - b) / (t2 + t3) + (d - c) / t3) * t2 };
        out.extend(bezier(b, b + m1 / 3.0, c - m2 / 3.0, c, each).into_iter().skip(1));
    }
    out
}

/// The straight line that fits best: middle, direction, and how far points lie from it on average.
pub fn straight(v: &[Vec2]) -> (Vec2, Vec2, f32) {
    let n = v.len().max(1) as f32;
    let c = v.iter().copied().sum::<Vec2>() / n;
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for p in v { let d = *p - c; xx += d.x * d.x; xy += d.x * d.y; yy += d.y * d.y; }
    let a = 0.5 * (2.0 * xy).atan2(xx - yy);
    let mut d = Vec2::from_angle(a);
    if v.len() > 1 && d.dot(*v.last().unwrap() - v[0]) < 0.0 { d = -d; }
    let r = (v.iter().map(|p| d.perp_dot(*p - c).powi(2)).sum::<f32>() / n).sqrt();
    (c, d, r)
}
/// Numbers of a polynomial through (x, y) by least squares; x should run about -1..1.
pub fn poly(pts: &[(f32, f32)], deg: usize) -> Vec<f32> {
    let n = deg + 1;
    let mut m = vec![vec![0.0f64; n + 1]; n];
    for &(x, y) in pts { let mut pw = vec![1.0f64; 2 * n]; for i in 1..2 * n { pw[i] = pw[i - 1] * x as f64; } for (i, r) in m.iter_mut().enumerate() { for j in 0..n { r[j] += pw[i + j]; } r[n] += pw[i] * y as f64; } }
    solve(m).into_iter().map(|v| v as f32).collect()
}
pub fn worth(c: &[f32], x: f32) -> f32 { c.iter().rev().fold(0.0, |a, k| a * x + k) }
/// Solves linear equations; the last column holds the right side.
fn solve(mut m: Vec<Vec<f64>>) -> Vec<f64> {
    let n = m.len();
    for i in 0..n {
        let p = (i..n).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs())).unwrap();
        m.swap(i, p);
        if m[i][i].abs() < 1e-12 { m[i][i] = 1e-12; }
        for r in 0..n { if r != i { let f = m[r][i] / m[i][i]; for c in i..=n { let v = m[i][c]; m[r][c] -= f * v; } } }
    }
    (0..n).map(|i| m[i][n] / m[i][i]).collect()
}

/// Cuts a line where it turns a corner, so that a square drawn in one go is four pieces.
pub fn corners(v: &[Vec2]) -> Vec<Vec<Vec2>> {
    let all = long(v);
    if all < 30.0 { return vec![v.to_vec()]; }
    let step = (all / 160.0).clamp(1.5, 5.0);
    let n = (all / step) as usize + 1;
    let e = even(v, n);
    // Compares the way some units before a point with the way after it.
    let w = ((14.0f32).max(all * 0.025) / step).round().max(3.0) as usize;
    if n < 4 * w { return vec![v.to_vec()]; }
    let sharp: Vec<f32> = (0..n).map(|i| if i < w || i + w >= n { 0.0 } else { turn(e[i] - e[i - w], e[i + w] - e[i]).abs() }).collect();
    // A round curve turns everywhere; a corner turns much more than what lies on both sides of it.
    let mut cuts = vec![0];
    let mut i = w;
    while i + w < n {
        if sharp[i] > 38.0 {
            let end = (i..n - w).take_while(|j| sharp[*j] > 30.0).last().unwrap_or(i);
            let top = (i..=end).max_by(|a, b| sharp[*a].total_cmp(&sharp[*b])).unwrap();
            let side = |j: isize| -> f32 { if j < w as isize || j as usize + w >= n { 0.0 } else { sharp[j as usize] } };
            let beside = side(top as isize - 2 * w as isize).max(side(top as isize + 2 * w as isize));
            // Close to a true corner the way turns just as much; on a tight curve it turns less.
            let near = { let h = (w / 2).max(2); (top.saturating_sub(2)..=top + 2).filter(|j| *j >= h && j + h < n).map(|j| turn(e[j] - e[j - h], e[j + h] - e[j]).abs()).fold(0.0, f32::max) };
            if sharp[top] > beside * 1.7 + 12.0 && near > sharp[top] * 0.74 && top - cuts.last().unwrap() > w { cuts.push(top); }
            i = end + w;
        }
        i += 1;
    }
    cuts.push(n - 1);
    cuts.windows(2).map(|c| e[c[0]..=c[1]].to_vec()).collect()
}

/// An ellipse: middle, half its long and short width, and the direction of the long one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ell { pub c: Vec2, pub a: f32, pub b: f32, pub ang: f32 }
impl Ell {
    pub fn circle(c: Vec2, r: f32) -> Self { Self { c, a: r, b: r, ang: 0.0 } }
    pub fn at(&self, t: f32) -> Vec2 { self.c + Vec2::from_angle(self.ang).rotate(vec2(self.a * t.cos(), self.b * t.sin())) }
    pub fn arc(&self, from: f32, to: f32) -> Vec<Vec2> { let n = (((to - from).abs() * self.a.max(self.b) / 6.0) as usize).clamp(40, 160); (0..=n).map(|i| self.at(from + (to - from) * i as f32 / n as f32)).collect() }
    pub fn all(&self) -> Vec<Vec2> { self.arc(0.0, std::f32::consts::TAU) }
    /// The turn at which a point lies, seen from the middle.
    pub fn when(&self, p: Vec2) -> f32 { let q = Vec2::from_angle(-self.ang).rotate(p - self.c); (q.y / self.b.max(1e-3)).atan2(q.x / self.a.max(1e-3)) }
    /// How far outside (more than 0) or inside a point lies, about.
    pub fn off(&self, p: Vec2) -> f32 {
        let q = Vec2::from_angle(-self.ang).rotate(p - self.c);
        let (a, b) = (self.a.max(1e-3), self.b.max(1e-3));
        let f = (q.x / a).powi(2) + (q.y / b).powi(2);
        let g = 2.0 * vec2(q.x / (a * a), q.y / (b * b)).length();
        if g < 1e-6 { -b } else { let k = f.sqrt(); (k - 1.0) * 2.0 * f / (g * k).max(1e-6) }
    }
    pub fn ratio(&self) -> f32 { self.b / self.a.max(1e-6) }
    pub fn long_way(&self) -> Vec2 { Vec2::from_angle(self.ang) }
    pub fn short_way(&self) -> Vec2 { self.long_way().perp() }
    pub fn moved(&self, s: &Sim) -> Self { Self { c: s.on(self.c), a: self.a * s.s, b: self.b * s.s, ang: self.ang + s.r } }

    /// The best ellipse for some points (Halir and Flusser's way), if there is one.
    pub fn fit(v: &[Vec2]) -> Option<Self> {
        if v.len() < 6 { return None; }
        let n = v.len() as f64;
        let m = v.iter().fold(glam::DVec2::ZERO, |a, p| a + p.as_dvec2()) / n;
        let k = (v.iter().map(|p| (p.as_dvec2() - m).length_squared()).sum::<f64>() / n).sqrt().max(1e-9);
        let (mut s1, mut s2, mut s3) = (DMat3::ZERO, DMat3::ZERO, DMat3::ZERO);
        let outer = |a: DVec3, b: DVec3| DMat3::from_cols(a * b.x, a * b.y, a * b.z);
        for p in v { let q = (p.as_dvec2() - m) / k; let d1 = DVec3::new(q.x * q.x, q.x * q.y, q.y * q.y); let d2 = DVec3::new(q.x, q.y, 1.0); s1 += outer(d1, d1); s2 += outer(d1, d2); s3 += outer(d2, d2); }
        if s3.determinant().abs() < 1e-9 { return None; }
        let t = -(s3.inverse() * s2.transpose());
        let a = s1 + s2 * t;
        let r = a.transpose();
        // Rows of C1^-1 * a.
        let g = DMat3::from_cols(r.z_axis * 0.5, -r.y_axis, r.x_axis * 0.5).transpose();
        let mut best = None;
        for l in cubic(g) {
            let h = (g - DMat3::from_diagonal(DVec3::splat(l))).transpose();
            let v = [h.x_axis.cross(h.y_axis), h.x_axis.cross(h.z_axis), h.y_axis.cross(h.z_axis)].into_iter().max_by(|a, b| a.length_squared().total_cmp(&b.length_squared())).unwrap();
            if v.length_squared() < 1e-300 { continue; }
            let v = v.normalize();
            let c = 4.0 * v.x * v.z - v.y * v.y;
            if c > 1e-12 && best.is_none_or(|(b, _)| c > b) { best = Some((c, v)); }
        }
        let q = best?.1;
        let w = t * q;
        let (a, b, c, d, e, f) = (q.x, q.y, q.z, w.x, w.y, w.z);
        let den = b * b - 4.0 * a * c;
        let (x, y) = ((2.0 * c * d - b * e) / den, (2.0 * a * e - b * d) / den);
        let up = 2.0 * (a * e * e + c * d * d - b * d * e + den * f);
        let root = ((a - c).powi(2) + b * b).sqrt();
        let ax = |s: f64| { let v = up * ((a + c) + s * root); if v > 0.0 { Some(-v.sqrt() / den) } else { None } };
        let (big, small) = (ax(1.0)?, ax(-1.0)?);
        let ang = if b.abs() < 1e-12 { if a < c { 0.0 } else { std::f64::consts::FRAC_PI_2 } } else { (c - a - root).atan2(b) };
        // The sign of the conic decides which of the two is the long one.
        let (p, q2, ang) = if big >= small { (big, small, ang) } else { (small, big, ang + std::f64::consts::FRAC_PI_2) };
        let o = Self { c: (m + glam::dvec2(x, y) * k).as_vec2(), a: (p * k) as f32, b: (q2 * k) as f32, ang: ang as f32 };
        let bad = |o: &Self| v.iter().map(|p| o.off(*p).abs()).sum::<f32>();
        let other = Self { ang: o.ang + std::f32::consts::FRAC_PI_2, ..o };
        let mut o = if bad(&other) < bad(&o) { other } else { o };
        o.ang = o.ang.rem_euclid(std::f32::consts::PI);
        (o.a.is_finite() && o.b.is_finite() && o.b > 0.0).then_some(o)
    }
}
/// The real roots of the characteristic polynomial.
fn cubic(m: DMat3) -> Vec<f64> {
    let tr = m.x_axis.x + m.y_axis.y + m.z_axis.z;
    let c = |i: usize, j: usize| m.col(i)[i] * m.col(j)[j] - m.col(i)[j] * m.col(j)[i];
    let (p2, p1, p0) = (-tr, c(0, 1) + c(0, 2) + c(1, 2), -m.determinant());
    let f = |x: f64| ((x + p2) * x + p1) * x + p0;
    let (q, r) = ((3.0 * p1 - p2 * p2) / 9.0, (9.0 * p2 * p1 - 27.0 * p0 - 2.0 * p2 * p2 * p2) / 54.0);
    let d = q * q * q + r * r;
    let mut out = if d > 0.0 { let s = (r + d.sqrt()).cbrt(); let t = (r - d.sqrt()).cbrt(); vec![s + t - p2 / 3.0] } else {
        let th = if q == 0.0 { 0.0 } else { (r / (-q * q * q).sqrt()).clamp(-1.0, 1.0).acos() };
        (0..3).map(|i| 2.0 * (-q).sqrt() * ((th + i as f64 * std::f64::consts::TAU) / 3.0).cos() - p2 / 3.0).collect()
    };
    for x in &mut out { for _ in 0..8 { let g = (3.0 * *x + 2.0 * p2) * *x + p1; if g.abs() < 1e-14 { break; } *x -= f(*x) / g; } }
    // Two roots that lie on top of each other when the points are perfect.
    if d > 0.0 { let x = out[0]; let (b, c) = (p2 + x, (p2 + x) * x + p1); let e = b * b - 4.0 * c; if e > -1e-6 * (b * b).max(1e-12) { let e = e.max(0.0).sqrt(); out.extend([(-b + e) / 2.0, (-b - e) / 2.0]); } }
    out
}

/// Moves, turns and scales a drawing without bending it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sim { pub s: f32, pub r: f32, pub t: Vec2 }
impl Default for Sim { fn default() -> Self { Self { s: 1.0, r: 0.0, t: Vec2::ZERO } } }
impl Sim {
    pub fn on(&self, p: Vec2) -> Vec2 { Vec2::from_angle(self.r).rotate(p) * self.s + self.t }
    pub fn back(&self, p: Vec2) -> Vec2 { Vec2::from_angle(-self.r).rotate(p - self.t) / self.s }
    /// Brings the first points of the pairs onto the second ones as well as it goes.
    pub fn fit(pairs: &[(Vec2, Vec2, f32)], turning: bool) -> Option<Self> {
        let w: f32 = pairs.iter().map(|p| p.2).sum();
        if pairs.len() < 2 || w <= 0.0 { return None; }
        let (a, b) = (pairs.iter().map(|p| p.0 * p.2).sum::<Vec2>() / w, pairs.iter().map(|p| p.1 * p.2).sum::<Vec2>() / w);
        let (mut dot, mut cross, mut sq) = (0.0, 0.0, 0.0);
        for (p, q, w) in pairs { let (p, q) = (*p - a, *q - b); dot += p.dot(q) * w; cross += p.perp_dot(q) * w; sq += p.length_squared() * w; }
        if sq < 1e-9 { return None; }
        let r = if turning { cross.atan2(dot) } else { 0.0 };
        let s = if turning { (dot * dot + cross * cross).sqrt() / sq } else { dot / sq };
        if s <= 1e-4 { return None; }
        let o = Self { s, r, t: Vec2::ZERO };
        Some(Self { t: b - o.on(a), ..o })
    }
}

/// Numbers that look random but come out the same each time.
#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(s: u64) -> Self { let mut r = Self(s ^ 0x9e37_79b9_7f4a_7c15); r.next(); r.next(); r }
    pub fn next(&mut self) -> u64 { self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15); let mut z = self.0; z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9); z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb); z ^ z >> 31 }
    pub fn unit(&mut self) -> f32 { (self.next() >> 40) as f32 / (1u64 << 24) as f32 }
    pub fn to(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.unit() }
    pub fn sign(&mut self) -> f32 { if self.next() & 1 == 0 { 1.0 } else { -1.0 } }
    pub fn below(&mut self, n: usize) -> usize { (self.next() % n.max(1) as u64) as usize }
    pub fn bell(&mut self) -> f32 { (-2.0 * (1.0 - self.unit()).ln()).sqrt() * (std::f32::consts::TAU * self.unit()).cos() }
    pub fn mix<T>(&mut self, v: &mut [T]) { for i in (1..v.len()).rev() { v.swap(i, self.below(i + 1)); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ellipses_are_found() {
        let mut r = Rng::new(3);
        for i in 0..400 {
            let a = r.to(30.0, 300.0);
            let e = Ell { c: vec2(r.to(0.0, 1200.0), r.to(0.0, 800.0)), a, b: a * r.to(0.12, 0.97), ang: r.to(0.0, 3.14) };
            for noise in [0.0, 0.004 * a] {
                let p: Vec<_> = (0..90).map(|i| e.at(i as f32 * 0.07) + vec2(r.bell(), r.bell()) * noise).collect();
                let f = Ell::fit(&p).unwrap_or_else(|| panic!("{i} none for {e:?} {noise}"));
                let slack = 0.02 * a + noise * 3.0;
                assert!(f.c.distance(e.c) < slack && (f.a - e.a).abs() < slack && (f.b - e.b).abs() < slack, "{i} {e:?} {f:?} {noise}");
                if e.ratio() < 0.85 { assert!(slant(f.long_way(), e.long_way()).abs() < 4.0, "{i} {e:?} {f:?}"); }
            }
        }
    }
    #[test] fn corners_are_cut() {
        let sq = [vec2(100., 100.), vec2(300., 110.), vec2(310., 300.), vec2(90., 310.), vec2(100., 100.)];
        assert_eq!(corners(&even(&sq, 300)).len(), 4);
        assert_eq!(corners(&Ell { c: Vec2::ZERO, a: 120.0, b: 120.0, ang: 0.0 }.all()).len(), 1);
        assert_eq!(corners(&Ell { c: Vec2::ZERO, a: 160.0, b: 50.0, ang: 0.4 }.all()).len(), 1);
        assert_eq!(corners(&bezier(vec2(0., 0.), vec2(100., 200.), vec2(300., -200.), vec2(400., 0.), 60)).len(), 1);
        assert_eq!(corners(&[vec2(0., 0.), vec2(200., 0.)]).len(), 1);
    }
    #[test] fn outside_and_inside() { let e = Ell { c: vec2(5., 5.), a: 100., b: 40., ang: 0.7 }; for t in 0..20 { let p = e.at(t as f32 * 0.31); assert!(e.off(p).abs() < 0.1); let q = e.c + (p - e.c) * 1.05; let d = e.off(q); assert!(d > 1.0 && d < 5.2, "{d}"); } }
}
