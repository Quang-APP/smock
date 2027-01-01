//! What the app does, without its window: the open picture, the tools and everything the buttons call.
pub mod class;
pub mod cut;
pub mod files;
pub mod gradient;
pub mod hand;
pub mod layers;
pub mod paint;
pub mod ply;
pub mod refs;
pub mod scene;
pub mod settings;
pub mod several;
pub mod symmetry;

use crate::{engine::{Engine, Ink, Mirror, Mode, Pattern, brush::Brush, doc::*}, gpu::Gpu, i18n::tr, mesh::Mesh, stock, view::{Camera, Look, Sheet, View}};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use settings::Settings;
use std::{path::PathBuf, rc::Rc, sync::{Arc, mpsc}, time::{Instant, SystemTime}};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Tool { Brush, Eraser, Blend, Fill, Gradient, Pick, Select, Cut, Move, Shape, Sticker, Guide }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum FillKind { Area, Face, Piece, All }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum SelKind { Rect, Lasso, Wand }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ShapeKind { Edit, Rect, Ellipse, Poly, Star, Line, Curve, Free }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Pane { Model, Both, Picture }

/// The box around something that is being moved: in pixels of the picture.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Frame { pub c: Vec2, pub half: Vec2, pub angle: f32 }
impl Frame {
    pub fn at(&self, q: Vec2) -> Vec2 { self.c + Vec2::from_angle(self.angle).rotate(q * self.half) }
    /// Into the box's own measure: -1..1.
    pub fn of(&self, p: Vec2) -> Vec2 { Vec2::from_angle(-self.angle).rotate(p - self.c) / vec2(if self.half.x.abs() < 1e-3 { 1e-3 } else { self.half.x }, if self.half.y.abs() < 1e-3 { 1e-3 } else { self.half.y }) }
    pub fn round(r: [f32; 4]) -> Self { Self { c: vec2(r[0] + r[2], r[1] + r[3]) * 0.5, half: vec2(r[2] - r[0], r[3] - r[1]) * 0.5, angle: 0.0 } }
}

/// The open picture's place in the world.
pub struct Doc {
    pub identity: u64,
    pub disk: Option<(PathBuf, Option<crate::io::FileStamp>)>,
    pub name: String,
    pub path: Option<PathBuf>,
    /// `Engine::edits` when it was last saved.
    pub saved: u64,
    /// The board it was saved with.
    pub board: Option<String>,
    pub model: Option<PathBuf>,
    pub model_time: Option<SystemTime>,
    /// Hard pixels: pixel art.
    pub crisp: bool,
    pub export: Option<files::Export>,
    /// Where the emergency copy goes.
    pub rescue: Option<files::Rescue>,
    pub rescued: u64,
    /// The model in Blender this belongs to.
    pub link: Option<String>,
}

