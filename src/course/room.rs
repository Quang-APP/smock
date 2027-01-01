//! A lesson as it runs: words on the left, the page on the right.
use super::{Act, Wish, art, drills::{self, PAGE, Page}, geo::*, ink::*, judge::*, plan::*, say2, scenes, solid::*, store::{Store, Work}};
use crate::ui::{icons, motion, theme::*, widgets::*};
use egui::{Align2, Color32, Pos2, Rect, Ui, pos2, vec2 as ev};
use glam::{Vec2, vec2};
#[path = "paint.rs"]
mod paint;
pub use paint::{Easel, load, quad};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase { Show, Draw, Guess, Done }
pub enum Over { Home, Lesson(usize) }
#[derive(Clone, Copy, PartialEq)]
enum Hold { None, Ink, Pan, Turn, Model, Rub }
/// One stroke of the demonstration.
struct Move { way: Vec<Vec2>, soft: bool, say: &'static str, begin: f32, hover: f32, draw: f32 }
/// How the page lies on the screen.
#[derive(Clone, Copy, PartialEq)]
struct Lie { at: Vec2, zoom: f32, turn: f32 }
const FLAT: Lie = Lie { at: Vec2::ZERO, zoom: 1.0, turn: 0.0 };

enum InkEdit { Added(usize), Erased(Vec<(usize,Stroke)>) }
pub struct Run {
    pub id: usize, steps: Vec<Step>, pub step: usize, pub phase: Phase, pub page: Page, seed: u64, round: usize, rounds: usize,
    pub strokes: Vec<Stroke>, ink_edits:Vec<InkEdit>, owner: Vec<Option<usize>>, pub looks: Vec<Option<Look>>, pub verdict: Option<Verdict>, before: Option<f32>, redo: bool, extra: bool,
    moves: Vec<Move>, clock: f32, last: f64, playing: bool, slow: bool,
    guess: Option<usize>, tapped: usize,
    pub rect: Rect, lie: Lie, lie_to: Option<Lie>, hold: Hold, from: Pos2, now: Option<Stroke>, begun: f64, pub space: bool, pub shift: bool,
    passes: (u8, Option<Vec2>), rub: bool, mirror: bool, grid: bool, did: Vec<Act>, turn: Vec2,
    tex: Option<egui::TextureHandle>, drawn: Option<(Cam, u64)>, pub over: Option<Over>, went: usize, finished: bool, since: f64, tick: f64, asked: Vec<Option<bool>>, reference: Option<egui::TextureHandle>, reference_tried: bool, reference_visible: bool, pub practice: Option<String>, light: Light,
    /// Paints, when the page has something to paint.
    pub easel: Option<Box<Easel>>, arts: Vec<egui::TextureHandle>, lates: Vec<egui::TextureHandle>, held: Option<(Vec2, f32)>, pointer: Option<Vec2>,
    /// Pictures of a scene, one after the other.
    films: Vec<(u64, egui::TextureHandle)>, lines: Option<egui::TextureHandle>, cap: f32, /// When the first pose of a series began.
    sat: f64,
}

pub fn skill(kind: &str, w: &Bag) -> String { skill_of(kind, w) }
pub fn practice_skills()->&'static Vec<(String,Vec<(usize,usize)>)>{static SKILLS:std::sync::OnceLock<Vec<(String,Vec<(usize,usize)>)>>=std::sync::OnceLock::new();SKILLS.get_or_init(||{let mut v:Vec<(String,Vec<(usize,usize)>)>=vec![];for (l,lesson) in plan().lessons.iter().enumerate(){for(j,step)in lesson.steps.iter().enumerate(){if let Step::Drill{kind,with,..}=step{let k=skill_of(kind,with);if let Some((_,a))=v.iter_mut().find(|(s,_)|*s==k){a.push((l,j));}else{v.push((k,vec![(l,j)]));}}}}v})}
fn skill_of(kind: &str, w: &Bag) -> String { match kind { "choose" => format!("choose-{}", w.text("q", "warm")), "place" => format!("place-{}", w.text("shape", "front").split(',').next().unwrap()), "form" => format!("form-{}", w.text("shape", "box").split(',').next().unwrap()), "round" => if w.text("shape", "circle") == "circle" { "circle".into() } else { "oval".into() }, "loose" => "line".into(), k => k.into() } }
/// A drill that trains a skill, for warming up and for coming back to it.
pub fn drill_for(skill: &str) -> Option<Step> { plan().lessons.iter().flat_map(|l| &l.steps).filter(|s| matches!(s, Step::Drill { kind, with, .. } if skill_of(kind, with) == skill)).max_by_key(|s| if let Step::Drill { with, .. } = s { drills::help(with) as u32 * 2 + with.on("back") as u32 } else { 0 }).cloned() }
pub fn name_of(skill: &str) -> &'static str {
    match skill { "choose-clear" => say2("Shadows that speak", "Cái bóng biết nói"), "choose-stairs" => say2("Clean pixel lines", "Nét pixel sạch"), "choose-style" => say2("One style", "Cùng một phong cách"), "choose-net" => say2("The flat sheet of a model", "Tờ trải phẳng của model"), "wear" => say2("Edges that catch light", "Mép bắt sáng"), "seam" => say2("Patterns without seams", "Hoa văn không lộ mép"), "between" => say2("Drawings in between", "Hình ở giữa"), "across" => say2("From front to side", "Từ trước sang bên"), "heads" => say2("Heights of a body", "Các mốc trên cơ thể"), "action" => say2("The line through a pose", "Đường xuyên qua dáng"), "bones" => say2("A pose in a few lines", "Bắt dáng bằng vài nét"), "tilt" => say2("Shoulders and hips", "Vai và hông"), "plumb" => say2("Where the weight falls", "Sức nặng rơi vào đâu"), "choose-stands" => say2("Who stands firmly", "Ai đứng vững"), "features" => say2("Heights of a face", "Các mốc trên khuôn mặt"), "face" => say2("Feelings", "Cảm xúc"), "copy" => say2("Copying a drawing", "Chép một hình vẽ"), "shade" => say2("Light on forms", "Ánh sáng trên khối"), "match" => say2("Seeing tones", "Nhìn ra độ sáng tối"), "scale"=>say2("Steps from light to dark", "Các bậc sáng tối"), "mix" => say2("Mixing a colour", "Pha đúng màu"), "equal" => say2("Colour and lightness", "Màu và độ sáng"), "ramp" => say2("Steps of a colour", "Các bậc của một màu"), "lit" => say2("Things in coloured light", "Đồ vật dưới ánh sáng màu"), "hours" => say2("Colours of the hours", "Màu theo giờ trong ngày"), "choose-warm" => say2("Warm and cold", "Ấm và lạnh"), "choose-dark" => say2("Which colour is darker", "Màu nào tối hơn"), "choose-strong" => say2("Strong and quiet colours", "Màu rực và màu lặng"), "mood" => say2("Light, middle, dark in a scene", "Sáng, vừa, tối trong một cảnh"), "sun" => say2("Where the light comes from", "Ánh sáng tới từ đâu"), "spot" => say2("Highlights", "Đốm sáng"), "term" => say2("Where the shadow begins", "Bóng bắt đầu từ đâu"), "place-shadow" => say2("Cast shadows", "Bóng đổ"), "toward" => say2("Towards the vanishing point", "Kéo về điểm tụ"), "level" => say2("Finding the eye level", "Tìm tầm mắt"), "meet" => say2("Finding the vanishing point", "Tìm điểm tụ"), "wheel" => say2("Circles in space", "Hình tròn trong không gian"), "people" => say2("People at the right size", "Người đúng cỡ xa gần"),
        "place-room"=>say2("Rooms and things in them","Căn phòng và đồ đạc"), "place-front"=>say2("Boxes that face you","Hộp quay thẳng về bạn"), "place-stand"=>say2("Things standing on the ground","Đồ vật đứng trên mặt đất"), "place-corner"=>say2("Boxes seen from a corner","Hộp nhìn từ góc"), "place-roof"=>say2("Roofs in perspective","Mái nhà trong phối cảnh"), "place-wall"=>say2("Walls in perspective","Tường trong phối cảnh"), "place-middle"=>say2("The true middle","Điểm giữa thật"), "place-posts"=>say2("Posts into the distance","Hàng cột đi xa dần"), "place-tiles"=>say2("Floor tiles into the distance","Gạch sàn đi xa dần"), "place-street" => say2("A street", "Con phố"), "place-tower" => say2("Looking up and down", "Nhìn lên, nhìn xuống"),
        "form-stairs" | "form-ramp" | "form-sofa" => say2("Stairs and cut forms", "Cầu thang và khối cắt"), "form-car" | "form-cart" => say2("Vehicles", "Xe cộ"), "tap" => say2("Hitting a point", "Chấm trúng điểm"), "trail" => say2("Following a path", "Đi theo đường"), "line" => say2("Straight lines", "Nét thẳng"), "hatch" => say2("Even hatching", "Nét song song"), "curve" => say2("Curves", "Nét cong"), "circle" => say2("Circles", "Hình tròn"), "oval" => say2("Ellipses", "Elip"), "weight" => say2("Light and heavy", "Nét đậm nhạt"), "angle" => say2("Seeing angles", "Nhìn góc"), "flat" => say2("Copying shapes", "Chép hình phẳng"), "close" => say2("Closed shapes", "Khép hình"), "belts" => say2("Lines around a form", "Đường vòng quanh khối"),
        s if s.contains("ball") || s.contains("slime") => say2("Balls", "Khối cầu"), s if s.contains("drum") || s.contains("coin") || s.contains("pipe") => say2("Cylinders", "Hình trụ"), s if s.contains("cone") || s.contains("bucket") || s.contains("cup") => say2("Cones and buckets", "Nón và khối vát"), s if s.contains("box") || s.contains("cube") || s.contains("long") || s.contains("tall") || s.contains("slab") => say2("Boxes", "Hình hộp"), _ => say2("Joined forms", "Khối ghép") }
}

fn a_points(a: Vec2, v: Vec2, l: f32) -> Vec<Vec2> { vec![a, a + (v - a).normalize() * l] }
/// Draws faces and lines that are given, the far ones first.
pub fn flats(p: &egui::Painter, f: &[super::place::Flat], to: &dyn Fn(Vec2) -> Pos2, k: f32) {
    for f in f {
        if f.p.len() > 2 && f.tone > 0.0 { p.add(egui::Shape::convex_polygon(f.p.iter().map(|q| to(*q)).collect(), PAPER.lerp_to_gamma(Color32::from_rgb(112, 106, 102), f.tone), egui::Stroke::NONE)); }
        if f.edge > 0.0 { let mut v = f.p.clone(); if v.len() > 2 && f.tone > 0.0 && v[0].distance(v[v.len() - 1]) > 0.01 { v.push(v[0]); } let c = PAPER.lerp_to_gamma(INK, 0.74 * f.edge); if v.len() > 8 { line(p, &v, to, 2.8 * k, c, 1.0); } else { for w in v.windows(2) { line(p, w, to, 2.8 * k, c, 1.0); } } }
    }
}

