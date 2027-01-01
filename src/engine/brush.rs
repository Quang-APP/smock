//! Brushes, and how a hand's movement becomes a row of marks.
use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u32)]
pub enum Tip {
    Round = 0, Pixel = 1, Chalk = 2, Bristle = 3, Flat = 4, Spray = 5, Pencil = 6, Dry = 7,
    // The mask of these says how deep a pixel lies inside the stroke; the look is made from it in commit.wgsl.
    Water = 8, Neon = 9, Bolt = 10, Edge = 11,
    // Marks that are little pictures, drawn in stamps.wgsl.
    Hair = 12, Fur = 13, Hatch = 14, Grass = 15, Leaf = 16, Vine = 17, Pine = 18, Flower = 19, Cloud = 20, Rock = 21, Pebble = 22,
    Smoke = 23, Flame = 24, Spark = 25, Bubble = 26, Splat = 27, Dot = 28, Stitch = 29, Rope = 30, Chain = 31, Sponge = 32,
}

/// Which way a mark looks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { /// Along the stroke.
    Along, /// As it grows, whatever way the hand goes.
    Up, /// Any way round.
    Any }

impl Tip {
    /// Marks that lie on top of one another, each with its own tone.
    pub fn stamped(self) -> bool { self as u32 >= Tip::Hair as u32 }
    /// How the stroke's mask becomes paint: as it is, with tones, or one of the looks made from its depth.
    pub fn look(self) -> u32 { match self { Tip::Water => 2, Tip::Neon | Tip::Bolt => 3, Tip::Edge => 4, t if t.stamped() => 1, _ => 0 } }
    pub fn way(self) -> Way {
        match self {
            Tip::Grass | Tip::Cloud | Tip::Flame | Tip::Rock | Tip::Pebble | Tip::Bubble | Tip::Smoke | Tip::Spark | Tip::Flower | Tip::Hatch => Way::Up,
            Tip::Leaf | Tip::Splat | Tip::Sponge => Way::Any,
            _ => Way::Along,
        }
    }
    /// A mark may be mirrored at random, so that no two look the same.
    pub fn flips(self) -> bool { self.stamped() && !matches!(self, Tip::Hair | Tip::Stitch | Tip::Rope | Tip::Chain | Tip::Dot | Tip::Vine | Tip::Hatch) }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Brush {
    pub tip: Tip,
    /// Width in pixels.
    pub size: f32,
    pub opacity: f32,
    /// How much one mark leaves. Below 1 paint builds up while the pen goes over the same place.
    pub flow: f32,
    pub hard: f32,
    /// Distance between marks, as a part of the width.
    pub spacing: f32,
    /// Width at the lightest touch, as a part of the full width. 1 = pressure does not change it.
    pub thin: f32,
    /// Strength at the lightest touch. 1 = pressure does not change it.
    pub faint: f32,
    /// Marks add up instead of joining into one even stroke.
    pub build: bool,
    pub grain: f32,
    /// How much the line is steadied, 0 to 1.
    pub steady: f32,
    /// How far marks stray from the line, as a part of the width.
    #[serde(default)] pub stray: f32,
    /// How much smaller some marks are than others.
    #[serde(default)] pub uneven: f32,
    /// How far marks turn at random; 1 = any way round.
    #[serde(default)] pub twist: f32,
    /// How much lighter and darker marks are than the colour.
    #[serde(default)] pub vary: f32,
}

impl Brush {
    pub const fn new(tip: Tip, size: f32) -> Self { Self { tip, size, opacity: 1.0, flow: 1.0, hard: 0.95, spacing: 0.06, thin: 1.0, faint: 1.0, build: false, grain: 0.0, steady: 0.35, stray: 0.0, uneven: 0.0, twist: 0.0, vary: 0.0 } }
    pub fn radius(&self, pressure: f32) -> f32 {
        if self.tip == Tip::Pixel {
            let d = (self.size * (self.thin + (1.0 - self.thin) * pressure)).round().max(1.0);
            return d * 0.5;
        }
        (self.size * 0.5 * (self.thin + (1.0 - self.thin) * pressure)).max(0.25)
    }
    pub fn strength(&self, pressure: f32) -> f32 { self.flow * (self.faint + (1.0 - self.faint) * pressure) }
    pub fn step(&self, r: f32) -> f32 { if self.tip == Tip::Pixel { 1.0 } else { (r * 2.0 * self.spacing).max(0.35) } }
}

/// One report of the pen: place on the screen, pressure 0 to 1, time in seconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Touch { pub at: Vec2, pub p: f32, pub t: f64 }

/// Makes a smooth line from the pen's reports.
#[derive(Clone, Debug)]
pub struct Path {
    steady: f32,
    raw: Touch,
    now: Touch,
    /// The point before `now` and the middle between the two, where the drawn curve has arrived.
    prev: Touch,
    mid: Touch,
    left: f32,
    pub started: bool,
}

fn mix(a: Touch, b: Touch, k: f32) -> Touch { Touch { at: a.at.lerp(b.at, k), p: a.p + (b.p - a.p) * k, t: a.t + (b.t - a.t) * k as f64 } }

impl Path {
    pub fn new(steady: f32) -> Self { Self { steady, raw: Touch::default(), now: Touch::default(), prev: Touch::default(), mid: Touch::default(), left: 0.0, started: false } }
    pub fn last(&self) -> Vec2 { self.now.at }

