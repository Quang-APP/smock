//! Cutting a finished drawing into parts that can move: which pixel goes where, and what is filled in
//! behind a part, so that nothing opens up when it turns. Plain arithmetic on pixels; no window, no card.
use crate::crew;
use glam::{Vec2, vec2};

/// From here on a pixel covers whatever lies behind it, as far as an eye can tell.
const COVERS: u8 = 252;

/// Where a part was cut off.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seam {
    /// The middle of the cut: what the part turns about.
    pub at: Vec2,
    /// Along the cut, and across it into the part. Both of length one.
    pub along: Vec2, pub into: Vec2,
    /// Half as long as the cut.
    pub half: f32,
    /// A straight cut through something like an arm, not a line around something in the middle.
    pub straight: bool,
}

pub struct Cut {
    /// The whole layer's size, straight RGBA.
    pub part: Vec<u8>, pub rest: Vec<u8>,
    pub seam: Option<Seam>,
    /// What the part turns about; nothing when it was cut off in several places far apart.
    pub joint: Option<Vec2>,
}

/// Is there paint on both sides of this line?
pub fn divides(px: &[u8], mask: &[u8]) -> (bool, bool) {
    px.chunks_exact(4).zip(mask).fold((false, false), |(a, b), (p, m)| (a || p[3] > 24 && *m > 127, b || p[3] > 24 && *m < 128))
}

/// Divides the pixels of a layer. `mask`: how much of each pixel belongs to the part. `front`: the part lies
/// over the rest, otherwise behind it. `reach`: how far what lies behind goes on under what lies in front;
/// nothing for as far as it takes. Lying where it was, the two look exactly like the layer did.
pub fn cut(px: &[u8], w: usize, h: usize, mask: &[u8], front: bool, reach: Option<f32>) -> Cut {
    let whole = missed(px, w, h, mask);
    let mask = whole.as_deref().unwrap_or(mask);
    let found = seam(px, w, h, mask);
    let mut seam = found.map(|f| f.0);
    let mut joint = found.and_then(|(s, single)| single.then_some(s.at));
    // A limb, whichever side of the cut it is on: with its help the cut is cleaned up and the hidden end drawn.
    let limb = seam.filter(|s| s.straight).and_then(|s| limb(px, w, h, mask, &s));
    let mut shift = 0.0;
    let clean;
    let mask = if let (Some(s), Some(l)) = (&seam, &limb) {
        clean = l.tidy(px, w, h, mask, s, !front && l.of_part);
        if !front && l.of_part { shift = l.room(px, w, h, &clean, s); }
        joint = Some(l.end(s) - l.axis * shift);
        &clean[..]
    } else { mask };
    // Across the limb, not along a slanting cut.
    if let (Some(s), Some(l)) = (&mut seam, &limb) { s.at = l.end(s); s.half = l.r; }
    let over = |i: usize| if front { mask[i] } else { 255 - mask[i] };
    let (mut a, mut b) = (px.to_vec(), px.to_vec());
    // What is in front keeps its share of every pixel; what is behind makes up for the rest exactly.
    crew::rows(&mut a, w * 4, |y, row| for (x, p) in row.chunks_exact_mut(4).enumerate() { let m = over(y * w + x) as u32; p[3] = ((p[3] as u32 * m + 127) / 255) as u8; if p[3] == 0 { p.fill(0); } });
    crew::rows(&mut b, w * 4, |y, row| for (x, p) in row.chunks_exact_mut(4).enumerate() {
        let m = over(y * w + x) as f32 / 255.0;
        let v = p[3] as f32 / 255.0;
        let v = if m >= 1.0 { 0.0 } else { (v * (1.0 - m) / (1.0 - m * v)).min(1.0) };
        p[3] = (v * 255.0 + 0.5) as u8;
        if p[3] == 0 { p.fill(0); }
    });
    if let Some(s) = &seam {
        let far = reach.unwrap_or_else(|| s.reach());
        if far >= 0.5 { match &limb { Some(l) => l.round(&a, &mut b, w, h, s, if front == l.of_part { 1.0 } else { -1.0 }, shift, far), None => fill(&a, &mut b, px, w, h, far) } }
    }
    let (part, rest) = if front { (a, b) } else { (b, a) };
    Cut { part, rest, seam, joint }
}
impl Seam {
    /// Far enough for a joint: a whole round end for a limb, a margin for a part that lies on top of another.
    pub fn reach(&self) -> f32 { if self.straight { self.half.max(2.0) } else { (self.half * 0.35).clamp(6.0, 160.0) } }
}

