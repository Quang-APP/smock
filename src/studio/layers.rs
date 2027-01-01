//! Layers, shapes and what else changes the picture without a brush.
use super::*;
use crate::vector::Geo;
use crate::{engine::pool::Cel, mesh::{bake, transfer, unwrap}, vector::{self, Shape}};
use glam::Vec3;

pub struct Thumb { pub tex: egui::TextureHandle, pub of: usize, pub at: Instant }

impl Studio {
    pub fn add_layer(&mut self) { self.settle_down(); let n = self.engine.state.layers.len() + 1; self.engine.change("New layer", |s| { s.add(format!("{} {n}", tr("Layer"))); }); }
    pub fn add_adjustment(&mut self, value: Adjustment) {
        if !value.valid() { return; }
        self.settle_down(); self.shape = None;
        if self.tracing { self.go(Tool::Brush); }
        self.engine.change("New adjustment layer", |s| { s.add_adjustment(tr(value.name()), value); });
        let full=self.engine.state.mesh.is_some() || self.engine.state.layers.iter().any(|l|l.mat.on);
        self.engine.pipes.prepare_adjust(full);
    }
    pub fn change_adjustment(&mut self, id: u32, value: Adjustment, dragging: bool) {
        if !value.valid() || self.engine.state.index(id).and_then(|i|self.engine.state.layers[i].adjustment()).is_none_or(|a|a==value) { return; }
        if self.engine.lifted() { self.settle_down(); }
        let label = "Adjustment layer";
        self.engine.adjust(label, dragging && self.again == Some(label), |s| {
            if let Some(l)=s.edit(id) { l.kind=Kind::Adjustment(value); }
        });
        self.again = if dragging { Some(label) } else { None };
    }
    pub fn can_drop_layer(&self, id: u32) -> bool { !self.held(id) && self.engine.state.index(id).is_some_and(|i| self.engine.state.layers[i].mask_of.is_some() || self.engine.state.paint_count() > 1) }
    pub fn drop_layer(&mut self, id: u32) {
        if !self.can_drop_layer(id) { return; }
        self.settle_down(); self.shape = None; self.engine.change("Delete layer", |s| s.remove(id));
    }
    pub fn copy_layer(&mut self, id: u32) {
        if self.engine.state.sel.is_some() && id == self.engine.state.active && self.copy_selected() { return; }
        if self.engine.state.index(id).is_none_or(|i| self.engine.state.layers[i].mask_of.is_some()) { return; }
        self.settle_down(); self.engine.change("Duplicate layer", |s| s.duplicate(id, tr("copy")));
    }
    /// What is selected, on a layer of its own right above, in the same place.
    fn copy_selected(&mut self) -> bool {
        let Some(l) = self.engine.state.layer().cloned() else { return false };
        let Some(sel) = self.engine.state.sel.clone() else { return false };
        if l.adjustment().is_some() || l.mask_of.is_some() { return false; }
        self.settle_down();
        let mut px = self.engine.layer_pixels(&l);
        for (p, m) in px.chunks_exact_mut(4).zip(&sel.px) { p[3] = (p[3] as u32 * *m as u32 / 255) as u8; if p[3] == 0 { p.fill(0); } }
        if px.chunks_exact(4).all(|p| p[3] == 0) { self.say(tr("There is no paint inside the selection")); return true; }
        let cels = Rc::new(self.engine.cels_from(&px));
        self.engine.change("Copy to new layer", |s| { let n = format!("{} {}", l.name, tr("copy")); let x = s.add(n); (x.cels, x.opacity, x.blend, x.mat) = (cels, l.opacity, l.blend, l.mat); s.sel = None; });
        true
    }
    pub fn pick_layer(&mut self, id: u32) {
        if self.tracing { self.go(Tool::Brush); }
        if self.engine.state.active == id && !self.several() || self.engine.state.index(id).is_none() { return; }
        self.with = Default::default();
        self.settle_down(); self.shape = None; self.engine.state.active = id;
        if self.editing_mask() { self.go(Tool::Brush); }
        else if self.tool == Tool::Move { self.take_up(); }
    }
    /// Its new place counted from the bottom.
    pub fn move_layer(&mut self, id: u32, to: usize) {
        let Some(i) = self.engine.state.index(id) else { return };
        if self.engine.state.layers[i].mask_of.is_some() || i == to || to >= self.engine.state.layers.len() { return; }
        self.settle_down();
        self.engine.change("Move layer", |s| s.move_pair(id, to));
    }
    pub fn add_layer_mask(&mut self, id: u32) {
        let Some(owner) = self.engine.state.owner(id) else { return };
        if let Some(m) = self.engine.state.mask_for(owner) { self.pick_layer(m); return; }
        self.settle_down(); self.shape = None;
        self.engine.change("Add layer mask", |s| { s.add_mask(owner, tr("Layer mask")); });
        self.mask_gray = 0.0; self.go(Tool::Brush);
    }
    pub fn make_group(&mut self, id: u32) {
        if self.engine.state.index(id).is_none_or(|i| self.engine.state.layers[i].group.is_some() || self.engine.state.layers[i].mask_of.is_some()) { return; }
        self.settle_down();
        let name = format!("{} {}", tr("Group"), self.engine.state.groups.len() + 1);
        self.engine.change("New layer group", |s| { s.new_group(id, name); });
    }
    pub fn assign_group(&mut self, id: u32, group: Option<u32>) {
        if self.engine.state.index(id).is_none_or(|i| self.engine.state.layers[i].group == group) { return; }
        self.settle_down(); self.engine.change("Move to group", |s| s.assign_group(id, group));
    }
    pub fn ungroup(&mut self, id: u32) {
        self.settle_down(); self.engine.change("Ungroup", |s| s.ungroup(id));
    }
    pub fn group_move(&mut self, id: u32, up: bool) {
        self.settle_down(); self.engine.change("Move group", |s| s.move_group(id, up));
    }
    pub fn group_edit(&mut self, id: u32, label: &'static str, again: bool, f: impl FnOnce(&mut crate::engine::doc::Group)) {
        if self.engine.lifted() { self.settle_down(); }
        self.engine.adjust(label, again, |s| if let Some(g) = s.group_mut(id) { f(g); });
        self.again = if again { Some(label) } else { None };
    }
    /// Changes something about a layer. While a slider is pulled, all of it is one step.
    pub fn layer(&mut self, id: u32, label: &'static str, f: impl FnOnce(&mut Layer)) {
        if self.engine.lifted() { self.settle_down(); }
        let again = self.again == Some(label);
        self.engine.adjust(label, again, |s| if let Some(l) = s.edit(id) { f(l) });
        self.again = Some(label);
    }
    pub fn can_merge(&self, id: u32) -> bool {
        let s = &self.engine.state;
        s.index(id).is_some_and(|i| i > 0 && { let (a, b) = (&s.layers[i], &s.layers[i - 1]); matches!(b.kind, Kind::Paint) && !a.hold && !b.hold && a.adjustment().is_none() && !a.mat.on && !b.mat.on && a.blend==Blend::Normal && b.blend==Blend::Normal && !a.clip && !b.clip && a.visible && b.visible && a.group.is_none() && b.group.is_none() && a.mask_of.is_none() && b.mask_of.is_none() && s.mask_for(a.id).is_none() && s.mask_for(b.id).is_none() })
    }
    pub fn merge(&mut self, id: u32) {
        self.settle_down();
        if self.barred(id) { return; }
        if !self.can_merge(id) { self.say(tr("Merge requires visible normal layers without clipping, masks or materials")); return; }
        let i = self.engine.state.index(id).unwrap();
        let mut two = self.engine.state.clone();
        // Source-over of normal unclipped layers is associative. Bake BOTH original
        // opacities and reset the resulting layer to full opacity.
        two.layers = vec![two.layers[i-1].clone(), two.layers[i].clone()];
        two.mesh = None;
        for l in &mut two.layers { Rc::make_mut(l).mat = Material::default(); }
        let px = self.engine.comp.export(&self.engine.pipes, &self.engine.pool, &two);
        self.engine.comp.forget();
        let cels = Rc::new(self.engine.cels_from(&px));
        self.engine.change("Merge", |s| { s.layers.remove(i); let l = Rc::make_mut(&mut s.layers[i - 1]); l.cels = cels; l.opacity=1.0; l.blend=Blend::Normal; s.active = l.id; });
    }
    /// Shapes or a sticker become ordinary paint.
    pub fn to_paint(&mut self, id: u32) {
        if self.engine.state.index(id).is_some_and(|i| self.engine.state.layers[i].adjustment().is_some()) { return; }
        if self.barred(id) { return; }
        self.settle_down(); self.shape = None; self.engine.change("Convert to paint", |s| if let Some(l) = s.edit(id) { l.kind = Kind::Paint; });
    }
    pub fn set_material(&mut self, id: u32, i: Option<usize>) {
        if self.engine.state.index(id).is_some_and(|i| self.engine.state.layers[i].mask_of.is_some() || self.engine.state.layers[i].adjustment().is_some()) { return; }
        self.again = None;
        let mat = i.map_or(Material::default(), |i| stock::STUFF[i].mat);
        let Some(l) = self.engine.state.layers.iter().find(|l| l.id == id).cloned() else { return };
        if self.set.material_new && !l.is_blank() {
            if mat == l.mat { return; }
            self.settle_down();
            self.shape = None;
            let n = self.engine.state.layers.len() + 1;
            self.engine.change("New layer", |s| s.add(format!("{} {n}", tr("Layer"))).mat = mat);
        } else { self.layer(id, "Material", |l| l.mat = mat); }
        self.again = None;
    }

