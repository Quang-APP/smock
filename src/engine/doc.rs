//! What a picture is made of. All of it is cheap to copy, so a step of the history is simply a copy.
use super::pool::{Cel, TILE};
use crate::{mesh::Mesh, vector::Shape};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[repr(u32)]
pub enum Blend { #[default] Normal, Multiply, Screen, Overlay, SoftLight, Add, Darken, Lighten, Color }
impl Blend {
    pub const ALL: [Blend; 9] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Overlay, Blend::SoftLight, Blend::Add, Blend::Darken, Blend::Lighten, Blend::Color];
}

/// What a layer is made of. `on == false` means colour only: what lies below keeps its own surface.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Material {
    pub on: bool,
    pub preset: u32,
    /// The surface pattern, see shaders/patterns.wgsl.
    pub pattern: u32,
    pub shine: f32,
    pub metal: f32,
    pub bump: f32,
    pub raise: f32,
    pub glow: f32,
    pub scale: f32,
    pub angle: f32,
    /// How much the pattern also shows in the colour.
    pub tint: f32,
}
impl Default for Material {
    fn default() -> Self { Self { on: false, preset: 0, pattern: 0, shine: 0.35, metal: 0.0, bump: 0.0, raise: 0.0, glow: 0.0, scale: 1.0, angle: 0.0, tint: 0.0 } }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Place {
    /// On the flat picture: centre, half size, turn.
    Flat { x: f32, y: f32, w: f32, h: f32, angle: f32 },
    /// On the model: where it sits, where it faces, which way is up, half size in the model's own units.
    Model { at: [f32; 3], normal: [f32; 3], up: [f32; 3], w: f32, h: f32, flip: bool },
}

#[derive(Clone)]
pub struct Picture { pub name: String, pub w: u32, pub h: u32, pub px: Rc<Vec<u8>>, pub id: u64 }

#[derive(Clone)]
pub struct Sticker {
    pub picture: Picture,
    pub place: Place,
    /// Mirrored on the other side of the model or the picture as well.
    pub mirror: bool,
    /// Keep hard pixels.
    pub crisp: bool,
}

#[derive(Clone, Default)]
pub enum Kind {
    #[default]
    Paint,
    Vector(Rc<Vec<Shape>>),
    Sticker(Rc<Sticker>),
}

#[derive(Clone)]
pub struct Layer {
    pub id: u32,
    pub name: String,
    pub visible: bool,
    pub opacity: f32,
    pub blend: Blend,
    /// Shows only where the layer below has paint.
    pub clip: bool,
    /// Paint only where there is paint already.
    pub lock: bool,
    pub kind: Kind,
    pub mat: Material,
    pub cels: Rc<Vec<Cel>>,
}
impl Layer {
    pub fn new(id: u32, name: impl Into<String>, count: usize) -> Self {
        Self { id, name: name.into(), visible: true, opacity: 1.0, blend: Blend::Normal, clip: false, lock: false, kind: Kind::Paint, mat: Material::default(), cels: Rc::new(vec![Cel::Empty; count]) }
    }
    pub fn is_blank(&self) -> bool { self.cels.iter().all(Cel::is_empty) }
    fn same_look(&self, o: &Layer) -> bool {
        self.visible == o.visible && self.opacity == o.opacity && self.blend == o.blend && self.clip == o.clip && self.mat == o.mat
    }
}

/// A part of the picture that is picked out: how much of each pixel, 0 to 255.
#[derive(Clone)]
pub struct Selection { pub w: u32, pub h: u32, pub px: Vec<u8>, /// x0, y0, x1, y1 around all of it
    pub rect: [u32; 4] }
impl Selection {
    /// `None` when nothing is picked.
    pub fn new(w: u32, h: u32, px: Vec<u8>) -> Option<Self> {
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for (y, row) in px.chunks_exact(w as usize).enumerate() {
            let Some(a) = row.iter().position(|v| *v > 0) else { continue };
            let b = row.iter().rposition(|v| *v > 0).unwrap();
            x0 = x0.min(a as u32); x1 = x1.max(b as u32 + 1);
            y0 = y0.min(y as u32); y1 = y as u32 + 1;
        }
        (x1 > x0).then_some(Self { w, h, px, rect: [x0, y0, x1, y1] })
    }
}

/// How the faint picture lies on the painting.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Lay {
    pub c: [f32; 2],
    /// Half its size; negative when flipped.
    pub half: [f32; 2],
    pub angle: f32,
    pub opacity: f32,
    pub visible: bool,
    /// On top of the paint instead of below it.
    pub over: bool,
    pub gray: bool,
    /// Which part of its file is used.
    pub crop: [f32; 4],
}
/// A picture under the painting, to draw after. It keeps its own file, so that the painting needs no other.
#[derive(Clone)]
pub struct Trace { pub id: u64, pub name: String, pub data: std::sync::Arc<[u8]>, pub tex: wgpu::Texture, pub small: Rc<(u32, u32, Vec<u8>)>, pub lay: Lay }

