//! The painting engine: a picture of layers, brushes, history. It knows nothing of windows.
pub mod brush;
pub mod comp;
pub mod doc;
pub mod gradient;
pub mod parts;
pub mod pipes;
pub mod pool;

use crate::{crew, gpu::{Gpu, MASK, RGBA, TONED, pass, view}, mesh::Mesh, vector::{Going, Shape}};
use brush::{Way, Brush, Path, PixelLine, Tip, Touch};
use comp::Comp;
use doc::*;
use glam::{Mat3, Vec2, Vec3};
use pipes::{Cell, Pipes};
use pool::{Cel, Pool, TILE, TileRef};
use std::{collections::{HashMap, VecDeque}, rc::Rc, sync::Arc};
use wgpu::{BindingResource as R, TextureUsages as U};

/// Side of the work sheet, in tiles.
const SHEET: u32 = 8;

#[derive(Clone)]
pub struct Pattern { pub picture: Picture, pub scale: f32, pub angle: f32, /// Only light and dark come from the picture, the colour from the palette.
    pub tinted: bool }

/// What a stroke or a fill leaves behind.
#[derive(Clone)]
pub struct Ink { pub color: [f32; 3], pub pattern: Option<Pattern> }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Paint, Erase }

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Mirror { pub x: bool, pub y: bool, /// Turned copies around the pivot; 0 or 1 = none.
    pub turns: u32,
    /// Optional 2D pivot as fractions of the document dimensions. The model's X-plane stays unchanged.
    pub origin: Option<Vec2>,
}
impl Mirror {
    pub fn active(self) -> bool { self.x || self.y || self.turns > 1 }
    pub fn center(self, size: Vec2) -> Vec2 { self.origin.filter(|p| p.is_finite()).unwrap_or(Vec2::splat(0.5)).clamp(Vec2::ZERO, Vec2::ONE) * size }
    pub fn set_center(&mut self, size: Vec2, center: Vec2) {
        if !center.is_finite() || size.min_element() <= 0.0 { return; }
        let p = (center / size).clamp(Vec2::ZERO, Vec2::ONE);
        self.origin = (p != Vec2::splat(0.5)).then_some(p);
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Dab { x: f32, y: f32, r: f32, flow: f32, angle: f32, seed: f32, /// Lighter or darker, mirrored, which mark.
    extra: [f32; 3] }
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DabV { uv: [f32; 2], l: [f32; 3], d: [f32; 4], turn: [f32; 2], extra: [f32; 3] }
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DabU { size: [f32; 2], tip: u32, grain: f32, hard: f32, round: f32, pad: [f32; 2] }
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CommitU { ink: [f32; 4], size: [f32; 2], pat_scale: f32, pat_turn: f32, pat_size: [f32; 2], opacity: f32, mode: u32, sel: u32, pattern: u32, wrap: u32, look: u32, vary: f32, pad: [f32; 3] }

/// One mark of a brush that strews them: where it lies next to the line (x along the picture, y down it), and how.
#[derive(Clone, Copy)]
struct Mark { off: Vec2, r: f32, flow: f32, angle: f32, seed: f32, tone: f32, flip: bool, tip: Tip }

/// How the model is looked at while someone paints on it.
#[derive(Clone, Copy, Debug)]
pub struct Eye { pub pos: Vec3, /// Direction for a flat view; used when `ortho`.
    pub dir: Vec3, pub ortho: bool, /// Seen in a mirror.
    pub flip: bool }
impl Eye { pub fn from(&self, p: Vec3) -> Vec3 { if self.ortho { -self.dir } else { (self.pos - p).normalize_or_zero() } } }

struct Stroke {
    layer: u32,
    brush: Brush,
    ink: Ink,
    mode: u32,
    mirror: Mirror,
    path: Path,
    pixels: Vec<PixelLine>,
    base: Rc<Vec<Cel>>,
    fresh: HashMap<usize, TileRef>,
    flat: Vec<Dab>,
    /// Triangles to draw on the model, and which run of them may only touch which part of the picture.
    solid: Vec<DabV>,
    runs: Vec<(u32, u32, [u32; 4])>,
    touched: Vec<bool>,
    last: Option<Vec2>,
    angle: f32,
    count: u32,
    before: State,
    smear: Option<Smear>,
    any: bool,
    on_model: bool,
    /// How far along the stroke the last mark is, in pixels of the picture, and what comes next at which place.
    run: f32,
    next: f32,
    from: f32,
    gap: f32,
    /// Two strokes of the same brush strew differently.
    salt: u32,
    /// A brush that looks along its stroke has to wait until there is a direction.
    waits: Option<Touch>,
    bend: [f32; 2],
    was: Vec2,
}
impl Mark {
    fn extra(self, mirrored: bool) -> [f32; 3] { [self.tone, if self.flip != mirrored { -1.0 } else { 1.0 }, self.tip as u32 as f32] }
    fn dab(self, p: Vec2, x: CopyTurn) -> Dab { Dab { x: p.x, y: p.y, r: self.r, flow: self.flow, angle: x.angle(self.angle), seed: self.seed, extra: self.extra(x.x != x.y) } }
}
/// What a brush leaves at one place of its stroke, and how far the next place is. `None` while it is still
/// unknown which way the stroke goes.
fn strew(s: &mut Stroke, t: Touch, r: f32, flow: f32) -> Option<(Vec<Mark>, f32)> {
    use std::f32::consts::{PI, TAU};
    let b = s.brush;
    let way = b.tip.way();
    if way == Way::Along && s.last.is_none() { (s.last, s.waits) = (Some(t.at), Some(t)); return None; }
    (s.last, s.waits) = (Some(t.at), None);
    s.run += s.gap;
    let n = s.count;
    s.count += 1;
    let salt = s.salt;
    let rnd = |k: u32| { let mut h = (n.wrapping_mul(0x9E37_79B1)) ^ (k.wrapping_add(1).wrapping_mul(0x85EB_CA77)) ^ salt.wrapping_mul(0xC2B2_AE3D); h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D); h ^= h >> 12; h = h.wrapping_mul(0x297A_2D39); h ^= h >> 15; h as f32 / u32::MAX as f32 };
    let (dir, mut out) = (Vec2::from_angle(s.angle), vec![]);
    let side = dir.perp();
    let step = match b.tip {
        Tip::Vine => {
            let stem = (r * 0.085).max(0.6);
            let off = side * (s.run / (b.size * 0.65).max(1.0)).sin() * r * 0.14;
            out.push(Mark { off, r: stem, flow, angle: s.angle, seed: 0.0, tone: -0.55, flip: false, tip: Tip::Dot });
            if s.run >= s.next {
                s.next = s.run + r * (0.42 + 0.3 * rnd(0));
                s.bend[0] = if s.bend[0] > 0.0 { -1.0 } else { 1.0 };
                let (lr, a) = (r * 0.5 * (1.0 - b.uneven * rnd(1)), s.angle + s.bend[0] * (0.7 + 0.55 * rnd(2)));
                out.push(Mark { off: off + Vec2::from_angle(a) * lr * 0.96, r: lr, flow, angle: a, seed: rnd(3), tone: rnd(4) * 2.0 - 1.0, flip: s.bend[0] < 0.0, tip: Tip::Leaf });
            }
            (stem * 0.6).max(0.5)
        }
        Tip::Bolt => {
            let small = (r * 0.1).max(0.5);
            let mut dab = |off: Vec2, r: f32| out.push(Mark { off, r, flow: 1.0, angle: 0.0, seed: 0.0, tone: 0.0, flip: false, tip: Tip::Bolt });
            let way = |k: u32| (0.2 + 1.3 * rnd(k)) * r * 1.05;
            if s.run >= s.next {
                (s.from, s.next) = (s.next, s.next + r * (1.2 + 3.2 * rnd(0) * rnd(20)));
                let was = s.bend[1];
                s.bend = [was, if was > 0.0 { -way(1) } else { way(1) }];
                // Now and then a thinner arm leaves from the corner.
                if n > 0 && rnd(2) < 0.28 {
                    let out_ = if was > 0.0 { 1.0 } else { -1.0 };
                    let mut at = side * was; let mut a = s.angle + out_ * (0.5 + 0.5 * rnd(3));
                    let parts = 2 + (rnd(4) * 2.0) as u32;
                    for p in 0..parts {
                        let long = r * (0.9 + 1.2 * rnd(5 + p));
                        let mut gone = 0.0;
                        while gone < long { let w = r * 0.62 * (1.0 - 0.8 * (p as f32 + gone / long) / parts as f32); let d = (w * 0.14).max(0.4); gone += d; at += Vec2::from_angle(a) * d; dab(at, w); }
                        a += out_ * if p % 2 == 0 { -1.0 } else { 1.0 } * (0.5 + 0.7 * rnd(9 + p));
                    }
                }
            }
            let k = ((s.run - s.from) / (s.next - s.from).max(1e-3)).clamp(0.0, 1.0);
            let here = side * (s.bend[0] + (s.bend[1] - s.bend[0]) * k);
            // Where the bolt runs steeply the places lie far apart; fill in between.
            if n > 0 { let was = s.was - dir * s.gap; let m = (was.distance(here) / (r * 0.12).max(0.5)).ceil().min(200.0); for i in 1..m as u32 { dab(was.lerp(here, i as f32 / m), r); } }
            s.was = here;
            dab(here, r);
            small
        }
        tip => {
            let stray = (rnd(0).sqrt() * b.stray * r * 2.0, rnd(1) * TAU);
            let base = match way { Way::Along => s.angle, Way::Up => if tip == Tip::Hatch { -0.9 } else { 0.0 }, Way::Any => rnd(2) * TAU };
            let flip = tip.flips() && rnd(3) < 0.5;
            let angle = base + (rnd(4) - 0.5) * TAU * b.twist + if flip && way == Way::Up { PI } else { 0.0 };
            let seed = match tip { Tip::Chain => (n % 2) as f32, _ => rnd(5) };
            out.push(Mark { off: Vec2::from_angle(stray.1) * stray.0, r: r * (1.0 - b.uneven * rnd(6)), flow, angle, seed, tone: rnd(7) * 2.0 - 1.0, flip, tip });
            (r * 2.0 * b.spacing * if b.stray > 0.0 { 0.65 + 0.7 * rnd(8) } else { 1.0 }).max(0.5)
        }
    };
    s.gap = step;
    Some((out, step))
}
struct Smear { wet: wgpu::Texture, amount: f32, last: Option<Vec2>, marks: Vec<(Vec2, Vec2, f32, f32)>, laid: Vec<bool> }

struct Step { label: &'static str, state: State }

pub struct Engine {
    pub gpu: Arc<Gpu>,
    pub pool: Pool,
    pub pipes: Arc<Pipes>,
    pub comp: Comp,
    pub state: State,
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    stroke: Option<Stroke>,
    mask: Option<wgpu::Texture>,
    sheet: Option<wgpu::Texture>,
    score: Option<wgpu::Texture>,
    sel_tex: Option<(Rc<Selection>, wgpu::Texture)>,
    blank: wgpu::Texture,
    pics: HashMap<u64, wgpu::Texture>,
    /// Tiles only the history needs, waiting to leave the graphics card.
    cold: Vec<TileRef>,
    /// Counts up with every lasting change; the app compares it to know what is saved.
    pub edits: u64,
    /// Only this layer is shown, to see and mend what the others hide.
    pub peek: Option<u32>,
    pub mirror: Mirror,
    lift: Option<Lift>,
}

/// A part of a layer that is being moved, turned or stretched.
struct Lift { pieces: Vec<Piece>, /// All the layers that go along, empty ones too.
    layers: Vec<u32>, rect: [f32; 4], before: State, now: Going }
/// What is taken up from one layer.
struct Piece { layer: u32, rect: [f32; 4], what: Taken }
enum Taken { Paint { base: Rc<Vec<Cel>>, pic: wgpu::Texture }, Shapes(Rc<Vec<Shape>>), Sticker(Rc<Sticker>) }

pub const STEPS: usize = 300;

impl Engine {
    pub fn new(gpu: Arc<Gpu>, w: u32, h: u32) -> Self { let pipes = Arc::new(Pipes::new(&gpu)); Self::with(gpu, pipes, w, h) }
    pub fn with(gpu: Arc<Gpu>, pipes: Arc<Pipes>, w: u32, h: u32) -> Self {
        let blank = gpu.texture(1, 1, 1, 1, 1, RGBA, U::TEXTURE_BINDING | U::COPY_DST);
        gpu.write(&blank, 0, 0, 0, 1, 1, &[255; 4]);
        Self {
            pool: Pool::new(&gpu), pipes, comp: Comp::new(&gpu), state: State::new(w, h),
            undo: VecDeque::new(), redo: vec![], stroke: None, mask: None, sheet: None, score: None, sel_tex: None, blank, pics: HashMap::new(), cold: vec![], edits: 0, peek: None, mirror: Mirror::default(), lift: None, gpu,
        }
    }