    // ---- the whole picture ----

    pub fn resize(&mut self, w: u32, h: u32, scale: bool) {
        self.settle_down();
        self.shape = None;
        let max = self.gpu.max_size.min(16384);
        let (w, h) = (w.clamp(1, max), h.clamp(1, max));
        let (ow, oh) = (self.engine.state.w, self.engine.state.h);
        if (w, h) == (ow, oh) { return; }
        let model = self.has_model();
        let scale = scale || model;
        let crisp = self.crisp();
        let mut next = self.engine.state.clone();
        (next.w, next.h, next.sel) = (w, h, None);
        let (kx, ky) = (w as f32 / ow as f32, h as f32 / oh as f32);
        if let Some(s) = &mut next.scene { let s = Rc::make_mut(s); let off = if scale { [0.0; 2] } else { [((w as f32 - ow as f32) * 0.5).floor(), ((h as f32 - oh as f32) * 0.5).floor()] }; let (kx, ky) = if scale { (kx, ky) } else { (1.0, 1.0) }; for v in &mut s.v { *v = [v[0] * kx + off[0], v[1] * ky + off[1]]; } s.depth *= kx; }
        if let Some(t) = &mut next.trace { let l = &mut Rc::make_mut(t).lay; if scale { l.c = [l.c[0] * kx, l.c[1] * ky]; l.half = [l.half[0] * kx, l.half[1] * ky]; } else { l.c = [l.c[0] + ((w as f32 - ow as f32) * 0.5).floor(), l.c[1] + ((h as f32 - oh as f32) * 0.5).floor()]; } }
        let k = vec2(w as f32 / ow as f32, h as f32 / oh as f32);
        let off = (vec2(w as f32, h as f32) - vec2(ow as f32, oh as f32)) * 0.5;
        let off = off.floor();
        for i in 0..next.layers.len() {
            let l = self.engine.state.layers[i].clone();
            let n = Rc::make_mut(&mut next.layers[i]);
            n.joint = n.joint.map(|j| (if scale { Vec2::from(j) * k } else { Vec2::from(j) + off }).into());
            let paint = matches!(l.kind, Kind::Paint);
            n.cels = Rc::new(vec![Cel::Empty; next_count(w, h)]);
            match &mut n.kind {
                Kind::Vector(v) => for s in Rc::make_mut(v) { let (c, half, a) = (Vec2::from(s.c), Vec2::from(s.half), s.angle); if scale { s.width *= k.min_element(); s.place(c * k, half * k, a); } else { s.place(c + off, half, a); } },
                Kind::Sticker(s) => if let Place::Flat { x, y, w, h, .. } = &mut Rc::make_mut(s).place { if scale { *x *= k.x; *y *= k.y; *w *= k.x; *h *= k.y; } else { *x += off.x; *y += off.y; } },
                Kind::Paint | Kind::Adjustment(_) => {}
            }
            if !paint { continue; }
            let first = match l.cels.first() { Some(Cel::Solid(c)) if l.cels.iter().all(|x| matches!(x, Cel::Solid(d) if d == c)) => Some(*c), _ => None };
            if let Some(c) = first && scale { n.cels = Rc::new(vec![Cel::Solid(c); next_count(w, h)]); continue; }
            let px = self.engine.layer_pixels(&l);
            let out = resample(&px, ow, oh, w, h, if scale { None } else { Some(off) }, crisp);
            let cels = Rc::new(crate::engine::cels_from(&self.engine.pool, &next, &out));
            Rc::make_mut(&mut next.layers[i]).cels = cels;
        }
        self.engine.change("Resize", |s| *s = next);
        let ids: Vec<u32> = self.engine.state.layers.iter().filter(|l| matches!(l.kind, Kind::Vector(_) | Kind::Sticker(_))).map(|l| l.id).collect();
        for id in ids {
            match self.engine.state.layers[self.engine.state.index(id).unwrap()].kind.clone() {
                Kind::Vector(v) => { let mut c = vec![Cel::Empty; next_count(w, h)]; vector::raster(&self.engine.pool, &self.engine.state, &v, &mut c, None); self.engine.state.edit(id).unwrap().cels = Rc::new(c); }
                _ => self.engine.draw_sticker(id),
            }
        }
        self.fit(false);
    }

