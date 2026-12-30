//! Puts the layers together. Only tiles that changed are made again.
use super::{doc::{Adjustment, Layer, State}, pipes::Pipes, pool::{Cel, Pool, TILE}};
use crate::gpu::{Gpu, MASK, RGBA, pass, top, view};
use std::{rc::Rc, sync::Arc};
use wgpu::{BindingResource as R, TextureUsages as U};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DocU { size: [f32; 2], count: u32, cols: u32, rows: u32, wrap: u32, seams: u32, straight: u32 }
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LayerU { opacity: f32, blend: u32, flags: u32, pattern: u32, rough: f32, metal: f32, bump: f32, raise: f32, glow: f32, scale: f32, angle: f32, tint: f32 }
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LayerExtraU { base: LayerU, group: u32, group_opacity: f32, mask: u32, pad: u32 }
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LayerAdjustU { base: LayerExtraU, kind: u32, p0: f32, p1: f32, p2: f32 }

pub struct Comp {
    /// Tiles that got new pixels though they are still the same tiles, as while a stroke is drawn.
    pub again: Vec<usize>,
    /// Everything made again since somebody last asked, for the line to Blender.
    pub changed: Vec<bool>,
    gpu: Arc<Gpu>,
    pub color: wgpu::Texture,
    /// 1, roughness, metal, glow. One pixel large while no layer has a surface of its own.
    pub mat: wgpu::Texture,
    pub height: wgpu::Texture,
    /// The model as seen from the picture: where each pixel sits, and the nearest pixel inside the model's area.
    pub place: wgpu::Texture,
    pub seams: wgpu::Texture,
    shown: Option<State>,
    codes: wgpu::Buffer,
    sent: Vec<Option<Rc<Vec<Cel>>>>,
    moves: u64,
    /// Counts up whenever the picture changes.
    pub version: u64,
    full_mode: bool,
}

fn mips(w: u32, h: u32) -> u32 { 32 - w.max(h).leading_zeros() }

impl Comp {
    pub fn new(gpu: &Arc<Gpu>) -> Self {
        let use_ = U::TEXTURE_BINDING | U::COPY_DST | U::RENDER_ATTACHMENT;
        let one = |f| gpu.texture(1, 1, 1, 1, 1, f, use_);
        let mat = one(RGBA);
        gpu.write(&mat, 0, 0, 0, 1, 1, &[255, 166, 0, 0]);
        Self { again: vec![], changed: vec![],
            color: one(RGBA), mat, height: one(MASK),
            place: gpu.texture(1, 1, 1, 1, 1, wgpu::TextureFormat::Rg32Uint, U::TEXTURE_BINDING | U::COPY_DST),
            seams: gpu.texture(1, 1, 1, 1, 1, wgpu::TextureFormat::Rg8Sint, U::TEXTURE_BINDING | U::COPY_DST),
            shown: None, codes: gpu.storage(&[[0u32; 2]]), sent: vec![], moves: 0, version: 0, full_mode:false, gpu: gpu.clone(),
        }
    }
    pub fn full(&self) -> bool { self.full_mode }
    pub fn forget(&mut self) { self.shown = None; }

    fn needs_full(s: &State) -> bool { s.mesh.is_some() || s.layers.iter().any(|l| l.mat.on) }
    fn needs_place(s: &State) -> bool { s.mesh.is_some() && s.layers.iter().any(|l| l.mat.on && l.mat.pattern != 0) }

    /// Puts the pixel places of the model on the card, if something needs them.
    pub fn ready_place(&mut self, s: &State, force: bool) {
        let Some(m) = &s.mesh else { return };
        if (force || Self::needs_place(s)) && (self.place.width() != s.w || self.place.height()!=s.h) {
            let data = m.places(s.w, s.h);
            self.place = self.gpu.texture(s.w, s.h, 1, 1, 1, wgpu::TextureFormat::Rg32Uint, U::TEXTURE_BINDING | U::COPY_DST);
            self.gpu.write(&self.place, 0, 0, 0, s.w, s.h, bytemuck::cast_slice(&data));
        }
    }

