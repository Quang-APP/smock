//! The scissors: what stands above the picture, the joints on it, and the small card that names a part.
use super::{icons::*, theme::*, widgets::*, *};
use crate::studio::{Studio, cut::Doubt};
use egui::{Color32, Pos2, Sense, Stroke};
use glam::Vec2;

const W: f32 = 248.0;
/// What the parts of a figure are mostly called.
const NAMES: [&str; 14] = ["Head", "Hair", "Face", "Body", "Upper arm", "Lower arm", "Hand", "Upper leg", "Lower leg", "Foot", "Ear", "Tail", "Cape", "Weapon"];
/// These go on underneath what they hang on: the line of the body stays whole, and a round end turns below it.
const UNDER: [&str; 8] = ["Upper arm", "Hand", "Upper leg", "Lower leg", "Foot", "Ear", "Tail", "Cape"];

pub fn options(ui: &mut Ui, st: &mut Studio) {
    let n = st.parts();
    say(ui, if n == 0 { tr("Draw a line all the way around a part, such as an arm") } else { tr("Next part: draw around it. Drag a dot to move a joint") });
    if n > 0 { let on = st.engine.peek.is_some(); if tool(ui, FAINT, on, 32.0, &format!("{}\n{}", tr("See what is behind"), tr("Shows one layer alone, with the places that others hide"))).clicked() { st.look_behind(!on); } }
    let more = tool(ui, DOTS, false, 32.0, tr("More"));
    popup(&more, 262.0, |ui| {
        if item(ui, Some(DOT), tr("Find joints again"), "").on_hover_text(tr("For parts that were drawn on layers of their own")).clicked() { st.find_joints(); ui.close(); }
        if item(ui, Some(LAYERS), tr("Join layers to cut"), "").on_hover_text(tr("Puts the whole drawing on one layer. The originals stay, hidden")).clicked() { st.join_drawing(); ui.close(); }
        if item(ui, Some(ERASER), tr("Remove background"), "").on_hover_text(tr("Takes away the plain color around the drawing")).clicked() { let id = st.engine.state.active; st.remove_paper(id); ui.close(); }
    });
    if shortcut(button(ui, Some(FIGURE), tr("Send to Ply"), n > 0), tr("Send to Ply, to add bones and animate"), "Ctrl+P").clicked() { st.send_to_ply(); }
}

/// A line of words in the middle of the bar's height.
fn say(ui: &mut Ui, text: &str) {
    let g = ui.painter().layout_no_wrap(text.into(), font(12.5), theme().dim);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 32.0), Sense::hover());
    ui.painter().galley(pos2(r.left() + 8.0, r.center().y - g.size().y * 0.5), g, theme().dim);
}
/// One layer alone: stripes where others lie over it, and what that means.
pub fn behind(ctx: &egui::Context, p: &egui::Painter, st: &mut Studio, at: &dyn Fn(Vec2) -> Pos2, area: Rect) {
    st.stripes(ctx);
    let (Some(id), Some((tex, _, _, n))) = (st.engine.peek, st.hidden.clone()) else { return };
    let s = st.size();
    let mut m = egui::Mesh::with_texture(tex.id());
    for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] { m.vertices.push(egui::epaint::Vertex { pos: at(st.from_sheet(glam::vec2(x, y) * s)), uv: pos2(x, y), color: Color32::WHITE }); }
    m.indices = vec![0, 1, 2, 0, 2, 3];
    if !st.engine.stroking() { p.add(m); }
    let name = st.engine.state.index(id).map(|i| st.engine.state.layers[i].name.clone()).unwrap_or_default();
    let mut shut = false;
    egui::Area::new(Id::unique("behind")).order(Order::Middle).pivot(Align2::CENTER_BOTTOM).fixed_pos(pos2(area.center().x, area.bottom() - 16.0)).show(ctx, |ui| card().inner_margin(8).show(ui, |ui| ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        say(ui, &format!("{} “{name}”. {}", tr("Only"), if n > 0 { tr("The stripes were filled in for you. Press B and paint over them where it looks wrong") } else { tr("Nothing of it is hidden") }));
        if button(ui, None, tr("Show all"), true).clicked() { shut = true; }
    })));
    if shut { st.look_behind(false); }
}

