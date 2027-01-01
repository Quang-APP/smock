//! The bar along the top: the file, undo, how to look at things, sending it on.
use super::{icons::*, theme::*, widgets::*, *};
use crate::{studio::{Dialog, Pane, Want}, view::{Camera, Look}};
use egui::{Color32, Sense};

pub fn show(ui: &mut Ui, st: &mut Studio, win: &mut Win) {
    let t = theme();
    let r = ui.max_rect();
    ui.painter().rect_filled(r, egui::CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 }, t.panel);
    ui.painter().hline(r.x_range(), r.bottom() - 0.5, egui::Stroke::new(1.0, t.line));
    // Whatever is not a button moves the window.
    let back = ui.interact(r, Id::unique("titlebar"), Sense::click_and_drag());
    if back.double_clicked() { win.max = true; } else if back.drag_started() { win.drag = true; }
    let mut left = ui.new_child(egui::UiBuilder::new().id_salt("left").max_rect(r.shrink2(vec2(8.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    left.spacing_mut().item_spacing.x = 4.0;
    menu(&mut left, st, win);
    if st.doc.is_some() {
        left.add_space(4.0);
        let name = st.doc.as_ref().unwrap().name.clone();
        let g = left.painter().layout(name, bold(13.0), t.text, 220.0);
        let g = if g.rows.len() > 1 { let short: String = st.doc.as_ref().unwrap().name.chars().take(26).collect(); left.painter().layout_no_wrap(format!("{short}…"), bold(13.0), t.text) } else { g };
        let (nr, _) = left.allocate_exact_size(g.size(), Sense::hover());
        left.painter().galley(nr.min, g, t.text);
        // Not saved yet: a dot, no words.
        let k = motion::ease(left.ctx(), Id::unique("dirty"), st.dirty(), 0.2);
        let (d, dr) = left.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
        left.painter().circle_filled(d.center(), 3.0 * k, t.dim);
        if st.dirty() { dr.on_hover_text(tr("Unsaved changes")); }
        left.add_space(4.0);
        let (u, re) = (st.engine.can_undo(), st.engine.can_redo());
        let tip = |a: &str, k: &str, l: Option<&'static str>| l.map_or_else(||format!("{a}\n{k}"), |l| format!("{a}: {}\n{k}", tr(l)));
        if left.add_enabled_ui(u.is_some() || st.engine.lifted(), |ui| tool(ui, UNDO, false, 32.0, &tip(tr("Undo"), "Ctrl+Z", u))).inner.clicked() { st.undo(); }
        if left.add_enabled_ui(re.is_some(), |ui| tool(ui, REDO, false, 32.0, &tip(tr("Redo"), "Ctrl+Shift+Z / Ctrl+Y", re))).inner.clicked() { st.redo(); }
        if shortcut_hint(tool(&mut left, FLIP_VIEW, st.sheet.flip, 32.0, ""), tr("Mirror the view"), "N", tr("Only how you see it, to spot mistakes. The picture itself stays the same")).clicked() { st.flip_view(); }
    }
    let used = left.min_rect().right();

    let mut right = ui.new_child(egui::UiBuilder::new().id_salt("right").max_rect(r.shrink2(vec2(6.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
    right.spacing_mut().item_spacing.x = 2.0;
    if window_button(&mut right, X, &format!("{}\nCtrl+Q / Ctrl+W",tr("Close")), true).clicked() { win.close = true; }
    if window_button(&mut right, MAXIMIZE, if win.maximized { tr("Restore size") } else { tr("Maximize") }, false).clicked() { win.max = true; }
    if window_button(&mut right, MINUS, tr("Minimize"), false).clicked() { win.min = true; }
    right.add_space(8.0);
    if st.doc.is_some() {
        if shortcut(button(&mut right, Some(EXPORT), tr("Export"), true),tr("Export"),"Ctrl+Shift+E").clicked() { st.ask_export(); }
        right.add_space(6.0);
        blender(&mut right, st);
        right.add_space(4.0);
        if tool(&mut right, IMAGES, st.refs.open, 32.0, &format!("{}\nR", tr("Reference pictures"))).clicked() { st.toggle_refs(); }
    } else {
        if tool(&mut right, SETTINGS, false, 32.0, &format!("{}\nCtrl+,",tr("Settings"))).clicked() { st.dialog = Some(Dialog::Settings); }
        blender(&mut right, st);
    }
    let end = right.min_rect().left();

    if st.has_model() {
        // The middle of the bar if there is room, otherwise the middle of what is left.
        let w = 330.0;
        let c = r.center().x.clamp(used + w * 0.5 + 6.0, (end - w * 0.5 - 6.0).max(used + w * 0.5 + 6.0));
        let m = Rect::from_center_size(pos2(c, r.center().y), vec2(w, BAR));
        if used + 40.0 < end { let mut u = ui.new_child(egui::UiBuilder::new().id_salt("mid").max_rect(m).layout(egui::Layout::left_to_right(egui::Align::Center))); looks(&mut u, st); }
    }
}

fn window_button(ui: &mut Ui, icon: Icon, tip: &str, close: bool) -> egui::Response {
    let t = theme();
    let (r, resp) = ui.allocate_exact_size(vec2(34.0, 30.0), Sense::click());
    let h = motion::ease(ui.ctx(), resp.id, resp.hovered(), 0.12);
    ui.painter().rect_filled(r, 8.0, if close { Color32::from_rgb(214, 64, 52) } else { t.hover }.gamma_multiply(h));
    icon.paint(ui.painter(), r.center(), if icon == MAXIMIZE { 13.0 } else { 16.0 }, false, if close && h > 0.5 { Color32::WHITE } else { t.dim.lerp_to_gamma(t.text, h) });
    named(resp,tip)
}

fn looks(ui: &mut Ui, st: &mut Studio) {
    ui.spacing_mut().item_spacing.x = 8.0;
    let mut p = st.set.pane;
    if pick(ui, &mut p, &[(Pane::Model, tr("Model")), (Pane::Both, tr("Both")), (Pane::Picture, tr("Texture"))], 200.0) { st.set.pane = p; }
    let (i, name) = match st.set.look { Look::Lit => (SUN, tr("Realistic")), Look::Toon => (TOON, tr("Cartoon")), Look::Flat => (PALETTE, tr("Flat color")) };
    let b = shortcut_hint(tool(ui,i,false,32.0,""),name,"L",tr("Switch lighting"));
    popup(&b, 220.0, |ui| {
        for (l, i, n, d) in [(Look::Lit, SUN, "Realistic", "Light and materials, as in Godot"), (Look::Toon, TOON, "Cartoon", "Stepped light with an outline"), (Look::Flat, PALETTE, "Flat color", "No lighting, just your paint")] {
            let r = item_on(ui, Some(i), tr(n), "", st.set.look == l);
            if r.clicked() { st.set.look = l; ui.close(); }
            r.on_hover_text(tr(d));
        }
        if st.set.look != Look::Flat { rule(ui); let mut v = st.light; if slide(ui, &mut v, Slide { name: tr("Light angle"), min: -3.14, max: 3.14, curve: false, show: &|v| format!("{:.0}°", v.to_degrees()) }, 220.0).changed() { st.light = v; } }
    });
    let b = tool(ui, MODEL, false, 32.0, tr("Model tools"));
    popup(&b, 250.0, |ui| {
        if item(ui, Some(CREASES), tr("Shade creases"), "").on_hover_text(tr("Adds soft shading where surfaces meet, on its own layer")).clicked() { st.creases(); ui.close(); }
        if item(ui, Some(UNWRAP), tr("Unwrap UVs again"), "").on_hover_text(tr("Makes a new UV layout. Your paint moves with it")).clicked() { st.unwrap(); ui.close(); }
        if item(ui, Some(SYNC), tr("Update model…"), "").on_hover_text(tr("Loads a new version of the model. Your paint stays on it")).clicked() { st.choose(Want::Model, None); ui.close(); }
        if item_on(ui, Some(GRID), tr("Show edges"), "W", st.wire).clicked() { st.wire = !st.wire; }
        rule(ui);
        ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 4.0; for (n, k, yaw, pitch) in [("Front", "1", 0.0, 0.0), ("Right", "3", 90f32, 0.0), ("Back", "", 180.0, 0.0), ("Left", "", 270.0, 0.0), ("Top", "7", 0.0, 88.9)] { let keys=match k{"1"=>"Numpad 1","3"=>"Numpad 3","7"=>"Numpad 7",_=>""}; if shortcut(button_w(ui, None, tr(n), false, Some(46.8)),tr(n),keys).clicked() { look(st, yaw, pitch); } } });
        if item(ui, Some(FIT), tr("Fit to view"), "0 / Home").clicked() { st.fit(true); ui.close(); }
    });
}
pub fn look(st: &mut Studio, yaw: f32, pitch: f32) { let Some(m) = &st.engine.state.mesh else { return }; let c = Camera { yaw: yaw.to_radians(), pitch: pitch.to_radians(), ..Camera::fit(m) }; st.look_from(c); }

fn blender(ui: &mut Ui, st: &mut Studio) {
    let t = theme();
    let on = st.link.linked();
    let k = motion::ease(ui.ctx(), Id::unique("linked"), on, 0.3);
    let text = if on { tr("Blender is connected") } else { "Blender" };
    let g = ui.painter().layout_no_wrap(text.into(), font(12.5), t.text);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 40.0, 30.0), Sense::click());
    let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    ui.painter().rect_filled(r, 15.0, t.raised.lerp_to_gamma(t.hover, h));
    LINK.live(ui.painter(), &resp, pos2(r.left() + 17.0, r.center().y), 16.0, false, t.dim.lerp_to_gamma(t.good, k));
    ui.painter().galley(pos2(r.left() + 30.0, r.center().y - g.size().y * 0.5), g, t.text);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    if resp.on_hover_text(if on { tr("Your strokes appear in Blender as you paint") } else { tr("Send a character from Blender with one button") }).clicked() { st.dialog = Some(Dialog::Blender); }
}

fn menu(ui: &mut Ui, st: &mut Studio, win: &mut Win) {
    let b = tool(ui, MENU, false, 32.0, tr("Menu"));
    popup(&b, 250.0, |ui| {
        let mut close = false;
        let mut go = |ui: &mut Ui, i: Icon, n: &'static str, k: &str| { let c = item(ui, Some(i), tr(n), k).clicked(); close |= c; c };
        if go(ui, NEW, "New…", "Ctrl+N") { st.dialog = Some(Dialog::New { w: 1024, h: 1024, crisp: false, tiling: false }); }
        if go(ui, FOLDER, "Open…", "Ctrl+O") { st.next(crate::studio::Next::Pick(Want::Open)); }
        if st.doc.is_some() {
            if go(ui, SAVE, "Save", "Ctrl+S") { st.save(None); }
            if go(ui, COPY, "Save as…", "Ctrl+Shift+S") { st.choose(Want::Save, None); }
            rule(ui);
            if go(ui, PLUS, "New layer", "Ctrl+Shift+N") { super::side::new_layer(ui.ctx(),st); }
            if go(ui, IMAGE, "Add image…", "") { st.choose(Want::Picture, None); }
            if go(ui, CROP, "Canvas size…", "") { let s = &st.engine.state; st.dialog = Some(Dialog::Size { w: s.w, h: s.h, scale: true }); }
            if !st.has_model() && item_on(ui, Some(TILE), tr("Tiles seamlessly"), "", st.engine.state.tiling).clicked() { st.settle_down(); st.engine.change("Seamless", |s| s.tiling = !s.tiling); st.engine.comp.forget(); }
            rule(ui);
            if go(ui, EXPORT, "Export…", "Ctrl+Shift+E") { st.ask_export(); }
            if st.doc.as_ref().is_some_and(|d| d.export.is_some()) && go(ui, SYNC, "Export again", "Ctrl+E") { st.export_again(); }
            if go(ui, FIGURE, "Send to Ply", "Ctrl+P") { st.send_to_ply(); }
            if go(ui, LEFT, "Home", "") { st.next(crate::studio::Next::Home); }
        }
        rule(ui);
        if go(ui, MAXIMIZE, if win.full {"Exit full screen"}else{"Full screen"}, "F11") { win.full_toggle=true; }
        if go(ui, KEYBOARD, "Keyboard shortcuts", "F1") { st.dialog = Some(Dialog::Keys); }
        if go(ui, SETTINGS, "Settings", "Ctrl+,") { st.dialog = Some(Dialog::Settings); }
        if close { ui.close(); }
    });
}
