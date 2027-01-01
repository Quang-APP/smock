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
        // The reference pictures come in from the side: the picture goes along, and gets smaller only if it has to.
        if a != b && !st.has_model() && (a[0] != b[0] || ui.ctx().is_being_dragged(Id::unique("refs-edge"))) && a[1] == b[1] {
            let need = st.size().x * st.sheet.zoom + 40.0 * k;
            if b[2] < a[2] && need > b[2] && st.sheet.angle == 0.0 { let z = b[2] / a[2]; st.sheet.zoom *= z; st.sheet.pan *= z; }
        } else if a != b { let shift = glam::vec2(a[0] + a[2] * 0.5 - b[0] - b[2] * 0.5, a[1] + a[3] * 0.5 - b[1] - b[3] * 0.5); if (a[2] - b[2]).abs() > 1.0 && st.has_model() { let z = (b[2] / a[2]).min(1.6); st.sheet.pan *= z; st.sheet.zoom *= z; } else if !st.has_model() { st.sheet.pan += shift; } }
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
    if st.sheet.flip && let Some(a) = st.sheet_area { mirrored(ui, st, Rect::from_min_size(pos2(a[0] / k, a[1] / k), vec2(a[2] / k, a[3] / k))); }
}
/// A reminder that the picture is only seen in a mirror; a click ends it.
fn mirrored(ui: &mut Ui, st: &mut Studio, area: Rect) {
    let t = theme();
    let g = ui.painter().layout_no_wrap(tr("Mirrored view").into(), font(12.0), t.text);
    let size = vec2(g.size().x + 42.0, 28.0);
    let r = Rect::from_min_size(pos2(area.right() - size.x - 14.0, area.bottom() - size.y - 14.0), size);
    let b = ui.interact(r, Id::unique("mirrored"), egui::Sense::click());
    ui.painter().rect_filled(r, 14.0, t.panel.lerp_to_gamma(t.hover, motion::ease(ui.ctx(), b.id.with("h"), b.hovered(), 0.12)));
    icons::FLIP_VIEW.live(ui.painter(), &b, pos2(r.left() + 17.0, r.center().y), 16.0, false, t.text);
    ui.painter().galley(pos2(r.left() + 30.0, r.center().y - g.size().y * 0.5), g, t.text);
    b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Mirrored view")));
    if b.on_hover_text(tr("Click or press N to see the picture the right way round again")).clicked() { st.flip_view(); }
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

    if st.tool == Tool::Gradient { super::gradient::overlay(&sheet,st,k); }
    helpers(&sheet, st, &at, k, mouse);
    symmetry(&sheet, st, &at);
    if st.engine.peek.is_some() { super::cut::behind(ui.ctx(), &sheet, st, &at, area); }
    if st.tool == Tool::Cut { super::cut::overlay(&sheet, st, &at, mouse); }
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
/// Symmetry uses the same document-space pivot as the engine. Lines are
/// passive; the small grips alone can change the guides.
fn symmetry(p: &egui::Painter, st: &Studio, at: &dyn Fn(Vec2) -> Pos2) {
    let Some(g)=st.symmetry_guides() else{return};
    let m=st.engine.mirror;
    let size=st.size();
    let c=m.center(size);
    let col=Color32::from_rgb(82,171,232);
    let line=|a:Vec2,b:Vec2,alpha:f32|{
        let l=[at(a),at(b)];
        p.line_segment(l,Stroke::new(2.4,Color32::from_black_alpha((100.*alpha) as u8)));
        p.line_segment(l,Stroke::new(1.0,col.gamma_multiply(alpha)));
    };
    // Radial spokes stop at the paper's own edges, even on a rotated view.
    if m.turns>1 {
        for i in 0..m.turns.min(16) {
            let d=Vec2::from_angle(i as f32*std::f32::consts::TAU/m.turns.min(16) as f32);
            let length=|p:f32,d:f32,max:f32| if d>1e-6{(max-p)/d}else if d< -1e-6{-p/d}else{f32::INFINITY};
            let f=length(c.x,d.x,size.x).min(length(c.y,d.y,size.y)).max(0.);
            if f.is_finite(){line(st.from_sheet(c),st.from_sheet(c+d*f),0.36);}
        }
    }
    let held=if let Drag::Symmetry{grip,..}=st.hand.drag{Some(grip)}else{None};
    use crate::studio::symmetry::Grip;
    for (axis,kind) in [(g.x,Grip::X),(g.y,Grip::Y)] {
        if let Some(a)=axis {
            line(a.line[0],a.line[1],0.85);
            let q=at(a.grip);
            let r=if held==Some(kind){8.5}else{7.};
            p.circle(q,r,col,Stroke::new(1.4,Color32::from_white_alpha(230)));
            p.circle_stroke(q,r+1.2,Stroke::new(1.0,Color32::from_black_alpha(160)));
            // Opposed marks indicate the movement direction in transformed screen space.
            let d=if kind==Grip::X{Vec2::X}else{Vec2::Y};
            let v=(st.from_sheet(c+d)-st.from_sheet(c)).normalize_or_zero();
            let v=egui::vec2(v.x,v.y);
            p.line_segment([q-v*3.0,q+v*3.0],Stroke::new(1.6,Color32::WHITE));
        }
    }
    if let Some(c)=g.pivot {
        let q=at(c);let r=if held==Some(Grip::Pivot){9.}else{7.5};
        p.circle(q,r,col,Stroke::new(1.4,Color32::WHITE));
        p.circle_stroke(q,r+1.2,Stroke::new(1.0,Color32::from_black_alpha(160)));
        for d in [vec2(4.,0.),vec2(0.,4.)] {p.line_segment([q-d,q+d],Stroke::new(1.6,Color32::WHITE));}
    }
}

/// The grid of the reference pictures, and the perspective.
fn helpers(p: &egui::Painter, st: &Studio, at: &dyn Fn(Vec2) -> Pos2, k: f32, mouse: Option<Pos2>) {
    let ctx = p.ctx().clone();
    let size = st.size();
    let q = |v: Vec2| at(st.from_sheet(v));
    let g = motion::ease(&ctx, Id::unique("grid-mine"), st.refs.open && st.refs.mine && st.refs.grid > 0, 0.18);
    if g > 0.0 {
        let n = st.refs.shown_grid.max(1) as f32;
        let c = size / size.min_element() * n;
        for (m, d) in [(c.x, 0), (c.y, 1)] { let m = m.round().max(1.0); for i in 1..m as i32 { let t = i as f32 / m; let (a, b) = if d == 0 { (glam::vec2(t * size.x, 0.0), glam::vec2(t * size.x, size.y)) } else { (glam::vec2(0.0, t * size.y), glam::vec2(size.x, t * size.y)) }; let s = [q(a), q(b)]; p.line_segment(s, Stroke::new(2.0, Color32::from_black_alpha((60.0 * g) as u8))); p.line_segment(s, Stroke::new(1.0, Color32::from_white_alpha((170.0 * g) as u8))); } }
    }
    let on = st.tool == Tool::Guide;
    let has = st.scene().is_some();
    let f = motion::ease(&ctx, Id::unique("scene"), has && st.guide.show, 0.22);
    let near = motion::ease(&ctx, Id::unique("scene-tool"), on && has, 0.18);
    let Some(s) = st.scene() else { return };
    if f <= 0.0 && near <= 0.0 { return; }
    use crate::studio::scene::{HUES, Part};
    let hue = |i: usize, a: f32| { let [r, g, b] = HUES[i]; Color32::from_rgb(r, g, b).gamma_multiply(a) };
    for i in 0..s.points as usize { for (a, b, w) in s.fan(i, size, 14.0) { p.line_segment([q(a), q(b)], Stroke::new(1.0, hue(i, (0.30 + 0.35 * s.strength) * w * f * (0.6 + 0.4 * near)))); } }
    let (d, _) = s.level();
    let far = d * (size.length() * 20.0);
    let h = [q(s.p(0) - far), q(s.p(0) + far)];
    p.line_segment(h, Stroke::new(3.0, Color32::from_black_alpha((70.0 * near) as u8)));
    p.line_segment(h, Stroke::new(1.25, Color32::from_white_alpha((90.0 * f + 140.0 * near) as u8)));
    if near <= 0.0 { return; }
    let over = st.hand.at.and_then(|a| if st.over_sheet(a) && !st.hand.busy() { st.part_at(a) } else { None });
    let held = if let Drag::Scene { part, .. } = &st.hand.drag { Some(*part) } else { over };
    for i in 0..s.points as usize {
        let c = q(s.p(i));
        let u = motion::ease(&ctx, Id::unique(("vanish", i)), held == Some(Part::Point(i)), 0.12);
        p.circle(c, 8.0 + 2.5 * u, hue(i, near), Stroke::new(2.5, Color32::WHITE.gamma_multiply(near)));
        p.circle_stroke(c, 10.0 + 2.5 * u, Stroke::new(1.0, Color32::from_black_alpha((110.0 * near) as u8)));
    }
    // Signs at the edge for points out of view.
    for (i, c, d) in st.signs() {
        let c = at(c);
        let u = motion::ease(&ctx, Id::unique(("sign", i)), mouse.is_some_and(|m| m.distance(c) < 18.0), 0.12);
        let d = egui::vec2(d.x, d.y);
        p.circle(c, 14.0 + u, theme().panel.gamma_multiply(near), Stroke::new(1.0, theme().line.gamma_multiply(near)));
        let n = egui::vec2(-d.y, d.x);
        p.add(egui::Shape::convex_polygon(vec![c + d * 7.0, c - d * 4.0 + n * 5.5, c - d * 4.0 - n * 5.5], hue(i, near), Stroke::NONE));
    }
    // The solid in hand: the ring it turns on, and its knobs.
    if let Some(b) = st.block_now() {
        let eye = s.eye(size);
        let ring: Vec<Option<Pos2>> = (0..=64).map(|i| eye.see(st.on_ring(&b, i as f32 / 64.0 * std::f32::consts::TAU)).map(q)).collect();
        for w in ring.windows(2) { if let [Some(a), Some(b)] = w { p.line_segment([*a, *b], Stroke::new(2.5, Color32::from_black_alpha(80))); p.line_segment([*a, *b], Stroke::new(1.0, Color32::from_white_alpha(200))); } }
        for (part, c) in st.knobs() {
            let c = at(c);
            let hot = match (part, held) { (Part::Turn(_), Some(Part::Turn(_))) => true, (Part::Side(i, _), Some(Part::Side(j, _))) => i == j, _ => false };
            let u = motion::ease(&ctx, Id::unique(("knob", match part { Part::Side(i, _) => i, _ => 9 })), hot, 0.1);
            if matches!(part, Part::Turn(_)) { p.circle(c, 6.0 + 1.5 * u, theme().on, Stroke::new(1.5, Color32::from_gray(30))); } else { p.rect(Rect::from_center_size(c, vec2(9.0, 9.0) + vec2(3.0, 3.0) * u), 2.5, Color32::WHITE, Stroke::new(1.25, Color32::from_gray(30)), StrokeKind::Outside); }
        }
    }
    let _ = k;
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
        Drag::Gradient { .. } | Drag::Scene { .. } | Drag::Symmetry { .. } => return Some(C::Grabbing),
        Drag::Box { grip, .. } => return Some(grip_cursor(st, *grip)),
        Drag::Sticker { .. } | Drag::Joint { .. } => return Some(C::Grabbing),
        _ => {}
    }
    if st.hand.space { return Some(C::Grab); }
    if st.hand.mods.alt && (st.paints() || st.tool == Tool::Fill) { return Some(C::Crosshair); }
    if st.symmetry_grip(at).is_some() { return Some(C::Grab); }
    let off = space && st.aim(at).is_none();
    Some(match st.tool {
        Tool::Brush | Tool::Eraser | Tool::Blend => return if off { Some(C::Grab) } else { None },
        Tool::Fill => if off { C::Grab } else { C::Crosshair },
        Tool::Gradient => if space { C::Grab } else if st.gradient_handle(at).is_some() { C::Move } else { C::Crosshair },
        Tool::Pick => C::Crosshair,
        Tool::Guide => { use crate::studio::scene::Part as P; if space { C::Grab } else if st.signs().iter().any(|s| s.1.distance(at) < 18.0 * st.scale) { C::Pointer } else { match st.part_at(at) { Some(P::Point(_) | P::Body(_)) => C::Move, Some(P::Horizon) => C::NsResize, Some(P::Side(1, _)) => C::NsResize, Some(P::Side(..)) => C::EwResize, Some(P::Turn(_)) => C::Alias, None => C::Grab } } }
        Tool::Select => if off && st.set.sel == SelKind::Wand { C::Grab } else { C::Crosshair },
        Tool::Cut => if space { C::Grab } else if st.joint_at(at).is_some() { C::Move } else { C::Crosshair },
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
        Grip::Side(q) => { let a = st.box_now().map_or(0.0, |f| f.angle) + q.to_angle(); let a = if st.sheet.flip { std::f32::consts::PI - a } else { a } + st.sheet.angle; match ((a / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(4) { 0 => C::EwResize, 1 => C::NwseResize, 2 => C::NsResize, _ => C::NeswResize } }
    }
}
