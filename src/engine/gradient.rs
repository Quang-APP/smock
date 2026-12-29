//! A parametric gradient; the document is touched only when the draft is applied.
use super::{Engine, doc::{Kind, State}, pool::{Cel, TileRef}};
use crate::gpu::view;
use glam::Vec2;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, rc::Rc};
use wgpu::BindingResource as R;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GradientKind { #[default] Linear, Radial }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gradient {
    pub start: Vec2,
    pub end: Vec2,
    /// Straight RGBA stops. Interpolation is premultiplied to avoid unexpected halos.
    pub first: [f32; 4],
    pub last: [f32; 4],
    pub kind: GradientKind,
}
impl Gradient {
    pub fn checked(mut self) -> Option<Self> {
        let d = self.end - self.start;
        if !self.start.is_finite() || !self.end.is_finite() || !d.length_squared().is_finite() || d.length_squared() < 0.25 ||
            self.first.into_iter().chain(self.last).any(|n| !n.is_finite()) { return None; }
        self.first = self.first.map(|v| v.clamp(0., 1.));
        self.last = self.last.map(|v| v.clamp(0., 1.));
        Some(self)
    }
    pub fn t(&self, p: Vec2) -> f32 {
        let d = self.end - self.start;
        let delta = p - self.start;
        let len2 = d.length_squared().max(0.25);
        match self.kind { GradientKind::Linear => delta.dot(d) / len2, GradientKind::Radial => delta.length() / len2.sqrt() }.clamp(0., 1.)
    }
    pub fn premul(&self, t: f32) -> [f32; 4] {
        let t = t.clamp(0., 1.);
        let a = self.first[3] * (1. - t) + self.last[3] * t;
        std::array::from_fn(|i| if i == 3 { a } else { self.first[i] * self.first[3] * (1. - t) + self.last[i] * self.last[3] * t })
    }
    pub fn sample(&self, p: Vec2) -> [f32; 4] { self.premul(self.t(p)) }
    fn grey(mut self) -> Self {
        for c in [&mut self.first, &mut self.last] { let y = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11; c[..3].fill(y); }
        self
    }
    /// The exact range at pixel centres in a tile. Constant ends can be stored
    /// as solids (opaque) or skipped (transparent), rather than allocated as GPU tiles.
    fn range(&self, rect: [u32;4]) -> (f32, f32) {
        let [x0,y0,x1,y1] = rect;
        let a = Vec2::new(x0 as f32 + 0.5, y0 as f32 + 0.5);
        let b = Vec2::new(x1 as f32 - 0.5, y1 as f32 - 0.5);
        let corners = [a, b, Vec2::new(a.x,b.y), Vec2::new(b.x,a.y)];
        let v = corners.map(|p| self.t(p));
        let hi = v.into_iter().fold(0., f32::max);
        let lo = if self.kind == GradientKind::Radial { self.t(self.start.clamp(a,b)) } else { v.into_iter().fold(1., f32::min) };
        (lo, hi)
    }
    fn constant(&self, r: [u32;4]) -> Option<[f32;4]> {
        if self.first == self.last { return Some(self.first); }
        let (lo,hi) = self.range(r);
        if hi == 0. { Some(self.first) } else if lo == 1. { Some(self.last) } else { None }
    }
}