impl Run {
    pub fn lesson(i: usize, s: &Store) -> Self {
        let l = &plan().lessons[i];
        let mut steps = l.steps.clone();
        // What was learnt before comes back at the start: a shortcut to press, a skill to repeat.
        if i > 0 && !steps.is_empty() {
            let mine: Vec<String> = l.steps.iter().filter_map(|s| if let Step::Drill { kind, with, .. } = s { Some(skill_of(kind, with)) } else { None }).collect();
            let seen: Vec<String> = s.p.skills.keys().filter(|k| !mine.contains(k)).cloned().collect();
            let due = s.due_skills().into_iter().find(|k| !mine.contains(k)).or_else(|| (!seen.is_empty()).then(|| seen[i * 7 % seen.len()].clone())).unwrap_or("line".into());
            if let Some(mut d) = drill_for(&due) { if let Step::Drill { text, .. } = &mut d { *text = Two("Warm up. Something you already know.", "Khởi động. Cái này bạn đã học rồi."); } steps.insert(0, d); }
            for k in s.due_keys().into_iter().take(2) { let k: &'static str = KEYS.iter().find(|q| q.0 == k).map_or("undo", |q| q.0); steps.insert(0, Step::Key { key: k, text: Two("Do you still know it?", "Bạn còn nhớ không?") }); }
        }
        let lead = steps.len() - l.steps.len();
        let at = s.p.at.get(l.id).copied().filter(|a| *a > 0 && *a < l.steps.len()).map_or(0, |a| a + lead);
        let mut r = Self::blank(i, steps); r.went = lead; r.step = at; r.start(s); r
    }
    pub fn practise_at(at:(usize,usize),s:&Store)->Option<Self>{let step=plan().lessons.get(at.0)?.steps.get(at.1)?.clone();let Step::Drill{kind,with,..}=&step else{return None};let key=skill_of(kind,with);let mut r=Self::blank(usize::MAX,vec![step]);r.practice=Some(key);r.start(s);Some(r)}
    pub fn practise(skill: &str, s: &Store) -> Option<Self> { let mut r = Self::blank(usize::MAX, vec![drill_for(skill)?]); r.practice = Some(skill.into()); r.start(s); Some(r) }
    fn blank(id: usize, steps: Vec<Step>) -> Self { Self { id, steps, step: 0, phase: Phase::Draw, page: Page::default(), seed: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64), round: 0, rounds: 1, strokes: vec![], ink_edits:vec![], owner: vec![], looks: vec![], verdict: None, before: None, redo: false, extra: false, moves: vec![], clock: 0.0, last: 0.0, playing: true, slow: false, guess: None, tapped: 0, rect: Rect::NOTHING, lie: FLAT, lie_to: None, hold: Hold::None, from: Pos2::ZERO, now: None, begun: 0.0, space: false, shift: false, passes: (0, None), rub: false, mirror: false, grid: true, did: vec![], turn: Vec2::ZERO, tex: None, drawn: None, over: None, went: 0, finished: false, since: 0.0, tick: 0.0, asked: vec![], reference: None, reference_tried: false, reference_visible: true, sat: 0.0, practice: None, light: Light::default(), easel: None, arts: vec![], lates: vec![], held: None, pointer: None, films: vec![], lines: None, cap: 330.0 } }
    pub fn seeded(mut self, seed: u64, s: &Store) -> Self { self.seed = seed; self.start(s); self }
    pub fn go(&mut self, step: usize, s: &Store) { self.step = step.min(self.steps.len() - 1); self.start(s); }
    pub fn count(&self) -> usize { self.steps.len() }
    pub fn is(&self) -> &Step { &self.steps[self.step] }
    /// Begins the step at hand.
    fn start(&mut self, s: &Store) {
        (self.round, self.verdict, self.before, self.redo, self.extra, self.clock, self.playing, self.turn, self.mirror, self.rub, self.grid) = (0, None, None, false, false, 0.0, true, Vec2::ZERO, false, false, true);
        self.did.clear(); self.strokes.clear(); self.ink_edits.clear(); self.moves.clear(); self.asked.clear(); self.reference = None; self.reference_tried = false; self.reference_visible = true; self.since = 0.0;
        if self.lie != FLAT { self.lie_to = Some(FLAT); }
        self.page = Page::default(); self.owner.clear(); self.looks.clear();
        match self.steps[self.step].clone() {
            Step::Drill { kind, with, .. } => { self.rounds = with.num("rounds", if with.on("back") { 2.0 } else { 1.0 }) as usize; if self.practice.is_some() { self.rounds = usize::MAX; } self.fresh(kind, &with); if with.on("demo") { self.demo(kind, &with); self.easel_demo(); self.phase = Phase::Show; } }
            Step::Key { key, .. } => { self.easel_for(); self.phase = Phase::Draw; if key == "undo" { let mut r = Rng::new(self.seed); for i in 0..3 { let y = 330.0 + i as f32 * 70.0; self.strokes.push(super::sim::SURE.draw(&[vec2(420.0, y), vec2(780.0, y)], &mut r)); } } }
            Step::Free { ask, .. } => { self.sat = 0.0; self.easel_for(); self.phase = Phase::Draw; self.asked = vec![None; ask.len()]; }
            _ => self.phase = Phase::Show,
        }
        let _ = s;
    }
    fn fresh(&mut self, kind: &str, w: &Bag) { self.seed = self.seed.wrapping_add(0x51_7c_c1); let mut r = Rng::new(self.seed); self.page = drills::page(kind, w, &mut r); self.easel_for(); self.clear(); self.phase = Phase::Draw; self.verdict = None; self.redo = false; self.drawn = None; }
    fn clear(&mut self) { self.easel_clear(); self.strokes.clear(); self.ink_edits.clear(); self.owner = vec![None; self.page.aims.len()]; self.looks = vec![None; self.page.aims.len()]; self.guess = None; self.tapped = 0; self.passes = (0, None); }
    fn demo(&mut self, kind: &str, w: &Bag) {
        let mut m: Vec<(Vec<Vec2>, bool, &'static str)> = vec![];
        let over = drills::help(w) == 0;
        if let Some(f) = &self.page.form {
            let d = if over { Vec2::ZERO } else { f.to };
            let (mut segs, mut rounds) = (0, 0);
            let one_box = f.model.solids.len() == 1 && matches!(f.model.solids[0].shape, Shape::Box(_));
            for i in drills::order(f) {
                let p = &f.parts[i];
                if f.place || !self.page.set.say.is_empty() { if let Some(t) = self.page.set.say.get(i) { let w: Vec<Vec2> = p.line.points().iter().map(|q| *q + if f.place { Vec2::ZERO } else { d }).collect(); if long(&w) > 14.0 { m.push((w, p.need != Need::Must, t.s())); } } continue; }
                let say = match (&p.line, p.need) {
                    (_, Need::Extra) => say2("The middle line first, light", "Đường tâm trước, thật nhẹ"),
                    (Line::Seg(..), Need::Must) if one_box => { segs += 1; match segs { 1 => say2("The upright edge nearest to you", "Cạnh đứng gần bạn nhất"), 2..=3 => say2("The other upright edges, a little shorter", "Hai cạnh đứng còn lại, ngắn hơn một chút"), _ => say2("Edges that go away come closer together", "Các cạnh đi ra xa chụm dần lại") } }
                    (Line::Round(..), Need::Must) if p.of == u16::MAX => say2("The line around it follows the form", "Đường vòng ôm theo khối"),
                    (Line::Round(..), Need::Must) => { rounds += 1; if matches!(f.model.solids.get(p.of as usize).map(|s| &s.shape), Some(Shape::Ball(_))) { say2("A round, two turns", "Vòng tròn, đi hai vòng") } else if rounds == 1 { say2("A rim, square to the middle line", "Một vành, vuông góc với đường tâm") } else { say2("The other rim, same direction", "Vành kia, cùng hướng") } }
                    (Line::Seg(..), Need::Must) => say2("Join them; the sides just touch the rims", "Nối lại, hai bên vừa chạm vành"),
                    (_, Need::Behind) => say2("What is hidden, light: it proves the form is right", "Phần bị khuất, nét nhẹ: để kiểm lại khối"),
                    _ => say2("Follow the form", "Đi theo khối"),
                };
                m.push((p.line.points().iter().map(|q| *q + d).collect(), p.need != Need::Must, say));
            }
        } else {
            let n = if kind == "close" { 6 } else { w.num("shown", 3.0) as usize };
            for a in self.page.aims.iter().take(n) { let (v, say) = match a { Aim::Toward(p, v, l) => (a_points(*p, *v, *l), say2("Hover to the vanishing point, then draw a piece of the way", "Lướt tới tận điểm tụ, rồi vẽ một đoạn của đường đó")), Aim::Tilt(..) => (a.points(), match self.is() { Step::Drill { kind, .. } if *kind == "between" => say2("Halfway between the two, equally long", "Ở giữa hai nét, dài bằng nhau"), Step::Drill { kind, .. } if *kind == "seam" => say2("Same height, same slant", "Cùng độ cao, cùng độ nghiêng"), Step::Drill { kind, .. } if *kind == "wear" => say2("An edge between two visible sides", "Cạnh giữa hai mặt nhìn thấy"), _ => say2("Through both joints", "Đi qua cả hai khớp") }), Aim::Mark(..) => (a.points(), say2("Level, at the right height", "Nằm ngang, đúng độ cao")), Aim::Level(..) => (a.points(), say2("Here you just stop seeing the tops", "Từ đây trở lên không còn thấy mặt trên nữa")), Aim::Tall(..) => (a.points(), say2("The horizon cuts everyone at the same place", "Đường chân trời cắt ai cũng ở cùng một chỗ")), Aim::Ray(..) => (a.points(), say2("From the light towards the form", "Từ nguồn sáng hướng vào khối")), Aim::Edge(v, ..) => (v.clone(), say2("Square to the light, around the form", "Vuông góc với hướng sáng, ôm theo khối")), Aim::Wheel(e) => (e.arc(-1.9, -1.9 + 2.0 * std::f32::consts::TAU), say2("Touch the middle of all four sides, two rounds", "Chạm giữa cả bốn cạnh, đi hai vòng")), Aim::Round(e, _) => (e.arc(-1.9, -1.9 + 2.0 * std::f32::consts::TAU), say2("Hover around, then two rounds without lifting", "Lướt vòng quanh, rồi vẽ hai vòng không nhấc bút")), Aim::Curve(v) | Aim::Trail(v, _) => (v.clone(), say2("Hover the whole swing, then one go", "Lướt cả cú vung, rồi kéo một hơi")), Aim::Angle(a, b, _) => (vec![*a, *b], say2("Look at the slope, then draw", "Nhìn độ nghiêng rồi mới kéo")), Aim::Weight(_, _, k) => (a.points(), match k { 0 => say2("Light, then heavier", "Nhẹ rồi đậm dần"), 1 => say2("Heavy, then lighter", "Đậm rồi nhẹ dần"), 2 => say2("Light, heavy, light", "Nhẹ, đậm, rồi nhẹ"), _ => say2("Barely touching", "Chỉ chạm nhẹ") }), a => (a.points(), say2("Hover twice, then one stroke", "Lướt thử hai lần, rồi một nét")) }; m.push((v, false, say)); }
        }
        let mut t = 0.4;
        self.moves = m.into_iter().map(|(way, soft, say)| { let l = long(&way); let draw = (l / 780.0).clamp(0.3, 1.7); let hover = if soft { 0.35 } else { (l / 620.0).clamp(0.5, 1.5) }; let o = Move { way, soft, say, begin: t, hover, draw }; t += hover + draw + 0.45; o }).collect();
    }
    fn demo_long(&self) -> f32 { if self.easel_long() > 0.0 { return self.easel_long(); } self.moves.last().map_or(0.0, |m| m.begin + m.hover + m.draw + 1.2) }

    // ---- the hand ----

    pub fn drawable(&self) -> bool { self.phase == Phase::Draw || self.phase == Phase::Guess || matches!(self.is(), Step::Learn { .. }) || self.page.form.is_some() }
    fn scale(&self) -> f32 { self.rect.width() / PAGE.x }
    fn to(&self, p: Vec2) -> Pos2 { let c = PAGE * 0.5; let q = Vec2::from_angle(self.lie.turn).rotate(p - c) * self.lie.zoom + self.lie.at; let k = self.scale(); self.rect.center() + ev(q.x, q.y) * k }
    fn back(&self, p: Pos2) -> Vec2 { let k = self.scale(); let q = (p - self.rect.center()) / k; Vec2::from_angle(-self.lie.turn).rotate((vec2(q.x, q.y) - self.lie.at) / self.lie.zoom) + PAGE * 0.5 }
    fn judged(&self) -> bool { matches!(self.is(), Step::Drill { .. }) }
    fn over_model(&self, q: Vec2) -> bool { self.page.form.as_ref().is_some_and(|f| f.turn && q.x < 590.0 && (self.phase == Phase::Draw && self.strokes.is_empty())) }
    pub fn press(&mut self, p: Pos2, kind: u8, k: f32, mouse: bool, t: f64, wide: f32) {
        self.from = p; self.lie_to = None;
        let q = self.back(p);
        if !q.is_finite() { return; }
        if kind == 1 || self.space { self.hold = if self.shift { Hold::Turn } else { Hold::Pan }; return; }
        if matches!(self.is(), Step::Learn { .. }) || self.over_model(q) { self.hold = Hold::Model; return; }
        if self.phase == Phase::Guess { self.guess = self.strokes.iter().enumerate().map(|(i, s)| (i, nearest(&s.way(), q).0.distance(q))).filter(|d| d.1 < 60.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|d| d.0); return; }
        if self.phase != Phase::Draw { return; }
        self.begun = t; if self.easel_press(q, kind == 2 || self.rub, k, mouse) { return; }
        if kind == 2 || self.rub { self.hold=Hold::Rub; self.ink_edits.push(InkEdit::Erased(vec![])); self.rub_at(q);return; }
        self.hold = Hold::Ink; self.begun = t;
        self.now = Some(Stroke { dots: vec![Dot { p: q, k: if mouse { 0.5 } else { k }, t: 0.0 }], mouse, tries: self.passes.0, soft: false, wide, paint: None });
    }
    pub fn moved(&mut self, p: Pos2, k: f32, t: f64) {
        let d = p - self.from;
        match self.hold {
            Hold::Ink => { let q = self.back(p); self.pointer = Some(q); let was = self.now.as_ref().map_or(0, |s| s.dots.len()); if let Some(s) = &mut self.now { let t = (t - self.begun) as f32; if s.dots.last().is_some_and(|l| l.p.distance(q) > 0.05) { let k = if s.mouse { 0.5 } else { k }; s.dots.push(Dot { p: q, k, t: t.max(s.dots.last().unwrap().t) }); } } if self.now.as_ref().is_some_and(|s| s.dots.len() > was) { self.easel_moved(was); } }
            Hold::Rub => { let q = self.back(p); self.rub_at(q); }
            Hold::Pan => { let k = self.scale(); self.lie.at += vec2(d.x, d.y) / k; self.from = p; if d.length() > 0.0 { self.act(Act::Pan); } }
            Hold::Turn => { let c = self.rect.center(); let (a, b) = (self.from - c, p - c); self.lie.turn += b.angle() - a.angle(); self.from = p; self.act(Act::Turn); }
            Hold::Model => { self.turn += vec2(d.x, d.y); self.from = p; if let Some(f) = &mut self.page.form && f.turn { let c = Cam { yaw: f.view.cam.yaw - d.x * 0.01, pitch: (f.view.cam.pitch + d.y * 0.008).clamp(-1.2, 1.2), ..f.view.cam }; f.view = drills::fit(&f.model, c, vec2(300.0, 400.0), 230.0); f.parts = drills::parts(&f.model, &f.view); } }
            Hold::None => {}
        }
    }
    pub fn release(&mut self, s: &Store) {
        let h = std::mem::replace(&mut self.hold, Hold::None);
        if h==Hold::Rub {if matches!(self.ink_edits.last(),Some(InkEdit::Erased(v)) if v.is_empty()){self.ink_edits.pop();}return;}
        if h != Hold::Ink { return; }
        let Some(st) = self.now.take() else { return };
        self.passes = (0, None);
        self.easel_done(&st);
        // A slip of the pen that is no stroke.
        if st.paint.is_none() && st.long() < 6.0 && !matches!(self.page.aims.first(), Some(Aim::Tap(_) | Aim::Find(..) | Aim::Pick(..))) { return; }
        let twin = (self.mirror && st.paint.is_none() && matches!(self.is(),Step::Free{..})).then(|| { let mut t = st.clone(); for d in &mut t.dots { d.p.x = PAGE.x - d.p.x; } t });
        let n=if twin.is_some(){2}else{1}; self.strokes.push(st);
        if let Some(t) = twin { self.strokes.push(t); } self.ink_edits.push(InkEdit::Added(n));
        if self.judged() { self.place(s); }
    }
    /// Finds what the newest stroke was meant for.
    fn place(&mut self, s: &Store) {
        if self.page.aims.is_empty() { return; }
        let i = self.strokes.len() - 1;
        let tap = matches!(self.page.aims[0], Aim::Tap(_));
        let to = if tap { Some(self.tapped).filter(|n| *n < self.page.aims.len()) } else { let st = &self.strokes[i]; (0..self.page.aims.len()).filter(|a| self.owner[*a].is_none()).map(|a| (a, self.page.aims[a].far(st))).filter(|d| d.1 < 1.6).min_by(|a, b| a.1.total_cmp(&b.1)).map(|d| d.0) };
        let Some(a) = to else { return };
        self.owner[a] = Some(i);
        self.looks[a] = Some(look(&self.page.aims[a], &self.strokes[i], self.band(s)));
        self.tapped += 1;
        if self.owner.iter().all(|o| o.is_some()) { self.since = -1.0; }
    }
    fn band(&self, s: &Store) -> f32 { if let Step::Drill { kind, with, .. } = self.is() { s.band(&skill_of(kind, with)) * with.num("band", 1.0) } else { 1.0 } }
    fn rub_at(&mut self,q:Vec2){if !self.page.aims.is_empty(){return;} let r=14.0/self.lie.zoom; if let Some(InkEdit::Erased(removed))=self.ink_edits.last_mut(){let mut i=0; while i<self.strokes.len(){if nearest(&self.strokes[i].way(),q).0.distance(q)<=r{removed.push((i,self.strokes.remove(i)));}else{i+=1;}}}self.act(Act::Eraser);}
    pub fn hover(&mut self, p: Pos2) {
        // Going back and forth above the page before the pen comes down.
        if self.phase != Phase::Draw { return; }
        let q = self.back(p); self.pointer = Some(q);
        match self.passes.1 { None => self.passes.1 = Some(q), Some(o) if o.distance(q) > 130.0 => self.passes = (self.passes.0.saturating_add(1), Some(q)), _ => {} }
    }
    pub fn wheel(&mut self, p: Pos2, d: f32) { let q = self.back(p); self.lie_to = None; self.lie.zoom = (self.lie.zoom * (1.0 + d * 0.12)).clamp(0.5, 5.0); let n = self.to(q); let k = self.scale(); let m = p - n; self.lie.at += vec2(m.x, m.y) / k; self.act(Act::Zoom); }
    fn act(&mut self, a: Act) { if !self.did.contains(&a) { self.did.push(a); } }
    pub fn key(&mut self, a: Act, s: &mut Store) {
        match a {
            Act::Undo => { if self.phase==Phase::Draw {match self.ink_edits.pop(){Some(InkEdit::Erased(removed))=>{for (i,st) in removed.into_iter().rev(){self.strokes.insert(i.min(self.strokes.len()),st);}},edit=>{let count=match edit{Some(InkEdit::Added(n))=>n,_=>1};for _ in 0..count{if let Some(q)=self.strokes.pop(){self.easel_undo(&q);let n=self.strokes.len();for (o,l) in self.owner.iter_mut().zip(&mut self.looks){if *o==Some(n){*o=None;*l=None;self.tapped=self.tapped.saturating_sub(1);}}}}}}} }
            a if self.easel_key(a) => {}
            Act::Fit => self.lie_to = Some(FLAT),
            Act::Bigger => s.p.width = (s.p.width * 1.2).min(24.0), Act::Smaller => s.p.width = (s.p.width / 1.2).max(2.0),
            Act::Brush => self.rub = false, Act::Eraser => self.rub = true, Act::Mirror => self.mirror = !self.mirror, Act::Grid => self.grid = !self.grid,
            Act::Back => { self.over = Some(Over::Home); return; }
            Act::Next => { self.next(s); return; }
            _ => {}
        }
        self.act(a);
    }

    // ---- going on ----

    /// What the main button does.
    pub fn next(&mut self, s: &mut Store) {
        if self.finished { self.over = Some(next_in_track(self.id).map_or(Over::Home, Over::Lesson)); return; }
        match (self.steps[self.step].clone(), self.phase) {
            (Step::Drill { .. }, Phase::Show) => { self.phase = Phase::Draw; self.since = 0.0; }
            (Step::Drill { with, .. }, Phase::Draw) => { if self.ready() { if with.on("guess") && !self.page.aims.is_empty() && self.strokes.len() > 2 { self.phase = Phase::Guess; } else { self.judge(s); } } }
            (Step::Drill { .. }, Phase::Guess) => self.judge(s),
            (Step::Drill { kind, with, .. }, Phase::Done) => {
                self.round += 1;
                if self.round < self.rounds { self.fresh(kind, &with); } else if !self.extra && self.verdict.as_ref().is_some_and(|v| v.level == Level::Off) && self.practice.is_none() { self.extra = true; self.fresh(kind, &with); } else { self.on(s); }
            }
            (Step::Key { key, .. }, _) => { if self.pressed(key) { s.key(key, true); self.on(s); } else { self.on(s); s.key(key, false); } }
            (Step::Free { .. }, Phase::Draw) if self.strokes.len() > 1 => { self.phase = Phase::Done; let l = self.lesson_id(); s.keep(Work { lesson: l, step: self.own(), kind: "free".into(), day: super::store::today(), miss: 0.0, small: self.easel_small(), strokes: self.strokes.iter().filter(|s| s.paint.is_none()).cloned().collect() }); s.p.free += 1; }
            (Step::Free { .. }, Phase::Done) => { let lesson = self.lesson_id(); s.review(&lesson, self.own(), &self.asked); self.on(s); }
            // Nothing to look at yet: the page stays, as the grey button says.
            (Step::Free { .. }, Phase::Draw) => {}
            _ => self.on(s),
        }
    }
    fn lesson_id(&self) -> String { plan().lessons.get(self.id).map_or("practice".into(), |l| l.id.into()) }
    fn own(&self) -> usize { self.step.saturating_sub(self.went) }
    fn on(&mut self, s: &mut Store) {
        if self.step + 1 < self.steps.len() { self.step += 1; self.start(s); if self.step >= self.went { let (l, o) = (self.lesson_id(), self.own()); s.p.at.insert(l, o); } s.save(); }
        else if self.practice.is_some() { self.over = Some(Over::Home); }
        else { self.finished = true; let l = self.lesson_id(); s.p.at.remove(&l); s.p.done.insert(l, super::store::today()); s.save(); }
    }
    pub fn ready(&self) -> bool { if self.page.aims.is_empty() { !self.strokes.is_empty() } else { self.owner.iter().filter(|o| o.is_some()).count() * 2 > self.owner.len() } }
    fn judge(&mut self, s: &mut Store) {
        let Step::Drill { kind, with, .. } = self.steps[self.step].clone() else { return };
        let band = self.band(s);
        let mut v = if let Some(v) = self.easel_judge(band) { v } else if let Some(f) = &self.page.form {
            let over = drills::help(&with) == 0;
            let refs: Vec<&Stroke> = self.strokes.iter().collect();
            let parts: Vec<Part> = f.parts.iter().map(|p| Part { need: if with.on("through") && p.need == Need::Behind && long(&p.line.points()) > 30.0 { Need::Must } else { p.need }, ..p.clone() }).collect();
            if f.place { scene(&parts, &refs, band) } else { figure(&parts, &refs, over, band) }
        } else {
            for a in 0..self.looks.len() { if self.looks[a].is_none() { self.looks[a] = Some(Look { miss: 2.2, fault: None }); } }
            let mut v = sum(&self.looks);
            // Quick and far off, without having tried it in the air: that is worth a word.
            v.right = self.page.aims.iter().enumerate().filter(|(i, _)| !self.looks[*i].as_ref().is_some_and(|l| l.good()) || drills::help(&with) > 0).filter_map(|(_, a)| match a { Aim::Tap(_) | Aim::Loose(..) | Aim::Trail(..) | Aim::Find(..) | Aim::Pick(..) => None, Aim::Toward(p, v, _) => Some(Line::Path(vec![*p, *v])), Aim::Wheel(e) => Some(Line::Round(*e, 0.0, std::f32::consts::TAU)), Aim::Ray(d, lo, hi) => { let c = (*lo + *hi) * 0.5; let (a, b) = (c + *d * 172.0, c + *d * 118.0); let n = (b - a).normalize(); Some(Line::Path(vec![a, b, b - n * 14.0 + n.perp() * 9.0, b, b - n * 14.0 - n.perp() * 9.0])) } Aim::Round(e, false) => Some(Line::Round(*e, 0.0, std::f32::consts::TAU)), Aim::Round(..) => None, a => Some(Line::Path(a.points())) }).collect();
            v.wrong = self.looks.iter().zip(&self.owner).filter(|(l, o)| o.is_some() && l.as_ref().is_some_and(|l| l.miss > 1.0)).filter_map(|(_, o)| { let w = self.strokes[(*o)?].way(); (long(&w) > 6.0).then_some(Line::Path(w)) }).collect();
            v
        };
        if kind == "close" && v.level == Level::Good { let r: Vec<&Stroke> = self.strokes.iter().collect(); if self.page.pour.first().is_some_and(|p| pour(&r, *p, PAGE).1) { v.level = Level::Near; v.fault = Some(Fault::Gap); } }
        let k = skill_of(kind, &with);
        self.before = s.p.skills.get(&k).and_then(|s| { let v = &s.past; (v.len() > 2).then(|| v[..3.min(v.len())].iter().map(|p| p.1).sum::<f32>() / 3.0f32.min(v.len() as f32)) });
        if !self.redo { s.note(&k, v.miss, v.level);  }
        let l = self.lesson_id();
        s.keep(Work { lesson: l, step: self.own(), kind: k, day: super::store::today(), miss: v.miss, small: self.easel_small(), strokes: self.strokes.iter().filter(|s| s.paint.is_none()).cloned().collect() });
        self.verdict = Some(v); self.phase = Phase::Done; self.clock = 0.0;
        s.save();
    }
    /// The same thing once more: only what went wrong.
    pub fn again(&mut self) {
        let keep: Vec<usize> = self.verdict.as_ref().map_or(vec![], |v| v.again.clone());
        if !keep.is_empty() { self.page.aims = keep.iter().map(|i| self.page.aims[*i].clone()).collect(); if !matches!(self.page.aims[0], Aim::Round(..) | Aim::Angle(..)) { self.page.grey.clear(); } }
        self.clear(); self.verdict = None; self.phase = Phase::Draw; self.redo = true; self.since = 0.0;
    }
    fn pressed(&self, key: &str) -> bool { KEYS.iter().find(|k| k.0 == key).is_some_and(|k| k.2.iter().all(|a| self.did.contains(a))) }

    // ---- on the screen ----

    pub fn show(&mut self, ui: &mut Ui, area: Rect, s: &mut Store, wish: &mut Option<Wish>) -> Option<Rect> {
        let t = theme();
        let ctx = ui.ctx().clone();
        let time = ctx.input(|i| i.time);
        let dt = if self.last == 0.0 { 0.0 } else { (time - self.last).clamp(0.0, 0.1) as f32 };
        self.last = time;
        // Minutes at work today; a break doesn't count.
        if time - self.tick < 45.0 { *s.p.days.entry(super::store::today()).or_default() += (time - self.tick).max(0.0) as f32 / 60.0; } self.tick = time;
        if self.playing || self.phase == Phase::Done { self.clock += dt * if self.slow && self.phase == Phase::Show { 0.5 } else { 1.0 }; }
        let side = (area.width() * 0.25).clamp(248.0, 330.0);
        let left = Rect::from_min_max(area.min, pos2(area.left() + side, area.bottom()));
        let rest = Rect::from_min_max(pos2(left.right(), area.top()), area.max).shrink(14.0);
        ui.painter().rect_filled(area, egui::CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 }, t.table);
        ui.painter().rect_filled(left, egui::CornerRadius { nw: 0, ne: 0, sw: 12, se: 0 }, t.panel);
        // The page fills its place; what lies outside the drill's 3 by 2 stays paper.
        let k = (rest.width() / PAGE.x).min(rest.height() / PAGE.y);
        self.rect = Rect::from_center_size(rest.center(), ev(PAGE.x * k, PAGE.y * k));
        if let Some(l) = self.lie_to { let u = 1.0 - (-dt * 14.0).exp(); self.lie = Lie { at: self.lie.at.lerp(l.at, u), zoom: self.lie.zoom + (l.zoom - self.lie.zoom) * u, turn: self.lie.turn + (l.turn - self.lie.turn) * u }; if self.lie.at.length() < 0.3 && (self.lie.zoom - 1.0).abs() < 0.002 && self.lie.turn.abs() < 0.002 || motion::calm() { self.lie = l; self.lie_to = None; } ctx.request_repaint(); }
        let p = ui.painter().with_clip_rect(rest);
        p.rect_filled(rest, 14.0, PAPER);
        if self.finished { self.end(ui, &p, s); } else { self.paper(ui, &p); }
        // Pictures that reach the edge keep the round corners of the paper.
        p.with_clip_rect(area).rect_stroke(rest, 14.0, egui::Stroke::new(8.0, t.table), egui::StrokeKind::Outside);
        self.coach(ui, left, s, wish);
        // All strokes are there: a breath to look at them, then the answer.
        if self.phase == Phase::Draw && self.judged() && self.hold == Hold::None && self.since != 0.0 && !self.page.aims.is_empty() && self.owner.iter().all(|o| o.is_some()) {
            if self.since < 0.0 { self.since = time; }
            if time - self.since > 0.75 { self.since = 0.0; self.next(s); }
            ctx.request_repaint();
        }
        if self.playing && self.phase == Phase::Show || self.phase == Phase::Done && self.clock < 2.4 || self.hold != Hold::None { ctx.request_repaint(); }
        Some(rest)
    }

