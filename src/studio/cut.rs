//! Cutting a finished drawing into parts: one line around an arm, and the arm is a layer of its own, with
//! what it hid filled in behind it and the joint set where it was cut.
use super::{hand::Drag, *};
use crate::engine::parts::{self, Seam};
use std::collections::HashMap;

/// A part that has just been cut off and can still be changed: its name, its place, how much goes on behind it.
pub struct Cutting {
    before: State,
    px: Rc<Vec<u8>>,
    mask: Rc<Vec<u8>>,
    source: u32,
    /// Layers that lay only on the source: they are in its pixels now.
    gone: Vec<u32>,
    pub part: u32,
    pub name: String,
    /// 0: none, 1: left, 2: right.
    pub side: u8,
    pub front: bool,
    /// Front or behind was their own choice, not the usual one for a part of that name.
    pub chose: bool,
    pub reach: f32,
    pub far: f32,
    edits: u64,
    /// Where the line ended, in the window.
    pub at: Vec2,
    pub born: Instant,
}
/// What has to be known before cutting.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Doubt { /// The drawing lies on so many layers.
    Layers(usize), /// It has paper behind it.
    Paper }
pub struct Ask { pub what: Doubt, mask: Rc<Vec<u8>>, pub layer: u32, pub at: Vec2, pub born: Instant, edits: u64 }

const LABEL: &str = "Cut part";