/// Gradient is raster paint, not an adjustment, vector object, or sticker.
/// Respect hidden mask owners/groups as well as the paint row.
pub fn target_available(state: &State) -> bool {
    state.layer().is_some_and(|l| matches!(l.kind,Kind::Paint)
        && l.visible
        && l.group.is_none_or(|g| state.group(g).is_some_and(|g| g.visible))
        && l.mask_of.is_none_or(|id| state.index(id).is_some_and(|i| state.layers[i].visible)))
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Op { first: [f32;4], last: [f32;4], start: [f32;2], axis: [f32;2], size: [f32;2], inv_len: f32, radial: u32, sel: u32, locked: u32, pad: [u32;2] }

impl Engine {
    /// Apply one gradient as one history entry. Does not allocate full-image
    /// color buffers; the tile shader reads old pixels and the selection only.
    pub fn gradient(&mut self, gradient: Gradient) -> bool {
        let Some(mut gradient) = gradient.checked() else { return false };
        if gradient.first[3] == 0. && gradient.last[3] == 0. { return false; }
        self.finish();
        if !target_available(&self.state) { return false; }
        let l = self.state.layer().unwrap().clone();
        if l.mask_of.is_some() { gradient = gradient.grey(); }
        let before = self.state.clone();
        let mut cels = (*l.cels).clone();
        let mut tiles = Vec::new();
        let mut changed = false;
        for i in 0..self.state.count() {
            if !self.selected(i) || (l.lock && l.cels[i].is_empty()) { continue; }
            if let Some(c) = gradient.constant(self.state.tile_rect(i)) {
                if c[3] == 0. { continue; }
                if c[3] == 1. && !l.lock && self.state.sel.is_none() {
                    let n = Cel::Solid(super::byte([c[0],c[1],c[2]]));
                    if !cels[i].same(&n) { cels[i] = n; changed = true; }
                    continue;
                }
            }
            tiles.push(i);
        }
        if !tiles.is_empty() {
            let sel = self.chosen();
            let d = gradient.end - gradient.start;
            let len = d.length();
            let op = Op { first: gradient.first, last: gradient.last, start: gradient.start.into(), axis: (d/len).into(), size: [self.state.w as f32, self.state.h as f32], inv_len: 1./len,
                radial: (gradient.kind == GradientKind::Radial) as u32, sel: sel.is_some() as u32, locked: l.lock as u32, pad: [0;2] };
            // Old and destination GPU tiles must be present before binding the pool,
            // which may grow as tiles are brought back.
            let mut fresh: HashMap<usize,TileRef> = HashMap::with_capacity(tiles.len());
            for &i in &tiles { self.pool.code(&l.cels[i]); }
            for &i in &tiles { let t = self.pool.fresh(); self.pool.slot(&t); fresh.insert(i,t); }
            let g = self.gpu.clone(); let blank = self.blank.clone();
            let (ub, v0, v1) = (g.uniform(&[op]), self.pool.view(), view(sel.as_ref().unwrap_or(&blank)));
            let pipe = self.pipes.gradient().clone();
            let group = g.group(&pipe.get_bind_group_layout(0), &[ub.as_entire_binding(), R::TextureView(&v0), R::TextureView(&v1)]);
            self.run(&tiles, &l.cels, &mut cels, &mut fresh, |p,n| { p.set_pipeline(&pipe); p.set_bind_group(0,&group,&[]); p.draw(0..4,0..n); });
            changed = true;
        }
        if !changed { return false; }
        self.state.layer_mut().unwrap().cels = Rc::new(cels);
        self.did("Gradient", before);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec2;
    #[test]
    fn linear_radial_and_premultiplied_stops() {
        let mut g = Gradient { start: vec2(2.,3.), end: vec2(12.,3.), first: [1.,0.,0.,1.], last: [0.,0.,1.,0.], kind: GradientKind::Linear };
        assert_eq!(g.t(vec2(7.,99.)),0.5);
        assert_eq!(g.sample(vec2(7.,99.)),[0.5,0.,0.,0.5]);
        assert_eq!(g.t(vec2(-50.,3.)),0.);
        assert_eq!(g.t(vec2(50.,3.)),1.);
        g.kind=GradientKind::Radial;
        assert_eq!(g.t(vec2(2.,8.)),0.5);
        assert_eq!(g.t(vec2(2.,-20.)),1.);
        assert!(g.constant([20,20,128,128]).is_some());
        assert!(g.constant([0,0,5,6]).is_none()); // includes the center
        g.end=g.start;
        assert!(g.checked().is_none());
    }
    #[test]
    fn tile_classification_keeps_constant_ends() {
        let g = Gradient { start: vec2(128.5,32.), end: vec2(256.5,32.), first:[1.,0.,0.,1.],last:[0.,0.,0.,0.],kind:GradientKind::Linear };
        assert_eq!(g.constant([0,0,128,128]),Some(g.first));
        assert_eq!(g.constant([128,0,256,128]),None);
        assert_eq!(g.constant([256,0,384,128]),Some(g.last));
    }
}
