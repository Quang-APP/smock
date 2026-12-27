use smock::{engine::{*, brush::*, doc::*}, gpu::{Gpu, view, RGBA}, mesh::*, view::*};
use glam::*;
use std::rc::Rc;
fn save(p: &str, w: u32, h: u32, px: &[u8]) {
    let mut e = png::Encoder::new(std::fs::File::create(p).unwrap(), w, h);
    e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(px).unwrap();
}
fn main() {
    let m = unwrap::unwrap(&glb::load("/home/user/t/hero.glb".as_ref()).unwrap());
    let gpu = Gpu::headless();
    let mut e = Engine::new(gpu.clone(), 1024, 1024);
    e.state.mesh = Some(Rc::new(m));
    let ink = |r, g, b| Ink { color: [r, g, b], pattern: None };
    let fill = |e: &mut Engine, name: &str, part: Option<usize>, c: Ink| {
        e.state.add(name);
        let m = e.state.mesh.clone().unwrap();
        let own = m.owners(1024, 1024);
        let mask: Vec<u8> = own.iter().map(|o| if *o != u32::MAX && part.is_none_or(|p| m.part[*o as usize] as usize == p) { 255 } else { 0 }).collect();
        e.fill("Fill", &mask, &c, 1.0, false);
    };
    fill(&mut e, "Base", None, ink(0.22, 0.28, 0.42));
    fill(&mut e, "Beak", Some(1), ink(0.98, 0.6, 0.15));
    fill(&mut e, "Hat", Some(2), ink(0.9, 0.2, 0.2));
    e.state.layer_mut().unwrap().mat = Material { on: true, pattern: 2, tint: 0.5, bump: 0.6, shine: 0.1, ..Default::default() };
    fill(&mut e, "Brim", Some(3), ink(1.0, 0.8, 0.3));
    e.state.layer_mut().unwrap().mat = Material { on: true, pattern: 7, tint: 0.2, bump: 0.5, shine: 0.75, metal: 1.0, ..Default::default() };
    for p in [4, 5] { fill(&mut e, "Feet", Some(p), ink(0.98, 0.6, 0.15)); }
    e.state.add("Belly");
    let cam = Camera { yaw: 0.45, pitch: 0.12, ..Camera::fit(e.state.mesh.as_ref().unwrap()) };
    let area = [0.0, 0.0, 900.0, 900.0];
    let mesh = e.state.mesh.clone().unwrap();
    let px = cam.pixel(area);
    let aim = |p: Vec2| { let (o, d) = cam.ray(area, p); mesh.ray(o, d).map(|(t, k)| (t, o + d * k, k * px)) };
    let mut stroke = |e: &mut Engine, b: Brush, c: Ink, pts: &[(f32, f32)], mirror: bool| {
        e.mirror.x = mirror;
        let t = std::time::Instant::now();
        e.stroke_begin(b, c, Mode::Paint, None);
        let mut n = 0.0;
        for w in pts.windows(2) { for i in 0..20 { let k = i as f32 / 20.0; n += 1.0; e.stroke_model(&[Touch { at: Vec2::from(w[0]).lerp(w[1].into(), k), p: 1.0, t: n * 0.008 }], cam.looking(), &aim); if i % 4 == 0 { e.stroke_flush(); e.update(); } } }
        e.stroke_model_end(cam.looking(), &aim);
        e.update(); e.gpu.wait();
        println!("stroke {:?} for {} frames", t.elapsed(), n / 4.0);
    };
    stroke(&mut e, Brush::new(Tip::Round, 170.0), ink(0.97, 0.95, 0.9), &[(400.0, 560.0), (380.0, 700.0), (420.0, 640.0)], false);
    let mut b = Brush::new(Tip::Round, 26.0); b.hard = 0.98;
    stroke(&mut e, b, ink(0.05, 0.05, 0.08), &[(420.0, 300.0), (421.0, 310.0)], true);
    b.size = 10.0;
    stroke(&mut e, b, ink(1.0, 1.0, 1.0), &[(424.0, 298.0), (425.0, 299.0)], false);
    stroke(&mut e, Brush::new(Tip::Pixel, 4.0), ink(0.9, 0.3, 0.4), &[(300.0, 480.0), (480.0, 500.0)], false);
    let t = std::time::Instant::now();
    let c = bake::creases(&mesh, 1024, 1024, 0.35, &|_| {});
    println!("creases {:?}", t.elapsed());
    let l = e.state.add("Creases"); l.blend = Blend::Multiply; l.opacity = 0.8;
    let px: Vec<u8> = c.iter().flat_map(|v| [40, 30, 70, ((1.0 - v) * 1.6 * 255.0).min(255.0) as u8]).collect();
    let cels = e.cels_from(&px); e.state.layer_mut().unwrap().cels = Rc::new(cels);
    e.update();
    save("/tmp/hero-tex.png", 1024, 1024, &e.picture());
    let mut v = View::new(&gpu, RGBA);
    let colors = Colors { table: [0.19, 0.19, 0.19], check: [[0.3; 3], [0.35; 3]], line: [0.0, 0.0, 0.0, 0.5] };
    let mut all = vec![0u8; 1800 * 900 * 4];
    for (i, look) in [Look::Lit, Look::Toon].into_iter().enumerate() {
        v.space(&e, &SpaceView { area, cam: &cam, look, wire: false, crisp: false, light: 0.0 }, 1.0, &colors);
        let t = v.space_picture().unwrap();
        let px = gpu.read(t, 0, 0, 0, 0, 900, 900);
        for y in 0..900 { all[(y * 1800 + i * 900) * 4..][..3600].copy_from_slice(&px[y * 3600..][..3600]); }
    }
    save("/tmp/hero.png", 1800, 900, &all);
    let _ = view;
}