    /// Starts over with another picture.
    pub fn load(&mut self, state: State) {
        self.state = state;
        self.peek = None;
        self.undo.clear(); self.redo.clear(); self.cold.clear();
        self.stroke = None; self.lift = None; self.mask = None; self.sel_tex = None; self.pics.clear();
        self.comp.forget();
        self.pool.shrink();
    }

    // ---- history ----

    pub fn can_undo(&self) -> Option<&'static str> { self.undo.back().map(|s| s.label) }
    pub fn can_redo(&self) -> Option<&'static str> { self.redo.last().map(|s| s.label) }
    /// The labels of everything done so far, and how many of them can be done again.
    pub fn steps(&self) -> (usize, usize) { (self.undo.len(), self.redo.len()) }

    /// Remembers how the picture was before a change that has just been made.
    pub fn did(&mut self, label: &'static str, before: State) {
        self.redo.clear();
        for (a, b) in before.layers.iter().filter_map(|a| Some((a, self.state.layers.iter().find(|b| b.id == a.id)?))).filter(|(a, b)| !Rc::ptr_eq(&a.cels, &b.cels) && a.cels.len() == b.cels.len()) {
            for (o, n) in a.cels.iter().zip(b.cels.iter()) { if !o.same(n) && let Cel::Full(t) = o { self.cold.push(t.clone()); } }
        }
        for a in before.layers.iter().filter(|a| self.state.layers.iter().all(|b| b.id != a.id || a.cels.len() != b.cels.len())) { for c in a.cels.iter() { if let Cel::Full(t) = c { self.cold.push(t.clone()); } } }
        self.undo.push_back(Step { label, state: before });
        if self.undo.len() > STEPS { self.undo.pop_front(); }
        self.edits += 1;
        self.keep_all();
    }
    /// Changes the picture with `f` as one step.
    pub fn change(&mut self, label: &'static str, f: impl FnOnce(&mut State)) {
        self.finish();
        let before = self.state.clone();
        f(&mut self.state);
        self.did(label, before);
    }
    /// Replaces the last step's result, so that dragging a slider is one step and not a hundred.
    pub fn adjust(&mut self, label: &'static str, again: bool, f: impl FnOnce(&mut State)) {
        self.finish();
        if again && self.undo.back().is_some_and(|s| s.label == label) && self.redo.is_empty() { f(&mut self.state); self.edits += 1; } else { self.change(label, f); }
    }
    pub fn undo(&mut self) -> Option<&'static str> {
        if self.lift.is_some() { self.drop_lift(false); return None; }
        self.finish();
        let s = self.undo.pop_back()?;
        let mesh = self.state.mesh.clone();
        self.redo.push(Step { label: s.label, state: std::mem::replace(&mut self.state, s.state) });
        let _ = mesh;
        self.edits += 1;
        self.cool(&self.redo.last().unwrap().state.clone());
        Some(s.label)
    }
    pub fn redo(&mut self) -> Option<&'static str> {
        self.finish();
        let s = self.redo.pop()?;
        self.undo.push_back(Step { label: s.label, state: std::mem::replace(&mut self.state, s.state) });
        self.edits += 1;
        self.cool(&self.undo.back().unwrap().state.clone());
        Some(s.label)
    }
    /// Tiles of `old` that the picture no longer shows can leave the card.
    fn cool(&mut self, old: &State) {
        for a in &old.layers {
            let now = self.state.layers.iter().find(|b| b.id == a.id && b.cels.len() == a.cels.len());
            for (i, c) in a.cels.iter().enumerate() { if let Cel::Full(t) = c && !now.is_some_and(|n| n.cels[i].same(c)) { self.cold.push(t.clone()); } }
        }
    }
    fn keep_all(&self) { for l in &self.state.layers { for c in l.cels.iter() { if let Cel::Full(t) = c { self.pool.keep(t); } } } }

    /// Work for quiet moments: copies of finished tiles, clearing up. Answers whether there is more.
    pub fn idle(&mut self) -> bool {
        if self.stroke.is_some() || self.lift.is_some() { return false; }
        self.pool.step(false);
        if !self.cold.is_empty() {
            let shown: std::collections::HashSet<*const pool::Tile> = self.state.layers.iter().flat_map(|l| l.cels.iter()).filter_map(|c| if let Cel::Full(t) = c { Some(Rc::as_ptr(t)) } else { None }).collect();
            let pool = &self.pool;
            self.cold.retain(|t| {
                // Held only by this list: gone from the history as well.
                if Rc::strong_count(t) == 1 || shown.contains(&Rc::as_ptr(t)) { return false; }
                if pool.put_away(t) { return false; }
                pool.keep(t);
                true
            });
            if self.cold.is_empty() { self.pool.shrink(); }
        }
        self.pool.busy()
    }
    /// Waits until every tile has its packed copy: before saving.
    pub fn settle(&mut self) { self.finish(); self.keep_all(); self.pool.step(true); }

    /// Ends whatever is under way.
    pub fn finish(&mut self) { if self.stroke.is_some() { self.stroke_end(); } if self.lift.is_some() { self.drop_lift(true); } }

    // ---- pixels ----

    pub fn update(&mut self) -> Vec<bool> {
        let Some(id) = self.peek.filter(|id| self.state.index(*id).is_some()) else { return self.comp.update(&self.pipes, &self.pool, &self.state) };
        // One layer alone, with what belongs to it. Only a way of looking: the picture itself stays whole.
        let mut s = self.state.clone();
        let i = s.index(id).unwrap();
        let last = i + s.layers[i + 1..].iter().take_while(|l| l.clip || l.mask_of.is_some()).count();
        for (k, l) in s.layers.iter_mut().enumerate() { let on = (i..=last).contains(&k) && (k == i || l.visible); if l.mask_of.is_none() && l.visible != on { Rc::make_mut(l).visible = on; } }
        self.comp.update(&self.pipes, &self.pool, &s)
    }

    fn sheet(&mut self) -> wgpu::Texture {
        let g = &self.gpu;
        self.sheet.get_or_insert_with(|| g.texture(SHEET * TILE, SHEET * TILE, 1, 1, 1, RGBA, U::RENDER_ATTACHMENT | U::COPY_SRC)).clone()
    }
    fn chosen(&mut self) -> Option<wgpu::Texture> {
        let s = self.state.sel.clone()?;
        if !self.sel_tex.as_ref().is_some_and(|(o, _)| Rc::ptr_eq(o, &s)) {
            let t = self.gpu.texture(s.w, s.h, 1, 1, 1, wgpu::TextureFormat::R8Unorm, U::TEXTURE_BINDING | U::COPY_DST);
            self.gpu.write(&t, 0, 0, 0, s.w, s.h, &s.px);
            self.sel_tex = Some((s, t));
        }
        self.sel_tex.as_ref().map(|(_, t)| t.clone())
    }
    /// The picked part as a texture, for showing its edge.
    pub fn selection_texture(&mut self) -> Option<wgpu::Texture> { self.chosen() }
    fn pic(&mut self, p: &Picture) -> wgpu::Texture {
        if let Some(t) = self.pics.get(&p.id) { return t.clone(); }
        let t = self.picture_texture(p.w, p.h, &p.px);
        self.pics.insert(p.id, t.clone());
        t
    }
    /// A picture as a premultiplied texture with smaller copies.
    pub fn picture_texture(&self, w: u32, h: u32, px: &[u8]) -> wgpu::Texture {
        let n = 32 - w.max(h).leading_zeros();
        let t = self.gpu.texture(w, h, 1, n, 1, RGBA, U::TEXTURE_BINDING | U::COPY_DST | U::COPY_SRC | U::RENDER_ATTACHMENT);
        let mut pre = px.to_vec();
        crew::rows(&mut pre, w as usize * 4, |_, row| for p in row.chunks_exact_mut(4) { let a = p[3] as u32; if a < 255 { for c in &mut p[..3] { *c = ((*c as u32 * a + 127) / 255) as u8; } } });
        self.gpu.write(&t, 0, 0, 0, w, h, &pre);
        let mut e = self.gpu.encoder();
        self.gpu.mips(&mut e, self.pipes.mip(), &t, [0, 0, w, h]);
        self.gpu.submit(e);
        t
    }