impl Studio {
    /// A line was drawn around something with the scissors. `pts` in the window.
    pub fn cut_around(&mut self, pts: &[Vec2]) {
        let (w, h) = (self.engine.state.w, self.engine.state.h);
        let line: Vec<Vec2> = pts.iter().map(|p| self.to_sheet(*p)).collect();
        let mask = Rc::new(paint::inside(w, h, &line, self.crisp()));
        let at = *pts.last().unwrap_or(&Vec2::ZERO);
        self.cut_mask(mask, at, true);
    }
    /// The selected part of this layer as a layer of its own, where it is.
    pub fn cut_selected(&mut self) {
        let Some(s) = self.engine.state.sel.clone() else { self.say(tr("Select something first")); return };
        let r = s.rect.map(|v| v as f32);
        let at = self.from_sheet(vec2(r[2], r[1]));
        self.cut_mask(Rc::new(s.px.clone()), at, false);
    }
    fn cut_mask(&mut self, mask: Rc<Vec<u8>>, at: Vec2, free: bool) {
        self.settle_down();
        (self.cutting, self.cut_ask) = (None, None);
        if !free && self.barred(self.engine.state.active) { return; }
        let Some(layer) = (if free { self.cut_layer(&mask) } else { Some(self.engine.state.active) }).and_then(|id| self.cut_base(id)) else { self.say(tr("There is no paint inside that line")); return };
        let edits = self.engine.edits;
        if free && !self.engine.state.layers.iter().any(|l| self.engine.state.is_part(l.id)) {
            let n = self.loose_layers(&mask).len();
            if n > 1 { self.cut_ask = Some(Ask { what: Doubt::Layers(n), mask, layer, at, born: Instant::now(), edits }); return; }
        }
        self.cut_now(layer, mask, at);
    }
    /// What was asked is answered: true to have it done for them.
    pub fn cut_answer(&mut self, yes: bool) {
        let Some(a) = self.cut_ask.take() else { return };
        if a.edits != self.engine.edits { return; }
        match a.what {
            Doubt::Layers(_) => { let layer = if yes { self.join_drawing() } else { a.layer }; self.cut_now(layer, a.mask, a.at); }
            Doubt::Paper => { if yes { self.remove_paper(a.layer); } self.cut_go(a.layer, a.mask, a.at); }
        }
    }
    fn cut_now(&mut self, layer: u32, mask: Rc<Vec<u8>>, at: Vec2) {
        if self.barred(layer) { return; }
        let l = self.engine.state.layers[self.engine.state.index(layer).unwrap()].clone();
        if matches!(l.kind, Kind::Paint) && parts::paper(&self.engine.layer_pixels(&l), self.engine.state.w as usize, self.engine.state.h as usize).is_some() {
            self.cut_ask = Some(Ask { what: Doubt::Paper, mask, layer, at, born: Instant::now(), edits: self.engine.edits });
            return;
        }
        self.cut_go(layer, mask, at);
    }
    fn cut_go(&mut self, source: u32, mask: Rc<Vec<u8>>, at: Vec2) {
        let (px, gone) = self.baked(source);
        match parts::divides(&px, &mask) {
            (false, _) => { self.say(tr("There is no paint inside that line")); return; }
            (true, false) => { self.engine.state.active = source; self.say(tr("That is the whole layer. Go around only the part to cut off")); return; }
            _ => {}
        }
        let n = self.engine.state.layers.iter().filter(|l| self.engine.state.is_part(l.id)).count().max(1);
        let c = Cutting { before: self.engine.state.clone(), px: Rc::new(px), mask, source, gone, part: 0, name: format!("{} {n}", tr("Part")), side: 0, front: true, chose: false, reach: -1.0, far: 64.0, edits: 0, at, born: Instant::now() };
        self.cutting = Some(c);
        self.recut(false);
        self.cut_count += 1;
    }
    /// Cuts again with what was chosen since: still the same one step of the history.
    pub fn recut(&mut self, again: bool) {
        let Some(mut c) = self.cutting.take() else { return };
        if again && c.edits != self.engine.edits { return; }
        let (w, h) = (c.before.w as usize, c.before.h as usize);
        let old = c.before.layers[c.before.index(c.source).unwrap()].clone();
        let reach = if old.blend != Blend::Normal { Some(0.0) } else if c.reach < 0.0 { None } else { Some(c.reach) };
        let cut = parts::cut(&c.px, w, h, &c.mask, c.front, reach);
        if c.reach < 0.0 {
            c.reach = reach.unwrap_or_else(|| cut.seam.map_or(0.0, |s| s.reach()));
            c.far = (c.reach * 3.0).max(24.0).min(w.max(h) as f32);
        }
        let mut s = c.before.clone();
        let cels = |px: &[u8]| Rc::new(crate::engine::cels_from(&self.engine.pool, &c.before, px));
        let (part, rest) = (cels(&cut.part), cels(&cut.rest));
        for id in &c.gone { if let Some(i) = s.index(*id) { s.layers.remove(i); } }
        { let l = s.edit(c.source).unwrap(); (l.kind, l.cels, l.opacity, l.clip, l.lock) = (Kind::Paint, rest, 1.0, false, false);
            // What is left when arms and a head come off is the body, whatever the layer was called so far.
            let plain = [tr("Paint"), tr("Drawing"), "Paint", "Drawing"].contains(&l.name.as_str()) || l.name.strip_prefix(tr("Layer")).is_some_and(|n| n.trim().parse::<u32>().is_ok());
            if plain && c.name != tr("Body") { l.name = tr("Body").into(); } }
        // It hangs on what it was cut from, or on what it touches where nothing of that is left.
        let hold = match cut.seam { Some(_) => cut.joint.map(|at| (c.source, at)), None => touching(&self.engine, &c.before, c.source, &cut.part).map(|(id, s)| (id, s.at)) };
        s.active = c.source;
        let name = free_name(&s, &named(&c.name, c.side));
        let l = s.add(name);
        (l.cels, l.blend, l.mat) = (part, old.blend, old.mat);
        if let Some((p, at)) = &hold { l.joint = Some([at.x, at.y]); l.parent = Some(*p); }
        c.part = l.id;
        if !c.front { let (a, b) = (s.index(c.part).unwrap(), s.index(c.source).unwrap()); let l = s.layers.remove(a); s.layers.insert(b, l); }
        // A hand that was cut off before hangs on the arm now, not on the body the arm came from.
        for l in &mut s.layers { if l.parent == Some(c.source) && l.id != c.part && let Some(j) = l.joint && mostly_inside(&c.mask, &c.px, w, h, j.into()) { Rc::make_mut(l).parent = Some(c.part); } }
        s.sel = None;
        let (source, part) = (c.source, c.part);
        self.engine.adjust(LABEL, again, |st| *st = s);
        // Scissors stay with the drawing: the next part is most likely cut from the same layer.
        self.engine.state.active = if self.tool == Tool::Cut { source } else { part };
        c.edits = self.engine.edits;
        self.cutting = Some(c);
    }
    /// The part that can still be changed, as long as nothing else was done since.
    pub fn cutting_now(&self) -> bool { self.cutting.as_ref().is_some_and(|c| c.edits == self.engine.edits) }