    fn model(&mut self, ctx: &egui::Context, p: &egui::Painter, m: &Model, v: &View, light: &Light, shade: f32, alpha: f32, stamp: u64) {
        // Only the square around the model is worked out, at the size it is shown.
        let half = 330.0f32; let c = v.at;
        let px = ((half * 2.0 * self.scale() * p.ctx().pixels_per_point()) as usize).clamp(120, if self.playing || self.hold == Hold::Model { 360 } else { 460 });
        let stamp = stamp * 1000 + px as u64; if self.drawn != Some((v.cam, stamp)) || self.tex.is_none() {
            let k = px as f32 / (half * 2.0);
            let data = super::solid::picture(m, &View { cam: v.cam, at: (v.at - (c - Vec2::splat(half))) * k, size: v.size * k }, light, px, px);
            let img = egui::ColorImage::from_rgba_unmultiplied([px, px], &data);
            match &mut self.tex { Some(t) => t.set(img, egui::TextureOptions::LINEAR), None => self.tex = Some(ctx.load_texture("form", img, egui::TextureOptions::LINEAR)) }
            self.drawn = Some((v.cam, stamp));
        }
        let _ = shade;
        let q = [vec2(-half, -half), vec2(half, -half), vec2(half, half), vec2(-half, half)].map(|d| self.to(c + d));
        let mut mesh = egui::Mesh::with_texture(self.tex.as_ref().unwrap().id());
        for (q, uv) in q.iter().zip([pos2(0., 0.), pos2(1., 0.), pos2(1., 1.), pos2(0., 1.)]) { mesh.vertices.push(egui::epaint::Vertex { pos: *q, uv, color: Color32::from_white_alpha((alpha.clamp(0.0, 1.0) * 255.0) as u8) }); }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        p.add(egui::Shape::mesh(mesh));
    }

