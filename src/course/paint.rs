//! Painting inside a lesson: the sheet, its tools and its palette.
use super::*;
use crate::course::tone::{self, BLEND, BRUSH, FILL, H, Pic, RUB, Rgb, Sheet, W};
use egui::{ColorImage, TextureHandle, TextureOptions};

pub struct Easel { pub sheet: Sheet, tex: Option<TextureHandle>, pub tool: u8, last: u8, pub col: usize, pub pal: Vec<Rgb>, pub wide: f32, picking: bool, pub can_pick: bool, wrong: tone::Wrong, places: Vec<std::rc::Rc<Vec<bool>>>, demo: Vec<(f32, f32, Stroke)>, shown: usize, long: f32, ghost: Option<Sheet>, ghost_tex: Option<TextureHandle>, free: bool, /// Any colour can be mixed; the set then holds what was used last.
    pub(super) mix: bool, pub own: Rgb, /// Shown without colour.
    grey: bool }
fn rgb(c: Rgb) -> Color32 { Color32::from_rgb(c[0], c[1], c[2]) }
/// Puts what changed of a sheet on the graphics card.
fn send(ctx: &egui::Context, s: &mut Sheet, t: &mut Option<TextureHandle>, name: &str, grey: bool) {
    let part = |b: [usize; 4]| { let mut v = Vec::with_capacity((b[2] - b[0]) * (b[3] - b[1])); for y in b[1]..b[3] { v.extend(s.px[y * W + b[0]..y * W + b[2]].iter().map(|p| { let c = if grey { let g = (tone::light([p[0], p[1], p[2]]) * 255.0) as u8; [g; 3] } else { [p[0], p[1], p[2]] }; Color32::from_rgba_unmultiplied(c[0], c[1], c[2], p[3]) })); } ColorImage::new([b[2] - b[0], b[3] - b[1]], v) };
    match (t.as_mut(), s.dirty) { (_, None) => {} (Some(t), Some(b)) => if b[2] > b[0] && b[3] > b[1] { t.set_partial([b[0], b[1]], part(b), TextureOptions::LINEAR); }, (None, _) => *t = Some(ctx.load_texture(name, part([0, 0, W, H]), TextureOptions::LINEAR)) }
    s.dirty = None;
}
pub fn load(ctx: &egui::Context, p: &Pic) -> TextureHandle { ctx.load_texture("page", ColorImage::new([p.at[2], p.at[3]], p.px.iter().map(|p| Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])).collect()), TextureOptions::LINEAR) }
pub fn quad(p: &egui::Painter, t: &TextureHandle, at: [f32; 4], to: &dyn Fn(Vec2) -> Pos2, a: f32) {
    let q = [vec2(at[0], at[1]), vec2(at[0] + at[2], at[1]), vec2(at[0] + at[2], at[1] + at[3]), vec2(at[0], at[1] + at[3])]; let mut m = egui::Mesh::with_texture(t.id());
    for (q, uv) in q.iter().zip([pos2(0., 0.), pos2(1., 0.), pos2(1., 1.), pos2(0., 1.)]) { m.vertices.push(egui::epaint::Vertex { pos: to(*q), uv, color: Color32::from_white_alpha((a.clamp(0.0, 1.0) * 255.0) as u8) }); } m.indices = vec![0, 1, 2, 0, 2, 3]; p.add(egui::Shape::mesh(m));
}
fn stroke_of(kind: u8, c: Rgb, way: &[Vec2], wide: f32) -> Stroke { Stroke { dots: way.iter().enumerate().map(|(i, p)| Dot { p: *p, k: 0.5, t: i as f32 * 0.01 }).collect(), mouse: true, wide, paint: Some((kind, c)), ..Default::default() } }

