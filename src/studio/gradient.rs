//! Gradients are drafts with two document-space handles. Nothing is painted
//! until Apply/Enter, so pointer motion, color changes and cancellation are cheap.
use super::{Studio, Tool, Pane, hand::Drag};
use crate::{engine::gradient::{Gradient, GradientKind, target_available}, i18n::tr};
use glam::Vec2;

#[derive(Clone, Copy, Debug)]
pub struct Draft { pub start: Vec2, pub end: Vec2, layer: u32, revision: u64 }

impl Studio {
    pub fn cancel_gradient(&mut self) -> bool {
        let had = self.gradient_draft.take().is_some();
        if matches!(self.hand.drag, Drag::Gradient { .. }) { self.hand.drag = Drag::None; }
        had
    }
    pub fn draft(&self) -> Option<Draft> {
        let d = self.gradient_draft?;
        (self.tool == Tool::Gradient && self.doc.is_some() && d.layer == self.engine.state.active && d.revision == self.engine.edits && target_available(&self.engine.state)).then_some(d)
    }
    pub fn gradient_colors(&self) -> ([f32;4], [f32;4]) {
        let (a,b) = if self.editing_mask() { ([self.mask_gray;3],[self.set.gradient_mask_end;3]) } else { (self.set.color,self.set.other) };
        let last_alpha = if self.set.gradient_fade { 0. } else { self.set.gradient_end_alpha };
        ([a[0], a[1], a[2], self.set.gradient_start_alpha], [b[0], b[1], b[2], last_alpha])
    }
    pub fn swap_gradient_colors(&mut self) {
        if self.editing_mask() { std::mem::swap(&mut self.mask_gray,&mut self.set.gradient_mask_end); }
        else { std::mem::swap(&mut self.set.color,&mut self.set.other); }
    }
    pub fn preview_gradient(&self) -> Option<Gradient> {
        let d = self.draft()?;
        let (first,last) = self.gradient_colors();
        Gradient { start: d.start, end: d.end, first, last, kind: self.set.gradient_kind }.checked()
    }
    pub fn apply_gradient(&mut self) -> bool {
        let Some(g) = self.preview_gradient() else { self.cancel_gradient(); return false };
        self.cancel_gradient();
        self.settle_down();
        let changed = self.engine.gradient(g);
        if changed { self.used(self.set.color); if !self.set.gradient_fade { self.used(self.set.other); } }
        changed
    }
    pub fn gradient_tool(&mut self) {
        self.go(Tool::Gradient);
        if self.has_model() && self.pane() == Pane::Model { self.set.pane = Pane::Both; }
    }
    fn gradient_point(&self, p: Vec2) -> Option<Vec2> {
        let p = self.to_sheet(p);
        p.is_finite().then(|| p.clamp(-self.size(), self.size() * 2.))
    }
    /// Returns a handle index if the pointer is close in screen space (not in
    /// document pixels, so handles keep the same target at every zoom).
    pub fn gradient_handle(&self, at: Vec2) -> Option<bool> {
        let d = self.draft()?;
        let a = self.from_sheet(d.start).distance(at);
        let b = self.from_sheet(d.end).distance(at);
        (a.min(b) <= 13.0 * self.scale).then_some(a < b)
    }
    pub(super) fn gradient_press(&mut self, at: Vec2) {
        if self.over_space(at) {
            self.say(tr("Use the flat texture pane for gradients"));
            self.hand.drag = Drag::Orbit;
            return;
        }
        if !self.over_sheet(at) { return; }
        if !target_available(&self.engine.state) { self.say(tr("Choose a visible paint layer or mask for gradients")); return; }
        let Some(p) = self.gradient_point(at) else { return };
        if let (Some(d), Some(start)) = (self.draft(), self.gradient_handle(at)) {
            self.hand.drag = Drag::Gradient { start, offset: if start { d.start-p } else { d.end-p } };
        } else {
            self.settle_down();
            self.gradient_draft = Some(Draft { start:p, end:p, layer:self.engine.state.active, revision:self.engine.edits });
            self.hand.drag = Drag::Gradient { start:false, offset:Vec2::ZERO };
        }
    }
    pub(super) fn gradient_moved(&mut self, start: bool, offset: Vec2, at: Vec2) {
        let Some(p) = self.gradient_point(at) else { return };
        let kind = self.set.gradient_kind;
        let shift = self.hand.mods.shift;
        let size = self.size();
        if let Some(d) = &mut self.gradient_draft {
            let mut p = (p + offset).clamp(-size, size*2.);
            if start {
                if kind == GradientKind::Radial { d.end += p-d.start; }
                d.start = p;
            } else {
                if shift {
                    let delta = p-d.start;
                    if delta.length_squared() > 0. {
                        let k = std::f32::consts::FRAC_PI_4;
                        p = d.start + Vec2::from_angle((delta.to_angle()/k).round()*k)*delta.length();
                    }
                }
                d.end=p;
            }
        }
    }
    pub(super) fn gradient_released(&mut self, start: bool, offset: Vec2, at: Vec2) {
        self.gradient_moved(start,offset,at);
        // A click is not an accidental full-image fill.
        if self.preview_gradient().is_none() { self.gradient_draft=None; }
    }
}