    /// Brings the finished picture up to date. Answers the tiles that were made again.
    pub fn update(&mut self, pipes: &Pipes, pool: &Pool, s: &State) -> Vec<bool> {
        let mesh_same = self.shown.as_ref().is_some_and(|o| match (&o.mesh, &s.mesh) { (Some(a), Some(b)) => Rc::ptr_eq(a, b) || Arc::ptr_eq(&a.uv, &b.uv) && Arc::ptr_eq(&a.pos, &b.pos), (None, None) => true, _ => false });
        let had_place = self.place.width()==s.w && self.place.height()==s.h && (s.w>1 || s.h>1);
        if !mesh_same {
            let use_ = U::TEXTURE_BINDING | U::COPY_DST;
            self.place = self.gpu.texture(1, 1, 1, 1, 1, wgpu::TextureFormat::Rg32Uint, use_);
            self.seams = self.gpu.texture(1, 1, 1, 1, 1, wgpu::TextureFormat::Rg8Sint, use_);
        }
        let mut dirty = if mesh_same { self.shown.as_ref().and_then(|o| o.changed(s)) } else { None };
        let full = Self::needs_full(s);
        if self.color.width() != s.w || self.color.height() != s.h || full != self.full() {
            let n = mips(s.w, s.h);
            let use_ = U::TEXTURE_BINDING | U::COPY_DST | U::COPY_SRC | U::RENDER_ATTACHMENT;
            self.color = self.gpu.texture(s.w, s.h, 1, n, 1, RGBA, use_);
            if full {
                self.mat = self.gpu.texture(s.w, s.h, 1, n, 1, RGBA, use_);
                self.height = self.gpu.texture(s.w, s.h, 1, n, 1, MASK, use_);
            } else if self.full() {
                self.mat = self.gpu.texture(1, 1, 1, 1, 1, RGBA, use_);
                self.gpu.write(&self.mat, 0, 0, 0, 1, 1, &[255, 166, 0, 0]);
                self.height = self.gpu.texture(1, 1, 1, 1, 1, MASK, use_);
            }
            self.full_mode=full;
            dirty = None;
        }
        if s.mesh.is_some() && (self.seams.width() != s.w || self.seams.height()!=s.h) {
            let data = s.mesh.as_ref().unwrap().seams(s.w, s.h);
            self.seams = self.gpu.texture(s.w, s.h, 1, 1, 1, wgpu::TextureFormat::Rg8Sint, U::TEXTURE_BINDING | U::COPY_DST);
            self.gpu.write(&self.seams, 0, 0, 0, s.w, s.h, bytemuck::cast_slice(&data));
            dirty = None;
        }
        self.ready_place(s, false);
        if !had_place && self.place.width()==s.w && self.place.height()==s.h && (s.w>1 || s.h>1) { dirty = None; }
        let mut dirty = dirty.unwrap_or_else(|| vec![true; s.count()]);
        for i in self.again.drain(..) { if let Some(d) = dirty.get_mut(i) { *d = true; } }
        if s.mesh.is_some() { self.spread(s, &mut dirty); }
        self.shown = Some(s.clone());
        if !dirty.iter().any(|d| *d) { return dirty; }
        self.changed.resize(dirty.len(), true);
        for (a, b) in self.changed.iter_mut().zip(&dirty) { *a |= *b; }
        self.version += 1;
        let (c, m, h) = (top(&self.color), top(&self.mat), top(&self.height));
        let to: &[_] = if full { &[(&c, None), (&m, None), (&h, None)] } else { &[(&c, None)] };
        self.draw(pipes, pool, s, &dirty, to, false);
        // Smaller copies, for the 3D view and for looking from afar.
        let mut r = [u32::MAX, u32::MAX, 0, 0];
        for (i, _) in dirty.iter().enumerate().filter(|(_, d)| **d) { let t = s.tile_rect(i); r = [r[0].min(t[0]), r[1].min(t[1]), r[2].max(t[2]), r[3].max(t[3])]; }
        let mut e = self.gpu.encoder();
        self.gpu.mips(&mut e, pipes.mip(), &self.color, r);
        if full {
            self.gpu.mips(&mut e, pipes.mip(), &self.mat, r);
            self.gpu.mips(&mut e, pipes.mip_mask(), &self.height, r);
        }
        self.gpu.submit(e);
        dirty
    }

