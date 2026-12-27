//! The reference pictures beside the painting.
use super::{icons::*, theme::*, widgets::*, *};
use crate::studio::{Studio, Tool, Want};
use egui::{Color32, Sense, Stroke, StrokeKind};
use glam::Vec2;

const HEAD: f32 = 40.0;
const LEAST: f32 = 210.0;

/// Takes its strip off the left of `area` and gives back what is left for the painting.
pub fn show(ui: &mut Ui, st: &mut Studio, area: Rect) -> Rect {
    let ctx = ui.ctx().clone();
    let k = motion::ease(&ctx, Id::unique("refs"), st.refs.open, 0.22);
    if k <= 0.0 { st.refs.rest(); return area; }
    let t = theme();
    let w = st.set.refs_width.clamp(LEAST, (area.width() - 380.0).max(LEAST));
    let e = 1.0 - (1.0 - k).powi(3);
    let r = Rect::from_min_size(pos2(area.left() - w * (1.0 - e), area.top()), vec2(w, area.height()));
    let mut u = ui.new_child(egui::UiBuilder::new().id_salt("refs").max_rect(r));
    // The pictures are drawn below all this: the ground stays open where they lie.
    let open = st.refs.board.is_some() && !st.refs.choosing;
    u.painter().rect_filled(if open { Rect::from_min_size(r.min, vec2(w, HEAD)) } else { r }, 0.0, t.panel);
    head(&mut u, st, Rect::from_min_size(r.min, vec2(w, HEAD)));
    let body = Rect::from_min_max(pos2(r.left(), r.top() + HEAD), r.max);
    if st.refs.board.is_none() || st.refs.choosing { st.refs.area = None; choose(&mut u, st, body); } else { board(&mut u, st, body); }
    u.painter().vline(r.right() - 0.5, r.y_range(), Stroke::new(1.0, t.line));
    // Its edge can be pulled.
    let grab = Rect::from_x_y_ranges(egui::Rangef::new(r.right() - 4.0, r.right() + 3.0), r.y_range());
    let d = ui.interact(grab, Id::unique("refs-edge"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    if d.dragged() && let Some(p) = d.interact_pointer_pos() { st.set.refs_width = (p.x - area.left()).clamp(LEAST, (area.width() - 380.0).max(LEAST)); }
    if d.double_clicked() { st.set.refs_width = 320.0; }
    let h = motion::ease(&ctx, Id::unique("refs-edge-h"), d.hovered() || d.dragged(), 0.14);
    ui.painter().vline(r.right() - 0.5, r.y_range(), Stroke::new(2.0 * h, t.dim));
    Rect::from_min_max(pos2(r.right(), area.top()), area.max)
}

fn head(ui: &mut Ui, st: &mut Studio, r: Rect) {
    let t = theme();
    let has = st.refs.board.is_some() && !st.refs.choosing;
    let mut right = ui.new_child(egui::UiBuilder::new().id_salt("refs-right").max_rect(r.shrink2(vec2(8.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
    right.spacing_mut().item_spacing.x = 2.0;
    if small(&mut right, X, false, &format!("{}\nR", tr("Close"))).clicked() { st.toggle_refs(); }
    if has {
        let d = small(&mut right, DOTS, false, tr("More"));
        popup(&d, 226.0, |ui| {
            if item(ui, Some(FIT), tr("Show everything"), "").clicked() { let s = st.scale; st.refs.fit(true, s); ui.close(); }
            if item(ui, Some(IMAGES), tr("Another board…"), "").clicked() { st.list_boards(); ui.close(); }
            if item(ui, Some(FOLDER), tr("Show in folder"), "").clicked() { if let Some(b) = &st.refs.board { crate::desk::reveal(&b.path); } ui.close(); }
            rule(ui);
            if item(ui, Some(UNLINK), tr("Remove from this file"), "").clicked() { st.drop_board(); ui.close(); }
        });
        let g = small(&mut right, GRID, st.refs.grid > 0, tr("Grid"));
        popup(&g, 226.0, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let mut n = st.refs.grid;
            if pick(ui, &mut n, &[(0, tr("off")), (3, "3"), (4, "4"), (6, "6"), (8, "8")], 226.0) { st.refs.grid = n; }
            ui.add_enabled_ui(st.refs.grid > 0, |ui| toggle(ui, &mut st.refs.mine, tr("Same grid on my picture")));
        });
        if small(&mut right, GRAY, st.refs.gray, tr("Black and white")).clicked() { st.refs.gray = !st.refs.gray; }
        if small(&mut right, MIRROR_V, st.refs.flip, tr("Flip horizontal")).clicked() { st.refs.flip = !st.refs.flip; }
    }
    let end = right.min_rect().left();
    let name = if has { st.refs.board.as_ref().map(|b| b.name.clone()).unwrap_or_default() } else { tr("Reference").to_string() };
    let tx = Rect::from_min_max(pos2(r.left() + 14.0, r.top()), pos2(end - 6.0, r.bottom()));
    let mut job = egui::text::LayoutJob::simple_singleline(name, bold(13.0), t.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(tx.width().max(10.0));
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(tx.left(), r.center().y - g.size().y * 0.5), g, t.text);
}

fn choose(ui: &mut Ui, st: &mut Studio, r: Rect) {
    let t = theme();
    let mut u = ui.new_child(egui::UiBuilder::new().id_salt("refs-choose").max_rect(r.shrink2(vec2(14.0, 6.0))));
    let u = &mut u;
    let w = r.width() - 28.0;
    u.set_width(w);
    if let Some(l) = &st.refs.lost && !st.refs.choosing {
        u.label(egui::RichText::new(format!("“{}” {}", l.name, tr("was moved or deleted."))).font(font(13.0)));
        u.add_space(6.0);
    }
    if st.refs.known.is_empty() { note(u, tr("Boards you make in the reference app show up here.")); u.add_space(6.0); }
    let mut open = None;
    let known = st.refs.known.clone();
    let tall = (r.height() - 96.0).max(80.0);
    egui::ScrollArea::vertical().max_height(tall).auto_shrink([false, true]).show(u, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for (i, b) in known.iter().enumerate() {
            let (q, resp) = ui.allocate_exact_size(vec2(w, 46.0), Sense::click());
            let k = motion::enter(ui.ctx(), Id::unique(("board", i)), 0.05 + i as f32 * 0.025, 0.22);
            let h = motion::ease(ui.ctx(), resp.id, resp.hovered(), 0.12);
            ui.painter().rect_filled(q, 10.0, t.hover.gamma_multiply(h));
            let q = q.translate(vec2(0.0, 6.0 * (1.0 - k)));
            IMAGES.live(ui.painter(), &resp, pos2(q.left() + 20.0, q.center().y), 19.0, false, t.text.gamma_multiply(k));
            let p = ui.painter().with_clip_rect(q);
            p.text(pos2(q.left() + 42.0, q.center().y - 8.0), Align2::LEFT_CENTER, &b.name, bold(13.0), t.text.gamma_multiply(k));
            p.text(pos2(q.left() + 42.0, q.center().y + 9.0), Align2::LEFT_CENTER, format!("{} {}", b.count, if b.count == 1 { tr("picture") } else { tr("pictures") }), font(11.5), t.dim.gamma_multiply(k));
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &b.name));
            if resp.clicked() { open = Some(b.path.clone()); }
        }
    });
    u.add_space(6.0);
    u.horizontal(|ui| {
        if button(ui, Some(FOLDER), tr("Open a board…"), known.is_empty()).clicked() { st.choose(Want::Board, None); }
        if st.refs.choosing && button(ui, None, tr("Cancel"), false).clicked() { st.refs.choosing = false; }
    });
    if let Some(p) = open { st.open_board(&p); }
}

fn board(ui: &mut Ui, st: &mut Studio, r: Rect) {
    let t = theme();
    let ctx = ui.ctx().clone();
    let k = ctx.pixels_per_point();
    let px = |p: egui::Pos2| glam::vec2(p.x * k, p.y * k);
    let at = |v: Vec2| pos2(v.x / k, v.y / k);
    // The full width at once, so that the pictures do not change their size while it slides in.
    st.refs.placed([(r.left() * k).round(), (r.top() * k).round(), (r.width() * k).round(), (r.height() * k).round()], k);
    for (id, on, v) in [("refs-flip", st.refs.flip, 0), ("refs-gray", st.refs.gray, 1), ("refs-grid", st.refs.grid > 0, 2)] {
        let e = motion::ease(&ctx, Id::unique(id), on, if v == 0 { 0.3 } else { 0.18 });
        match v { 0 => st.refs.k_flip = e * e * (3.0 - 2.0 * e), 1 => st.refs.k_gray = e, _ => st.refs.k_grid = e }
    }
    if st.refs.grid > 0 { st.refs.shown_grid = st.refs.grid; }
    let resp = ui.interact(r, Id::unique("refs-board"), Sense::click_and_drag());
    let picking = Id::unique("refs-picking");
    let alt = ctx.input(|i| i.modifiers.alt) || st.tool == Tool::Pick;
    let pointer = ctx.pointer_hover_pos().filter(|p| r.contains(*p) && ctx.layer_id_at(*p).is_none_or(|l| l.order == Order::Background));
    let hit = pointer.and_then(|p| st.refs.hit(px(p)));
    if resp.drag_started() { ctx.data_mut(|d| d.insert_temp(picking, alt && resp.dragged_by(egui::PointerButton::Primary))); }
    if resp.dragged() && let Some(p) = resp.interact_pointer_pos() {
        if ctx.data(|d| d.get_temp(picking)).unwrap_or(false) { st.take_color(px(p)); } else { let d = resp.drag_delta(); st.refs.pan(glam::vec2(d.x, d.y) * k); }
    }
    if resp.double_clicked() { if let Some((i, _)) = hit { if let Some((c, _)) = st.refs.before.take() { st.set_color(c); } let s = st.scale; st.refs.zoom_to(i, s); } }
    else if resp.clicked() && let Some(p) = resp.interact_pointer_pos() { st.take_color(px(p)); }
    if resp.dragged() { ctx.set_cursor_icon(if alt { egui::CursorIcon::Crosshair } else { egui::CursorIcon::Grabbing }); } else if resp.hovered() { ctx.set_cursor_icon(if hit.is_some() { egui::CursorIcon::Crosshair } else { egui::CursorIcon::Grab }); }

    let p = ui.painter().with_clip_rect(r);
    // Pictures that are not there any more say what they were.
    if let Some(b) = &st.refs.board {
        if b.items.is_empty() { p.text(r.center(), Align2::CENTER_CENTER, tr("This board is empty"), font(13.0), t.dim); }
        for i in &b.items { if st.refs.missing(i) {
            let c = at(st.refs.to_window(i.now.c));
            let w = i.now.half.x * 2.0 * st.refs.view.map_or(1.0, |v| v.zoom) / k;
            if w > 40.0 { EYE_OFF.paint(&p, c - vec2(0.0, 10.0), 18.0, false, t.dim); let mut j = egui::text::LayoutJob::simple_singleline(i.title.clone(), font(11.0), t.dim); j.wrap = egui::text::TextWrapping::truncate_at_width(w - 10.0); let g = p.layout_job(j); p.galley(c + vec2(-g.size().x * 0.5, 4.0), g, t.dim); }
        } }
    }
    // What a picture offers: by its own button, or a click with the other button.
    let menu = Id::unique("refs-menu");
    if resp.secondary_clicked() && let Some(q) = resp.interact_pointer_pos() && let Some((i, _)) = st.refs.hit(px(q)) { ctx.data_mut(|d| d.insert_temp(menu, i)); }
    let on = Id::unique("refs-on");
    let last: Option<usize> = ctx.data(|d| d.get_temp(on));
    let open = egui::Popup::is_id_open(&ctx, menu);
    if let Some((i, _)) = hit && !open { ctx.data_mut(|d| d.insert_temp(on, i)); }
    let mut anchor = None;
    if let Some(i) = if open { last } else { hit.map(|h| h.0).or(last) } && let Some(it) = st.refs.board.as_ref().and_then(|b| b.items.get(i)).cloned() {
        let near = open || hit.is_some_and(|h| h.0 == i) && !resp.dragged();
        let e = motion::ease(&ctx, Id::unique("refs-dots"), near, 0.14);
        if e > 0.01 {
            let z = st.refs.view.map_or(1.0, |v| v.zoom);
            let c = st.refs.to_window(it.now.c);
            let h = it.now.half * z;
            let (s, o) = it.now.turn.sin_cos();
            let b = Vec2::new((h.x * o).abs() + (h.y * s).abs(), (h.x * s).abs() + (h.y * o).abs());
            let q = at(c + Vec2::new(b.x, -b.y)) + vec2(-20.0, 20.0);
            let q = pos2(q.x.clamp(r.left() + 20.0, r.right() - 20.0), q.y.clamp(r.top() + 20.0, r.bottom() - 20.0));
            let br = Rect::from_center_size(q, vec2(28.0, 28.0));
            let d = ui.interact(br, Id::unique("refs-more"), Sense::click());
            p.circle_filled(q, 14.0, t.panel.gamma_multiply(e * if d.hovered() || open { 1.0 } else { 0.86 }));
            DOTS.live(&p, &d, q, 16.0, false, t.text.gamma_multiply(e));
            d.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("More")));
            if d.hovered() { ctx.set_cursor_icon(egui::CursorIcon::Default); }
            if d.clicked() { ctx.data_mut(|m| m.insert_temp(menu, i)); }
            anchor = Some((d, i));
        }
    }
    let which: Option<usize> = ctx.data(|d| d.get_temp(menu));
    let opened = resp.secondary_clicked() && which.is_some() || anchor.as_ref().is_some_and(|a| a.0.clicked());
    if opened { ctx.data_mut(|d| d.insert_temp(on, which.unwrap_or(0))); let q = ctx.pointer_interact_pos().unwrap_or(r.center()); ctx.data_mut(|d| d.insert_temp(menu.with("at"), q)); egui::Popup::open_id(&ctx, menu); }
    if let Some(i) = which && let Some(it) = st.refs.board.as_ref().and_then(|b| b.items.get(i)).cloned() {
        let q: egui::Pos2 = ctx.data(|d| d.get_temp(menu.with("at"))).unwrap_or(r.center());
        egui::Popup::new(menu, ctx.clone(), q, ui.layer_id()).open_memory(None).align(egui::RectAlign::BOTTOM_START).gap(6.0).width(240.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).frame(card().inner_margin(10)).show(|ui| {
            ui.set_width(240.0);
            ui.add(egui::Label::new(egui::RichText::new(&it.title).font(bold(13.0))).truncate());
            if !it.artist.is_empty() { note(ui, &it.artist); }
            rule(ui);
            if item(ui, Some(FAINT), tr("Trace it"), "").on_hover_text(tr("Lays it faintly under your picture. It is never exported")).clicked() { st.lay_trace(i); ui.close(); }
            if item(ui, Some(FIT), tr("Zoom to this picture"), "").clicked() { let s = st.scale; st.refs.zoom_to(i, s); ui.close(); }
            if item(ui, Some(FOLDER), tr("Show in folder"), "").clicked() { crate::desk::reveal(&it.file); ui.close(); }
        });
    }
    // The colour just taken, as a drop that swells and goes.
    if let Some((q, c, born)) = st.refs.taken {
        let u = born.elapsed().as_secs_f32() / 0.75;
        if u < 1.0 {
            let grow = 1.0 - (1.0 - (u * 4.0).min(1.0)).powi(3);
            let a = ((1.0 - u) * 3.0).min(1.0);
            let c0 = at(q) - vec2(0.0, 30.0);
            p.circle(c0, 6.0 + 11.0 * grow, color32(c).gamma_multiply(a), Stroke::new(2.5, Color32::WHITE.gamma_multiply(a)));
            p.circle_stroke(c0, 8.0 + 11.0 * grow, Stroke::new(1.0, Color32::from_black_alpha((90.0 * a) as u8)));
            ctx.request_repaint();
        } else { st.refs.taken = None; }
    }
    if st.set.refs_hint && st.refs.board.as_ref().is_some_and(|b| !b.items.is_empty()) {
        let e = motion::enter(&ctx, Id::unique("refs-hint"), 0.5, 0.3);
        let g = p.layout(tr("Click a picture to take its color. Drag to move around, scroll to zoom.").into(), font(12.0), t.text.gamma_multiply(e), r.width() - 60.0);
        let b = Rect::from_center_size(pos2(r.center().x, r.bottom() - 24.0 - g.size().y * 0.5), g.size() + vec2(24.0, 14.0));
        p.rect_filled(b, 12.0, t.raised.gamma_multiply(e));
        p.rect_stroke(b, 12.0, Stroke::new(1.0, t.line.gamma_multiply(e)), StrokeKind::Inside);
        p.galley(b.min + vec2(12.0, 7.0), g, t.text);
    }
}