    /// Takes a report; `mark` gets every place where a mark belongs and answers how far the next one is.
    pub fn add(&mut self, t: Touch, mark: &mut dyn FnMut(Touch) -> f32) {
        if !self.started {
            self.started = true;
            (self.raw, self.now, self.prev, self.mid) = (t, t, t, t);
            self.left = mark(t);
            return;
        }
        if t.at.distance_squared(self.raw.at) < 0.01 && (t.p - self.raw.p).abs() < 0.004 { return; }
        // Follow more slowly the steadier the line should be; the same at any report rate.
        let dt = (t.t - self.raw.t).clamp(0.0005, 0.05) as f32;
        let k = if self.steady <= 0.0 { 1.0 } else { 1.0 - (-dt / (self.steady * self.steady * 0.12)).exp() };
        self.raw = t;
        let now = Touch { at: self.now.at.lerp(t.at, k), p: self.now.p + (t.p - self.now.p) * k.max(0.35), t: t.t };
        self.go(now, mark);
    }
    fn go(&mut self, now: Touch, mark: &mut dyn FnMut(Touch) -> f32) {
        self.prev = self.now;
        self.now = now;
        let end = mix(self.prev, self.now, 0.5);
        self.curve(self.mid, self.prev, end, mark);
        self.mid = end;
    }
    /// The rest of the line up to where the pen was lifted.
    pub fn end(&mut self, mark: &mut dyn FnMut(Touch) -> f32) {
        if !self.started { return; }
        let raw = Touch { p: self.now.p, ..self.raw };
        let steps = if self.raw.at.distance(self.now.at) > 1.0 { 4 } else { 1 };
        let from = self.now;
        for i in 1..=steps { self.go(mix(from, raw, i as f32 / steps as f32), mark); }
        let (a, b) = (self.mid, self.now);
        self.curve(a, mix(a, b, 0.5), b, mark);
    }
    /// A straight line from where the last mark was.
    pub fn line(&mut self, to: Touch, mark: &mut dyn FnMut(Touch) -> f32) {
        let a = self.now;
        self.curve(a, mix(a, to, 0.5), to, mark);
        (self.raw, self.now, self.prev, self.mid) = (to, to, to, to);
    }
    fn curve(&mut self, a: Touch, c: Touch, b: Touch, mark: &mut dyn FnMut(Touch) -> f32) {
        let len = a.at.distance(c.at) + c.at.distance(b.at);
        if len <= 0.0 { return; }
        let n = ((len / 1.5).ceil() as usize).clamp(1, 512);
        let mut p = a;
        for i in 1..=n {
            let k = i as f32 / n as f32;
            let q = mix(mix(a, c, k), mix(c, b, k), k);
            let d = p.at.distance(q.at);
            let mut done = 0.0;
            while self.left <= d - done {
                done += self.left;
                self.left = mark(mix(p, q, if d > 0.0 { done / d } else { 1.0 })).max(0.05);
            }
            self.left -= d - done;
            p = q;
        }
    }
}

/// The pixels a one-pixel line goes through, without doubled corners.
#[derive(Default, Clone, Debug)]
pub struct PixelLine { cells: Vec<(i32, i32)> }
impl PixelLine {
    /// Goes to a pixel. Answers the pixels that are sure now; the newest one waits, since the next
    /// step may show it to be a needless corner.
    pub fn to(&mut self, x: i32, y: i32, out: &mut Vec<(i32, i32)>) {
        let Some(&(px, py)) = self.cells.last() else { self.cells.push((x, y)); out.push((x, y)); return };
        let (dx, dy) = ((x - px).abs(), -(y - py).abs());
        let (sx, sy) = ((x - px).signum(), (y - py).signum());
        let (mut a, mut b, mut e) = (px, py, dx + dy);
        while (a, b) != (x, y) {
            let e2 = 2 * e;
            if e2 >= dy { e += dy; a += sx; }
            if e2 <= dx { e += dx; b += sy; }
            self.cells.push((a, b));
            let n = self.cells.len();
            if n >= 3 {
                let (p, c, q) = (self.cells[n - 3], self.cells[n - 2], self.cells[n - 1]);
                let corner = (p.0 - q.0).abs() == 1 && (p.1 - q.1).abs() == 1 && (c.0 == p.0 || c.1 == p.1) && (c.0 == q.0 || c.1 == q.1);
                if corner { self.cells.remove(n - 2); } else { out.push(c); }
            }
        }
        if self.cells.len() > 8 { let k = self.cells.len() - 4; self.cells.drain(..k); }
    }
    pub fn end(&mut self, out: &mut Vec<(i32, i32)>) { if let Some(c) = self.cells.last() { out.push(*c); } self.cells.clear(); }
}
