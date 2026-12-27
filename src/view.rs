//! Draws the picture and the model into the window.
use crate::{engine::{Engine, Eye}, gpu::{Gpu, PipeOpts, pass, view}, mesh::Mesh};
use glam::{Mat3, Mat4, Vec2, Vec3};
use std::{cell::OnceCell, rc::Rc, sync::Arc};
use wgpu::{BindingResource as R, BlendState, CompareFunction as C, RenderPipeline, TextureFormat as F, TextureUsages as U, VertexStepMode as S};

/// How the flat picture lies in its part of the window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sheet { /// Where the middle of the picture is, in pixels from the middle of the area.
    pub pan: Vec2, pub zoom: f32, pub angle: f32, pub flip: bool }
impl Default for Sheet { fn default() -> Self { Self { pan: Vec2::ZERO, zoom: 1.0, angle: 0.0, flip: false } } }
impl Sheet {
    /// From pixels of the picture to pixels of the window. `area`: x, y, width, height.
    pub fn matrix(&self, area: [f32; 4], doc: Vec2) -> Mat3 {
        Mat3::from_translation(Vec2::new(area[0] + area[2] * 0.5, area[1] + area[3] * 0.5) + self.pan) * Mat3::from_angle(self.angle) * Mat3::from_scale(Vec2::new(if self.flip { -self.zoom } else { self.zoom }, self.zoom)) * Mat3::from_translation(-doc * 0.5)
    }
    /// `top`: how much of the area's upper end is covered by tools.
    pub fn fit(area: [f32; 4], doc: Vec2, top: f32) -> Self {
        let z = (area[2] * 0.88 / doc.x).min((area[3] - top) * 0.94 / doc.y).max(0.01);
        // Small pictures get whole steps, so that all pixels are the same size.
        Self { zoom: if z >= 2.0 { z.floor() } else { z }, pan: Vec2::new(0.0, top * 0.5), ..Self::default() }
    }
    /// Makes it larger or smaller while the point under `at` stays where it is.
    pub fn zoom_at(&mut self, area: [f32; 4], at: Vec2, k: f32) {
        let mid = Vec2::new(area[0] + area[2] * 0.5, area[1] + area[3] * 0.5);
        let z = (self.zoom * k).clamp(0.02, 128.0);
        let k = z / self.zoom;
        self.zoom = z;
        self.pan = at - mid + (self.pan - (at - mid)) * k;
    }
    pub fn turn_at(&mut self, area: [f32; 4], at: Vec2, by: f32) {
        let mid = Vec2::new(area[0] + area[2] * 0.5, area[1] + area[3] * 0.5);
        self.angle += by;
        self.pan = at - mid + Vec2::from_angle(by).rotate(self.pan - (at - mid));
    }
}

