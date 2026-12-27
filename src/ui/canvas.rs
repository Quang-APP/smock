//! Where the picture and the model lie, and the lines drawn over them while something is being moved.
use super::{theme::*, *};
use crate::{engine::doc::Place, studio::{Pane, Studio, Tool, hand::Drag}, vector::Geo};
use egui::{Color32, Pos2, Stroke, StrokeKind};
use glam::Vec2;

pub fn show(ui: &mut Ui, st: &mut Studio, area: Rect) {
    let k = ui.ctx().pixels_per_point();
    let px = |r: Rect| [(r.left() * k).round(), (r.top() * k).round(), (r.width() * k).round(), (r.height() * k).round()];
    let pane = st.pane();
    // The line between the two parts glides to its side when one of them is put away.
    let want = match pane { Pane::Model => 1.0, Pane::Both => st.set.split, Pane::Picture => 0.0 };
    let id = Id::unique("split");
    let drag = Id::unique("divider");
    let fresh = st.sheet_area.is_none() && st.space_area.is_none();
    let split = if fresh || ui.ctx().is_being_dragged(drag) || motion::calm() { ui.ctx().animate_value_with_time(id, want, 0.0) } else { ui.ctx().animate_value_with_time(id, want, 0.16) };
    let x = area.left() + area.width() * split;
    let old = (st.sheet_area, st.space_area);
    st.space_area = (st.has_model() && split > 0.02).then(|| px(Rect::from_min_max(area.min, pos2(x, area.bottom()))));
    st.sheet_area = (split < 0.98).then(|| px(Rect::from_min_max(pos2(x, area.top()), area.max)));
    if old.0.is_none() && old.1.is_none() { st.fit(false); }
    else if let (Some(a), Some(b)) = (old.0, st.sheet_area) {
        // Stay where it was when panels come and go; fit anew when the view itself was resized a lot.
        if a != b { let shift = glam::vec2(a[0] + a[2] * 0.5 - b[0] - b[2] * 0.5, a[1] + a[3] * 0.5 - b[1] - b[3] * 0.5); if (a[2] - b[2]).abs() > 1.0 && st.has_model() { let z = (b[2] / a[2]).min(1.6); st.sheet.pan *= z; st.sheet.zoom *= z; } else if !st.has_model() { st.sheet.pan += shift; } }
    } else if old.0.is_none() && st.sheet_area.is_some() { let mut s = crate::view::Sheet::fit(st.sheet_area.unwrap(), st.size(), 58.0 * k); s.flip = st.sheet.flip; st.sheet = s; }
    if pane == Pane::Both && split > 0.02 && split < 0.98 {
        let r = Rect::from_min_max(pos2(x - 4.0, area.top()), pos2(x + 4.0, area.bottom()));
        let resp = ui.interact(r, drag, egui::Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if resp.dragged() && let Some(p) = resp.interact_pointer_pos() { st.set.split = ((p.x - area.left()) / area.width()).clamp(0.22, 0.78); }
        if resp.double_clicked() { st.set.split = 0.56; }
        let h = motion::ease(ui.ctx(), Id::unique("divider-h"), resp.hovered() || resp.dragged(), 0.14);
        ui.painter().vline(x, area.y_range(), Stroke::new(1.0 + 1.5 * h, theme().line.lerp_to_gamma(theme().dim, h)));
    }
    over(ui, st, area, k);
}

fn over(ui: &mut Ui, st: &mut Studio, area: Rect, k: f32) {
    let p = ui.painter().with_clip_rect(area);
    let at = |v: Vec2| pos2(v.x / k, v.y / k);
    let clip = |a: Option<[f32; 4]>| a.map_or(area, |a| Rect::from_min_size(pos2(a[0] / k, a[1] / k), vec2(a[2] / k, a[3] / k)));
    let sheet = p.with_clip_rect(clip(st.sheet_area));
    // Two strokes, dark under light: seen on every colour.
    let line = |p: &egui::Painter, v: Vec<Pos2>, closed: bool| { let (a, b) = (Stroke::new(3.0, Color32::from_black_alpha(110)), Stroke::new(1.25, Color32::WHITE)); for s in [a, b] { p.add(if closed { egui::Shape::closed_line(v.clone(), s) } else { egui::Shape::line(v.clone(), s) }); } };
    let knob = |p: &egui::Painter, c: Pos2, r: f32, round: bool, hot: bool| { let r = if hot { r * 1.3 } else { r }; if round { p.circle(c, r, Color32::WHITE, Stroke::new(1.25, Color32::from_gray(30))); } else { p.rect(Rect::from_center_size(c, vec2(r, r) * 2.0), 2.0, Color32::WHITE, Stroke::new(1.25, Color32::from_gray(30)), StrokeKind::Outside); } };
    let mouse = st.hand.at.map(at);
    let hot = |c: Pos2| mouse.is_some_and(|m| m.distance(c) < 10.0);

    match &st.hand.drag {
        Drag::Rect(a, b, _) => line(&p, vec![at(*a), at(glam::vec2(b.x, a.y)), at(*b), at(glam::vec2(a.x, b.y))], true),
        Drag::Lasso(v, _) => line(&p, v.iter().map(|v| at(*v)).collect(), true),
        Drag::New { at: a, to } if a != to => {
            // The shape itself, as it will be.
            let s = st.pulled(*a, *to);
            outline(&sheet, st, &s, at, true);
        }
        Drag::Free(v) => { let v = v.iter().map(|q| at(st.from_sheet(*q))).collect(); sheet.add(egui::Shape::line(v, Stroke::new((st.set.shape_width * st.sheet.zoom / k).max(1.0), color32(st.set.color)))); }
        _ => {}
    }
    if st.tool == Tool::Shape && let Some(c) = &st.hand.curve {
        let mut n = c.clone();
        if !matches!(st.hand.drag, Drag::Handle) && let Some(h) = st.hand.at && st.over_sheet(h) { n.push(crate::vector::Node { p: st.to_sheet(h).into(), a: [0.0; 2], b: [0.0; 2] }); }
        let s = st.style(Geo::Path { nodes: n, closed: false }, true);
        outline(&sheet, st, &s, at, false);
        for (i, n) in c.iter().enumerate() {
            let q = Vec2::from(n.p);
            let o = at(st.from_sheet(q));
            for v in [n.a, n.b] { if v != [0.0; 2] { let e = at(st.from_sheet(q + Vec2::from(v))); sheet.line_segment([o, e], Stroke::new(1.0, Color32::from_gray(170))); knob(&sheet, e, 3.0, true, false); } }
            knob(&sheet, o, 4.0, false, i == 0 && c.len() > 1 && hot(o));
        }
    }
    // The points of a curve.
    if st.tool == Tool::Shape && st.nodes && let Some(s) = st.shape_now() && let Geo::Path { nodes, .. } = &s.geo {
        for (i, n) in nodes.iter().enumerate() {
            let q = Vec2::from(n.p);
            let o = at(st.from_sheet(q));
            for v in [n.a, n.b] { if v != [0.0; 2] { let e = at(st.from_sheet(q + Vec2::from(v))); sheet.line_segment([o, e], Stroke::new(1.0, Color32::from_gray(170))); knob(&sheet, e, 3.0, true, hot(e)); } }
            knob(&sheet, o, if st.node == Some(i) { 5.0 } else { 4.0 }, false, hot(o) || st.node == Some(i));
        }
    } else if matches!(st.tool, Tool::Move | Tool::Sticker | Tool::Shape) && !matches!(st.hand.drag, Drag::New { .. } | Drag::StickerNew { .. }) && let Some(f) = st.box_now() {
        let q = |x: f32, y: f32| at(st.from_sheet(f.at(glam::vec2(x, y))));
        let c = [q(-1.0, -1.0), q(1.0, -1.0), q(1.0, 1.0), q(-1.0, 1.0)];
        line(&sheet, c.to_vec(), true);
        if !matches!(st.hand.drag, Drag::Box { grip: crate::studio::hand::Grip::Inside, .. }) {
            for (i, e) in [q(0.0, -1.0), q(1.0, 0.0), q(0.0, 1.0), q(-1.0, 0.0)].into_iter().enumerate() { if c[i].distance(c[(i + 1) % 4]) > 46.0 { knob(&sheet, e, 3.2, true, hot(e)); } }
            for c in c { knob(&sheet, c, 4.0, false, hot(c)); }
        }
    }
    if matches!(st.tool, Tool::Move | Tool::Sticker) && let Some(c) = st.sticker_corners() && st.sticker_now().is_some_and(|s| matches!(s.place, Place::Model { .. })) {
        let p = p.with_clip_rect(clip(st.space_area));
        let c = c.map(at);
        line(&p, c.to_vec(), true);
        for c in c { knob(&p, c, 4.0, true, hot(c)); }
    }
    // The new width is shown in numbers while it changes.
    if (st.hand.sizing.is_some()) && let Some((c, r, _)) = st.ring() { let c = at(c); tag(&p, c + vec2(0.0, -(r / k) - 18.0), &format!("{:.0}", st.brush().size)); }
}
fn tag(p: &egui::Painter, c: Pos2, text: &str) { let t = theme(); let g = p.layout_no_wrap(text.into(), bold(12.5), t.text); let r = Rect::from_center_size(c, g.size() + vec2(16.0, 8.0)); p.rect_filled(r, 8.0, t.panel); p.galley(r.center() - g.size() * 0.5, g, t.text); }
/// A shape that is not in the picture yet, drawn with the interface's own lines.
fn outline(p: &egui::Painter, st: &Studio, s: &crate::vector::Shape, at: impl Fn(Vec2) -> Pos2, filled: bool) {
    let Some(path) = s.outline() else { return };
    use tiny_skia::PathSegment as S;
    let (mut v, mut last, mut closed): (Vec<Pos2>, Vec2, bool) = (vec![], Vec2::ZERO, false);
    let q = |a: tiny_skia::Point| glam::vec2(a.x, a.y);
    let to = |a: Vec2| at(st.from_sheet(a));
    for g in path.segments() { match g { S::MoveTo(a) => { last = q(a); v.push(to(last)); } S::LineTo(a) => { last = q(a); v.push(to(last)); } S::QuadTo(_, a) => { last = q(a); v.push(to(last)); } S::CubicTo(a, b, c) => { let (a, b, c) = (q(a), q(b), q(c)); for i in 1..=20 { let t = i as f32 / 20.0; let u = 1.0 - t; v.push(to(last * u * u * u + a * 3.0 * u * u * t + b * 3.0 * u * t * t + c * t * t * t)); } last = c; } S::Close => closed = true } }
    v.dedup();
    if filled && let Some(c) = s.fill { let mut m = egui::Mesh::default(); let mid = v.iter().fold(vec2(0.0, 0.0), |a, b| a + b.to_vec2()) / v.len().max(1) as f32; m.colored_vertex(mid.to_pos2(), color32(c)); for q in &v { m.colored_vertex(*q, color32(c)); } let n = v.len() as u32; for i in 0..n { m.add_triangle(0, 1 + i, 1 + (i + 1) % n); } p.add(m); }
    let w = (s.width * st.sheet.zoom / p.pixels_per_point()).max(1.0);
    if let Some(c) = s.line { let k = Stroke::new(w, color32(c)); p.add(if closed { egui::Shape::closed_line(v, k) } else { egui::Shape::line(v, k) }); }
}

/// The pointer's shape over the picture. `None`: the brush's ring stands for it.
pub fn cursor(st: &Studio) -> Option<winit::cursor::CursorIcon> {
    if st.class.is_some() { return Some(winit::cursor::CursorIcon::Crosshair); }
    use crate::studio::{SelKind, ShapeKind};
    use winit::cursor::CursorIcon as C;
    let Some(at) = st.hand.at else { return Some(C::Default) };
    if st.hand.sizing.is_some() { return None; }
    let space = st.over_space(at);
    match &st.hand.drag {
        Drag::Pan | Drag::Orbit | Drag::Shift | Drag::Turn => return Some(C::Grabbing),
        Drag::Zoom => return Some(C::ZoomIn),
        Drag::Stroke { .. } => return None,
        Drag::Pick => return Some(C::Crosshair),
        Drag::Box { grip, .. } => return Some(grip_cursor(st, *grip)),
        Drag::Sticker { .. } => return Some(C::Grabbing),
        _ => {}
    }
    if st.hand.space { return Some(C::Grab); }
    if st.hand.mods.alt && (st.paints() || st.tool == Tool::Fill) { return Some(C::Crosshair); }
    let off = space && st.aim(at).is_none();
    Some(match st.tool {
        Tool::Brush | Tool::Eraser | Tool::Blend => return if off { Some(C::Grab) } else { None },
        Tool::Fill => if off { C::Grab } else { C::Crosshair },
        Tool::Pick => C::Crosshair,
        Tool::Select => if off && st.set.sel == SelKind::Wand { C::Grab } else { C::Crosshair },
        Tool::Shape if space => C::Grab,
        Tool::Shape if st.set.shape != ShapeKind::Edit => C::Crosshair,
        Tool::Sticker if st.armed.is_some() => if off { C::Grab } else { C::Copy },
        _ => if space { if st.sticker_corners().is_some_and(|c| c.iter().any(|q| q.distance(at) < 12.0 * st.scale)) { C::NwseResize } else { C::Grab } } else { match st.box_now().and_then(|f| st.grip(&f, at)) { Some(g) => grip_cursor(st, g), None => C::Default } },
    })
}
fn grip_cursor(st: &Studio, g: crate::studio::hand::Grip) -> winit::cursor::CursorIcon {
    use crate::studio::hand::Grip;
    use winit::cursor::CursorIcon as C;
    let _ = Grip::Inside;
    match g {
        Grip::Inside => C::Move,
        Grip::Turn => C::Alias,
        Grip::Side(q) => { let a = st.box_now().map_or(0.0, |f| f.angle) + st.sheet.angle + q.to_angle(); match ((a / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(4) { 0 => C::EwResize, 1 => C::NwseResize, 2 => C::NsResize, _ => C::NeswResize } }
    }
}