/// The joints and how the parts hang together.
pub fn overlay(p: &egui::Painter, st: &Studio, at: &dyn Fn(Vec2) -> Pos2, mouse: Option<Pos2>) {
    let on = |v: Vec2| at(st.from_sheet(v));
    let all = st.joints();
    let (front, back) = super::sheets::Family::Bones.colours(true);
    for (_, j, up) in &all { if let Some(u) = up { let l = [on(*u), on(*j)]; p.line_segment(l, Stroke::new(3.5, Color32::from_black_alpha(90))); p.line_segment(l, Stroke::new(1.75, front)); } }
    let held = if let crate::studio::hand::Drag::Joint { id, .. } = st.hand.drag { Some(id) } else { None };
    let near = held.or_else(|| mouse.and_then(|_| st.hand.at).and_then(|a| st.joint_at(a)));
    for (id, j, up) in &all {
        let c = on(*j);
        let k = motion::ease(p.ctx(), Id::unique(("joint", *id)), near == Some(*id), 0.12);
        let r = if up.is_some() { 5.5 } else { 7.0 } + 2.0 * k;
        p.circle(c, r, front, Stroke::new(1.75, Color32::WHITE));
        p.circle_filled(c, r * 0.36, back);
        p.circle_stroke(c, r + 1.4, Stroke::new(1.0, Color32::from_black_alpha(150)));
        if k > 0.02 && let Some(i) = st.engine.state.index(*id) {
            let t = theme();
            let g = p.layout_no_wrap(st.engine.state.layers[i].name.clone(), bold(12.0), t.text.gamma_multiply(k));
            let b = Rect::from_center_size(c - vec2(0.0, 26.0), g.size() + vec2(16.0, 8.0));
            p.rect_filled(b, 8.0, t.panel.gamma_multiply(k));
            p.galley(b.center() - g.size() * 0.5, g, t.text);
        }
    }
}

/// The card beside a part that was just cut, or the question before it.
pub fn show(ctx: &egui::Context, st: &mut Studio, full: Rect) {
    if st.cutting.is_some() && !st.cutting_now() { st.cutting = None; }
    if st.hand.busy() { return; }
    if st.cut_ask.is_some() { return ask(ctx, st, full); }
    let Some(c) = &st.cutting else { return };
    let (at, born) = (c.at, c.born);
    let (mut name, mut side, mut front, mut reach, far) = (c.name.clone(), c.side, c.front, c.reach, c.far);
    let mut chose = c.chose;
    let mut again = false;
    let mut done = false;
    let mut undo = false;
    let mut look = false;
    card_at(ctx, "cutting", at, born, full, |ui| {
        ui.horizontal(|ui| {
            title(ui, tr("What is this part?"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if small(ui, X, false, &format!("{}\nEsc", tr("Close"))).clicked() { done = true; });
        });
        let t = theme();
        let r = egui::Frame::new().fill(t.raised).corner_radius(9).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| ui.add(egui::TextEdit::singleline(&mut name).desired_width(W - 20.0).font(font(13.5)).frame(egui::Frame::NONE).char_limit(40)));
        if r.inner.changed() { again = true; }
        if r.inner.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { done = true; }
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
            ui.horizontal_wrapped(|ui| { ui.set_max_width(W); for n in NAMES { if chip(ui, tr_part(n), name == tr_part(n)).clicked() { name = tr_part(n).into(); again = true; if !chose && front == UNDER.contains(&n) { front = !front; reach = -1.0; } } } });
        });
        ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 8.0; let w = (W - 8.0) * 0.5;
            if pick(ui, &mut side, &[(0u8, "–"), (1, tr("Left")), (2, tr("Right"))], w + 14.0) { again = true; }
            if pick(ui, &mut front, &[(true, tr("Front")), (false, tr("Behind"))], w - 14.0) { again = true; chose = true; reach = -1.0; }
        });
        if slide(ui, &mut reach, Slide { name: tr("Hidden edge"), min: 0.0, max: far, curve: false, show: &|v| format!("{v:.0} px") }, W).on_hover_text(tr("How far the drawing goes on underneath, so no gap opens when the part turns")).changed() { again = true; }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if button_w(ui, Some(UNDO), tr("Undo"), false, Some((W - 6.0) * 0.42)).clicked() { undo = true; }
            if button_w(ui, Some(CHECK), tr("Done"), true, Some((W - 6.0) * 0.58)).clicked() { done = true; }
        });
        if item(ui, Some(FAINT), tr("See what is behind"), "").clicked() { look = true; }
    });
    if undo { st.cutting = None; st.undo(); return; }
    if again && let Some(c) = &mut st.cutting { (c.name, c.side, c.front, c.reach, c.chose) = (name, side, front, reach, chose); st.recut(true); }
    if look { let (a, b) = st.cutting.as_ref().map_or((0, true), |c| (c.part, c.front)); if !b { st.pick_layer(a); } st.look_behind(true); }
    if done { st.cutting = None; }
}
fn tr_part(n: &'static str) -> &'static str { tr(n) }
fn chip(ui: &mut Ui, text: &str, on: bool) -> egui::Response {
    let t = theme();
    let g = ui.painter().layout_no_wrap(text.into(), font(12.0), Color32::PLACEHOLDER);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 18.0, 25.0), Sense::click());
    let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let k = motion::ease(ui.ctx(), resp.id.with("on"), on, 0.14);
    ui.painter().rect_filled(r, 12.5, t.raised.lerp_to_gamma(t.hover, h).lerp_to_gamma(t.chosen(), k));
    ui.painter().galley(r.center() - g.size() * 0.5, g, t.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, text));
    resp
}

