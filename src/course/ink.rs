//! Puts strokes on the page: ink with the width of the hand's pressure, blue pencil, the pen of the demonstration.
use super::judge::Stroke;
use egui::{Color32, Mesh, Painter, Pos2, Shape, pos2};
use glam::{Vec2, vec2};

pub const PAPER: Color32 = Color32::from_rgb(244, 241, 234);
pub const INK: Color32 = Color32::from_rgb(38, 36, 44);
/// The blue of a drawing pencil that doesn't show on copies: for helping lines.
pub const BLUE: Color32 = Color32::from_rgb(82, 148, 214);
/// The teacher's pencil.
pub const RED: Color32 = Color32::from_rgb(226, 84, 60);
pub const GREY: Color32 = Color32::from_rgb(196, 191, 180);

pub fn see(c: Color32, a: f32) -> Color32 { c.gamma_multiply(a.clamp(0.0, 1.0)) }
pub fn width(k: f32, mouse: bool) -> f32 { if mouse { 1.0 } else { 0.26 + 1.35 * k.clamp(0.0, 1.0).powf(0.85) } }

/// A band with soft edges; `w` is the width at each point.
pub fn band(p: &[Pos2], w: &[f32], c: Color32) -> Mesh {
    let mut m = Mesh::default();
    if p.is_empty() { return m; }
    let clear = Color32::TRANSPARENT;
    const F: f32 = 0.9;
    let cap = |m: &mut Mesh, q: Pos2, r: f32| { let n = 12; let i = m.vertices.len() as u32; m.colored_vertex(q, c); for k in 0..n { let a = k as f32 / n as f32 * std::f32::consts::TAU; let d = egui::vec2(a.cos(), a.sin()); m.colored_vertex(q + d * (r - F * 0.5).max(0.0), c); m.colored_vertex(q + d * (r + F * 0.5), clear); } for k in 0..n { let (a, b) = (i + 1 + k * 2, i + 1 + (k + 1) % n * 2); m.add_triangle(i, a, b); m.add_triangle(a, a + 1, b + 1); m.add_triangle(a, b + 1, b); } };
    cap(&mut m, p[0], w[0] * 0.5); cap(&mut m, p[p.len() - 1], w[w.len() - 1] * 0.5);
    let n = p.len();
    let mut last: Option<u32> = None;
    for i in 0..n {
        let d = p[(i + 1).min(n - 1)] - p[i.max(1) - 1];
        if d.length() < 1e-4 { continue; }
        // At a sharp turn the band starts anew, with a round joint.
        if i > 0 && i + 1 < n { let (a, b) = (p[i] - p[i - 1], p[i + 1] - p[i]); if a.dot(b) < 0.3 * a.length() * b.length() { cap(&mut m, p[i], w[i] * 0.5); } }
        let e = d.normalized().rot90(); let r = w[i] * 0.5;
        let v = m.vertices.len() as u32;
        m.colored_vertex(p[i] + e * (r + F * 0.5), clear); m.colored_vertex(p[i] + e * (r - F * 0.5).max(0.0), c); m.colored_vertex(p[i] - e * (r - F * 0.5).max(0.0), c); m.colored_vertex(p[i] - e * (r + F * 0.5), clear);
        if let Some(l) = last { for k in 0..3 { m.add_triangle(l + k, l + k + 1, v + k); m.add_triangle(l + k + 1, v + k + 1, v + k); } }
        last = Some(v);
    }
    m
}
pub fn stroke(p: &Painter, s: &Stroke, to: &dyn Fn(Vec2) -> Pos2, scale: f32, c: Color32) {
    if s.dots.is_empty() { return; }
    let size = scale * s.fat();
    // A little rounder than what came in, without moving it.
    let mut q = Vec::with_capacity(s.dots.len()); let mut w = Vec::with_capacity(s.dots.len());
    for (i, d) in s.dots.iter().enumerate() { let a = to(d.p); if i > 0 && i + 1 < s.dots.len() && q.last().is_some_and(|l: &Pos2| l.distance(a) < 0.7) { continue; } q.push(a); let n = [i.saturating_sub(1), i, (i + 1).min(s.dots.len() - 1)].iter().map(|j| s.dots[*j].k).sum::<f32>() / 3.0; w.push((size * width(n, s.mouse) * if s.soft { 0.7 } else { 1.0 }).max(0.9)); }
    p.add(Shape::mesh(band(&q, &w, c)));
}
/// An even line; `share` of it from the start is shown.
pub fn line(p: &Painter, v: &[Vec2], to: &dyn Fn(Vec2) -> Pos2, w: f32, c: Color32, share: f32) {
    if v.len() < 2 || share <= 0.0 { return; }
    let v = if share < 1.0 { let n = 80.max(v.len()); let e = super::geo::even(v, n); let k = (share * (n - 1) as f32).max(1.0); let mut o: Vec<Vec2> = e[..=k as usize].to_vec(); if k.fract() > 0.0 && (k as usize) + 1 < n { o.push(e[k as usize].lerp(e[k as usize + 1], k.fract())); } o } else { v.to_vec() };
    let q: Vec<Pos2> = v.iter().map(|p| to(*p)).collect();
    p.add(Shape::mesh(band(&q, &vec![w; q.len()], c)));
}
pub fn dashed(p: &Painter, v: &[Vec2], to: &dyn Fn(Vec2) -> Pos2, w: f32, c: Color32) { let q: Vec<Pos2> = v.iter().map(|p| to(*p)).collect(); p.extend(Shape::dashed_line(&q, egui::Stroke::new(w, c), 7.0, 6.0)); }
/// The pen of the demonstration. `up`: 0 touches the page, 1 hovers above it.
pub fn pen(p: &Painter, at: Pos2, up: f32, a: f32) {
    let k = 1.0 + up * 0.04;
    let lift = egui::vec2(0.0, -11.0 * up);
    let f = |x: f32, y: f32| at + lift + egui::vec2(x, y) * k;
    p.circle_filled(at + egui::vec2(1.0 + 7.0 * up, 1.5 + 6.0 * up), 3.0 + up * 3.0, Color32::from_black_alpha(((70.0 - 36.0 * up) * a) as u8));
    let body = [f(7.6, -13.4), f(56.0, -78.0), f(66.0, -70.6), f(16.6, -6.6)];
    let tip = [f(0.0, 0.0), f(7.6, -13.4), f(16.6, -6.6)];
    p.add(Shape::convex_polygon(body.to_vec(), see(Color32::from_rgb(58, 58, 66), a), egui::Stroke::NONE));
    p.add(Shape::convex_polygon(vec![f(9.8, -11.6), f(58.4, -76.2), f(61.0, -74.2), f(12.4, -9.8)], see(Color32::from_rgb(104, 104, 114), a), egui::Stroke::NONE));
    p.add(Shape::convex_polygon(tip.to_vec(), see(Color32::from_rgb(226, 214, 196), a), egui::Stroke::NONE));
    p.add(Shape::convex_polygon(vec![f(0.0, 0.0), f(2.9, -5.0), f(6.2, -2.5)], see(INK, a), egui::Stroke::NONE));
}
pub fn dot(p: &Painter, at: Pos2, r: f32, c: Color32) { p.circle_filled(at, r, c); }
pub fn cross(p: &Painter, at: Pos2, r: f32, c: Color32) { for d in [egui::vec2(r, r), egui::vec2(r, -r)] { p.line_segment([at - d, at + d], egui::Stroke::new(1.6, c)); } }