    /// A pixel outside of the model's area copies one inside, which can be in the next tile.
    fn spread(&self, s: &State, d: &mut Vec<bool>) {
        let (c, r) = (s.cols() as i32, s.rows() as i32);
        let old = d.clone();
        for y in 0..r { for x in 0..c { if old[(y * c + x) as usize] { for (a, b) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
            let (a, b) = (x + a, y + b);
            if a >= 0 && b >= 0 && a < c && b < r { d[(b * c + a) as usize] = true; }
        } } } }
    }

    /// Draws tiles of the finished picture. `straight` leaves the colour as it is under see-through paint, for files.
    pub fn draw(&mut self, pipes: &Pipes, pool: &Pool, s: &State, tiles: &[bool], to: &[(&wgpu::TextureView, Option<[f64; 4]>)], straight: bool) {
        let g = self.gpu.clone();
        let n = s.count();
        let size = (s.layers.len().max(1) * n * 8) as u64;
        if self.codes.size() < size {
            self.codes = g.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: size.next_power_of_two(), usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            self.sent.clear();
        }
        if self.moves != pool.moves.get() { self.sent.clear(); }
        self.sent.resize(s.layers.len().max(self.sent.len()), None);
        let mut extras = !s.groups.is_empty();
        let mut adjustments = false;
        for (i, l) in s.layers.iter().enumerate() {
            extras |= l.mask_of.is_some();
            if let Some(a) = l.adjustment() {
                // Neutral, hidden and zero-opacity rows don't need the
                // adjustment shader at all. Their position must still be
                // preserved for groups, masks and the clipping base.
                adjustments |= l.visible && l.opacity > 0.0 && !a.is_identity()
                    && l.group.and_then(|id|s.group(id)).is_none_or(|g|g.visible && g.opacity > 0.0);
                // There are no pixels owned by an adjustment.
                continue;
            }
            let same = self.sent[i].as_ref().is_some_and(|c| Rc::ptr_eq(c, &l.cels)) && l.cels.iter().all(|c| match c { Cel::Full(t) => t.on_card(), _ => true });
            if same || !l.visible { continue; }
            let codes: Vec<[u32; 2]> = l.cels.iter().map(|c| pool.code(c)).collect();
            g.queue.write_buffer(&self.codes, (i * n * 8) as u64, bytemuck::cast_slice(&codes));
            self.sent[i] = Some(l.cels.clone());
        }
        self.moves = pool.moves.get();
        let doc = DocU { size: [s.w as f32, s.h as f32], count: s.layers.len() as u32, cols: s.cols(), rows: s.rows(), wrap: s.mesh.is_some() as u32, seams: (s.mesh.is_some() && self.seams.width() == s.w && self.seams.height()==s.h) as u32, straight: straight as u32 };
        let at: Vec<[u32; 5]> = tiles.iter().enumerate().filter(|(_, d)| **d).map(|(i, _)| [0, i as u32 % s.cols(), i as u32 / s.cols(), 0, 0]).collect();
        if at.is_empty() { return; }
        extras |= adjustments;
        // The ordinary case retains the original 48-byte layer descriptor
        // and shader. Only documents with these features build extra metadata.
        let lu = if extras {
            let mut active_group = None;
            let (mut group_id, mut strength) = (0,1.0);
            let layers = s.layers.iter().enumerate().map(|(i,l)| {
                if active_group != l.group {
                    active_group = l.group;
                    let g = l.group.and_then(|id|s.group(id));
                    (group_id, strength) = g.map_or((0,1.0), |g| (g.id,if g.visible {g.opacity} else {0.0}));
                }
                let mut base = Self::layer(l);
                base.flags |= ((l.mask_of.is_some() || (!adjustments && l.adjustment().is_some())) as u32) << 3;
                // The state guarantees that each mask directly follows its owner.
                let mask = s.layers.get(i+1).filter(|m|m.mask_of==Some(l.id) && m.visible).map_or(u32::MAX,|_|(i+1) as u32);
                LayerExtraU { base, group: group_id, group_opacity: strength, mask, pad: 0 }
            });
            if adjustments {
                let layers: Vec<LayerAdjustU> = layers.zip(s.layers.iter()).map(|(base,l)| {
                    let (kind,p0,p1,p2) = match l.adjustment() {
                        None => (0,0.0,0.0,0.0),
                        Some(a) if a.is_identity() => (4,0.0,0.0,0.0),
                        Some(Adjustment::HueSaturation{hue,saturation}) => (1,hue/360.0,saturation,0.0),
                        Some(Adjustment::BrightnessContrast{brightness,contrast}) => (2,brightness,contrast,0.0),
                        Some(Adjustment::Levels{black,white,gamma}) => (3,black,white,gamma),
                    };
                    LayerAdjustU { base,kind,p0,p1,p2 }
                }).collect();
                g.storage(&layers)
            } else {
                let layers: Vec<LayerExtraU> = layers.collect();
                g.storage(&layers)
            }
        } else {
            let mut layers: Vec<LayerU> = s.layers.iter().map(|l| {
                let mut u=Self::layer(l);
                // Existing plain shader skips a hidden clipped row without
                // disturbing the previous paint's clipping coverage.
                if l.adjustment().is_some(){u.flags=2;}
                u
            }).collect();
            if layers.is_empty() { layers.push(bytemuck::Zeroable::zeroed()); }
            g.storage(&layers)
        };
        let color = to.len()==1;
        let pipe = if adjustments {
            if color { pipes.comp_adjust_color() } else { pipes.comp_adjust_all() }
        } else { match (extras,color) {
            (false,true)=>pipes.comp_color(), (false,false)=>pipes.comp_all(),
            (true,true)=>pipes.comp_layer_color(), (true,false)=>pipes.comp_layer_all(),
        } };
        let (du, vb) = (g.uniform(&[doc]), g.vertices(&at));
        let group = g.group(&pipe.get_bind_group_layout(0), &[du.as_entire_binding(), R::TextureView(&pool.view()), lu.as_entire_binding(), self.codes.as_entire_binding(), R::TextureView(&view(&self.place)), R::TextureView(&view(&self.seams))]);
        let mut e = g.encoder();
        {
            let mut p = pass(&mut e, to, None);
            p.set_pipeline(pipe);
            p.set_bind_group(0, &group, &[]);
            p.set_vertex_buffer(0, vb.slice(..));
            p.draw(0..4, 0..at.len() as u32);
        }
        g.submit(e);
    }
    fn layer(l: &Layer) -> LayerU {
        let m = &l.mat;
        LayerU { opacity: l.opacity, blend: l.blend as u32, flags: l.visible as u32 | (l.clip as u32) << 1 | (m.on as u32) << 2, pattern: m.pattern, rough: 1.0 - m.shine, metal: m.metal, bump: m.bump, raise: m.raise, glow: m.glow, scale: m.scale.max(0.05), angle: m.angle, tint: m.tint }
    }

    /// The finished picture as it goes into a file: straight colour.
    pub fn export(&mut self, pipes: &Pipes, pool: &Pool, s: &State) -> Vec<u8> {self.read_composite(pipes,pool,s,true)}
    pub fn read_composite(&mut self,pipes:&Pipes,pool:&Pool,s:&State,straight:bool)->Vec<u8>{
        self.ready_place(s, false);
        let t = self.gpu.texture(s.w, s.h, 1, 1, 1, RGBA, U::RENDER_ATTACHMENT | U::COPY_SRC);
        self.draw(pipes, pool, s, &vec![true; s.count()], &[(&view(&t), Some([0.0; 4]))], straight);
        self.gpu.read(&t, 0, 0, 0, 0, s.w, s.h)
    }

    /// How steep one unit of height is, in pixels. The same everywhere, so files look like the preview.
    pub fn steep(w: u32) -> f32 { w as f32 / 1024.0 * 9.0 }

    /// Heights as a bump picture, for a part of it.
    pub fn normals(&self, pipes: &Pipes, x: u32, y: u32, w: u32, h: u32) -> wgpu::Texture {
        let t = self.gpu.texture(w, h, 1, 1, 1, RGBA, U::RENDER_ATTACHMENT | U::COPY_SRC);
        let pipe = pipes.normal();
        let u = self.gpu.uniform(&[x as f32, y as f32, Self::steep(self.height.width()), 0.0]);
        let g = self.gpu.group(&pipe.get_bind_group_layout(0), &[u.as_entire_binding(), R::TextureView(&view(&self.height))]);
        let mut e = self.gpu.encoder();
        {
            let v = view(&t);
            let mut p = pass(&mut e, &[(&v, Some([0.5, 0.5, 1.0, 1.0]))], None);
            p.set_pipeline(pipe);
            p.set_bind_group(0, &g, &[]);
            p.draw(0..3, 0..1);
        }
        self.gpu.submit(e);
        t
    }
    pub const TILE: u32 = TILE;
}