#[derive(Clone)]
pub struct State {
    pub w: u32,
    pub h: u32,
    /// From the bottom up.
    pub layers: Vec<Rc<Layer>>,
    /// The layer being worked on, by its id.
    pub active: u32,
    pub sel: Option<Rc<Selection>>,
    pub mesh: Option<Rc<Mesh>>,
    /// The picture repeats without a seam: paint that leaves on one side comes back on the other.
    pub tiling: bool,
    /// A picture to draw after. Never part of the painting.
    pub trace: Option<Rc<Trace>>,
    /// Horizon, vanishing points and solids. Never part of the painting either.
    pub scene: Option<Rc<crate::studio::scene::Scene>>,
    next: u32,
}

impl State {
    pub fn new(w: u32, h: u32) -> Self { Self { w, h, layers: vec![], active: 0, sel: None, mesh: None, tiling: false, trace: None, scene: None, next: 1 } }
    pub fn cols(&self) -> u32 { self.w.div_ceil(TILE) }
    pub fn rows(&self) -> u32 { self.h.div_ceil(TILE) }
    pub fn count(&self) -> usize { (self.cols() * self.rows()) as usize }
    pub fn index(&self, id: u32) -> Option<usize> { self.layers.iter().position(|l| l.id == id) }
    pub fn at(&self) -> Option<usize> { self.index(self.active) }
    pub fn layer(&self) -> Option<&Rc<Layer>> { self.at().map(|i| &self.layers[i]) }
    pub fn layer_mut(&mut self) -> Option<&mut Layer> { self.at().map(|i| Rc::make_mut(&mut self.layers[i])) }
    pub fn edit(&mut self, id: u32) -> Option<&mut Layer> { self.index(id).map(|i| Rc::make_mut(&mut self.layers[i])) }
    pub fn new_id(&mut self) -> u32 { let n = self.next; self.next += 1; n }
    pub fn set_next(&mut self) { self.next = self.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1; }
    /// Puts a new, empty layer above the one being worked on, and goes to it.
    pub fn add(&mut self, name: impl Into<String>) -> &mut Layer {
        let id = self.new_id();
        let l = Layer::new(id, name, self.count());
        let i = self.at().map_or(self.layers.len(), |i| i + 1);
        self.layers.insert(i, Rc::new(l));
        self.active = id;
        Rc::make_mut(&mut self.layers[i])
    }
    pub fn remove(&mut self, id: u32) {
        let Some(i) = self.index(id) else { return };
        self.layers.remove(i);
        if self.active == id { self.active = self.layers.get(i.saturating_sub(1)).map_or(0, |l| l.id); }
    }
    pub fn tile_rect(&self, i: usize) -> [u32; 4] {
        let (x, y) = (i as u32 % self.cols() * TILE, i as u32 / self.cols() * TILE);
        [x, y, (x + TILE).min(self.w), (y + TILE).min(self.h)]
    }
    /// The tiles that touch a rectangle; with a repeating picture also those on the other side.
    pub fn tiles_in(&self, r: [f32; 4], out: &mut Vec<bool>) {
        out.resize(self.count(), false);
        let (c, n) = (self.cols() as i32, self.rows() as i32);
        let (w, h) = (self.w as i32, self.h as i32);
        let (x0, y0, x1, y1) = (r[0].floor() as i32, r[1].floor() as i32, r[2].ceil() as i32, r[3].ceil() as i32);
        let t = TILE as i32;
        let shifts: &[i32] = if self.tiling { &[-1, 0, 1] } else { &[0] };
        for sy in shifts { for sx in shifts {
            let (a, b, d, e) = (x0 + sx * w, y0 + sy * h, x1 + sx * w, y1 + sy * h);
            if d <= 0 || e <= 0 || a >= w || b >= h { continue; }
            for y in b.max(0) / t..=((e - 1).min(h - 1) / t).min(n - 1) { for x in a.max(0) / t..=((d - 1).min(w - 1) / t).min(c - 1) { out[(y * c + x) as usize] = true; } }
        } }
    }
    /// Which tiles look different in `o`. `None` when all of them have to be made again.
    pub fn changed(&self, o: &State) -> Option<Vec<bool>> {
        if self.w != o.w || self.h != o.h { return None; }
        let mut out = vec![false; self.count()];
        let mark = |l: &Layer, out: &mut Vec<bool>| if l.visible { for (o, c) in out.iter_mut().zip(l.cels.iter()) { *o |= !c.is_empty(); } };
        let mut moved = self.layers.len() != o.layers.len();
        for (i, l) in self.layers.iter().enumerate() {
            match o.layers.get(i) {
                Some(p) if Rc::ptr_eq(p, l) => {}
                Some(p) if p.id == l.id => {
                    if !l.same_look(p) { mark(l, &mut out); mark(p, &mut out);
                        // What it was clipped to, or what is clipped to it, can look different everywhere.
                        if l.clip != p.clip || l.visible != p.visible { moved = true; }
                    }
                    if !Rc::ptr_eq(&l.cels, &p.cels) && (l.visible || p.visible) { for (o, (a, b)) in out.iter_mut().zip(l.cels.iter().zip(p.cels.iter())) { *o |= !a.same(b); } }
                }
                _ => { moved = true; mark(l, &mut out); }
            }
        }
        if moved { for l in self.layers.iter().chain(&o.layers) { if self.index(l.id).map(|i| i as i64).unwrap_or(-1) != o.index(l.id).map(|i| i as i64).unwrap_or(-1) || l.clip { mark(l, &mut out); } } }
        Some(out)
    }
}
