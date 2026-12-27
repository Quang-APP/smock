//! Keeps the paint when the model was changed: finds for every pixel of the new layout where its colour was.
use super::{Mesh, weights2};
use glam::{Vec2, Vec3};

/// Where each pixel's colour comes from.
pub enum Move {
    /// Every pixel stays where it is.
    Same,
    /// For each pixel its old place, in pixels, or NaN where the model is new.
    From(Vec<Vec2>),
}

/// How much of the surface kept its place in the picture.
pub fn plan(old: &Mesh, new: &Mesh, w: u32, h: u32) -> Move {
    let size = Vec2::new(w as f32, h as f32);
    let q = |u: &[Vec2; 3]| -> [i32; 6] {
        let p = u.map(|p| ((p.x * 16384.0).round() as i32, (p.y * 16384.0).round() as i32));
        // The same triangle whichever corner comes first.
        let k = (0..3).min_by_key(|i| p[*i]).unwrap();
        let (a, b, c) = (p[k], p[(k + 1) % 3], p[(k + 2) % 3]);
        [a.0, a.1, b.0, b.1, c.0, c.1]
    };
    // Triangles that kept their place in the picture keep their pixels, wherever they went on the model.
    let have: std::collections::HashSet<[i32; 6]> = old.uv.iter().map(q).collect();
    let kept: Vec<bool> = new.uv.iter().map(|u| have.contains(&q(u))).collect();
    if kept.iter().all(|k| *k) && new.len() <= old.len() { return Move::Same; }
    // The same triangles in the same order, only unfolded in another way: go by number.
    let numbered = old.len() == new.len() && old.tri == new.tri && old.pos.len() == new.pos.len();
    let (lo, hi) = old.bounds();
    let far = (hi - lo).length() * 0.12;
    old.ray(lo, Vec3::X);
    let nan = Vec2::splat(f32::NAN);
    Move::From(new.bake(w, h, nan, |t, wt| {
        if kept[t] { let u = new.uv[t]; return (u[0] * wt.x + u[1] * wt.y + u[2] * wt.z) * size; }
        if numbered { let u = old.uv[t]; return (u[0] * wt.x + u[1] * wt.y + u[2] * wt.z) * size; }
        let c = new.corners(t);
        let p = c[0] * wt.x + c[1] * wt.y + c[2] * wt.z;
        let n = new.face_normal(t);
        // The nearest old surface that faces the same way; failing that, the nearest at all.
        let found = old.nearest_if(p, &|o| old.face_normal(o).dot(n) > 0.3).filter(|f| f.2 < far).or_else(|| old.nearest(p).filter(|f| f.2 < far * 0.5));
        match found { Some((o, at, _)) => old.uv_at(o, at) * size, None => nan }
    }))
}

/// A layer's pixels (straight RGBA) at their new places. `soft` mixes neighbours; leave it off for hard pixels.
pub fn carry(px: &[u8], from: &[Vec2], owner: &[u32], w: u32, h: u32, soft: bool) -> Vec<u8> {
    let mut out = vec![0u8; px.len()];
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get()).min(16);
    let rows = (h as usize).div_ceil(cores).max(1) * w as usize;
    std::thread::scope(|s| {
        for (part, from) in out.chunks_mut(rows * 4).zip(from.chunks(rows)) {
            s.spawn(move || {
                for (o, f) in part.chunks_exact_mut(4).zip(from) {
                    if f.x.is_nan() { continue; }
                    let at = |x: i32, y: i32| -> Option<[f32; 4]> {
                        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { return None; }
                        let i = (y as u32 * w + x as u32) as usize;
                        if owner[i] == u32::MAX { return None; }
                        Some([px[i * 4] as f32, px[i * 4 + 1] as f32, px[i * 4 + 2] as f32, px[i * 4 + 3] as f32])
                    };
                    let g = *f - 0.5;
                    let near = f.floor();
                    if !soft || (g - g.round()).abs().max_element() < 0.02 {
                        if let Some(c) = at(near.x as i32, near.y as i32) { for k in 0..4 { o[k] = c[k] as u8; } continue; }
                    }
                    let b = g.floor();
                    let k = g - b;
                    let (mut c, mut n) = ([0.0f32; 4], 0.0);
                    for (dx, dy, wt) in [(0, 0, (1.0 - k.x) * (1.0 - k.y)), (1, 0, k.x * (1.0 - k.y)), (0, 1, (1.0 - k.x) * k.y), (1, 1, k.x * k.y)] {
                        if let Some(v) = at(b.x as i32 + dx, b.y as i32 + dy) { let a = v[3] * wt; for i in 0..3 { c[i] += v[i] * a; } c[3] += a; n += wt; }
                    }
                    if n < 0.01 {
                        // On the very edge: take whatever inside pixel is nearest.
                        'far: for r in 1..4i32 { for y in -r..=r { for x in -r..=r { if let Some(v) = at(near.x as i32 + x, near.y as i32 + y) { for i in 0..4 { o[i] = v[i] as u8; } break 'far; } } } }
                        continue;
                    }
                    if c[3] > 0.0 { for i in 0..3 { o[i] = (c[i] / c[3] + 0.5) as u8; } o[3] = (c[3] / n + 0.5) as u8; }
                }
            });
        }
    });
    out
}

/// A place on the old model on the new one: for stickers. Goes by the triangle it sat on if that still exists.
pub fn follow(old: &Mesh, new: &Mesh, at: Vec3) -> Option<(Vec3, Vec3)> {
    let (t, p, _) = old.nearest(at)?;
    let u = old.uv_at(t, p);
    let same = old.uv[t];
    if let Some(k) = (0..new.len()).find(|k| (0..3).all(|c| new.uv[*k][c].distance_squared(same[c]) < 1e-9)) {
        let w = weights2(new.uv[k], u);
        let c = new.corners(k);
        return Some((c[0] * w.x + c[1] * w.y + c[2] * w.z, new.face_normal(k)));
    }
    let (k, q, _) = new.nearest(at)?;
    Some((q, new.normal_at(k, q)))
}