    /// The layer whose paint is seen most inside the line; the one in hand if it has a fair share.
    fn cut_layer(&self, mask: &[u8]) -> Option<u32> {
        let s = &self.engine.state;
        let mut votes: HashMap<u32, usize> = HashMap::new();
        let all: Vec<(u32, Vec<u8>)> = s.layers.iter().rev().filter(|l| seen(s, l) && l.adjustment().is_none() && !l.clip && !l.hold).map(|l| (l.id, self.engine.layer_pixels(l))).collect();
        for (i, m) in mask.iter().enumerate() { if *m > 127 && let Some((id, _)) = all.iter().find(|(_, p)| p[i * 4 + 3] > 127) { *votes.entry(*id).or_default() += 1; } }
        // Nothing solid: thin lines or a light wash will do as well.
        if votes.is_empty() { for (i, m) in mask.iter().enumerate() { if *m > 127 && let Some((id, _)) = all.iter().find(|(_, p)| p[i * 4 + 3] > 8) { *votes.entry(*id).or_default() += 1; } } }
        let (id, n) = votes.iter().max_by_key(|v| (*v.1, *v.0)).map(|(a, b)| (*a, *b))?;
        let mine = self.engine.state.owner(s.active).unwrap_or(0);
        Some(if votes.get(&mine).is_some_and(|m| m * 3 >= n) { mine } else { id })
    }
    /// A layer that only shades another one is cut together with it.
    fn cut_base(&self, id: u32) -> Option<u32> {
        let s = &self.engine.state;
        let mut i = s.index(s.owner(id)?)?;
        while s.layers[i].clip || s.layers[i].mask_of.is_some() { i = i.checked_sub(1)?; }
        s.layers[i].adjustment().is_none().then_some(s.layers[i].id)
    }
    /// Layers with paint inside the line that are not parts yet: lines on one, colour on another.
    fn loose_layers(&self, mask: &[u8]) -> Vec<u32> {
        let s = &self.engine.state;
        let n: Vec<(u32, usize)> = s.layers.iter().filter(|l| seen(s, l) && l.adjustment().is_none() && !l.clip).map(|l| { let p = self.engine.layer_pixels(l); (l.id, mask.iter().enumerate().filter(|(i, m)| **m > 127 && p[i * 4 + 3] > 24).count()) }).collect();
        let most = n.iter().map(|n| n.1).max().unwrap_or(0);
        n.into_iter().filter(|n| n.1 * 25 > most).map(|n| n.0).collect()
    }
    /// The layer with its mask and the layers clipped to it, as it looks; and those layers, which are in it then.
    fn baked(&mut self, id: u32) -> (Vec<u8>, Vec<u32>) {
        let s = &self.engine.state;
        let i = s.index(id).unwrap();
        let on: Vec<Rc<Layer>> = s.layers[i + 1..].iter().take_while(|l| l.mask_of == Some(id) || l.clip || l.mask_of.is_some()).cloned().collect();
        let gone = on.iter().map(|l| l.id).collect();
        let l = s.layers[i].clone();
        if on.is_empty() && l.opacity >= 1.0 { return (self.engine.layer_pixels(&l), gone); }
        let mut all = vec![l];
        { let l = Rc::make_mut(&mut all[0]); (l.blend, l.clip) = (Blend::Normal, false); }
        all.extend(on);
        (self.look_of(all), gone)
    }
    /// How some layers look alone. Their group counts only if it is told to them.
    pub(super) fn look_of(&mut self, mut layers: Vec<Rc<Layer>>) -> Vec<u8> {
        for l in &mut layers { let l = Rc::make_mut(l); l.group = None; l.mat = Material::default(); }
        let mut s = self.engine.state.clone();
        (s.layers, s.mesh, s.sel) = (layers, None, None);
        s.groups = Rc::default();
        let px = self.engine.comp.export(&self.engine.pipes, &self.engine.pool, &s);
        self.engine.comp.forget();
        px
    }

