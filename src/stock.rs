//! What the app brings along: brushes, materials, patterns, stickers, colours.
use crate::{engine::{brush::*, doc::Material}, vector::{Geo, Node, Shape}};

pub struct BrushKind { pub name: &'static str, /// Where it is found.
    pub rack: Rack, /// What it is good for, in one line.
    pub about: &'static str, /// The colour it shows itself in; nothing: like a pencil on paper.
    pub dress: Option<[u8; 3]>, pub brush: Brush }

/// Brushes are sorted by the part of a game they are for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rack { Basics, Figures, Nature, Effects, Trims }
impl Rack {
    pub const ALL: [Rack; 5] = [Rack::Basics, Rack::Figures, Rack::Nature, Rack::Effects, Rack::Trims];
    pub fn name(self) -> &'static str { match self { Rack::Basics => "Basics", Rack::Figures => "Characters", Rack::Nature => "Nature", Rack::Effects => "Effects", Rack::Trims => "Trims and textures" } }
}
const B: Brush = Brush::new(Tip::Round, 24.0);
/// A brush whose marks are little pictures.
const fn strewn(tip: Tip, size: f32, spacing: f32, stray: f32, uneven: f32, twist: f32, vary: f32) -> Brush { Brush { thin: 0.35, hard: 1.0, spacing, steady: 0.3, stray, uneven, twist, vary, ..Brush::new(tip, size) } }
const fn kind(rack: Rack, name: &'static str, about: &'static str, dress: u32, brush: Brush) -> BrushKind {
    BrushKind { name, rack, about, dress: if dress == 0 { None } else { Some([(dress >> 16) as u8, (dress >> 8) as u8, dress as u8]) }, brush }
}
use Rack::*;
/// The first eight keep their places: they are on the keys 1 to 8. New ones only ever join at the end.
pub const BRUSHES: [BrushKind; 35] = [
    kind(Basics, "Ink", "Clean outlines that swell with pressure", 0, Brush { size: 18.0, thin: 0.08, hard: 0.96, steady: 0.45, ..B }),
    kind(Basics, "Marker", "Even lines and flat areas of color", 0, Brush { size: 48.0, hard: 0.94, ..B }),
    kind(Basics, "Soft", "Shadows, blush and soft light", 0, Brush { size: 120.0, hard: 0.0, flow: 0.14, faint: 0.1, build: true, spacing: 0.05, ..B }),
    kind(Basics, "Gouache", "Painting backgrounds with visible strokes", 0, Brush { tip: Tip::Bristle, size: 70.0, thin: 0.45, hard: 0.86, spacing: 0.035, ..B }),
    kind(Basics, "Chalk", "Rough ground, dust and sketches", 0, Brush { tip: Tip::Chalk, size: 40.0, thin: 0.35, faint: 0.55, hard: 0.7, spacing: 0.08, ..B }),
    kind(Basics, "Flat", "Lettering and strokes with sharp sides", 0, Brush { tip: Tip::Flat, size: 40.0, thin: 0.6, hard: 0.95, spacing: 0.03, ..B }),
    kind(Basics, "Spray", "Grain, sand and worn edges", 0, Brush { tip: Tip::Spray, size: 110.0, faint: 0.4, hard: 0.0, spacing: 0.22, steady: 0.0, ..B }),
    kind(Basics, "Pixel", "Pixel art, one square at a time", 0, Brush { tip: Tip::Pixel, size: 1.0, hard: 1.0, steady: 0.0, ..B }),
    kind(Figures, "Pencil", "Sketching a character before the clean lines", 0, Brush { tip: Tip::Pencil, size: 11.0, thin: 0.45, faint: 0.25, hard: 0.75, spacing: 0.07, steady: 0.25, ..B }),
    kind(Figures, "Dry ink", "Outlines with a rough, hand-inked edge", 0, Brush { tip: Tip::Dry, size: 26.0, thin: 0.12, faint: 0.2, hard: 0.95, spacing: 0.035, steady: 0.4, ..B }),
    kind(Figures, "Watercolor", "Soft washes for clothes, skin and skies", 0x3f86c9, Brush { tip: Tip::Water, size: 90.0, thin: 0.55, hard: 0.0, spacing: 0.035, ..B }),
    kind(Figures, "Hair", "Locks of hair, manes and tails in one stroke", 0xb5542c, Brush { thin: 0.1, steady: 0.5, ..strewn(Tip::Hair, 70.0, 0.045, 0.0, 0.0, 0.0, 0.75) }),
    kind(Figures, "Fur", "Animals, collars and fluffy hoods", 0xb07a46, strewn(Tip::Fur, 64.0, 0.085, 0.24, 0.35, 0.06, 0.8)),
    kind(Figures, "Hatching", "Comic shading and scratches", 0, Brush { thin: 0.6, ..strewn(Tip::Hatch, 56.0, 0.15, 0.0, 0.22, 0.012, 0.0) }),
    kind(Nature, "Grass", "Meadows and tufts along the ground", 0x5fa83a, strewn(Tip::Grass, 90.0, 0.16, 0.1, 0.45, 0.03, 0.9)),
    kind(Nature, "Leaves", "Treetops, bushes and fallen leaves", 0x4f9d3c, strewn(Tip::Leaf, 46.0, 0.2, 0.75, 0.45, 0.0, 1.0)),
    kind(Nature, "Vine", "Climbing plants on walls and frames", 0x3f9a55, Brush { steady: 0.45, ..strewn(Tip::Vine, 70.0, 0.1, 0.0, 0.35, 0.0, 0.9) }),
    kind(Nature, "Pine", "Fir branches and ferns", 0x2f7d5b, strewn(Tip::Pine, 84.0, 0.26, 0.18, 0.3, 0.1, 0.9)),
    kind(Nature, "Flowers", "Flowers in the grass and garlands", 0xe8638c, strewn(Tip::Flower, 44.0, 0.6, 0.7, 0.55, 0.06, 0.9)),
    kind(Nature, "Clouds", "Clouds, foam and dust behind a runner", 0xa9c9ee, Brush { thin: 0.3, ..strewn(Tip::Cloud, 110.0, 0.2, 0.26, 0.5, 0.0, 0.8) }),
    kind(Nature, "Rocks", "Cliffs, rubble and crystals", 0x8b8a94, strewn(Tip::Rock, 78.0, 0.5, 0.35, 0.6, 0.05, 1.0)),
    kind(Nature, "Pebbles", "Paths, river beds and cave floors", 0xa99a86, strewn(Tip::Pebble, 34.0, 0.42, 0.9, 0.6, 0.06, 0.9)),
    kind(Effects, "Smoke", "Smoke, mist and steam", 0x8d93a6, Brush { faint: 0.25, flow: 0.3, ..strewn(Tip::Smoke, 150.0, 0.13, 0.22, 0.45, 0.0, 0.7) }),
    kind(Effects, "Flames", "Torches, campfires and burning swords", 0xf0701c, strewn(Tip::Flame, 96.0, 0.2, 0.14, 0.55, 0.03, 1.0)),
    kind(Effects, "Sparkles", "Magic, treasure and shiny pickups", 0xf6b93b, strewn(Tip::Spark, 56.0, 0.75, 1.0, 0.75, 0.0, 1.0)),
    kind(Effects, "Neon", "Lasers, magic circles and glowing signs", 0x22b8ff, Brush { tip: Tip::Neon, size: 44.0, thin: 0.5, hard: 0.0, spacing: 0.03, steady: 0.5, ..B }),
    kind(Effects, "Lightning", "Lightning and electric attacks", 0x7a6bff, Brush { tip: Tip::Bolt, size: 30.0, thin: 0.5, hard: 0.0, vary: 1.0, spacing: 0.05, steady: 0.5, ..B }),
    kind(Effects, "Bubbles", "Water, potions and soap", 0x39b5d8, strewn(Tip::Bubble, 60.0, 0.6, 0.85, 0.75, 0.0, 1.0)),
    kind(Effects, "Splatter", "Paint, mud and slime hits", 0xd8434e, strewn(Tip::Splat, 90.0, 0.62, 0.35, 0.55, 0.0, 0.3)),
    kind(Trims, "Outlined", "Tails, tentacles and buttons, filled and outlined at once", 0x58b368, Brush { tip: Tip::Edge, size: 46.0, thin: 0.3, hard: 0.0, spacing: 0.03, steady: 0.5, vary: 0.8, ..B }),
    kind(Trims, "Dotted line", "Routes on a map and aiming lines", 0xe0573e, Brush { thin: 0.75, steady: 0.5, ..strewn(Tip::Dot, 14.0, 1.7, 0.0, 0.0, 0.0, 0.0) }),
    kind(Trims, "Stitches", "Seams on clothes, bags and patches", 0xe9c98c, Brush { thin: 0.8, steady: 0.5, ..strewn(Tip::Stitch, 26.0, 1.18, 0.0, 0.0, 0.0, 0.8) }),
    kind(Trims, "Rope", "Ropes, bridges and frames", 0xc79a5b, Brush { thin: 0.8, steady: 0.5, ..strewn(Tip::Rope, 34.0, 0.3, 0.0, 0.0, 0.0, 1.0) }),
    kind(Trims, "Chain", "Chains, necklaces and hanging signs", 0x9aa3b5, Brush { thin: 0.85, steady: 0.5, ..strewn(Tip::Chain, 38.0, 0.6, 0.0, 0.0, 0.0, 1.0) }),
    kind(Trims, "Sponge", "Moss, rust and worn walls", 0x6c8f5a, Brush { faint: 0.5, ..strewn(Tip::Sponge, 110.0, 0.24, 0.3, 0.3, 0.0, 0.9) }),
];
pub const PIXEL: usize = 7;