impl Easel {
    // Minimum height of the same bottom-up controls that easel_ui lays out.
    // A compact mixer uses the swatch popup; any ring expansion takes spare space only.
    pub(super) fn compact_coach_reserve(&self, w: f32) -> f32 {
        let many = 5.0 + self.free as u8 as f32 + self.can_pick as u8 as f32;
        let toolbar = ((w - 4.0 * (many - 1.0)) / many).clamp(0.0, 32.0);
        let cols = if self.mix || self.pal.len() > 10 { 8 } else { self.pal.len().max(1) };
        let rows = self.pal.len().div_ceil(cols);
        let swatch = ((w - 6.0 * (cols as f32 - 1.0)) / cols as f32).clamp(0.0, 36.0);
        let palette = if rows > 0 { rows as f32 * (swatch + 6.0) + 8.0 } else { 0.0 };
        let grey = self.free && (self.mix || self.pal.iter().any(|c| crate::course::color::parts(*c).1 > 0.03));
        32.0 + 8.0 + 4.0 + 8.0 + toolbar + 8.0 + palette
            + if grey { 40.0 } else { 0.0 } + if self.mix { 34.0 } else { 0.0 } + 8.0
    }
    fn new(pal: Vec<Rgb>, sheet: Sheet, free: bool) -> Self { Self { sheet, tex: None, tool: if free { 0 } else { BRUSH }, last: BRUSH, col: pal.len().saturating_sub(1), pal, wide: 44.0, picking: false, can_pick: false, wrong: Default::default(), places: vec![], demo: vec![], shown: 0, long: 0.0, ghost: None, ghost_tex: None, free, mix: false, own: [196, 112, 78], grey: false } }
}
impl Run {
    /// Gets out the paints when the page asks for them.
    pub(super) fn easel_for(&mut self) {
        self.easel = match (&self.page.task, self.steps[self.step].clone()) {
            (Some(t), _) => { let mut e = Easel::new(t.pal.clone(), Sheet::new(t.mask.clone()), false); e.can_pick = t.pick; if t.mix { e.mix = true; e.pal = vec![]; e.col = 0; e.can_pick = false; e.tool = FILL; e.last = FILL; } else if t.answer.is_none() && !t.pick { e.tool = FILL; e.col = 0; } Some(Box::new(e)) }
            (None, Step::Key { key: key @ ("fill" | "blend" | "pick"), .. }) => {
                let mut e = Easel::new(tone::greys(5), Sheet::new(None), true); e.can_pick = true; let ink = |v: Vec<Vec2>| Stroke { dots: even(&v, 90).into_iter().map(|p| Dot { p, k: 0.6, t: 0.0 }).collect(), wide: 6.0, ..Default::default() };
                match key {
                    "fill" => { for (x, r) in [(330.0, 130.0), (600.0, 100.0), (850.0, 130.0)] { self.strokes.push(ink(Ell::circle(vec2(x, 380.0), r).all())); } self.strokes.push(ink(vec![vec2(140.0, 380.0), vec2(1060.0, 380.0)])); e.col = 2; }
                    "blend" => { let row = |e: &mut Easel, c: usize, x: f32, z: f32| { for y in 0..7 { let y = 250.0 + y as f32 * 40.0; let s = stroke_of(BRUSH, e.pal[c], &even(&[vec2(x, y), vec2(z, y)], 40), 60.0); e.sheet.go(&s, 0); e.sheet.done(); } }; row(&mut e, 1, 280.0, 590.0); row(&mut e, 3, 610.0, 920.0); e.wide = 70.0; }
                    _ => { for (i, c) in [2usize, 0, 4, 1, 3].into_iter().enumerate() { let x = 260.0 + i as f32 * 170.0; let s = stroke_of(BRUSH, e.pal[c], &even(&[vec2(x, 340.0), vec2(x + 1.0, 420.0)], 20), 130.0); e.sheet.go(&s, 0); e.sheet.done(); } }
                }
                e.sheet.forget(); Some(Box::new(e))
            }
            (None, Step::Free { with, .. }) if with.on("tones") || with.on("set") || with.on("colours") => { let mut e = Easel::new(crate::course::tone::palette(&with), Sheet::new(None), true); e.can_pick = true; e.mix = with.on("colours"); if e.mix { e.pal = with.get("set").map(crate::course::tone::palette_of).unwrap_or_default(); e.col = 0; }
                // A form in lines, to paint on.
                if let Some(f) = with.get("form") { let mut r = Rng::new(self.seed); let m = drills::model(f, &mut r); let v = drills::fit(&m, Cam { yaw: 0.6, pitch: 0.4, ..Cam::default() }, vec2(600.0, 400.0), 270.0); for q in drills::parts(&m, &v).iter().filter(|q| q.need == Need::Must) { self.page.set.flats.push(crate::course::place::Flat { p: q.line.points(), tone: 0.0, edge: 0.9 }); } e.tool = BRUSH; } Some(Box::new(e)) }
            _ => None,
        };
        (self.arts, self.lates, self.lines) = (vec![], vec![], None);
    }
    /// Shows how it could be painted: dark first.
    pub(super) fn easel_demo(&mut self) {
        let (Some(t), Some(e)) = (&self.page.task, &mut self.easel) else { return };
        let mut v = tone::rows(t, 40.0, 5.0, &|w| w, &mut Rng::new(3)); let rank = |c: &Rgb| (tone::light(*c) * 1000.0) as i32; v.sort_by_key(|q| rank(&q.1));
        let mut at = 0.5; let mut o = vec![]; let mut last = None;
        for (i, (k, c, w)) in v.into_iter().enumerate() { if last != Some(c) { if last.is_some() { at += 0.6; } last = Some(c); } let l = long(&w); let d = (l / 2600.0).clamp(0.04, 0.24); let w = if i % 2 == 1 { w.into_iter().rev().collect() } else { w }; o.push((at, d, stroke_of(k, c, &even(&w, 12), 46.0))); at += d + 0.012; }
        e.places = tone::places(t); if t.soft { at += 0.5; for mut e in tone::borders(t) { let e = &mut e; for _ in 0..2 { o.push((at, 0.9, stroke_of(BLEND, [0; 3], e, 62.0))); at += 1.0; e.reverse(); } } }
        e.demo = o; e.long = at + 1.2; e.ghost = Some(Sheet::new(t.mask.clone())); e.shown = 0;
    }
    pub(super) fn easel_long(&self) -> f32 { self.easel.as_ref().map_or(0.0, |e| e.long) }
    /// `true`: the press was meant for the paints.
    pub(super) fn easel_press(&mut self, q: Vec2, rub: bool, k: f32, mouse: bool) -> bool {
        let Some(e) = &mut self.easel else { return false };
        if e.picking {
            e.picking = false; e.tool = if e.last == FILL { FILL } else { BRUSH }; let i = (q.y.clamp(0.0, 799.0) as usize) * W + q.x.clamp(0.0, 1199.0) as usize; let mut c = (e.sheet.px[i][3] > 60).then(|| [e.sheet.px[i][0], e.sheet.px[i][1], e.sheet.px[i][2]]);
            for p in &self.page.pics { let [x, y, w, h] = p.at; let (a, b) = (q.x as usize, q.y as usize); if q.x >= 0.0 && q.y >= 0.0 && a >= x && b >= y && a < x + w && b < y + h { let z = p.px[(b - y) * w + a - x]; if z[3] > 60 { c = Some([z[0], z[1], z[2]]); } } }
            if let Some(c) = c && e.mix { e.own = c; } else if let Some(c) = c { let far = |p: &Rgb| (0..3).map(|j| (p[j] as i32 - c[j] as i32).pow(2)).sum::<i32>(); e.col = (0..e.pal.len()).min_by_key(|i| far(&e.pal[*i])).unwrap_or(0); } return true;
        }
        if e.tool == 0 && !rub { return false; }
        if rub && e.free && e.last == 0 { return false; }
        let kind = if rub { RUB } else { e.tool }; let c = if e.mix { if kind != RUB && kind != BLEND && !e.pal.contains(&e.own) { e.pal.insert(0, e.own); e.pal.truncate(if e.free { 16 } else { 8 }); } e.own } else { e.pal[e.col] };
        let s = Stroke { dots: vec![Dot { p: q, k: if mouse { 0.5 } else { k }, t: 0.0 }], mouse, wide: e.wide * if kind == BLEND { 1.3 } else { 1.0 }, paint: Some((kind, c)), ..Default::default() };
        e.sheet.go(&s, 0);
        if kind == FILL { match &self.page.task { Some(t) => { let w = t.walls.clone(); e.sheet.pour(&s, &|i| w[i]); } None => { let given: Vec<Stroke> = self.page.set.flats.iter().map(|f| Stroke { dots: f.p.iter().map(|p| Dot { p: *p, k: 0.6, t: 0.0 }).collect(), wide: 5.0, ..Default::default() }).collect(); let w = tone::lines(self.strokes.iter().filter(|s| s.paint.is_none()).chain(&given)); e.sheet.pour(&s, &|i| w[i]); } } e.sheet.done(); self.strokes.push(s); self.hold = Hold::None; self.act(Act::Fill); return true; }
        self.now = Some(s); self.hold = Hold::Ink; true
    }
    pub(super) fn easel_moved(&mut self, from: usize) { if let (Some(e), Some(s)) = (&mut self.easel, &self.now) && s.paint.is_some() { e.sheet.go(s, from); } }
    pub(super) fn easel_done(&mut self, s: &Stroke) { if let Some(e) = &mut self.easel && s.paint.is_some() { e.sheet.done(); } }
    pub(super) fn easel_undo(&mut self, s: &Stroke) { if let Some(e) = &mut self.easel && s.paint.is_some() { e.sheet.undo(); } }
    pub(super) fn easel_clear(&mut self) { let m = self.page.task.as_ref().and_then(|t| t.mask.clone()); if let Some(e) = &mut self.easel { e.sheet = Sheet::new(m); e.wrong = Default::default(); } }
    pub(super) fn easel_key(&mut self, a: Act) -> bool {
        let Some(e) = &mut self.easel else { return false };
        match a {
            Act::Fill => { e.tool = FILL; e.last = FILL; } Act::Blend => { e.tool = BLEND; e.last = BLEND; } Act::Brush => { e.tool = BRUSH; e.last = BRUSH; } Act::Pick if e.can_pick => e.picking = true,
            Act::Bigger if e.tool != 0 || e.last != 0 && self.rub => { e.wide = (e.wide * 1.25).min(240.0); return true; } Act::Smaller if e.tool != 0 || e.last != 0 && self.rub => { e.wide = (e.wide / 1.25).max(6.0); return true; } _ => return false,
        }
        self.rub = false; true
    }
    pub(super) fn easel_judge(&mut self, band: f32) -> Option<Verdict> { let (t, e) = (self.page.task.as_ref()?, self.easel.as_mut()?); let (v, w) = tone::judge(t, &e.sheet, band); e.wrong = w; Some(v) }
    /// The picture kept with the drawing.
    pub(super) fn easel_small(&self) -> Option<(u32, u32, Vec<u8>)> { let e = self.easel.as_ref()?; if e.sheet.is_empty() { return None; } let p = [244u8, 241, 234]; let mut o = Vec::with_capacity(300 * 200 * 3); for y in 0..200 { for x in 0..300 { let mut s = [0u32; 3]; for d in 0..4 { let c = e.sheet.at((y * 4 + d) * W + x * 4 + d, p); for j in 0..3 { s[j] += c[j] as u32; } } o.extend(s.map(|v| (v / 4) as u8)); } } Some((300, 200, o)) }
    pub(super) fn sheet(&self) -> Option<&Sheet> { self.easel.as_ref().map(|e| &e.sheet) }

