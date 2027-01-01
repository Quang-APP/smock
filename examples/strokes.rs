//! Pictures of what every brush leaves, made by the engine without a window: `strokes <file.png> [width] [names…]`.
//! Each brush draws the same wave with the pressure going up and down, and a tap beside it.
use glam::vec2;
use smock::{engine::{Engine, Ink, Mode, Mirror, brush::{Tip, Touch}}, gpu::Gpu, stock};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let w: u32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(900);
    let list: Vec<&stock::BrushKind> = stock::BRUSHES.iter().filter(|b| a.len() < 3 || a[2..].iter().any(|n| b.name.eq_ignore_ascii_case(n))).collect();
    let h = 200; let cols = if list.len() > 8 { 2 } else { 1 };
    let gpu = Gpu::headless();
    let mut e = Engine::new(gpu, w * cols, h * (list.len() as u32).div_ceil(cols));
    e.state.add("paper");
    let all = vec![255; (e.state.w * e.state.h) as usize];
    e.fill("", &all, &Ink { color: [0.96, 0.95, 0.92], pattern: None }, 1.0, false);
    for (i, b) in list.iter().enumerate() {
        let i = i as u32; let (x0, y0) = ((i % cols * w) as f32, (i / cols * h) as f32 + 100.0);
        let c = b.dress.unwrap_or([40, 38, 46]).map(|v| v as f32 / 255.0);
        if b.rack == stock::Rack::Effects {
            let m: Vec<u8> = (0..e.state.h).flat_map(|y| (0..e.state.w).map(move |x| if x / w == i % cols && y / h == i / cols { 255 } else { 0 })).collect();
            e.fill("", &m, &Ink { color: [0.11, 0.11, 0.16], pattern: None }, 1.0, false);
        }
        let mut k = b.brush; if k.tip == Tip::Pixel { k.size = 6.0; }
        e.mirror = Mirror::default();
        e.stroke_begin(k, Ink { color: c, pattern: None }, Mode::Paint, None);
        let n = 160;
        let t: Vec<Touch> = (0..=n).map(|i| { let u = i as f32 / n as f32; Touch { at: vec2(x0 + 60.0 + u * (w as f32 - 230.0), y0 - (u * std::f32::consts::TAU).sin() * 38.0), p: (u * std::f32::consts::PI).sin().powf(0.6).max(0.05), t: i as f64 * 0.008 } }).collect();
        for c in t.chunks(6) { e.stroke_flat(c); e.stroke_flush(); }
        e.stroke_end();
        e.stroke_begin(k, Ink { color: c, pattern: None }, Mode::Paint, None);
        e.stroke_flat(&[Touch { at: vec2(x0 + w as f32 - 85.0, y0), p: 1.0, t: 0.0 }]);
        e.stroke_end();
    }
    let l = e.state.layer().unwrap().clone();
    std::fs::write(&a[0], smock::io::png(e.state.w, e.state.h, &e.layer_pixels(&l), false)).unwrap();
}