/// A line that runs a little inside the edge of a part leaves slivers of it behind. They belong to it.
fn missed(px: &[u8], w: usize, h: usize, mask: &[u8]) -> Option<Vec<u8>> {
    let left = |x: usize, y: usize| { let i = y * w + x; px[i * 4 + 3] > 0 && mask[i] < 128 };
    let bits = flood(w, h, &left, |_, _| true);
    let most = bits.iter().map(|b| b.len()).max()?;
    let part = (0..w * h).filter(|i| mask[*i] >= 128 && px[i * 4 + 3] > 127).count();
    let mut out: Option<Vec<u8>> = None;
    for b in bits {
        if b.len() == most || b.len() * 60 > part.max(600) { continue; }
        if !b.iter().any(|i| { let (x, y) = (i % w, i / w); (x.saturating_sub(1)..(x + 2).min(w)).any(|a| (y.saturating_sub(1)..(y + 2).min(h)).any(|c| { let j = c * w + a; mask[j] > 0 && px[j * 4 + 3] > 0 })) }) { continue; }
        let o = out.get_or_insert_with(|| mask.to_vec());
        for i in b { let (x, y) = (i % w, i / w); for a in x.saturating_sub(1)..(x + 2).min(w) { for c in y.saturating_sub(1)..(y + 2).min(h) { let j = c * w + a; if j == i || mask[j] > 0 && mask[j] < 255 { o[j] = 255; } } } }
    }
    out
}
/// The pixels where the line runs through paint, and whether they are one place.
fn seam(px: &[u8], w: usize, h: usize, mask: &[u8]) -> Option<(Seam, bool)> {
    let solid = |i: usize| px[i * 4 + 3] >= 128;
    let inside = |i: usize| mask[i] >= 128;
    let rows = crew::map(h, |y| {
        let mut v: Vec<(Vec2, Vec2)> = vec![];
        for x in 0..w {
            let i = y * w + x;
            if !inside(i) || !solid(i) { continue; }
            let mut out = Vec2::ZERO;
            let mut n = 0;
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (a, b) = (x as i32 + dx, y as i32 + dy);
                if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue; }
                let j = b as usize * w + a as usize;
                if !inside(j) && solid(j) { out += vec2(dx as f32, dy as f32); n += 1; }
            }
            if n > 0 { v.push((vec2(x as f32 + 0.5, y as f32 + 0.5) + out / n as f32 * 0.5, -out)); }
        }
        v
    });
    let pts: Vec<(Vec2, Vec2)> = rows.into_iter().flatten().collect();
    if pts.is_empty() { return None; }
    // A line that nicks something else on its way still has one place where most of it runs through paint.
    // Around a whole body, with cuts on every side, there is none.
    let all = pts.len();
    let (pts, single) = match biggest(&pts) { Some(g) if g.len() * 20 >= all * 11 => (g, true), _ => (pts, false) };
    let n = pts.len() as f32;
    let c = pts.iter().map(|p| p.0).sum::<Vec2>() / n;
    // The direction it runs in: the long axis of all its points.
    let (mut xx, mut xy, mut yy) = (0.0f32, 0.0f32, 0.0f32);
    for (p, _) in &pts { let d = *p - c; xx += d.x * d.x; xy += d.x * d.y; yy += d.y * d.y; }
    let along = if xx + yy < 1e-3 { let i = pts.iter().map(|p| p.1).sum::<Vec2>(); i.perp().normalize_or(Vec2::X) } else { Vec2::from_angle(0.5 * (2.0 * xy).atan2(xx - yy)) };
    let (mut lo, mut hi, mut off) = (f32::MAX, f32::MIN, 0.0);
    for (p, _) in &pts { let d = *p - c; let t = d.dot(along); lo = lo.min(t); hi = hi.max(t); off += d.perp_dot(along).powi(2); }
    let off = (off / n).sqrt();
    let half = ((hi - lo) * 0.5 + 0.5).max(1.0);
    let sum = pts.iter().map(|p| p.1).sum::<Vec2>();
    let mut into = along.perp();
    if into.dot(sum) < 0.0 { into = -into; }
    // Around something in the middle the sides point everywhere; through a limb they all point the same way.
    let agree = sum.dot(into) / n;
    let straight = single && off < half * 0.34 && agree > 0.55;
    Some((Seam { at: if straight { c + along * (lo + hi) * 0.5 } else { c }, along, into, half, straight }, single))
}
/// The largest group of points that lie close together.
fn biggest(pts: &[(Vec2, Vec2)]) -> Option<Vec<(Vec2, Vec2)>> {
    const CELL: f32 = 5.0;
    let cell = |p: Vec2| ((p.x / CELL) as i32, (p.y / CELL) as i32);
    let mut grid: std::collections::HashMap<(i32, i32), Vec<usize>> = Default::default();
    for (i, p) in pts.iter().enumerate() { grid.entry(cell(p.0)).or_default().push(i); }
    let mut best: Vec<usize> = vec![];
    let mut keys: Vec<_> = grid.keys().copied().collect();
    keys.sort_unstable();
    for k in keys {
        let mut group = vec![];
        let mut next = vec![k];
        while let Some((x, y)) = next.pop() {
            let Some(mut v) = grid.remove(&(x, y)) else { continue };
            group.append(&mut v);
            for dy in -1..=1 { for dx in -1..=1 { next.push((x + dx, y + dy)); } }
        }
        if group.len() > best.len() { best = group; }
    }
    best.sort_unstable();
    (!best.is_empty()).then(|| best.into_iter().map(|i| pts[i]).collect())
}