    // ---- the model ----

    /// Another shape or another layout, with the paint carried over.
    pub fn replace_mesh(&mut self, new: Mesh, label: &'static str) {
        self.settle_down();
        let Some(old) = self.engine.state.mesh.clone() else { return };
        let (w, h) = (self.engine.state.w, self.engine.state.h);
        let mut next = self.engine.state.clone();
        next.sel = None;
        let soft = !self.crisp();
        if let transfer::Move::From(from) = transfer::plan(&old, &new, w, h) {
            let owner = self.owners().unwrap();
            for i in 0..next.layers.len() {
                let l = self.engine.state.layers[i].clone();
                if !matches!(l.kind, Kind::Paint) || l.is_blank() { continue; }
                let one = match l.cels.first() { Some(Cel::Solid(c)) => l.cels.iter().all(|x| matches!(x, Cel::Solid(d) if d == c)), _ => false };
                if one { continue; }
                let px = transfer::carry(&self.engine.layer_pixels(&l), &from, &owner, w, h, soft);
                Rc::make_mut(&mut next.layers[i]).cels = Rc::new(self.engine.cels_from(&px));
            }
        }
        for l in &mut next.layers {
            if let Kind::Sticker(s) = &l.kind && let Place::Model { at, .. } = s.place && let Some((p, n)) = transfer::follow(&old, &new, Vec3::from(at)) {
                let mut s = (**s).clone();
                if let Place::Model { at, normal, .. } = &mut s.place { *at = p.into(); *normal = n.into(); }
                Rc::make_mut(l).kind = Kind::Sticker(Rc::new(s));
            }
        }
        next.mesh = Some(Rc::new(new));
        self.engine.change(label, |s| *s = next);
        let ids: Vec<u32> = self.engine.state.layers.iter().filter(|l| matches!(l.kind, Kind::Sticker(_))).map(|l| l.id).collect();
        for id in ids { self.engine.draw_sticker(id); }
        self.engine.comp.forget();
        self.send_layout();
    }
    pub fn unwrap(&mut self) {
        let Some(m) = self.engine.state.mesh.clone() else { return };
        self.settle_down();
        let m = (*m).clone();
        self.job("Unwrapping", move |_| News::Unwrapped(unwrap::unwrap(&m)));
    }
    pub fn creases(&mut self) {
        let Some(m) = self.engine.state.mesh.clone() else { return };
        self.settle_down();
        let (m, w, h) = ((*m).clone(), self.engine.state.w, self.engine.state.h);
        self.job("Shading creases", move |p| News::Creases(bake::creases(&m, w, h, 0.22, p), w, h));
    }
    pub(super) fn add_creases(&mut self, v: &[f32], w: u32, h: u32) {
        if (w, h) != (self.engine.state.w, self.engine.state.h) || self.engine.stroking() { return; }
        self.settle_down();
        // A deep, slightly warm shade looks better than grey or black.
        let px: Vec<u8> = v.iter().flat_map(|v| [46, 30, 52, ((1.0 - v).clamp(0.0, 1.0).powf(1.15) * 235.0) as u8]).collect();
        let cels = Rc::new(self.engine.cels_from(&px));
        self.engine.change("Shade creases", |s| {
            let old = s.active;
            if let Some(l) = s.layers.iter_mut().find(|l| l.name == tr("Crease shading") && matches!(l.kind,Kind::Paint) && l.mask_of.is_none()) { Rc::make_mut(l).cels = cels; return; }
            s.active = s.layers.last().map_or(0, |l| l.id);
            let l = s.add(tr("Crease shading"));
            (l.cels, l.blend, l.opacity) = (cels, Blend::Multiply, 0.75);
            s.active = old;
        });
        self.say(tr("Added as its own layer. Use its opacity to adjust the strength"));
    }

