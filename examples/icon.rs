//! Draws the app's icon in all sizes: cargo run --example icon
use smock::vector::{Geo, Node, Shape};
fn poly(p: &[[f32; 2]], c: [f32; 3], line: f32) -> Shape { let z = [0.0; 2]; let mut s = Shape::new(Geo::Path { nodes: p.iter().map(|p| Node { p: *p, a: z, b: z }).collect(), closed: true }, Some(c), (line > 0.0).then_some(c), line); s.fit(); s }
fn main() {
    let c = |v: u32| [(v >> 16) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0];
    let back = Shape { c: [128.0, 128.0], half: [124.0, 124.0], ..Shape::new(Geo::Rect { round: 56.0 }, Some(c(0x24242a)), None, 0.0) };
    // A cube seen from a corner, one side freshly painted.
    let (t, l, r, m, a, b, d) = ([128.0, 46.0], [54.0, 88.0], [202.0, 88.0], [128.0, 130.0], [54.0, 168.0], [202.0, 168.0], [128.0, 210.0]);
    let top = poly(&[t, r, m, l], c(0xf6f2ea), 7.0);
    let left = poly(&[l, m, d, a], c(0xb9b4ab), 7.0);
    let right = poly(&[m, r, b, d], c(0xdcd7cd), 7.0);
    // The paint runs over the edge and down.
    let n = |p: [f32; 2], a: [f32; 2], b: [f32; 2]| Node { p, a, b };
    let mut paint = Shape::new(Geo::Path { nodes: vec![
        n([92.0, 63.0], [0.0, 0.0], [0.0, 0.0]), n([128.0, 43.0], [0.0, 0.0], [0.0, 0.0]), n([205.0, 87.0], [0.0, 0.0], [0.0, 0.0]),
        n([205.0, 132.0], [0.0, 0.0], [0.0, 12.0]), n([184.0, 140.0], [10.0, 6.0], [-9.0, -5.0]), n([172.0, 152.0], [2.0, -14.0], [0.0, 16.0]), n([153.0, 172.0], [14.0, 8.0], [-14.0, 8.0]), n([146.0, 148.0], [2.0, 16.0], [-2.0, -14.0]), n([128.0, 134.0], [8.0, 2.0], [-20.0, -10.0]), n([110.0, 104.0], [6.0, 14.0], [-6.0, -14.0]), n([92.0, 63.0], [-24.0, 24.0], [0.0, 0.0]) ], closed: true }, Some(c(0xe84e3e)), None, 0.0);
    paint.fit();
    let light = poly(&[[128.0, 52.0], [190.0, 87.0], [128.0, 122.0], [112.0, 86.0]], c(0xf2705c), 5.0);
    let all = [back, left, right, top, paint, light];
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
    for s in [16u32, 24, 32, 48, 64, 128, 256, 512] {
        let mut m = tiny_skia::Pixmap::new(s, s).unwrap();
        let k = s as f32 / 256.0;
        for x in &all { x.draw(&mut m.as_mut(), tiny_skia::Transform::from_scale(k, k)); }
        let px: Vec<u8> = m.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
        std::fs::write(format!("{dir}/icon-{s}.png"), smock::io::png(s, s, &px, true)).unwrap();
    }
    std::fs::write(format!("{dir}/icon.svg"), smock::vector::svg(256, 256, &[("icon", 1.0, &all)])).unwrap();
}