/// What to take of a drawing.
#[derive(Clone, Copy, PartialEq)]
pub enum Only { All, Ink, Paint }
/// Strokes as a see-through picture, for the painting side of the app and for games.
pub fn picture(strokes: &[Stroke], sheet: Option<&super::tone::Sheet>, side: u32, only: Only) -> Option<(u32, u32, Vec<u8>)> {
    use tiny_skia as sk;
    let all: Vec<Vec2> = strokes.iter().filter(|s| !s.soft && s.paint.is_none_or(|p| p.0 != super::tone::RUB)).flat_map(|s| s.dots.iter().map(|d| d.p)).collect();
    if all.len() < 2 { return None; }
    let size = strokes.iter().filter(|s| s.paint.is_none()).map(|s| s.fat()).fold(1.0, f32::max);
    let mut all = all; if let Some(q) = sheet { for y in (0..super::tone::H).step_by(4) { for x in (0..super::tone::W).step_by(4) { if q.px[y * super::tone::W + x][3] > 8 { all.push(Vec2::new(x as f32, y as f32)); } } } }
    let (lo, hi) = super::geo::bounds(all); let (lo, hi) = (lo - Vec2::splat(size * 2.0), hi + Vec2::splat(size * 2.0));
    let k = side as f32 / (hi - lo).max_element();
    let (w, h) = (((hi - lo).x * k).ceil().max(1.0) as u32, ((hi - lo).y * k).ceil().max(1.0) as u32);
    let mut m = sk::Pixmap::new(w, h)?;
    let mut paint = sk::Paint { anti_alias: true, ..Default::default() }; paint.set_color_rgba8(INK.r(), INK.g(), INK.b(), 255);
    if let Some(q) = sheet.filter(|q| only != Only::Ink && !q.is_empty()) {
        let mut o = sk::Pixmap::new(super::tone::W as u32, super::tone::H as u32)?; for (a, b) in o.pixels_mut().iter_mut().zip(&q.px) { *a = sk::ColorU8::from_rgba(b[0], b[1], b[2], b[3]).premultiply(); }
        m.draw_pixmap(0, 0, o.as_ref(), &sk::PixmapPaint { quality: sk::FilterQuality::Bilinear, ..Default::default() }, sk::Transform::from_translate(-lo.x, -lo.y).post_scale(k, k), None);
    }
    for s in strokes.iter().filter(|s| only != Only::Paint && !s.soft && s.paint.is_none()) { for d in s.dots.windows(2) {
        let (a, b) = ((d[0].p - lo) * k, (d[1].p - lo) * k);
        let mut pb = sk::PathBuilder::new(); pb.move_to(a.x, a.y); pb.line_to(b.x + 0.01, b.y); let Some(path) = pb.finish() else { continue };
        m.stroke_path(&path, &paint, &sk::Stroke { width: s.fat() * k * (width(d[0].k, s.mouse) + width(d[1].k, s.mouse)) * 0.5, line_cap: sk::LineCap::Round, ..Default::default() }, sk::Transform::identity(), None);
    } }
    let px = m.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
    let _ = (pos2(0., 0.), vec2(0., 0.));
    Some((w, h, px))
}

