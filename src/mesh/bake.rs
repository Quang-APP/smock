//! Shade in creases: how much of the sky each spot of the model sees, worked out once.
use super::Mesh;
use glam::Vec3;

/// For every pixel 0 (deep in a crease) to 1 (open). Pixels outside of the model stay 1.
/// `reach` is how far away something may be and still darken, as a part of the model's size.
pub fn creases(m: &Mesh, w: u32, h: u32, reach: f32, progress: &(dyn Fn(f32) + Sync)) -> Vec<f32> {
    // Worked out on a smaller picture; shade is soft, so nobody sees the difference.
    let k = (w.max(h) as f32 / 420.0).max(1.0);
    let (sw, sh) = ((w as f32 / k).ceil() as u32, (h as f32 / k).ceil() as u32);
    let (lo, hi) = m.bounds();
    let far = (hi - lo).length() * reach;
    let step = (hi - lo).length() * 2e-4;
    const RAYS: u32 = 72;
    m.ray(lo, Vec3::X); // makes the search tree before the threads start
    let done = std::sync::atomic::AtomicU32::new(0);
    let total = sw * sh / 2;
    let raw = m.bake(sw, sh, f32::NAN, |t, wt| {
        let c = m.corners(t);
        let face = m.face_normal(t);
        let n = m.normal[t];
        let n = (n[0] * wt.x + n[1] * wt.y + n[2] * wt.z).normalize_or(face);
        let p = c[0] * wt.x + c[1] * wt.y + c[2] * wt.z + face * step;
        let (x, y) = n.any_orthonormal_pair();
        // The same pattern of directions everywhere, turned a little from spot to spot.
        let turn = ((wt.x * 7919.0 + wt.y * 104_729.0 + t as f32 * 13.7).sin() * 43758.547).fract();
        let mut open = 0.0;
        for i in 0..RAYS {
            let a = (i as f32 + 0.5) / RAYS as f32;
            let phi = (i as f32 * 0.618_034 + turn) * std::f32::consts::TAU;
            let (r, z) = (a.sqrt(), (1.0 - a).sqrt());
            let d = x * (phi.cos() * r) + y * (phi.sin() * r) + n * z;
            if d.dot(face) <= 0.0 { open += 0.5; continue; }
            match m.ray(p, d) { Some((_, dist)) if dist < far => open += (dist / far).powi(2) * 0.9, _ => open += 1.0 }
        }
        let d = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if d.is_multiple_of(4096) { progress((d as f32 / total as f32).min(0.99)); }
        open / RAYS as f32
    });
    // Smooth away the grain, never across to pixels outside of the model.
    let (iw, ih) = (sw as i32, sh as i32);
    let soft = |src: &[f32]| -> Vec<f32> {
        (0..src.len()).map(|i| {
            if src[i].is_nan() { return f32::NAN; }
            let (x, y) = (i as i32 % iw, i as i32 / iw);
            let (mut s, mut n) = (0.0, 0.0);
            for b in -1..=1 { for a in -1..=1 { let (p, q) = (x + a, y + b); if p >= 0 && q >= 0 && p < iw && q < ih { let v = src[(q * iw + p) as usize]; if !v.is_nan() { let k = if a == 0 && b == 0 { 2.0 } else { 1.0 }; s += v * k; n += k; } } } }
            s / n
        }).collect()
    };
    let mut s = soft(&soft(&raw));
    // Carry the values a little past the edge, so that reading in between never meets a hole.
    for _ in 0..3 {
        let o = s.clone();
        for i in 0..o.len() {
            if !o[i].is_nan() { continue; }
            let (x, y) = (i as i32 % iw, i as i32 / iw);
            let (mut a, mut n) = (0.0, 0.0);
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (1, -1), (-1, 1)] { let (p, q) = (x + dx, y + dy); if p >= 0 && q >= 0 && p < iw && q < ih && !o[(q * iw + p) as usize].is_nan() { a += o[(q * iw + p) as usize]; n += 1.0; } }
            if n > 0.0 { s[i] = a / n; }
        }
    }
    (0..(w * h) as usize).map(|i| {
        let (x, y) = (((i as u32 % w) as f32 + 0.5) / k - 0.5, ((i as u32 / w) as f32 + 0.5) / k - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (mut v, mut n) = (0.0, 0.0);
        for (dx, dy, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
            let (p, q) = ((x0 as i32 + dx).clamp(0, iw - 1), (y0 as i32 + dy).clamp(0, ih - 1));
            let o = s[(q * iw + p) as usize];
            if !o.is_nan() { v += o * k; n += k; }
        }
        if n > 0.0 { v / n } else { 1.0 }
    }).collect()
}
