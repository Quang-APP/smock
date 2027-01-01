//! What the hand does over the picture and the model: pen, mouse and keys that are held.
use super::{paint::How, settings::PenButton, *};
use crate::{engine::brush::{Tip, Touch}, vector::{Geo, Node, Shape, smooth}};
use glam::Vec3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button { Main, Middle, Right, /// The buttons on a pen.
    Side(u8), /// The other end of the pen.
    Rubber }
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Mods { pub shift: bool, pub ctrl: bool, pub alt: bool }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grip { Inside, Turn, /// A corner or an edge, by its place on the box.
    Side(Vec2) }

#[derive(Clone, Debug, Default)]
pub enum Drag {
    #[default]
    None,
    Stroke { model: bool, erase: bool, tool: Option<Tool> },
    Pan, Turn, Orbit, Shift, Zoom,
    Gradient { start: bool, offset: Vec2 },
    /// The brush's width, by moving sideways.
    Size { from: f32, x: f32 },
    Pick,
    Symmetry { grip: super::symmetry::Grip, before: Option<Vec2>, offset: Vec2 },
    /// The other button is down: held and moved it picks, let go at once it brings the colours.
    Ask(Vec2),
    Scene { part: super::scene::Part, from: Rc<super::scene::Scene>, at: Vec2, again: bool },
    Rect(Vec2, Vec2, How),
    Lasso(Vec<Vec2>, How),
    /// The joint of a part, with the scissors.
    Joint { id: u32, off: Vec2, again: bool },
    Box { grip: Grip, from: Frame, at: Vec2, again: bool },
    New { at: Vec2, to: Vec2 },
    Free(Vec<Vec2>),
    Node { i: usize, part: u8, again: bool, off: Vec2 },
    /// The handle of the point just made.
    Handle,
    Sticker { again: bool, off: Vec2 },
    /// Size and turn of a sticker on the model.
    StickerSize { w: f32, h: f32, up: Vec3, from: Vec2, again: bool },
    /// A new sticker on the flat picture grows from its middle.
    StickerNew { at: Vec2, k: f32 },
}

pub struct Hand {
    pub drag: Drag,
    pub at: Option<Vec2>,
    pub last: Vec2,
    pub mods: Mods,
    pub space: bool,
    /// Waits for a click that takes the new brush width.
    pub sizing: Option<(f32, f32)>,
    pub touches: Vec<Touch>,
    /// The end of the last stroke, for a straight line with Shift.
    end: Option<(bool, Vec2, Camera)>,
    pub curve: Option<Vec<Node>>,
    pub rail: Option<super::scene::Rail>,
    pub pen: bool,
    pub pressure: f32,
    pub rescued: Instant,
    pub quiet_since: Instant,
    clicked: Option<(Instant, Vec2)>,
}
impl Default for Hand { fn default() -> Self { Self { drag: Drag::None, at: None, last: Vec2::ZERO, mods: Mods::default(), space: false, sizing: None, touches: vec![], end: None, curve: None, rail: None, pen: false, pressure: 0.0, rescued: Instant::now(), quiet_since: Instant::now(), clicked: None } } }
impl Hand {
    pub fn quiet(&self) -> bool { matches!(self.drag, Drag::None) && self.quiet_since.elapsed().as_secs_f32() > 1.2 }
    /// What is being dragged, for measuring.
    pub fn doing(&self) -> &'static str {
        match self.drag {
            Drag::Gradient { .. } => "gradient", Drag::None => "", Drag::Stroke { .. } => "stroke", Drag::Pan => "pan", Drag::Turn => "turn", Drag::Orbit | Drag::Shift | Drag::Zoom => "model view", Drag::Size { .. } | Drag::Pick | Drag::Ask(_) | Drag::Handle => "other", Drag::Scene { .. } => "solid", Drag::Symmetry { .. } => "symmetry",
            Drag::Rect(..) | Drag::Lasso(..) => "select", Drag::Box { .. } => "box", Drag::New { .. } | Drag::Free(_) => "new shape", Drag::Node { .. } | Drag::Joint { .. } => "point", Drag::Sticker { .. } | Drag::StickerSize { .. } | Drag::StickerNew { .. } => "sticker",
        }
    }
    /// Whether only the newest place of the pointer matters, so that one step a frame is enough.
    pub fn one_step(&self) -> bool { !matches!(self.drag, Drag::Stroke { .. } | Drag::Lasso(..) | Drag::Free(_)) }
    pub fn busy(&self) -> bool { !matches!(self.drag, Drag::None) }
    pub fn back_curve(&mut self) { if let Some(c) = &mut self.curve { c.pop(); if c.is_empty() { self.curve = None; } } }
}

fn within(a: Option<[f32; 4]>, p: Vec2) -> bool { a.is_some_and(|a| p.x >= a[0] && p.y >= a[1] && p.x < a[0] + a[2] && p.y < a[1] + a[3]) }

