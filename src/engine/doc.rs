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

/// A color operation applied to the accumulated image below the row, without
/// owning or writing any painted pixels. Values are stored in UI units.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Adjustment {
    HueSaturation { hue: f32, saturation: f32 },
    BrightnessContrast { brightness: f32, contrast: f32 },
    Levels { black: f32, white: f32, gamma: f32 },
}
impl Adjustment {
    pub const HUE: Self = Self::HueSaturation { hue: 0.0, saturation: 0.0 };
    pub const BRIGHTNESS: Self = Self::BrightnessContrast { brightness: 0.0, contrast: 0.0 };
    pub const LEVELS: Self = Self::Levels { black: 0.0, white: 1.0, gamma: 1.0 };
    pub const ALL: [Self; 3] = [Self::HUE, Self::BRIGHTNESS, Self::LEVELS];
    pub fn name(self) -> &'static str { match self {
        Self::HueSaturation { .. } => "Hue / Saturation",
        Self::BrightnessContrast { .. } => "Brightness / Contrast",
        Self::Levels { .. } => "Levels",
    } }
    pub fn neutral(self) -> Self { match self {
        Self::HueSaturation { .. } => Self::HUE,
        Self::BrightnessContrast { .. } => Self::BRIGHTNESS,
        Self::Levels { .. } => Self::LEVELS,
    } }
    pub fn is_identity(self) -> bool { self == self.neutral() }
    /// Used for safe document parsing and before committing slider edits.
    pub fn valid(self) -> bool { match self {
        Self::HueSaturation { hue, saturation } => (-180.0..=180.0).contains(&hue) && (-1.0..=1.0).contains(&saturation),
        Self::BrightnessContrast { brightness, contrast } => (-1.0..=1.0).contains(&brightness) && (-1.0..=1.0).contains(&contrast),
        Self::Levels { black, white, gamma } => (0.0..=0.99).contains(&black) && (0.01..=1.0).contains(&white) && white - black >= 0.009 && (0.2..=5.0).contains(&gamma),
    } }
}

#[derive(Clone, Default)]
pub enum Kind {
    #[default]
    Paint,
    Vector(Rc<Vec<Shape>>),
    Sticker(Rc<Sticker>),
    Adjustment(Adjustment),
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
    /// Locked as a whole: nothing paints on it, moves it or throws it away.
    pub hold: bool,
    pub kind: Kind,
    pub mat: Material,
    pub cels: Rc<Vec<Cel>>,
    /// A named contiguous group, if any. Masks share their owner's group.
    pub group: Option<u32>,
    /// This paint row is a mask for another layer, not visible paint itself.
    pub mask_of: Option<u32>,
    /// For a part of a figure that will move: the point it turns about, in pixels of the picture.
    pub joint: Option<[f32; 2]>,
    /// The part it hangs on.
    pub parent: Option<u32>,
}
impl Layer {
    pub fn new(id: u32, name: impl Into<String>, count: usize) -> Self {
        Self { id, name: name.into(), visible: true, opacity: 1.0, blend: Blend::Normal, clip: false, lock: false, hold: false, kind: Kind::Paint, mat: Material::default(), cels: Rc::new(vec![Cel::Empty; count]), group: None, mask_of: None, joint: None, parent: None }
    }
    pub fn is_blank(&self) -> bool { self.cels.iter().all(Cel::is_empty) }
    pub fn adjustment(&self) -> Option<Adjustment> { if let Kind::Adjustment(a) = self.kind { Some(a) } else { None } }
    fn same_look(&self, o: &Layer) -> bool {
        self.visible == o.visible && self.opacity == o.opacity && self.blend == o.blend && self.clip == o.clip && self.mat == o.mat && self.group == o.group && self.mask_of == o.mask_of
    }
}

/// A non-nested group of consecutive layer/mask pairs. A pass-through group
/// keeps the children's blend modes and mixes the entire group's result once.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group { pub id: u32, pub name: String, pub visible: bool, pub opacity: f32 }

/// A part of the picture that is picked out: how much of each pixel, 0 to 255.
#[derive(Clone)]
pub struct Selection { pub w: u32, pub h: u32, pub px: Vec<u8>, /// x0, y0, x1, y1 around all of it
    pub rect: [u32; 4] }