/// How the model is looked at.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Camera { pub target: Vec3, pub yaw: f32, pub pitch: f32, pub dist: f32, pub fov: f32 }
impl Default for Camera { fn default() -> Self { Self { target: Vec3::ZERO, yaw: 0.5, pitch: 0.25, dist: 5.0, fov: 0.6 } } }
impl Camera {
    pub fn fit(m: &Mesh) -> Self { let (a, b) = m.bounds(); let r = (b - a).length() * 0.5; Self { target: (a + b) * 0.5, dist: (r / (0.3f32).sin() * 1.02).max(1e-4), ..Self::default() } }
    pub fn dir(&self) -> Vec3 { Vec3::new(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), self.yaw.cos() * self.pitch.cos()) }
    pub fn eye(&self) -> Vec3 { self.target + self.dir() * self.dist }
    pub fn axes(&self) -> (Vec3, Vec3) { let r = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin()); (r, self.dir().cross(r)) }
    pub fn matrix(&self, w: f32, h: f32, size: f32) -> Mat4 {
        let near = (self.dist - size).max(self.dist * 0.02).max(1e-5);
        let far = self.dist + size * 1.5;
        let (_, up) = self.axes();
        Mat4::perspective_rh(self.fov, w / h.max(1.0), near, far) * Mat4::look_at_rh(self.eye(), self.target, up)
    }
    pub fn looking(&self) -> Eye { Eye { pos: self.eye(), dir: -self.dir(), ortho: false, flip: false } }
    /// The ray under a point of the area; and how wide a pixel is one unit away.
    pub fn ray(&self, area: [f32; 4], at: Vec2) -> (Vec3, Vec3) {
        let (r, u) = self.axes();
        let k = (self.fov * 0.5).tan() * 2.0 / area[3].max(1.0);
        let p = at - Vec2::new(area[0] + area[2] * 0.5, area[1] + area[3] * 0.5);
        (self.eye(), (-self.dir() + r * (p.x * k) - u * (p.y * k)).normalize())
    }
    pub fn pixel(&self, area: [f32; 4]) -> f32 { (self.fov * 0.5).tan() * 2.0 / area[3].max(1.0) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Look { Lit = 0, Toon = 1, Flat = 2 }

pub struct Colors { pub table: [f32; 3], pub check: [[f32; 3]; 2], pub line: [f32; 4] }

#[derive(Default)]
struct Pipes { canvas: OnceCell<RenderPipeline>, lines: OnceCell<RenderPipeline>, lines3: OnceCell<RenderPipeline>, model: OnceCell<RenderPipeline>, hull: OnceCell<RenderPipeline>, blit: OnceCell<RenderPipeline>, ring: OnceCell<RenderPipeline>, refs: OnceCell<RenderPipeline>, corner: OnceCell<RenderPipeline>, solid: OnceCell<(RenderPipeline, RenderPipeline, RenderPipeline)> }

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CanvasU { inv0: [f32; 4], inv1: [f32; 4], size: [f32; 2], zoom: f32, flags: u32, back: [f32; 4], a: [f32; 4], b: [f32; 4], origin: [f32; 2], scale: f32, dim: f32, t0: [f32; 4], t1: [f32; 4], t: [f32; 4], s: [f32; 4] }
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LineU { m: [[f32; 4]; 4], size: [f32; 2], width: f32, bias: f32, color: [f32; 4] }
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ModelU { m: [[f32; 4]; 4], eye: [f32; 4], light: [f32; 4], size: [f32; 2], look: u32, flags: u32, steep: f32, px: f32, outline: f32, mark: f32 }
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct RefU { mx: [f32; 4], crop: [f32; 4], fill: [f32; 4], half: [f32; 2], cells: [f32; 2], gray: f32, alpha: f32, shown: f32, grid: f32, scale: f32, mirrored: f32, pad: [f32; 2] }
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct OverU { at: [f32; 2], size: [f32; 2], r: f32, scale: f32, kind: u32, pad: u32 }

struct Shape { mesh: Rc<Mesh>, verts: wgpu::Buffer, count: u32, wire: Option<(wgpu::Buffer, wgpu::Buffer, u32, u32)> }
struct Space { ms: wgpu::Texture, depth: wgpu::Texture, flat: wgpu::Texture, key: Option<SpaceKey> }
#[derive(Clone, PartialEq)]
struct SpaceKey { cam: Camera, look: Look, wire: bool, crisp: bool, light: f32, version: u64, mesh: usize, back: [u32; 3] }

/// The solids of the perspective, as large as the view they lie in.
struct Solids { ms: wgpu::Texture, depth: wgpu::Texture, flat: wgpu::Texture, last: Option<crate::studio::scene::Drawn> }

pub struct View { solids: Option<Solids>,  gpu: Arc<Gpu>, pub format: F, pipes: Pipes, shape: Option<Shape>, space: Option<Space> }

pub struct SheetView<'a> { pub area: [f32; 4], pub sheet: &'a Sheet, pub wire: bool, pub grid: bool, pub dim: f32 }
pub struct SpaceView<'a> { pub area: [f32; 4], pub cam: &'a Camera, pub look: Look, pub wire: bool, pub crisp: bool, pub light: f32 }

impl View {
    pub fn new(gpu: &Arc<Gpu>, format: F) -> Self { Self { solids: None, gpu: gpu.clone(), format, pipes: Pipes::default(), shape: None, space: None } }

    /// Gives back what only the model view needs.
    pub fn no_model(&mut self) { self.shape = None; self.space = None; }