/// Something long that was cut through, such as an arm: where it runs and what it looks like across.
struct Limb {
    /// It is what was cut off, not what was left.
    of_part: bool,
    /// Away from the cut, along the limb. Of length one.
    axis: Vec2,
    /// A point in the middle of it, and half its width.
    mid: Vec2, r: f32,
    /// Its colours from one side to the other.
    look: Vec<[f32; 3]>,
    /// Seen along its way, not only at the cut.
    sure: bool, long: f32,
}
const LOOK: usize = 65;
/// Looks along the limb on both sides of the cut and takes the one that goes on as wide as the cut is.
fn limb(px: &[u8], w: usize, h: usize, mask: &[u8], s: &Seam) -> Option<Limb> {
    let a = look(px, w, h, s, true, |i| mask[i] >= 128);
    let b = look(px, w, h, s, false, |i| mask[i] < 128);
    match (a, b) { (Some(a), Some(b)) => Some(if b.r < a.r * 0.8 || a.r > b.r * 0.8 && a.long < s.half * 0.5 && b.long > a.long { b } else { a }), (a, b) => a.or(b) }.or_else(|| {
        // Too short on both sides to tell: as it looks right beside the cut.
        let mut look: Vec<[f32; 3]> = (0..LOOK).map(|k| {
            let m = s.at + s.along * (k as f32 / (LOOK - 1) as f32 * 2.0 - 1.0) * (s.half - 1.0);
            [-2.5f32, 2.5, -1.0, 1.0, 0.0].iter().find_map(|d| { let p = m + s.into * *d; if p.x < 0.0 || p.y < 0.0 || p.x >= w as f32 || p.y >= h as f32 { return None; } let i = (p.y as usize * w + p.x as usize) * 4; (px[i + 3] >= COVERS).then(|| [px[i] as f32, px[i + 1] as f32, px[i + 2] as f32]) }).unwrap_or([-1.0; 3])
        }).collect();
        if !whole(&mut look) { return None; }
        Some(Limb { of_part: true, axis: s.into, mid: s.at, r: s.half, look, sure: false, long: 0.0 })
    })
}
/// Fills places where no colour was found from those beside them.
fn whole(look: &mut [[f32; 3]]) -> bool {
    for i in 1..LOOK { if look[i][0] < 0.0 { look[i] = look[i - 1]; } }
    for i in (0..LOOK - 1).rev() { if look[i][0] < 0.0 { look[i] = look[i + 1]; } }
    look[0][0] >= 0.0
}
fn look(px: &[u8], w: usize, h: usize, s: &Seam, of_part: bool, mine: impl Fn(usize) -> bool) -> Option<Limb> {
    let on = |p: Vec2| -> Option<usize> { let (x, y) = (p.x.floor(), p.y.floor()); if x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 { return None; } let i = y as usize * w + x as usize; (px[i * 4 + 3] >= COVERS && mine(i)).then_some(i) };
    let into = if of_part { s.into } else { -s.into };
    // Which way it runs: from the cut to the middle of what comes next. What is not joined to it there does not count.
    let far = s.half * 2.2 + 6.0;
    let (x0, y0) = ((s.at.x - far).max(0.0) as usize, (s.at.y - far).max(0.0) as usize);
    let (bw, bh) = (((s.at.x + far) as usize + 1).min(w).saturating_sub(x0), ((s.at.y + far) as usize + 1).min(h).saturating_sub(y0));
    if bw == 0 || bh == 0 { return None; }
    let mut seen = vec![false; bw * bh];
    let mut next: Vec<(usize, usize)> = vec![];
    for k in -20..=20 { let p = s.at + s.along * s.half * 0.9 * k as f32 / 20.0 + into * 2.0; if on(p).is_some() { let (x, y) = (p.x as usize - x0, p.y as usize - y0); if x < bw && y < bh && !seen[y * bw + x] { seen[y * bw + x] = true; next.push((x, y)); } } }
    let (mut c, mut n) = (Vec2::ZERO, 0.0f32);
    while let Some((x, y)) = next.pop() {
        let p = vec2((x + x0) as f32 + 0.5, (y + y0) as f32 + 0.5);
        let d = p.distance(s.at);
        if d > s.half * 0.7 { c += p; n += 1.0; }
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let (a, b) = (x as i32 + dx, y as i32 + dy);
            if a < 0 || b < 0 || a >= bw as i32 || b >= bh as i32 { continue; }
            let (a, b) = (a as usize, b as usize);
            let q = vec2((a + x0) as f32 + 0.5, (b + y0) as f32 + 0.5);
            if !seen[b * bw + a] && q.distance(s.at) <= far && on(q).is_some() { seen[b * bw + a] = true; next.push((a, b)); }
        }
    }
    if n < 12.0 { return None; }
    let axis = (c / n - s.at).normalize_or(into);
    if axis.dot(into) < 0.45 { return None; }
    // Across it at several places: near the cut something else may still be in the way.
    let cap = s.half * 3.0 + 4.0;
    let across = |m: Vec2, side: Vec2| -> Option<(f32, f32)> {
        on(m)?;
        // Up to where the paint ends. Where the cut itself is in the way, the limb is not whole yet.
        let go = |d: Vec2| {
            let mut t = 0.0;
            while t < cap && on(m + d * (t + 0.5)).is_some() { t += 0.5; }
            let q = m + d * (t + 1.5);
            let cut = q.x >= 0.0 && q.y >= 0.0 && q.x < w as f32 && q.y < h as f32 && { let i = q.y as usize * w + q.x as usize; px[i * 4 + 3] >= COVERS && !mine(i) };
            (!cut).then_some(t)
        };
        Some((go(-side)?, go(side)?))
    };
    let (mut axis, mut from) = (axis, s.at);
    let mut good: Vec<(Vec2, f32)> = vec![];
    let mut long = 0.0;
    for _ in 0..3 {
        let side = axis.perp();
        let (far, step) = (s.half * 1.7 + 4.0, ((s.half * 1.7 + 4.0) / 90.0).max(0.8));
        let rows: Vec<(Vec2, f32)> = (0..=(far / step) as usize).filter_map(|k| { let m = from + axis * (2.0 + k as f32 * step); let (a, b) = across(m, side)?; Some((m + side * (b - a) * 0.5, (a + b) * 0.5)) }).collect();
        // A row at the corner of the cut can come out too short: not the very least, but nearly.
        let mut wide: Vec<f32> = rows.iter().map(|r| r.1).collect();
        wide.sort_by(f32::total_cmp);
        let Some(&thin) = wide.get(wide.len() / 6) else { return None };
        if thin < 1.5 || thin > s.half * 1.45 + 1.5 { return None; }
        // As far as it goes on about as wide.
        let fits = |r: &(Vec2, f32)| (thin * 0.87 - 1.0..=thin * 1.15 + 1.0).contains(&r.1);
        good = rows.into_iter().skip_while(|r| !fits(r)).take_while(fits).collect();
        // One place tells nothing about the way it runs.
        long = good.len() as f32 * step;
        if good.len() < 2 || long < s.half * 0.05 + 1.0 { return None; }
        let n = good.len() / 3;
        let mean = |v: &[(Vec2, f32)]| v.iter().map(|r| r.0).sum::<Vec2>() / v.len() as f32;
        let (a, b) = (mean(&good[..n.max(1)]), mean(&good[good.len() - n.max(1)..]));
        // Short stumps keep the way they were found to run.
        if a.distance(b) > s.half * 0.35 { axis = (b - a).normalize_or(axis); }
        from = a + axis * (s.at - a).dot(axis);
    }
    if axis.dot(into) < 0.35 { return None; }
    let side = axis.perp();
    // Of a short stump only what is right at the cut: a little on, something else begins.
    let mut wide: Vec<f32> = good.iter().map(|r| r.1).collect();
    wide.sort_by(f32::total_cmp);
    let good: Vec<(Vec2, f32)> = if long < s.half * 0.5 { let v: Vec<_> = good.into_iter().filter(|r| r.1 <= wide[0] + 1.0).collect(); let n = v.len().div_ceil(3); v[..n].to_vec() } else { good };
    let rows = &good[..];
    let mut look = vec![[0.0f32; 3]; LOOK];
    for (i, l) in look.iter_mut().enumerate() {
        // The usual colour there, so that a line across it does not count.
        let t = i as f32 / (LOOK - 1) as f32 * 2.0 - 1.0;
        let mut all: Vec<(u32, [u8; 3])> = rows.iter().filter_map(|(m, r)| { let i = on(*m + side * t * (r - 1.0))? * 4; Some((px[i] as u32 * 3 + px[i + 1] as u32 * 6 + px[i + 2] as u32, [px[i], px[i + 1], px[i + 2]])) }).collect();
        if all.is_empty() { l[0] = -1.0; continue; }
        all.sort_unstable();
        *l = all[all.len() / 2].1.map(|v| v as f32);
    }
    if !whole(&mut look) { return None; }
    let near = &good[..(good.len() / 2).max(1)];
    let r = near.iter().map(|r| r.1).sum::<f32>() / near.len() as f32;
    Some(Limb { of_part, axis, mid: from, r, look, sure: long > s.half * 0.5, long })
}
impl Limb {
    /// The middle of its end, where the cut is.
    fn end(&self, s: &Seam) -> Vec2 { self.mid + self.axis * (s.at - self.mid).dot(self.axis) }
    /// The colour at a place across it, from -1 to 1.
    fn tone(&self, t: f32) -> [f32; 3] {
        let x = (t.clamp(-1.0, 1.0) * 0.5 + 0.5) * (LOOK - 1) as f32;
        let (i, f) = ((x as usize).min(LOOK - 2), x.fract());
        let f = if x as usize >= LOOK - 1 { 1.0 } else { f };
        std::array::from_fn(|k| self.look[i][k] * (1.0 - f) + self.look[i + 1][k] * f)
    }
    /// A limb behind something large, such as a body, turns about a place well inside it, so that its round end
    /// never looks out. How far in.
    fn room(&self, px: &[u8], w: usize, h: usize, mask: &[u8], s: &Seam) -> f32 {
        let end = self.end(s);
        let side = self.axis.perp();
        let at = |p: Vec2| (p.x >= 0.0 && p.y >= 0.0 && p.x < w as f32 && p.y < h as f32).then(|| p.y as usize * w + p.x as usize);
        let hides = |p: Vec2| at(p).is_some_and(|i| px[i * 4 + 3] >= COVERS && mask[i] < 128);
        // It is larger when it goes on beside the limb. An upper arm behind a lower one has no room to spare.
        let d = self.r * 0.85;
        if ![-1.6f32, 1.6].iter().any(|k| hides(end - self.axis * d + side * *k * self.r)) { return 0.0; }
        // A slanting cut leaves a corner that should lie within the round end.
        let mut need = d;
        for k in -10..=10 { let t = k as f32 / 10.0 * (self.r - 1.0); let bow = (self.r * self.r - t * t).sqrt(); let mut a = 0.0; while a < self.r * 2.5 && at(end + side * t - self.axis * (a + 1.0)).is_some_and(|i| px[i * 4 + 3] >= COVERS && mask[i] >= 128) { a += 1.0; } need = need.max(a - bow); }
        let hidden = |d: f32| (0..24).filter(|k| { let v = Vec2::from_angle(*k as f32 / 24.0 * std::f32::consts::TAU) * (self.r - 1.0); let p = end - self.axis * d + v; hides(p) || at(p).is_some_and(|i| px[i * 4 + 3] >= COVERS) && v.dot(self.axis) > 0.0 }).count();
        // The nearest place that hides it best.
        let all: Vec<(f32, usize)> = (0..=6).map(|k| { let d = need + k as f32 * self.r * 0.12; (d, hidden(d)) }).collect();
        let best = all.iter().map(|a| a.1).max().unwrap();
        if best < 15 { return 0.0; }
        all.iter().find(|a| a.1 + 1 >= best).unwrap().0
    }
    /// Gives back what the line took from the wrong side: slivers of an outline that it ran along.
    fn tidy(&self, px: &[u8], w: usize, h: usize, mask: &[u8], s: &Seam, home: bool) -> Vec<u8> {
        let mut out = self.sort(px, w, h, mask, s, home);
        if self.sure { self.crumbs(px, w, h, &mut out, s, home); }
        out
    }
    /// The last bits next to the cut: ends of the other outline that stick out of the limb, ends of the limb that
    /// stick out of the other side, and the soft edge of an outline that crossed it.
    fn crumbs(&self, px: &[u8], w: usize, h: usize, out: &mut [u8], s: &Seam, home: bool) {
        let end = self.end(s);
        let side = self.axis.perp();
        let far = s.half.max(self.r) * 2.0 + 4.0;
        let (x0, y0, x1, y1) = ((end.x - far).max(0.0) as usize, (end.y - far).max(0.0) as usize, ((end.x + far) as usize + 1).min(w), ((end.y + far) as usize + 1).min(h));
        if x1 <= x0 || y1 <= y0 { return; }
        let (bw, bh) = (x1 - x0, y1 - y0);
        let at = |i: usize| (i / bw + y0) * w + i % bw + x0;
        let spot = |x: usize, y: usize| { let v = vec2((x + x0) as f32 + 0.5, (y + y0) as f32 + 0.5) - end; (v.dot(self.axis), v.dot(side) / self.r) };
        let side_of = |now: &[u8], x: usize, y: usize, limb: bool| { let i = (y + y0) * w + x + x0; px[i * 4 + 3] > 0 && ((now[i] >= 128) == self.of_part) == limb };
        let (to_limb, to_rest) = if self.of_part { (255, 0) } else { (0, 255) };
        let k = (self.r * 0.2).clamp(2.0, 14.0);
        let odd = |i: usize, t: f32, by: f32| { let c = self.tone(t); let q = at(i) * 4; (0..3).any(|k| (px[q + k] as f32 - c[k]).abs() >= by) };
        // Where the line itself ran, a pixel belongs to both a little. Not where that would show.
        if home {
            for i in 0..bw * bh {
                if matches!(out[at(i)], 0 | 255) { continue; }
                let (a, t) = spot(i % bw, i / bw);
                if a > self.r * 0.55 || t.abs() > 1.8 { continue; }
                out[at(i)] = if t.abs() > 1.0 + 1.5 / self.r || t.abs() < 1.0 - 2.0 / self.r && odd(i, t, 7.0) { to_rest } else if out[at(i)] >= 128 { 255 } else { 0 };
            }
        }
        let now = out.to_vec();
        let thin = opening(bw, bh, k, 1.2, |x, y| side_of(&now, x, y, true));
        let out_of = |x: usize, y: usize| thin[y * bw + x] && { let (a, t) = spot(x, y); a < self.r * 0.55 && t.abs() > 1.0 + 1.5 / self.r };
        for g in flood(bw, bh, &out_of, |x, y| side_of(&now, x, y, true)) { for i in g { out[at(i)] = to_rest; } }
        if home {
            let now = out.to_vec();
            let near = |x: usize, y: usize| { let (a, t) = spot(x, y); a > -self.r * 1.8 && t.abs() < 1.0 + 3.0 / self.r };
            // As coarse as the other side allows: next to a whole body a wide brush, next to bare lines a fine one.
            let count = |is: &dyn Fn(usize, usize) -> bool| (0..bw * bh).filter(|i| is(i % bw, i / bw)).count();
            let all = count(&|x, y| near(x, y) && side_of(&now, x, y, false));
            let mut thin = opening(bw, bh, self.r * 0.45, 1.2, |x, y| side_of(&now, x, y, false));
            if count(&|x, y| near(x, y) && thin[y * bw + x]) * 3 > all { thin = opening(bw, bh, k, 1.2, |x, y| side_of(&now, x, y, false)); }
            let out_of = |x: usize, y: usize| thin[y * bw + x] && near(x, y);
            for g in flood(bw, bh, &out_of, |x, y| side_of(&now, x, y, true)) { for i in g { out[at(i)] = to_limb; } }
        }
        if home {
            // A nick in the other outline where the outline of the limb crossed it: closed again. The limb gets
            // its own line back when its end is filled.
            let now = out.to_vec();
            let nick = opening(bw, bh, self.r * 0.3, 1.0, |x, y| !side_of(&now, x, y, false));
            for i in 0..bw * bh {
                let (x, y) = (i % bw, i / bw);
                if nick[i] && side_of(&now, x, y, true) && { let (a, t) = spot(x, y); a < self.r * 0.55 && t.abs() > 1.0 - 9.0 / self.r } { out[at(i)] = to_rest; }
            }
        }
        for _ in 0..2 {
            let now = out.to_vec();
            for i in 0..bw * bh {
                let (x, y) = (i % bw, i / bw);
                if !side_of(&now, x, y, true) { continue; }
                let (a, t) = spot(x, y);
                if a > self.r * 0.55 || t.abs() > 1.0 - 2.0 / self.r { continue; }
                if !odd(i, t, 7.0) { continue; }
                if (x.saturating_sub(1)..(x + 2).min(bw)).any(|a| (y.saturating_sub(1)..(y + 2).min(bh)).any(|b| side_of(&now, a, b, false))) { out[at(i)] = to_rest; }
            }
        }
    }
    fn sort(&self, px: &[u8], w: usize, h: usize, mask: &[u8], s: &Seam, home: bool) -> Vec<u8> {
        let mut out = mask.to_vec();
        if !self.sure { return out; }
        let end = self.end(s);
        let side = self.axis.perp();
        let far = s.half.max(self.r) * 2.0 + 4.0;
        let (x0, y0, x1, y1) = ((end.x - far).max(0.0) as usize, (end.y - far).max(0.0) as usize, ((end.x + far) as usize + 1).min(w), ((end.y + far) as usize + 1).min(h));
        if x1 <= x0 || y1 <= y0 { return out; }
        let (bw, bh) = (x1 - x0, y1 - y0);
        let on = |x: usize, y: usize| px[((y + y0) * w + x + x0) * 4 + 3] >= 128;
        let mine = |x: usize, y: usize| (mask[(y + y0) * w + x + x0] >= 128) == self.of_part;
        let band = (self.r * 0.55).max(4.0);
        // In the limb: whatever does not look like it, as long as it is joined to the other side there.
        let wrong = |x: usize, y: usize| {
            if !on(x, y) || !mine(x, y) { return false; }
            let v = vec2((x + x0) as f32 + 0.5, (y + y0) as f32 + 0.5) - end;
            let (a, t) = (v.dot(self.axis), v.dot(side) / self.r);
            if a > band { return false; }
            if t.abs() > 1.1 + 2.0 / self.r { return true; }
            let (c, i) = (self.tone(t), ((y + y0) * w + x + x0) * 4);
            (0..3).any(|k| (px[i + k] as f32 - c[k]).abs() > 34.0) && t.abs() < 1.0 - 2.0 / self.r
        };
        // In the rest: spurs thinner than an outline that stick out along the limb.
        let k = (self.r * 0.2).clamp(2.0, 14.0);
        let other = |x: usize, y: usize| on(x, y) && !mine(x, y);
        let thin = opening(bw, bh, k, 0.5 + k * 0.4, other);
        let spur = |x: usize, y: usize| { if !thin[y * bw + x] { return false; } let v = vec2((x + x0) as f32 + 0.5, (y + y0) as f32 + 0.5) - end; v.dot(self.axis) > -1.0 && v.length() < far };
        let small = k * k * 0.8;
        let set = |out: &mut [u8], group: &[usize], to: bool| for i in group {
            let (x, y) = (i % bw + x0, i / bw + y0);
            out[y * w + x] = if to { 255 } else { 0 };
            // The soft edge of the old line goes along.
            for dy in -1i32..=1 { for dx in -1i32..=1 { let (a, b) = (x as i32 + dx, y as i32 + dy); if a >= 0 && b >= 0 && a < w as i32 && b < h as i32 { let m = &mut out[b as usize * w + a as usize]; if *m > 0 && *m < 255 { *m = if to { 255 } else { 0 }; } } } }
        };
        let fine = opening(bw, bh, 1.2, 0.5, wrong);
        let give = |x: usize, y: usize| wrong(x, y) && !fine[y * bw + x];
        for g in flood(bw, bh, &give, other) { if g.len() as f32 >= small * 0.3 { set(&mut out, &g, !self.of_part); } }
        // A hairline of it, where the line ran along its soft edge.
        let hair = |x: usize, y: usize| wrong(x, y) && fine[y * bw + x];
        for g in flood(bw, bh, &hair, other) {
            let by = g.iter().filter(|i| { let (x, y) = (*i % bw, *i / bw); (x.saturating_sub(1)..(x + 2).min(bw)).any(|a| (y.saturating_sub(1)..(y + 2).min(bh)).any(|b| other(a, b))) }).count();
            if by * 2 >= g.len() && g.len() as f32 > self.r * 0.4 { set(&mut out, &g, !self.of_part); }
        }
        for g in flood(bw, bh, &spur, |x, y| on(x, y) && mine(x, y)) { if g.len() as f32 >= small { set(&mut out, &g, self.of_part); } }
        // What hangs on the limb by a thread now was behind that outline: it goes back as well.
        let now = out.clone();
        let mine = |x: usize, y: usize| on(x, y) && (now[(y + y0) * w + x + x0] >= 128) == self.of_part;
        let edge = nearest(bw, bh, |x, y| !mine(x, y));
        let core = |x: usize, y: usize| mine(x, y) && { let n = edge[y * bw + x]; n == u32::MAX || { let (a, b) = (n as usize % bw, n as usize / bw); (a as f32 - x as f32).hypot(b as f32 - y as f32) > 2.2 } };
        let bits = flood(bw, bh, &core, |_, _| true);
        if let Some(most) = (0..bits.len()).max_by_key(|i| bits[*i].len()) {
            let mut of = vec![usize::MAX; bw * bh];
            for (n, g) in bits.iter().enumerate() { for i in g { of[*i] = n; } }
            let close = nearest(bw, bh, |x, y| of[y * bw + x] != usize::MAX);
            for (n, g) in bits.iter().enumerate() {
                if n == most || g.len() * 3 > bits[most].len() { continue; }
                let all: Vec<usize> = (0..bw * bh).filter(|i| mine(i % bw, i / bw) && close[*i] != u32::MAX && of[close[*i] as usize] == n).collect();
                set(&mut out, &all, !self.of_part);
            }
        }
        // Dust: where the line only grazed the edge of the limb.
        {
            let now = out.clone();
            let left = |x: usize, y: usize| { let i = (y + y0) * w + x + x0; px[i * 4 + 3] > 0 && (now[i] >= 128) != self.of_part };
            let dust = opening(bw, bh, 1.5, 2.5, left);
            let all: Vec<usize> = (0..bw * bh).filter(|i| dust[*i]).collect();
            set(&mut out, &all, self.of_part);
        }
        // A cut a little outside the body: the stump goes along with the limb, up to the line around the body.
        if home {
            let now = out.clone();
            let left = |x: usize, y: usize| on(x, y) && (now[(y + y0) * w + x + x0] >= 128) != self.of_part;
            let spot = |x: usize, y: usize| { let v = vec2((x + x0) as f32 + 0.5, (y + y0) as f32 + 0.5) - end; (v.dot(self.axis), v.dot(side) / self.r) };
            let alike = |x: usize, y: usize| { let (a, t) = spot(x, y); if !left(x, y) || a > self.r * 1.2 || t.abs() > 1.0 - 2.0 / self.r { return false; } let (c, i) = (self.tone(t), ((y + y0) * w + x + x0) * 4); (0..3).all(|k| (px[i + k] as f32 - c[k]).abs() < 30.0) };
            let fine = opening(bw, bh, 1.5, 0.7, alike);
            let whole = |x: usize, y: usize| alike(x, y) && !fine[y * bw + x];
            let mut some = false;
            for g in flood(bw, bh, &whole, |_, _| true) {
                let (deep, high) = g.iter().map(|i| spot(i % bw, i / bw).0).fold((0.0f32, f32::MIN), |v, a| (v.0.min(a), v.1.max(a)));
                // Beside the cut, and closed off towards the body.
                let by = g.iter().any(|i| { let (x, y) = (i % bw, i / bw); (x.saturating_sub(3)..(x + 4).min(bw)).any(|a| (y.saturating_sub(3)..(y + 4).min(bh)).any(|b| on(a, b) && !left(a, b))) });
                if by && high > -self.r && g.len() as f32 >= (self.r * self.r * 0.06).max(small) && deep > -self.r * 1.8 { set(&mut out, &g, self.of_part); some = true; }
            }
            if !some { return out; }
            // And the outline of that stump.
            let now = out.clone();
            let left = |x: usize, y: usize| on(x, y) && (now[(y + y0) * w + x + x0] >= 128) != self.of_part;
            let thin = opening(bw, bh, k, 0.5 + k * 0.4, left);
            let spur = |x: usize, y: usize| thin[y * bw + x] && { let (a, t) = spot(x, y); a > -self.r * 1.8 && t.abs() < 1.6 };
            for g in flood(bw, bh, &spur, |x, y| on(x, y) && !left(x, y)) { if g.len() as f32 >= small { set(&mut out, &g, self.of_part); } }
        }
        out
    }
    /// Its hidden end: it goes on a little under what covers it and ends round, like a ball in its socket.
    /// `to`: one when what goes on under is the other side of the cut, minus one when it is the limb itself.
    #[allow(clippy::too_many_arguments)]
    fn round(&self, front: &[u8], back: &mut [u8], w: usize, h: usize, s: &Seam, to: f32, shift: f32, far: f32) {
        let side = self.axis.perp();
        let (at, under) = (self.end(s) - self.axis * shift, self.axis * to);
        let span = self.r.max(far) + shift + 3.0;
        let (x0, y0, x1, y1) = ((at.x - span).max(0.0) as usize, (at.y - span).max(0.0) as usize, ((at.x + span) as usize + 1).min(w), ((at.y + span) as usize + 1).min(h));
        if x1 <= x0 || y1 <= y0 { return; }
        let part = &mut back[y0 * w * 4..y1 * w * 4];
        crew::rows(part, w * 4, |y, row| for x in x0..x1 {
            let p = &mut row[x * 4..x * 4 + 4];
            if p[3] >= COVERS || front[((y + y0) * w + x) * 4 + 3] < COVERS { continue; }
            let v = vec2(x as f32 + 0.5, (y + y0) as f32 + 0.5) - at;
            let (u, t) = (v.dot(under), v.dot(side));
            let (c, edge) = if u <= 0.0 {
                // Between its real end and the round one.
                if -u > shift + 3.0 + self.r { continue; }
                (self.tone(t / self.r), self.r - t.abs())
            } else {
                let u = u * self.r / far.max(1.0);
                let d = (t * t + u * u).sqrt();
                // The two sides meet at the far end.
                let k = ((t / d.max(0.01)) * 1.6 + 0.5).clamp(0.0, 1.0);
                let (a, b) = (self.tone(-d / self.r), self.tone(d / self.r));
                (std::array::from_fn(|i| a[i] * (1.0 - k) + b[i] * k), self.r - d)
            };
            let cover = ((edge + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
            if cover <= p[3] { continue; }
            *p.first_chunk_mut::<4>().unwrap() = [(c[0] + 0.5) as u8, (c[1] + 0.5) as u8, (c[2] + 0.5) as u8, cover];
        });
    }
}
/// What a round brush of radius `k` cannot reach from inside: the thin bits of a shape.
fn opening(w: usize, h: usize, k: f32, more: f32, is: impl Fn(usize, usize) -> bool) -> Vec<bool> {
    let far = |v: &[u32], i: usize| if v[i] == u32::MAX { f32::MAX } else { let n = v[i] as usize; vec2((n % w) as f32 - (i % w) as f32, (n / w) as f32 - (i / w) as f32).length() };
    let out = nearest(w, h, |x, y| !is(x, y));
    let core: Vec<bool> = (0..w * h).map(|i| is(i % w, i / w) && far(&out, i) > k).collect();
    let back = nearest(w, h, |x, y| core[y * w + x]);
    (0..w * h).map(|i| is(i % w, i / w) && far(&back, i) > k + more).collect()
}
/// Groups of places where `is` holds, of which at least one is next to a place where `by` holds.
fn flood(w: usize, h: usize, is: &impl Fn(usize, usize) -> bool, by: impl Fn(usize, usize) -> bool) -> Vec<Vec<usize>> {
    let mut left: Vec<bool> = (0..w * h).map(|i| is(i % w, i / w)).collect();
    let mut all = vec![];
    for start in 0..w * h {
        if !left[start] { continue; }
        left[start] = false;
        let (mut group, mut next, mut joined) = (vec![], vec![start], false);
        while let Some(i) = next.pop() {
            group.push(i);
            let (x, y) = (i % w, i / w);
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (a, b) = (x as i32 + dx, y as i32 + dy);
                if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue; }
                let j = b as usize * w + a as usize;
                if left[j] { left[j] = false; next.push(j); } else if !joined && by(a as usize, b as usize) { joined = true; }
            }
        }
        if joined { all.push(group); }
    }
    all
}