impl Selection {
    /// Preserve a deliberate all-zero selection; None means unrestricted editing.
    pub fn explicit(w:u32,h:u32,px:Vec<u8>)->Self {if px.iter().all(|v|*v==0){Self{w,h,px,rect:[0;4]}}else{Self::new(w,h,px).expect("valid nonempty selection")}}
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
    pub groups: Rc<Vec<Group>>,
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
    pub fn new(w: u32, h: u32) -> Self { Self { w, h, layers: vec![], groups: Rc::default(), active: 0, sel: None, mesh: None, tiling: false, trace: None, scene: None, next: 1 } }
    pub fn cols(&self) -> u32 { self.w.div_ceil(TILE) }
    pub fn rows(&self) -> u32 { self.h.div_ceil(TILE) }
    pub fn count(&self) -> usize { (self.cols() * self.rows()) as usize }
    pub fn index(&self, id: u32) -> Option<usize> { self.layers.iter().position(|l| l.id == id) }
    pub fn at(&self) -> Option<usize> { self.index(self.active) }
    pub fn layer(&self) -> Option<&Rc<Layer>> { self.at().map(|i| &self.layers[i]) }
    pub fn layer_mut(&mut self) -> Option<&mut Layer> { self.at().map(|i| Rc::make_mut(&mut self.layers[i])) }
    pub fn active_visible(&self)->bool {self.layer().is_none_or(|l|l.visible && l.group.and_then(|id|self.group(id)).is_none_or(|g|g.visible))}
    pub fn edit(&mut self, id: u32) -> Option<&mut Layer> { self.index(id).map(|i| Rc::make_mut(&mut self.layers[i])) }
    pub fn new_id(&mut self) -> u32 { let n = self.next; self.next += 1; n }
    pub fn set_next(&mut self) { self.next = self.layers.iter().map(|l| l.id).chain(self.groups.iter().map(|g| g.id)).max().unwrap_or(0) + 1; }
    pub fn group(&self, id: u32) -> Option<&Group> { self.groups.binary_search_by_key(&id, |g| g.id).ok().map(|i| &self.groups[i]) }
    pub fn group_mut(&mut self, id: u32) -> Option<&mut Group> { let i = self.groups.binary_search_by_key(&id, |g|g.id).ok()?; Some(&mut Rc::make_mut(&mut self.groups)[i]) }
    pub fn owner(&self, id: u32) -> Option<u32> { self.index(id).map(|i| self.layers[i].mask_of.unwrap_or(id)) }
    pub fn mask_for(&self, owner: u32) -> Option<u32> { self.layers.iter().find(|l| l.mask_of == Some(owner)).map(|l| l.id) }
    /// The part a layer hangs on, if that still makes sense: it exists, and nothing hangs on itself.
    pub fn parent(&self, id: u32) -> Option<u32> {
        let of = |id: u32| self.index(id).and_then(|i| self.layers[i].parent).filter(|p| *p != id && self.index(*p).is_some());
        let first = of(id)?;
        let mut up = Some(first);
        for _ in 0..self.layers.len() { match up { Some(u) if u == id => return None, Some(u) => up = of(u), None => break } }
        Some(first)
    }
    /// Is this layer part of a figure already: does it hang on something, or something on it?
    pub fn is_part(&self, id: u32) -> bool { self.index(id).is_some_and(|i| self.layers[i].joint.is_some() || self.layers[i].parent.is_some()) || self.layers.iter().any(|l| l.parent == Some(id)) }
    pub fn paint_count(&self) -> usize { self.layers.iter().filter(|l| l.mask_of.is_none()).count() }
    /// Editable SVG cannot reproduce accumulated raster color operations.
    /// Ignore disabled, transparent or neutral adjustments.
    pub fn has_visible_adjustments(&self) -> bool {
        self.layers.iter().any(|l| l.visible && l.opacity > 0.0
            && l.adjustment().is_some_and(|a| !a.is_identity())
            && l.group.and_then(|id| self.group(id)).is_none_or(|g| g.visible && g.opacity > 0.0))
    }
    pub fn add_adjustment(&mut self, name: impl Into<String>, value: Adjustment) -> u32 {
        let l = self.add(name);
        l.kind = Kind::Adjustment(value);
        l.id
    }
    fn pair(&self, id: u32) -> Option<std::ops::Range<usize>> {
        let id = self.owner(id)?; let i = self.index(id)?;
        let end = i + 1 + usize::from(self.layers.get(i+1).is_some_and(|l| l.mask_of == Some(id)));
        Some(i..end)
    }
    fn bounds(&self, id: u32) -> Option<std::ops::Range<usize>> {
        let first = self.layers.iter().position(|l| l.group == Some(id))?;
        let end = self.layers.iter().rposition(|l| l.group == Some(id))? + 1;
        Some(first..end)
    }
    fn prune_groups(&mut self) { Rc::make_mut(&mut self.groups).retain(|g| self.layers.iter().any(|l| l.group == Some(g.id))); }