    fn shape(&mut self, m: &Rc<Mesh>, wire: bool) {
        if self.shape.as_ref().is_none_or(|s| !Rc::ptr_eq(&s.mesh, m)) {
            // Corners that share a place share a direction, or the cartoon line would tear open at hard edges.
            let mut sum = std::collections::HashMap::new();
            let key = |p: Vec3| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
            for t in 0..m.len() { let n = m.face_normal(t); for p in m.corners(t) { *sum.entry(key(p)).or_insert(Vec3::ZERO) += n; } }
            let mut v: Vec<[f32; 11]> = Vec::with_capacity(m.len() * 3);
            for t in 0..m.len() { let c = m.corners(t); for k in 0..3 {
                let (p, n, u, h) = (c[k], m.normal[t][k], m.uv[t][k], sum[&key(c[k])].normalize_or(m.normal[t][k]));
                v.push([p.x, p.y, p.z, n.x, n.y, n.z, u.x, u.y, h.x, h.y, h.z]);
            } }
            self.shape = Some(Shape { mesh: m.clone(), verts: self.gpu.vertices(&v), count: v.len() as u32, wire: None });
        }
        let s = self.shape.as_mut().unwrap();
        if wire && s.wire.is_none() {
            let mut seen = std::collections::HashSet::new();
            let (mut a, mut b): (Vec<[f32; 6]>, Vec<[f32; 6]>) = (vec![], vec![]);
            // The line across a four-cornered face is no edge anyone made: leave it out.
            let mut faces: std::collections::HashMap<([u32; 3], [u32; 3]), Vec<Vec3>> = std::collections::HashMap::new();
            let k3 = |p: Vec3| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
            for t in 0..m.len() { let c = m.corners(t); let n = m.face_normal(t); for e in 0..3 { let (x, y) = (k3(c[e]), k3(c[(e + 1) % 3])); faces.entry(if x < y { (x, y) } else { (y, x) }).or_default().push(n); } }
            for t in 0..m.len() { let (c, u) = (m.corners(t), m.uv[t]); for e in 0..3 {
                let f = (e + 1) % 3;
                let (x, y) = (k3(c[e]), k3(c[f]));
                let k = if x < y { (x, y) } else { (y, x) };
                let n = &faces[&k];
                if n.len() == 2 && n[0].dot(n[1]) > 0.9999 { continue; }
                b.push([u[e].x, u[e].y, 0.0, u[f].x, u[f].y, 0.0]);
                if seen.insert(k) { a.push([c[e].x, c[e].y, c[e].z, c[f].x, c[f].y, c[f].z]); }
            } }
            let none = [[0.0f32; 6]];
            s.wire = Some((self.gpu.vertices(if a.is_empty() { &none } else { &a }), self.gpu.vertices(if b.is_empty() { &none } else { &b }), a.len() as u32, b.len() as u32));
        }
    }