impl Studio {
    pub fn over_space(&self, at: Vec2) -> bool { self.has_model() && within(self.space_area, at) }
    pub fn over_sheet(&self, at: Vec2) -> bool { within(self.sheet_area, at) }
    pub fn to_sheet(&self, at: Vec2) -> Vec2 { match self.sheet_area { Some(a) => self.sheet.matrix(a, self.size()).inverse().transform_point2(at), None => at } }
    pub fn on_sheet(&self, at: Vec2) -> Option<Vec2> { self.over_sheet(at).then(|| self.to_sheet(at)) }
    pub fn from_sheet(&self, p: Vec2) -> Vec2 { match self.sheet_area { Some(a) => self.sheet.matrix(a, self.size()).transform_point2(p), None => p } }
    /// What part of the model lies under a point of the window.
    pub fn aim(&self, at: Vec2) -> Option<(usize, Vec3, f32)> { aim(self.engine.state.mesh.as_ref()?, &self.cam, self.space_area?, at) }
    pub fn on_screen(&self, p: Vec3) -> Vec2 {
        let (Some(a), Some(m)) = (self.space_area, &self.engine.state.mesh) else { return Vec2::ZERO };
        let (lo, hi) = m.bounds();
        let q = self.cam.matrix(a[2], a[3], (hi - lo).length()).project_point3(p);
        vec2(a[0] + (q.x * 0.5 + 0.5) * a[2], a[1] + (0.5 - q.y * 0.5) * a[3])
    }
    /// Half the brush's width on the screen, where the pen is.
    pub fn ring(&self) -> Option<(Vec2, f32, u32)> {
        let at = self.hand.at?;
        let b = self.brush();
        let r = b.size * 0.5;
        if let Some((_, x)) = self.hand.sizing { let at = vec2(x, at.y); return self.ring_at(at, r, b.tip); }
        if !self.paints() || !matches!(self.hand.drag, Drag::None | Drag::Stroke { .. }) || self.hand.space || self.hand.mods.alt || self.symmetry_grip(at).is_some() { return None; }
        self.ring_at(at, r, b.tip)
    }
    fn ring_at(&self, at: Vec2, r: f32, tip: Tip) -> Option<(Vec2, f32, u32)> {
        if self.over_sheet(at) {
            if tip == Tip::Pixel {
                // Shows exactly the pixels that will be painted.
                let d = (r * 2.0).round().max(1.0);
                let p = self.to_sheet(at);
                let c = if d as i32 % 2 == 0 { p.round() } else { p.floor() + 0.5 };
                return Some((self.from_sheet(c), d * 0.5 * self.sheet.zoom, 1));
            }
            return Some((at, r * self.sheet.zoom, 0));
        }
        if self.over_space(at) {
            let m = self.engine.state.mesh.as_ref()?;
            let k = m.typical(self.size());
            let px = self.aim(at).map_or(self.cam.pixel(self.space_area?) * self.cam.dist, |a| a.2);
            return Some((at, r / k / px, 0));
        }
        None
    }

    fn pressure(&self, p: f32) -> f32 { p.clamp(0.0, 1.0).powf(self.set.press) }

    // ---- down ----

    /// A button or the pen went down over the picture. `p`: pressure, 1 for a mouse.
    pub fn press(&mut self, at: Vec2, b: Button, p: f32, t: f64) {
        self.hand.at = Some(at);
        if self.class.is_some() { return self.class_press(at, b, p, t); }
        self.hand.last = at;
        self.hand.quiet_since = Instant::now();
        (self.cam_to, self.sheet_to) = (None, None);
        if self.hand.sizing.take().is_some() { return; }
        if self.hand.busy() { return; }
        self.shut_quick();
        let m = self.hand.mods;
        let space = self.over_space(at);
        if !space && !self.over_sheet(at) { return; }
        let look = b == Button::Middle || self.hand.space || matches!(b, Button::Side(0)) && self.set.pen == PenButton::View;
        if look {
            self.hand.drag = match (space, m.shift, m.ctrl) { (_, _, true) => Drag::Zoom, (true, false, _) => Drag::Orbit, (true, true, _) => Drag::Shift, (false, true, _) => Drag::Turn, _ => Drag::Pan };
            return;
        }
        let rubber = b == Button::Rubber || matches!(b, Button::Side(0)) && self.set.pen == PenButton::Erase;
        if !rubber && (matches!(b, Button::Right | Button::Side(_)) || (m.alt && !matches!(self.tool, Tool::Select | Tool::Move | Tool::Shape | Tool::Cut)) || self.tool == Tool::Pick) {
            if matches!(b, Button::Right) && self.hand.curve.is_some() { self.end_curve(); return; }
            if matches!(b, Button::Right | Button::Side(1..)) || matches!(b, Button::Side(0)) && self.set.pen == PenButton::Colors { self.hand.drag = Drag::Ask(at); return; }
            self.hand.drag = Drag::Pick;
            self.pick(at);
            return;
        }
        if b == Button::Main && let Some(grip) = self.symmetry_grip(at) {
            let size=self.size();
            let offset=self.engine.mirror.center(size)-self.to_sheet(at);
            self.hand.drag=Drag::Symmetry{grip,before:self.engine.mirror.origin,offset};
            return;
        }
        match self.tool {
            _ if rubber => self.begin_stroke(at, p, t, Some(Tool::Eraser)),
            Tool::Brush | Tool::Eraser | Tool::Blend => self.begin_stroke(at, p, t, None),
            Tool::Pick => {}
            Tool::Gradient => if !self.barred_paint() { self.gradient_press(at) },
            Tool::Guide => if space { self.hand.drag = Drag::Orbit } else { self.press_scene(at) },
            Tool::Fill => if space && self.aim(at).is_none() { self.hand.drag = Drag::Orbit } else { self.settle_down(); self.fill_at(at, m.ctrl) },
            Tool::Select => {
                let how = if m.shift { How::Add } else if m.alt { How::Less } else { How::New };
                match self.set.sel { SelKind::Wand => if space && self.aim(at).is_none() { if how == How::New { self.select(None); } self.hand.drag = Drag::Orbit; } else { self.wand(at, how); }, SelKind::Rect => self.hand.drag = Drag::Rect(at, at, how), SelKind::Lasso => self.hand.drag = Drag::Lasso(vec![at], how) }
            }
            Tool::Cut => if space { self.hand.drag = Drag::Orbit } else { self.press_cut(at) },
            Tool::Move | Tool::Sticker => self.press_box(at, space),
            Tool::Shape => if space { self.hand.drag = Drag::Orbit; if self.set.shape != ShapeKind::Edit { self.say(tr("Draw shapes on the flat texture. You can turn them into stickers")); } } else { self.press_shape(at) },
        }
    }
    fn begin_stroke(&mut self, at: Vec2, p: f32, t: f64, tool: Option<Tool>) {
        let model = self.over_space(at);
        if model && self.aim(at).is_none() { self.hand.drag = Drag::Orbit; return; }
        if !self.engine.state.active_visible() { self.say(tr("This layer is hidden. Show it or pick another one")); return; }
        if self.engine.state.layer().is_some_and(|l| l.adjustment().is_some()) { self.say(tr("Choose a paint layer, or edit the adjustment's mask.")); return; }
        if self.barred_paint() { return; }
        self.settle_down();
        let back = tool.map(|n| std::mem::replace(&mut self.tool, n));
        let b = *self.brush();
        let erase = self.tool == Tool::Eraser;
        if self.tool == Tool::Brush { self.used(self.set.color); }
        let smear = (self.tool == Tool::Blend).then_some(self.set.smear_by);
        let before = self.engine.state.layers.len();
        self.engine.stroke_begin(b, self.ink(), self.mode(), smear);
        if self.engine.state.layers.len() > before { self.name_new_layer(); }
        let line = self.hand.end.take_if(|e| self.hand.mods.shift && e.0 == model && (!model || e.2 == self.cam));
        self.hand.drag = Drag::Stroke { model, erase, tool: back };
        let pr = self.pressure(p);
        if !model && line.is_none() { self.rail_begin(at); }
        if let Some((_, from, _)) = line {
            let (a, z) = (Touch { at: from, p: pr, t }, Touch { at: if model { at } else { self.to_sheet(at) }, p: pr, t });
            if model { let (mesh, cam, area) = (self.engine.state.mesh.clone().unwrap(), self.cam, self.space_area.unwrap()); self.engine.stroke_model_line(a, z, cam.looking(), &|p| aim(&mesh, &cam, area, p)); } else { self.engine.stroke_line(a, z); }
        }
        self.rail(Touch { at, p: pr, t });
    }
    fn name_new_layer(&mut self) { let n = self.engine.state.layers.len(); if let Some(l) = self.engine.state.layer_mut() { l.name = format!("{} {n}", tr("Layer")); } }