    // ---- shapes ----

    pub fn shapes_now(&self) -> Option<&Rc<Vec<Shape>>> { match &self.engine.state.layer()?.kind { Kind::Vector(v) => Some(v), _ => None } }
    /// Changes the shapes of the layer and draws anew only where something moved.
    pub fn shapes(&mut self, label: &'static str, again: bool, f: impl FnOnce(&mut Vec<Shape>)) {
        let Some(old) = self.shapes_now().cloned() else { return };
        if self.barred(self.engine.state.active) { return; }
        let mut new = (*old).clone();
        f(&mut new);
        if new == *old { return; }
        let mut only = vec![];
        let n = old.len().max(new.len());
        for i in 0..n { let (a, b) = (old.get(i), new.get(i)); if a != b { for s in a.iter().chain(b.iter()) { self.engine.state.tiles_in(s.bounds(), &mut only); } } }
        only.resize(self.engine.state.count(), false);
        let id = self.engine.state.active;
        let mut cels = (*self.engine.state.layer().unwrap().cels).clone();
        vector::raster(&self.engine.pool, &self.engine.state, &new, &mut cels, Some(&only));
        self.engine.adjust(label, again, |s| if let Some(l) = s.edit(id) { l.kind = Kind::Vector(Rc::new(new)); l.cels = Rc::new(cels); });
    }
    /// Goes to a layer that holds shapes; makes one if there is none here. Answers whether it is new.
    pub fn shape_layer(&mut self) { if self.shapes_now().is_none() || self.held(self.engine.state.active) { self.engine.change("New shapes", |s| { s.add(tr("Shapes")).kind = Kind::Vector(Rc::default()); }); } }
    pub fn add_shape(&mut self, s: Shape) { self.shape_layer(); self.shapes("Shape", false, |v| v.push(s)); self.shape = self.shapes_now().map(|v| v.len() - 1); }
    pub fn shape_now(&self) -> Option<&Shape> { self.shapes_now()?.get(self.shape?) }
    pub fn drop_shape(&mut self) { if let Some(i) = self.shape.take() { self.nodes = false; self.shapes("Delete shape", false, |v| { if i < v.len() { v.remove(i); } }); } }
    pub fn shape_up(&mut self, up: bool) {
        let (Some(i), Some(n)) = (self.shape, self.shapes_now().map(|v| v.len())) else { return };
        let j = if up { (i + 1).min(n - 1) } else { i.saturating_sub(1) };
        if i != j { self.shapes("Shape order", false, |v| v.swap(i, j)); self.shape = Some(j); }
    }
    /// Into the points of the shape, or out of them. Any shape can be loosened into points.
    pub fn edit_points(&mut self, on: bool) {
        let Some(i) = self.shape else { return };
        (self.nodes, self.node) = (on, None);
        if !on { return; }
        self.set.shape = ShapeKind::Edit;
        if !matches!(self.shape_now().unwrap().geo, Geo::Path { .. }) { self.shapes("Edit points", false, |v| v[i].loosen()); }
    }
    pub fn delete_point(&mut self) -> bool {
        let (Some(i), Some(k), true) = (self.shape, self.node.take(), self.nodes) else { return false };
        if !matches!(self.shape_now().map(|s| &s.geo), Some(Geo::Path { nodes, .. }) if nodes.len() > 2 && k < nodes.len()) { return false; }
        self.shapes("Delete point", false, |v| { if let Geo::Path { nodes, .. } = &mut v[i].geo { nodes.remove(k); } v[i].fit(); });
        true
    }
    /// The shapes of this layer as a sticker for the model.
    pub fn shapes_to_sticker(&mut self) {
        let Some(v) = self.shapes_now().cloned() else { return };
        let name = self.engine.state.layer().unwrap().name.clone();
        if let Some((w, h, px)) = vector::picture(&v, 1024) { self.keep_picture(Picture { name, w, h, px: Rc::new(px), id: crate::io::new_id() }, true); let id = self.engine.state.active; self.layer(id, "Show or hide", |l| l.visible = false); self.say(tr("Click to place your sticker")); }
    }