    /// Runs a tile program over `tiles`: old pixels from `base`, new ones into `fresh` tiles of `cels`.
    fn run(&mut self, tiles: &[usize], base: &[Cel], cels: &mut Vec<Cel>, fresh: &mut HashMap<usize, TileRef>, draw: impl Fn(&mut wgpu::RenderPass<'_>, u32)) -> () {
        let sheet = self.sheet();
        let cols = self.state.cols();
        self.comp.again.extend_from_slice(tiles);
        for part in tiles.chunks((SHEET * SHEET) as usize) {
            let cells: Vec<Cell> = part.iter().enumerate().map(|(n, &i)| Cell { cell: n as u32, at: [i as u32 % cols, i as u32 / cols], code: self.pool.code(&base[i]) }).collect();
            let to: Vec<u32> = part.iter().map(|&i| {
                let t = fresh.entry(i).or_insert_with(|| self.pool.fresh()).clone();
                let s = self.pool.slot(&t);
                cels[i] = Cel::Full(t);
                s
            }).collect();
            let vb = self.gpu.vertices(&cells);
            let mut e = self.gpu.encoder();
            {
                let v = view(&sheet);
                let mut p = pass(&mut e, &[(&v, Some([0.0; 4]))], None);
                p.set_vertex_buffer(0, vb.slice(..));
                draw(&mut p, cells.len() as u32);
            }
            let pool = self.pool.texture();
            for (n, s) in to.iter().enumerate() {
                let (x, y, z) = Pool::place(*s);
                e.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo { texture: &sheet, mip_level: 0, origin: wgpu::Origin3d { x: n as u32 % SHEET * TILE, y: n as u32 / SHEET * TILE, z: 0 }, aspect: wgpu::TextureAspect::All },
                    wgpu::TexelCopyTextureInfo { texture: &pool, mip_level: 0, origin: wgpu::Origin3d { x, y, z }, aspect: wgpu::TextureAspect::All },
                    wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 },
                );
            }
            self.gpu.submit(e);
        }
    }

    /// Ink through a mask into tiles. Mode: 0 paint, 1 erase, 2 only over existing paint, 3 keep only what is under the mask.
    #[allow(clippy::too_many_arguments)]
    fn ink(&mut self, mask: &wgpu::Texture, look: (u32, f32), ink: &Ink, opacity: f32, mode: u32, tiles: &[usize], base: &[Cel], cels: &mut Vec<Cel>, fresh: &mut HashMap<usize, TileRef>, use_sel: bool) {
        if tiles.is_empty() { return; }
        let sel = if use_sel { self.chosen() } else { None };
        let wrap = self.state.mesh.is_some();
        let pic = ink.pattern.as_ref().map(|p| self.pic(&p.picture));
        if pic.is_some() && wrap { self.comp.ready_place(&self.state, true); }
        // On a repeating picture a pattern has to fit a whole number of times.
        let (scale, size) = ink.pattern.as_ref().map_or((1.0, [1.0, 1.0]), |p| {
            let (w, h) = (p.picture.w as f32, p.picture.h as f32);
            if self.state.tiling && !wrap && p.angle == 0.0 {
                let fit = |full: f32, one: f32| full / (full / one).round().max(1.0);
                (p.scale, [fit(self.state.w as f32, w * p.scale) / p.scale, fit(self.state.h as f32, h * p.scale) / p.scale])
            } else { (p.scale, [w, h]) }
        });
        let u = CommitU { ink: [ink.color[0], ink.color[1], ink.color[2], 1.0], size: [self.state.w as f32, self.state.h as f32], pat_scale: scale, pat_turn: ink.pattern.as_ref().map_or(0.0, |p| p.angle), pat_size: size, opacity, mode, sel: sel.is_some() as u32, pattern: ink.pattern.as_ref().map_or(0, |p| 1 + p.tinted as u32), wrap: wrap as u32, look: look.0, vary: look.1, pad: [0.0; 3] };
        // Old tiles may have to come back to the card first, which can move the pool.
        for &i in tiles { self.pool.code(&base[i]); }
        for &i in tiles { let t = fresh.entry(i).or_insert_with(|| self.pool.fresh()).clone(); self.pool.slot(&t); }
        let g = self.gpu.clone();
        let blank = self.blank.clone();
        let (ub, v0, v1, v2, v3, v4) = (g.uniform(&[u]), self.pool.view(), view(mask), view(sel.as_ref().unwrap_or(&blank)), view(pic.as_ref().unwrap_or(&blank)), view(&self.comp.place));
        let layout = self.pipes.commit().get_bind_group_layout(0);
        let group = g.group(&layout, &[ub.as_entire_binding(), R::TextureView(&v0), R::TextureView(&v1), R::TextureView(&v2), R::TextureView(&v3), R::Sampler(&g.repeat), R::TextureView(&v4)]);
        let pipe = self.pipes.commit().clone();
        self.run(tiles, base, cels, fresh, |p, n| { p.set_pipeline(&pipe); p.set_bind_group(0, &group, &[]); p.draw(0..4, 0..n); });
    }

    /// The whole of a layer, straight colour, row by row.
    pub fn layer_pixels(&self, l: &Layer) -> Vec<u8> {
        let w = self.state.w as usize;
        let mut out = vec![0; w * self.state.h as usize * 4];
        // Those that are only on the card come all at once, not one by one.
        let mut wait = false;
        for c in l.cels.iter() { if let Cel::Full(t) = c && t.packed().is_none() { self.pool.keep(t); wait = true; } }
        if wait { self.pool.step(true); }
        enum From { None, One([u8; 4]), Many(Arc<[u8]>) }
        let from: Vec<From> = l.cels.iter().map(|c| match c { Cel::Empty => From::None, Cel::Solid(v) => From::One(*v), Cel::Full(t) => t.packed().map_or(From::None, From::Many) }).collect();
        let (cols, side) = (self.state.cols() as usize, TILE as usize);
        crew::each(out.chunks_mut(w * 4 * side).enumerate().collect(), |(row, band): (usize, &mut [u8])| for x in 0..cols {
            let x0 = x * side;
            let wide = side.min(w - x0) * 4;
            let lines = band.chunks_mut(w * 4).map(|l| &mut l[x0 * 4..x0 * 4 + wide]);
            match from.get(row * cols + x) {
                Some(From::One(v)) => for l in lines { for p in l.chunks_exact_mut(4) { p.copy_from_slice(v); } },
                Some(From::Many(b)) => if let Some(px) = pool::unpack(b, pool::BYTES) { for (l, p) in lines.zip(px.chunks(side * 4)) { l.copy_from_slice(&p[..wide]); } },
                _ => {}
            }
        });
        out
    }
    /// Tiles from a whole picture's pixels.
    pub fn cels_from(&self, px: &[u8]) -> Vec<Cel> { cels_from(&self.pool, &self.state, px) }
    /// The finished picture as it is seen.
    pub fn picture(&mut self) -> Vec<u8> { self.comp.export(&self.pipes, &self.pool, &self.state) }

    /// The colour at a pixel, if there is any.
    pub fn color_at(&mut self, x: i32, y: i32) -> Option<[f32; 3]> {
        if x < 0 || y < 0 || x >= self.state.w as i32 || y >= self.state.h as i32 { return None; }
        self.update();
        let c = self.gpu.read(&self.comp.color, 0, 0, x as u32, y as u32, 1, 1);
        (c[3] > 0).then(|| [0, 1, 2].map(|i| (c[i] as f32 / c[3] as f32).min(1.0)))
    }

    // ---- strokes ----

    /// Goes to a layer that can take paint; makes one if the current one holds shapes or a sticker.
    pub fn paintable(&mut self) -> u32 {
        match self.state.layer() {
            Some(l) if matches!(l.kind, Kind::Paint) => l.id,
            _ => { let n = self.state.layers.len() + 1; self.state.add(format!("Layer {n}")).id }
        }
    }

    pub fn stroking(&self) -> bool { self.stroke.is_some() }

    /// `smear`: drag existing paint along instead of laying new, 0 to 1.
    pub fn stroke_begin(&mut self, brush: Brush, ink: Ink, mode: Mode, smear: Option<f32>) {
        self.finish();
        if self.state.layer().is_some_and(|l| l.adjustment().is_some()) { return; }
        let before = self.state.clone();
        let layer = self.paintable();
        let l = self.state.layer().unwrap();
        let mode = match mode { Mode::Erase => 1, Mode::Paint if l.lock => 2, _ => 0 };
        let (w, h) = (self.state.w, self.state.h);
        let form = if brush.tip.stamped() { TONED } else { MASK };
        if self.mask.as_ref().is_none_or(|m| m.width() != w || m.height() != h || m.format() != form) {
            self.mask = Some(self.gpu.texture(w, h, 1, 1, 1, form, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING));
        }
        let mut e = self.gpu.encoder();
        { let v = view(self.mask.as_ref().unwrap()); pass(&mut e, &[(&v, Some([0.0; 4]))], None); }
        self.gpu.submit(e);
        let smear = smear.map(|amount| Smear {
            wet: self.gpu.texture(w, h, 1, 1, 1, wgpu::TextureFormat::Rgba16Float, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC),
            amount, last: None, marks: vec![], laid: vec![false; self.state.count()],
        });
        let base = self.state.layer().unwrap().cels.clone();
        self.stroke = Some(Stroke { layer, path: Path::new(brush.steady), brush, ink, mode, mirror: self.mirror, pixels: vec![], base, fresh: HashMap::new(), flat: vec![], solid: vec![], runs: vec![], touched: vec![false; self.state.count()], last: None, angle: 0.0, count: 0, before, smear, any: false, on_model: false, run: 0.0, next: 0.0, from: 0.0, gap: 0.0, salt: self.edits as u32 % 9973, waits: None, bend: [0.0; 2], was: Vec2::ZERO });
    }

    /// The hand moved, on the flat picture. Places are in pixels of the picture.
    pub fn stroke_flat(&mut self, touches: &[Touch]) {
        let Some(mut s) = self.stroke.take() else { return };
        let mut path = s.path.clone();
        for t in touches { path.add(*t, &mut |t| self.mark_flat(&mut s, t)); }
        s.path = path;
        self.stroke = Some(s);
    }
    /// A straight line to a place, as when Shift is held.
    pub fn stroke_line(&mut self, a: Touch, b: Touch) {
        let Some(mut s) = self.stroke.take() else { return };
        let mut path = Path::new(0.0);
        path.add(a, &mut |t| self.mark_flat(&mut s, t));
        path.line(b, &mut |t| self.mark_flat(&mut s, t));
        s.path = path;
        self.stroke = Some(s);
    }

    fn mark_flat(&self, s: &mut Stroke, t: Touch) -> f32 {
        let r = s.brush.radius(t.p);
        let step = s.brush.step(r);
        if let Some(l) = s.last && l.distance_squared(t.at) > 0.04 { s.angle = (t.at - l).to_angle(); }
        let c = if s.mirror.active() { s.mirror.center(Vec2::new(self.state.w as f32, self.state.h as f32)) } else { Vec2::ZERO };
        let flow = s.brush.strength(t.p);
        if let Some(sm) = &mut s.smear {
            if let Some(l) = sm.last {
                let d = t.at - l;
                copies(s.mirror, c, t.at, |_, p, x| sm.marks.push((p, x.vector(d), r, flow)));
            }
            sm.last = Some(t.at);
            return (r * 0.12).max(1.0);
        }
        if s.brush.tip.look() == 1 || s.brush.tip == Tip::Bolt {
            let Some((marks, step)) = strew(s, t, r, flow) else { return 1.0 };
            for m in &marks { copies(s.mirror, c, t.at + m.off, |_, p, x| self.put(s, m.dab(p, x))); }
            return step;
        }
        s.last = Some(t.at);
        copies(s.mirror, c, t.at, |n, p, x| self.lay(s, n, p, r, flow, |a| x.angle(a)));
        step
    }
    fn lay(&self, s: &mut Stroke, n: usize, p: Vec2, r: f32, flow: f32, turn: impl Fn(f32) -> f32) {
        if s.brush.tip == Tip::Pixel {
            let d = (r * 2.0).round();
            if d <= 1.0 {
                while s.pixels.len() <= n { s.pixels.push(PixelLine::default()); }
                let mut cells = vec![];
                s.pixels[n].to(p.x.floor() as i32, p.y.floor() as i32, &mut cells);
                for (x, y) in cells { self.put(s, Dab { x: x as f32 + 0.5, y: y as f32 + 0.5, r: 0.5, flow, angle: 0.0, seed: 0.0, extra: [0.0; 3] }); }
                return;
            }
            // Even widths sit on a corner of the grid, odd ones on the middle of a pixel.
            let q = if d as i32 % 2 == 0 { p.round() } else { p.floor() + 0.5 };
            self.put(s, Dab { x: q.x, y: q.y, r: d * 0.5 - 0.01, flow, angle: 0.0, seed: 0.0, extra: [0.0; 3] });
            return;
        }
        s.count += 1;
        let seed = (s.count as f32 * 0.618_034).fract();
        let angle = match s.brush.tip { Tip::Flat => turn(0.7), Tip::Spray => seed * std::f32::consts::TAU, _ => turn(s.angle) };
        let seed = if s.brush.tip == Tip::Bristle { 0.37 } else { seed };
        self.put(s, Dab { x: p.x, y: p.y, r, flow, angle, seed, extra: [0.0; 3] });
    }
    fn put(&self, s: &mut Stroke, d: Dab) {
        let (w, h) = (self.state.w as f32, self.state.h as f32);
        let e = d.r + 1.5;
        self.state.tiles_in([d.x - e, d.y - e, d.x + e, d.y + e], &mut s.touched);
        s.any = true;
        s.flat.push(d);
        if self.state.tiling {
            let xs = [0.0, if d.x - e < 0.0 { w } else if d.x + e > w { -w } else { 0.0 }];
            let ys = [0.0, if d.y - e < 0.0 { h } else if d.y + e > h { -h } else { 0.0 }];
            if xs[1] != 0.0 { s.flat.push(Dab { x: d.x + xs[1], ..d }); }
            if ys[1] != 0.0 { s.flat.push(Dab { y: d.y + ys[1], ..d }); }
            if xs[1] != 0.0 && ys[1] != 0.0 { s.flat.push(Dab { x: d.x + xs[1], y: d.y + ys[1], ..d }); }
        }
    }

    /// The hand moved, on the model. `touches` are places on the screen; `aim` finds what lies under one:
    /// triangle, place, and how wide one screen pixel is there. The brush keeps its width in pixels of the picture.
    pub fn stroke_model(&mut self, touches: &[Touch], eye: Eye, aim: &dyn Fn(Vec2) -> Option<(usize, Vec3, f32)>) {
        let Some(mut s) = self.stroke.take() else { return };
        let mut path = s.path.clone();
        for t in touches { path.add(*t, &mut |t| self.mark_model(&mut s, t, eye, aim)); }
        s.path = path;
        self.stroke = Some(s);
    }
    pub fn stroke_model_line(&mut self, a: Touch, b: Touch, eye: Eye, aim: &dyn Fn(Vec2) -> Option<(usize, Vec3, f32)>) {
        let Some(mut s) = self.stroke.take() else { return };
        let mut path = Path::new(0.0);
        path.add(a, &mut |t| self.mark_model(&mut s, t, eye, aim));
        path.line(b, &mut |t| self.mark_model(&mut s, t, eye, aim));
        s.path = path;
        self.stroke = Some(s);
    }
    fn mark_model(&self, s: &mut Stroke, t: Touch, eye: Eye, aim: &dyn Fn(Vec2) -> Option<(usize, Vec3, f32)>) -> f32 {
        let r = s.brush.radius(t.p);
        let step = s.brush.step(r);
        s.on_model = true;
        let Some(m) = self.state.mesh.clone() else { return step };
        let Some((tri, at, px)) = aim(t.at) else { s.last = None; if let Some(sm) = &mut s.smear { sm.last = None; } return step.max(1.0) };
        let size = Vec2::new(self.state.w as f32, self.state.h as f32);
        let k = m.typical(size);
        let on_screen = 1.0 / (k * px).max(1e-9);
        if let Some(sm) = &mut s.smear {
            // Drag within the flat picture; a jump to another piece of it starts anew.
            let uv = m.uv_at(tri, at) * size;
            if let Some(l) = sm.last && l.distance(uv) < r.max(4.0) * 2.0 { sm.marks.push((uv, uv - l, r, s.brush.strength(t.p))); }
            sm.last = Some(uv);
            return ((r * 0.12).max(1.0) * on_screen).max(0.5);
        }
        if let Some(l) = s.last && l.distance_squared(t.at) > 0.04 { s.angle = (t.at - l).to_angle(); }
        if s.brush.tip.look() == 1 || s.brush.tip == Tip::Bolt {
            // Distances along the stroke are counted on the picture, as everywhere else.
            let flow = s.brush.strength(t.p);
            let Some((marks, step)) = strew(s, t, r, flow) else { return 1.0 };
            for d in &marks { self.solid(s, &m, tri, at, d.r / k, d.flow, eye, Some(*d)); }
            if s.mirror.x {
                let c = m.middle();
                let flip = |p: Vec3| Vec3::new(2.0 * c - p.x, p.y, p.z);
                if let Some((tri, q, d)) = m.nearest(flip(at)) && d < r / k * 1.5 {
                    let e = Eye { pos: flip(eye.pos), dir: Vec3::new(-eye.dir.x, eye.dir.y, eye.dir.z), ortho: eye.ortho, flip: !eye.flip };
                    for d in &marks { self.solid(s, &m, tri, q, d.r / k, d.flow, e, Some(*d)); }
                }
            }
            return (step * on_screen).max(0.35);
        }
        s.last = Some(t.at);
        s.count += 1;
        let world = r / k;
        let step = (step * on_screen).max(0.35);
        let flow = s.brush.strength(t.p);
        self.solid(s, &m, tri, at, world, flow, eye, None);
        if s.mirror.x {
            let c = m.middle();
            let flip = |p: Vec3| Vec3::new(2.0 * c - p.x, p.y, p.z);
            if let Some((tri, q, d)) = m.nearest(flip(at)) && d < world * 1.5 {
                let e = Eye { pos: flip(eye.pos), dir: Vec3::new(-eye.dir.x, eye.dir.y, eye.dir.z), ortho: eye.ortho, flip: !eye.flip };
                self.solid(s, &m, tri, q, world, flow, e, None);
            }
        }
        step
    }
    #[allow(clippy::too_many_arguments)]
    fn solid(&self, s: &mut Stroke, m: &Mesh, tri: usize, at: Vec3, r: f32, flow: f32, eye: Eye, mark: Option<Mark>) {
        let size = Vec2::new(self.state.w as f32, self.state.h as f32);
        let k = m.density(tri, size);
        let n = m.face_normal(tri);
        let v = eye.from(at);
        let side = if n.dot(v) < 0.0 { -1.0 } else { 1.0 };
        let mut at = at;
        if s.brush.tip == Tip::Pixel {
            // Sit on the middle of a pixel, or on a corner for even widths.
            let uv = m.uv_at(tri, at) * size;
            let d = (r * k * 2.0).round() as i32;
            let q = if d % 2 == 0 { uv.round() } else { uv.floor() + 0.5 };
            at = m.pos_at(tri, q / size);
        }
        // Pixels sit on the picture's grid; every other tip keeps its bearing as seen on the screen,
        // so that a flat nib does not turn from face to face.
        let (t, b) = if s.brush.tip == Tip::Pixel { let t = m.tangent(tri); (t, n.cross(t)) } else {
            let (n, f) = (n * side, if eye.flip { -1.0 } else { 1.0 });
            let right = eye.dir.cross(Vec3::Y).normalize_or(Vec3::X) * f;
            let t = (right - n * n.dot(right)).normalize_or(m.tangent(tri));
            (t, n.cross(t) * f)
        };
        let seed = (s.count as f32 * 0.618_034).fract();
        let angle = match s.brush.tip { Tip::Flat => 0.7, Tip::Spray => seed * std::f32::consts::TAU, Tip::Pixel => 0.0, _ => s.angle };
        let seed = if s.brush.tip == Tip::Bristle { 0.37 } else { seed };
        let (angle, seed, extra) = mark.map_or((angle, seed, [0.0; 3]), |m| (m.angle, m.seed, m.extra(false)));
        // The mark lies beside the line.
        let at = mark.map_or(at, |m| at + (t * m.off.x - b * m.off.y) * (r / m.r.max(1e-6)));
        let turn = [angle.cos(), angle.sin()];
        let d = [r * k, flow, seed, 1.0];
        let reach = r * if s.brush.tip == Tip::Pixel { 1.5 } else { 1.0 } + 1.5 / k.max(1e-6);
        let mut loose = s.solid.len() as u32;
        let mut near = vec![];
        m.touch(at, reach, &mut near);
        for &i in &near {
            let i = i as usize;
            let fnorm = m.face_normal(i);
            let mid = m.corners(i)[0];
            if fnorm.dot(eye.from(mid)) * side <= 0.0 && i != tri { continue; }
            let uv = m.uv[i];
            let c = m.corners(i);
            // Where the mark can reach within this triangle's place in the picture.
            let rect = m.reach(i, at, reach, size);
            let Some(rect) = rect else { continue };
            self.state.tiles_in(rect, &mut s.touched);
            s.any = true;
            let start = s.solid.len() as u32;
            for j in 0..3 {
                let q = c[j] - at;
                s.solid.push(DabV { uv: (uv[j] * size).into(), l: (Vec3::new(q.dot(t), -q.dot(b), q.dot(n)) * k).into(), d, turn, extra });
            }
            let area = ((uv[1] - uv[0]) * size).perp_dot((uv[2] - uv[0]) * size).abs() * 0.5;
            let part = (rect[2] - rect[0]) * (rect[3] - rect[1]);
            if area > part * 3.0 && area > 4096.0 {
                if start > loose { s.runs.push((loose, start, [0, 0, self.state.w, self.state.h])); }
                let x0 = rect[0].max(0.0) as u32; let y0 = rect[1].max(0.0) as u32;
                let x1 = (rect[2].ceil().max(0.0) as u32).min(self.state.w); let y1 = (rect[3].ceil().max(0.0) as u32).min(self.state.h);
                if x1 > x0 && y1 > y0 { s.runs.push((start, start + 3, [x0, y0, x1, y1])); }
                loose = start + 3;
            }
        }
        let end = s.solid.len() as u32;
        if end > loose {
            // Join with the run before if that one is loose too.
            match s.runs.last_mut() { Some(r) if r.1 == loose && r.2 == [0, 0, self.state.w, self.state.h] => r.1 = end, _ => s.runs.push((loose, end, [0, 0, self.state.w, self.state.h])) }
        }
    }

    /// Draws what the hand did since the last time. Once a frame is enough.
    pub fn stroke_flush(&mut self) {
        let Some(mut s) = self.stroke.take() else { return };
        if s.smear.is_some() { self.smear_flush(&mut s); self.stroke = Some(s); return; }
        if s.flat.is_empty() && s.solid.is_empty() { self.stroke = Some(s); return; }
        let mask = self.mask.clone().unwrap();
        let u = self.gpu.uniform(&[DabU { size: [self.state.w as f32, self.state.h as f32], tip: s.brush.tip as u32, grain: s.brush.grain, hard: s.brush.hard, round: 0.0, pad: [0.0; 2] }]);
        let mut e = self.gpu.encoder();
        {
            let v = view(&mask);
            let g = &self.gpu;
            let mut p = pass(&mut e, &[(&v, None)], None);
            if !s.flat.is_empty() {
                let pipe = if s.brush.tip.stamped() { self.pipes.dab_over() } else if s.brush.build && s.brush.tip.look() == 0 { self.pipes.dab_add() } else { self.pipes.dab_max() };
                p.set_pipeline(pipe);
                p.set_bind_group(0, &g.group(&pipe.get_bind_group_layout(0), &[u.as_entire_binding()]), &[]);
                p.set_vertex_buffer(0, g.vertices(&s.flat).slice(..));
                p.draw(0..4, 0..s.flat.len() as u32);
            }
            if !s.solid.is_empty() {
                let pipe = if s.brush.tip.stamped() { self.pipes.model_over() } else if s.brush.build && s.brush.tip.look() == 0 { self.pipes.model_add() } else { self.pipes.model_max() };
                p.set_pipeline(pipe);
                p.set_bind_group(0, &g.group(&pipe.get_bind_group_layout(0), &[u.as_entire_binding()]), &[]);
                p.set_vertex_buffer(0, g.vertices(&s.solid).slice(..));
                for (a, b, [x0, y0, x1, y1]) in &s.runs { p.set_scissor_rect(*x0, *y0, x1 - x0, y1 - y0); p.draw(*a..*b, 0..1); }
            }
        }
        self.gpu.submit(e);
        s.flat.clear(); s.solid.clear(); s.runs.clear();
        self.stroke_tiles(&mut s, &mask);
        self.stroke = Some(s);
    }
    fn stroke_tiles(&mut self, s: &mut Stroke, mask: &wgpu::Texture) {
        // Erasing or painting over existing paint only does nothing to an empty tile.
        let tiles: Vec<usize> = s.touched.iter_mut().enumerate().filter_map(|(i, t)| std::mem::take(t).then_some(i)).filter(|i| (s.mode == 0 || !s.base[*i].is_empty()) && self.selected(*i)).collect();
        let Some(i) = self.state.index(s.layer) else { return };
        let mut cels = (*self.state.layers[i].cels).clone();
        self.ink(mask, (s.brush.tip.look(), s.brush.vary), &s.ink, s.brush.opacity, s.mode, &tiles, &s.base, &mut cels, &mut s.fresh, true);
        Rc::make_mut(&mut self.state.layers[i]).cels = Rc::new(cels);
    }
    /// Whether the picked part, if there is one, reaches into a tile.
    fn selected(&self, i: usize) -> bool {
        let Some(s) = &self.state.sel else { return true };
        let t = self.state.tile_rect(i);
        t[0] < s.rect[2] && t[2] > s.rect[0] && t[1] < s.rect[3] && t[3] > s.rect[1]
    }

    fn smear_flush(&mut self, s: &mut Stroke) {
        let sm = s.smear.as_mut().unwrap();
        if sm.marks.is_empty() { return; }
        let (w, h) = (self.state.w as f32, self.state.h as f32);
        // Lay out the tiles the marks can reach, the first time they do.
        let mut near = vec![];
        for (p, d, r, _) in &sm.marks { let e = r + d.length() + 3.0; self.state.tiles_in([p.x - e, p.y - e, p.x + e, p.y + e], &mut near); }
        let new: Vec<usize> = near.iter().enumerate().filter(|(i, n)| **n && !sm.laid[*i]).map(|(i, _)| i).collect();
        let cols = self.state.cols();
        if !new.is_empty() {
            let cells: Vec<Cell> = new.iter().map(|&i| Cell { cell: 0, at: [i as u32 % cols, i as u32 / cols], code: self.pool.code(&s.base[i]) }).collect();
            for i in &new { sm.laid[*i] = true; }
            let pipe = self.pipes.smear_in();
            let u = self.gpu.uniform(&[w, h, 0.0, 0.0]);
            let g = self.gpu.group(&pipe.get_bind_group_layout(0), &[u.as_entire_binding(), R::TextureView(&self.pool.view())]);
            let vb = self.gpu.vertices(&cells);
            let mut e = self.gpu.encoder();
            { let v = view(&sm.wet); let mut p = pass(&mut e, &[(&v, None)], None); p.set_pipeline(pipe); p.set_bind_group(0, &g, &[]); p.set_vertex_buffer(0, vb.slice(..)); p.draw(0..4, 0..cells.len() as u32); }
            self.gpu.submit(e);
        }
        let amount = sm.amount;
        let marks = std::mem::take(&mut sm.marks);
        let wet = sm.wet.clone();
        let sel = self.chosen();
        let lock = self.state.layer().is_some_and(|l| l.lock);
        let side = marks.iter().map(|(_, d, r, _)| (r + d.abs().max_element() + 3.0) * 2.0).fold(8.0, f32::max).ceil() as u32 + 2;
        let copy = self.gpu.texture(side.min(self.state.w), side.min(self.state.h), 1, 1, 1, wgpu::TextureFormat::Rgba16Float, U::TEXTURE_BINDING | U::COPY_DST);
        let pipe = self.pipes.smear().clone();
        let layout = pipe.get_bind_group_layout(0);
        let v = view(&wet);
        let blank = self.blank.clone();
        let mut e = self.gpu.encoder();
        for (p, d, r, f) in marks {
            let m = r + 1.5;
            let (x0, y0) = ((p.x - m - d.x.abs() - 1.0).floor().clamp(0.0, w - 1.0), (p.y - m - d.y.abs() - 1.0).floor().clamp(0.0, h - 1.0));
            let (x1, y1) = ((p.x + m + d.x.abs() + 1.0).ceil().clamp(1.0, w).min(x0 + copy.width() as f32), (p.y + m + d.y.abs() + 1.0).ceil().clamp(1.0, h).min(y0 + copy.height() as f32));
            if x1 <= x0 || y1 <= y0 { continue; }
            self.state.tiles_in([p.x - m, p.y - m, p.x + m, p.y + m], &mut s.touched);
            s.any = true;
            e.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo { texture: &wet, mip_level: 0, origin: wgpu::Origin3d { x: x0 as u32, y: y0 as u32, z: 0 }, aspect: wgpu::TextureAspect::All },
                copy.as_image_copy(),
                wgpu::Extent3d { width: (x1 - x0) as u32, height: (y1 - y0) as u32, depth_or_array_layers: 1 },
            );
            let u = self.gpu.uniform(&[SmearU { rect: [x0, y0, x1, y1], size: [w, h], center: p.into(), delta: d.into(), r, hard: s.brush.hard.min(0.8), amount: amount * f, sel: sel.is_some() as u32, lock: lock as u32, pad: 0 }]);
            let g = self.gpu.group(&layout, &[u.as_entire_binding(), R::TextureView(&view(&copy)), R::Sampler(&self.gpu.linear), R::TextureView(&view(sel.as_ref().unwrap_or(&blank)))]);
            let mut ps = pass(&mut e, &[(&v, None)], None);
            ps.set_pipeline(&pipe);
            ps.set_bind_group(0, &g, &[]);
            ps.draw(0..4, 0..1);
        }
        self.gpu.submit(e);
        let tiles: Vec<usize> = s.touched.iter_mut().enumerate().filter_map(|(i, t)| std::mem::take(t).then_some(i)).filter(|i| self.selected(*i)).collect();
        let Some(i) = self.state.index(s.layer) else { return };
        let mut cels = (*self.state.layers[i].cels).clone();
        let pipe = self.pipes.smear_out().clone();
        let g = self.gpu.group(&pipe.get_bind_group_layout(0), &[R::TextureView(&v)]);
        let base = s.base.clone();
        self.run(&tiles, &base, &mut cels, &mut s.fresh, |p, n| { p.set_pipeline(&pipe); p.set_bind_group(0, &g, &[]); p.draw(0..4, 0..n); });
        Rc::make_mut(&mut self.state.layers[i]).cels = Rc::new(cels);
    }

    /// The pen was lifted.
    pub fn stroke_end(&mut self) {
        self.stroke_finish(true);
    }
    fn stroke_finish(&mut self, tail: bool) {
        let Some(mut s) = self.stroke.take() else { return };
        if tail && !s.on_model {
            let mut path = s.path.clone();
            path.end(&mut |t| self.mark_flat(&mut s, t));
            if let Some(t) = s.waits.take() { self.mark_flat(&mut s, t); }
        }
        for mut l in std::mem::take(&mut s.pixels) {
            let mut c = vec![];
            l.end(&mut c);
            for (x, y) in c { let flow = s.brush.strength(1.0); self.put(&mut s, Dab { x: x as f32 + 0.5, y: y as f32 + 0.5, r: 0.5, flow, angle: 0.0, seed: 0.0, extra: [0.0; 3] }); }
        }
        self.stroke = Some(s);
        self.stroke_flush();
        let s = self.stroke.take().unwrap();
        if !s.any { self.state = s.before; return; }
        let label = if s.smear.is_some() { "Smudge" } else if s.mode == 1 { "Erase" } else { "Paint" };
        self.did(label, s.before);
    }
    /// The last piece of a stroke on the model, up to where the pen was lifted.
    pub fn stroke_model_end(&mut self, eye: Eye, aim: &dyn Fn(Vec2) -> Option<(usize, Vec3, f32)>) {
        if let Some(mut s) = self.stroke.take() {
            let mut path = s.path.clone();
            path.end(&mut |t| self.mark_model(&mut s, t, eye, aim));
            if let Some(t) = s.waits.take() { self.mark_model(&mut s, t, eye, aim); }
            self.stroke = Some(s);
        }
        self.stroke_finish(false);
    }
    /// Forgets the stroke under way, as if the pen had not touched.
    pub fn stroke_cancel(&mut self) { if let Some(s) = self.stroke.take() { self.state = s.before; } }

    // ---- fills ----

    /// Fills through a mask of the picture's size (one byte per pixel).
    pub fn fill(&mut self, label: &'static str, mask: &[u8], ink: &Ink, opacity: f32, erase: bool) {
        self.finish();
        if !self.state.active_visible() || mask.iter().all(|v|*v==0) || self.state.sel.as_ref().is_some_and(|s|s.rect==[0;4]) {return;}
        if self.state.layer().is_some_and(|l| l.adjustment().is_some()) { return; }
        let before = self.state.clone();
        self.paintable();
        let (w, h) = (self.state.w, self.state.h);
        let t = self.gpu.texture(w, h, 1, 1, 1, wgpu::TextureFormat::R8Unorm, U::TEXTURE_BINDING | U::COPY_DST);
        self.gpu.write(&t, 0, 0, 0, w, h, mask);
        let l = self.state.layer().unwrap().clone();
        let mode = if erase { 1 } else if l.lock { 2 } else { 0 };
        let plain = ink.pattern.is_none() && opacity >= 1.0 && mode == 0 && self.state.sel.is_none();
        let mut cels = (*l.cels).clone();
        let mut tiles = vec![];
        for i in 0..self.state.count() {
            let [x0, y0, x1, y1] = self.state.tile_rect(i);
            if !self.selected(i) || (mode != 0 && l.cels[i].is_empty()) { continue; }
            let mut all = true; let mut any = false;
            for y in y0..y1 { for v in &mask[(y * w + x0) as usize..(y * w + x1) as usize] { all &= *v == 255; any |= *v > 0; } }
            if all && plain { cels[i] = Cel::Solid(byte(ink.color)); } else if all && mode == 1 && opacity >= 1.0 && self.state.sel.is_none() { cels[i] = Cel::Empty; } else if any { tiles.push(i); }
        }
        self.ink(&t, (0, 0.0), ink, opacity, mode, &tiles, &l.cels, &mut cels, &mut HashMap::new(), true);
        self.state.layer_mut().unwrap().cels = Rc::new(cels);
        self.did(label, before);
    }
    /// The picked part as a mask, or everything.
    pub fn picked(&self) -> Vec<u8> { self.state.sel.as_ref().map_or_else(|| vec![255; (self.state.w * self.state.h) as usize], |s| s.px.clone()) }

    // ---- moving a part ----

    /// Takes the picked part (or the whole layer) up, to move it. Answers the rectangle around it.
    pub fn lift(&mut self) -> Option<[f32; 4]> {
        self.finish();
        let l = self.state.layer()?.clone();
        if !matches!(l.kind, Kind::Paint) { return None; }
        let p = self.grab(&l)?;
        Some(self.hold(vec![l.id], vec![p], self.state.clone()))
    }
    /// Takes up several layers at once, with their masks: paint, shapes and flat stickers. Inside a selection only paint moves.
    pub fn lift_all(&mut self, ids: &[u32]) -> Option<[f32; 4]> {
        self.finish();
        let s = self.state.clone();
        let goes: Vec<Rc<Layer>> = s.layers.iter().filter(|l| ids.contains(&l.mask_of.unwrap_or(l.id))).cloned().collect();
        let mut pieces = vec![];
        for l in &goes {
            pieces.extend(match &l.kind {
                Kind::Paint => self.grab(l),
                Kind::Vector(v) if s.sel.is_none() => around(v.iter().map(|s| { let b = s.bounds(); [b[0] + 1.0, b[1] + 1.0, b[2] - 1.0, b[3] - 1.0] })).map(|rect| Piece { layer: l.id, rect, what: Taken::Shapes(v.clone()) }),
                Kind::Sticker(k) if s.sel.is_none() && let Place::Flat { x, y, w, h, angle } = k.place => {
                    let (_, b, _) = placing(Vec2::new(x, y), Vec2::new(w, h), angle, Vec2::ONE);
                    Some(Piece { layer: l.id, rect: [b[0] + 1.0, b[1] + 1.0, b[2] - 1.0, b[3] - 1.0], what: Taken::Sticker(k.clone()) })
                }
                _ => None,
            });
        }
        if pieces.is_empty() { return None; }
        Some(self.hold(goes.iter().map(|l| l.id).collect(), pieces, s))
    }
    fn hold(&mut self, layers: Vec<u32>, pieces: Vec<Piece>, before: State) -> [f32; 4] {
        // The box goes around what can be seen; masks and hidden layers only when there is nothing else.
        let seen = |p: &&Piece| before.index(p.layer).is_some_and(|i| { let l = &before.layers[i]; l.visible && l.mask_of.is_none() });
        let rect = around(pieces.iter().filter(seen).map(|p| p.rect)).or_else(|| around(pieces.iter().map(|p| p.rect))).unwrap();
        self.lift = Some(Lift { layers, pieces, rect, before, now: Going::default() });
        self.place_lift(Vec2::new((rect[0] + rect[2]) * 0.5, (rect[1] + rect[3]) * 0.5), Vec2::new(rect[2] - rect[0], rect[3] - rect[1]) * 0.5, 0.0, true);
        rect
    }
    /// The picked paint of one layer as a picture, and what stays behind.
    fn grab(&mut self, l: &Layer) -> Option<Piece> {
        let px = self.layer_pixels(l);
        let (w, h) = (self.state.w as usize, self.state.h as usize);
        let sel = self.state.sel.clone();
        let pick = sel.as_ref().map(|s| &s.px[..]);
        // Only as large as there is paint.
        let ends = crew::map(h, |y| {
            let is = |x: usize| px[(y * w + x) * 4 + 3] > 0 && pick.is_none_or(|s| s[y * w + x] > 0);
            let a = (0..w).find(|x| is(*x))?;
            Some((a, (a..w).rev().find(|x| is(*x)).unwrap() + 1))
        });
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for (y, (a, b)) in ends.iter().enumerate().filter_map(|(y, e)| Some((y, (*e)?))) { x0 = x0.min(a); x1 = x1.max(b); y0 = y0.min(y); y1 = y + 1; }
        if x1 <= x0 { return None; }
        let mut part = vec![0; (x1 - x0) * (y1 - y0) * 4];
        crew::rows(&mut part, (x1 - x0) * 4, |y, row| {
            let i = (y + y0) * w + x0;
            row.copy_from_slice(&px[i * 4..i * 4 + row.len()]);
            if let Some(s) = pick { for (p, s) in row.chunks_exact_mut(4).zip(&s[i..]) { p[3] = (p[3] as u32 * *s as u32 / 255) as u8; } }
        });
        let pic = self.picture_texture((x1 - x0) as u32, (y1 - y0) as u32, &part);
        // What stays behind.
        let base = Rc::new(match pick {
            None => vec![Cel::Empty; self.state.count()],
            Some(s) => {
                let places: Vec<_> = (0..self.state.count()).map(|i| (self.selected(i) && !l.cels[i].is_empty()).then(|| self.state.tile_rect(i).map(|v| v as usize))).collect();
                let left = crew::map(places.len(), |i| {
                    let [x0, y0, x1, y1] = places[i]?;
                    let mut tile = vec![0u8; pool::BYTES];
                    for y in y0..y1 {
                        let from = y * w + x0;
                        for ((t, p), s) in tile[(y - y0) * TILE as usize * 4..].chunks_exact_mut(4).zip(px[from * 4..(y * w + x1) * 4].chunks_exact(4)).zip(&s[from..]) { t.copy_from_slice(&[p[0], p[1], p[2], (p[3] as u32 * (255 - *s as u32) / 255) as u8]); }
                    }
                    Some(pool::Look::of(&tile))
                });
                left.into_iter().zip(l.cels.iter()).map(|(n, c)| n.map_or_else(|| c.clone(), |n| self.pool.from_look(n))).collect()
            }
        });
        let rect = [x0 as f32, y0 as f32, x1 as f32, y1 as f32];
        Some(Piece { layer: l.id, rect, what: Taken::Paint { base, pic } })
    }
    pub fn lifted(&self) -> bool { self.lift.is_some() }
    /// Puts a pasted picture on a new layer and takes it up.
    pub fn paste(&mut self, name: &str, w: u32, h: u32, px: &[u8], at: Option<[u32; 2]>) -> [f32; 4] {
        self.finish();
        let before = self.state.clone();
        self.state.sel = None;
        self.state.add(name);
        let l = self.state.layer().unwrap().clone();
        let pic = self.picture_texture(w, h, px);
        let c = Vec2::new(self.state.w as f32, self.state.h as f32) * 0.5;
        let half = Vec2::new(w as f32, h as f32) * 0.5;
        // Larger than the picture: fit it in.
        let k = (c / half).min_element().min(1.0);
        // What was copied here goes back to where it was.
        let corner = match at { Some(a) if k == 1.0 => Vec2::new(a[0] as f32, a[1] as f32), _ => (c - half * k).round() };
        let rect = [corner.x, corner.y, corner.x + w as f32 * k, corner.y + h as f32 * k];
        self.lift = Some(Lift { layers: vec![l.id], pieces: vec![Piece { layer: l.id, rect, what: Taken::Paint { base: l.cels.clone(), pic } }], rect, before, now: Going::default() });
        self.place_lift(corner + half * k, half * k, 0.0, k == 1.0);
        rect
    }
    /// Shows the part that was taken up at another place, size (half of it) and turn.
    pub fn place_lift(&mut self, c: Vec2, half: Vec2, angle: f32, crisp: bool) {
        let Some(mut l) = self.lift.take() else { return };
        let [x0, y0, x1, y1] = l.rect;
        let was = l.now;
        let go = Going { c0: Vec2::new(x0 + x1, y0 + y1) * 0.5, h0: Vec2::new(x1 - x0, y1 - y0) * 0.5, c, half, angle };
        for p in &l.pieces {
            let (a, b) = (Vec2::new(p.rect[0], p.rect[1]), Vec2::new(p.rect[2], p.rect[3]));
            match &p.what {
                Taken::Paint { base, pic } => {
                    let (c, half, angle) = go.frame((a + b) * 0.5, (b - a) * 0.5, 0.0);
                    let (inv, bounds, lod) = placing(c, half, angle, Vec2::new(pic.width() as f32, pic.height() as f32));
                    let mut now = vec![];
                    self.state.tiles_in(bounds, &mut now);
                    let tiles: Vec<usize> = now.iter().enumerate().filter(|(_, n)| **n).map(|(i, _)| i).collect();
                    let mut cels = (**base).clone();
                    self.stamp(pic, inv, 1.0, crisp, lod, &tiles, base, &mut cels);
                    if let Some(y) = self.state.edit(p.layer) { y.cels = Rc::new(cels); }
                }
                _ if go == was || was == Going::default() && go.c == go.c0 && go.half == go.h0 && angle == 0.0 => {}
                Taken::Shapes(v) => {
                    let Some(i) = self.state.index(p.layer) else { continue };
                    let mut new = (**v).clone();
                    for s in &mut new { s.carry(&go); }
                    let mut only = vec![];
                    if let Kind::Vector(old) = &self.state.layers[i].kind { for s in old.iter().chain(&new) { self.state.tiles_in(s.bounds(), &mut only); } }
                    only.resize(self.state.count(), false);
                    let mut cels = (*self.state.layers[i].cels).clone();
                    crate::vector::raster(&self.pool, &self.state, &new, &mut cels, Some(&only));
                    let y = Rc::make_mut(&mut self.state.layers[i]);
                    (y.kind, y.cels) = (Kind::Vector(Rc::new(new)), Rc::new(cels));
                }
                Taken::Sticker(s) => {
                    let mut s = (**s).clone();
                    if let Place::Flat { x, y, w, h, angle } = s.place { let (c, q, a) = go.frame(Vec2::new(x, y), Vec2::new(w, h), angle); s.place = Place::Flat { x: c.x, y: c.y, w: q.x, h: q.y, angle: a }; }
                    if let Some(y) = self.state.edit(p.layer) { y.kind = Kind::Sticker(Rc::new(s)); }
                    self.draw_sticker(p.layer);
                }
            }
        }
        l.now = go;
        self.lift = Some(l);
    }
    /// Puts the part down where it is, or back where it was.
    pub fn drop_lift(&mut self, keep: bool) {
        let Some(l) = self.lift.take() else { return };
        if !keep { self.state = l.before; return; }
        // Whole parts were moved: the joints they turn about go along.
        if l.before.sel.is_none() { for &id in &l.layers { if let Some(j) = l.before.index(id).and_then(|i| l.before.layers[i].joint) && let Some(y) = self.state.edit(id) { y.joint = Some(l.now.point(j.into()).into()); } } }
        self.state.sel = None;
        self.did("Move", l.before);
    }

    #[allow(clippy::too_many_arguments)]
    fn stamp(&mut self, pic: &wgpu::Texture, inv: Mat3, opacity: f32, crisp: bool, lod: f32, tiles: &[usize], base: &[Cel], cels: &mut Vec<Cel>) {
        if tiles.is_empty() { return; }
        self.pool.reserve(tiles.len() * 2);
        for &i in tiles { self.pool.code(&base[i]); }
        let mut fresh = HashMap::new();
        for &i in tiles { let t = self.pool.fresh(); self.pool.slot(&t); fresh.insert(i, t); }
        let u = StampU { m0: [inv.x_axis.x, inv.y_axis.x, inv.z_axis.x, 0.0], m1: [inv.x_axis.y, inv.y_axis.y, inv.z_axis.y, 0.0], size: [self.state.w as f32, self.state.h as f32], opacity, crisp: crisp as u32, lod, repeats: self.state.tiling as u32, pad: [0.0; 2] };
        let g = self.gpu.clone();
        let pipe = self.pipes.stamp().clone();
        let ub = g.uniform(&[u]);
        let group = g.group(&pipe.get_bind_group_layout(0), &[ub.as_entire_binding(), R::TextureView(&self.pool.view()), R::TextureView(&view(pic)), R::Sampler(&g.linear)]);
        self.run(tiles, base, cels, &mut fresh, |p, n| { p.set_pipeline(&pipe); p.set_bind_group(0, &group, &[]); p.draw(0..4, 0..n); });
    }

    // ---- stickers ----

    /// Draws the sticker of a layer anew into its tiles.
    pub fn draw_sticker(&mut self, id: u32) {
        let Some(i) = self.state.index(id) else { return };
        let Kind::Sticker(s) = self.state.layers[i].kind.clone() else { return };
        let count = self.state.count();
        let pic = self.pic(&s.picture);
        let mut cels = vec![Cel::Empty; count];
        match s.place {
            Place::Flat { x, y, w, h, angle } => {
                let mut one = |e: &mut Self, x: f32, w: f32, angle: f32| {
                    let (inv, bounds, lod) = placing(Vec2::new(x, y), Vec2::new(w, h), angle, Vec2::new(s.picture.w as f32, s.picture.h as f32));
                    let mut now = vec![];
                    e.state.tiles_in(bounds, &mut now);
                    let tiles: Vec<usize> = now.iter().enumerate().filter(|(_, n)| **n).map(|(i, _)| i).collect();
                    let base = cels.clone();
                    e.stamp(&pic, inv, 1.0, s.crisp, lod, &tiles, &base, &mut cels);
                };
                one(self, x, w, angle);
                if s.mirror { let full = self.state.w as f32; one(self, full - x, -w, -angle); }
            }
            Place::Model { at, normal, up, w, h, flip } => {
                let Some(m) = self.state.mesh.clone() else { return };
                let mut to = vec![(Vec3::from(at), Vec3::from(normal), Vec3::from(up), Vec2::new(if flip { -w } else { w }, h))];
                if s.mirror {
                    let c = m.middle();
                    let f = |p: [f32; 3], k: f32| Vec3::new(k - p[0], p[1], p[2]);
                    to.push((f(at, 2.0 * c), f(normal, 0.0), f(up, 0.0), Vec2::new(if flip { w } else { -w }, h)));
                }
                self.decal(&m, &pic, &to, s.crisp, &mut cels);
            }
        }
        Rc::make_mut(&mut self.state.layers[i]).cels = Rc::new(cels);
    }
    #[allow(clippy::too_many_arguments)]
    fn decal(&mut self, m: &Mesh, pic: &wgpu::Texture, to: &[(Vec3, Vec3, Vec3, Vec2)], crisp: bool, cels: &mut [Cel]) {
        let size = Vec2::new(self.state.w as f32, self.state.h as f32);
        let mut verts: Vec<[f32; 5]> = vec![];
        let mut touched = vec![false; self.state.count()];
        let mut lod = f32::MAX;
        for &(at, n, up, half) in to {
        let y = (up - n * up.dot(n)).normalize_or(n.any_orthonormal_vector());
        let x = y.cross(n);
        // Deep enough to follow a round cheek, not so deep that it comes out at the back of the head.
        let r = half.abs().length();
        let deep = r * 0.9;
        let mut near = vec![];
        m.touch(at, r * 1.35, &mut near);
        // It sticks to the piece it was put on, and not to a hat or a beak in front of it.
        let pieces = &m.pieces().0;
        let own = m.nearest(at).map(|(t, ..)| pieces[t]);
        near.retain(|i| own.is_none_or(|o| pieces[*i as usize] == o));
        let mut texels = 0.0f32;
        for &i in &near {
            let i = i as usize;
            if m.face_normal(i).dot(n) < 0.05 { continue; }
            let c = m.corners(i);
            let l = c.map(|p| { let q = p - at; Vec3::new(q.dot(x) / half.x * 0.5 + 0.5, 0.5 - q.dot(y) / half.y * 0.5, q.dot(n) / deep) });
            if (0..2).any(|k| l.iter().all(|p| p[k] < 0.0) || l.iter().all(|p| p[k] > 1.0)) || l.iter().all(|p| p.z > 1.0) || l.iter().all(|p| p.z < -1.0) { continue; }
            let Some(rect) = m.reach(i, at, r * 1.05, size) else { continue };
            self.state.tiles_in(rect, &mut touched);
            texels = texels.max(m.density(i, size));
            for j in 0..3 { verts.push([m.uv[i][j].x * size.x, m.uv[i][j].y * size.y, l[j].x, l[j].y, l[j].z]); }
        }
        lod = lod.min((pic.width() as f32 / (half.x.abs() * 2.0 * texels).max(1.0)).log2().max(0.0));
        }
        let tiles: Vec<usize> = touched.iter().enumerate().filter(|(_, t)| **t).map(|(i, _)| i).collect();
        if verts.is_empty() || tiles.is_empty() { return; }
        let g = self.gpu.clone();
        let sheet = self.sheet();
        let score = self.score.get_or_insert_with(|| self.gpu.texture(SHEET * TILE, SHEET * TILE, 1, 1, 1, wgpu::TextureFormat::Depth32Float, U::RENDER_ATTACHMENT)).clone();
        let pipe = self.pipes.decal().clone();
        let layout = pipe.get_bind_group_layout(0);
        let vb = g.vertices(&verts);
        for part in tiles.chunks((SHEET * SHEET) as usize) {
            let to: Vec<(TileRef, u32)> = part.iter().map(|_| { let t = self.pool.fresh(); let s = self.pool.slot(&t); (t, s) }).collect();
            let mut e = g.encoder();
            {
                let v = view(&sheet);
                let mut p = pass(&mut e, &[(&v, Some([0.0; 4]))], Some(&view(&score)));
                p.set_pipeline(&pipe);
                p.set_vertex_buffer(0, vb.slice(..));
                for (n, &i) in part.iter().enumerate() {
                    let o = self.state.tile_rect(i);
                    let u = g.uniform(&[DecalU { size: size.into(), origin: [o[0] as f32, o[1] as f32], crisp: crisp as u32, lod, pad: [0.0; 2] }]);
                    p.set_bind_group(0, &g.group(&layout, &[u.as_entire_binding(), R::TextureView(&view(pic)), R::Sampler(&g.linear)]), &[]);
                    let (x, y) = ((n as u32 % SHEET * TILE) as f32, (n as u32 / SHEET * TILE) as f32);
                    p.set_viewport(x, y, TILE as f32, TILE as f32, 0.0, 1.0);
                    p.set_scissor_rect(x as u32, y as u32, TILE, TILE);
                    p.draw(0..verts.len() as u32, 0..1);
                }
            }
            let pool = self.pool.texture();
            for (n, (_, s)) in to.iter().enumerate() {
                let (x, y, z) = Pool::place(*s);
                e.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo { texture: &sheet, mip_level: 0, origin: wgpu::Origin3d { x: n as u32 % SHEET * TILE, y: n as u32 / SHEET * TILE, z: 0 }, aspect: wgpu::TextureAspect::All },
                    wgpu::TexelCopyTextureInfo { texture: &pool, mip_level: 0, origin: wgpu::Origin3d { x, y, z }, aspect: wgpu::TextureAspect::All },
                    wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 },
                );
            }
            g.submit(e);
            for (&i, (t, _)) in part.iter().zip(to) { cels[i] = Cel::Full(t); }
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SmearU { rect: [f32; 4], size: [f32; 2], center: [f32; 2], delta: [f32; 2], r: f32, hard: f32, amount: f32, sel: u32, lock: u32, pad: u32 }
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct StampU { m0: [f32; 4], m1: [f32; 4], size: [f32; 2], opacity: f32, crisp: u32, lod: f32, repeats: u32, pad: [f32; 2] }
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DecalU { size: [f32; 2], origin: [f32; 2], crisp: u32, lod: f32, pad: [f32; 2] }