/// Lets what lies behind go on under what lies in front, only where that hides it completely.
fn fill(front: &[u8], back: &mut [u8], px: &[u8], w: usize, h: usize, far: f32) {
    // Nothing to do beyond this box.
    let (mut a, mut b, mut c, mut d) = (w, h, 0, 0);
    for y in 0..h { for x in 0..w { if back[(y * w + x) * 4 + 3] >= COVERS { a = a.min(x); b = b.min(y); c = c.max(x + 1); d = d.max(y + 1); } } }
    if c == 0 { return; }
    let f = far.ceil() as usize + 1;
    let (x0, y0, x1, y1) = (a.saturating_sub(f), b.saturating_sub(f), (c + f).min(w), (d + f).min(h));
    let (bw, bh) = (x1 - x0, y1 - y0);
    // The nearest pixel of what lies behind, for each one in the box.
    let near = nearest(bw, bh, |x, y| back[((y + y0) * w + x + x0) * 4 + 3] >= COVERS);
    let part = &mut back[y0 * w * 4..y1 * w * 4];
    crew::rows(part, w * 4, |y, row| for x in x0..x1 {
        let p = &mut row[x * 4..x * 4 + 4];
        if p[3] >= COVERS || front[((y + y0) * w + x) * 4 + 3] < COVERS { continue; }
        let n = near[y * bw + x - x0];
        if n == u32::MAX { continue; }
        let (nx, ny) = (n as usize % bw, n as usize / bw);
        if (vec2(nx as f32, ny as f32) - vec2((x - x0) as f32, y as f32)).length() > far { continue; }
        let i = ((ny + y0) * w + nx + x0) * 4;
        p.copy_from_slice(&[px[i], px[i + 1], px[i + 2], 255]);
    });
}