    // ---- stickers ----

    pub fn sticker_now(&self) -> Option<Rc<Sticker>> { match &self.engine.state.layer()?.kind { Kind::Sticker(s) => Some(s.clone()), _ => None } }
    pub fn sticker(&mut self, label: &'static str, again: bool, f: impl FnOnce(&mut Sticker)) {
        let Some(s) = self.sticker_now() else { return };
        if self.barred(self.engine.state.active) { return; }
        let mut s = (*s).clone();
        f(&mut s);
        let id = self.engine.state.active;
        self.engine.adjust(label, again, |st| if let Some(l) = st.edit(id) { l.kind = Kind::Sticker(Rc::new(s)); });
        self.engine.draw_sticker(id);
    }
    pub fn add_sticker(&mut self, pic: Picture, place: Place, crisp: bool) {
        let name = tr_name(&pic.name);
        // Two of them unless they would lie on top of each other.
        let mirror = self.engine.mirror.x && match &place { Place::Model { at, w, .. } => at[0].abs() > *w, Place::Flat { x, w, .. } => (x - self.engine.state.w as f32 * 0.5).abs() > *w };
        self.engine.change("Sticker", |s| { s.add(name).kind = Kind::Sticker(Rc::new(Sticker { picture: pic, place, mirror, crisp })); });
        let id = self.engine.state.active;
        self.engine.draw_sticker(id);
    }

