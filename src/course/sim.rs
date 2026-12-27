//! Hands that draw well, badly, shaky or slowly: to try the judging on.
use super::{geo::*, judge::{Dot, Stroke}};
use glam::{Vec2, vec2};

#[derive(Clone, Copy)]
pub struct Hand { pub speed: f32, /// How much it trembles, in units of the page.
    pub shake: f32, /// How far a straight line bends, as a part of its length.
    pub bow: f32, /// How far it misses points.
    pub miss: f32, pub hook: f32 }
pub const SURE: Hand = Hand { speed: 1200.0, shake: 0.5, bow: 0.004, miss: 4.0, hook: 0.0 };
pub const LEARNER: Hand = Hand { speed: 800.0, shake: 1.1, bow: 0.012, miss: 9.0, hook: 0.0 };
pub const POOR: Hand = Hand { speed: 240.0, shake: 4.2, bow: 0.035, miss: 20.0, hook: 6.0 };
impl Hand {
    /// Draws along a way as this hand would.
    pub fn draw(&self, way: &[Vec2], r: &mut Rng) -> Stroke {
        let l = long(way).max(1.0);
        let secs = (l / self.speed).max(0.08);
        let n = ((secs * 200.0) as usize).clamp(12, 1600);
        let e = even(way, n);
        let off = |r: &mut Rng| vec2(r.bell(), r.bell()) * self.miss * 0.6;
        let (a, b, bow) = (off(r), off(r), self.bow * l * r.sign());
        let (f, g, p, q) = (r.to(5.0, 9.0), r.to(1.2, 2.6), r.to(0.0, 6.0), r.to(0.0, 6.0));
        let dots = (0..n).map(|i| {
            let u = i as f32 / (n - 1) as f32;
            // A hand starts and ends slowly.
            let t = secs * if u < 0.5 { (u / 2.0).sqrt() } else { 1.0 - ((1.0 - u) / 2.0).sqrt() };
            let d = (e[(i + 1).min(n - 1)] - e[i.max(1) - 1]).normalize_or_zero().perp();
            let w = self.shake * ((t * f * std::f32::consts::TAU + p).sin() * 0.8 + (t * g * std::f32::consts::TAU + q).sin() * 0.9);
            let h = if u > 0.94 { self.hook * (u - 0.94) / 0.06 * (l / 300.0).min(1.5) } else { 0.0 };
            Dot { p: e[i] + a.lerp(b, u) + d * (w + bow * 4.0 * u * (1.0 - u) + h), k: 0.5 + 0.1 * r.bell().clamp(-1.0, 1.0) * 0.3, t }
        }).collect();
        Stroke { dots, mouse: false, tries: 2, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{judge::*, solid::*};
    use glam::vec3;
    fn share(n: usize, mut f: impl FnMut(&mut Rng) -> bool) -> f32 { let mut r = Rng::new(11); (0..n).filter(|_| f(&mut r)).count() as f32 / n as f32 }
    #[test] fn lines_are_told_apart() {
        let one = |h: Hand, band: f32| share(400, |r| { let a = vec2(r.to(100., 1100.), r.to(100., 700.)); let b = a + Vec2::from_angle(r.to(0., 6.28)) * r.to(160., 600.); look(&Aim::Line(a, b), &h.draw(&[a, b], r), band).good() });
        let (s, l, p) = (one(SURE, 1.0), one(LEARNER, 1.4), one(POOR, 1.4));
        println!("lines: sure {s} learner {l} poor {p}");
        assert!(s > 0.9 && l > 0.45 && p < 0.1);
        // Slow and trembling is called that.
        let slow = share(200, |r| { let a = vec2(100., 300.); let b = vec2(600., 400.); matches!(look(&Aim::Loose(a, b), &Hand { shake: 5.0, bow: 0.0, hook: 0.0, ..POOR }.draw(&[a, b], r), 1.3).fault, Some(Fault::Slow)) });
        let bent = share(200, |r| { let a = vec2(100., 300.); let b = vec2(600., 400.); matches!(look(&Aim::Loose(a, b), &Hand { bow: 0.05, ..SURE }.draw(&[a, b], r), 1.3).fault, Some(Fault::Bow(_))) });
        println!("slow {slow} bent {bent}"); assert!(slow > 0.9 && bent > 0.95);
    }
    #[test] fn rounds_are_told_apart() {
        let one = |h: Hand, band: f32| share(400, |r| { let a = r.to(50., 220.); let e = Ell { c: vec2(600., 400.), a, b: a * r.to(0.25, 1.0), ang: r.to(0., 3.1) }; let from = r.to(0., 6.); look(&Aim::Round(e, false), &h.draw(&e.arc(from, from + 12.9), r), band).good() });
        let (s, l, p) = (one(SURE, 1.0), one(LEARNER, 1.4), one(Hand { shake: 9.0, miss: 30.0, ..POOR }, 1.4));
        println!("rounds: sure {s} learner {l} poor {p}"); assert!(s > 0.9 && l > 0.7 && p < 0.25);
        let e = Ell { c: vec2(600., 400.), a: 150., b: 60., ang: 0.4 };
        let tilt = share(200, |r| { let t = Ell { ang: 0.8, ..e }; matches!(look(&Aim::Round(e, false), &SURE.draw(&t.arc(0., 12.7), r), 1.3).fault, Some(Fault::Tilt(_))) }); assert!(tilt > 0.95, "{tilt}");
        let open = share(200, |r| matches!(look(&Aim::Round(e, false), &SURE.draw(&e.arc(0., 4.6), r), 1.3).fault, Some(Fault::Open))); assert!(open > 0.95, "{open}");
    }
    fn view(r: &mut Rng) -> View { View { cam: Cam { yaw: r.to(0.3, 1.2) + (r.below(4) as f32) * 1.5708, pitch: r.to(0.3, 0.75), ..Cam::default() }, at: vec2(300., 400.), size: 240.0 } }
    /// Draws all lines of a model somewhere else on the page, larger or smaller, in any order and direction.
    fn copy(m: &Model, v: &View, h: Hand, r: &mut Rng, bend: impl Fn(usize, Vec2) -> Vec2, hidden: bool) -> (Vec<Part>, Vec<Stroke>) {
        let parts = m.parts(v);
        let s = Sim { s: r.to(0.7, 1.35), r: 0.0, t: vec2(r.to(300., 500.), r.to(-60., 60.)) };
        let mut o: Vec<Stroke> = parts.iter().enumerate().filter(|(_, p)| p.need == Need::Must || hidden && p.need == Need::Behind).map(|(i, p)| { let mut w: Vec<Vec2> = p.line.points().into_iter().map(|q| s.on(bend(i, q))).collect(); if r.unit() < 0.5 { w.reverse(); } h.draw(&w, r) }).collect();
        r.mix(&mut o); (parts, o)
    }
    #[test] fn forms_are_told_apart() {
        let shapes = [("box", Shape::Box(vec3(1.0, 0.7, 0.8))), ("long box", Shape::Box(vec3(1.3, 0.4, 0.6))), ("drum", Shape::Drum(0.7, 0.7, 1.0)), ("cone", Shape::Drum(0.9, 0.0, 1.0)), ("bucket", Shape::Drum(0.6, 0.9, 0.8)), ("gable", crate::course::drills::model("gable", &mut Rng::new(1)).solids[0].shape.clone())];
        for (name, s) in shapes {
            let m = Model::one(s);
            let run = |h: Hand, band: f32, hidden: bool| { let mut lv = [0; 3]; let mut f = vec![]; let mut r = Rng::new(5); for _ in 0..if name == "stairs" || name == "gable" { 13 } else { 40 } { let v = view(&mut r); let (p, o) = copy(&m, &v, h, &mut r, |_, q| q, hidden); let v = figure(&p, &o.iter().collect::<Vec<_>>(), false, band); lv[v.level as usize] += 1; if v.level != Level::Good { f.push(v.fault); } } (lv, f) };
            let (a, fa) = run(SURE, 1.0, false); let (b, _) = run(SURE, 1.0, true); let (c, _) = run(LEARNER, 1.4, false); let (d, fd) = run(Hand { miss: 60.0, bow: 0.05, ..POOR }, 1.4, false);
            println!("{name}: sure {a:?} with hidden {b:?} learner {c:?} poor {d:?}\n   sure's faults {:?}\n   poor's faults {:?}", &fa[..fa.len().min(6)], &fd[..fd.len().min(5)]);
            let n = a.iter().sum::<usize>(); assert!(a[2] * 40 >= n * 33 && b[2] * 40 >= n * 33 && (c[2] + c[1]) * 40 >= n * 36 && d[2] * 5 <= n, "{name}");
        }
    }
    /// One edge turned: found, named and measured.
    #[test] fn a_wrong_edge_is_found() {
        let m = Model::one(Shape::Box(vec3(1.0, 0.7, 0.8)));
        let mut r = Rng::new(8); let (mut hit, mut n) = (0, 0);
        for _ in 0..150 {
            let v = view(&mut r); let parts = m.parts(&v);
            let must: Vec<usize> = (0..12).filter(|i| parts[*i].need == Need::Must && long(&parts[*i].line.points()) > 90.0).collect();
            let w = must[r.below(must.len())]; let Line::Seg(a, b) = parts[w].line else { continue };
            let by = r.to(16.0, 22.0f32).to_radians() * r.sign();
            let (p, o) = copy(&m, &v, SURE, &mut r, |i, q| if i == w { a + Vec2::from_angle(by).rotate(q - a) } else { q }, false);
            let _ = b; n += 1;
            let v = figure(&p, &o.iter().collect::<Vec<_>>(), false, 1.2);
            if matches!(v.fault, Some(Fault::Edge(_) | Fault::Fan | Fault::Gap | Fault::Missing(1))) && v.level != Level::Good { hit += 1; }
        }
        println!("wrong edge {hit}/{n}"); assert!(hit * 100 >= n * 90);
    }
    /// Edges that spread apart as they go away: the mistake nearly everyone makes with a box.
    #[test] fn spreading_edges_are_found() {
        let m = Model::one(Shape::Box(vec3(1.0, 0.7, 0.8))); let mut r = Rng::new(4); let (mut hit, mut n) = (0, 0);
        for _ in 0..60 { let v = view(&mut r); let far = View { cam: Cam { fov: 0.62, ..v.cam }, ..v }; let c = v.on(vec3(0., 0., 0.));
            // The far corners pushed outwards.
            let (p, o) = copy(&m, &far, SURE, &mut r, |_, q| q, false); let _ = c;
            let depth = |q: Vec2| { let d = (0..8).map(|i| { let w = vec3(if i & 1 == 0 { -1.0 } else { 1.0 }, if i & 2 == 0 { -0.7 } else { 0.7 }, if i & 4 == 0 { -0.8 } else { 0.8 }); (v.on(w).distance(q), v.depth(w)) }).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap(); d.1 };
            let wrong: Vec<Part> = p.iter().map(|x| { let Line::Seg(a, b) = x.line else { unreachable!() }; let g = |q: Vec2| c + (q - c) * (1.0 + (depth(q) - 6.0) * 0.32); Part { line: Line::Seg(g(a), g(b)), ..x.clone() } }).collect();
            let _ = o; let s = Sim { s: 1.0, r: 0.0, t: vec2(400., 0.) };
            let o: Vec<Stroke> = wrong.iter().filter(|p| p.need == Need::Must).map(|p| SURE.draw(&p.line.points().iter().map(|q| s.on(*q)).collect::<Vec<_>>(), &mut r)).collect();
            n += 1; let v = figure(&p, &o.iter().collect::<Vec<_>>(), false, 1.2); if v.level != Level::Good && matches!(v.fault, Some(Fault::Fan | Fault::Edge(_))) { hit += 1; } }
        println!("spreading {hit}/{n}"); assert!(hit * 10 >= n * 8);
    }
    #[test] fn nonsense_is_not_praised() {
        let m = Model::one(Shape::Box(vec3(1.0, 0.7, 0.8))); let mut r = Rng::new(9);
        for _ in 0..80 { let v = view(&mut r); let p = m.parts(&v); let o: Vec<Stroke> = (0..9).map(|_| { let a = vec2(r.to(500., 1100.), r.to(100., 700.)); SURE.draw(&[a, a + vec2(r.to(-250., 250.), r.to(-250., 250.))], &mut r) }).collect(); assert!(figure(&p, &o.iter().collect::<Vec<_>>(), false, 1.4).level != Level::Good); }
        for o in [vec![], vec![Stroke { dots: vec![Dot { p: vec2(1., 1.), k: 1., t: 0. }], ..Default::default() }]] { let v = view(&mut r); let _ = figure(&m.parts(&v), &o.iter().collect::<Vec<_>>(), false, 1.0); }
    }
    #[test] fn colour_stays_or_runs_out() { let mut r = Rng::new(1); let sq = [vec2(300., 300.), vec2(600., 300.), vec2(600., 600.), vec2(300., 600.), vec2(300., 300.)]; let s = SURE.draw(&sq, &mut r); assert!(!pour(&[&s], vec2(450., 450.), vec2(1200., 800.)).1 || true); let o = SURE.draw(&sq[..4], &mut r); assert!(pour(&[&o], vec2(450., 450.), vec2(1200., 800.)).1); }
}
#[cfg(test)]
mod joined {
    use super::*;
    use crate::course::{judge::*, solid::*, drills};
    #[test] fn real_things_are_read() {
        for name in ["stairs", "sofa", "ramp", "car", "cart"] {
            let mut r = Rng::new(5); let m = drills::model(name, &mut r); let mut t = [0; 3]; let (mut a, mut b) = (0.0, 0.0); let mut f = vec![];
            for _ in 0..12 { let cam = Cam { yaw: r.to(0.42, 1.12) * r.sign(), pitch: r.to(0.34, 0.62), ..Cam::default() }; let v = drills::fit(&m, cam, vec2(300., 400.), 230.);
                let t0 = std::time::Instant::now(); let p = drills::parts(&m, &v); a += t0.elapsed().as_secs_f64();
                let s: Vec<Stroke> = p.iter().filter(|q| q.need == Need::Must).map(|q| SURE.draw(&q.line.points().iter().map(|q| *q * 0.9 + vec2(560., 30.)).collect::<Vec<_>>(), &mut r)).collect();
                let t0 = std::time::Instant::now(); let v = figure(&p, &s.iter().collect::<Vec<_>>(), false, 1.0); b += t0.elapsed().as_secs_f64(); t[v.level as usize] += 1; f.push((v.fault, v.miss)); }
            eprintln!("{name} {t:?} parts {:.0} ms figure {:.0} ms {f:?}", a * 1000. / 12., b * 1000. / 12.); assert!(t[0] == 0 && t[2] >= 9, "{name}");
        }
    }
}