pub fn byte(c: [f32; 3]) -> [u8; 4] { let b = |v: f32| (v * 255.0 + 0.5) as u8; [b(c[0]), b(c[1]), b(c[2]), 255] }

pub fn cels_from(pool: &Pool, st: &State, px: &[u8]) -> Vec<Cel> {
    let w = st.w as usize;
    let places: Vec<_> = (0..st.count()).map(|i| st.tile_rect(i).map(|v| v as usize)).collect();
    crew::map(places.len(), |i| {
        let [x0, y0, x1, y1] = places[i];
        let mut tile = vec![0u8; pool::BYTES];
        for y in y0..y1 { tile[(y - y0) * TILE as usize * 4..][..(x1 - x0) * 4].copy_from_slice(&px[(y * w + x0) * 4..(y * w + x1) * 4]); }
        pool::Look::of(&tile)
    }).into_iter().map(|l| pool.from_look(l)).collect()
}

/// One rectangle around several.
fn around(all: impl Iterator<Item = [f32; 4]>) -> Option<[f32; 4]> {
    let r = all.filter(|r| r[2] > r[0] && r[3] > r[1]).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])?;
    Some([r[0].floor(), r[1].floor(), r[2].ceil(), r[3].ceil()])
}
/// From a place on the picture back to 0..1 on what is laid there; the box around it; which smaller copy to use.
fn placing(c: Vec2, half: Vec2, angle: f32, pic: Vec2) -> (Mat3, [f32; 4], f32) {
    let half = Vec2::new(if half.x.abs() < 0.5 { 0.5 } else { half.x }, if half.y.abs() < 0.5 { 0.5 } else { half.y });
    let m = Mat3::from_translation(c) * Mat3::from_angle(angle) * Mat3::from_scale(half * 2.0) * Mat3::from_translation(Vec2::splat(-0.5));
    let p = [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE].map(|q| m.transform_point2(q));
    let (lo, hi) = p.iter().fold((p[0], p[0]), |(a, b), q| (a.min(*q), b.max(*q)));
    let lod = (pic / (half.abs() * 2.0)).max_element().log2().max(0.0);
    (m.inverse(), [lo.x - 1.0, lo.y - 1.0, hi.x + 1.0, hi.y + 1.0], lod)
}