pub struct Toast { pub text: String, pub bad: bool, pub born: Instant, pub act: Option<(&'static str, Act)> }
#[derive(Clone)]
pub enum Act { Reveal(PathBuf), Unwrap, Undo }

pub enum Dialog {
    New { w: u32, h: u32, crisp: bool, tiling: bool },
    /// A model was read; how large should its picture be?
    Texture { mesh: Rc<Mesh>, path: Option<PathBuf>, side: u32, crisp: bool, unwrap: bool, state: crate::mesh::UvState },
    Export(files::Export),
    Settings,
    Keys,
    Size { w: u32, h: u32, scale: bool },
    Blender,
    /// Something is not saved yet; what was about to happen.
    Unsaved(Next),
}
#[derive(Clone, PartialEq)]
pub enum Next { Quit, Home, Open(PathBuf), New { w: u32, h: u32, crisp: bool, tiling: bool }, Pick(Want), Link, Ply }
/// What a file is chosen for.
#[derive(Clone, PartialEq, Debug)]
pub enum Want { Open, Save, Folder, Picture, Sticker, Pattern, Model, Addon, Board }

/// What threads send back.
pub enum News {
    Chosen(Want, Option<PathBuf>, Option<Next>, Option<u64>),
    Unwrapped(Mesh),
    Creases(Vec<f32>, u32, u32),
    Saved(Result<crate::io::FileStamp, String>, PathBuf, files::SaveRevision, Option<Next>),
    Exported(Result<PathBuf, String>),
    Rescued(u64),
    Link(crate::link::FromBlender),
    /// A picture of the board, as large as it was asked for.
    Ref(PathBuf, u32, Result<(u32, u32, Vec<u8>), String>),
    Trace(Result<Box<refs::NewTrace>, String>),
    Sent(Result<ply::Sent, String>),
}
pub struct Job { pub what: &'static str, pub done: Arc<std::sync::atomic::AtomicU32> }

/// Wakes the window from another thread.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

pub struct Studio {
    pub gpu: Arc<Gpu>,
    pub engine: Engine,
    pub view: View,
    pub set: Settings,
    pub doc: Option<Doc>,
    pub tool: Tool,
    /// The tool to go back to when a key is let go.
    pub before_tool: Option<Tool>,
    pub sheet: Sheet,
    pub cam: Camera,
    pub sheet_to: Option<(Sheet, Sheet, Instant)>,
    pub cam_to: Option<(Camera, Camera, Instant)>,
    /// Where the two views are in the window, in its pixels.
    pub sheet_area: Option<[f32; 4]>,
    pub space_area: Option<[f32; 4]>,
    pub scale: f32,
    pub hand: hand::Hand,
    pub pattern: Option<Pattern>,
    /// The mask brush is independent of the ordinary two-color palette.
    pub mask_gray: f32,
    /// The fill tool keeps a pattern of its own: whether it is in use now, and the one put aside.
    spare: (bool, Option<Pattern>),
    /// The box around the part that was taken up.
    pub frame: Option<Frame>,
    pub shape: Option<usize>,
    with: several::With,
    pub nodes: bool,
    /// The point of it that was pressed last.
    pub node: Option<usize>,
    /// The sticker to put down with the next press.
    pub armed: Option<(Picture, bool)>,
    pub stickers: Vec<(String, Picture)>,
    pub patterns: Vec<(String, Picture)>,
    pub toasts: Vec<Toast>,
    pub dialog: Option<Dialog>,
    pub jobs: Vec<Job>,
    pub saving: bool,
    pub news: mpsc::Receiver<News>,
    pub tell: mpsc::Sender<News>,
    pub wake: Wake,
    pub kept: crate::io::Kept,
    pub rescues: Vec<files::Rescue>,
    pub link: crate::link::Link,
    pub quit: bool,
    /// The drawing course, while it is open.
    pub class: Option<Box<crate::course::Class>>,
    pub zen: bool,
    pub light: f32,
    pub wire: bool,
    owners: Option<(Arc<Vec<[Vec2; 3]>>, u32, u32, Arc<Vec<u32>>)>,
    plain_cache:Option<paint::PlainCache>,
    pub again: Option<&'static str>,
    /// Layer pictures in the list are redrawn when these change.
    pub thumbs: std::collections::HashMap<u32, layers::Thumb>,
    pub watch: Instant,
    pub waiting: Vec<News>,
    /// Something came in that changes what is on the screen.
    pub stir: bool,
    pub refs: refs::Refs,
    /// The faint picture is in hand, not a layer.
    pub tracing: bool,
    /// Colours at the tip of the pen.
    pub quick: Option<crate::ui::quick::Quick>,
    pub guide: scene::Guide,
    /// The solid in hand, and the one that has only just come.
    pub block: Option<u32>,
    pub grown: Option<(u32, Instant)>,
    pub gradient_draft: Option<gradient::Draft>,
    /// The part just cut off, and what has to be known before one can be.
    pub cutting: Option<cut::Cutting>,
    pub cut_ask: Option<cut::Ask>,
    /// How many were cut since the app was opened: the first one gets a word of explanation.
    pub cut_count: u32,
    /// Which part of the layer looked at alone is hidden by others: as a small picture, and for which state.
    pub hidden: Option<(egui::TextureHandle, u32, u64, usize)>,
    /// The picture copied last and where it came from, so that it goes back to that place.
    pub copied: Option<(u64, [u32; 2])>,
}

impl Studio {
    pub fn new(gpu: Arc<Gpu>, format: wgpu::TextureFormat, set: Settings, wake: Wake) -> Self {
        let (tell, news) = mpsc::channel();
        crate::i18n::set(set.lang);
        let mut s = Self {
            engine: Engine::new(gpu.clone(), 1, 1), view: View::new(&gpu, format), gpu, doc: None, tool: Tool::Brush, before_tool: None,
            sheet: Sheet::default(), cam: Camera::default(), sheet_to: None, cam_to: None, sheet_area: None, space_area: None, scale: 1.0, hand: hand::Hand::default(),
            pattern: None, mask_gray: 0.0, spare: (false, None), frame: None, shape: None, with: Default::default(), nodes: false, node: None, armed: None, stickers: vec![], patterns: vec![], toasts: vec![], dialog: None, jobs: vec![], saving: false, news, tell: tell.clone(), wake: wake.clone(),
            kept: Default::default(), rescues: files::Rescue::left_over(), link: crate::link::Link::new(tell, wake), quit: false, class: None, zen: false, light: 0.0, wire: false, owners: None, plain_cache:None, again: None, thumbs: Default::default(), watch: Instant::now(), waiting: vec![], stir: false, refs: Default::default(), tracing: false, quick: None, guide: Default::default(), block: None, grown: None, gradient_draft: None, cutting: None, cut_ask: None, cut_count: 0, hidden: None, copied: None, set,
        };
        s.load_library();
        s
    }

    pub fn has_model(&self) -> bool { self.engine.state.mesh.is_some() }
    pub fn crisp(&self) -> bool { self.doc.as_ref().is_some_and(|d| d.crisp) }
    pub fn dirty(&self) -> bool { self.doc.as_ref().is_some_and(|d| d.saved != self.engine.edits || d.board != self.refs.name()) || self.engine.lifted() }
    pub fn size(&self) -> Vec2 { vec2(self.engine.state.w as f32, self.engine.state.h as f32) }

    pub fn say(&mut self, text: impl Into<String>) { self.toast(text, false, None) }
    pub fn fail(&mut self, text: impl Into<String>) { self.toast(text, true, None) }
    pub fn toast(&mut self, text: impl Into<String>, bad: bool, act: Option<(&'static str, Act)>) {
        let text = text.into();
        self.toasts.retain(|t| t.text != text);
        self.toasts.push(Toast { text, bad, born: Instant::now(), act });
        if self.toasts.len() > 3 { self.toasts.remove(0); }
    }
    /// Work on another thread, with its progress shown.
    pub fn job(&mut self, what: &'static str, f: impl FnOnce(&(dyn Fn(f32) + Sync)) -> News + Send + 'static) {
        if self.jobs.iter().any(|j| j.what == what) { return; }
        let done = Arc::new(std::sync::atomic::AtomicU32::new(0));
        self.jobs.push(Job { what, done: done.clone() });
        let (tell, wake) = (self.tell.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let w = wake.clone();
            let n = f(&move |k| { let v = (k * 100.0) as u32; if done.swap(v, std::sync::atomic::Ordering::Relaxed) != v { w(); } });
            let _ = tell.send(n);
            wake();
        });
    }

    /// Looks at what came in and at the clock. Answers when it wants to be called again.
    pub fn tick(&mut self) -> Option<std::time::Duration> {
        while let Ok(n) = self.news.try_recv() { self.waiting.push(n); }
        // Not while the hand is drawing: news can change the picture.
        if !self.engine.stroking() { for n in std::mem::take(&mut self.waiting) { self.heard(n); } }
        self.files_tick();
        self.link_tick();
        if self.doc.is_none() { self.plain_cache=None; return None; }
        if self.link.waiting(&self.engine.comp.changed, self.engine.stroking()) { return Some(std::time::Duration::from_millis(12)); }
        let busy = self.engine.idle();
        Some(std::time::Duration::from_millis(if busy { 4 } else { 1000 }))
    }
    fn heard(&mut self, n: News) {
        if !matches!(n, News::Link(crate::link::FromBlender::Shown(_))) { self.stir = true; }
        match n {
            News::Chosen(w, p, next, identity) => self.chosen(w, p, next, identity),
            News::Unwrapped(m) => {
                self.jobs.retain(|j| j.what != "Unwrapping");
                // Only if it is still the model that was sent off.
                if self.engine.state.mesh.as_ref().is_some_and(|o| Arc::ptr_eq(&o.tri, &m.tri)) { self.replace_mesh(m, "Unwrap UVs"); self.say(tr("New UV layout ready, paint kept")); }
            }
            News::Creases(v, w, h) => { self.jobs.retain(|j| j.what != "Shading creases"); self.add_creases(&v, w, h); }
            News::Saved(r, p, revision, next) => self.saved(r, p, revision, next),
            News::Exported(r) => { self.jobs.retain(|j| j.what != "Exporting"); match r { Ok(p) => { let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); self.toast(format!("{} {name}", tr("Exported")), false, Some((tr("Show in folder"), Act::Reveal(p)))); } Err(e) => self.fail(format!("{}: {e}", tr("Could not export"))) } }
            News::Rescued(e) => if let Some(d) = &mut self.doc { d.rescued = e; },
            News::Link(m) => self.from_blender(m),
            News::Ref(f, side, r) => self.ref_came(f, side, r),
            News::Trace(r) => self.trace_came(r),
            News::Sent(r) => { self.jobs.retain(|j| j.what != "Sending to Ply"); self.sent(r); }
        }
    }
    pub fn act(&mut self, a: Act) { match a { Act::Reveal(p) => crate::desk::reveal(&p), Act::Unwrap => self.unwrap(), Act::Undo => self.undo() } }

    // ---- tools ----

    pub fn go(&mut self, t: Tool) {
        if self.tool == t && !self.tracing { return; }
        self.settle_down();
        if matches!(t, Tool::Shape | Tool::Sticker | Tool::Guide) && self.editing_mask() {
            self.engine.state.active = self.engine.state.owner(self.engine.state.active).unwrap_or(self.engine.state.active);
        }
        self.tool = t;
        self.tracing = false;
        if t == Tool::Guide { self.guide.show = true; self.begin_scene(); }
        self.swap_pattern();
        self.nodes = false;
        if t != Tool::Cut { self.cutting = None; }
        if t != Tool::Shape { self.shape = None; }
        if t != Tool::Sticker { self.armed = None; }
        if t == Tool::Move { self.take_up(); }
    }
    fn swap_pattern(&mut self) { let f = self.tool == Tool::Fill; if f != self.spare.0 { self.spare.0 = f; std::mem::swap(&mut self.pattern, &mut self.spare.1); } }
    /// Puts down what is being moved, ends a curve under way.
    pub fn settle_down(&mut self) {
        self.cut_ask = None;
        self.cancel_gradient();
        self.end_curve();
        if self.engine.lifted() { self.engine.drop_lift(true); }
        self.engine.finish();
        self.frame = None;
        self.again = None;
    }
    /// Takes a brush from the rack into the hand.
    pub fn take_brush(&mut self, i: usize) {
        let was = self.set.kind;
        if was != i { self.set.brush_last.retain(|k| *k != was && *k != i); self.set.brush_last.insert(0, was); self.set.brush_last.truncate(crate::ui::brushes::LAST + 1); }
        self.set.kind = i;
        self.go(Tool::Brush);
    }
    pub fn brush(&self) -> &Brush { match self.tool { Tool::Eraser => &self.set.eraser, Tool::Blend => &self.set.smear, _ => &self.set.brushes[self.set.kind] } }
    pub fn brush_mut(&mut self) -> &mut Brush { match self.tool { Tool::Eraser => &mut self.set.eraser, Tool::Blend => &mut self.set.smear, _ => &mut self.set.brushes[self.set.kind] } }
    pub fn shut_quick(&mut self) { if let Some(q) = &mut self.quick { q.shut.get_or_insert_with(Instant::now); } }
    pub fn paints(&self) -> bool { matches!(self.tool, Tool::Brush | Tool::Eraser | Tool::Blend) }
    pub fn editing_mask(&self) -> bool { self.engine.state.layer().is_some_and(|l| l.mask_of.is_some()) }
    pub fn ink(&self) -> Ink {
        if self.editing_mask() { Ink { color: [self.mask_gray; 3], pattern: None } }
        else { Ink { color: self.set.color, pattern: self.pattern.clone() } }
    }
    pub fn mode(&self) -> Mode { if self.tool == Tool::Eraser { Mode::Erase } else { Mode::Paint } }
    pub fn mirror(&mut self) -> &mut Mirror { &mut self.engine.mirror }

    pub fn set_color(&mut self, c: [f32; 3]) {
        if self.editing_mask() { self.mask_gray = (c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11).clamp(0.0, 1.0); return; }
        self.set.color = c;
        if self.tool == Tool::Shape && let Some(i) = self.shape { let again = self.again == Some("Color"); self.shapes("Color", again, |v| if let Some(s) = v.get_mut(i) { if s.fill.is_some() { s.fill = Some(c); } else { s.line = Some(c); } }); self.again = Some("Color"); }
    }
    /// A colour that was really used goes to the front of the last ones.
    pub fn used(&mut self, c: [f32; 3]) {
        if self.editing_mask() { return; }
        let near = |a: &[f32; 3]| (0..3).all(|i| (a[i] - c[i]).abs() < 0.012);
        self.set.last.retain(|a| !near(a));
        self.set.last.insert(0, c);
        self.set.last.truncate(12);
    }
    pub fn undo(&mut self) {
        if self.cancel_gradient() { return; }
        self.again = None;
        if self.hand.curve.is_some() { self.hand.back_curve(); return; }
        if self.engine.lifted() { self.engine.drop_lift(false); self.frame = None; if self.tool == Tool::Move { self.go(Tool::Brush); } return; }
        let mesh = self.engine.state.mesh.clone();
        self.engine.undo();
        self.after_history(mesh);
    }
    pub fn redo(&mut self) { if self.cancel_gradient() { return; } self.again = None; let mesh = self.engine.state.mesh.clone(); self.engine.redo(); self.after_history(mesh); }
    fn after_history(&mut self, mesh: Option<Rc<Mesh>>) {
        self.frame = None;
        if self.editing_mask() && matches!(self.tool, Tool::Shape | Tool::Sticker | Tool::Guide) { self.tool = Tool::Brush; }
        if self.tracing && self.engine.state.trace.is_none() { self.go(Tool::Brush); }
        if self.block.is_some() && self.block_now().is_none() { self.block = None; }
        if self.shape.is_some_and(|i| self.shapes_now().is_none_or(|v| i >= v.len())) { self.shape = None; }
        // The model's layout went back as well: Blender has to know.
        if let (Some(a), Some(b)) = (&mesh, &self.engine.state.mesh) && !Rc::ptr_eq(a, b) { self.send_layout(); }
    }

    // ---- looking ----

    /// The picture as in a mirror, only on the screen: mistakes stand out when a drawing is seen the other way round.
    pub fn flip_view(&mut self) {
        self.sheet_to = None;
        let s = &mut self.sheet;
        (s.flip, s.pan.x, s.angle) = (!s.flip, -s.pan.x, -s.angle);
        if self.pane() == Pane::Model { self.set.pane = Pane::Both; }
    }
    pub fn pane(&self) -> Pane { if self.has_model() { self.set.pane } else { Pane::Picture } }
    pub fn fit(&mut self, smooth: bool) {
        if let Some(a) = self.sheet_area { let to = Sheet { flip: self.sheet.flip, ..Sheet::fit(a, self.size(), 58.0 * self.scale) }; self.sheet_to = smooth.then_some((self.sheet, to, Instant::now())); if !smooth { self.sheet = to; } }
        if let Some(m) = self.engine.state.mesh.clone() { let to = Camera { yaw: self.cam.yaw, pitch: self.cam.pitch, ..Camera::fit(&m) }; if smooth { self.look_from(to); } else { self.cam = to; self.cam_to = None; } }
    }
    pub fn look_from(&mut self, mut to: Camera) {
        // The short way round.
        let turn = std::f32::consts::TAU;
        to.yaw = self.cam.yaw + (to.yaw - self.cam.yaw + turn * 1.5).rem_euclid(turn) - turn * 0.5;
        self.cam_to = Some((self.cam, to, Instant::now()));
    }
    /// Moves the views a bit further on their way. Answers whether they are still under way.
    pub fn glide(&mut self) -> bool {
        const LONG: f32 = 0.26;
        let k = |t: Instant| { let u = (t.elapsed().as_secs_f32() / LONG).min(1.0); if crate::ui::motion::calm() { 1.0 } else { 1.0 - (1.0 - u).powi(4) } };
        let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
        if let Some((a, b, t)) = self.cam_to {
            let u = k(t);
            self.cam = if u >= 1.0 { self.cam_to = None; b } else { Camera { target: a.target.lerp(b.target, u), yaw: mix(a.yaw, b.yaw, u), pitch: mix(a.pitch, b.pitch, u), dist: a.dist * (b.dist / a.dist).powf(u), fov: mix(a.fov, b.fov, u) } };
        }
        if let Some((a, b, t)) = self.sheet_to {
            let u = k(t);
            self.sheet = if u >= 1.0 { self.sheet_to = None; b } else { let z = a.zoom * (b.zoom / a.zoom).powf(u); Sheet { pan: a.pan.lerp(b.pan, u), zoom: z, angle: mix(a.angle, b.angle, u), flip: b.flip } };
        }
        self.refs.glide() || self.grown.is_some() || self.cam_to.is_some() || self.sheet_to.is_some()
    }
    pub fn next_look(&mut self) { self.set.look = match self.set.look { Look::Lit => Look::Toon, Look::Toon => Look::Flat, Look::Flat => Look::Lit }; }

    /// Which triangle each pixel belongs to, worked out once.
    pub fn owners(&mut self) -> Option<Arc<Vec<u32>>> {
        let m = self.engine.state.mesh.clone()?;
        let (w, h) = (self.engine.state.w, self.engine.state.h);
        if self.owners.as_ref().is_none_or(|(u, a, b, _)| !Arc::ptr_eq(u, &m.uv) || *a != w || *b != h) { self.owners = Some((m.uv.clone(), w, h, Arc::new(m.owners(w, h)))); }
        self.owners.as_ref().map(|o| o.3.clone())
    }

    // ---- stickers and patterns to choose from ----

    fn load_library(&mut self) {
        for (i, n) in stock::PATTERNS.iter().enumerate() { let (w, h, px) = stock::pattern(i); self.patterns.push((n.to_string(), Picture { name: n.to_string(), w, h, px: Rc::new(px), id: crate::io::new_id() })); }
        for (i, n) in stock::STICKERS.iter().enumerate() { if let Some((w, h, px)) = crate::vector::picture(&stock::sticker(i), 512) { self.stickers.push((n.to_string(), Picture { name: n.to_string(), w, h, px: Rc::new(px), id: crate::io::new_id() })); } }
        for (dir, sticker) in [("stickers", true), ("patterns", false)] {
            let mut files: Vec<PathBuf> = std::fs::read_dir(crate::desk::data().join(dir)).into_iter().flatten().flatten().map(|e| e.path()).collect();
            files.sort();
            for p in files { if let Some(pic) = std::fs::read(&p).ok().and_then(|d| self.picture_of(&p, &d).ok()) { if sticker { self.stickers.push((pic.name.clone(), pic)); } else { self.patterns.push((pic.name.clone(), pic)); } } }
        }
    }
    pub fn picture_of(&self, p: &std::path::Path, data: &[u8]) -> Result<Picture, String> {
        let (w, h, px) = crate::io::picture(data, self.gpu.max_size.min(8192))?;
        Ok(Picture { name: p.file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned()), w, h, px: Rc::new(px), id: crate::io::new_id() })
    }
    /// Keeps a picture for next time, and has it at hand now.
    pub fn keep_picture(&mut self, pic: Picture, sticker: bool) {
        let dir = crate::desk::data().join(if sticker { "stickers" } else { "patterns" });
        let name = crate::mesh::glb::sanitize(&pic.name);
        let png = crate::io::png(pic.w, pic.h, &pic.px, true);
        std::thread::spawn(move || { let _ = std::fs::create_dir_all(&dir); let mut p = dir.join(format!("{name}.png")); let mut n = 2; while p.exists() { p = dir.join(format!("{name}-{n}.png")); n += 1; } let _ = std::fs::write(p, png); });
        if sticker { self.arm(pic.clone()); self.stickers.push((pic.name.clone(), pic)); } else { self.pattern = Some(Pattern { picture: pic.clone(), scale: 1.0, angle: 0.0, tinted: false }); self.patterns.push((pic.name.clone(), pic)); }
    }
    pub fn arm(&mut self, pic: Picture) { if self.tool != Tool::Sticker { self.go(Tool::Sticker); } let crisp = self.crisp(); self.armed = Some((pic, crisp)); self.frame = None; }
}