    /// Adds a paint layer above its current owner/mask pair, inheriting the group.
    pub fn add(&mut self, name: impl Into<String>) -> &mut Layer {
        let id = self.new_id();
        let mut l = Layer::new(id, name, self.count());
        let i = if let Some(r) = self.pair(self.active) { l.group = self.layers[r.start].group; r.end } else { self.layers.len() };
        self.layers.insert(i, Rc::new(l));
        self.active = id;
        Rc::make_mut(&mut self.layers[i])
    }
    /// An empty mask is fully revealing. The alpha-weighted darkness of the mask
    /// will be subtracted from the owner's coverage in the compositor.
    pub fn add_mask(&mut self, id: u32, name: impl Into<String>) -> Option<u32> {
        let owner = self.owner(id)?;
        if let Some(m) = self.mask_for(owner) { self.active = m; return Some(m); }
        let i = self.index(owner)?;
        let id = self.new_id();
        let mut l = Layer::new(id, name, self.count());
        l.mask_of = Some(owner);
        l.group = self.layers[i].group;
        self.layers.insert(i+1, Rc::new(l));
        self.active = id;
        Some(id)
    }
    pub fn remove(&mut self, id: u32) {
        let Some(i) = self.index(id) else { return };
        if let Some(owner) = self.layers[i].mask_of {
            self.layers.remove(i);
            if self.active == id { self.active = owner; }
        } else {
            let r = self.pair(id).unwrap();
            if self.paint_count() <= 1 { return; }
            let was = self.layers[r.clone()].iter().any(|l| l.id == self.active);
            // What hung on it now hangs on what it hung on itself.
            let up = self.layers[r.start].parent;
            self.layers.drain(r);
            for l in &mut self.layers { if l.parent == Some(id) { Rc::make_mut(l).parent = up; } }
            if was { self.active = self.layers[..i].iter().rev().chain(self.layers[i..].iter()).find(|l| l.mask_of.is_none()).map_or(0, |l| l.id); }
        }
        self.prune_groups();
    }
    pub fn duplicate(&mut self, id: u32, suffix: &str) {
        let Some(r) = self.pair(id) else { return };
        let mut owner = (*self.layers[r.start]).clone();
        owner.id = self.new_id();
        owner.name = format!("{} {suffix}", owner.name);
        owner.hold = false;
        let id = owner.id;
        let mut pair = vec![Rc::new(owner)];
        if r.len() == 2 {
            let mut m = (*self.layers[r.start+1]).clone();
            m.id = self.new_id();
            m.mask_of = Some(id);
            pair.push(Rc::new(m));
        }
        self.layers.splice(r.end..r.end, pair);
        self.active = id;
    }
    /// Groups are non-nested and contiguous. Move a layer and its attached mask
    /// together into the requested group, or just above its former group.
    pub fn assign_group(&mut self, id: u32, group: Option<u32>) {
        let Some(r) = self.pair(id) else { return };
        let old = self.layers[r.start].group;
        if old == group || group.is_some_and(|g| self.group(g).is_none()) { return; }
        let mut pair = self.layers.drain(r.clone()).collect::<Vec<_>>();
        for l in &mut pair { Rc::make_mut(l).group = group; }
        let at = group.and_then(|g| self.bounds(g)).or_else(|| if group.is_none() { old.and_then(|g| self.bounds(g)) } else { None }).map_or(r.start, |r| r.end);
        self.layers.splice(at..at, pair);
        self.prune_groups();
    }
    pub fn new_group(&mut self, id: u32, name: impl Into<String>) -> Option<u32> {
        let r = self.pair(id)?;
        if self.layers[r.start].group.is_some() { return None; }
        let group = self.new_id();
        Rc::make_mut(&mut self.groups).push(Group { id: group, name: name.into(), visible: true, opacity: 1.0 });
        for i in r { Rc::make_mut(&mut self.layers[i]).group = Some(group); }
        Some(group)
    }
    /// Takes several layers into one new group, which lies where the topmost of them was.
    pub fn group_all(&mut self, ids: &[u32], name: impl Into<String>) -> Option<u32> {
        let goes = |l: &Layer| ids.contains(&l.mask_of.unwrap_or(l.id));
        let top = self.layers.iter().rposition(|l| goes(l))?;
        // Not into the middle of a group the topmost one leaves.
        let at = self.layers[top].group.and_then(|g| self.bounds(g)).map_or(top + 1, |r| r.end);
        let group = self.new_id();
        let above = self.layers.split_off(at);
        let (mut mine, rest): (Vec<_>, Vec<_>) = self.layers.drain(..).partition(|l| goes(l));
        for l in &mut mine { Rc::make_mut(l).group = Some(group); }
        self.layers = rest;
        self.layers.extend(mine);
        self.layers.extend(above);
        Rc::make_mut(&mut self.groups).push(Group { id: group, name: name.into(), visible: true, opacity: 1.0 });
        self.prune_groups();
        Some(group)
    }
    pub fn ungroup(&mut self, id: u32) {
        for l in &mut self.layers { if l.group == Some(id) { Rc::make_mut(l).group = None; } }
        Rc::make_mut(&mut self.groups).retain(|g| g.id != id);
    }
    /// A drop always moves an owner and mask together. Dropping on a child
    /// puts the moved pair into that child's group.
    pub fn move_pair(&mut self, id: u32, to: usize) {
        let Some(from) = self.pair(id) else { return };
        let Some(target) = self.layers.get(to).map(|l| l.mask_of.unwrap_or(l.id)) else { return };
        let Some(dest) = self.pair(target) else { return };
        if from.start == dest.start { return; }
        let group = self.layers[dest.start].group;
        let up = from.start < dest.start;
        let mut pair = self.layers.drain(from).collect::<Vec<_>>();
        for l in &mut pair { Rc::make_mut(l).group = group; }
        let dest = self.pair(target).unwrap();
        let at = if up { dest.end } else { dest.start };
        self.layers.splice(at..at, pair);
        self.prune_groups();
    }
    pub fn move_group(&mut self, id: u32, up: bool) {
        let Some(r) = self.bounds(id) else { return };
        let neighbor = if up { self.layers.get(r.end) } else { r.start.checked_sub(1).and_then(|i| self.layers.get(i)) };
        let Some(neighbor) = neighbor else { return };
        let dest = neighbor.group.and_then(|g| self.bounds(g)).or_else(|| self.pair(neighbor.id)).unwrap();
        if up { self.layers[r.start..dest.end].rotate_left(r.len()); }
        else { self.layers[dest.start..r.end].rotate_right(r.len()); }
    }
    /// Validate the shape of all groups and mask pairs when opening a file.
    pub fn valid_structure(&self) -> bool {
        let mut ids = std::collections::HashSet::new();
        if self.layers.iter().map(|l| l.id).chain(self.groups.iter().map(|g| g.id)).any(|i| i == 0 || i == u32::MAX || !ids.insert(i)) { return false; }
        if self.paint_count() == 0 { return false; }
        for (i, l) in self.layers.iter().enumerate() {
            if l.group.is_some_and(|g| self.group(g).is_none()) { return false; }
            if let Some(a) = l.adjustment() && (!a.valid() || !l.is_blank() || l.mask_of.is_some() || l.mat.on || l.clip || l.lock || l.blend != Blend::Normal || !(0.0..=1.0).contains(&l.opacity)) { return false; }
            if let Some(owner) = l.mask_of {
                let Some(p) = i.checked_sub(1).and_then(|i| self.layers.get(i)) else { return false };
                if p.id != owner || p.mask_of.is_some() || p.group != l.group || !matches!(l.kind, Kind::Paint) { return false; }
            }
        }
        self.groups.iter().all(|g| g.opacity.is_finite() && (0.0..=1.0).contains(&g.opacity) && self.bounds(g.id).is_some_and(|r| self.layers[r].iter().all(|l| l.group == Some(g.id))))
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
        // Mask/group structural edits can change a different layer's coverage.
        // Check on the existing changed-layer path, not a second scan per stroke.
        let mut out = vec![false; self.count()];
        let mark = |l: &Layer, out: &mut Vec<bool>| if l.visible { for (o, c) in out.iter_mut().zip(l.cels.iter()) { *o |= !c.is_empty(); } };
        if !Rc::ptr_eq(&self.groups,&o.groups) {
            if self.groups.len()!=o.groups.len() || self.groups.iter().zip(o.groups.iter()).any(|(a,b)|a.id!=b.id) { return None; }
            // Group rename has no visual effect. Opacity/visibility only
            // affect painted group tiles and any later clipping chain.
            let changed = self.groups.iter().zip(o.groups.iter()).filter(|(a,b)| a.opacity!=b.opacity || a.visible!=b.visible).map(|(a,_)|a.id).collect::<std::collections::HashSet<_>>();
            if !changed.is_empty() {
                for l in self.layers.iter().chain(o.layers.iter()) { if l.clip || l.group.is_some_and(|g|changed.contains(&g)) { mark(l,&mut out); } }
                // A pass-through group can contain an adjustment of the
                // accumulated image outside the group. Include its lower layers.
                for state in [self, o] {
                    if let Some(i) = state.layers.iter().rposition(|l| l.adjustment().is_some() && l.group.is_some_and(|g| changed.contains(&g))) {
                        for l in &state.layers[..i] { mark(l,&mut out); }
                    }
                }
            }
        }
        let mut order_changed = self.layers.len() != o.layers.len();
        let mut moved = order_changed;
        for (i, l) in self.layers.iter().enumerate() {
            match o.layers.get(i) {
                Some(p) if Rc::ptr_eq(p, l) => {}
                Some(p) if p.id == l.id => {
                    if l.group != p.group || l.mask_of != p.mask_of || (l.mask_of.is_some() && l.visible != p.visible) { return None; }
                    match (l.adjustment(), p.adjustment()) {
                        (Some(a), Some(b)) => {
                            if a != b || l.visible != p.visible || l.opacity != p.opacity {
                                let active = |l: &Layer, a: Adjustment| l.visible && l.opacity > 0.0 && !a.is_identity();
                                if active(l,a) || active(p,b) {
                                    // A parameter change affects occupied tiles
                                    // below the adjustment, not transparent
                                    // untouched tiles or layers above it.
                                    for lower in self.layers[..i].iter().chain(o.layers[..i].iter()) { mark(lower,&mut out); }
                                }
                            }
                            continue;
                        }
                        (Some(_), None) | (None, Some(_)) => return None,
                        _ => {}
                    }
                    if !l.same_look(p) { mark(l, &mut out); mark(p, &mut out);
                        // What it was clipped to, or what is clipped to it, can look different everywhere.
                        if l.clip != p.clip || l.visible != p.visible { moved = true; }
                    }
                    if !Rc::ptr_eq(&l.cels, &p.cels) && (l.visible || p.visible) { for (o, (a, b)) in out.iter_mut().zip(l.cels.iter().zip(p.cels.iter())) { *o |= !a.same(b); } }
                }
                _ => { moved = true; order_changed = true; mark(l, &mut out); }
            }
        }
        if moved { for l in self.layers.iter().chain(&o.layers) { if l.mask_of.is_some() || l.group.is_some() || (order_changed && l.adjustment().is_some()) { return None; } if self.index(l.id).map(|i| i as i64).unwrap_or(-1) != o.index(l.id).map(|i| i as i64).unwrap_or(-1) || l.clip { mark(l, &mut out); } } }
        Some(out)
    }
}

#[cfg(test)]
mod hardening_selection_tests {
    use super::*;
    #[test] fn explicit_empty_selection_is_not_unrestricted(){
        let s=Selection::explicit(2,2,vec![0;4]);assert_eq!(s.rect,[0;4]);
        assert_eq!(s.px,vec![0;4]);assert!(Selection::new(2,2,vec![0;4]).is_none());
    }
}