    /// The whole drawing on one layer, to be cut. What it was made of stays, hidden.
    pub fn join_drawing(&mut self) -> u32 {
        self.settle_down();
        let px = self.engine.picture();
        let cels = Rc::new(self.engine.cels_from(&px));
        let n = self.engine.state.layers.iter().filter(|l| l.mask_of.is_none() && seen(&self.engine.state, l)).count();
        self.engine.change("Join layers to cut", |s| {
            for l in &mut s.layers { if l.mask_of.is_none() { Rc::make_mut(l).visible = false; } }
            if s.groups.is_empty() {
                let first = s.layers[0].id;
                if let Some(g) = s.new_group(first, tr("Original layers")) { for l in &mut s.layers { Rc::make_mut(l).group = Some(g); } s.group_mut(g).unwrap().visible = false; for l in &mut s.layers { if l.mask_of.is_none() { Rc::make_mut(l).visible = true; } } }
            }
            let id = s.new_id();
            let mut l = Layer::new(id, tr("Drawing"), s.count());
            l.cels = cels;
            s.layers.push(Rc::new(l));
            s.active = id;
        });
        self.say(format!("{} {n}", tr("Joined into one layer. The originals are kept, hidden:")));
        self.engine.state.active
    }
    /// Takes the white (or other) paper away from around a drawing.
    pub fn remove_paper(&mut self, id: u32) -> bool {
        self.settle_down();
        let (w, h) = (self.engine.state.w as usize, self.engine.state.h as usize);
        let Some(l) = self.engine.state.layers.iter().find(|l| l.id == id).cloned() else { return false };
        let mut px = self.engine.layer_pixels(&l);
        let Some(c) = parts::paper(&px, w, h) else { self.say(tr("This layer has no plain background to remove")); return false };
        parts::without_paper(&mut px, w, h, c);
        let cels = Rc::new(self.engine.cels_from(&px));
        self.engine.change("Remove background", |s| if let Some(l) = s.edit(id) { l.cels = cels; });
        true
    }

    // ---- what lies behind ----