pub struct Stuff { pub name: &'static str, pub color: [f32; 3], pub mat: Material }
const M: Material = Material { on: true, preset: 0, pattern: 0, shine: 0.35, metal: 0.0, bump: 0.0, raise: 0.0, glow: 0.0, scale: 1.0, angle: 0.0, tint: 0.0 };
const fn stuff(name: &'static str, r: u8, g: u8, b: u8, mat: Material) -> Stuff { Stuff { name, color: [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0], mat } }
pub const STUFF: [Stuff; 16] = [
    stuff("Plastic", 226, 74, 62, Material { preset: 1, shine: 0.72, ..M }),
    stuff("Rubber", 58, 60, 66, Material { preset: 2, pattern: 1, shine: 0.22, bump: 0.12, tint: 0.12, ..M }),
    stuff("Cloth", 74, 118, 168, Material { preset: 3, pattern: 2, shine: 0.08, bump: 0.55, tint: 0.4, ..M }),
    stuff("Knit", 214, 158, 84, Material { preset: 4, pattern: 3, shine: 0.05, bump: 0.9, tint: 0.5, ..M }),
    stuff("Leather", 132, 78, 46, Material { preset: 5, pattern: 4, shine: 0.45, bump: 0.45, tint: 0.35, ..M }),
    stuff("Fur", 150, 108, 74, Material { preset: 6, pattern: 10, shine: 0.1, bump: 0.8, tint: 0.65, ..M }),
    stuff("Wood", 176, 122, 72, Material { preset: 7, pattern: 5, shine: 0.3, bump: 0.35, tint: 0.55, ..M }),
    stuff("Stone", 140, 138, 134, Material { preset: 8, pattern: 9, shine: 0.12, bump: 0.95, tint: 0.55, ..M }),
    stuff("Steel", 186, 190, 196, Material { preset: 9, pattern: 6, shine: 0.7, metal: 1.0, bump: 0.12, tint: 0.2, ..M }),
    stuff("Gold", 250, 196, 82, Material { preset: 10, pattern: 0, shine: 0.78, metal: 1.0, ..M }),
    stuff("Hammered", 196, 120, 72, Material { preset: 11, pattern: 7, shine: 0.7, metal: 1.0, bump: 0.8, tint: 0.2, ..M }),
    stuff("Rust", 156, 88, 52, Material { preset: 12, pattern: 8, shine: 0.3, metal: 0.55, bump: 0.6, tint: 0.7, ..M }),
    stuff("Skin", 238, 184, 152, Material { preset: 13, pattern: 1, shine: 0.42, bump: 0.05, tint: 0.06, ..M }),
    stuff("Slime", 122, 206, 92, Material { preset: 14, pattern: 0, shine: 0.95, raise: 0.6, ..M }),
    stuff("Glow", 122, 236, 222, Material { preset: 15, pattern: 0, shine: 0.3, glow: 1.0, ..M }),
    stuff("Matte", 196, 190, 180, Material { preset: 16, shine: 0.02, ..M }),
];

/// A muted set that sits well together on small, plain models.
pub const PALETTE: [[u8; 3]; 24] = [
    [250, 246, 236], [214, 206, 192], [150, 142, 134], [88, 84, 86], [40, 38, 46], [18, 18, 24],
    [232, 78, 62], [244, 132, 70], [252, 190, 82], [250, 226, 138], [186, 206, 96], [98, 168, 92],
    [48, 118, 102], [82, 186, 178], [120, 204, 232], [64, 134, 206], [56, 78, 154], [104, 76, 156],
    [176, 98, 172], [232, 134, 164], [246, 190, 176], [214, 148, 112], [150, 92, 64], [92, 56, 48],
];

/// Repeating pictures, drawn when first shown. 128 pixels a side, dark on light, seamless.
pub const PATTERNS: [&str; 12] = ["Dots", "Stripes", "Checks", "Plaid", "Scales", "Bricks", "Zigzag", "Stars", "Hearts", "Camouflage", "Waves", "Triangles"];
pub fn pattern(i: usize) -> (u32, u32, Vec<u8>) {
    const N: i32 = 128;
    // Four looks per pixel, for smooth edges.
    let mut out = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N { for x in 0..N {
        let mut s = 0.0;
        for (a, b) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] { s += tone(i, (x as f32 + a) / N as f32, (y as f32 + b) / N as f32); }
        let v = (s / 4.0 * 255.0) as u8;
        out.extend_from_slice(&[v, v, v, 255]);
    } }
    (N as u32, N as u32, out)
}
fn tone(i: usize, x: f32, y: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let near = |x: f32, y: f32, cx: f32, cy: f32| { let d = |a: f32, b: f32| { let d = (a - b).abs(); d.min(1.0 - d) }; (d(x, cx).powi(2) + d(y, cy).powi(2)).sqrt() };
    let pick = |b: bool| if b { 1.0 } else { 0.0 };
    match i {
        0 => pick(near(x, y, 0.25, 0.25) < 0.14 || near(x, y, 0.75, 0.75) < 0.14),
        1 => pick((x + y).fract() * 2.0 % 1.0 < 0.5),
        2 => pick(((x * 2.0) as i32 + (y * 2.0) as i32) % 2 == 0),
        3 => { let b = |v: f32| -> f32 { if v < 0.36 { 0.42 } else if (0.46..0.5).contains(&v) || (0.86..0.9).contains(&v) { 0.3 } else { 0.0 } }; (1.0f32 - b(x) - b(y)).max(0.0) }
        4 => { let mut v = 0.35; for r in (-1..=4).rev() { let (cy, off) = (r as f32 * 0.25, if r & 1 == 0 { 0.0 } else { 0.125 }); let cx = ((x - off) / 0.25).floor() * 0.25 + 0.125 + off; let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt(); if d < 0.128 + 0.045 && y >= cy - 0.02 { v = if d > 0.15 { 0.05 } else { 0.45 + 0.55 * (1.0 - (y - cy).max(0.0) / 0.17) }; } } v }
        5 => { let r = (y * 4.0) as i32; let (u, w) = ((x * 2.0 + if r & 1 == 0 { 0.0 } else { 0.5 }).fract(), (y * 4.0).fract()); pick(u > 0.045 && u < 0.955 && w > 0.09 && w < 0.91) }
        6 => { let z = ((x * 4.0).fract() - 0.5).abs() * 0.25; pick(((y + z) * 4.0).fract() < 0.5) }
        7 => { let star = |cx: f32, cy: f32, r: f32| { let (dx, dy) = (x - cx, y - cy); let d = (dx * dx + dy * dy).sqrt(); let a = (dx.atan2(-dy) + TAU + PI / 5.0) % (TAU / 5.0) - PI / 5.0; let k = r * 0.42 / (a.abs() + 0.3).sin().max(0.3) * 0.62; d < k.min(r) }; pick(star(0.27, 0.27, 0.2) || star(0.75, 0.74, 0.14)) }
        8 => { let heart = |cx: f32, cy: f32, s: f32| { let (a, b) = ((x - cx) / s, -(y - cy) / s); let k = a * a + b * b - 1.0; k * k * k - a * a * b * b * b < 0.0 }; pick(heart(0.27, 0.27, 0.13) || heart(0.75, 0.76, 0.1)) }
        9 => { let w = |fx: f32, fy: f32, p: f32| (TAU * (fx * x + fy * y) + p).sin(); let a = w(1.0, 1.0, 0.0) + w(2.0, -1.0, 1.3) + w(-1.0, 2.0, 4.1) + 0.7 * w(3.0, 1.0, 2.2); let b = w(1.0, -2.0, 0.4) + w(2.0, 2.0, 2.7) + w(-1.0, 1.0, 5.0) + 0.6 * w(1.0, 3.0, 1.0); if a > 0.9 { 0.1 } else if b > 0.7 { 0.45 } else if a < -1.3 { 0.75 } else { 1.0 } }
        10 => { let z = (TAU * x * 2.0).sin() * 0.045; pick(((y + z + 1.0) * 5.0).fract() < 0.5) }
        _ => { let r = (y * 4.0).fract(); let k = ((x * 4.0 + if (y * 4.0) as i32 & 1 == 0 { 0.0 } else { 0.5 }).fract() - 0.5).abs() * 2.0; pick(k < r) }
    }
}

pub const STICKERS: [&str; 18] = ["Round eye", "Sleepy eye", "Angry eye", "Happy eye", "Dizzy eye", "Dot eye", "Smile", "Big grin", "Frown", "Shocked", "Tongue out", "Moustache", "Blush", "Eyebrow", "Star", "Heart", "Bolt", "Plaster"];
/// Stickers are shapes, so they stay sharp at any size.
pub fn sticker(i: usize) -> Vec<Shape> {
    const INK: [f32; 3] = [0.10, 0.09, 0.13];
    const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
    const RED: [f32; 3] = [0.86, 0.26, 0.28];
    const PINK: [f32; 3] = [0.96, 0.55, 0.60];
    let el = |x: f32, y: f32, w: f32, h: f32, f: [f32; 3]| Shape { c: [x, y], half: [w, h], ..Shape::new(Geo::Ellipse, Some(f), None, 0.0) };
    let ring = |x: f32, y: f32, w: f32, h: f32, f: [f32; 3], lw: f32| Shape { c: [x, y], half: [w, h], ..Shape::new(Geo::Ellipse, Some(f), Some(INK), lw) };
    let curve = |pts: &[([f32; 2], [f32; 2], [f32; 2])], closed: bool, fill: Option<[f32; 3]>, line: Option<[f32; 3]>, w: f32| { let mut s = Shape::new(Geo::Path { nodes: pts.iter().map(|(p, a, b)| Node { p: *p, a: *a, b: *b }).collect(), closed }, fill, line, w); s.fit(); s };
    const Z: [f32; 2] = [0.0, 0.0];
    let poly = |pts: &[[f32; 2]], fill: Option<[f32; 3]>, line: Option<[f32; 3]>, w: f32| { let mut s = Shape::new(Geo::Path { nodes: pts.iter().map(|p| Node { p: *p, a: Z, b: Z }).collect(), closed: true }, fill, line, w); s.fit(); s };
    match i {
        0 => vec![ring(50.0, 50.0, 40.0, 42.0, WHITE, 6.0), el(54.0, 52.0, 21.0, 23.0, INK), el(61.0, 43.0, 7.5, 7.5, WHITE)],
        1 => vec![ring(50.0, 50.0, 40.0, 40.0, WHITE, 6.0), el(50.0, 60.0, 19.0, 17.0, INK), curve(&[([9.0, 52.0], Z, [4.0, -30.0]), ([50.0, 8.0], [-24.0, 0.0], [24.0, 0.0]), ([91.0, 52.0], [-4.0, -30.0], Z)], true, Some([0.62, 0.55, 0.72]), Some(INK), 6.0), el(57.0, 57.0, 5.0, 4.0, WHITE)],
        2 => vec![ring(50.0, 54.0, 38.0, 38.0, WHITE, 6.0), el(54.0, 58.0, 16.0, 17.0, INK), poly(&[[2.0, 16.0], [98.0, 44.0], [96.0, 6.0], [10.0, -4.0]], Some(INK), None, 0.0)],
        3 => vec![curve(&[([10.0, 62.0], Z, [10.0, -44.0]), ([90.0, 62.0], [-10.0, -44.0], Z)], false, None, Some(INK), 14.0)],
        4 => vec![ring(50.0, 50.0, 40.0, 40.0, WHITE, 6.0), curve(&[([52.0, 50.0], Z, [10.0, -6.0]), ([44.0, 62.0], [16.0, 0.0], [-16.0, 0.0]), ([40.0, 36.0], [-14.0, 10.0], [14.0, -10.0]), ([72.0, 52.0], [2.0, -20.0], [-2.0, 22.0]), ([40.0, 76.0], [16.0, 4.0], Z)], false, None, Some(INK), 6.0)],
        5 => vec![el(50.0, 50.0, 26.0, 32.0, INK), el(59.0, 37.0, 7.0, 8.0, WHITE)],
        6 => vec![curve(&[([8.0, 34.0], Z, [16.0, 44.0]), ([92.0, 34.0], [-16.0, 44.0], Z)], false, None, Some(INK), 9.0)],
        7 => vec![curve(&[([8.0, 28.0], Z, [26.0, 8.0]), ([92.0, 28.0], [-26.0, 8.0], [2.0, 66.0]), ([8.0, 28.0], [-2.0, 66.0], Z)], true, Some(INK), Some(INK), 6.0), curve(&[([16.0, 34.0], Z, [22.0, 6.0]), ([84.0, 34.0], [-22.0, 6.0], [-2.0, 14.0]), ([18.0, 46.0], [22.0, 8.0], Z)], true, Some(WHITE), None, 0.0), el(50.0, 72.0, 19.0, 9.0, RED)],
        8 => vec![curve(&[([12.0, 66.0], Z, [16.0, -40.0]), ([88.0, 66.0], [-16.0, -40.0], Z)], false, None, Some(INK), 9.0)],
        9 => vec![ring(50.0, 50.0, 24.0, 32.0, [0.34, 0.12, 0.18], 7.0), el(50.0, 68.0, 14.0, 9.0, RED)],
        10 => vec![curve(&[([8.0, 30.0], Z, [16.0, 34.0]), ([92.0, 30.0], [-16.0, 34.0], Z)], false, None, Some(INK), 8.0), curve(&[([42.0, 53.0], Z, [-3.0, 44.0]), ([80.0, 48.0], [6.0, 46.0], Z)], true, Some(PINK), Some(INK), 6.0)],
        11 => vec![curve(&[([50.0, 40.0], [-6.0, -14.0], [6.0, -14.0]), ([96.0, 40.0], [-22.0, 4.0], [-6.0, 28.0]), ([50.0, 54.0], [22.0, 14.0], [-22.0, 14.0]), ([4.0, 40.0], [6.0, 28.0], [22.0, 4.0])], true, Some([0.24, 0.14, 0.11]), None, 0.0)],
        12 => { let mut e = el(50.0, 50.0, 42.0, 26.0, PINK); e.alpha = 0.6; vec![e] }
        13 => vec![curve(&[([6.0, 62.0], Z, [20.0, -38.0]), ([94.0, 42.0], [-24.0, -22.0], [-26.0, 2.0]), ([6.0, 62.0], [26.0, -12.0], Z)], true, Some(INK), Some(INK), 5.0)],
        14 => vec![Shape { c: [50.0, 52.0], half: [44.0, 44.0], ..Shape::new(Geo::Poly { sides: 5, inner: 0.5 }, Some([0.99, 0.80, 0.28]), Some(INK), 6.0) }],
        15 => vec![curve(&[([50.0, 88.0], Z, [-20.0, -18.0]), ([8.0, 36.0], [0.0, 24.0], [0.0, -30.0]), ([50.0, 30.0], [-6.0, -24.0], [6.0, -24.0]), ([92.0, 36.0], [0.0, -30.0], [0.0, 24.0]), ([50.0, 88.0], [20.0, -18.0], Z)], true, Some(RED), Some(INK), 6.0)],
        16 => vec![poly(&[[58.0, 4.0], [18.0, 56.0], [44.0, 56.0], [36.0, 96.0], [82.0, 38.0], [54.0, 38.0]], Some([0.99, 0.80, 0.28]), Some(INK), 6.0)],
        _ => { let r = |w: f32, h: f32, f: [f32; 3], l| Shape { c: [50.0, 50.0], half: [w, h], angle: -0.5, ..Shape::new(Geo::Rect { round: h.min(16.0) }, Some(f), l, 5.0) }; let mut v = vec![r(46.0, 17.0, [0.93, 0.74, 0.58], Some(INK)), r(15.0, 14.0, [0.98, 0.86, 0.74], None)]; for (x, y) in [(44.0, 46.0), (54.0, 41.0), (46.0, 58.0), (57.0, 53.0)] { v.push(el(x, y, 2.2, 2.2, [0.72, 0.52, 0.40])); } v }
    }
}

/// A little ball of a material, for choosing one.
pub fn ball(i: usize, n: usize) -> Vec<u8> {
    use glam::Vec3;
    let s = &STUFF[i];
    let m = s.mat;
    let base = Vec3::from(s.color);
    let hash = |x: i32, y: i32| { let h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177); ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0 };
    let noise = |x: f32, y: f32| { let (a, b) = (x.floor(), y.floor()); let (u, v) = (x - a, y - b); let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v)); let (a, b) = (a as i32, b as i32); let l = |p: f32, q: f32, k: f32| p + (q - p) * k; l(l(hash(a, b), hash(a + 1, b), u), l(hash(a, b + 1), hash(a + 1, b + 1), u), v) };
    let high = |x: f32, y: f32| -> f32 { match m.pattern {
        1 => noise(x * 40.0, y * 40.0), 2 => { let (u, v) = (x * 13.0, y * 13.0); if (u.floor() + v.floor()) as i32 & 1 == 0 { (u.fract().abs() * std::f32::consts::PI).sin() } else { (v.fract().abs() * std::f32::consts::PI).sin() } }
        3 => { let u = (x * 7.0).fract().abs(); ((y * 9.0 + (u - 0.5).abs() * 1.2) * std::f32::consts::TAU).sin() * 0.5 + 0.5 }
        4 => (noise(x * 9.0, y * 9.0) * 0.6 + noise(x * 21.0, y * 21.0) * 0.4 - 0.5).abs() * 2.4, 5 => ((x * 5.0 + noise(x * 2.0, y * 9.0) * 1.6) * std::f32::consts::TAU).sin() * 0.5 + 0.5,
        6 => noise(x * 3.0, y * 70.0), 7 => { let (u, v) = (x * 5.0, y * 5.0); let mut d = 9.0f32; for a in -1..2 { for b in -1..2 { let (p, q) = (u.floor() as i32 + a, v.floor() as i32 + b); let (dx, dy) = (p as f32 + hash(p, q) - u, q as f32 + hash(q, p) - v); d = d.min((dx * dx + dy * dy).sqrt()); } } d.min(1.0) }
        8 => noise(x * 6.0, y * 6.0) * 0.6 + noise(x * 17.0, y * 17.0) * 0.4, 9 => noise(x * 5.0, y * 5.0) * 0.55 + noise(x * 12.0, y * 12.0) * 0.45, 10 => noise(x * 26.0, y * 6.0 + noise(x * 5.0, y * 5.0) * 2.0), _ => 0.5 } };
    let light = Vec3::new(-0.45, 0.65, 0.62).normalize();
    let mut out = vec![0u8; n * n * 4];
    for y in 0..n { for x in 0..n {
        let (u, v) = ((x as f32 + 0.5) / n as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / n as f32 * 2.0);
        let r = (u * u + v * v).sqrt() / 0.97;
        let edge = ((1.0 - r) * n as f32 * 0.5 + 0.5).clamp(0.0, 1.0);
        if edge <= 0.0 { continue; }
        let z = (1.0 - (r * r).min(1.0)).sqrt();
        // The pattern wraps around the ball a little.
        let (px, py) = (u * (1.0 + 0.35 * (1.0 - z)) + 7.3, v * (1.0 + 0.35 * (1.0 - z)) + 3.1);
        let e = 0.02;
        let h = high(px, py);
        let k = m.bump * 0.55;
        let nn = (Vec3::new(u, v, z) - Vec3::new((high(px + e, py) - h) / e, (high(px, py + e) - h) / e, 0.0) * k * 0.16).normalize();
        let col = base.powf(2.2) * (1.0 + (h - 0.5) * m.tint * 1.3);
        let d = nn.dot(light).max(0.0);
        let half = (light + Vec3::Z).normalize();
        let sharp = 2f32.powf(2.0 + m.shine * 8.5);
        let spec = nn.dot(half).max(0.0).powf(sharp) * (0.06 + m.shine * m.shine * 1.5);
        let rf = nn * (2.0 * nn.z) - Vec3::Z;
        // A simple room to mirror: bright above, dark at the horizon.
        let room = { let t = rf.y; let sky = 0.35 + 0.75 * (t.max(0.0)).powf(0.6); let floor = 0.10 + 0.2 * (-t).max(0.0); let w = ((t + 0.08) / (0.10 + (1.0 - m.shine) * 0.9)).clamp(0.0, 1.0); floor + (sky - floor) * w };
        let fresnel = 0.04 + 0.5 * (1.0 - nn.z.max(0.0)).powi(4) * m.shine;
        let plain = col * (0.16 + 0.95 * d + 0.12 * nn.y.max(0.0)) + Vec3::splat(room * fresnel * m.shine + spec);
        let metal = col * room * 1.15 + (col * 0.5 + 0.5) * spec * 1.3;
        let mut c = plain.lerp(metal, m.metal) + col * m.glow * 0.95;
        c = c / (Vec3::ONE + c * 0.18);
        let c = c.max(Vec3::ZERO).powf(1.0 / 2.2).min(Vec3::ONE) * 255.0;
        out[(y * n + x) * 4..][..4].copy_from_slice(&[c.x as u8, c.y as u8, c.z as u8, (edge * 255.0) as u8]);
    } }
    out
}