    // ---- moving a part ----

    pub fn take_up(&mut self) {
        if self.tracing { return; }
        self.engine.finish();
        self.frame = None;
        let all = self.picks();
        if all.len() > 1 {
            let free: Vec<u32> = all.iter().copied().filter(|i| !self.held(*i)).collect();
            match self.engine.lift_all(&free) {
                Some(r) => { self.frame = Some(Frame::round(r)); if free.len() < all.len() { self.say(tr("Locked layers stay where they are")); } }
                None => self.say(if free.is_empty() { tr("These layers are locked") } else { tr("There is nothing on these layers to move") }),
            }
            return;
        }
        if self.barred(self.engine.state.active) { return; }
        match self.engine.state.layer().map(|l| l.kind.clone()) {
            Some(Kind::Paint) => match self.engine.lift() { Some(r) => self.frame = Some(Frame::round(r)), None => self.say(tr("There is nothing on this layer to move")) },
            _ => {}
        }
    }
    pub fn paste(&mut self, name: &str, w: u32, h: u32, px: &[u8]) {
        self.settle_down();
        let back = self.copied.filter(|c| c.0 == print(w, h, px)).map(|c| c.1);
        let r = self.engine.paste(name, w, h, px, back);
        self.frame = Some(Frame::round(r));
        self.tool = Tool::Move;
        if self.pane() == Pane::Model { self.set.pane = Pane::Both; }
    }
    /// The lifted part, a sticker or a shape: goes to a new box.
    pub fn place(&mut self, f: Frame, again: bool) {
        if self.tracing { self.set_trace("Move faint picture", again, |l| (l.c, l.half, l.angle) = (f.c.into(), f.half.into(), f.angle)); return; }
        if self.engine.lifted() {
            let old = self.frame.replace(f);
            if old != Some(f) { let straight = f.angle == 0.0; let same = self.crisp() || straight && (f.half * 2.0 - (f.half * 2.0).round()).abs().max_element() < 0.01 && old.is_some_and(|o| o.half == f.half); self.engine.place_lift(f.c, f.half, f.angle, same); }
        } else if let Some(s) = self.sticker_now() {
            if matches!(s.place, Place::Flat { .. }) { self.sticker("Move sticker", again, |s| s.place = Place::Flat { x: f.c.x, y: f.c.y, w: f.half.x, h: f.half.y, angle: f.angle }); }
        } else if let Some(i) = self.shape { self.shapes("Move shape", again, |v| if let Some(s) = v.get_mut(i) { s.place(f.c, f.half, f.angle); }); }
    }
    /// What the box is around right now.
    pub fn box_now(&self) -> Option<Frame> {
        if self.tracing { return self.trace().filter(|t| t.lay.visible).map(|t| Frame { c: t.lay.c.into(), half: t.lay.half.into(), angle: t.lay.angle }); }
        if self.engine.lifted() { return self.frame; }
        if self.tool == Tool::Move && self.several() { return None; }
        if matches!(self.tool, Tool::Move | Tool::Sticker) && let Some(s) = self.sticker_now() && let Place::Flat { x, y, w, h, angle } = s.place { return Some(Frame { c: vec2(x, y), half: vec2(w, h), angle }); }
        if self.tool == Tool::Shape || self.tool == Tool::Move { let s = self.shape_now()?; return Some(Frame { c: s.c.into(), half: s.half.into(), angle: s.angle }); }
        None
    }
    pub fn turn(&mut self, by: f32) { if let Some(f) = self.box_now() { self.again = None; self.place(Frame { angle: f.angle + by, ..f }, false); } else if let Some(s) = self.sticker_now() && let Place::Model { normal, up, .. } = s.place { let q = glam::Quat::from_axis_angle(Vec3::from(normal), -by); self.sticker("Rotate sticker", false, |s| if let Place::Model { up: u, .. } = &mut s.place { *u = (q * Vec3::from(up)).into(); }); } }
    pub fn flip(&mut self, across: bool) {
        self.again = None;
        if let Some(f) = self.box_now() { let k = if across { vec2(-1.0, 1.0) } else { vec2(1.0, -1.0) }; self.place(Frame { half: f.half * k, ..f }, false); }
        else if self.sticker_now().is_some() { self.sticker("Flip sticker", false, |s| if let Place::Model { flip, up, .. } = &mut s.place { if across { *flip = !*flip; } else { *flip = !*flip; *up = up.map(|v| -v); } }); }
    }