    /// Shows the layer in hand alone, or the whole drawing again.
    pub fn look_behind(&mut self, on: bool) {
        self.cutting = None;
        self.hidden = None;
        if on && self.has_model() { return; }
        self.engine.peek = on.then(|| self.engine.state.owner(self.engine.state.active)).flatten();
    }
    /// Where others lie over this layer: 255 where they hide its paint. The sides are at most 1024 long.
    fn hidden_part(&self, id: u32) -> Option<(usize, usize, Vec<u8>, usize)> {
        let s = &self.engine.state;
        let i = s.index(id)?;
        let (w, h) = (s.w as usize, s.h as usize);
        let k = w.max(h).div_ceil(1024);
        let (tw, th) = (w.div_ceil(k), h.div_ceil(k));
        let own = self.engine.layer_pixels(&s.layers[i]);
        let mut out = vec![0u8; tw * th];
        for l in s.layers[i + 1..].iter().filter(|l| seen(s, l) && !l.clip && l.adjustment().is_none() && l.blend == Blend::Normal && !self.covers(l)) {
            let p = self.engine.layer_pixels(l);
            for y in 0..th { for x in 0..tw { let j = (y * k * w + x * k) * 4 + 3; if own[j] > 60 && p[j] > 200 { out[y * tw + x] = 255; } } }
        }
        let n = out.iter().filter(|v| **v > 0).count();
        Some((tw, th, out, n))
    }
    /// The stripes over the hidden part, made anew when something changed and the hand rests.
    pub fn stripes(&mut self, ctx: &egui::Context) {
        let Some(id) = self.engine.peek else { return };
        // It follows the layer in hand.
        let now = self.engine.state.owner(self.engine.state.active).unwrap_or(id);
        if now != id { self.engine.peek = Some(now); self.hidden = None; }
        if self.engine.state.index(now).is_none() { self.look_behind(false); return; }
        if self.hidden.as_ref().is_some_and(|h| h.1 == now && h.2 == self.engine.edits) || self.engine.stroking() || self.engine.lifted() { return; }
        let Some((w, h, m, n)) = self.hidden_part(now) else { return };
        let px: Vec<egui::Color32> = m.iter().enumerate().map(|(i, v)| {
            let (x, y) = (i % w, i / w);
            let edge = *v > 0 && (x == 0 || y == 0 || x + 1 == w || y + 1 == h || m[i - 1] == 0 || m[i + 1] == 0 || m[i - w] == 0 || m[i + w] == 0);
            if edge { egui::Color32::from_rgba_unmultiplied(82, 171, 232, 235) } else if *v > 0 && (x + y) % 12 < 3 { egui::Color32::from_rgba_unmultiplied(82, 171, 232, 120) } else { egui::Color32::TRANSPARENT }
        }).collect();
        let tex = ctx.load_texture("hidden", egui::ColorImage::new([w, h], px), egui::TextureOptions::LINEAR);
        self.hidden = Some((tex, now, self.engine.edits, n));
    }

    // ---- joints ----

    /// Layers that are parts and can be seen, each with its joint and that of the part it hangs on.
    pub fn joints(&self) -> Vec<(u32, Vec2, Option<Vec2>)> {
        let s = &self.engine.state;
        let of = |id: u32| s.index(id).and_then(|i| s.layers[i].joint).map(Vec2::from);
        s.layers.iter().filter(|l| seen(s, l)).filter_map(|l| Some((l.id, l.joint?.into(), s.parent(l.id).and_then(of)))).collect()
    }
    pub fn joint_at(&self, at: Vec2) -> Option<u32> { self.joints().into_iter().map(|j| (j.0, self.from_sheet(j.1).distance(at))).filter(|j| j.1 < 13.0 * self.scale).min_by(|a, b| a.1.total_cmp(&b.1)).map(|j| j.0) }
    pub(super) fn press_cut(&mut self, at: Vec2) {
        if self.cut_ask.take().is_some() { return; }
        if let Some(id) = self.joint_at(at) {
            let j = self.joints().into_iter().find(|j| j.0 == id).unwrap().1;
            self.hand.drag = Drag::Joint { id, off: j - self.to_sheet(at), again: false };
            return;
        }
        self.hand.drag = Drag::Lasso(vec![at], paint::How::New);
    }
    pub fn move_joint(&mut self, id: u32, to: Vec2, again: bool) { self.cutting = None; self.engine.adjust("Move joint", again, |s| if let Some(l) = s.edit(id) { l.joint = Some(to.into()); }); }
    /// A click with the scissors takes the part under it in hand.
    pub(super) fn click_cut(&mut self, at: Vec2) {
        let Some(p) = self.on_sheet(at) else { return };
        let (w, h) = (self.engine.state.w as i32, self.engine.state.h as i32);
        let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
        if x < 0 || y < 0 || x >= w || y >= h { return; }
        let i = ((y * w + x) * 4 + 3) as usize;
        let hit = { let s = &self.engine.state; s.layers.iter().rev().filter(|l| seen(s, l) && l.adjustment().is_none() && !l.clip).find(|l| self.engine.layer_pixels(l)[i] > 20).map(|l| l.id) };
        if let Some(id) = hit { self.pick_layer(id); }
    }
}