    fn paper(&mut self, ui: &Ui, p: &egui::Painter) {
        let ctx = ui.ctx().clone();
        let k = self.scale() * self.lie.zoom;
        let me = (self.rect, self.lie);
        let to = move |q: Vec2| { let c = PAGE * 0.5; let z = Vec2::from_angle(me.1.turn).rotate(q - c) * me.1.zoom + me.1.at; me.0.center() + ev(z.x, z.y) * (me.0.width() / PAGE.x) };
        if self.lie != FLAT { p.rect_stroke(Rect::from_two_pos(to(Vec2::ZERO), to(PAGE)), 0.0, egui::Stroke::NONE, egui::StrokeKind::Inside); let q = [Vec2::ZERO, vec2(PAGE.x, 0.0), PAGE, vec2(0.0, PAGE.y), Vec2::ZERO]; line(p, &q, &to, 1.2, GREY, 1.0); }
        match self.steps[self.step].clone() {
            Step::Learn { scene, with, .. } => {
                let (t, turn) = (self.clock, self.turn);
                let me_ = self as *mut Run; let _ = me_;
                let mut wants: Vec<(Model, View, Light, f32)> = vec![];
                // The shaded form lies under its lines, so it is asked for first.
                { let quiet = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(Rect::NOTHING); let mut st = scenes::Stage { p: &quiet, to: &to, k, t, turn, model: &mut |m, v, l, a| wants.push((m.clone(), *v, *l, a)), film: &mut |_, _, _| {} }; scenes::draw(scene, &with, &mut st); }
                for (m, v, l, a) in wants { self.model(&ctx, p, &m, &v, &l, a, a, self.step as u64 * 7 + 1); }
                let fine = p.ctx().pixels_per_point(); let films = &mut self.films; let mut slot = 0; let moving = self.playing || self.hold == Hold::Model; let cap = if moving { self.cap as usize } else { 620 }; let mut spent = 0.0f32;
                let long = { let mut film = |at: [f32; 4], stamp: u64, make: &dyn Fn(usize, usize) -> Vec<u8>| {
                    let big = ((at[2].max(at[3]) * k * fine) as usize).clamp(60, cap) as f32 / at[2].max(at[3]); let (w, h) = ((at[2] * big) as usize, (at[3] * big) as usize); let stamp = stamp.wrapping_mul(8191) + w as u64;
                    if films.get(slot).is_none_or(|f: &(u64, egui::TextureHandle)| f.0 != stamp) { let t0 = std::time::Instant::now(); let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &make(w, h)); spent += t0.elapsed().as_secs_f32(); match films.get_mut(slot) { Some(f) => { f.0 = stamp; f.1.set(img, egui::TextureOptions::LINEAR); } None => films.push((stamp, ctx.load_texture("film", img, egui::TextureOptions::LINEAR))) } }
                    quad(p, &films[slot].1, at, &to, 1.0); slot += 1;
                }; let mut st = scenes::Stage { p, to: &to, k, t, turn, model: &mut |_, _, _, _| {}, film: &mut film }; scenes::draw(scene, &with, &mut st) };
                // While it moves, the pictures are as fine as this machine can manage without stuttering.
                if moving && spent > 0.0 { self.cap = (self.cap * (0.013 / spent).sqrt().clamp(0.8, 1.06)).clamp(if slot > 3 { 110.0 } else { 200.0 }, 640.0); }
                // Rests at the end; a picture that moves forever only distracts.
                if self.clock > long { self.clock = long; self.playing = false; }
            }
            Step::Drill { kind, with, .. } => {
                let h = drills::help(&with);
                let show = self.phase == Phase::Show;
                for g in &self.page.grey { if g.len() == 2 { dashed(p, g, &to, 1.3, GREY); } else { line(p, g, &to, if kind == "angle" { 5.0 * k } else { 2.6 * k }, if kind == "angle" { INK } else { Color32::from_rgb(150, 146, 138) }, 1.0); } }
                self.under(p, &to, k); self.scenery(p, &to, k);
                if let Some(f) = self.page.form.clone().filter(|f| f.place) {
                    let draw = self.phase == Phase::Draw;
                    for q in f.parts.iter().filter(|q| q.need == Need::Must) { let w = q.line.points(); if h == 0 && (draw || show) { line(p, &w, &to, 3.2 * k, see(BLUE, if show { 0.25 } else { 0.55 }), 1.0); } if h == 1 && draw { for z in [w[0], w[w.len() - 1]] { dot(p, to(z), 4.5 * k, BLUE); } } }
                    if draw || show { for q in &self.page.set.marks { dot(p, to(*q), 6.0 * k, BLUE); } }
                } else if let Some(f) = self.page.form.clone() {
                    let a = if h == 0 && !show { 0.85 } else { 1.0 };
                    if !f.model.solids.is_empty() { self.model(&ctx, p, &f.model, &f.view, &self.light.clone(), 1.0, a, self.seed); }
                    let own = h != 0;
                    for q in f.parts.iter().filter(|_| !self.page.hide) { if q.need == Need::Must { line(p, &q.line.points(), &to, if f.model.solids.is_empty() { 5.0 } else { 2.6 } * k, see(INK, if own { if f.model.solids.is_empty() { 1.0 } else { 0.62 } } else { 0.3 }), 1.0); } }
                    if own { p.line_segment([to(vec2(600.0, 60.0)), to(vec2(600.0, 740.0))], egui::Stroke::new(1.0, see(GREY, 0.6))); }
                    if h == 0 && !show && self.phase == Phase::Draw { for q in &f.parts { if q.need != Need::Behind { line(p, &q.line.points(), &to, 3.2 * k, see(BLUE, 0.55), 1.0); } } }
                    if h == 1 && self.phase == Phase::Draw { for q in &f.parts { if let (Line::Seg(a, b), Need::Must) = (&q.line, q.need) { for z in [a, b] { dot(p, to(*z + f.to), 4.5 * k, BLUE); } } else if let (Line::Round(e, ..), Need::Must) = (&q.line, q.need) { for z in 0..4 { dot(p, to(e.at(z as f32 * 1.5708) + f.to), 4.5 * k, BLUE); } } } }
                }
                // What is still to be drawn.
                if self.phase != Phase::Done { for (i, a) in self.page.aims.iter().enumerate() {
                    if self.owner[i].is_some() && !show { continue; }
                    let fade = if show { 0.4 } else { 1.0 };
                    match a {
                        Aim::Tap(q) => if i == self.tapped { let b = 0.5 + 0.5 * ((ui.input(|i| i.time) * 4.0).sin() as f32); p.circle_stroke(to(*q), (15.0 + 5.0 * b) * k, egui::Stroke::new(2.0, BLUE)); dot(p, to(*q), 5.0 * k, BLUE); ctx.request_repaint(); },
                        Aim::Trail(v, w) => { line(p, v, &to, w * 2.0 * k, see(BLUE, 0.2), 1.0); dot(p, to(v[0]), 7.0 * k, BLUE); }
                        Aim::Line(a, b) | Aim::Loose(a, b) => { if h == 0 { line(p, &[*a, *b], &to, 4.0 * k, see(BLUE, 0.5 * fade), 1.0); } if matches!(self.page.aims[i], Aim::Line(..)) { for z in [a, b] { dot(p, to(*z), 6.0 * k, see(BLUE, fade)); } } else if h != 0 { let d = (*b - *a).normalize() * 26.0; line(p, &[*a, *a + d], &to, 3.4 * k, see(BLUE, 0.8 * fade), 1.0); line(p, &[*b - d, *b], &to, 3.4 * k, see(BLUE, 0.35 * fade), 1.0); } }
                        Aim::Curve(v) => { if h == 0 { line(p, v, &to, 4.0 * k, see(BLUE, 0.5 * fade), 1.0); } let n = v.len() - 1; for z in if h < 2 { vec![0, n / 2, n] } else { vec![0, n / 4, n / 2, n * 3 / 4, n] } { dot(p, to(v[z]), 6.0 * k, see(BLUE, fade)); } }
                        Aim::Round(e, any) => { if h == 0 { line(p, &e.all(), &to, 4.0 * k, see(BLUE, 0.5 * fade), 1.0); } else if !*any { for z in 0..4 { dot(p, to(e.at(z as f32 * 1.5708)), 5.5 * k, see(BLUE, fade)); } } else { dot(p, to(e.c), 5.5 * k, see(BLUE, fade)); } }
                        Aim::Weight(a, b, kind) => { let n = 30; let q: Vec<Pos2> = (0..=n).map(|j| to(a.lerp(*b, j as f32 / n as f32) - vec2(0.0, if h == 0 { 0.0 } else { 34.0 }))).collect(); let w: Vec<f32> = (0..=n).map(|j| { let u = j as f32 / n as f32; (match kind { 0 => u, 1 => 1.0 - u, 2 => (u * std::f32::consts::PI).sin(), _ => 0.12 } * 9.0 + 1.2) * k }).collect(); p.add(egui::Shape::mesh(band(&q, &w, see(BLUE, 0.5 * fade)))); for z in [a, b] { dot(p, to(*z), 5.0 * k, see(BLUE, fade)); } }
                        Aim::Angle(a, _, _) => dot(p, to(*a), 6.0 * k, see(BLUE, fade)),
                        Aim::Toward(a, v, l) => { if h == 0 { line(p, &a_points(*a, *v, *l), &to, 4.0 * k, see(BLUE, 0.5 * fade), 1.0); } else if h == 1 { let q = a_points(*a, *v, *l); dot(p, to(q[1]), 4.0 * k, see(BLUE, 0.7 * fade)); } if self.page.set.vps.len() > 1 { let q = a_points(*a, *v, 26.0); line(p, &q, &to, 3.4 * k, see(BLUE, 0.8 * fade), 1.0); } dot(p, to(*a), 6.0 * k, see(BLUE, fade)); }
                        Aim::Wheel(e) => if h == 0 { line(p, &e.all(), &to, 4.0 * k, see(BLUE, 0.5 * fade), 1.0); },
                        Aim::Tall(a, b) => { if h == 0 { line(p, &[*a, *b], &to, 4.0 * k, see(BLUE, 0.5 * fade), 1.0); } dot(p, to(*a), 6.0 * k, see(BLUE, fade)); }
                        Aim::Level(..) | Aim::Tilt(..) | Aim::Mark(..) | Aim::Find(..) | Aim::Pick(..) | Aim::Ray(..) | Aim::Edge(..) => {}
                    }
                } }
                if show { self.play(p, &to, k); }
            }
            Step::Key { key, text } => {
                let done = self.pressed(key);
                let g = |i: usize| -> Vec2 { vec2(300.0 + (i % 4) as f32 * 200.0, 250.0 + (i / 4) as f32 * 300.0) };
                if key == "grid" { if self.grid { let (l, v, y) = super::place::grid("two"); for l in l.iter().chain(v.iter().map(|_| &l[0]).take(0)) { line(p, l, &to, 1.1 * k, see(BLUE, 0.4), 1.0); } line(p, &[vec2(0.0, y), vec2(PAGE.x, y)], &to, 1.8 * k, see(BLUE, 0.7), 1.0); } }
                else if self.easel.is_some() { self.under(p, &to, k); }
                else if key != "undo" { for i in 0..8 { let (v, _) = art::drawing(["leaf", "crystal", "fish", "coins", "flame", "circle", "slime", "oval"][i]); for l in v { let q: Vec<Vec2> = l.iter().map(|z| g(i) + (*z - vec2(50.0, 50.0)) * 1.3).collect(); line(p, &q, &to, 2.4 * k, see(INK, 0.35), 1.0); } } }
                let _ = (done, text);
            }
            Step::Free { with, .. } => {
                self.under(p, &to, k); flats(p, &self.page.set.flats, &to, k);
                if with.on("poses") && self.phase == Phase::Draw {
                    let (n, secs) = (with.num("n", 6.0) as usize, with.num("poses", 60.0)); if self.strokes.is_empty() { self.sat = 0.0; } else if self.sat == 0.0 { self.sat = self.last; }
                    let gone = if self.sat == 0.0 { 0.0 } else { (self.last - self.sat) as f32 }; let i = ((gone / secs) as usize).min(n - 1); let over = gone >= secs * n as f32; let stamp = self.seed.wrapping_mul(97).wrapping_add(i as u64 + 1);
                    if self.films.first().is_none_or(|f| f.0 != stamp) { let (w, h) = (384, 768); let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &super::body::sitter(i, self.seed, &with, w, h)); let t = ctx.load_texture("film", img, egui::TextureOptions::LINEAR); if self.films.is_empty() { self.films.push((stamp, t)); } else { self.films[0] = (stamp, t); } }
                    quad(p, &self.films[0].1, [0.0, 20.0, 380.0, 760.0], &to, if over { 0.35 } else { 1.0 });
                    let cols = if n <= 4 { 2 } else if n <= 6 { 3 } else { 4 }; let rows = n.div_ceil(cols); let (w, h) = (780.0 / cols as f32, 760.0 / rows as f32);
                    for q in 0..n { let a = vec2(400.0 + (q % cols) as f32 * w, 20.0 + (q / cols) as f32 * h); let on = q == i && !over; let b = Rect::from_min_max(to(a + 6.0), to(a + vec2(w, h) - 6.0)); p.rect_stroke(b, 10.0 * k, egui::Stroke::new(if on { 2.6 } else { 1.2 } * k, see(if on { BLUE } else { INK }, if on { 0.9 } else { 0.16 })), egui::StrokeKind::Inside); if on { let u = 1.0 - (gone / secs).fract(); line(p, &[a + vec2(22.0, h - 18.0), a + vec2(22.0 + (w - 44.0) * u, h - 18.0)], &to, 4.0 * k, see(BLUE, 0.55), 1.0); } }
                    if self.sat != 0.0 && !over { ctx.request_repaint_after(std::time::Duration::from_millis(250)); }
                }
                if let Some(g) = with.get("grid") && self.grid { let (l, v, y) = super::place::grid(g); for l in l { line(p, &l, &to, 1.1 * k, see(BLUE, 0.3), 1.0); } if y > 0.0 { line(p, &[vec2(0.0, y), vec2(PAGE.x, y)], &to, 1.8 * k, see(BLUE, 0.6), 1.0); } for v in v { dot(p, to(v), 5.0 * k, BLUE); } }
                if let Some(n) = with.get("base") { let (v, m) = art::drawing(n); for (i, l) in v.iter().enumerate() { let q: Vec<Vec2> = l.iter().map(|z| (*z - vec2(50.0, 50.0)) * 2.0 + vec2(150.0, 170.0)).collect(); line(p, &q, &to, 2.4 * k, if i < m { see(BLUE, 0.5) } else { see(INK, 0.6) }, 1.0); } }
                if let Some(n) = with.get("form").filter(|_| self.easel.is_none()) { let m = drills::model(n, &mut Rng::new(5)); let c = Cam { yaw: 0.62 + self.turn.x * 0.0, pitch: 0.42, ..Cam::default() }; let v = drills::fit(&m, c, vec2(190.0, 210.0), 125.0); let l = self.light; self.small(&ctx, p, &m, &v, &l); for q in m.parts(&v) { if q.need == Need::Must { line(p, &q.line.points(), &to, 2.0 * k, see(INK, 0.6), 1.0); } } }
                if self.mirror { dashed(p, &[vec2(600.0, 20.0), vec2(600.0, 780.0)], &to, 1.4, see(BLUE, 0.8)); }
            }
        }
        // The hand's own strokes.
        let done = self.phase == Phase::Done && self.judged();
        let u = if done { motion::soft(self.clock / 0.7) } else { 0.0 };
        if done && let Some(v) = &self.verdict && !self.page.pour.is_empty() && self.clock > 0.8 {
            let _ = v; let r: Vec<&Stroke> = self.strokes.iter().collect(); let (cells, leak) = pour(&r, self.page.pour[0], PAGE);
            let far = (self.clock - 0.8) * if leak { 130.0 } else { 90.0 }; let mut m = egui::Mesh::default(); let c = see(if leak { RED } else { BLUE }, 0.32);
            for [x, y, d] in cells { if d < far { let q = [vec2(x, y), vec2(x + 5.0, y), vec2(x + 5.0, y + 5.0), vec2(x, y + 5.0)].map(&to); let i = m.vertices.len() as u32; for z in q { m.colored_vertex(z, c); } m.add_triangle(i, i + 1, i + 2); m.add_triangle(i, i + 2, i + 3); } }
            p.add(egui::Shape::mesh(m));
        }
        for (i, st) in self.strokes.iter().enumerate().filter(|s| s.1.paint.is_none() && !matches!(self.page.aims.first(), Some(Aim::Pick(..)))) { let c = if self.phase == Phase::Guess { if self.guess == Some(i) { INK } else { see(INK, 0.55) } } else { see(INK, 1.0 - 0.35 * u) }; stroke(p, st, &to, k, c); }
        self.ring(p, &to, k);
        if let Some(st) = self.now.as_ref().filter(|s| s.paint.is_none()) { stroke(p, st, &to, k, INK); if self.mirror { let mut t = st.clone(); for d in &mut t.dots { d.p.x = PAGE.x - d.p.x; } stroke(p, &t, &to, k, INK); } }
        if done { for (i, a) in self.page.aims.iter().enumerate() { if let (Aim::Find(q, ..), Some(o)) = (a, self.owner[i]) { let d = self.strokes[o].dots[0].p; line(p, &[*q, d], &to, 1.8 * k, see(RED, 0.8), motion::soft(self.clock / 0.6)); p.circle_stroke(to(*q), 8.0 * k, egui::Stroke::new(2.2, BLUE)); } } }
        if done { for a in &self.page.aims { if let Aim::Pick(a, z, ..) = a { let u = motion::soft((self.clock - 0.2) / 0.5); p.rect_stroke(Rect::from_min_max(to(*a), to(*z)).expand(3.0 * k), 10.0 * k, egui::Stroke::new(5.0 * k, see(BLUE, u)), egui::StrokeKind::Outside); } } }
        for (i, a) in self.page.aims.iter().enumerate() { if let (Aim::Pick(..), Some(o)) = (a, self.owner[i]) { let q = to(self.strokes[o].dots[0].p); p.circle_filled(q, 11.0 * k, PAPER); p.circle_filled(q, 8.0 * k, if done && !self.looks[i].as_ref().is_some_and(|l| l.good()) { RED } else { INK }); } }
        for (i, a) in self.page.aims.iter().enumerate() { if let (Aim::Find(..), Some(o)) = (a, self.owner[i]) { dot(p, to(self.strokes[o].dots[0].p), 6.0 * k, INK); } }
        // Tapped points show where they landed.
        if matches!(self.page.aims.first(), Some(Aim::Tap(_))) { for (i, a) in self.page.aims.iter().enumerate() { if let (Aim::Tap(q), Some(o)) = (a, self.owner[i]) { let d = self.strokes[o].dots[0].p; line(p, &[*q, d], &to, 1.5 * k, see(RED, 0.7), 1.0); p.circle_stroke(to(*q), 6.0 * k, egui::Stroke::new(1.4, BLUE)); dot(p, to(d), 3.4 * k, INK); } } }
        if done && let Some(v) = &self.verdict {
            for l in &v.wrong { line(p, &l.points(), &to, 5.2 * k, see(RED, 0.92), motion::soft((self.clock - 0.5) / 0.6)); }
            for l in &v.right { line(p, &l.points(), &to, 2.8 * k, see(BLUE, 0.9), motion::soft((self.clock - 0.15) / 0.8)); }
            if let Some(g) = self.guess && let Some(b) = self.best() { let way = self.strokes[b].way(); let m = to(way[way.len() / 2]); let ok = g == b; let r = 15.0; p.circle_filled(m, r, if ok { Color32::from_rgb(42, 130, 66) } else { BLUE }); icons::CHECK.paint(p, m, 17.0, true, Color32::WHITE); }
        }
    }
    /// The drawing as small as it will be in the game, on dark and on light ground.
    fn mini(&mut self, u: &mut Ui, side: f32, wide: bool) {
        let n = self.strokes.len(); let stamp = u64::MAX - n as u64 * 3; let now = u.input(|i| i.time); if n > 0 && self.films.first().is_none_or(|f| f.0 != stamp && now - self.sat > 0.4) && let Some((w, h, px)) = super::ink::picture(&self.strokes, self.sheet(), side as u32 * 2, super::ink::Only::All) { self.sat = now; let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px); match self.films.first_mut() { Some(f) => { f.0 = stamp; f.1.set(img, egui::TextureOptions::LINEAR); } None => { let t = u.ctx().load_texture("mini", img, egui::TextureOptions::LINEAR); self.films.push((stamp, t)); } } }
        let room = if wide { 28.0 } else { 8.0 }; if wide { u.add_space(6.0); u.label(egui::RichText::new(say2("In the game it is this small:", "Trong game nó chỉ nhỏ chừng này:")).font(font(12.5)).color(theme().dim)); }
        let (r, _) = u.allocate_exact_size(ev(u.available_width(), side + room), egui::Sense::hover()); for (i, c) in [Color32::from_rgb(58, 62, 70), Color32::from_rgb(196, 206, 176)].into_iter().enumerate() { let b = Rect::from_min_size(r.min + ev(i as f32 * (side + room + 8.0), 0.0), egui::Vec2::splat(side + room)); u.painter().rect_filled(b, 8.0, c); if n > 0 && let Some((_, t)) = self.films.first() { let z = t.resolution_vec2(); let z = z * (side / z.max_elem()); u.painter().image(t.id(), Rect::from_center_size(b.center(), z), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); } }
    }
    /// A small model in the corner of a free page.
    fn small(&mut self, ctx: &egui::Context, p: &egui::Painter, m: &Model, v: &View, l: &Light) { self.model(ctx, p, m, v, l, 1.0, 1.0, 99); }
    /// What a page shows of a room or a street, with the height of the eyes and the points where lines meet.
    fn scenery(&self, p: &egui::Painter, to: &dyn Fn(Vec2) -> Pos2, k: f32) {
        let s = &self.page.set;
        flats(p, &s.flats, to, k);
        if let Some((y, a, b)) = s.level { dashed(p, &[vec2(a, y), vec2(b, y)], to, 1.5, see(BLUE, 0.8)); let right = b > 1100.0; if b - a > 500.0 { p.text(to(vec2(if right { 1186.0 } else { b }, y - if s.vps.iter().any(|v| v.x > 1080.0) { 26.0 } else { 13.0 })), egui::Align2::RIGHT_CENTER, say2("eye level", "tầm mắt"), font((13.0 * k).clamp(10.0, 15.0)), see(BLUE, 0.95)); } }
        for v in &s.vps { let c = to(*v); p.circle_filled(c, 5.0 * k, PAPER); p.circle_stroke(c, 5.5 * k, egui::Stroke::new(2.4 * k, BLUE)); dot(p, c, 1.8 * k, BLUE); }
        if self.phase == Phase::Done { let u = motion::soft((self.clock - 0.9) / 0.9); for l in &s.after { if l.len() == 2 { let e = l[0].lerp(l[1], u); if u > 0.02 { dashed(p, &[l[0], e], to, 1.4, see(BLUE, 0.6)); } } else { line(p, l, to, 2.0 * k, see(BLUE, 0.55), u); } } }
    }
    fn best(&self) -> Option<usize> { self.looks.iter().zip(&self.owner).filter_map(|(l, o)| Some((l.as_ref()?.miss, (*o)?))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1) }
    fn play(&mut self, p: &egui::Painter, to: &dyn Fn(Vec2) -> Pos2, k: f32) {
        let t = self.clock;
        let mut hand_at: Option<(Vec2, f32)> = None;
        for (i, m) in self.moves.iter().enumerate() {
            let z = t - m.begin;
            if z < 0.0 { if hand_at.is_none() && i == 0 { hand_at = Some((m.way[0], 1.0)); } break; }
            let e = |u: f32| { let v = even(&m.way, 121); let k = u.clamp(0.0, 1.0) * 120.0; v[k as usize].lerp(v[(k as usize + 1).min(120)], k.fract()) };
            if z < m.hover { let from = if i > 0 { *self.moves[i - 1].way.last().unwrap() } else { m.way[0] }; let c = (m.hover * 0.28).min(0.3); hand_at = Some((if z < c { from.lerp(m.way[0], scenes::hand(z / c)) } else { let u = (z - c) / (m.hover - c); e(scenes::hand(if u < 0.5 { u * 2.0 } else { 2.0 - u * 2.0 }) * if m.soft { 0.0 } else { 1.0 }) }, 1.0)); if !m.soft { dashed(p, &m.way, to, 1.4, see(BLUE, 0.7)); } }
            else { let u = scenes::hand((z - m.hover) / m.draw); line(p, &m.way, to, if m.soft { 2.6 } else { 5.4 } * k, if m.soft { see(BLUE, 0.75) } else { INK }, u); if u < 1.0 || i + 1 == self.moves.len() { hand_at = Some((e(u), if u >= 1.0 { 1.0 } else { 0.0 })); } }
        }
        if let Some((q, up)) = hand_at { pen(p, to(q), up, 1.0); }
        if t > self.demo_long() { self.playing = false; }
    }

    /// The words beside the page.
    fn coach(&mut self, ui: &mut Ui, r: Rect, s: &mut Store, wish: &mut Option<Wish>) {
        let t = theme();
        let step = self.steps[self.step].clone();
        let mut u = ui.new_child(egui::UiBuilder::new().id_salt("coach").max_rect(r.shrink2(ev(20.0, 18.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        // In short colour exercises, keep the instructions scrollable above the fixed
        // tools. This reserves the minimum controls even for long localized text.
        let reserve = match (&step, self.phase) {
            (_, _) if self.finished => 56.0,
            (Step::Free { .. }, Phase::Done) => 148.0,
            (_, Phase::Draw) if self.easel.is_some() => {
                let e = self.easel.as_ref().unwrap();
                if r.height() < 640.0 && matches!(step, Step::Free { .. })
                    && plan().lessons.get(self.id).and_then(|l| super::references::for_lesson(l.id)).is_some() {
                    e.compact_coach_reserve(u.available_width())
                } else {
                let cols = if e.mix || e.pal.len() > 10 { 8 } else { e.pal.len().max(1) };
                let rows = e.pal.len().div_ceil(cols) as f32;
                106.0 + rows * 42.0 + if e.mix { 72.0 } else if matches!(step, Step::Free { .. }) { 42.0 } else { 0.0 }
                }
            }
            (_, Phase::Show) if !self.moves.is_empty() || self.easel_long() > 0.0 => 156.0,
            (Step::Drill { .. }, Phase::Done) => 100.0,
            (_, Phase::Draw) => 95.0,
            _ => 64.0,
        };
        let words_id = ("course-coach-words", self.id, self.step);
        let mut words = |u: &mut Ui| {
        u.spacing_mut().item_spacing = ev(8.0, 10.0);
        // Where one is in the lesson.
        let n = self.steps.len(); let w = u.available_width();
        if self.practice.is_none() { let (b, _) = u.allocate_exact_size(ev(w, 4.0), egui::Sense::hover()); let g = 3.0; let z = (w - g * (n as f32 - 1.0)) / n as f32; for i in 0..n { let k = motion::ease(u.ctx(), egui::Id::unique(("step", self.id, i)), i < self.step || self.finished, 0.3); let q = Rect::from_min_size(pos2(b.left() + i as f32 * (z + g), b.top()), ev(z, 4.0)); u.painter().rect_filled(q, 2.0, if i == self.step && !self.finished { t.dim } else { t.raised.lerp_to_gamma(t.on, k) }); } }
        u.horizontal(|u| { if small(u, icons::LEFT, false, say2("All lessons\nEsc", "Tất cả bài học\nEsc")).clicked() { self.over = Some(Over::Home); } let l = plan().lessons.get(self.id).map_or(name_of(self.practice.as_deref().unwrap_or("line")), |l| l.name.s()); u.add(egui::Label::new(egui::RichText::new(l).font(font(12.5)).color(t.dim)).truncate()); });
        u.add_space(6.0);
        let id = egui::Id::unique(("words", self.id, self.step, self.phase as u8, self.finished, self.round));
        let k = motion::enter(u.ctx(), id, 0.0, 0.28); u.set_opacity(k);
        let head = |u: &mut Ui, x: &str| { u.label(egui::RichText::new(x).font(bold(19.0))); };
        let body = |u: &mut Ui, x: &str| { u.add(egui::Label::new(egui::RichText::new(x).font(font(14.5)).color(t.text.lerp_to_gamma(t.dim, 0.25)).line_height(Some(21.0)))); };
        if self.finished {
            let l = &plan().lessons[self.id]; head(u, say2("Lesson done", "Xong bài"));
            body(u, l.goal.s());
            note(u, say2("Well done for today. Look at your drawing once more and choose one thing to do better next time.", "Hôm nay vậy là tốt rồi. Nhìn lại hình vẽ một lần và chọn một chỗ để lần sau làm tốt hơn."));
            let (needed, missing) = s.review_summary(l.id);
            if needed + missing > 0 {
                body(u, &format!("{} {needed}  ·  {} {missing}", say2("Revisit:", "Cần luyện lại:"), say2("Not answered:", "Chưa trả lời:")));
            }
        }
        else { match &step {
            Step::Learn { text, .. } => { head(u, say2("See how it works", "Hiểu trước đã")); body(u, text.s()); }
            Step::Key { key, text } => {
                let q = KEYS.iter().find(|q| q.0 == *key).unwrap();
                head(u, q.3.s()); body(u, text.s()); u.add_space(4.0);
                let known = s.p.keys.get(*key).is_some_and(|k| k.sure > 0); let done = self.pressed(key);
                // Someone who has learnt it is asked first and told only when it takes long.
                let tell = !known || done || self.clock > 6.0; self.clock += u.input(|i| i.stable_dt).min(0.1); if !tell { u.ctx().request_repaint_after_secs(0.3); }
                if tell { u.horizontal_wrapped(|u| for (i, c) in q.1.split(['+', '/']).enumerate() { if i > 0 { u.label(egui::RichText::new(if q.1.contains('/') { say2("then", "rồi") } else { "+" }).color(t.dim)); } cap(u, match c { "drag" => say2("drag", "kéo"), "wheel" => say2("wheel", "con lăn"), c => c }, done); }); }
                if done { u.add_space(4.0); u.horizontal(|u| { let (r, _) = u.allocate_exact_size(ev(18.0, 18.0), egui::Sense::hover()); icons::CHECK.paint(u.painter(), r.center(), 17.0, true, t.good); u.label(egui::RichText::new(say2("That's it. It works the same when you paint.", "Đúng rồi. Lúc tô tranh cũng dùng y vậy.")).color(t.good)); }); }
                if *key == "grid" { note(u, say2("P shows or hides the grid here. When you paint, P opens the perspective helper.", "Ở đây P bật tắt lưới. Khi tô tranh, P mở công cụ dóng phối cảnh.")); }
            }
            Step::Free { text, ask, with } => {
                if self.phase == Phase::Draw { head(u, say2("Your own drawing", "Vẽ của bạn")); body(u, text.s()); if r.height() > 640.0 { note(u, say2("Nobody judges this one. Your drawing is kept in Progress.", "Bài này không ai chấm. Hình vẽ được giữ trong Tiến bộ.")); } if with.on("poses") { note(u, &format!("{} {} {}", say2("Each pose stays for", "Mỗi dáng hiện trong"), with.num("poses", 60.0), say2("seconds. The clock starts with your first stroke.", "giây. Đồng hồ chạy từ nét đầu tiên của bạn."))); } if let Some(n) = with.get("mini") { self.mini(u, n.parse().unwrap_or(32.0), r.height() > 640.0); } self.reference_ui(u, r.height() < 640.0); }
                else { head(u, say2("Look at it yourself", "Tự soi lại")); body(u, say2("Lean back and look at it small. Then answer honestly.", "Ngồi lùi ra, nhìn nó nhỏ lại. Rồi trả lời thật lòng.")); let mut a = self.asked.clone(); for (i, q) in ask.iter().enumerate() { u.add_space(2.0); u.label(egui::RichText::new(q.s()).font(font(14.0))); let mut v = a[i]; let review_width = u.available_width().min(240.0); if pick(u, &mut v, &[(Some(true), say2("Yes", "Có")), (Some(false), say2("Not yet", "Chưa"))], review_width) { a[i] = v; } } self.asked = a; if self.asked.contains(&Some(false)) { note(u, say2("Good that you see it. Seeing it is the first half of fixing it. Draw that one spot again beside the first.", "Nhận ra được là tốt. Thấy lỗi là đã sửa được một nửa. Vẽ lại đúng chỗ đó bên cạnh hình đầu.")); } self.reference_ui(u, r.height() < 640.0); }
            }
            Step::Drill { kind, with, text } => match self.phase {
                Phase::Show => { head(u, say2("Watch", "Xem mẫu")); let m = self.moves.iter().rev().find(|m| m.begin <= self.clock).or(self.moves.first()); body(u, m.map_or(if self.easel.is_some() { say2("The darkest places first, then the middle, the light ones last.", "Chỗ tối nhất trước, rồi tới phần vừa, chỗ sáng để sau cùng.") } else { "" }, |m| m.say)); }
                Phase::Draw | Phase::Guess if self.phase == Phase::Draw => {
                    head(u, if self.redo { say2("Once more, only these", "Vẽ lại đúng mấy nét này") } else { match drills::help(with) { 0 => say2("Draw over the blue", "Vẽ đè lên nét xanh"), 1 => say2("From mark to mark", "Đi theo các mốc"), _ => say2("On your own", "Tự vẽ") } });
                    if self.extra { note(u, say2("One more page for this, it's worth it.", "Thêm một trang cho phần này, đáng công lắm.")); }
                    body(u, text.s());
                    if self.page.form.as_ref().is_some_and(|f| f.turn) && self.strokes.is_empty() { note(u, say2("You can turn the model first: drag it.", "Bạn có thể xoay mẫu trước: kéo nó.")); }
                    if !self.page.aims.is_empty() { u.add_space(2.0); let d = self.owner.iter().filter(|o| o.is_some()).count(); u.label(egui::RichText::new(format!("{d} / {}", self.owner.len())).font(bold(15.0)).color(t.dim)); }
                    if *kind == "weight" && self.strokes.iter().any(|s| s.mouse) { note(u, say2("This needs the pen: a mouse has no pressure.", "Bài này cần bút: chuột không có lực nhấn.")); }
                }
                Phase::Guess => { head(u, say2("You first", "Bạn chấm trước")); body(u, say2("Which one is your best? Tap it.", "Nét nào của bạn tốt nhất? Bấm vào nét đó.")); }
                _ => if let Some(v) = self.verdict.clone() {
                    let (a, c) = match v.level { Level::Good => (say2("Good", "Đạt"), t.good), Level::Near => (say2("Nearly there", "Gần được rồi"), t.text), Level::Off => if v.fault == Some(Fault::Unread) { (say2("Compare it", "Tự so nhé"), t.text) } else { (say2("Not yet", "Chưa được"), t.bad) } };
                    u.label(egui::RichText::new(a).font(bold(24.0)).color(c));
                    if self.easel.is_some() && self.page.task.as_ref().is_some_and(|t| t.pick || t.answer.is_some()) { u.label(egui::RichText::new(format!("{} {}%", say2("Right tones:", "Tông đúng:"), v.good)).font(font(13.5)).color(t.dim)); } else if self.easel.is_some() { u.label(egui::RichText::new(format!("{} {} / {}", say2("Right patches:", "Số ô đúng:"), v.good, v.all)).font(font(13.5)).color(t.dim)); } else if v.all > 1 { u.label(egui::RichText::new(format!("{} {} / {}", if self.page.form.is_some() { say2("Lines that are right:", "Số nét đúng:") } else if matches!(self.page.aims.first(), Some(Aim::Pick(..) | Aim::Find(..) | Aim::Tap(_))) { say2("Right:", "Đúng:") } else { say2("Good strokes:", "Số nét đạt:") }, v.good, v.all)).font(font(13.5)).color(t.dim)); }
                    if let Some(f) = v.fault { let (x, y) = words(f); let y = self.page.why.filter(|_| f == Fault::Choice).map_or(y, |w| w.s().into()); u.add_space(4.0); let g = egui::Frame::new().fill(t.raised).corner_radius(12).inner_margin(14); g.show(u, |u| { u.set_width(u.available_width()); u.label(egui::RichText::new(x).font(bold(14.5))); u.add_space(2.0); u.add(egui::Label::new(egui::RichText::new(y).font(font(14.0)).line_height(Some(20.0)))); }); }
                    if let (Some(g), Some(b)) = (self.guess, self.best()) { note(u, if g == b { say2("You picked the same one as I did. Your eye is right.", "Bạn chọn trùng với mình. Mắt bạn nhìn đúng rồi.") } else { say2("I measured the marked one as the steadiest.", "Mình đo thì nét được đánh dấu là đều nhất.") }); }
                    if *kind != "ramp" && let Some(b) = self.before && v.miss < b * 0.75 && v.level != Level::Off { note(u, &format!("{} {:.0}%.", say2("Compared with your first days, your misses are smaller by", "So với những lần đầu, chỗ lệch đã giảm"), (1.0 - v.miss / b) * 100.0)); }
                    if !v.right.is_empty() || !v.wrong.is_empty() { u.add_space(2.0); u.horizontal(|u| { for (c, x) in [(BLUE, say2("how it should be", "đúng ra là")), (RED, say2("look here", "xem chỗ này"))] { let (r, _) = u.allocate_exact_size(ev(16.0, 14.0), egui::Sense::hover()); u.painter().hline(r.x_range(), r.center().y, egui::Stroke::new(3.0, c)); u.label(egui::RichText::new(x).font(font(12.0)).color(t.dim)); } }); }
                },
            },
        } }
        };
        let h = (u.available_height() - reserve).max(48.0);
        egui::ScrollArea::vertical().id_salt(words_id).max_height(h).auto_shrink([false, true]).show(&mut u, |u| words(u));
        // Buttons stay at the bottom.
        let mut d = ui.new_child(egui::UiBuilder::new().id_salt("go").max_rect(r.shrink2(ev(20.0, 18.0))).layout(egui::Layout::bottom_up(egui::Align::Min)));
        d.spacing_mut().item_spacing = ev(8.0, 8.0); let w = d.available_width();
        let done = self.phase == Phase::Done;
        let bad = done && self.judged() && !self.redo && self.verdict.as_ref().is_some_and(|v| v.level != Level::Good && v.fault != Some(Fault::Unread));
        let (name, on) = if self.finished { (if next_in_track(self.id).is_some() { say2("Next lesson", "Bài tiếp theo") } else { say2("Finish", "Kết thúc") }, true) } else { match (&step, self.phase) { (Step::Drill { .. }, Phase::Show) => (say2("My turn", "Tới lượt mình"), true), (Step::Drill { .. }, Phase::Draw) => (say2("Check it", "Xem kết quả"), self.ready()), (Step::Drill { .. }, Phase::Guess) => (say2("Show me", "Cho mình xem"), true), (Step::Key { key, .. }, _) if !self.pressed(key) => (say2("Skip", "Bỏ qua"), true), (Step::Free { .. }, Phase::Draw) => (say2("I'm done", "Vẽ xong"), self.strokes.len() > 1), (Step::Free { .. }, Phase::Done) => (if self.asked.iter().all(Option::is_some) { say2("Done", "Xong") } else { say2("Continue", "Tiếp") }, true), _ => (say2("Next", "Tiếp"), true) } };
        let mut go = false;
        d.add_enabled_ui(on, |d| if crate::ui::widgets::shortcut(button_w(d, None, name, !bad, Some(w)),name,"Enter").clicked() { go = true; });
        if bad && button_w(&mut d, Some(icons::RESET), say2("Draw it once more", "Vẽ lại một lần"), true, Some(w)).clicked() { self.again(); return; }
        let mut z = self.phase == Phase::Show && !self.finished;
        if z && button_w(&mut d, Some(icons::RESET), say2("Play again", "Xem lại"), false, Some(w)).clicked() { self.clock = 0.0; self.playing = true; }
        if self.phase == Phase::Show && (!self.moves.is_empty() || self.easel_long() > 0.0) && !self.finished { let mut v = self.slow; if pick(&mut d, &mut v, &[(false, say2("Normal", "Bình thường")), (true, say2("Slow", "Chậm"))], w) { self.slow = v; } let long = self.demo_long(); let mut c = self.clock.min(long); if slide(&mut d, &mut c, Slide { name: "", min: 0.0, max: long, curve: false, show: &|_| String::new() }, w).changed() { self.clock = c; self.playing = false; z = true; } }
        let _ = z;
        if matches!(step, Step::Free { .. }) && done && !self.finished {
            let painted = self.sheet().is_some_and(|q| !q.is_empty()); let shot = |o: super::ink::Only| super::ink::picture(&self.strokes, self.sheet(), 1024, o);
            if button_w(&mut d, Some(icons::PALETTE), say2("Colour it in Smock", "Tô màu trong Smock"), false, Some(w)).clicked() { use super::ink::Only; if let Some((a, b, c)) = shot(Only::Ink) { *wish = Some(Wish::Paint(a, b, c, painted.then(|| shot(Only::Paint)).flatten().map(|p| p.2))); } go = true; }
            if button_w(&mut d, Some(icons::EXPORT), say2("Save as picture…", "Lưu thành ảnh…"), false, Some(w)).clicked() { if let Some((a, b, c)) = shot(super::ink::Only::All) { *wish = Some(Wish::Save(a, b, c)); } }
        }
        if self.phase == Phase::Draw && !self.finished && self.easel.is_some() { let under = u.min_rect().bottom(); self.easel_ui(&mut d, w, under, s); }
        else if self.phase == Phase::Draw && !self.finished && !matches!(step, Step::Key { .. }) { d.add_space(4.0); d.allocate_ui_with_layout(ev(w, 32.0), egui::Layout::left_to_right(egui::Align::Center), |d| { d.spacing_mut().item_spacing.x = 4.0; if d.add_enabled_ui(!self.strokes.is_empty(), |d| tool(d, icons::UNDO, false, 32.0, &format!("{}\nCtrl+Z", say2("Undo", "Hoàn tác")))).inner.clicked() { self.key(Act::Undo, s); } if self.page.aims.is_empty() { if tool(d, icons::BRUSH, !self.rub, 32.0, &format!("{}\nB", say2("Pen", "Bút"))).clicked() { self.rub = false; } if tool(d, icons::ERASER, self.rub, 32.0, &format!("{}\nE", say2("Eraser", "Tẩy"))).clicked() { self.rub = true; } } if matches!(&step, Step::Free { with, .. } if with.on("grid")) && tool(d, icons::PERSPECTIVE, self.grid, 32.0, &format!("{}\nP", say2("Perspective lines", "Lưới phối cảnh"))).clicked() { self.grid = !self.grid; } if matches!(step, Step::Free { .. }) && tool(d, icons::MIRROR, self.mirror, 32.0, &format!("{}\nH", say2("Symmetry", "Đối xứng"))).clicked() { self.mirror = !self.mirror; } }); }
        if go { self.next(s); }
    }
    fn reference_ui(&mut self, ui: &mut Ui, compact: bool) {
        let Some(reference) = plan().lessons.get(self.id).and_then(|l| super::references::for_lesson(l.id)) else { return };
        let t = theme();
        ui.add_space(2.0);
        let attribution = format!("{}\n{} · {}\n{}", reference.title, reference.credit, reference.license,
            say2("Made smaller for use without the internet.", "Đã thu nhỏ để dùng không cần mạng."));
        let toggle = |ui: &mut Ui, visible| button(ui, Some(if visible {icons::EYE_OFF} else {icons::EYE}),
            if visible { say2("Hide reference", "Ẩn mẫu") } else { say2("Show reference", "Hiện mẫu") }, false).clicked();
        if compact {
            // Keep the source and the license ahead of the picture. An overflowing
            // instructional paragraph can scroll; no wrapped credit is cut in half.
            ui.horizontal_wrapped(|ui| {
                if toggle(ui, self.reference_visible) { self.reference_visible = !self.reference_visible; }
                ui.hyperlink_to(say2("Source", "Nguồn"), reference.source).on_hover_text(&attribution);
            });
            ui.horizontal_wrapped(|ui| {
                let credit = match reference.id {
                    "cups" => "Vikidim · CC0 1.0",
                    "corridor" => "Paul The Writer · CC0 1.0",
                    "still-life" => "Paul Gauguin · Public domain",
                    "palm" => "ESEMES",
                    _ => reference.credit,
                };
                ui.add(egui::Label::new(egui::RichText::new(credit).font(font(10.5)).color(t.dim)).truncate()).on_hover_text(&attribution);
                if reference.license == "CC BY 3.0" {
                    ui.hyperlink_to("CC BY 3.0", "https://creativecommons.org/licenses/by/3.0/").on_hover_text(&attribution);
                }
            });
        } else if toggle(ui, self.reference_visible) { self.reference_visible = !self.reference_visible; }
        if self.reference_visible && !self.reference_tried {
            self.reference_tried = true;
            self.reference = super::references::texture(ui.ctx(), reference);
        }
        let w = ui.available_width().min(280.0);
        let (r, _) = ui.allocate_exact_size(ev(w, if compact { 90.0 } else { 148.0 }), egui::Sense::hover());
        ui.painter().rect_filled(r, 8.0, t.raised);
        if self.reference_visible {
            if let Some(tex) = &self.reference {
                let size = tex.resolution_vec2();
                let k = (r.width() / size.x).min(r.height() / size.y);
                let q = Rect::from_center_size(r.center(), size * k);
                ui.painter().image(tex.id(), q, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            } else { ui.painter().text(r.center(), Align2::CENTER_CENTER, say2("Use a picture of your own", "Dùng ảnh của bạn"), font(12.0), t.dim); }
        } else { ui.painter().text(r.center(), Align2::CENTER_CENTER, say2("Draw from memory", "Vẽ theo trí nhớ"), font(12.0), t.dim); }
        if !compact {
            ui.add(egui::Label::new(egui::RichText::new(format!("{} · {}", reference.credit, reference.license)).font(font(10.5)).color(t.dim)).wrap()).on_hover_text(&attribution);
            ui.hyperlink_to(say2("Source / full image", "Nguồn / ảnh đầy đủ"), reference.source).on_hover_text(&attribution);
            if reference.license == "CC BY 3.0" { ui.hyperlink_to("CC BY 3.0", "https://creativecommons.org/licenses/by/3.0/").on_hover_text(&attribution); }
        }
    }
    fn end(&mut self, ui: &Ui, p: &egui::Painter, s: &Store) {
        let me = self.rect; let k = self.scale(); let c = me.center();
        let track = plan().lessons[self.id].track(); let n = plan().lessons.iter().filter(|l| l.track() == track && s.p.done.contains_key(l.id)).count(); let all = plan().lessons.iter().filter(|l| l.track() == track && !l.steps.is_empty()).count();
        let u = motion::enter(ui.ctx(), egui::Id::unique(("end", self.id)), 0.1, 1.4);
        let (v, h) = art::drawing(plan().lessons[self.id].art); let to = |q: Vec2| c + ev(q.x - 50.0, q.y - 56.0) * 4.2 * k; let m = v.len() as f32;
        for (i, l) in v.iter().enumerate() { line(p, l, &to, 4.0 * k, if i < h { see(BLUE, 0.6) } else { INK }, motion::soft(u * m - i as f32 * 0.8)); }
        p.text(c + ev(0.0, 270.0 * k), Align2::CENTER_CENTER, format!("{n} / {all}"), bold(26.0 * k.max(0.7)), INK);
    }
}
fn cap(ui: &mut Ui, x: &str, done: bool) { let t = theme(); let g = ui.painter().layout_no_wrap(x.into(), bold(15.0), t.text); let (r, _) = ui.allocate_exact_size(ev(g.size().x + 24.0, 38.0), egui::Sense::hover()); let d = if done { 3.0 } else { 0.0 }; ui.painter().rect_filled(r, 9.0, t.line); ui.painter().rect_filled(Rect::from_min_max(r.min + ev(0.0, d), r.max - ev(0.0, 3.0 - d)), 9.0, if done { t.good.gamma_multiply(0.35) } else { t.hover }); ui.painter().galley(r.center() - g.size() * 0.5 + ev(0.0, d - 1.5), g, t.text); }

/// The shortcuts that are learnt here: name, what to press, what that does, what it is for.
pub const KEYS: &[(&str, &str, &[Act], Two)] = &[
    ("undo", "Ctrl+Z", &[Act::Undo], Two("Take back a stroke", "Bỏ nét vừa vẽ")),
    ("pan", "Space+drag", &[Act::Pan], Two("Move the page", "Dời trang giấy")),
    ("turn", "Shift+Space+drag", &[Act::Turn], Two("Turn the page", "Xoay trang giấy")),
    ("zoom", "wheel", &[Act::Zoom], Two("Closer and farther", "Phóng to, thu nhỏ")),
    ("fit", "0", &[Act::Fit], Two("See the whole page again", "Về nhìn cả trang")),
    ("size", "[/]", &[Act::Smaller, Act::Bigger], Two("Thinner and thicker pen", "Bút nhỏ hơn, to hơn")),
    ("eraser", "E/B", &[Act::Eraser, Act::Brush], Two("Eraser and back to the pen", "Tẩy rồi quay lại bút")),
    ("grid", "P", &[Act::Grid], Two("Perspective lines on and off", "Bật tắt lưới phối cảnh")),
    ("fill", "G", &[Act::Fill], Two("Fill a closed place", "Đổ màu vào chỗ khép kín")),
    ("blend", "S", &[Act::Blend], Two("Blend two tones", "Hòa hai độ màu")),
    ("pick", "I", &[Act::Pick], Two("Take a colour from the page", "Lấy màu có sẵn trên trang")),
    ("mirror", "H", &[Act::Mirror], Two("Both sides at once", "Vẽ đối xứng hai bên")),
];
#[cfg(test)]
mod tests { use super::*;
    /// Enter does what the button does: with too little on the page neither goes on.
    #[test] fn an_unfinished_page_stays() {
        let mut s = Store { p: Default::default(), dir: std::env::temp_dir().join("smock-course-none"), quiet: true };
        for (i, l) in plan().lessons.iter().enumerate() {
            let mut r = Run::lesson(i, &s); let lead = r.count() - l.steps.len();
            for (j, st) in l.steps.iter().enumerate() {
                if !matches!(st, Step::Free { .. } | Step::Drill { .. }) { continue; }
                r.go(j + lead, &s); if r.phase == Phase::Show { r.next(&mut s); }
                for n in 0..2 { if n == 1 && matches!(st, Step::Drill { .. }) { break; } if n == 1 { r.strokes.push(super::super::sim::SURE.draw(&[vec2(100., 100.), vec2(300., 300.)], &mut Rng::new(1))); } let (a, b) = (r.step, r.strokes.len()); r.next(&mut s); assert!(r.step == a && r.phase == Phase::Draw && r.strokes.len() == b, "{} {j} with {n}", l.id); }
            }
        }
    }
 #[test] fn trails_are_told_apart() { for seed in 0..60 { let mut r = Rng::new(seed); let Some(Step::Drill { kind, with, .. }) = drill_for("trail") else { panic!() }; let p = drills::page(kind, &with, &mut r); for (i, a) in p.aims.iter().enumerate() { let s = super::super::sim::SURE.draw(&a.points(), &mut r); let d: Vec<f32> = p.aims.iter().map(|b| b.far(&s)).collect(); let best = (0..d.len()).min_by(|x, y| d[*x].total_cmp(&d[*y])).unwrap(); assert!(best == i && d[i] < 1.0, "{seed} {i} {d:?} {:?}", look(a, &s, 1.5)); assert!(look(a, &s, 1.5).good(), "{seed} {i} {:?}", look(a, &s, 1.5)); } } } }

#[cfg(test)]
mod hardening_ink_tests {
    use super::*;
    #[test] fn mirror_history_uses_recorded_strokes_and_eraser_undo(){
        let mut s=Store{p:Default::default(),dir:std::path::PathBuf::new(),quiet:true};
        let i=plan().lessons.iter().position(|l|l.id=="tablet").unwrap();
        let mut r=Run::lesson(i,&s);
        let step=plan().lessons[i].steps.iter().position(|s|matches!(s,Step::Free{..})).unwrap();
        let lead=r.count()-plan().lessons[i].steps.len();r.go(step+lead,&s);
        r.rect=Rect::from_min_size(Pos2::ZERO,ev(PAGE.x,PAGE.y));
        let stroke=|r:&mut Run,s:&Store,y:f32|{
            let a=r.to(vec2(100.,y));let b=r.to(vec2(220.,y));r.press(a,0,0.5,true,1.,5.);r.moved(b,0.5,1.1);r.release(s);
        };
        stroke(&mut r,&s,100.);stroke(&mut r,&s,180.);assert_eq!(r.strokes.len(),2);
        r.key(Act::Mirror,&mut s);r.key(Act::Undo,&mut s);assert_eq!(r.strokes.len(),1);
        stroke(&mut r,&s,240.);assert_eq!(r.strokes.len(),3);
        r.key(Act::Mirror,&mut s);r.key(Act::Undo,&mut s);assert_eq!(r.strokes.len(),1);
        let p=r.to(vec2(150.,100.));r.press(p,2,0.5,true,2.,5.);r.release(&s);assert!(r.strokes.is_empty());
        r.key(Act::Undo,&mut s);assert_eq!(r.strokes.len(),1);
    }
}