    // ---- picking a part ----

    pub fn select(&mut self, sel: Option<Selection>) { self.settle_down(); if sel.is_none() && self.engine.state.sel.is_none() { return; } let empty=sel.as_ref().is_some_and(|s|s.rect==[0;4]);self.engine.change("Selection", |s| s.sel = sel.map(Rc::new));if empty{self.say(tr("Nothing is selected. Ctrl+D clears the selection"));} }
    pub fn select_all(&mut self) { let (w, h) = (self.engine.state.w, self.engine.state.h); self.select(Selection::new(w, h, vec![255; (w * h) as usize])); }
    pub fn select_not(&mut self) { let none = self.engine.state.sel.is_none(); let (w, h) = (self.engine.state.w, self.engine.state.h); if none {self.select_all();return;} let px = self.engine.picked().iter().map(|v| 255 - v).collect::<Vec<_>>(); self.select(Some(Selection::explicit(w,h,px))); }
    pub fn delete_part(&mut self) {
        if self.tool == Tool::Guide { self.drop_block(); return; }
        if self.tracing { self.drop_trace(); return; }
        if self.engine.lifted() { self.engine.drop_lift(true); self.frame = None; }
        if self.barred(self.engine.state.active) { return; }
        if self.tool == Tool::Shape && self.shape.is_some() { if self.nodes { self.delete_point(); return; } self.drop_shape(); return; }
        if self.sticker_now().is_some() { let id = self.engine.state.active; if self.engine.state.layers.len() > 1 { self.engine.change("Delete sticker", |s| s.remove(id)); } return; }
        if !matches!(self.engine.state.layer().map(|l| &l.kind), Some(Kind::Paint)) { return; }
        let m = self.engine.picked();
        let ink = self.ink();
        self.engine.fill("Clear", &m, &ink, 1.0, true);
    }
    /// The picked part (or all) of the layer as a picture of its own.
    pub fn cut_out(&mut self) -> Option<(u32, u32, Vec<u8>)> {
        self.settle_down();
        let l = self.engine.state.layer()?.clone();
        let px = self.engine.layer_pixels(&l);
        let (w, h) = (self.engine.state.w as usize, self.engine.state.h as usize);
        let sel = self.engine.state.sel.clone();
        let [x0, y0, x1, y1] = sel.as_ref().map_or([0, 0, w as u32, h as u32], |s| s.rect).map(|v| v as usize);
        if x1<=x0 || y1<=y0 {return None;}
        let mut out = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
        for y in y0..y1 { for x in x0..x1 { let i = y * w + x; let a = px[i * 4 + 3] as u32 * sel.as_ref().map_or(255, |s| s.px[i] as u32) / 255; out.extend_from_slice(&[px[i * 4], px[i * 4 + 1], px[i * 4 + 2], a as u8]); } }
        let _ = h;
        self.copied = Some((print((x1 - x0) as u32, (y1 - y0) as u32, &out), [x0 as u32, y0 as u32]));
        Some(((x1 - x0) as u32, (y1 - y0) as u32, out))
    }
}