/// Transform for a symmetric copy: rotate around the pivot, then reflect.
#[derive(Clone, Copy)]
struct CopyTurn { a: f32, x: bool, y: bool }
impl CopyTurn {
    fn vector(self, d: Vec2) -> Vec2 {
        let v = if self.a == 0.0 { d } else { Vec2::from_angle(self.a).rotate(d) };
        Vec2::new(if self.x { -v.x } else { v.x }, if self.y { -v.y } else { v.y })
    }
    fn angle(self, a: f32) -> f32 {
        let a = a + self.a;
        match (self.x, self.y) { (false, false) => a, (true, false) => std::f32::consts::PI - a, (false, true) => -a, (true, true) => std::f32::consts::PI + a }
    }
}
/// Visit in stable order, so pixel brushes keep a distinct continuous path for each copy.
/// No temporary vector or boxed callback is allocated for a dab (including the common unsymmetrical one).
fn copies(m: Mirror, c: Vec2, p: Vec2, mut visit: impl FnMut(usize, Vec2, CopyTurn)) {
    let n = m.turns.clamp(1, 16);
    if n == 1 && !m.x && !m.y {
        visit(0, p, CopyTurn { a: 0.0, x: false, y: false });
        return;
    }
    let mut index = 0;
    for i in 0..n {
        let a = i as f32 * std::f32::consts::TAU / n as f32;
        let q = if i == 0 { p } else { c + Vec2::from_angle(a).rotate(p - c) };
        let mut one = |x, y| {
            let at = Vec2::new(if x { 2.0 * c.x - q.x } else { q.x }, if y { 2.0 * c.y - q.y } else { q.y });
            visit(index, at, CopyTurn { a, x, y }); index += 1;
        };
        one(false, false);
        if m.x { one(true, false); }
        if m.y { one(false, true); }
        if m.x && m.y { one(true, true); }
    }
}

