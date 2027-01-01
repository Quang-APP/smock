//! A little game scene made only with the brushes, by the engine itself: `scene <file.png>`.
use glam::{Vec2, vec2};
use smock::{engine::{Engine, Ink, Mode, brush::Touch}, gpu::Gpu, stock};
struct P { e: Engine }
impl P {
    fn c(h: u32) -> [f32; 3] { [(h >> 16) as u8, (h >> 8) as u8, h as u8].map(|v| v as f32 / 255.0) }
    fn fill(&mut self, h: u32, f: impl Fn(f32, f32) -> f32) { let (w, t) = (self.e.state.w, self.e.state.h); let m: Vec<u8> = (0..w * t).map(|i| (f((i % w) as f32, (i / w) as f32).clamp(0.0, 1.0) * 255.0) as u8).collect(); self.e.fill("", &m, &Ink { color: Self::c(h), pattern: None }, 1.0, false); }
    /// Points and the pressure at each.
    fn draw(&mut self, name: &str, size: f32, color: u32, pts: &[(f32, f32, f32)]) {
        let mut b = stock::BRUSHES.iter().find(|b| b.name == name).unwrap_or_else(|| panic!("{name}")).brush; b.size = size; b.steady = 0.0;
        self.e.stroke_begin(b, Ink { color: Self::c(color), pattern: None }, Mode::Paint, None);
        let n = pts.len(); let g = |i: isize| { let p = pts[i.clamp(0, n as isize - 1) as usize]; (vec2(p.0, p.1), p.2) };
        let mut t: Vec<Touch> = vec![];
        for i in 0..n.max(2) as isize - 1 { let (a, b, c, d) = (g(i - 1), g(i), g(i + 1), g(i + 2)); for k in 0..24 { let u = k as f32 / 24.0; let q = |a: Vec2, b: Vec2, c: Vec2, d: Vec2| 0.5 * ((2.0 * b) + (c - a) * u + (2.0 * a - 5.0 * b + 4.0 * c - d) * u * u + (3.0 * b - a - 3.0 * c + d) * u * u * u); t.push(Touch { at: q(a.0, b.0, c.0, d.0), p: b.1 + (c.1 - b.1) * u, t: t.len() as f64 * 0.01 }); } }
        t.push(Touch { at: g(n as isize - 1).0, p: g(n as isize - 1).1, t: t.len() as f64 * 0.01 });
        for c in t.chunks(6) { self.e.stroke_flat(c); self.e.stroke_flush(); }
        self.e.stroke_end();
    }
}
fn main() {
    let (w, h) = (1600.0f32, 900.0f32);
    let mut p = P { e: Engine::new(Gpu::headless(), 1600, 900) };
    p.e.state.add("scene");
    p.fill(0x243a5e, |_, _| 1.0);
    p.fill(0x4f6fa8, |_, y| (y / h * 1.5 - 0.1).clamp(0.0, 1.0));
    p.fill(0xf2a97c, |_, y| ((y - 330.0) / 330.0).clamp(0.0, 1.0) * 0.9);
    // Far away: clouds, hills, pines.
    p.draw("Clouds", 150.0, 0xd9b6c9, &[(120.0, 170.0, 0.3), (260.0, 150.0, 0.9), (420.0, 175.0, 0.5)]);
    p.draw("Clouds", 110.0, 0xc4a9cf, &[(1010.0, 120.0, 0.2), (1130.0, 105.0, 0.8), (1260.0, 128.0, 0.4)]);
    p.draw("Sparkles", 20.0, 0xffe9b0, &[(520.0, 60.0, 0.5), (760.0, 110.0, 0.8), (960.0, 50.0, 0.4)]);
    p.fill(0x5b5f8d, |x, y| (y - (560.0 - 80.0 * (x / 260.0).sin() - 30.0 * (x / 97.0 + 1.0).sin())).clamp(0.0, 1.0));
    for (x, k) in [(40.0, 0.9), (108.0, 1.15), (182.0, 0.8), (432.0, 0.85), (506.0, 1.1), (590.0, 0.9), (668.0, 0.7)] {
        let y = 566.0 - 80.0 * (x / 260.0f32).sin() - 30.0 * (x / 97.0f32 + 1.0).sin();
        for l in 0..5 { let (t, r) = (y - 118.0 * k + l as f32 * 24.0 * k, (9.0 + l as f32 * 8.5) * k); for side in [-1.0, 1.0] { p.draw("Pine", 30.0 * k, 0x35566a, &[(x, t, 0.9), (x + side * r, t + 13.0 * k, 0.6)]); } }
    }
    // The cliffs on both sides.
    p.fill(0x55506a, |x, y| if x < 560.0 { (y - (640.0 + 10.0 * (x / 60.0).sin())).clamp(0.0, 1.0) * (1.0 - ((x - 520.0) / 12.0).clamp(0.0, 1.0)) } else if x > 1000.0 { (y - (640.0 + 8.0 * (x / 50.0).cos())).clamp(0.0, 1.0) * ((x - 1036.0) / 12.0).clamp(0.0, 1.0) } else { 0.0 });
    for (x, y) in [(60.0, 830.0), (190.0, 800.0), (330.0, 840.0), (450.0, 790.0), (1110.0, 800.0), (1260.0, 840.0), (1390.0, 800.0), (1530.0, 840.0)] { p.draw("Rocks", 120.0, 0x6d6781, &[(x - 30.0, y, 0.7), (x + 40.0, y - 10.0, 0.9)]); }
    p.draw("Rocks", 86.0, 0x7d7690, &[(500.0, 690.0, 0.8), (512.0, 780.0, 0.9), (500.0, 880.0, 0.8)]);
    p.draw("Rocks", 86.0, 0x7d7690, &[(1060.0, 690.0, 0.8), (1052.0, 780.0, 0.9), (1062.0, 880.0, 0.8)]);
    // Mist in the gap, and a bridge of rope.
    p.draw("Smoke", 190.0, 0xe3b9a6, &[(600.0, 850.0, 0.6), (780.0, 830.0, 0.9), (980.0, 860.0, 0.6)]);
    for i in 0..13 { let u = (i as f32 + 0.5) / 13.0; let x = 520.0 + 530.0 * u; let y = 652.0 + 62.0 * (u * std::f32::consts::PI).sin(); p.draw("Dry ink", 24.0, 0x8a5f3c, &[(x - 15.0, y, 0.9), (x + 15.0, y + 1.0, 0.9)]); p.draw("Dry ink", 9.0, 0xb98a55, &[(x, y - 62.0, 0.8), (x, y - 4.0, 0.8)]); }
    p.draw("Rope", 22.0, 0xd0a566, &[(505.0, 590.0, 0.9), (650.0, 632.0, 0.9), (785.0, 650.0, 0.9), (920.0, 632.0, 0.9), (1065.0, 590.0, 0.9)]);
    p.draw("Dry ink", 30.0, 0x6b4a30, &[(505.0, 560.0, 1.0), (505.0, 660.0, 1.0)]); p.draw("Dry ink", 30.0, 0x6b4a30, &[(1066.0, 560.0, 1.0), (1066.0, 660.0, 1.0)]);
    // Left: grass, flowers and a fire.
    p.draw("Pebbles", 24.0, 0x9a8f86, &[(20.0, 672.0, 0.6), (250.0, 668.0, 0.8), (480.0, 672.0, 0.6)]);
    p.draw("Grass", 70.0, 0x6a9a45, &[(0.0, 655.0, 0.8), (120.0, 650.0, 1.0), (260.0, 655.0, 0.7), (480.0, 655.0, 0.7)]);
    p.draw("Dry ink", 20.0, 0x4d3324, &[(262.0, 652.0, 1.0), (345.0, 632.0, 1.0)]); p.draw("Dry ink", 20.0, 0x5d4130, &[(268.0, 632.0, 1.0), (340.0, 654.0, 1.0)]);
    p.draw("Smoke", 90.0, 0xcdb5bb, &[(306.0, 520.0, 0.5), (326.0, 430.0, 0.7), (300.0, 330.0, 0.3)]);
    p.draw("Soft", 300.0, 0xffb45c, &[(304.0, 600.0, 0.6), (306.0, 602.0, 0.6)]);
    p.draw("Flames", 120.0, 0xf0701c, &[(280.0, 618.0, 0.6), (304.0, 606.0, 1.0), (330.0, 620.0, 0.6)]);
    p.draw("Flowers", 30.0, 0xf08bb0, &[(30.0, 640.0, 0.8), (110.0, 648.0, 0.6), (190.0, 642.0, 0.8)]);
    // Right: an old gate with a vine, a magic circle and a strike of lightning.
    p.fill(0x8b8399, |x, y| { let (dx, dy) = ((x - 1330.0).abs(), y - 470.0); let d = if dy < 0.0 { (dx * dx + dy * dy).sqrt() } else { dx }; if y < 648.0 { (1.0 - ((d - 100.0).abs() - 24.0)).clamp(0.0, 1.0) } else { 0.0 } });
    p.draw("Sponge", 56.0, 0x6c7a5a, &[(1216.0, 640.0, 0.8), (1226.0, 560.0, 0.6), (1232.0, 480.0, 0.4)]);
    p.draw("Sponge", 56.0, 0x6c7a5a, &[(1446.0, 640.0, 0.9), (1432.0, 570.0, 0.5)]);
    p.draw("Vine", 60.0, 0x4fa35a, &[(1236.0, 640.0, 0.6), (1222.0, 540.0, 0.8), (1232.0, 450.0, 0.8), (1290.0, 374.0, 0.8), (1368.0, 372.0, 0.6), (1412.0, 420.0, 0.4)]);
    p.draw("Neon", 40.0, 0x4bd6ff, &(0..=16).map(|i| { let a = i as f32 / 16.0 * std::f32::consts::TAU; (1330.0 + 52.0 * a.cos(), 515.0 + 82.0 * a.sin(), 0.8) }).collect::<Vec<_>>());
    p.draw("Sparkles", 44.0, 0xbdf3ff, &[(1290.0, 560.0, 0.6), (1330.0, 480.0, 0.9), (1368.0, 550.0, 0.6)]);
    p.draw("Lightning", 34.0, 0xa79bff, &[(1540.0, 10.0, 0.7), (1500.0, 150.0, 1.0), (1528.0, 300.0, 0.6)]);
    p.draw("Grass", 64.0, 0x5d8f4b, &[(1080.0, 656.0, 0.7), (1230.0, 652.0, 1.0), (1420.0, 655.0, 0.7), (1600.0, 655.0, 0.9)]);
    p.draw("Chain", 26.0, 0xa9b0c4, &[(1470.0, 560.0, 0.8), (1500.0, 612.0, 0.8), (1560.0, 620.0, 0.8), (1600.0, 580.0, 0.8)]);
    // Branches hanging in from the top, close to the eye.
    p.draw("Leaves", 64.0, 0x31553f, &[(-10.0, 30.0, 1.0), (120.0, 50.0, 0.9), (250.0, 20.0, 0.6)]);
    p.draw("Leaves", 50.0, 0x447553, &[(-10.0, 90.0, 0.9), (70.0, 100.0, 0.7), (170.0, 70.0, 0.5)]);
    let l = p.e.state.layer().unwrap().clone();
    std::fs::write(std::env::args().nth(1).unwrap(), smock::io::png(w as u32, h as u32, &p.e.layer_pixels(&l), false)).unwrap();
}
