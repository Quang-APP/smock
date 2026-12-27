//! Moving pictures for the lessons on perspective. The same eye that makes the pages looks at them.
use super::{geo::*, ink::*, place::*, plan::Bag, room::flats, say2, scenes::{Stage, go}};
use egui::Color32;
use glam::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

fn show(s: &Stage<'_>, f: &[Flat]) { flats(s.p, f, s.to, s.k); }
fn poly(e: &Eye, p: &[Vec3], tone: f32, edge: f32) -> Flat { Flat { p: e.face(p), tone, edge } }
fn floor(e: &Eye, up: f32, tone: f32) -> Flat { poly(e, &[vec3(-9000., -up, 0.2), vec3(9000., -up, 0.2), vec3(9000., -up, 9000.), vec3(-9000., -up, 9000.)], tone, 0.0) }
/// The horizon with its name.
fn level(s: &Stage<'_>, y: f32, a: f32) { s.dash(vec2(0., y), vec2(1200., y), see(BLUE, a)); s.text(vec2(1120., y - 18.), say2("eye level", "tầm mắt"), 17., see(BLUE, a)); }
/// What it is about, readable on whatever lies below.
pub fn says(s: &Stage<'_>, y: f32, x: &str) {
    if x.is_empty() { return; }
    let g = s.p.layout_no_wrap(x.into(), crate::ui::theme::bold(20. * s.k.max(0.7)), INK); let c = (s.to)(vec2(600., y)); let r = egui::Rect::from_center_size(c, g.size() + egui::vec2(28., 14.) * s.k.max(0.7));
    s.p.rect_filled(r, r.height() * 0.5, see(PAPER, 0.92)); s.p.galley(c - g.size() * 0.5, g, INK);
}
fn point(s: &Stage<'_>, v: Vec2, a: f32) { if a > 0.0 && v.x > -40.0 && v.x < 1240.0 { s.dot(v, 11., see(PAPER, a)); s.dot(v, 9., see(BLUE, a)); s.dot(v, 4., see(PAPER, a)); } }
fn seg(e: &Eye, a: Vec3, b: Vec3) -> Option<(Vec2, Vec2)> { let n = 0.15; let (x, y) = (e.deep(a) - n, e.deep(b) - n); if x < 0. && y < 0. { return None; } let (a, b) = if x < 0. { (a.lerp(b, x / (x - y)), b) } else if y < 0. { (a, a.lerp(b, x / (x - y))) } else { (a, b) }; cut_line(e.on(a), e.on(b), vec2(-40., -40.), vec2(1240., 840.)) }

pub fn draw(name: &str, b: &Bag, s: &mut Stage<'_>) -> Option<f32> {
    let t = s.t;
    Some(match name {
        "eyelevel" => {
            // The eye goes up and down; the horizon goes with it.
            let up = (1.75 - 1.15 * (t * 0.55).cos() - s.turn.y * 0.012).clamp(0.45, 3.6); let y = 330.0;
            let e = Eye::new(560., vec2(700., y), 0.);
            show(s, &[floor(&e, up, 0.08)]);
            let v = |x: f32, z: f32, w: f32, h: f32, d: f32| Block::new(vec3(x, -up, z), vec3(w, h * 0.5, d), 0.);
            show(s, &blocks(&e, &[v(-1.75, 4.6, 0.5, 2.15, 0.4), v(-0.35, 3.6, 0.42, 0.75, 0.42), v(1.55, 4.2, 0.55, 1.35, 0.45), v(0.5, 6.6, 0.45, 2.9, 0.45)], 1.0));
            level(s, y, 0.95);
            // From the side: how high the eyes are.
            let m = 118.0; let ground = y + up * m; let h = up.min(1.6) / 0.94; let step = (up - 1.6).max(0.);
            s.p.rect_filled(egui::Rect::from_min_max((s.to)(vec2(0., 0.)), (s.to)(vec2(236., 800.))), 0.0, see(PAPER, 0.93)); s.seg(vec2(236., 0.), vec2(236., 800.), 1.5, GREY); s.dash(vec2(110., y), vec2(236., y), BLUE);
            if ground < 800. { s.seg(vec2(20., ground), vec2(216., ground), 4., INK); }
            if step > 0.02 { let g = ground.min(810.); let n = (step / 0.5).ceil() as i32; for i in 0..n { let (a, z) = (i as f32 * 0.5, ((i + 1) as f32 * 0.5).min(step)); let w = 44. ; let q = [vec2(110. - w, g - a * m), vec2(110. + w, g - a * m), vec2(110. + w, g - z * m), vec2(110. - w, g - z * m)]; show(s, &[Flat { p: q.to_vec(), tone: 0.16, edge: 0.8 }]); } }
            show(s, &pawn(vec2(110., ground - step * m), h * m).into_iter().map(|p| Flat { p, tone: 0.42, edge: 1.0 }).collect::<Vec<_>>()); s.dot(vec2(118., y), 4., PAPER); s.dot(vec2(119.5, y), 2.4, INK);
            let x = if up > 2.5 { say2("High up: you see the tops, and much ground", "Nhìn từ cao: thấy mặt trên, thấy nhiều mặt đất") } else if up < 0.95 { say2("Low down: things tower above you", "Nhìn từ thấp: mọi thứ cao vượt lên") } else { say2("Standing: some tops hide, some show", "Đứng thường: cái thấy mặt trên, cái không") };
            says(s, 760., x); 11.6
        }
        "vanish" => {
            let x = (t * 0.5).sin() * 0.9 * go(t, 5., 7.) + s.turn.x * 0.004; let up = 1.6; let e = Eye::new(620., vec2(600., 290.), 0.);
            let q = |a: f32, y: f32, z: f32| vec3(a - x, y - up, z);
            show(s, &[floor(&e, up, 0.08)]);
            for i in (0..26).rev() { let z = 1.2 + i as f32 * 0.8; show(s, &[poly(&e, &[q(-1.15, 0., z), q(1.15, 0., z), q(1.15, 0., z + 0.24), q(-1.15, 0., z + 0.24)], 0.28, 0.)]); }
            for a in [-0.75, 0.75] { show(s, &[poly(&e, &[q(a - 0.05, 0., 0.8), q(a + 0.05, 0., 0.8), q(a + 0.05, 0., 60.), q(a - 0.05, 0., 60.)], 0.9, 0.)]); }
            for i in (0..8).rev() { let z = 3.0 + i as f32 * 2.4; if let Some((a, b)) = seg(&e, q(2.3, 0., z), q(2.3, 3.4, z)) { s.seg(a, b, (16. / z).max(1.4), INK); } if let Some((a, b)) = seg(&e, q(1.85, 3.1, z), q(2.75, 3.1, z)) { s.seg(a, b, (12. / z).max(1.2), INK); } }
            for a in [1.95, 2.65] { if let Some((p, z)) = seg(&e, q(a, 3.12, 3.), q(a, 3.12, 60.)) { s.seg(p, z, 1.6, INK); } }
            let g = go(t, 1.6, 3.6); let v = e.vp(Vec3::Z);
            for (a, y) in [(-0.75, 0.), (0.75, 0.), (1.95, 3.12), (2.65, 3.12), (2.3, 0.)] { if let Some((p, z)) = seg(&e, q(a, y, 1.3), q(a, y, 300.)) { let z = p.lerp(z, g); if g > 0. { s.line(&[p, z], 3., see(BLUE, 0.85), 1.); } } }
            level(s, v.y, go(t, 3.4, 4.)); point(s, v, go(t, 3.2, 3.8));
            says(s, 745., if t < 5. { say2("They all run the same way, so they meet in one point", "Chúng chạy cùng hướng, nên gặp nhau ở một điểm") } else { say2("Step aside: the point goes with your eyes", "Bước sang bên: điểm đó đi theo mắt bạn") }); 13.
        }
        "turnbox" => {
            let a = 0.785 + (t * 0.5 - 0.6).sin() * 0.3 + s.turn.x * 0.006; let e = Eye::new(b.num("f", 350.), vec2(600., 300.), 0.); let up = 1.25;
            let k = Block::new(vec3(0., -up, 3.3), vec3(0.78, 0.42, 0.78), a); show(s, &[floor(&e, up, 0.06)]);
            level(s, 300., 0.9); let g = go(t, 0.8, 2.2);
            let green = Color32::from_rgb(62, 150, 98);
            for (d, c, pts) in [(way(a), RED, [(1., 0.), (1., 1.), (-1., 1.), (-1., 0.)]), (way(a - PI * 0.5), green, [(1., 0.), (1., 1.), (-1., 1.), (-1., 0.)])] { let v = e.vp(d); for (i, (x, y)) in pts.into_iter().enumerate() { let q = if c == RED { k.corner(x, y, -1.) } else { k.corner(1., y, x) }; let _ = i; let p = e.on(q); s.line(&[p, p.lerp(v, g)], 1.8, see(c, 0.7), 1.); } if v.x > -30. && v.x < 1230. { s.dot(v, 9. * g, c); } }
            show(s, &blocks(&e, &[k], 1.));
            says(s, 750., say2("Turn the box: both points slide along the eye level", "Xoay hộp: hai điểm trượt dọc theo tầm mắt")); 13.
        }
        "tooclose" => {
            // Going back while looking through a longer lens: the box keeps its size, the points move apart.
            let u = 0.5 - 0.5 * (t * 0.55 - s.turn.x * 0.01).cos(); let d = 1.75 + 7.0 * u * u; let e = Eye::new(265. * d, vec2(600., 330.), 0.); let a = 0.7;
            let k = Block::new(vec3(0., -0.95, d), vec3(0.62, 0.62, 0.62), a); show(s, &[floor(&e, 0.95, 0.06)]); show(s, &blocks(&e, &[k], 1.)); level(s, 330., 0.8);
            for d in [way(a), way(a - PI * 0.5)] { let v = e.vp(d); point(s, v, 1.); for y in [0., 1.] { let p = e.on(k.corner(if d.x > 0. { 1. } else { 1. }, y, -1.)); if let Some((p, q)) = cut_line(p, v, vec2(0., 0.), vec2(1200., 800.)) { s.line(&[p, q], 1.8, see(BLUE, 0.6), 1.); } } }
            says(s, 750., if u < 0.25 { say2("Points close together: the box looks torn", "Hai điểm sát nhau: hộp nhìn bị xé méo") } else if u > 0.6 { say2("Points far apart: calm and believable", "Hai điểm xa nhau: êm mắt và đáng tin") } else { "" }); 11.4
        }
        "spacing" => {
            // Seen from the front everyone can check it; turned away it still holds.
            let a = 1.15 * go(t, 4.2, 6.6) + s.turn.x * 0.005; let e = Eye::new(620., vec2(600., 330.), 0.); let n = 5; let g = 0.82; let h = 1.25;
            let q = |i: f32, y: f32| { let x = (i - 2.0) * g; vec3(x * a.cos() + 0.35 * a.sin(), y * h - 0.75, 3.6 + x * a.sin() + 0.55 * a.sin()) };
            for y in [0., 1.] { if let Some((p, z)) = seg(&e, q(0., y), q(n as f32 - 1., y)) { s.seg(p, z, 5., INK); } }
            for i in 0..n { let i = i as f32; let u = if i < 2. { 1. } else { go(t, 1.4 + (i - 2.) * 0.8, 1.8 + (i - 2.) * 0.8) }; if u > 0. && let Some((p, z)) = seg(&e, q(i, 0.), q(i, u)) { s.seg(p, z, 6., INK); } }
            let m = go(t, 0.3, 0.8); if m > 0. && let Some((p, z)) = seg(&e, q(0., 0.5), q((n as f32 - 1.) * m, 0.5)) { s.dash(p, z, BLUE); }
            for i in 0..n - 2 { let i = i as f32; let u = go(t, 0.9 + i * 0.8, 1.5 + i * 0.8); if u > 0. && let Some((p, z)) = seg(&e, q(i, 1.), q(i + 2. * u, 1. - u)) { s.seg(p, z, 2.6, RED); s.dot(e.on(q(i + 1., 0.5)), 6. * go(u, 0.4, 0.6), RED); } }
            says(s, 740., if t < 4.2 { say2("From the top, through the middle of the next post, to the ground: there stands another", "Từ đỉnh, qua giữa cọc kế, xuống đất: cọc tiếp theo ở đó") } else { say2("Turn it away from you, and it's still true", "Xoay ra xa, cách này vẫn đúng") }); 9.4
        }
        "middle" => {
            let a = 1.05 * go(t, 3.4, 5.6) + (t * 0.6).sin() * 0.12 * go(t, 5.6, 7.) + s.turn.x * 0.005; let e = Eye::new(620., vec2(600., 360.), 0.);
            let q = |x: f32, y: f32| vec3(x * 1.15 * a.cos(), y * 0.95, 3.4 + x * 1.15 * a.sin()); let c = [q(-1., -1.), q(1., -1.), q(1., 1.), q(-1., 1.)]; show(s, &[poly(&e, &c, 0.1, 1.)]);
            let g = go(t, 0.6, 1.4); let p = |x, y| e.on(q(x, y)); s.line(&[p(-1., -1.), p(1., 1.)], 3., BLUE, g); s.line(&[p(-1., 1.), p(1., -1.)], 3., BLUE, g); let g = go(t, 1.6, 2.4); s.line(&[p(0., -1.), p(0., 1.)], 5., RED, g); s.dot(p(0., 0.), 8. * g, RED);
            // What a ruler would say.
            let k = go(t, 5.8, 6.4); if k > 0. { let m = p(-1., -1.).lerp(p(1., -1.), 0.5); s.seg(m + vec2(0., 14.), m + vec2(0., 44.), 3., see(GREY, k)); s.text(m + vec2(0., 64.), say2("middle by ruler", "giữa đo bằng thước"), 17., see(INK, 0.6 * k)); }
            says(s, 750., say2("Where the diagonals cross is the middle, seen from anywhere", "Chỗ hai đường chéo cắt nhau là điểm giữa, nhìn từ đâu cũng vậy")); 9.4
        }
        "people" => {
            let low = go(t, 6., 7.6); let up = 1.55 - 0.65 * low; let e = Eye::new(700., vec2(600., 320.), 0.); show(s, &[floor(&e, up, 0.08)]);
            let mut v: Vec<(f32, f32)> = vec![(-1.5, 3.4 + (t * 0.7).sin() * 0.3), (1.35, 3.2 + 5.2 * (0.5 - 0.5 * (t * 0.7).cos())), (-0.4, 9. - 4.0 * (0.5 - 0.5 * (t * 0.6 + 0.6).cos())), (2.9, 11.), (-3.6, 13.), (0.9, 18.)]; v.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (x, z) in v { let f = e.on(vec3(x, -up, z)); let h = f.y - e.on(vec3(x, 1.65 - up, z)).y; show(s, &pawn(f, h).into_iter().map(|p| Flat { p, tone: (0.6 - z * 0.025).max(0.2), edge: 1. }).collect::<Vec<_>>()); let y = e.level(); s.seg(vec2(f.x - h * 0.17, y), vec2(f.x + h * 0.17, y), 4., RED); }
            level(s, e.level(), 0.95); says(s, 750., if t < 6. { say2("As tall as you: the horizon cuts everyone at the eyes", "Cao bằng bạn: đường chân trời cắt ai cũng ngang mắt") } else { say2("Sit down: now it cuts everyone at the hips", "Ngồi xuống: giờ nó cắt ai cũng ngang hông") }); 13.
        }
        "wheel" => {
            let a = 0.15 + 1.25 * (0.5 - 0.5 * (t * 0.6 + s.turn.x * 0.01).cos()); let e = Eye::new(620., vec2(600., 380.), 0.); let q = |x: f32, y: f32| vec3((x + 1.) * a.cos() * 1.05 - 0.75, y * 1.05, 3.4 + (x + 1.) * a.sin() * 1.05); let p = |x: f32, y: f32| e.on(q(x, y));
            show(s, &[poly(&e, &[q(-1., -1.), q(1., -1.), q(1., 1.), q(-1., 1.)], 0.1, 1.)]); s.seg(p(-1., -1.3), p(-1., 1.3), 7., INK);
            for (a, z) in [((-1., -1.), (1., 1.)), ((-1., 1.), (1., -1.)), ((-1., 0.), (1., 0.)), ((0., -1.), (0., 1.))] { s.seg(p(a.0, a.1), p(z.0, z.1), 1.6, GREY); }
            let ring: Vec<Vec2> = (0..=90).map(|i| { let a = i as f32 / 90. * TAU; p(a.cos(), a.sin()) }).collect(); s.line(&ring, 6., BLUE, 1.);
            for (x, y) in [(0., 1.), (0., -1.), (1., 0.), (-1., 0.)] { s.dot(p(x, y), 7., RED); }
            // Its axle, and the short width that lies on it.
            if let Some(l) = Ell::fit(&ring[..90]) && t > 3. { let g = go(t, 3., 3.8); let d = vec3(-a.sin(), 0., a.cos()); let (o, z) = (e.on(q(0., 0.) - d * 0.9 * g), e.on(q(0., 0.) + d * 0.5 * g)); s.seg(o, z, 3., see(RED, g)); let w = l.short_way() * l.b * g; s.seg(l.c - w, l.c + w, 5., see(RED, 0.5)); }
            says(s, 750., say2("A round window in a door: always an ellipse, always touching the four middles", "Cửa sổ tròn trên cánh cửa: luôn là elip, luôn chạm bốn điểm giữa")); 11.
        }
        "tilt" => {
            let look = if t < 7. { 0.62 * go(t, 1.2, 4.) } else { 0.62 - 1.2 * go(t, 7., 10.) } + s.turn.y * 0.004; let dn = go(t, 7., 9.);
            let e = Eye::new(600., vec2(600., 420.), look); let up = 1.6 + 6.0 * dn; let v = |x: f32, z: f32, w: f32, h: f32| Block::new(vec3(x, -up, z), vec3(w, h * 0.5, w), 0.6);
            show(s, &[floor(&e, up, 0.06)]); show(s, &blocks(&e, &[v(-2.6, 7.4, 0.95, 5.4), v(0.5, 6.4, 0.9, 6.6), v(3.4, 8., 1.0, 4.6)], 1.));
            let l = e.level(); if l > 0. && l < 800. { level(s, l, 0.8); }
            for (x, z, w, h) in [(-2.6f32, 7.4f32, 0.95f32, 5.4f32), (0.5, 6.4, 0.9, 6.6), (3.4, 8., 1.0, 4.6)] { let k = v(x, z, w, h); let c = k.corner(1., 0., -1.); let c = if k.corner(-1., 0., -1.).length() < c.length() { k.corner(-1., 0., -1.) } else { c }; if let Some((a, b)) = seg(&e, c - Vec3::Y * 3. * dn, c + Vec3::Y * 14. * (1. - dn) + Vec3::Y * h * dn) { s.seg(a, b, 2.2, see(BLUE, 0.7)); } }
            says(s, 760., if t < 1.2 { say2("Looking straight ahead: uprights stay upright", "Nhìn thẳng: cạnh đứng vẫn đứng") } else if t < 7. { say2("Look up: they lean together above you", "Ngước lên: chúng chụm lại ở trên cao") } else { say2("Look down: they come together below", "Nhìn xuống: chúng chụm lại ở dưới") }); 11.
        }
        "flatten" => {
            // Farther and farther away through a longer and longer lens.
            let u = go(t, 1.6, 6.4); let d = 4.9 + 90. * u * u * u; let look = -0.6155f32; let e = Eye::new(150. * d, vec2(600., 380.), look); let dir = vec3(0., look.sin(), look.cos()); let c = dir * d; let a = PI * 0.25;
            let put = |x: f32, y: f32, z: f32, w: f32, h: f32, l: f32| { let (ex, ez) = (vec3(a.cos(), 0., -a.sin()), way(a)); Block::new(c + ex * x + ez * z + Vec3::Y * (y - 0.4), vec3(w, h * 0.5, l), a) };
            for i in 0..4 { for j in 0..4 { let b = put(-1.5 + i as f32, 0., -1.5 + j as f32, 0.5, 0.0001, 0.5); show(s, &[poly(&e, &[b.corner(-1., 1., -1.), b.corner(1., 1., -1.), b.corner(1., 1., 1.), b.corner(-1., 1., 1.)], if (i + j) % 2 == 0 { 0.05 } else { 0.13 }, 0.35)]); } }
            for k in [put(1.5, 0., 1.5, 0.42, 1.5, 0.42), put(-1.5, 0., 1.5, 0.42, 0.9, 0.42), put(0.5, 0., 0.5, 0.42, 0.45, 0.42), put(1.5, 0., -1.5, 0.42, 0.7, 0.42), put(-1.0, 0., -1.5, 0.92, 0.5, 0.42)] { show(s, &k.faces(&e, 1.)); }
            says(s, 750., if t < 1.8 { say2("Close by: far things shrink", "Ở gần: vật ở xa nhỏ lại") } else if t < 6. { say2("Go farther and farther away…", "Lùi ra xa, xa mãi…") } else { say2("Lines of one direction now run side by side: the look of many games", "Các đường cùng hướng giờ chạy song song: kiểu nhìn của nhiều game") }); 9.4
        }
        "layers" => {
            let x = (t * 0.55).sin() * 0.9 + s.turn.x * 0.004; let e = Eye::new(620., vec2(600., 400.), 0.); let up = 1.6; let tint = |z: f32| 0.06 + 0.72 * (-z * 0.16).exp();
            let f = |v: Vec<Vec3>, z: f32| Flat { p: e.face(&v), tone: tint(z), edge: 0. };
            show(s, &[floor(&e, up, 0.06)]);
            // Hills, far to near. Each layer hides part of the one behind.
            for (z, h, w, o) in [(26.0f32, 6.4f32, 9.0f32, 4.0f32), (17., 3.6, 6.0, -3.0)] { let mut v: Vec<Vec3> = (0..=24).map(|i| { let u = i as f32 / 12. - 1.; vec3(o + u * w - x, -up + h * (u * PI * 0.5).cos().powf(1.4) , z) }).collect(); v.push(vec3(o + w - x, -up, z)); show(s, &[f(v, z)]); }
            for (a, z, h) in [(-2.6f32, 11.0f32, 3.0f32), (3.1, 9.5, 3.4), (4.6, 10.4, 2.7), (-4.2, 10., 2.6)] { let q = |dx: f32, y: f32| vec3(a + dx - x, y - up, z); for (y, w) in [(0.7, 0.85), (1.3, 0.66), (1.9, 0.45)] { show(s, &[f(vec![q(-w, y), q(w, y), q(0., (y + 1.1).min(h))], z)]); } show(s, &[f(vec![q(-0.09, 0.), q(0.09, 0.), q(0.09, 0.75), q(-0.09, 0.75)], z)]); }
            let k = Block::new(vec3(0.7 - x, -up, 6.4), vec3(0.95, 0.75, 0.8), 0.55); show(s, &k.faces(&e, 0.8)); let r = |dx: f32, y: f32, dz: f32| k.corner(dx, 1., dz) + Vec3::Y * y; let sx = if (k.corner(1., 0., 0.) - k.at).dot(-k.at) > 0. { 1.1 } else { -1.1 }; show(s, &[poly(&e, &[r(-1.1, 0., -1.1), r(1.1, 0., -1.1), r(0., 0.95, -1.1)], 0.3, 0.8), poly(&e, &[r(sx, 0., -1.1), r(0., 0.95, -1.1), r(0., 0.95, 1.1), r(sx, 0., 1.1)], 0.42, 0.8)]);
            for a in [-1.75f32, 2.15] { let z = 2.5; let q = |dx: f32, y: f32| vec3(a + dx - x, y - up, z); show(s, &[f(vec![q(-0.2, -0.3), q(0.24, -0.3), q(0.16, 3.6), q(-0.13, 3.6)], 0.4)]); show(s, &[f(vec![q(0.1, 1.9), q(0.9, 2.6), q(0.86, 2.72), q(0.08, 2.2)], 0.4)]); }
            says(s, 765., say2("Dark and large in front, pale and small behind, each hiding a bit of the next", "Trước thì đậm và to, sau thì nhạt và nhỏ, lớp nào cũng che một phần lớp sau")); 12.
        }
        "facing" => {
            let x = (t * 0.55).sin() * 0.9 + s.turn.x * 0.004; let e = Eye::new(620., vec2(600., 350.), 0.); let up = 1.5; show(s, &[floor(&e, up, 0.06)]); let v = e.vp(Vec3::Z);
            let k = [Block::new(vec3(-1.35 - x, -up, 4.), vec3(0.5, 0.42, 0.6), 0.), Block::new(vec3(1.3 - x, -up, 3.7), vec3(0.42, 0.95, 0.5), 0.), Block::new(vec3(0.1 - x, 0.55, 4.2), vec3(0.6, 0.24, 0.5), 0.)];
            let g = go(t, 1.0, 2.4); for k in &k { for (a, b) in [(-1., 0.), (1., 0.), (1., 1.), (-1., 1.)] { let p = e.on(k.corner(a, b, -1.)); s.line(&[p, p.lerp(v, g)], 1.7, see(BLUE, 0.7), 1.); } }
            show(s, &blocks(&e, &k, 1.)); level(s, 350., 0.9); point(s, v, g);
            says(s, 755., say2("Wherever you stand: the fronts keep their shape, only the sides change", "Bạn đứng đâu cũng vậy: mặt trước giữ nguyên hình, chỉ các mặt bên đổi")); 11.6
        }
        "inside" => {
            let up = 1.45 + 0.75 * (t * 0.55).sin() - s.turn.y * 0.006; let up = up.clamp(0.4, 2.4); let x = 0.5 * (t * 0.4).sin() + s.turn.x * 0.004; let e = Eye::new(600., vec2(600., 400.), 0.); let (w, h, d) = (2.0, 2.7, 5.0); let q = |a: f32, y: f32, z: f32| vec3(a - x, y - up, z);
            show(s, &[poly(&e, &[q(-w, 0., 0.3), q(w, 0., 0.3), q(w, 0., d), q(-w, 0., d)], 0.12, 1.), poly(&e, &[q(-w, h, 0.3), q(w, h, 0.3), q(w, h, d), q(-w, h, d)], 0.03, 1.), poly(&e, &[q(-w, 0., 0.3), q(-w, h, 0.3), q(-w, h, d), q(-w, 0., d)], 0.2, 1.), poly(&e, &[q(w, 0., 0.3), q(w, h, 0.3), q(w, h, d), q(w, 0., d)], 0.26, 1.), poly(&e, &[q(-w, 0., d), q(w, 0., d), q(w, h, d), q(-w, h, d)], 0.07, 1.)]);
            show(s, &[poly(&e, &[q(-0.6, 1.1, d), q(0.7, 1.1, d), q(0.7, 2.1, d), q(-0.6, 2.1, d)], 0.01, 0.8), poly(&e, &[q(-w, 0., 3.1), q(-w, 2.05, 3.1), q(-w, 2.05, 4.0), q(-w, 0., 4.0)], 0.34, 0.9)]);
            for i in 1..5 { let a = -w + i as f32 * 0.8; if let Some((p, z)) = seg(&e, q(a, 0., 0.3), q(a, 0., d)) { s.seg(p, z, 1.4, see(INK, 0.35)); } }
            show(s, &blocks(&e, &[Block::new(q(1.35, 0., 4.1), vec3(0.45, 0.36, 0.5), 0.)], 1.));
            let v = e.vp(Vec3::Z); let g = go(t, 1., 2.4); for (a, y) in [(-w, 0.), (w, 0.), (w, h), (-w, h)] { if let Some((p, _)) = seg(&e, q(a, y, 0.3), q(a, y, d)) { s.line(&[p, p.lerp(v, g)], 1.7, see(BLUE, 0.6), 1.); } } level(s, v.y, 0.85); point(s, v, g);
            says(s, 765., if up > 1.9 { say2("Eyes high up: much floor, little ceiling", "Mắt ở cao: nhiều sàn, ít trần") } else if up < 1.0 { say2("Eyes low: much ceiling, the room grows", "Mắt ở thấp: nhiều trần, căn phòng to hẳn ra") } else { say2("All four corners lead to one point", "Cả bốn góc đều dẫn về một điểm") }); 13.
        }
        "footprint" => {
            let e = Eye::new(640., vec2(600., 270.), 0.); let up = 1.55; let x = s.turn.x * 0.004; show(s, &[floor(&e, up, 0.06)]); level(s, 270., 0.8); let v = e.vp(Vec3::Z); point(s, v, 1.);
            for (i, (a, z, w, h, d)) in [(-1.35f32, 3.7f32, 0.62f32, 0.75f32, 0.5f32), (1.05, 4.0, 0.5, 1.9, 0.4)].into_iter().enumerate() { let t = t - i as f32 * 3.2; let k = Block::new(vec3(a - x, -up, z), vec3(w, h * 0.5, d), 0.); let g = go(t, 0.3, 1.0); if g <= 0. { continue; } let foot = [k.corner(-1., 0., -1.), k.corner(1., 0., -1.), k.corner(1., 0., 1.), k.corner(-1., 0., 1.)]; show(s, &[poly(&e, &foot, 0.24 * g, g)]);
                let up_ = go(t, 1.4, 2.3); if up_ > 0. { for p in foot { let (a, b) = (e.on(p), e.on(p + Vec3::Y * h * up_)); s.seg(a, b, 3., BLUE); } } if t > 2.4 { let a = go(t, 2.4, 3.0); show(s, &k.faces(&e, a).into_iter().map(|f| Flat { tone: f.tone * a, ..f }).collect::<Vec<_>>()); } }
            says(s, 755., if t < 1.3 { say2("First the patch of floor it covers", "Trước tiên là mảng sàn nó chiếm") } else { say2("Then pull the corners up and close the top", "Rồi kéo các góc lên và khép mặt trên") }); 7.4
        }
        "gable" | "steps" => {
            let a = 0.72 + (t * 0.45).sin() * 0.22 + s.turn.x * 0.005; let e = Eye::new(b.num("f", 480.), vec2(600., 430.), 0.); let up = 1.3; show(s, &[floor(&e, up, 0.06)]);
            if name == "gable" {
                let k = Block::new(vec3(0., -up, 4.1), vec3(0.95, 0.75, 1.15), a); show(s, &k.faces(&e, 1.)); let top = |z: f32, y: f32| k.corner(0., 1., z) + Vec3::Y * y; let (p, q) = (top(-1., 1.0), top(1., 1.0)); let sx = if (k.corner(1., 0., 0.) - k.at).dot(-k.at) > 0. { 1. } else { -1. };
                let g = go(t, 3., 4.); if g > 0. { show(s, &[poly(&e, &[k.corner(sx, 1., -1.), p, q, k.corner(sx, 1., 1.)], 0.34 * g, g), poly(&e, &[k.corner(-1., 1., -1.), k.corner(1., 1., -1.), p], 0.12 * g, g)]); }
                let z = |p: Vec3, q: Vec3, c: Color32, u: f32| { let (a, b) = (e.on(p), e.on(q)); if u > 0. { s.line(&[a, a.lerp(b, u)], 3., c, 1.); } };
                z(k.corner(-1., 0., -1.), k.corner(1., 1., -1.), BLUE, go(t, 0.4, 1.)); z(k.corner(1., 0., -1.), k.corner(-1., 1., -1.), BLUE, go(t, 0.9, 1.5)); z(k.corner(0., 0., -1.), p, RED, go(t, 1.6, 2.5)); s.dot(e.on(p), 8. * go(t, 2.4, 2.8), RED);
                level(s, 430., 0.7); says(s, 750., say2("Diagonals find the middle of the wall. Straight above it is the peak", "Đường chéo cho ra giữa bức tường. Ngay phía trên đó là đỉnh mái"));
            } else {
                let n = 6; let (w, h, d) = (0.72, 0.21, 0.32); let o = vec3(-0.1, -up, 2.75); let a = -0.62 + (t * 0.45).sin() * 0.16 + s.turn.x * 0.005; let ax = (vec3(a.cos(), 0., -a.sin()), way(a)); let q = |x: f32, y: f32, z: f32| o + ax.0 * x * w + Vec3::Y * y * h + ax.1 * z * d; let nf = n as f32;
                show(s, &[poly(&e, &{ let mut v = vec![q(1., 0., 0.)]; for i in 0..n { let i = i as f32; v.push(q(1., i + 1., i)); v.push(q(1., i + 1., i + 1.)); } v.push(q(1., 0., nf)); v }[..], 0.0, 0.)]);
                for i in (0..n).rev() { let f = i as f32; show(s, &[poly(&e, &[q(1., 0., f), q(1., f + 1., f), q(1., f + 1., f + 1.), q(1., 0., f + 1.)], 0.3, 0.)]); show(s, &[poly(&e, &[q(-1., f + 1., f), q(1., f + 1., f), q(1., f + 1., f + 1.), q(-1., f + 1., f + 1.)], 0.06, 1.), poly(&e, &[q(-1., f, f), q(1., f, f), q(1., f + 1., f), q(-1., f + 1., f)], 0.18, 1.)]); }
                let g = go(t, 1., 2.6); let v = e.vp(ax.1 * d + Vec3::Y * h); for x in [-1., 1.] { let p = e.on(q(x, 1., 0.)); let to = cut_line(p, v, vec2(-20., -20.), vec2(1220., 820.)).map_or(v, |q| q.1); s.line(&[p, p.lerp(to, g)], 2.6, see(RED, 0.9), 1.); } point(s, v, go(t, 2.4, 3.)); let l = e.vp(ax.1); level(s, 430., 0.7); point(s, l, go(t, 2.4, 3.)); let g = go(t, 3., 4.); s.line(&[l, l.lerp(v, g)], 1.8, see(BLUE, 0.7), 1.);
                says(s, 755., say2("All step edges touch two slanting lines. They meet straight above the floor's point", "Mọi mép bậc chạm hai đường dốc. Chúng gặp nhau ngay phía trên điểm tụ của sàn"));
            }
            12.
        }
        _ => return None,
    })
}