/// Tells one picture from another.
fn print(w: u32, h: u32, px: &[u8]) -> u64 { use std::hash::{DefaultHasher, Hash, Hasher}; let mut s = DefaultHasher::new(); (w, h).hash(&mut s); for p in px.chunks_exact(4) { if p[3] > 0 { p.hash(&mut s); } } s.finish() }

/// Built-in stickers have names we know in both languages.
pub fn tr_name(n: &str) -> String { stock::STICKERS.iter().chain(&stock::PATTERNS).find(|s| **s == n).map_or(n.to_string(), |s| tr(s).to_string()) }
fn next_count(w: u32, h: u32) -> usize { (w.div_ceil(crate::engine::pool::TILE) * h.div_ceil(crate::engine::pool::TILE)) as usize }

/// `off`: only more or less room around it; without, stretched to the new size.
pub(crate) fn resample(px: &[u8], ow: u32, oh: u32, w: u32, h: u32, off: Option<Vec2>, crisp: bool) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    let at = |x: i64, y: i64| -> [f32; 4] { let i = (y.clamp(0, oh as i64 - 1) as usize * ow as usize + x.clamp(0, ow as i64 - 1) as usize) * 4; [px[i] as f32, px[i + 1] as f32, px[i + 2] as f32, px[i + 3] as f32] };
    if let Some(o) = off {
        for y in 0..h as i64 { for x in 0..w as i64 { let (a, b) = (x - o.x as i64, y - o.y as i64); if a >= 0 && b >= 0 && a < ow as i64 && b < oh as i64 { let i = ((b * ow as i64 + a) * 4) as usize; let j = ((y * w as i64 + x) * 4) as usize; out[j..j + 4].copy_from_slice(&px[i..i + 4]); } } }
        return out;
    }
    let (kx, ky) = (ow as f32 / w as f32, oh as f32 / h as f32);
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    let rows = (h as usize).div_ceil(cores).max(1);
    std::thread::scope(|s| for (n, part) in out.chunks_mut(rows * w as usize * 4).enumerate() {
        let at = &at;
        s.spawn(move || for (i, o) in part.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i % w as usize) as f32 + 0.5, (n * rows + i / w as usize) as f32 + 0.5);
            let (cx, cy) = (x * kx, y * ky);
            if crisp { let c = at(cx as i64, cy as i64); for k in 0..4 { o[k] = c[k] as u8; } continue; }
            // A tent as wide as the smaller of the two pixels asks for: sharp when growing, even when shrinking.
            let (rx, ry) = (kx.max(1.0), ky.max(1.0));
            let (mut c, mut t) = ([0.0f32; 4], 0.0);
            for sy in (cy - 0.5 - ry).ceil() as i64..=(cy - 0.5 + ry).floor() as i64 { for sx in (cx - 0.5 - rx).ceil() as i64..=(cx - 0.5 + rx).floor() as i64 {
                let k = (1.0 - (sx as f32 + 0.5 - cx).abs() / rx).max(0.0) * (1.0 - (sy as f32 + 0.5 - cy).abs() / ry).max(0.0);
                let p = at(sx, sy);
                for i in 0..3 { c[i] += p[i] * p[3] * k; } c[3] += p[3] * k; t += k;
            } }
            if c[3] > 0.0 { for k in 0..3 { o[k] = (c[k] / c[3] + 0.5) as u8; } o[3] = (c[3] / t + 0.5) as u8; }
        });
    });
    out
}