/// For every place the nearest one that counts, as its number in the box; exact enough for colours (two passes
/// over the eight neighbours). `u32::MAX` when there is none.
fn nearest(w: usize, h: usize, is: impl Fn(usize, usize) -> bool) -> Vec<u32> {
    let mut v = vec![u32::MAX; w * h];
    for y in 0..h { for x in 0..w { if is(x, y) { v[y * w + x] = (y * w + x) as u32; } } }
    let dist = |x: usize, y: usize, n: u32| { let (a, b) = ((n as usize % w) as i64 - x as i64, (n as usize / w) as i64 - y as i64); a * a + b * b };
    let mut look = |x: usize, y: usize, by: &[(i32, i32)]| {
        let i = y * w + x;
        let mut best = v[i];
        let mut far = if best == u32::MAX { i64::MAX } else { dist(x, y, best) };
        for (dx, dy) in by {
            let (a, b) = (x as i32 + dx, y as i32 + dy);
            if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue; }
            let n = v[b as usize * w + a as usize];
            if n == u32::MAX { continue; }
            let d = dist(x, y, n);
            if d < far { far = d; best = n; }
        }
        v[i] = best;
    };
    for y in 0..h { for x in 0..w { look(x, y, &[(-1, 0), (0, -1), (-1, -1), (1, -1)]); } for x in (0..w).rev() { look(x, y, &[(1, 0)]); } }
    for y in (0..h).rev() { for x in (0..w).rev() { look(x, y, &[(1, 0), (0, 1), (1, 1), (-1, 1)]); } for x in 0..w { look(x, y, &[(-1, 0)]); } }
    v
}