fn ask(ctx: &egui::Context, st: &mut Studio, full: Rect) {
    let a = st.cut_ask.as_ref().unwrap();
    let (at, born, what, layer) = (a.at, a.born, a.what, a.layer);
    let only = st.engine.state.index(layer).map(|i| st.engine.state.layers[i].name.clone()).unwrap_or_default();
    let mut answer = None;
    card_at(ctx, "cut-ask", at, born, full, |ui| {
        let (head, text, yes, no) = match what {
            Doubt::Layers(n) => (format!("{} {n} {}", tr("This is drawn on"), tr("layers")), tr("Cut them together as one picture? The originals are kept, hidden."), tr("Cut them together").to_string(), format!("{} “{only}”", tr("Only"))),
            Doubt::Paper => (tr("The drawing has a background").to_string(), tr("Parts need nothing around them. Take the plain color away first?"), tr("Remove it and cut").to_string(), tr("Cut as it is").to_string()),
        };
        title(ui, &head);
        ui.add(egui::Label::new(egui::RichText::new(text).font(font(12.5)).color(theme().dim)).wrap());
        if button_w(ui, Some(SCISSORS), &yes, true, Some(W)).clicked() { answer = Some(true); }
        if button_w(ui, None, &no, false, Some(W)).clicked() { answer = Some(false); }
    });
    if let Some(y) = answer { st.cut_answer(y); }
}

/// A card beside a point of the picture, never over the edge of the window.
fn card_at(ctx: &egui::Context, name: &str, at: Vec2, born: std::time::Instant, full: Rect, add: impl FnOnce(&mut Ui)) {
    let k = if motion::calm() { 1.0 } else { let u = (born.elapsed().as_secs_f32() / 0.18).min(1.0); 1.0 - (1.0 - u).powi(3) };
    if k < 1.0 { ctx.request_repaint(); }
    let ppp = ctx.pixels_per_point();
    let id = Id::unique(name);
    let tall = ctx.memory(|m| m.area_rect(id)).map_or(330.0, |r| r.height());
    // At the right edge of the picture, at the height of the pen: out of the way of the drawing.
    let x = (full.right() - SIDE - W - 24.0 - 14.0).max(70.0);
    let top = full.top() + BAR + 64.0;
    let y = (at.y / ppp - tall * 0.5).clamp(top, (full.bottom() - tall - 12.0).max(top));
    egui::Area::new(id).order(Order::Foreground).fixed_pos(pos2(x + 12.0 * (1.0 - k), y).round()).constrain(false).show(ctx, |ui| {
        ui.set_opacity(k);
        card().inner_margin(12).corner_radius(16).show(ui, |ui| { ui.set_width(W); ui.spacing_mut().item_spacing.y = 9.0; add(ui); });
    });
}