    /// The part of the box under a point.
    pub fn grip(&self, f: &Frame, at: Vec2) -> Option<Grip> {
        let reach = 11.0 * self.scale;
        let on = |q: Vec2| self.from_sheet(f.at(q)).distance(at);
        let corners = [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)];
        for q in corners { if on(q) < reach { return Some(Grip::Side(q)); } }
        // Edges only when there is room for them between the corners.
        for q in [vec2(0.0, -1.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0)] { let long = self.from_sheet(f.at(vec2(q.y, q.x).abs() * -1.0 + q)).distance(self.from_sheet(f.at(vec2(q.y, q.x).abs() + q))); if long > 46.0 * self.scale && on(q) < reach { return Some(Grip::Side(q)); } }
        let q = f.of(self.to_sheet(at));
        if q.abs().max_element() <= 1.0 { return Some(Grip::Inside); }
        corners.iter().any(|q| on(*q) < reach * 3.2).then_some(Grip::Turn)
    }
    fn press_box(&mut self, at: Vec2, space: bool) {
        if space { return self.press_sticker(at); }
        if let Some((pic, crisp)) = self.armed.take() {
            let c = self.to_sheet(at);
            let k = (self.size().min_element() * 0.14 / pic.w.max(pic.h) as f32).max(if crisp { 0.5 } else { 0.0 });
            let half = vec2(pic.w as f32, pic.h as f32) * k;
            self.add_sticker(pic, Place::Flat { x: c.x, y: c.y, w: half.x, h: half.y, angle: 0.0 }, crisp);
            self.hand.drag = Drag::StickerNew { at: c, k };
            return;
        }
        if self.tool == Tool::Move && self.box_now().is_none() {
            if !self.several() && let Some(v) = self.shapes_now() { let (p, s) = (self.to_sheet(at), 6.0 * self.scale / self.sheet.zoom); self.shape = v.iter().rposition(|x| x.hit(p, s)); } else { self.take_up(); }
        }
        let Some(f) = self.box_now() else { if self.tracing { self.go(Tool::Brush); } return };
        if let Some(g) = self.grip(&f, at) { self.hand.drag = Drag::Box { grip: g, from: f, at: self.to_sheet(at), again: false }; }
        else if self.tracing { self.go(Tool::Brush); }
        else if self.tool == Tool::Sticker { self.pick_sticker(at); }
        else if self.engine.lifted() { self.engine.drop_lift(true); self.frame = None; self.go(Tool::Brush); }
        else if self.shape.is_some() { let (p, s) = (self.to_sheet(at), 6.0 * self.scale / self.sheet.zoom); self.shape = self.shapes_now().and_then(|v| v.iter().rposition(|x| x.hit(p, s))); }
    }
    /// Another sticker that lies under the pen.
    fn pick_sticker(&mut self, at: Vec2) {
        let Some((x, y)) = (if self.over_space(at) { self.aim(at).map(|(t, p, _)| self.engine.state.mesh.as_ref().unwrap().uv_at(t, p) * self.size()) } else { self.on_sheet(at) }).map(|p| (p.x as i32, p.y as i32)) else { return };
        if x < 0 || y < 0 || x >= self.engine.state.w as i32 || y >= self.engine.state.h as i32 { return; }
        let t = crate::engine::pool::TILE as i32;
        let i = (y / t) as usize * self.engine.state.cols() as usize + (x / t) as usize;
        let hit = self.engine.state.layers.iter().rev().filter(|l| l.visible && !l.hold && matches!(l.kind, Kind::Sticker(_))).find(|l| !l.cels[i].is_empty() && self.engine.pool.pixels(&l.cels[i])[((y % t * t + x % t) * 4 + 3) as usize] > 20).map(|l| l.id);
        if let Some(id) = hit { self.engine.state.active = id; }
    }
    /// The four corners of a sticker on the model, on the screen.
    pub fn sticker_corners(&self) -> Option<[Vec2; 4]> {
        let s = self.sticker_now()?;
        let Place::Model { at, normal, up, w, h, .. } = s.place else { return None };
        let (at, n, up) = (Vec3::from(at), Vec3::from(normal), Vec3::from(up));
        if n.dot(self.cam.eye() - at) <= 0.0 { return None; }
        let y = (up - n * up.dot(n)).normalize_or(n.any_orthonormal_vector());
        let x = y.cross(n);
        Some([(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].map(|(a, b)| self.on_screen(at + x * a * w + y * b * h)))
    }
    fn press_sticker(&mut self, at: Vec2) {
        if self.armed.is_some() { if self.aim(at).is_some() { self.put_sticker(at); self.hand.drag = Drag::Sticker { again: true, off: Vec2::ZERO }; } else { self.hand.drag = Drag::Orbit; } return; }
        if let Some(c) = self.sticker_corners() && let Some(s) = self.sticker_now() && let Place::Model { at: place, up, w, h, .. } = s.place {
            if c.iter().any(|q| q.distance(at) < 12.0 * self.scale) { self.hand.drag = Drag::StickerSize { w, h, up: up.into(), from: at, again: false }; return; }
            // Inside the four corners?
            let side = |a: Vec2, b: Vec2| (b - a).perp_dot(at - a);
            let s: Vec<f32> = (0..4).map(|i| side(c[i], c[(i + 1) % 4])).collect();
            if s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0) { self.hand.drag = Drag::Sticker { again: false, off: self.on_screen(place.into()) - at }; return; }
        }
        let was = self.engine.state.active;
        if self.aim(at).is_some() { self.pick_sticker(at); }
        if self.engine.state.active != was && let Some(s) = self.sticker_now() && let Place::Model { at: place, .. } = s.place { self.hand.drag = Drag::Sticker { again: false, off: self.on_screen(place.into()) - at }; } else { self.hand.drag = Drag::Orbit; }
    }
    /// Puts the chosen sticker on the model.
    pub fn put_sticker(&mut self, at: Vec2) {
        let Some((t, p, px)) = self.aim(at) else { return };
        let Some((pic, crisp)) = self.armed.take() else { return };
        let m = self.engine.state.mesh.clone().unwrap();
        let n = m.normal_at(t, p);
        // As large as a thumb on the screen, and upright as seen.
        let area = self.space_area.unwrap();
        let k = area[3].min(area[2]) * 0.06 * px / pic.w.max(pic.h) as f32;
        let up = if n.y.abs() > 0.95 { self.cam.axes().1 } else { Vec3::Y };
        self.add_sticker(pic.clone(), Place::Model { at: p.into(), normal: n.into(), up: up.into(), w: pic.w as f32 * k, h: pic.h as f32 * k, flip: false }, crisp);
        if self.tool != Tool::Sticker { self.tool = Tool::Sticker; }
    }

    fn press_shape(&mut self, at: Vec2) {
        let p = self.to_sheet(at);
        let slack = 6.0 * self.scale / self.sheet.zoom;
        let double = self.hand.clicked.is_some_and(|(t, q)| t.elapsed().as_millis() < 380 && q.distance(at) < 6.0 * self.scale);
        self.hand.clicked = Some((Instant::now(), at));
        let snap = |p: Vec2, crisp: bool| if crisp { p.round() } else { p };
        let q = snap(p, self.crisp());
        match self.set.shape {
            ShapeKind::Edit => {
                let was_node = self.node.take();
                if self.nodes && let Some(s) = self.shape_now() && let Geo::Path { nodes, .. } = &s.geo {
                    let near = |a: Vec2| self.from_sheet(a).distance(at) < 10.0 * self.scale;
                    for (i, n) in nodes.iter().enumerate() { for (part, v) in [(1u8, n.a), (2, n.b)] { if v != [0.0; 2] && near(Vec2::from(n.p) + Vec2::from(v)) { self.hand.drag = Drag::Node { i, part, again: false, off: Vec2::from(n.p) + Vec2::from(v) - p }; return; } } }
                    if let Some(i) = nodes.iter().position(|n| near(n.p.into())) { let q = Vec2::from(nodes[i].p); self.node = Some(i); if double && was_node == Some(i) { let k = self.shape.unwrap(); self.shapes("Round point", false, |v| v[k].round_point(i)); return; } self.hand.drag = Drag::Node { i, part: 0, again: false, off: q - p }; return; }
                }
                if self.nodes && double && let Some(k) = self.shape && let Some(mut s) = self.shape_now().cloned() && let Some(i) = s.add_point(p, slack * 1.4) { self.shapes("Add point", false, |v| v[k] = s); self.node = Some(i); return; }
                if !self.nodes && let Some(f) = self.box_now() && let Some(g) = self.grip(&f, at) && g != Grip::Inside { self.hand.drag = Drag::Box { grip: g, from: f, at: p, again: false }; return; }
                // The one on top, in this layer or in another one with shapes.
                let hit = |l: &Layer| if let Kind::Vector(v) = &l.kind && l.visible { v.iter().rposition(|s| s.hit(p, slack)) } else { None };
                let here = self.engine.state.layer().and_then(|l| hit(l));
                let found = here.map(|i| (self.engine.state.active, i)).or_else(|| self.engine.state.layers.iter().rev().filter(|l| !l.hold).find_map(|l| Some((l.id, hit(l)?))));
                let was = self.shape;
                match found { Some((id, i)) => { self.engine.state.active = id; self.shape = Some(i); if was != self.shape { self.nodes = false; } if let Some(s) = self.shape_now() && let Some(c) = s.fill.or(s.line) { self.set.color = c; } } None => { self.shape = None; self.nodes = false; } }
                if double && self.shape.is_some() { self.edit_points(!self.nodes); return; }
                if let Some(f) = self.box_now() { self.hand.drag = Drag::Box { grip: Grip::Inside, from: f, at: p, again: false }; }
            }
            ShapeKind::Curve => {
                let c = self.hand.curve.get_or_insert_default();
                if c.len() > 1 && double { self.end_curve(); return; }
                let first = c.first().map(|n| Vec2::from(n.p));
                if c.len() > 1 && let Some(f) = first && self.from_sheet(f).distance(at) < 10.0 * self.scale { self.close_curve(true); return; }
                self.hand.curve.as_mut().unwrap().push(Node { p: q.into(), a: [0.0; 2], b: [0.0; 2] });
                self.hand.drag = Drag::Handle;
            }
            ShapeKind::Free => self.hand.drag = Drag::Free(vec![p]),
            _ => {
                // The corners of the shape just drawn still work; so does a double click on a shape.
                if let Some(f) = self.box_now() && let Some(g @ Grip::Side(_)) = self.grip(&f, at) { self.hand.drag = Drag::Box { grip: g, from: f, at: p, again: false }; return; }
                if double && self.shape.is_some() { self.edit_points(true); return; }
                self.hand.drag = Drag::New { at: q, to: q }; }
        }
    }
    pub fn end_curve(&mut self) { self.close_curve(false) }
    fn close_curve(&mut self, closed: bool) {
        let Some(nodes) = self.hand.curve.take() else { return };
        if nodes.len() < 2 { return; }
        let mut s = self.style(Geo::Path { nodes, closed }, !closed);
        s.fit();
        self.add_shape(s);
    }
    /// A new shape in the chosen colours. An open line always has a line.
    pub fn style(&self, geo: Geo, open: bool) -> Shape {
        let line = self.set.shape_line || open || !self.set.shape_fill;
        Shape::new(geo, (self.set.shape_fill && !open).then_some(self.set.color), line.then_some(if open || !self.set.shape_fill { self.set.color } else { self.set.other }), self.set.shape_width)
    }
    /// The shape between two points while it is being pulled out.
    pub fn pulled(&self, a: Vec2, b: Vec2) -> Shape {
        let m = self.hand.mods;
        if self.set.shape == ShapeKind::Line {
            let b = if m.shift { let d = b - a; let k = std::f32::consts::FRAC_PI_4; a + Vec2::from_angle((d.to_angle() / k).round() * k) * d.length() } else { b };
            let b = if self.on_rails() && !m.shift && b != a { self.scene().and_then(|s| s.way(a, (b - a).normalize())).map_or(b, |w| a + w * (b - a).dot(w)) } else { b };
            let mut s = self.style(Geo::Path { nodes: vec![Node { p: a.into(), a: [0.0; 2], b: [0.0; 2] }, Node { p: b.into(), a: [0.0; 2], b: [0.0; 2] }], closed: false }, true);
            s.fit();
            return s;
        }
        let even = m.shift || matches!(self.set.shape, ShapeKind::Poly | ShapeKind::Star);
        let mut d = b - a;
        if even { let l = d.abs().max_element(); d = vec2(l.copysign(d.x), l.copysign(d.y)); }
        let (c, half) = if m.alt { (a, d.abs()) } else { (a + d * 0.5, d.abs() * 0.5) };
        let geo = match self.set.shape { ShapeKind::Ellipse => Geo::Ellipse, ShapeKind::Poly => Geo::Poly { sides: self.set.shape_sides, inner: 1.0 }, ShapeKind::Star => Geo::Poly { sides: self.set.shape_sides, inner: 0.45 }, _ => Geo::Rect { round: self.set.shape_round } };
        let mut s = self.style(geo, false);
        (s.c, s.half) = (c.into(), half.into());
        s
    }

    fn pick(&mut self, at: Vec2) { if let Some(c) = self.color_under(at) { if self.set.color != c { self.set_color(c); } } }

    // ---- moving ----

    pub fn moved(&mut self, at: Vec2, p: f32, t: f64) {
        self.hand.at = Some(at);
        if let Some(c) = &mut self.class { let (k, p) = (self.scale, if self.hand.pen { p.clamp(0.0, 1.0).powf(self.set.press) } else { p }); c.moved(egui::pos2(at.x / k, at.y / k), p, t); return; }
        self.hand.pressure = p;
        let by = at - self.hand.last;
        self.hand.last = at;
        if let Some((from, x)) = self.hand.sizing { let b = self.brush_mut(); resize(b, from, (at.x - x) / 110.0); return; }
        let mut drag = std::mem::take(&mut self.hand.drag);
        match &mut drag {
            Drag::None => {}
            Drag::Stroke { .. } => { let p = self.pressure(p); self.rail(Touch { at, p, t }); }
            Drag::Gradient { start, offset } => self.gradient_moved(*start,*offset,at),
            Drag::Ask(from) => if from.distance(at) > 8.0 * self.scale { drag = Drag::Pick; self.pick(at); },
            Drag::Symmetry { grip, offset, .. } => self.shift_symmetry(*grip, at, *offset),
            Drag::Scene { part, from, at: start, again } => *again = self.drag_scene(*part, from, *start, at, *again),
            Drag::Pan => self.sheet.pan += by,
            Drag::Turn => if let Some(a) = self.sheet_area { let m = vec2(a[0] + a[2] * 0.5, a[1] + a[3] * 0.5); let d = (at - m).to_angle() - (at - by - m).to_angle(); self.sheet.turn_at(a, m, wrap(d)); },
            Drag::Orbit => { let k = 0.0075 / self.scale; self.cam.yaw -= by.x * k; self.cam.pitch = (self.cam.pitch + by.y * k).clamp(-1.553, 1.553); }
            Drag::Shift => if let Some(a) = self.space_area { let k = self.cam.pixel(a) * self.cam.dist; let (r, u) = self.cam.axes(); self.cam.target += -r * by.x * k + u * by.y * k; },
            Drag::Zoom => { let k = (1.0 - by.y * 0.006 / self.scale + by.x * 0.002 / self.scale).clamp(0.5, 2.0); if self.over_space(at) || self.sheet_area.is_none() { self.zoom_model(k); } else if let Some(a) = self.sheet_area { let m = vec2(a[0] + a[2] * 0.5, a[1] + a[3] * 0.5); self.sheet.zoom_at(a, m, k); } }
            Drag::Size { from, x } => { let (from, x) = (*from, *x); resize(self.brush_mut(), from, (at.x - x) / 110.0); }
            Drag::Pick => self.pick(at),
            Drag::Rect(_, b, _) => *b = at,
            Drag::Lasso(v, _) => if v.last().is_none_or(|l| l.distance(at) > 1.5) { v.push(at); },
            Drag::Joint { id, off, again } => { let to = (self.to_sheet(at) + *off).clamp(Vec2::ZERO, self.size()); self.move_joint(*id, to, *again); *again = true; }
            Drag::Box { grip, from, at: start, again } => { let to = self.to_sheet(at); let f = self.stretched(*grip, *from, *start, to); if Some(f) != self.box_now() { self.place(f, *again); *again = true; } }
            Drag::New { to, .. } => { let p = self.to_sheet(at); *to = if self.crisp() { p.round() } else { p }; }
            Drag::Free(v) => { let p = self.to_sheet(at); v.push(p); }
            Drag::Handle => { let p = self.to_sheet(at); let far = self.hand.curve.as_ref().and_then(|c| c.last()).is_some_and(|n| self.from_sheet(n.p.into()).distance(at) > 5.0 * self.scale); if let Some(n) = self.hand.curve.as_mut().and_then(|c| c.last_mut()) { let d = if far { p - Vec2::from(n.p) } else { Vec2::ZERO }; n.b = d.into(); n.a = (-d).into(); } }
            Drag::Node { i, part, again, off } => { let p = self.to_sheet(at) + *off; let (i, part, alt) = (*i, *part, self.hand.mods.alt); let shape = self.shape; self.shapes("Move point", *again, |v| if let Some(s) = shape.and_then(|k| v.get_mut(k)) { if let Geo::Path { nodes, .. } = &mut s.geo && let Some(n) = nodes.get_mut(i) { match part { 0 => n.p = p.into(), k => { let d = p - Vec2::from(n.p); let (one, two) = if k == 1 { (&mut n.a, &mut n.b) } else { (&mut n.b, &mut n.a) }; *one = d.into(); if !alt && *two != [0.0; 2] { *two = (-d.normalize_or_zero() * Vec2::from(*two).length()).into(); } } } } s.fit(); }); *again = true; }
            Drag::Sticker { again, off } => if let Some((t, p, _)) = self.aim(at + *off) { let n = self.engine.state.mesh.as_ref().unwrap().normal_at(t, p); self.sticker("Move sticker", *again, |s| if let Place::Model { at, normal, .. } = &mut s.place { *at = p.into(); *normal = n.into(); }); *again = true; },
            Drag::StickerSize { w, h, up, from, again } => if let Some(s) = self.sticker_now() && let Place::Model { at: c, normal, .. } = s.place {
                let mid = self.on_screen(c.into());
                let (a, b) = (*from - mid, at - mid);
                let k = (b.length() / a.length().max(1.0)).clamp(0.05, 40.0);
                let turn = if self.hand.mods.shift { 0.0 } else { let d = wrap(b.to_angle() - a.to_angle()); if d.abs() < 0.06 { 0.0 } else { d } };
                let v = glam::Quat::from_axis_angle(Vec3::from(normal), -turn) * *up;
                let (w, h) = (*w * k, *h * k);
                self.sticker("Resize sticker", *again, |s| if let Place::Model { w: a, h: b, up, .. } = &mut s.place { (*a, *b, *up) = (w, h, v.into()); });
                *again = true;
            },
            Drag::StickerNew { at: c, k } => { let d = self.to_sheet(at).distance(*c); if d * self.sheet.zoom > 8.0 * self.scale { let (c, start) = (*c, *k); self.sticker("Sticker", true, |s| { let big = s.picture.w.max(s.picture.h) as f32; let k = (d / big).max(1.0 / big); let _ = start; s.place = Place::Flat { x: c.x, y: c.y, w: s.picture.w as f32 * k, h: s.picture.h as f32 * k, angle: 0.0 }; }); } }
        }
        self.hand.drag = drag;
    }
    /// The box after one of its handles was pulled from one place to another.
    fn stretched(&self, grip: Grip, f: Frame, from: Vec2, to: Vec2) -> Frame {
        let m = self.hand.mods;
        let crisp = self.crisp();
        match grip {
            Grip::Inside => { let mut d = to - from; if m.shift { if d.x.abs() > d.y.abs() { d.y = 0.0 } else { d.x = 0.0 } } if crisp || (self.engine.lifted() && f.angle == 0.0) { d = d.round(); } Frame { c: f.c + d, ..f } }
            Grip::Turn => { let mut a = f.angle + wrap((to - f.c).to_angle() - (from - f.c).to_angle()); if m.shift { let k = std::f32::consts::PI / 12.0; a = (a / k).round() * k; } Frame { angle: a, ..f } }
            Grip::Side(q) => {
                // The other side stays where it is; with Alt the middle does.
                let fixed = if m.alt { f.c } else { f.at(-q) };
                let back = Vec2::from_angle(-f.angle);
                let span = if m.alt { 1.0 } else { 2.0 };
                let mut half = back.rotate(to - fixed) / (q * span + vec2((q.x == 0.0) as u8 as f32, (q.y == 0.0) as u8 as f32));
                if q.x == 0.0 { half.x = f.half.x; }
                if q.y == 0.0 { half.y = f.half.y; }
                // Corners keep the shape unless Shift is held.
                if q.x != 0.0 && q.y != 0.0 && !m.shift { let k = half / f.half; let k = if k.x.abs() > k.y.abs() { k.x } else { k.y }; half = f.half * k; }
                if crisp && f.angle == 0.0 { half = (half * 2.0).round() * 0.5; }
                let tiny = |v: f32| if v.abs() < 0.5 { 0.5f32.copysign(v) } else { v };
                let half = vec2(tiny(half.x), tiny(half.y));
                let c = if m.alt { f.c } else { fixed + Vec2::from_angle(f.angle).rotate(q * half) };
                Frame { c, half, angle: f.angle }
            }
        }
    }

    // ---- up ----

    pub fn release(&mut self, at: Vec2) {
        self.hand.quiet_since = Instant::now();
        if let Some(c) = &mut self.class { c.release(); return; }
        // What came in since the last frame belongs to the stroke as well: a quick tap may be nothing else.
        if matches!(self.hand.drag, Drag::Stroke { .. }) { self.rail_end(); self.flush(); }
        match std::mem::take(&mut self.hand.drag) {
            Drag::Gradient { start, offset } => self.gradient_released(start,offset,at),
            Drag::Ask(at) => self.quick = Some(crate::ui::quick::Quick::new(at)),
            Drag::Stroke { model, tool, .. } => {
                let end = if model { at } else { self.to_sheet(at) };
                if model { let (mesh, cam, area) = (self.engine.state.mesh.clone().unwrap(), self.cam, self.space_area.unwrap_or_default()); self.engine.stroke_model_end(cam.looking(), &|p| aim(&mesh, &cam, area, p)); } else { self.engine.stroke_end(); }
                self.hand.end = Some((model, end, self.cam));
                if let Some(t) = tool { self.tool = t; }
            }
            Drag::Rect(a, b, how) => if a.distance(b) < 3.0 * self.scale { if how == How::New { self.select(None); } } else { let v = [a, vec2(b.x, a.y), b, vec2(a.x, b.y)]; self.around(&v, how); },
            Drag::Lasso(v, _) if self.tool == Tool::Cut => { let wide = v.iter().map(|p| p.distance(v[0])).fold(0.0, f32::max); if v.len() < 4 || wide < 7.0 * self.scale { self.cutting = None; self.click_cut(at); } else { self.cut_around(&v); } }
            Drag::Lasso(v, how) => if v.len() < 4 { if how == How::New { self.select(None); } } else { self.around(&v, how); },
            Drag::New { at, to } => if at.distance(to) * self.sheet.zoom > 3.0 * self.scale { let s = self.pulled(at, to); self.add_shape(s); self.used(self.set.color); } else { let p = at; let slack = 6.0 * self.scale / self.sheet.zoom; self.shape = self.shapes_now().and_then(|v| v.iter().rposition(|s| s.hit(p, slack))); },
            Drag::Free(v) => if v.len() > 2 {
                let err = 2.2 * self.scale / self.sheet.zoom;
                let closed = v[0].distance(*v.last().unwrap()) * self.sheet.zoom < 14.0 * self.scale && v.len() > 12;
                let mut nodes = smooth(&v, err);
                if closed && nodes.len() > 2 { let l = nodes.pop().unwrap(); nodes[0].a = l.a; }
                let mut s = self.style(Geo::Path { nodes, closed }, !closed);
                s.fit();
                self.add_shape(s);
                self.used(self.set.color);
            },
            _ => {}
        }
        self.again = None;
    }
    /// Escape, or the window lost the pen: as if it had not been pressed.
    pub fn cancel(&mut self) -> bool {
        if self.cancel_gradient() { return true; }
        if let Some((from, _)) = self.hand.sizing.take() { self.brush_mut().size = from; return true; }
        self.hand.touches.clear();
        self.hand.rail = None;
        let had = self.hand.busy();
        match std::mem::take(&mut self.hand.drag) {
            Drag::Stroke { tool, .. } => { self.engine.stroke_cancel(); if let Some(t) = tool { self.tool = t; } }
            Drag::Symmetry { before, .. } => self.engine.mirror.origin=before,
            _ => {}
        }
        had
    }
    /// Gives the engine what the hand did since the last picture.
    pub fn flush(&mut self) {
        let Drag::Stroke { model, .. } = self.hand.drag.clone_kind() else { self.hand.touches.clear(); return };
        let t = std::mem::take(&mut self.hand.touches);
        if !t.is_empty() {
            if model { let (mesh, cam, area) = (self.engine.state.mesh.clone().unwrap(), self.cam, self.space_area.unwrap_or_default()); self.engine.stroke_model(&t, cam.looking(), &|p| aim(&mesh, &cam, area, p)); }
            else { let m = self.sheet_area.map(|a| self.sheet.matrix(a, self.size()).inverse()).unwrap_or_default(); let t: Vec<Touch> = t.into_iter().map(|t| Touch { at: m.transform_point2(t.at), ..t }).collect(); self.engine.stroke_flat(&t); }
        }
        self.engine.stroke_flush();
    }

    // ---- wheel ----

    pub fn zoom_model(&mut self, k: f32) { if let Some(m) = &self.engine.state.mesh { let (a, b) = m.bounds(); let r = (b - a).length(); self.cam.dist = (self.cam.dist / k).clamp(r * 0.03, r * 20.0); } }
    /// Notches of a wheel, or fingers on a touchpad (`fine`).
    pub fn wheel(&mut self, at: Vec2, by: Vec2, fine: bool) {
        (self.cam_to, self.sheet_to) = (None, None);
        let k = if fine { 1.0 + by.y * 0.004 } else { 1.13f32.powf(by.y) }.clamp(0.2, 5.0);
        let m = self.hand.mods;
        if self.over_space(at) {
            if fine && !m.ctrl { if m.shift { let a = self.space_area.unwrap(); let q = self.cam.pixel(a) * self.cam.dist; let (r, u) = self.cam.axes(); self.cam.target += -r * by.x * q + u * by.y * q; } else { let q = 0.005 / self.scale; self.cam.yaw -= by.x * q; self.cam.pitch = (self.cam.pitch + by.y * q).clamp(-1.553, 1.553); } }
            else {
                // Goes towards what is under the pointer.
                let to = self.aim(at).map(|a| a.1);
                let old = self.cam.dist;
                self.zoom_model(k);
                if let Some(p) = to { let r = 1.0 - self.cam.dist / old; let n = self.cam.dir(); let d = p - self.cam.target; self.cam.target += (d - n * d.dot(n)) * r; }
            }
        } else if let Some(a) = self.sheet_area && self.over_sheet(at) { if fine && !m.ctrl { self.sheet.pan += by; } else { self.sheet.zoom_at(a, at, k); } }
    }
    pub fn pinch(&mut self, at: Vec2, by: f32) { let k = (1.0 + by).clamp(0.5, 2.0); if self.over_space(at) { self.zoom_model(k); } else if let Some(a) = self.sheet_area { self.sheet.zoom_at(a, at, k); } }

    /// Starts changing the brush's width with the pointer, as in Blender.
    pub fn start_sizing(&mut self) { if self.paints() && let Some(at) = self.hand.at && !self.hand.busy() { self.hand.sizing = Some((self.brush().size, at.x)); } }
    pub fn step_size(&mut self, up: bool) { let b = self.brush_mut(); let s = b.size; b.size = if b.tip == Tip::Pixel || s < 6.0 { (s + if up { 1.0 } else { -1.0 }).round().max(1.0) } else { (s * if up { 1.12 } else { 1.0 / 1.12 }).round().min(1000.0) }; }
}
impl Drag { fn clone_kind(&self) -> Drag { match self { Drag::Stroke { model, erase, tool } => Drag::Stroke { model: *model, erase: *erase, tool: *tool }, _ => Drag::None } } }

fn resize(b: &mut Brush, from: f32, k: f32) { let v = (from.max(1.0) * 2f32.powf(k)).clamp(1.0, 1000.0); b.size = if b.tip == Tip::Pixel || v > 10.0 { v.round() } else { v }; }
fn wrap(a: f32) -> f32 { (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI }
fn aim(m: &Mesh, cam: &Camera, area: [f32; 4], at: Vec2) -> Option<(usize, Vec3, f32)> { let (o, d) = cam.ray(area, at); let (t, far) = m.ray(o, d)?; Some((t, o + d * far, cam.pixel(area) * far * d.dot(-cam.dir()).max(0.1))) }