/// The box around everything that can be seen: x0, y0, x1, y1.
pub fn around(px: &[u8], w: usize, h: usize) -> Option<[u32; 4]> {
    let ends = crew::map(h, |y| { let r = &px[y * w * 4..(y + 1) * w * 4]; let a = r.chunks_exact(4).position(|p| p[3] > 0)?; Some((a, r.chunks_exact(4).rposition(|p| p[3] > 0).unwrap() + 1)) });
    let mut b = [u32::MAX, u32::MAX, 0, 0];
    for (y, (a, c)) in ends.into_iter().enumerate().filter_map(|(y, e)| Some((y as u32, e?))) { b = [b[0].min(a as u32), b[1].min(y), b[2].max(c as u32), y + 1]; }
    (b[2] > 0).then_some(b)
}

/// Paper behind a drawing: the colour that all four corners share, if they do.
pub fn paper(px: &[u8], w: usize, h: usize) -> Option<[u8; 3]> {
    if w < 4 || h < 4 { return None; }
    let at = |x: usize, y: usize| { let i = (y * w + x) * 4; [px[i], px[i + 1], px[i + 2], px[i + 3]] };
    let c = [at(0, 0), at(w - 1, 0), at(0, h - 1), at(w - 1, h - 1)];
    let near = |a: [u8; 4], b: [u8; 4]| (0..3).all(|i| a[i].abs_diff(b[i]) < 14);
    (c.iter().all(|p| p[3] > 250) && c.iter().all(|p| near(*p, c[0]))).then(|| [c[0][0], c[0][1], c[0][2]])
}
/// Takes the paper away from around a drawing, and its colour out of the soft edge. What is white inside stays.
pub fn without_paper(px: &mut [u8], w: usize, h: usize, paper: [u8; 3]) {
    let off = |p: &[u8]| (0..3).map(|i| p[i].abs_diff(paper[i]) as u32).max().unwrap();
    let mut out = vec![false; w * h];
    let mut todo: Vec<usize> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])).collect();
    while let Some(i) = todo.pop() {
        if out[i] || off(&px[i * 4..]) > 22 && px[i * 4 + 3] > 8 { continue; }
        out[i] = true;
        let (x, y) = (i % w, i / w);
        if x > 0 { todo.push(i - 1); } if x + 1 < w { todo.push(i + 1); } if y > 0 { todo.push(i - w); } if y + 1 < h { todo.push(i + w); }
    }
    let old = px.to_vec();
    crew::rows(px, w * 4, |y, row| for (x, p) in row.chunks_exact_mut(4).enumerate() {
        let i = y * w + x;
        if out[i] { p.fill(0); continue; }
        // On the edge a pixel is part line, part paper: how much, tells the pixel one step further in.
        let (mut edge, mut ink, mut best) = (false, [0u8; 3], 0u32);
        for dy in -2i32..=2 { for dx in -2i32..=2 {
            let (a, b) = (x as i32 + dx, y as i32 + dy);
            if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue; }
            let j = b as usize * w + a as usize;
            if out[j] { edge |= dx.abs() <= 1 && dy.abs() <= 1; continue; }
            let d = off(&old[j * 4..]);
            if d > best { best = d; ink = [old[j * 4], old[j * 4 + 1], old[j * 4 + 2]]; }
        } }
        if !edge || best < 24 { continue; }
        let k = (off(&old[i * 4..]) as f32 / best as f32).clamp(0.0, 1.0);
        // Only what really is a mixture of the two: skin beside a blue sleeve stays skin.
        let mixed = (0..3).all(|c| (paper[c] as f32 * (1.0 - k) + ink[c] as f32 * k - old[i * 4 + c] as f32).abs() < 20.0);
        if mixed && k < 0.97 { p[..3].copy_from_slice(&ink); p[3] = (p[3] as f32 * k + 0.5) as u8; }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A body with an arm to the right, both with a dark line around them.
    fn figure() -> (Vec<u8>, usize, usize) {
        let (w, h) = (160usize, 100usize);
        let mut px = vec![0u8; w * h * 4];
        let mut set = |x: usize, y: usize, c: [u8; 4]| px[(y * w + x) * 4..][..4].copy_from_slice(&c);
        for y in 0..h { for x in 0..w {
            let body = (10..60).contains(&x) && (10..90).contains(&y);
            let arm = (50..150).contains(&x) && (40..60).contains(&y);
            let inner = (13..57).contains(&x) && (13..87).contains(&y) || (50..147).contains(&x) && (43..57).contains(&y);
            if body || arm { set(x, y, if inner { [220, 150, 90, 255] } else { [20, 16, 24, 255] }); }
        } }
        (px, w, h)
    }
    fn over(a: &[u8], b: &[u8]) -> Vec<u8> {
        a.chunks_exact(4).zip(b.chunks_exact(4)).flat_map(|(f, b)| { let (x, y) = (f[3] as f32 / 255.0, b[3] as f32 / 255.0); let o = x + y * (1.0 - x); let c = |i: usize| if o > 0.0 { ((f[i] as f32 * x + b[i] as f32 * y * (1.0 - x)) / o + 0.5) as u8 } else { 0 }; [c(0), c(1), c(2), (o * 255.0 + 0.5) as u8] }).collect()
    }
    fn same(a: &[u8], b: &[u8]) { for (i, (a, b)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() { assert!(a[3].abs_diff(b[3]) <= 2 && (a[3] < 6 || (0..3).all(|k| a[k].abs_diff(b[k]) <= 3)), "pixel {i}: {a:?} {b:?}"); } }
    /// Everything right of a slanted, soft line.
    fn line(w: usize, h: usize) -> Vec<u8> { (0..w * h).map(|i| { let (x, y) = ((i % w) as f32, (i / w) as f32); (((x - 80.0 + (y - 50.0) * 0.1) + 0.5).clamp(0.0, 1.0) * 255.0) as u8 }).collect() }

    #[test] fn nothing_changes_until_it_moves() {
        let (px, w, h) = figure();
        let m = line(w, h);
        for reach in [None, Some(0.0), Some(4.0), Some(300.0)] {
            let c = cut(&px, w, h, &m, true, reach); same(&over(&c.part, &c.rest), &px);
            let c = cut(&px, w, h, &m, false, reach); same(&over(&c.rest, &c.part), &px);
        }
        // A see-through drawing as well.
        let mut thin = px.clone(); for p in thin.chunks_exact_mut(4) { p[3] = (p[3] as u32 * 130 / 255) as u8; }
        let c = cut(&thin, w, h, &m, true, None); same(&over(&c.part, &c.rest), &thin);
    }
    #[test] fn a_limb_gets_a_round_end() {
        let (px, w, h) = figure();
        let c = cut(&px, w, h, &line(w, h), true, None);
        let s = c.seam.unwrap();
        assert!(s.straight && s.at.distance(vec2(80.0, 50.0)) < 1.5, "{s:?}");
        assert!((s.half - 10.0).abs() < 1.5 && s.into.x > 0.9, "{s:?}");
        let at = |x: usize, y: usize| &c.rest[(y * w + x) * 4..][..4];
        // Skin in the middle of the round end, the dark line around it, nothing beyond.
        assert_eq!(at(84, 50), [220, 150, 90, 255]);
        assert!(at(89, 50)[0] < 60 && at(89, 50)[3] > 200, "{:?}", at(89, 50));
        assert_eq!(at(93, 50)[3], 0);
        assert_eq!(at(89, 42)[3], 0);
    }
    #[test] fn a_patch_in_the_middle_is_filled_in() {
        let (px, w, h) = figure();
        let m: Vec<u8> = (0..w * h).map(|i| if (25..45).contains(&(i % w)) && (30..60).contains(&(i / w)) { 255 } else { 0 }).collect();
        let c = cut(&px, w, h, &m, true, Some(200.0));
        assert!(!c.seam.unwrap().straight);
        assert!((25..45).all(|x| (30..60).all(|y| c.rest[(y * w + x) * 4..][..4] == [220, 150, 90, 255])));
        same(&over(&c.part, &c.rest), &px);
        assert_eq!(around(&c.part, w, h), Some([25, 30, 45, 60]));
    }
    #[test] fn paper_goes_and_white_inside_stays() {
        let (w, h) = (40, 40);
        let mut px: Vec<u8> = vec![255; w * h * 4];
        for y in 8..32 { for x in 8..32 { let edge = !(11..29).contains(&x) || !(11..29).contains(&y); if edge { let soft = x == 8 || y == 8 || x == 31 || y == 31; px[(y * w + x) * 4..][..3].copy_from_slice(&if soft { [128; 3] } else { [0; 3] }); } } }
        let c = paper(&px, w, h).unwrap();
        without_paper(&mut px, w, h, c);
        let at = |x: usize, y: usize| &px[(y * w + x) * 4..][..4];
        assert_eq!(at(2, 2)[3], 0);
        assert_eq!(at(20, 20), [255; 4]);
        assert_eq!(at(20, 9), [0, 0, 0, 255]);
        assert!(at(20, 8)[3].abs_diff(128) < 4 && at(20, 8)[0] == 0);
        assert!(paper(&px, w, h).is_none());
    }
}
