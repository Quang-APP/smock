use smock::{engine::{*, brush::*, doc::*}, gpu::Gpu};
use glam::*;
fn save(p: &str, w: u32, h: u32, px: &[u8]) {
    let mut e = png::Encoder::new(std::fs::File::create(p).unwrap(), w, h);
    e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(px).unwrap();
}
fn main() {
    let t = std::time::Instant::now();
    let gpu = Gpu::headless();
    println!("gpu {:?} {:?}", t.elapsed(), gpu.adapter.get_info().name);
    let mut e = Engine::new(gpu, 1024, 1024);
    e.state.add("Base").cels = std::rc::Rc::new(vec![pool::Cel::Solid([245, 240, 230, 255]); 64]);
    e.state.add("Paint");
    let ink = |r, g, b| Ink { color: [r, g, b], pattern: None };
    let wave = |y: f32| -> Vec<Touch> { (0..200).map(|i| { let k = i as f32 / 199.0; Touch { at: vec2(60.0 + 900.0 * k, y + (k * 12.0).sin() * 30.0), p: (k * 3.14159).sin(), t: i as f64 * 0.005 } }).collect() };
    let mut n = 0.0;
    for (tip, size) in [(Tip::Round, 24.0), (Tip::Pixel, 1.0), (Tip::Pixel, 6.0), (Tip::Chalk, 40.0), (Tip::Bristle, 50.0), (Tip::Flat, 40.0), (Tip::Spray, 80.0)] {
        let mut b = Brush::new(tip, size); b.thin = if tip == Tip::Pixel { 1.0 } else { 0.1 };
        let t = std::time::Instant::now();
        e.stroke_begin(b, ink(0.85, 0.3, 0.15), Mode::Paint, None);
        for c in wave(70.0 + n * 100.0).chunks(10) { e.stroke_flat(c); e.stroke_flush(); e.update(); }
        e.stroke_end(); e.update(); e.gpu.wait();
        println!("{tip:?} {:?}", t.elapsed());
        n += 1.0;
    }
    let mut b = Brush::new(Tip::Round, 90.0); b.hard = 0.0; b.flow = 0.12; b.build = true; b.opacity = 0.8;
    e.stroke_begin(b, ink(0.1, 0.3, 0.8), Mode::Paint, None);
    e.stroke_flat(&wave(800.0)); e.stroke_end();
    let mut b = Brush::new(Tip::Round, 60.0); b.hard = 0.4;
    e.stroke_begin(b, ink(0.1, 0.3, 0.8), Mode::Paint, Some(0.9));
    for i in 0..60 { e.stroke_flat(&[Touch { at: vec2(500.0 + (i as f32 * 0.4).sin() * 40.0, 40.0 + i as f32 * 14.0), p: 1.0, t: i as f64 * 0.01 }]); e.stroke_flush(); }
    e.stroke_end();
    e.stroke_begin(Brush::new(Tip::Round, 30.0), ink(0.0, 0.0, 0.0), Mode::Erase, None);
    e.stroke_flat(&(0..100).map(|i| Touch { at: vec2(900.0, 10.0 + i as f32 * 10.0), p: 1.0, t: i as f64 * 0.01 }).collect::<Vec<_>>()); e.stroke_end();
    let y = e.state.add("Mat"); y.mat = Material { on: true, pattern: 2, tint: 0.6, bump: 0.5, ..Default::default() };
    let m = e.state.active;
    let mask: Vec<u8> = (0..1024 * 1024).map(|i| if (i / 1024) > 880 { 255 } else { 0 }).collect();
    e.fill("Fill", &mask, &ink(0.3, 0.6, 0.5), 1.0, false);
    let _ = m;
    let px = e.picture();
    save("/tmp/look.png", 1024, 1024, &px);
    println!("pool {:?}", e.pool.size());
}