/// Can this layer be seen, and is it a picture of its own?
pub(super) fn seen(s: &State, l: &Layer) -> bool { l.mask_of.is_none() && l.visible && l.opacity > 0.0 && !l.is_blank() && l.group.and_then(|g| s.group(g)).is_none_or(|g| g.visible && g.opacity > 0.0) }

pub fn named(name: &str, side: u8) -> String { match side { 1 => format!("{} {}", name.trim(), tr("L")), 2 => format!("{} {}", name.trim(), tr("R")), _ => name.trim().into() } }
fn free_name(s: &State, name: &str) -> String {
    let name = if name.is_empty() { tr("Part") } else { name };
    let taken = |n: &str| s.layers.iter().any(|l| l.name == n);
    if !taken(name) { return name.into(); }
    (2..).map(|i| format!("{name} {i}")).find(|n| !taken(n)).unwrap()
}
/// Is the paint around a point nearly all inside?
fn mostly_inside(mask: &[u8], px: &[u8], w: usize, h: usize, at: Vec2) -> bool {
    let (mut a, mut b) = (0u32, 0u32);
    for dy in -6i32..=6 { for dx in -6i32..=6 {
        let (x, y) = (at.x as i32 + dx, at.y as i32 + dy);
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { continue; }
        let i = y as usize * w + x as usize;
        if px[i * 4 + 3] > 24 { b += 1; if mask[i] > 127 { a += 1; } }
    } }
    b > 0 && a * 2 > b
}
/// What a part touches when nothing of the layer it came from is next to it.
pub(super) fn touching(engine: &Engine, s: &State, but: u32, part: &[u8]) -> Option<(u32, Seam)> {
    let (w, h) = (s.w as usize, s.h as usize);
    let mask: Vec<u8> = part.chunks_exact(4).map(|p| p[3]).collect();
    s.layers.iter().filter(|l| l.id != but && seen(s, l) && l.adjustment().is_none() && !l.clip).filter_map(|l| {
        let px = engine.layer_pixels(l);
        let (j, n) = meet(part, &mask, &px, w, h)?;
        Some((l.id, j, n))
    }).max_by(|a, b| a.2.total_cmp(&b.2)).map(|(a, b, _)| (a, b))
}
/// Where two pictures meet: the middle of where they overlap, or the line along which they touch. And how much.
pub fn meet(a: &[u8], mask: &[u8], b: &[u8], w: usize, h: usize) -> Option<(Seam, f32)> {
    let solid = |p: &[u8], i: usize| p[i * 4 + 3] > 100;
    let (mut c, mut n) = (Vec2::ZERO, 0.0f32);
    for i in 0..w * h { if solid(a, i) && solid(b, i) { c += vec2((i % w) as f32 + 0.5, (i / w) as f32 + 0.5); n += 1.0; } }
    if n >= 12.0 { let r = (n / std::f32::consts::PI).sqrt(); return Some((Seam { at: c / n, along: Vec2::X, into: Vec2::Y, half: r, straight: false }, r * 2.0)); }
    // Next to each other, with a pixel or two between them at most.
    let both: Vec<u8> = (0..w * h).flat_map(|i| [0, 0, 0, if solid(a, i) || solid(b, i) { 255 } else { 0 }]).collect();
    let mask: Vec<u8> = mask.iter().map(|m| if *m > 100 { 255 } else { 0 }).collect();
    parts::cut(&both, w, h, &mask, true, Some(0.0)).seam.filter(|s| s.half > 1.5).map(|s| (s, s.half * 2.0))
}