#[cfg(test)]
mod symmetry_test {
    use super::*;
    #[test]
    fn offset_reflections_and_radial_turns() {
        let size = Vec2::new(120.0, 80.0);
        let mut m = Mirror { x: true, y: true, ..Default::default() };
        m.set_center(size, Vec2::new(40.0, 30.0));
        let c = m.center(size);
        let mut found = Vec::new();
        copies(m, c, Vec2::new(20.5, 10.5), |_, p, t| found.push((p, t.vector(Vec2::new(2.0, 3.0)))));
        assert_eq!(found, vec![(Vec2::new(20.5,10.5),Vec2::new(2.,3.)),(Vec2::new(59.5,10.5),Vec2::new(-2.,3.)),(Vec2::new(20.5,49.5),Vec2::new(2.,-3.)),(Vec2::new(59.5,49.5),Vec2::new(-2.,-3.))]);
        m.x=false; m.y=false; m.turns=4;
        let mut p=Vec::new();
        copies(m,c,c+Vec2::new(10.,0.), |_,at,_| p.push(at));
        for (a,b) in p.into_iter().zip([Vec2::new(50.,30.),Vec2::new(40.,40.),Vec2::new(30.,30.),Vec2::new(40.,20.)]) { assert!(a.distance(b)<1e-4); }
        assert_eq!(m.center(size*2.), c*2.);
        m.origin=None; assert_eq!(m.center(size),size*0.5);
    }
}
