//! Moving pictures about light. All of it is worked out: normals of real forms, rays that hit or miss.
use super::{geo::*, ink::*, place::{Block, Eye, blocks}, plan::Bag, say2, scenes::{Stage, go}, solid::*, tone::{Rgb, Spot, depth_of, greys, look_at, tint}};
use egui::Color32;
use glam::{Mat4, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

pub(super) type Look<'a> = &'a (dyn Fn(Option<&Spot>, Vec2) -> [f32; 4] + Sync);
/// A picture of a model with a rule for every point. `key`: what changes it.
pub(super) fn film(s: &mut Stage<'_>, at: [f32; 4], key: &[f32], m: &Model, v: &View, look: Look<'_>) {
    let stamp = key.iter().fold(at.iter().fold(7u64, |h, k| h.wrapping_mul(31).wrapping_add(*k as i64 as u64)), |h, k| h.wrapping_mul(1_000_003).wrapping_add((k * 400.0).round() as i64 as u64));
    (s.film)(at, stamp, &|w, h| shot(m, v, at, w, h, look));
}
/// The picture itself, `w` by `h` points for the part `at` of the page.
pub(super) fn shot(m: &Model, v: &View, at: [f32; 4], w: usize, h: usize, look: Look<'_>) -> Vec<u8> {
        let k = w as f32 * 2.0 / at[2]; let o = vec2(at[0], at[1]); let v = View { cam: v.cam, at: (v.at - o) * k, size: v.size * k }; let mut px = vec![0u8; w * h * 4];
        // Shared out among a few helpers, so that it moves smoothly.
        let n = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 6); let rows = h.div_ceil(n).max(1);
        std::thread::scope(|s| for (i, px) in px.chunks_mut(rows * w * 4).enumerate() { let v = &v; s.spawn(move || {
            let (top, h) = (i * rows, px.len() / (w * 4)); let spots = look_at(m, v, [0, top * 2, w * 2, h * 2]);
            for y in 0..h { for x in 0..w { let mut c = [0f32; 4]; for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { let (x, y) = (x * 2 + dx, y * 2 + dy); let q = look(spots[y * w * 2 + x].as_ref(), o + vec2(x as f32 + 0.5, (y + top * 2) as f32 + 0.5) / k); for i in 0..3 { c[i] += q[i] * q[3]; } c[3] += q[3]; } if c[3] > 0.0 { for i in 0..3 { px[(y * w + x) * 4 + i] = (c[i] / c[3]).clamp(0.0, 255.0) as u8; } px[(y * w + x) * 4 + 3] = (c[3] * 63.75) as u8; } } }
        }); });
        px
}
pub(super) const NONE: [f32; 4] = [0.0; 4];
pub(super) fn full(c: Rgb) -> [f32; 4] { [c[0] as f32, c[1] as f32, c[2] as f32, 1.0] }
pub(super) fn grey(k: f32) -> [f32; 4] { full(tint(&greys(5), 1.0 + (1.0 - k.clamp(0.0, 1.0)) * 4.0, true)) }
fn gold() -> Color32 { Color32::from_rgb(222, 154, 38) }
pub(super) fn lamp(s: &Stage<'_>, at: Vec2, r: f32, a: f32) { s.dot(at, r, see(gold(), a)); for i in 0..8 { let d = Vec2::from_angle(i as f32 * TAU / 8.0 + 0.2); s.line(&[at + d * (r + 6.0), at + d * (r + 14.0)], 3.4, see(gold(), a), 1.0); } }
/// The light on its way around the form, with an arrow towards it. Behind the form it is paler.
pub(super) fn sun(s: &Stage<'_>, v: &View, dir: Vec3, far: f32, gap: f32) {
    let q = v.cam.see(v.cam.eye() + dir); let d = vec2(q.x, -q.y); let d = if d.length() < 0.12 { vec2(-0.12, -0.02) } else { d }; let d = d.normalize() * (d.length() * far).max(gap + 74.0) / far; let p = v.at + d * far; lamp(s, p, 20.0 - q.z * 7.0, if q.z > 0.35 { 0.4 } else { 1.0 });
    if d.length() * far > gap + 90.0 { let z = d.normalize(); let (a, b) = (p - z * 44.0, v.at + z * (gap + 14.0)); if (a - b).dot(z) > 12.0 { arrow(s, a, b, gold()); } }
}
fn arrow(s: &Stage<'_>, a: Vec2, b: Vec2, c: Color32) { let z = (b - a).normalize_or_zero(); s.seg(a, b, 3.2, c); for k in [-1.0f32, 1.0] { s.seg(b, b - z * 13.0 + z.perp() * 8.0 * k, 3.2, c); } }
pub(super) fn around(a: f32, high: f32) -> Vec3 { vec3(a.sin() * high.cos(), high.sin(), a.cos() * high.cos()) }
pub(super) fn outlines(s: &Stage<'_>, m: &Model, v: &View, a: f32) { for q in m.parts(v).iter().filter(|q| q.need == Need::Must) { s.line(&q.line.points(), 2.2, see(INK, a), 1.0); } }
fn says(s: &Stage<'_>, y: f32, x: &str) { super::views::says(s, y, x) }
pub(super) fn view(yaw: f32, pitch: f32, at: Vec2, r: f32) -> View { let cam = Cam { yaw, pitch, ..Cam::default() }; View { cam, at, size: r * (cam.fov * 0.5).tan() * cam.dist } }
/// Where the light can't reach the ground.
pub(super) fn shaded(m: &Model, p: Vec3, sun: Vec3) -> bool { m.solids.iter().any(|q| q.hit(p + Vec3::Y * 0.003, sun).is_some_and(|t| t > 0.0)) }
pub(super) fn ground(v: &View, p: Vec2, low: f32) -> Option<Vec3> { let d = v.ray(p); let e = v.cam.eye(); (d.y < -1e-3).then(|| e + d * ((low - e.y) / d.y)) }
/// Fades out towards the rim of the picture.
pub(super) fn rim(p: Vec2, c: Vec2, h: Vec2) -> f32 { let d = ((p - c) / h).length(); 1.0 - ((d - 0.7) / 0.3).clamp(0.0, 1.0) }

/// What a thing is made of decides what light does on it. Answers from 0 (dark) to 1 (light).
pub fn stuff(kind: &str, s: &Spot, eye: Vec3, sun: Vec3) -> f32 {
    let to = (eye - s.p).normalize(); let n = s.n; let l = n.dot(sun); let mirror = n * 2.0 * n.dot(to) - to; let shine = |k: f32| mirror.dot(sun).max(0.0).powf(k); let step = |a: f32, b: f32, x: f32| { let u = ((x - a) / (b - a)).clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) };
    match kind {
        // A mirror of its surroundings: bright sky, dark line of the far ground, paler ground near by.
        "metal" => { let y = mirror.y; let sky = 0.62 + 0.3 * step(0.05, 0.9, y); let earth = 0.02 + 0.5 * step(0.02, 0.75, -y); (if y > 0.0 { sky + (earth - sky) * (1.0 - step(0.0, 0.05, y)) } else { earth }) + shine(60.0) * 1.2 }
        // Light goes in, scatters, comes out: no hard edge, no deep dark.
        "skin" => { let w = step(-0.55, 0.95, l); 0.3 + 0.52 * w + shine(14.0) * 0.16 }
        // Rough threads: flat light, no shine, a slightly paler rim.
        "cloth" => { let w = step(-0.12, 0.85, l); 0.12 + 0.55 * w + 0.14 * (1.0 - n.dot(to)).powi(3) }
        // One sees through it. The rim is dark, the light gathers on the far side.
        "glass" => { let f = 1.0 - n.dot(to).max(0.0); let through = (-n.dot(sun)).max(0.0) * n.dot(to).max(0.0); (0.66 + 0.5 * step(0.12, 0.6, through) - 0.75 * step(0.55, 0.95, f) + shine(120.0) * 1.4).clamp(0.05, 1.0) }
        "plastic" => 0.1 + 0.6 * step(-0.05, 0.95, l) + step(0.35, 0.6, shine(50.0)) * 0.6,
        // Chalk or clay.
        _ => 0.1 + 0.75 * step(-0.05, 0.95, l) + 0.1 * (-n.y - 0.3).max(0.0),
    }.clamp(0.0, 1.0)
}

/// One place in three layers of depth; how light each layer is makes the mood.
pub fn land() -> Vec<(Vec<Vec2>, usize)> {
    let hill = |y: f32, a: f32, f: f32, q: f32| -> Vec<Vec2> { let mut v: Vec<Vec2> = (0..=60).map(|i| { let x = i as f32 * 10.0; vec2(x, y + (x * f + q).sin() * a + (x * f * 2.3 + q * 1.7).sin() * a * 0.4) }).collect(); v.push(vec2(600.0, 560.0)); v.push(vec2(0.0, 560.0)); v };
    let p = |v: &[(f32, f32)]| v.iter().map(|q| vec2(q.0, q.1)).collect::<Vec<_>>();
    let mut o = vec![(p(&[(0., 0.), (600., 0.), (600., 560.), (0., 560.)]), 0), (hill(300.0, 34.0, 0.012, 0.6), 1)];
    // A tower on the middle hill.
    o.push((p(&[(392., 440.), (392., 214.), (378., 214.), (378., 176.), (394., 176.), (394., 190.), (412., 190.), (412., 176.), (430., 176.), (430., 190.), (448., 190.), (448., 176.), (464., 176.), (464., 214.), (450., 214.), (450., 440.)]), 2)); o.push((hill(378.0, 22.0, 0.010, 2.6), 2));
    // Close by: the ground, a dead tree, somebody on the way.
    o.push((hill(478.0, 16.0, 0.013, 4.4), 3)); o.push((p(&[(70., 500.), (84., 380.), (76., 300.), (40., 236.), (48., 230.), (84., 282.), (88., 196.), (97., 196.), (99., 290.), (142., 214.), (150., 220.), (112., 318.), (110., 392.), (122., 500.)]), 3));
    for q in super::place::pawn(vec2(262.0, 488.0), 108.0) { o.push((q, 3)); }
    o.push((p(&[(412., 246.), (412., 222.), (416., 216.), (424., 216.), (428., 222.), (428., 246.)]), 4)); o
}
/// Steps of grey for sky, far hill, middle, near, window.
pub const MOODS: [(&str, [f32; 5], &str, &str); 4] = [
    ("fog", [1.0, 0.8, 0.52, 0.14, 0.6], "Fog: the farther, the paler", "Sương: càng xa càng nhạt"),
    ("night", [0.12, 0.05, 0.0, 0.22, 1.0], "Night: all dark, one light window calls", "Đêm: tối hết, một ô cửa sáng gọi mắt tới"),
    ("evening", [0.86, 0.5, 0.16, 0.0, 0.86], "Light from behind: dark shapes, clear outlines", "Sáng từ phía sau: khối tối, đường viền rõ"),
    ("noon", [0.72, 0.62, 0.9, 0.5, 0.2], "Noon: light and dark side by side, all is near", "Giữa trưa: sáng tối xen nhau, chỗ nào cũng rõ"),
];

pub fn draw(name: &str, b: &Bag, s: &mut Stage<'_>) -> Option<f32> {
    let t = s.t;
    Some(match name {
        "contrast" => {
            let n = 60; for i in 0..n { let x = i as f32 * 20.0; let u = i as f32 / (n - 1) as f32; let c = grey(0.04 + 0.92 * u); let q = [vec2(x, 150.), vec2(x + 20.6, 150.), vec2(x + 20.6, 600.), vec2(x, 600.)].map(|q| (s.to)(q)); s.p.add(egui::Shape::convex_polygon(q.to_vec(), Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8), egui::Stroke::NONE)); }
            let c = grey(0.5); let c = Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8); let boxed = |x: f32, w: f32, h: f32| { s.p.rect_filled(egui::Rect::from_center_size((s.to)(vec2(x, 375.)), egui::vec2(w, h) * s.k), 0.0, c); };
            let (l, r) = (170., 1030.); let g = go(t, 1.2, 4.6); boxed(l, 130., 130.); let x = l + (r - l) * g + s.turn.x * 2.0; boxed(x.clamp(80., 1120.), 130., 130.); let j = go(t, 7.0, 8.4); if j > 0.0 { let w = (r - l) * j; boxed(l + w * 0.5, w, 44.); boxed(r, 130., 130.); }
            says(s, 690., if t < 4.8 { say2("Watch the square. Does it change?", "Nhìn ô vuông. Nó có đổi màu không?") } else if t < 7.0 { say2("One looks light, the other dark", "Ô này trông sáng, ô kia trông tối") } else { say2("It is one and the same grey. Only the ground around it differs", "Vẫn cùng một màu xám. Chỉ có nền xung quanh là khác") }); 10.5
        }
        "sunbox" | "sunball" => {
            let box_ = name == "sunbox"; let soft = b.on("soft"); let n = if soft { 5 } else { 3 }; let pal = greys(n); let a = -0.9 + t * 0.62 + s.turn.x * 0.012; let sun_ = around(a, 0.72); let v = view(0.62, 0.42, vec2(600., 420.), 210.);
            let m = if box_ { Model::one(Shape::Box(Vec3::splat(0.8))) } else { Model::one(Shape::Ball(0.98)) };
            film(s, [300., 120., 600., 600.], &[a, n as f32], &m, &v, &|q, _| q.map_or(NONE, |q| full(tint(&pal, depth_of(&m, q, sun_, n), soft))));
            outlines(s, &m, &v, 0.75); let q = v.cam.see(v.cam.eye() + sun_); sun(s, &v, sun_, 400., if box_ { 235. } else { 212. });
            let d = vec2(q.x, -q.y);
            if !box_ && !soft && d.length() > 0.45 { let z = d.normalize(); let c = v.at; s.dash(c - z * 330., c + z * 330., see(BLUE, 0.8)); s.dash(c - z.perp() * 250., c + z.perp() * 250., see(BLUE, 0.8)); }
            says(s, 752., if box_ { say2("The more squarely the light hits a side, the lighter it is", "Ánh sáng chiếu càng thẳng vào mặt nào thì mặt đó càng sáng") } else if soft { say2("The darkest band lies beside the edge of the light, not at the rim", "Dải tối nhất nằm sát ranh sáng tối, không phải ở rìa") } else { say2("The shadow always begins square to the direction of the light", "Ranh giới bóng luôn vuông góc với hướng sáng") }); 10.2
        }
        "facets" => {
            let k = ((t / 1.9) as usize).min(4); let n = [4, 6, 9, 16, 64][k]; let out: Vec<Vec2> = (0..n).map(|i| Vec2::from_angle((i as f32 + 0.35) / n as f32 * TAU) * 0.86).collect(); let m = Model::one(Shape::Prism(std::sync::Arc::new(out), 0.95)).turned(Mat4::from_rotation_x(-PI * 0.5)); let v = view(0.2, 0.42, vec2(600., 410.), 235.); let a = -0.85 + s.turn.x * 0.012 + (t * 0.5).sin() * 0.1; let l = around(a, 0.55); let pal = greys(5);
            film(s, [280., 90., 640., 620.], &[a, n as f32], &m, &v, &|q, _| q.map_or(NONE, |q| full(tint(&pal, depth_of(&m, q, l, 5), true)))); if n < 20 { outlines(s, &m, &v, 0.6); } sun(s, &v, l, 420., 250.);
            says(s, 755., [say2("Four sides, four clear tones", "Bốn mặt, bốn độ sáng rõ ràng"), say2("Six sides: the steps get smaller", "Sáu mặt: các bậc nhỏ dần"), say2("Nine", "Chín mặt"), say2("Sixteen", "Mười sáu mặt"), say2("So many that no step shows: that is a round form", "Nhiều tới mức không còn thấy bậc: đó là khối tròn")][k]); 11.0
        }
        "zones" => {
            let v = view(0.5, 0.36, vec2(600., 350.), 190.); let m = Model::one(Shape::Ball(1.0)); let a = -0.75 + s.turn.x * 0.012; let l = around(a, 0.75); let pal = greys(5);
            film(s, [120., 100., 960., 640.], &[a], &m, &v, &|q, p| if let Some(q) = q { full(tint(&pal, depth_of(&m, q, l, 5), true)) } else if let Some(g) = ground(&v, p, -1.0) { let d = shaded(&m, g, l); let c = grey(if d { 0.1 } else { 0.86 }); [c[0], c[1], c[2], rim(p, vec2(600., 440.), vec2(480., 300.)) * if d { 1.0 } else { 0.55 }] } else { NONE });
            sun(s, &v, l, 330., 200.); let r = v.cam.axes().0; let up = v.cam.axes().1; let f = -v.cam.axes().2; let on = |d: Vec3| v.on(d.normalize()); let side = -(l - f * l.dot(f)).normalize_or_zero(); let _ = (r, up);
            // Along the ball from the light to the far rim.
            let term = { let c = l.cross(f).normalize_or_zero(); let q = c.cross(l).normalize(); if q.dot(f) < 0.0 { -q } else { q } }; let foot = vec3(-l.x, 0.0, -l.z).normalize_or_zero();
            let w = [(on(l + f * 0.25), vec2(330., 300.), say2("light", "phần sáng"), 0.6), (on(l * 0.34 + term), vec2(905., 175.), say2("middle", "phần vừa"), 1.8), (on(term - l * 0.22), vec2(965., 290.), say2("darkest band", "dải tối nhất"), 3.0), (on(side + f * 0.28 - Vec3::Y * 0.25), vec2(985., 420.), say2("light thrown back", "sáng dội lại"), 4.2), (v.on(foot * 1.75 - Vec3::Y), vec2(930., 640.), say2("cast shadow", "bóng đổ"), 5.4)];
            for (p, q, x, at) in w { let g = go(t, at, at + 0.7); if g > 0.0 { let e = q + vec2(if q.x < 600. { 60. } else { -88. }, 0.0); s.line(&[e, p], 2.2, see(BLUE, 0.9), g); s.dot(p, 5.5 * g, BLUE); s.text(q, x, 19., see(INK, g)); } } 8.0
        }
        "borders" => {
            let l = around(-0.95 + s.turn.x * 0.012, 0.62); let pal = greys(5);
            for (i, x) in [300f32, 900.].into_iter().enumerate() {
                let v = view(0.55, 0.42, vec2(x, 300.), 165.); let m = if i == 0 { Model::one(Shape::Box(Vec3::splat(0.78))) } else { Model::one(Shape::Ball(1.0)) }; film(s, [x - 220., 80., 440., 440.], &[l.x, l.z, i as f32], &m, &v, &|q, _| q.map_or(NONE, |q| full(tint(&pal, depth_of(&m, q, l, 5), true))));
                // The border under a magnifying glass.
                let g = go(t, 1.0 + i as f32 * 2.0, 1.8 + i as f32 * 2.0); if g > 0.0 { let p = if i == 0 { v.on(vec3(0.78, 0.12, 0.78)) } else { let f = -v.cam.axes().2; let c = l.cross(f).normalize(); let q = c.cross(l).normalize(); v.on(if q.dot(f) < 0.0 { -q } else { q }) }; let c = vec2(x, 610.); let r = 92.0 * g; s.seg(p + vec2(0., 26.), vec2(x + (p.x - x) * 0.4, c.y - r), 1.6, see(BLUE, 0.8)); s.ell(&Ell::circle(p, 24.), 2.4, BLUE, 1.);
                    let z = r * 0.27 / 1.0; let vv = View { cam: v.cam, at: c + (v.at - p) * (92. / 24.), size: v.size * (92. / 24.) }; let _ = z; film(s, [x - 92., 518., 184., 184.], &[l.x, l.z, i as f32, 3.0, g], &m, &vv, &|q, p| if p.distance(c) < r { q.map_or(NONE, |q| full(tint(&pal, depth_of(&m, q, l, 5), true))) } else { NONE }); s.ell(&Ell::circle(c, r), 3., BLUE, 1.); }
            }
            says(s, 755., if t < 3.0 { say2("Where a form has a corner, the tone jumps: a hard edge", "Chỗ khối gãy góc, độ sáng nhảy bậc: mép cứng") } else { say2("Where a form turns slowly, the tone glides: a soft edge", "Chỗ khối cong từ từ, độ sáng trôi dần: mép mềm") }); 7.0
        }
        "cast" => {
            let lit = b.on("lamp"); let e = Eye::new(560., vec2(600., 235.), 0.); let up = 1.75; let bl = Block::new(vec3(-0.1, -up, 3.45), vec3(0.45, 0.5, 0.45), 0.72); let h = 1.0; let (sh, pu) = bl.solid(&e); let m = Model { solids: vec![Solid { shape: sh, put: pu, tone: CLAY }], marks: vec![] };
            let a = t * 0.55 + s.turn.x * 0.01; let high = 0.62 + 0.3 * (t * 0.8).cos() - s.turn.y * 0.004; let dir = vec3(-(0.75 + a.sin() * 0.1), high.clamp(0.3, 1.3) * 1.15, -0.12 - 0.35 * (a * 0.7).sin()).normalize(); let at = bl.at + vec3(-1.15 + 0.3 * (t * 0.6).sin() + s.turn.x * 0.01, h + 0.98 + 0.2 * (t * 0.9).cos() - s.turn.y * 0.006, 0.2 + 0.4 * (t * 0.45).sin());
            let low = e.w(vec3(0., -up, 0.)).y; let lw = e.w(at); let dw = vec3(dir.x, dir.y, -dir.z); let pal = greys(3);
            film(s, [0., 235., 1200., 500.], &[dir.x, dir.y, dir.z, at.x, at.y, at.z, lit as u8 as f32], &m, &e.view, &|q, p| if let Some(q) = q { let l = if lit { (lw - q.p).normalize() } else { dw }; full(tint(&pal, depth_of(&m, q, l, 3), false)) } else if let Some(g) = ground(&e.view, p, low) { let (l, far) = if lit { ((lw - g).normalize(), (lw - g).length()) } else { (dw, 99.) }; let _ = far; let c = pal[2]; [c[0] as f32, c[1] as f32, c[2] as f32, if shaded(&m, g, l) { 1.0 } else { 0.0 }] } else { NONE });
            for f in blocks(&e, &[bl], 1.0) { super::ink::line(s.p, &{ let mut p = f.p.clone(); p.push(p[0]); p }, s.to, 2.2 * s.k, INK, 1.0); }
            s.dash(vec2(0., e.level()), vec2(1200., e.level()), see(BLUE, 0.5));
            for (x, z) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] { let c = bl.corner(x, 1., z); let q = if lit { at + (c - at) * ((at.y - bl.at.y) / (at.y - c.y)) } else { c - dir * (h / dir.y) }; let from = if lit { at } else { c + dir * 0.55 }; s.dash(e.on(from), e.on(q), see(gold(), 0.95)); s.dot(e.on(q), 5., gold()); s.dash(e.on(bl.corner(x, 0., z)), e.on(q), see(BLUE, 0.6)); }
            if lit { let q = e.on(at); let f = e.on(vec3(at.x, -up, at.z)); s.seg(f, q, 2.4, see(INK, 0.5)); s.dot(f, 4., INK); lamp(s, q, 13., 1.); } else { let c = bl.at + Vec3::Y * h; let (p, q) = (e.on(c), e.on(c + dir * 0.55)); lamp(s, p + (q - p).normalize() * 330., 20., 1.); }
            says(s, 755., if lit { say2("A lamp is close: its rays spread, so the shadow grows wider", "Đèn ở gần: tia sáng xòe ra nên bóng càng xa càng rộng") } else { say2("High sun, short shadow. Low sun, long shadow. The rays stay side by side", "Nắng cao thì bóng ngắn, nắng thấp thì bóng dài. Các tia luôn song song") }); 11.4
        }
        "touching" | "bounce" => {
            let bounce = name == "bounce"; let v = view(0.4, 0.34, vec2(600., 395.), 165.); let y = if bounce { 0.0 } else { (0.5 - 0.5 * (t * 0.9).cos()) * 0.75 }; let m = Model::one(Shape::Ball(1.0)).turned(Mat4::from_translation(Vec3::Y * y)); let l = around(-0.8 + s.turn.x * 0.012, 0.8); let light = if bounce { 0.5 - 0.5 * (t * 0.75).cos() } else { 0.75 }; let pal = greys(5); let eye = v.cam.eye(); let _ = eye;
            film(s, [120., 0., 960., 720.], &[y, l.x, l.z, light], &m, &v, &|q, p| if let Some(q) = q { let k = q.n.dot(l); if bounce { let back = (-q.n.y - 0.05).max(0.0) * light * 0.5; grey((0.08 + 0.8 * ((k + 0.05) / 0.95).clamp(0.0, 1.0)).max(0.06 + back)) } else { let occ = ((q.p.y + 1.0) / 0.35).clamp(0.0, 1.0); let mut f = depth_of(&m, q, l, 5); if k < 0.0 { f += (1.0 - occ) * 0.8; } full(tint(&pal, f, true)) } } else if let Some(g) = ground(&v, p, -1.0) {
                let d = shaded(&m, g, l); let r = vec2(g.x, g.z).length(); let gap = ((1.0 + r * r).sqrt() - 1.0) + y; let near = 1.0 - (gap / 0.22).clamp(0.0, 1.0); let base = if bounce { 0.12 + light * 0.85 } else { 0.86 }; let c = grey(if d { if bounce { base * 0.3 } else { 0.24 - near * 0.22 } } else { base }); [c[0], c[1], c[2], rim(p, vec2(600., 450.), vec2(480., 300.))] } else { NONE });
            sun(s, &v, l, 330., 180. + y * 170.);
            says(s, 755., if bounce { if light > 0.5 { say2("A light floor throws light back into the shadow side", "Sàn sáng dội ánh sáng ngược lên phía tối") } else { say2("A dark floor gives nothing back", "Sàn tối thì không dội gì lên") } } else if y > 0.25 { say2("Shadow apart from the ball: it floats", "Bóng tách khỏi quả bóng: nó đang bay") } else { say2("They touch, darkest right there: it lies on the ground", "Chạm nhau, chỗ chạm tối nhất: nó nằm trên đất") }); if bounce { 11.0 } else { 9.0 }
        }
        "shine" => {
            let v = view(0.2, 0.3, vec2(600., 390.), 205.); let m = Model::one(Shape::Ball(1.0)); let a = -0.7 + 0.45 * (t * 0.7).sin() + s.turn.x * 0.012; let l = around(a, 0.7); let eye = v.cam.eye(); let u = go(t, 4.5, 8.5);
            film(s, [370., 160., 460., 460.], &[a, u], &m, &v, &|q, _| q.map_or(NONE, |q| { let to = (eye - q.p).normalize(); let r = q.n * 2.0 * q.n.dot(to) - to; let p = 6.0 + 200.0 * u * u; grey(0.1 + 0.5 * ((q.n.dot(l) + 0.05) / 1.0).clamp(0.0, 1.0) + r.dot(l).max(0.0).powf(p) * (0.18 + 0.75 * u)) }));
            let h = (l + eye.normalize()).normalize(); let (f, sp) = (v.on(l * 1.0), v.on(h)); if l.dot(-v.cam.axes().2) > 0.1 { s.ell(&Ell::circle(f, 9.), 2., see(BLUE, 0.9), 1.); let q = vec2(255., 520.); s.line(&[f, q - vec2(-20., 18.)], 1.8, see(BLUE, 0.8), 1.); s.text(q, say2("faces the light", "hướng thẳng về nguồn sáng"), 18., BLUE); } s.ell(&Ell::circle(sp, 14.), 2.2, RED, 1.); let q = vec2(935., 300.); s.line(&[sp + vec2(14., 0.), q - vec2(60., 0.)], 1.8, see(RED, 0.8), 1.); s.text(q, say2("highlight", "đốm sáng"), 18., RED); sun(s, &v, l, 370., 215.);
            says(s, 755., if u < 0.3 { say2("The highlight lies halfway between the light and your eye", "Đốm sáng nằm giữa hướng sáng và hướng mắt bạn") } else { say2("The smoother the surface, the smaller and sharper the highlight", "Bề mặt càng nhẵn, đốm sáng càng nhỏ và sắc") }); 10.5
        }
        "stuffs" => {
            let a = -0.7 + 0.5 * (t * 0.5).sin() + s.turn.x * 0.012; let l = around(a, 0.75); let m = Model::one(Shape::Ball(1.0));
            for (i, (k, x, y)) in [("clay", 220., 220.), ("cloth", 600., 220.), ("skin", 980., 220.), ("plastic", 220., 560.), ("metal", 600., 560.), ("glass", 980., 560.)].into_iter().enumerate() {
                let g = go(t, 0.2 + i as f32 * 0.7, 0.8 + i as f32 * 0.7); if g <= 0.0 { continue; } let v = view(0.2, 0.25, vec2(x, y), 118.); let eye = v.cam.eye(); film(s, [x - 130., y - 130., 260., 260.], &[a, i as f32, g], &m, &v, &|q, _| q.map_or(NONE, |q| { let mut c = grey(stuff(k, q, eye, l)); c[3] = g; c }));
                s.text(vec2(x, y + 148.), [say2("clay", "đất nung"), say2("cloth", "vải"), say2("skin", "da"), say2("plastic", "nhựa bóng"), say2("metal", "kim loại"), say2("glass", "thủy tinh")][i], 18., see(INK, g));
            } 9.5
        }
        "squint" => {
            let v = view(0.55, 0.3, vec2(600., 380.), 235.); let m = super::drills::model(b.text("shape", "mushroom"), &mut Rng::new(4)); let l = around(-0.7 + s.turn.x * 0.012, 0.7); let k = if t < 2.6 { 0 } else if t < 5.4 { 1 } else { 2 }; let n = [5, 3, 2][k]; let pal = greys(n);
            film(s, [240., 60., 720., 650.], &[l.x, l.z, n as f32], &m, &v, &|q, _| q.map_or(NONE, |q| full(tint(&pal, depth_of(&m, q, l, n), n == 5)))); if k < 2 { outlines(s, &m, &v, 0.5); }
            says(s, 755., [say2("Many tones", "Nhiều độ xám"), say2("Three: still clear", "Ba độ: vẫn rõ"), say2("Two, and not one line: the eye still knows what it is", "Hai độ, không một nét viền: mắt vẫn nhận ra ngay")][k]); 8.4
        }
        "moods" => {
            let at = (t / 2.9).min(3.0); let i = (at as usize).min(2); let u = go(at - i as f32, 0.62, 1.0); let (a, z) = (MOODS[i], MOODS[i + 1]); let zoom = |q: Vec2| vec2(195.0 + q.x * 1.35, 10.0 + q.y * 1.25);
            for (p, l) in land() { let c = grey(a.1[l] + (z.1[l] - a.1[l]) * u); super::ink::fill(s.p, &p.iter().map(|q| zoom(*q)).collect::<Vec<_>>(), s.to, Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8)); }
            let w = if u > 0.5 { z } else { a }; says(s, 757., say2(w.2, w.3)); 11.4
        }
        _ => return None,
    })
}