    fn lines(&self, cell: &OnceCell<RenderPipeline>, depth: bool) -> RenderPipeline {
        cell.get_or_init(|| {
            let a = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
            let o = PipeOpts { topology: wgpu::PrimitiveTopology::TriangleStrip, depth: depth.then_some((false, C::LessEqual)), samples: if depth { 4 } else { 1 }, ..Default::default() };
            self.gpu.pipeline(&self.gpu.shader("lines", &[include_str!("shaders/lines.wgsl")]), "vs", "fs", &[Some(wgpu::VertexBufferLayout { array_stride: 24, step_mode: S::Instance, attributes: &a })], &[(self.format, Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING))], o)
        }).clone()
    }

    /// The flat picture, into a pass that already covers the window.
    pub fn sheet(&mut self, p: &mut wgpu::RenderPass<'_>, e: &mut Engine, v: &SheetView<'_>, scale: f32, colors: &Colors, window: [u32; 2]) {
        let [x, y, w, h] = clamp_area(v.area, window);
        if w == 0 || h == 0 { return; }
        let doc = Vec2::new(e.state.w as f32, e.state.h as f32);
        let m = v.sheet.matrix(v.area, doc);
        let inv = m.inverse();
        let sel = e.selection_texture();
        let g = self.gpu.clone();
        // The faint picture: from pixels of the painting to 0..1 on it.
        let trace = e.state.trace.clone().filter(|t| t.lay.visible && t.lay.opacity > 0.0);
        let (mut t0, mut t1, mut t) = ([0.0; 4], [0.0; 4], [0.0; 4]);
        if let Some(k) = &trace {
            let l = &k.lay;
            let half = Vec2::from(l.half).abs().max(Vec2::splat(0.01)) * Vec2::new(l.half[0].signum(), l.half[1].signum());
            let m = (Mat3::from_translation(l.c.into()) * Mat3::from_angle(l.angle) * Mat3::from_scale(half * 2.0) * Mat3::from_translation(Vec2::splat(-0.5))).inverse();
            (t0, t1) = ([m.x_axis.x, m.y_axis.x, m.z_axis.x, 0.0], [m.x_axis.y, m.y_axis.y, m.z_axis.y, 0.0]);
            t = [l.opacity, l.gray as u32 as f32, (k.tex.width() as f32 / (half.x.abs() * 2.0 * v.sheet.zoom)).log2().max(0.0), if l.over { 2.0 } else { 1.0 }];
        }
        let pipe = self.pipes.canvas.get_or_init(|| g.pipeline(&g.shader("canvas", &[include_str!("shaders/canvas.wgsl")]), "vs", "fs", &[], &[(self.format, None)], PipeOpts::default())).clone();
        let c4 = |c: [f32; 3]| [c[0], c[1], c[2], 1.0];
        let u = g.uniform(&[CanvasU { inv0: [inv.x_axis.x, inv.y_axis.x, inv.z_axis.x, 0.0], inv1: [inv.x_axis.y, inv.y_axis.y, inv.z_axis.y, 0.0], size: doc.into(), zoom: v.sheet.zoom, flags: e.state.tiling as u32 | (v.grid as u32) << 1 | (sel.is_some() as u32) << 2, back: c4(colors.table), a: c4(colors.check[0]), b: c4(colors.check[1]), origin: [0.0, 0.0], scale, dim: v.dim, t0, t1, t, s: e.state.scene.as_ref().filter(|_| self.solids.is_some()).map_or([0.0; 4], |s| [if s.over { 2.0 } else { 1.0 }, s.strength, x as f32, y as f32]) }]);
        let group = g.group(&pipe.get_bind_group_layout(0), &[u.as_entire_binding(), R::TextureView(&view(&e.comp.color)), R::Sampler(&g.linear), R::TextureView(&view(sel.as_ref().unwrap_or(&e.comp.color))), R::TextureView(&view(trace.as_ref().map_or(&e.comp.color, |t| &t.tex))), R::TextureView(&view(self.solids.as_ref().map_or(&e.comp.color, |s| &s.flat)))]);
        p.set_scissor_rect(x, y, w, h);
        p.set_pipeline(&pipe);
        p.set_bind_group(0, &group, &[]);
        p.draw(0..3, 0..1);
        if v.wire && let Some(mesh) = e.state.mesh.clone() {
            self.shape(&mesh, true);
            let win = Vec2::new(window[0] as f32, window[1] as f32);
            // Picture place 0..1 to the window, to -1..1.
            let k = Mat3::from_translation(Vec2::new(-1.0, 1.0)) * Mat3::from_scale(Vec2::new(2.0 / win.x, -2.0 / win.y)) * m * Mat3::from_scale(doc);
            let m4 = Mat4::from_cols(k.x_axis.extend(0.0).truncate().extend(0.0), k.y_axis.extend(0.0).truncate().extend(0.0), glam::Vec4::new(0.0, 0.0, 1.0, 0.0), glam::Vec4::new(k.z_axis.x, k.z_axis.y, 0.0, 1.0));
            let pipe = self.lines(&self.pipes.lines, false);
            let u = g.uniform(&[LineU { m: m4.to_cols_array_2d(), size: win.into(), width: 1.0 * scale, bias: 0.0, color: colors.line }]);
            let group = g.group(&pipe.get_bind_group_layout(0), &[u.as_entire_binding()]);
            let (_, b, _, n) = self.shape.as_ref().unwrap().wire.as_ref().unwrap();
            p.set_pipeline(&pipe);
            p.set_bind_group(0, &group, &[]);
            p.set_vertex_buffer(0, b.slice(..));
            p.draw(0..4, 0..*n);
        }
        p.set_scissor_rect(0, 0, window[0], window[1]);
    }

    /// Draws the solids aside, if they changed. `None` gives back what they needed.
    pub fn solids(&mut self, d: Option<crate::studio::scene::Drawn>, area: [f32; 4]) {
        let Some(d) = d else { self.solids = None; return };
        let (w, h) = (area[2].round().max(1.0) as u32, area[3].round().max(1.0) as u32);
        if self.solids.as_ref().is_none_or(|s| s.flat.width() != w || s.flat.height() != h) { self.solids = Some(self.solid_room(w, h)); }
        if self.solids.as_ref().unwrap().last.as_ref() == Some(&d) { return; }
        self.solid_draw(self.solids.as_ref().unwrap(), &d);
        self.solids.as_mut().unwrap().last = Some(d);
    }
    fn solid_room(&self, w: u32, h: u32) -> Solids { let g = &self.gpu; let f = F::Rgba8Unorm; Solids { ms: g.texture(w, h, 1, 1, 4, f, U::RENDER_ATTACHMENT), depth: g.texture(w, h, 1, 1, 4, F::Depth32Float, U::RENDER_ATTACHMENT), flat: g.texture(w, h, 1, 1, 1, f, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC), last: None } }
    fn solid_draw(&self, s: &Solids, d: &crate::studio::scene::Drawn) {
        let g = &self.gpu;
        let (fill, back, front) = self.pipes.solid.get_or_init(|| {
            let m = g.shader("solids", &[include_str!("shaders/solids.wgsl")]);
            let a = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];
            let make = |write, cmp| g.pipeline(&m, "vs", "fs", &[Some(wgpu::VertexBufferLayout { array_stride: 28, step_mode: S::Vertex, attributes: &a })], &[(F::Rgba8Unorm, Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING))], PipeOpts { depth: Some((write, cmp)), samples: 4, ..Default::default() });
            (make(true, C::Less), make(false, C::Always), make(false, C::LessEqual))
        });
        let mut e = g.encoder();
        {
            let (ms, flat, depth) = (view(&s.ms), view(&s.flat), view(&s.depth));
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &ms, depth_slice: None, resolve_target: Some(&flat), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            });
            if !d.v.is_empty() {
                let b = g.vertices(&d.v);
                p.set_vertex_buffer(0, b.slice(..));
                let n = d.v.len() as u32;
                for (pipe, r) in [(fill, 0..d.fills), (back, d.fills..d.fills + d.hidden), (front, d.fills + d.hidden..n)] { if !r.is_empty() { p.set_pipeline(pipe); p.draw(r, 0..1); } }
            }
        }
        g.submit(e);
    }
    /// The solids at the picture's own size, piece by piece, as pixels.
    pub fn solids_flat(&self, draw: &dyn Fn(f32, f32, f32, f32) -> crate::studio::scene::Drawn, w: u32, h: u32) -> Vec<u8> {
        const PART: u32 = 1024;
        let mut out = vec![0u8; (w * h * 4) as usize];
        for y in (0..h).step_by(PART as usize) { for x in (0..w).step_by(PART as usize) {
            let (tw, th) = (PART.min(w - x), PART.min(h - y));
            let s = self.solid_room(tw, th);
            self.solid_draw(&s, &draw(x as f32, y as f32, tw as f32, th as f32));
            let px = self.gpu.read(&s.flat, 0, 0, 0, 0, tw, th);
            for r in 0..th { let row = &px[(r * tw * 4) as usize..((r + 1) * tw * 4) as usize]; let o = (((y + r) * w + x) * 4) as usize; out[o..o + row.len()].copy_from_slice(row); }
        } }
        for c in out.chunks_exact_mut(4) { let a = c[3] as u32; if a > 0 && a < 255 { for v in &mut c[..3] { *v = ((*v as u32 * 255 + a / 2) / a).min(255) as u8; } } }
        out
    }

    /// Draws the model aside, if anything about it changed since the last time.
    pub fn space(&mut self, e: &Engine, v: &SpaceView<'_>, scale: f32, colors: &Colors) {
        let Some(mesh) = e.state.mesh.clone() else { return };
        let (w, h) = (v.area[2].round().max(1.0) as u32, v.area[3].round().max(1.0) as u32);
        let g = self.gpu.clone();
        if self.space.as_ref().is_none_or(|s| s.flat.width() != w || s.flat.height() != h) {
            let tmp = U::RENDER_ATTACHMENT;
            self.space = Some(Space { ms: g.texture(w, h, 1, 1, 4, self.format, tmp), depth: g.texture(w, h, 1, 1, 4, F::Depth32Float, tmp), flat: g.texture(w, h, 1, 1, 1, self.format, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC), key: None });
        }
        let key = SpaceKey { cam: *v.cam, look: v.look, wire: v.wire, crisp: v.crisp, light: v.light, version: e.comp.version, mesh: Rc::as_ptr(&mesh) as usize, back: colors.table.map(f32::to_bits) };
        if self.space.as_ref().unwrap().key.as_ref() == Some(&key) { return; }
        self.shape(&mesh, v.wire);
        let (a, b) = mesh.bounds();
        let size = (b - a).length();
        let m = v.cam.matrix(w as f32, h as f32, size);
        let make = |vs: &str, fs: &str, cull, bias| {
            let a = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3];
            g.pipeline(&g.shader("model", &[include_str!("shaders/model.wgsl")]), vs, fs, &[Some(wgpu::VertexBufferLayout { array_stride: 44, step_mode: S::Vertex, attributes: &a })], &[(self.format, None)], PipeOpts { depth: Some((true, C::LessEqual)), cull, bias, samples: 4, ..Default::default() })
        };
        let pipe = self.pipes.model.get_or_init(|| make("vs", "fs", None, 0)).clone();
        // The light hangs beside the one who looks, so the front is never in the dark.
        let yaw = v.cam.yaw * 0.6 + v.light;
        let light = Vec3::new((yaw + 0.55).sin() * 0.8, 0.75, (yaw + 0.55).cos() * 0.8);
        let u = g.uniform(&[ModelU { m: m.to_cols_array_2d(), eye: v.cam.eye().extend(1.0).into(), light: light.extend(0.0).into(), size: [w as f32, h as f32], look: v.look as u32, flags: v.crisp as u32, steep: crate::engine::comp::Comp::steep(e.state.w), px: e.state.w as f32, outline: 1.6 * scale, mark: 0.0 }]);
        let (t0, t1, t2) = (view(&e.comp.color), view(&e.comp.mat), view(&e.comp.height));
        let res = [u.as_entire_binding(), R::TextureView(&t0), R::TextureView(&t1), R::TextureView(&t2), R::Sampler(&g.linear), R::Sampler(&g.nearest)];
        let group = g.group(&pipe.get_bind_group_layout(0), &res[..5]);
        let shape = self.shape.as_ref().unwrap();
        let space = self.space.as_ref().unwrap();
        let mut enc = g.encoder();
        {
            let (ms, flat, depth) = (view(&space.ms), view(&space.flat), view(&space.depth));
            let [r, gr, bl] = colors.table;
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &ms, depth_slice: None, resolve_target: Some(&flat), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: r as f64, g: gr as f64, b: bl as f64, a: 1.0 }), store: wgpu::StoreOp::Discard } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            });
            p.set_vertex_buffer(0, shape.verts.slice(..));
            p.set_pipeline(&pipe);
            p.set_bind_group(0, &group, &[]);
            p.draw(0..shape.count, 0..1);
            if v.look == Look::Toon {
                let hull = self.pipes.hull.get_or_init(|| make("vs_hull", "fs_hull", Some(wgpu::Face::Front), 0));
                let res = [(0, 0), (1, 1), (4, 4)].map(|(b, i): (u32, usize)| wgpu::BindGroupEntry { binding: b, resource: res[i].clone() });
                let group = g.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &hull.get_bind_group_layout(0), entries: &res });
                p.set_pipeline(hull);
                p.set_bind_group(0, &group, &[]);
                p.draw(0..shape.count, 0..1);
            }
            if v.wire {
                let pipe = self.lines(&self.pipes.lines3, true);
                let u = g.uniform(&[LineU { m: m.to_cols_array_2d(), size: [w as f32, h as f32], width: 1.0 * scale, bias: 0.0006, color: [0.0, 0.0, 0.0, 0.4] }]);
                let group = g.group(&pipe.get_bind_group_layout(0), &[u.as_entire_binding()]);
                let (b, _, n, _) = shape.wire.as_ref().unwrap();
                p.set_pipeline(&pipe);
                p.set_bind_group(0, &group, &[]);
                p.set_vertex_buffer(0, b.slice(..));
                p.draw(0..4, 0..*n);
            }
        }
        g.submit(enc);
        self.space.as_mut().unwrap().key = Some(key);
    }
    /// The model as it was last drawn, for a picture of it.
    pub fn space_picture(&self) -> Option<&wgpu::Texture> { self.space.as_ref().map(|s| &s.flat) }
    pub fn put_space(&mut self, p: &mut wgpu::RenderPass<'_>, area: [f32; 4], window: [u32; 2]) {
        let Some(s) = &self.space else { return };
        let (x, y) = (area[0].round().max(0.0), area[1].round().max(0.0));
        if x as u32 >= window[0] || y as u32 >= window[1] { return; }
        let g = &self.gpu;
        let pipe = self.pipes.blit.get_or_init(|| g.pipeline(&g.shader("blit", &[include_str!("shaders/blit.wgsl")]), "vs", "fs", &[], &[(self.format, None)], PipeOpts::default()));
        let group = g.group(&pipe.get_bind_group_layout(0), &[R::TextureView(&view(&s.flat)), R::Sampler(&g.nearest)]);
        p.set_viewport(x, y, s.flat.width() as f32, s.flat.height() as f32, 0.0, 1.0);
        p.set_scissor_rect(x as u32, y as u32, s.flat.width().min(window[0] - x as u32), s.flat.height().min(window[1] - y as u32));
        p.set_pipeline(pipe);
        p.set_bind_group(0, &group, &[]);
        p.draw(0..3, 0..1);
        p.set_viewport(0.0, 0.0, window[0] as f32, window[1] as f32, 0.0, 1.0);
        p.set_scissor_rect(0, 0, window[0], window[1]);
    }

    /// The pictures of the board.
    pub fn refs(&self, p: &mut wgpu::RenderPass<'_>, list: &[crate::studio::refs::Draw], grid: f32, fill: [f32; 3], back: [f32; 3], scale: f32, area: [f32; 4], window: [u32; 2]) {
        let [x, y, w, h] = clamp_area(area, window);
        if w == 0 || h == 0 { return; }
        let g = &self.gpu;
        let pipe = self.pipes.refs.get_or_init(|| g.pipeline(&g.shader("refs", &[include_str!("shaders/refs.wgsl")]), "vs", "fs", &[], &[(self.format, Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING))], PipeOpts { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() }));
        let win = g.uniform(&[[window[0] as f32, window[1] as f32, 0.0, 0.0]]);
        let none = g.texture(1, 1, 1, 1, 1, F::Rgba8Unorm, U::TEXTURE_BINDING | U::COPY_DST);
        p.set_scissor_rect(x, y, w, h);
        p.set_pipeline(pipe);
        // The board's own ground, then what lies on it.
        let ground = crate::studio::refs::Draw { tex: None, c: Vec2::new(area[0] + area[2] * 0.5, area[1] + area[3] * 0.5), half: Vec2::new(area[2], area[3]), turn: 0.0, mirrored: false, crop: [0.0, 0.0, 1.0, 1.0], gray: 0.0, alpha: 1.0, shown: 0.0, cells: Vec2::ONE };
        for (i, d) in std::iter::once(&ground).chain(list).enumerate() {
            let fill = if i == 0 { back } else { fill };
            let (s, c) = d.turn.sin_cos();
            let u = g.uniform(&[RefU { mx: [d.c.x, d.c.y, c, s], crop: d.crop, fill: [fill[0], fill[1], fill[2], 1.0], half: d.half.into(), cells: d.cells.into(), gray: d.gray, alpha: d.alpha, shown: d.shown, grid, scale, mirrored: d.mirrored as u32 as f32, pad: [0.0; 2] }]);
            let t = d.tex.as_ref().unwrap_or(&none);
            p.set_bind_group(0, &g.group(&pipe.get_bind_group_layout(0), &[u.as_entire_binding(), win.as_entire_binding(), R::TextureView(&view(t)), R::Sampler(&g.linear)]), &[]);
            p.draw(0..4, 0..1);
        }
        p.set_scissor_rect(0, 0, window[0], window[1]);
    }
    /// The brush's outline under the pen. Kind: 0 ring, 1 square, 2 cross.
    pub fn ring(&self, p: &mut wgpu::RenderPass<'_>, at: Vec2, r: f32, kind: u32, scale: f32, area: [f32; 4], window: [u32; 2]) {
        let [x, y, w, h] = clamp_area(area, window);
        if w == 0 || h == 0 { return; }
        let g = &self.gpu;
        let pipe = self.pipes.ring.get_or_init(|| g.pipeline(&g.shader("over", &[include_str!("shaders/over.wgsl")]), "vs", "fs", &[], &[(self.format, Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING))], PipeOpts { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() }));
        let u = g.uniform(&[OverU { at: at.into(), size: [window[0] as f32, window[1] as f32], r, scale, kind, pad: 0 }]);
        p.set_scissor_rect(x, y, w, h);
        p.set_pipeline(pipe);
        p.set_bind_group(0, &g.group(&pipe.get_bind_group_layout(0), &[u.as_entire_binding()]), &[]);
        p.draw(0..4, 0..1);
        p.set_scissor_rect(0, 0, window[0], window[1]);
    }
    /// Cuts the window's corners round.
    pub fn corners(&self, p: &mut wgpu::RenderPass<'_>, r: f32, window: [u32; 2]) {
        let g = &self.gpu;
        use wgpu::{BlendComponent, BlendFactor as B, BlendOperation as O};
        let keep = BlendComponent { src_factor: B::Zero, dst_factor: B::Src, operation: O::Add };
        let keep_a = BlendComponent { src_factor: B::Zero, dst_factor: B::SrcAlpha, operation: O::Add };
        let pipe = self.pipes.corner.get_or_init(|| g.pipeline(&g.shader("over", &[include_str!("shaders/over.wgsl")]), "vs_full", "fs_corner", &[], &[(self.format, Some(BlendState { color: keep, alpha: keep_a }))], PipeOpts::default()));
        let u = g.uniform(&[OverU { at: [0.0; 2], size: [window[0] as f32, window[1] as f32], r, scale: 1.0, kind: 0, pad: 0 }]);
        p.set_pipeline(pipe);
        p.set_bind_group(0, &g.group(&pipe.get_bind_group_layout(0), &[u.as_entire_binding()]), &[]);
        let k = (r.ceil() as u32 + 1).min(window[0] / 2).min(window[1] / 2).max(1);
        for (x, y) in [(0, 0), (window[0] - k, 0), (0, window[1] - k), (window[0] - k, window[1] - k)] { p.set_scissor_rect(x, y, k, k); p.draw(0..3, 0..1); }
        p.set_scissor_rect(0, 0, window[0], window[1]);
    }
    pub fn clear(&self, e: &mut wgpu::CommandEncoder, to: &wgpu::TextureView, c: [f32; 3]) { pass(e, &[(to, Some([c[0] as f64, c[1] as f64, c[2] as f64, 1.0]))], None); }
}

fn clamp_area(a: [f32; 4], w: [u32; 2]) -> [u32; 4] {
    let x0 = a[0].round().clamp(0.0, w[0] as f32) as u32; let y0 = a[1].round().clamp(0.0, w[1] as f32) as u32;
    let x1 = (a[0] + a[2]).round().clamp(0.0, w[0] as f32) as u32; let y1 = (a[1] + a[3]).round().clamp(0.0, w[1] as f32) as u32;
    [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
}