    /// What lies under the lines: pictures of the page and the paint.
    pub(super) fn under(&mut self, p: &egui::Painter, to: &dyn Fn(Vec2) -> Pos2, k: f32) {
        let ctx = p.ctx().clone();
        if self.arts.len() != self.page.pics.len() { self.arts = self.page.pics.iter().map(|p| load(&ctx, p)).collect(); }
        for (a, t) in self.page.pics.iter().zip(&self.arts) { quad(p, t, a.at.map(|v| v as f32), to, 1.0); }
        let done = self.phase == Phase::Done;
        if done { let late: Vec<std::rc::Rc<Pic>> = self.page.late.iter().cloned().chain(self.page.task.as_ref().and_then(|t| t.answer.clone())).collect(); if self.lates.len() != late.len() { self.lates = late.iter().map(|p| load(&ctx, p)).collect(); } let u = motion::soft((self.clock - 0.2) / 0.8); for (a, t) in late.iter().zip(&self.lates) { quad(p, t, a.at.map(|v| v as f32), to, u); } }
        let (clock, show) = (self.clock, self.phase == Phase::Show);
        let mut hand = None;
        if let Some(e) = &mut self.easel {
            if show && !e.demo.is_empty() && let Some(g) = &mut e.ghost {
                // Backwards means from the start.
                if e.shown > 0 && e.demo.get(e.shown - 1).is_some_and(|d| d.0 > clock + 0.2) { *g = Sheet::new(self.page.task.as_ref().and_then(|t| t.mask.clone())); g.dirty = Some([0, 0, W, H]); e.shown = 0; }
                while let Some((at, d, s)) = e.demo.get(e.shown) { if at + d > clock { break; } let (kind, c) = s.paint.unwrap(); g.mask = if kind == BLEND { self.page.task.as_ref().and_then(|t| t.mask.clone()) } else { e.pal.iter().position(|p| *p == c).map(|i| e.places[i].clone()) }; g.go(s, 0); g.done(); g.forget(); e.shown += 1; }
                if let Some((at, d, s)) = e.demo.get(e.shown).or(e.demo.last()) { let u = ((clock - at) / d).clamp(0.0, 1.0); let w = s.way(); hand = Some((w[((w.len() - 1) as f32 * u) as usize], if clock < *at || clock > e.long - 1.0 { 1.0 } else { 0.0 })); }
                send(&ctx, g, &mut e.ghost_tex, "ghost", false); if let Some(t) = &e.ghost_tex { quad(p, t, [0.0, 0.0, W as f32, H as f32], to, 1.0); }
            }
            if !show { send(&ctx, &mut e.sheet, &mut e.tex, "sheet", e.grey); if let Some(t) = &e.tex { quad(p, t, [0.0, 0.0, W as f32, H as f32], to, 1.0); } }
            if done { let a = motion::soft((clock - 0.4) / 0.6); for (q, c) in &e.wrong.1 { let r = Rect::from_center_size(to(*q), ev(46.0, 46.0) * k * (0.6 + 0.4 * a)); p.rect(r, 7.0 * k, see(rgb(*c), a), egui::Stroke::new(3.0 * k, see(BLUE, a)), egui::StrokeKind::Outside); } }
            if done && !e.wrong.0.is_empty() { let a = motion::soft((clock - 0.4) / 0.6) * 0.5; let mut m = egui::Mesh::default(); let c = see(RED, a); for q in &e.wrong.0 { let i = m.vertices.len() as u32; for z in [vec2(0., 0.), vec2(8., 0.), vec2(8., 8.), vec2(0., 8.)] { m.colored_vertex(to(*q + z), c); } m.add_triangle(i, i + 1, i + 2); m.add_triangle(i, i + 2, i + 3); } p.add(egui::Shape::mesh(m)); }
        }
        if let Some(o) = &self.page.over { if self.lines.is_none() { self.lines = Some(load(&ctx, o)); } quad(p, self.lines.as_ref().unwrap(), o.at.map(|v| v as f32), to, 1.0); }
        if show && self.easel_long() > 0.0 && clock > self.easel_long() { self.playing = false; }
        self.held = hand;
        if let Some((c, col)) = self.page.lamp { let c_ = rgb(col); p.circle_filled(to(c), 30.0 * k, c_); for i in 0..10 { let d = Vec2::from_angle(i as f32 * 0.628); line(p, &[c + d * 40.0, c + d * 56.0], to, 5.0 * k, c_, 1.0); } }
        for (c, d, front, back) in self.page.sun.iter().chain(&self.page.suns) { sun(p, to, k, *c, *d, *front, *back, self.page.suns.is_empty()); }
    }
    /// The size of the brush around the pointer.
    pub(super) fn ring(&self, p: &egui::Painter, to: &dyn Fn(Vec2) -> Pos2, k: f32) {
        if let Some((q, up)) = self.held { pen(p, to(q), up, 1.0); }
        let Some(e) = &self.easel else { return }; if self.phase != Phase::Draw || !(e.tool == BRUSH || e.tool == BLEND || self.rub) || e.picking || self.rub && e.free && e.last == 0 { return; }
        if let Some(q) = self.pointer { let r = e.wide * 0.5 * k * if e.tool == BLEND && !self.rub { 1.3 } else { 1.0 }; p.circle_stroke(to(q), r + 1.0, egui::Stroke::new(1.0, Color32::from_white_alpha(170))); p.circle_stroke(to(q), r, egui::Stroke::new(1.0, Color32::from_black_alpha(170))); }
    }
    /// Colours and tools, from the bottom up.
    pub(super) fn easel_ui(&mut self, d: &mut Ui, w: f32, under: f32, s: &mut Store) {
        let mut act = None;
        let Some(e) = &mut self.easel else { return }; let rub = self.rub;
        d.add_space(4.0); let many = 5.0 + e.free as u8 as f32 + e.can_pick as u8 as f32; let z = ((w - 4.0 * (many - 1.0)) / many).min(32.0);
        d.allocate_ui_with_layout(ev(w, z), egui::Layout::left_to_right(egui::Align::Center), |d| { d.spacing_mut().item_spacing.x = 4.0;
            if d.add_enabled_ui(!self.strokes.is_empty(), |d| tool(d, icons::UNDO, false, z, &format!("{}\nCtrl+Z", say2("Undo", "Hoàn tác")))).inner.clicked() { act = Some(Act::Undo); }
            if e.free && tool(d, icons::PEN, e.tool == 0 && !rub, z, say2("Pen for lines", "Bút đi nét")).clicked() { e.tool = 0; e.last = 0; self.rub = false; }
            for (i, t, x, key, a) in [(icons::BRUSH, BRUSH, say2("Brush", "Cọ"), "B", Act::Brush), (icons::BLEND, BLEND, say2("Blend", "Hòa màu"), "S", Act::Blend), (icons::BUCKET, FILL, say2("Fill", "Đổ màu"), "G", Act::Fill)] { if tool(d, i, e.tool == t && !rub && !e.picking, z, &format!("{x}\n{key}")).clicked() { act = Some(a); } }
            if tool(d, icons::ERASER, rub, z, &format!("{}\nE", say2("Eraser", "Tẩy"))).clicked() { act = Some(Act::Eraser); }
            if e.can_pick && tool(d, icons::PICK, e.picking, z, &format!("{}\nI", say2("Take a colour from the page", "Lấy màu trên trang"))).clicked() { act = Some(Act::Pick); }
        });
        if e.free && (e.mix || e.pal.iter().any(|c| crate::course::color::parts(*c).1 > 0.03)) { let mut g = e.grey; if button_w(d, Some(icons::GRAY), if g { say2("Back to colour", "Xem lại màu") } else { say2("Look at it without colour", "Xem thử không màu") }, false, Some(w)).clicked() { g = !g; } if g != e.grey { e.grey = g; e.sheet.dirty = Some([0, 0, W, H]); } }
        let cols = if e.mix || e.pal.len() > 10 { 8 } else { e.pal.len().max(1) }; let n = e.pal.len().div_ceil(cols); let g = 6.0; let z = ((w - g * (cols as f32 - 1.0)) / cols as f32).min(44.0); let h = z.min(36.0);
        if n > 0 {
        let (r, _) = d.allocate_exact_size(ev(w, n as f32 * (h + g)), egui::Sense::hover());
        for i in 0..e.pal.len() { let q = Rect::from_min_size(r.min + ev((i % cols) as f32 * (z + g), (i / cols) as f32 * (h + g)), ev(z, h)); let a = d.interact(q, d.scope_id().with(("pal", i)), egui::Sense::click()); let on = if e.mix { e.pal[i] == e.own } else { i == e.col && e.tool != 0 }; let lift = motion::ease(d.ctx(), a.id, on || a.hovered(), 0.12); let t = theme(); if on { d.painter().rect_stroke(q.expand(1.5), 9.5, egui::Stroke::new(2.0, t.text), egui::StrokeKind::Middle); } d.painter().rect_filled(q.shrink(2.5 - lift), 7.0, rgb(e.pal[i])); a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {}", say2("Colour", "Màu"), i + 1))); if a.clicked() { if e.mix { e.own = e.pal[i]; } e.col = i; self.rub = false; if matches!(e.tool, 0 | BLEND) { e.tool = BRUSH; e.last = BRUSH; } } }
        }
        if e.mix {
            let c = e.own;
            let mut n = c;
            // The bottom-up cursor has already reserved the buttons and actual swatch rows.
            // Never enlarge the ring beyond the remaining gap to the instructions.
            let room = d.available_rect_before_wrap().bottom() - under - 10.0;
            let z = room.min(w).min(216.0);
            if z >= 96.0 {
                let mut rgb = c.map(|v| v as f32 / 255.0);
                d.allocate_ui_with_layout(ev(w, z), egui::Layout::top_down(egui::Align::Center), |d| crate::ui::quick::ring(d, egui::Id::unique("course-ring"), z, &mut rgb));
                n = rgb.map(|v| (v * 255.0 + 0.5) as u8);
            } else {
                // In a cramped panel a compact swatch opens a full colour picker on demand.
                d.allocate_ui_with_layout(ev(w, 26.0), egui::Layout::left_to_right(egui::Align::Center), |d| {
                    d.color_edit_button_srgb(&mut n).on_hover_text(say2("Choose colour", "Chọn màu"));
                    d.label(say2("Choose colour", "Chọn màu"));
                });
            }
            if n != c { e.own = n; if matches!(e.tool, 0 | BLEND) { e.tool = BRUSH; e.last = BRUSH; } self.rub = false; }
        }
        if let Some(a) = act { self.key(a, s); }
    }
}
/// Where the light comes from: a small sun on the side it stands, and an arrow the way it goes.
#[allow(clippy::too_many_arguments)]
fn sun(p: &egui::Painter, to: &dyn Fn(Vec2) -> Pos2, k: f32, c: Vec2, d: Vec2, front: bool, back: bool, large: bool) {
    let gold = Color32::from_rgb(222, 154, 38); let far = if large { 100.0 } else { 0.0 }; let at = c + d * far; let r = if large { 13.0 } else { 11.0 };
    p.circle_filled(to(at), r * k, gold); for i in 0..8 { let a = Vec2::from_angle(i as f32 * 0.785); line(p, &[at + a * (r + 5.0), at + a * (r + 10.0)], to, 2.6 * k, gold, 1.0); }
    let (a, b) = if large { (at - d * 26.0, at - d * 48.0) } else { (at - d * 26.0, at - d * 60.0) }; line(p, &[a, b], to, 3.0 * k, gold, 1.0); let z = (b - a).normalize_or_zero(); for s in [-1.0f32, 1.0] { line(p, &[b, b - z * 9.0 + z.perp() * 7.0 * s], to, 3.0 * k, gold, 1.0); }
    if !large { p.text(to(at + vec2(0.0, 74.0)), Align2::CENTER_CENTER, if front { say2("from the front", "từ phía trước") } else if back { say2("from behind", "từ phía sau") } else { say2("from the side", "từ bên cạnh") }, font((13.0 * k).clamp(9.0, 14.0)), see(INK, 0.7)); }
}