/// Fills an outline of any shape.
pub fn fill(p: &Painter, v: &[Vec2], to: &dyn Fn(Vec2) -> Pos2, c: Color32) {
    let mut m = egui::Mesh::default(); for q in v { m.colored_vertex(to(*q), c); } for t in ears(v) { m.add_triangle(t[0] as u32, t[1] as u32, t[2] as u32); } p.add(egui::Shape::mesh(m));
    // The rim, for a smooth edge.
    let mut w = v.to_vec(); w.push(v[0]); line(p, &w, to, 1.0, c, 1.0);
}
/// Cuts an outline into triangles, one ear after the other.
pub fn ears(v: &[Vec2]) -> Vec<[usize; 3]> {
    let mut i: Vec<usize> = (0..v.len()).collect(); let area: f32 = (0..v.len()).map(|k| v[k].perp_dot(v[(k + 1) % v.len()])).sum(); if area < 0.0 { i.reverse(); } let mut o = vec![]; let mut idle = 0; let mut k = 0;
    while i.len() > 2 && idle <= i.len() {
        let n = i.len(); let (a, b, c) = (i[(k + n - 1) % n], i[k % n], i[(k + 1) % n]); let (p, q, r) = (v[a], v[b], v[c]); let turn = (q - p).perp_dot(r - q);
        let ear = turn > 0.0 && !i.iter().any(|j| ![a, b, c].contains(j) && v[*j] != p && v[*j] != q && v[*j] != r && { let z = v[*j]; (q - p).perp_dot(z - p) >= 0.0 && (r - q).perp_dot(z - q) >= 0.0 && (p - r).perp_dot(z - r) >= 0.0 });
        if ear || turn.abs() < 1e-6 { if ear { o.push([a, b, c]); } i.remove(k % n); idle = 0; if k > 0 { k -= 1; } } else { idle += 1; k += 1; } k %= i.len().max(1);
    }
    o
}
