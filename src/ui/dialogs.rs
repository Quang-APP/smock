//! Small windows that ask one thing at a time.
use super::{icons::*, theme::*, widgets::*, *};
use crate::{i18n::Lang, mesh::UvState, studio::{Dialog, Next, Studio, Want, files::Export, settings::PenButton}};
use egui::{Color32, Sense, Stroke};

enum Then { Keep, Close, Do(Box<dyn FnOnce(&mut Studio)>) }
use Then::*;
fn go(f: impl FnOnce(&mut Studio) + 'static) -> Then { Do(Box::new(f)) }

pub fn show(ctx: &egui::Context, st: &mut Studio, win: &mut Win, full: Rect) {
    let Some(mut d) = st.dialog.take() else { return };
    let t = theme();
    let kind = std::mem::discriminant(&d);
    let k = motion::enter(ctx, Id::unique(("dialog", kind)), 0.0, 0.2);
    let _ = win;
    let shade = egui::Area::new(Id::unique("shade")).order(Order::Foreground).fixed_pos(full.min).show(ctx, |ui| { let (r, resp) = ui.allocate_exact_size(full.size(), Sense::click_and_drag()); ui.painter().rect_filled(r, 12.0, Color32::from_black_alpha((if t.dark { 130.0 } else { 80.0 } * k) as u8)); resp }).inner;
    let mut then = Keep;
    let w = match &d { Dialog::Keys => (full.width()-56.0).clamp(270.0,640.0), Dialog::Settings => 420.0, Dialog::Blender => 460.0, _ => 372.0 };
    let r = egui::Area::new(Id::unique(("dialog-body", kind))).order(Order::Foreground).pivot(Align2::CENTER_CENTER).fixed_pos(full.center() + vec2(0.0, 12.0 * (1.0 - k))).default_size(vec2(w + 40.0, full.height())).show(ctx, |ui| {
        ui.set_opacity(k);
        card().inner_margin(20).corner_radius(18).show(ui, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            egui::ScrollArea::vertical().max_height(full.height() - 110.0).show(ui, |ui| {
                ui.set_width(w);
                then = body(ui, st, &mut d, w);
            });
        });
    }).response;
    ctx.move_to_top(r.layer_id);
    let (esc, enter) = ctx.input(|i| (i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::Enter)));
    let _ = enter;
    if shade.clicked() || esc { if matches!(then, Keep) { then = Close; } }
    match then { Keep => if st.dialog.is_none() { st.dialog = Some(d) }, Close => {} Do(f) => f(st) }
}
fn head(ui: &mut Ui, text: &str) { ui.label(egui::RichText::new(text).font(bold(19.0))); ui.add_space(4.0); }
/// Buttons at the bottom right; the last one is what Enter does.
fn foot(ui: &mut Ui, cancel: bool, main: &str, on: bool) -> (bool, bool) {
    ui.add_space(8.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let typing = ui.ctx().egui_wants_keyboard_input();
        let a = ui.add_enabled_ui(on, |ui| shortcut(button(ui, None, main, true),main,if typing{""}else{"Enter"})).inner.clicked() || on && !typing && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let c = cancel && shortcut(button(ui, None, tr("Cancel"), false),tr("Cancel"),"Esc").clicked();
        (a, c)
    }).inner
}
fn number(ui: &mut Ui, v: &mut u32, w: f32, id: &str) {
    let t = theme();
    let id = Id::unique(("number", id));
    let focus = ui.memory(|m| m.has_focus(id));
    let mut s: String = if focus { ui.data(|d| d.get_temp(id)).unwrap_or_else(|| v.to_string()) } else { v.to_string() };
    let (r, _) = ui.allocate_exact_size(vec2(w, 32.0), Sense::hover());
    ui.painter().rect_filled(r, 9.0, t.raised);
    if focus { ui.painter().rect_stroke(r, 9.0, Stroke::new(1.0, t.dim), egui::StrokeKind::Inside); }
    let e = super::widgets::put(ui, r.shrink2(vec2(10.0, 6.0)), egui::TextEdit::singleline(&mut s).id(id).frame(egui::Frame::NONE).font(bold(13.0)).char_limit(5));
    if e.changed() { if let Ok(n) = s.trim().parse::<u32>() && n > 0 { *v = n.min(16384); } }
    ui.data_mut(|d| d.insert_temp(id, s));
}
fn two(ui: &mut Ui, w: &mut u32, h: &mut u32, id: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        number(ui, w, 90.0, &format!("{id}-w"));
        ui.label(egui::RichText::new("×").font(font(14.0)).color(theme().dim));
        number(ui, h, 90.0, &format!("{id}-h"));
        ui.label(egui::RichText::new(tr("pixels")).font(font(12.0)).color(theme().dim));
    });
}
/// One of several sizes; pressed ones are white.
fn sizes(ui: &mut Ui, now: Option<u32>, all: &[u32], w: f32) -> Option<u32> {
    let mut hit = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let one = (w - 6.0 * (all.len() as f32 - 1.0)) / all.len() as f32;
        for s in all {
            let t = theme();
            let (r, b) = ui.allocate_exact_size(vec2(one, 32.0), Sense::click());
            let k = motion::ease(ui.ctx(), b.id.with("on"), now == Some(*s), 0.14);
            let h = motion::ease(ui.ctx(), b.id.with("h"), b.hovered(), 0.12);
            ui.painter().rect_filled(r, 9.0, t.raised.lerp_to_gamma(t.hover, h).lerp_to_gamma(t.chosen(), k));
            ui.painter().text(r.center(), Align2::CENTER_CENTER, s, bold(13.0), t.text);
            b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, s.to_string()));
            if b.clicked() { hit = Some(*s); }
        }
    });
    hit
}

fn body(ui: &mut Ui, st: &mut Studio, d: &mut Dialog, width: f32) -> Then {
    match d {
        Dialog::New { w, h, crisp, tiling } => {
            head(ui, if *crisp { tr("New pixel art") } else if *tiling { tr("New seamless pattern") } else { tr("New image") });
            let all: &[u32] = if *crisp { &[16, 32, 64, 128, 256] } else { &[512, 1024, 2048, 4096] };
            if let Some(s) = sizes(ui, (w == h).then_some(*w), all, width) { (*w, *h) = (s, s); }
            two(ui, w, h, "new");
            ui.add_space(4.0);
            if toggle(ui, crisp, tr("Pixel art")).changed() { let s = if *crisp { 32 } else { 1024 }; (*w, *h) = (s, s); }
            toggle(ui, tiling, tr("Tiles seamlessly"));
            let (w, h, c, l) = (*w, *h, *crisp, *tiling);
            match foot(ui, true, tr("Create"), true) { (true, _) => go(move |s| s.next(Next::New { w, h, crisp: c, tiling: l })), (_, true) => Close, _ => Keep }
        }
        Dialog::Texture { mesh, path, side, crisp, unwrap, state } => {
            head(ui, &mesh.name.clone());
            note(ui, &format!("{} {}", group(mesh.len()), tr("triangles")));
            ui.add_space(2.0);
            title(ui, tr("Texture size"));
            let all: &[u32] = if *crisp { &[32, 64, 128, 256, 512] } else { &[512, 1024, 2048, 4096] };
            if let Some(s) = sizes(ui, Some(*side), all, width) { *side = s; }
            if toggle(ui, crisp, tr("Pixel art")).changed() { *side = if *crisp { 128 } else { 1024 }; }
            match state {
                UvState::Good => { toggle(ui, unwrap, tr("Unwrap automatically")); note(ui, tr("This model already has UVs. Leave this off to keep them.")); }
                UvState::Missing => { *unwrap = true; ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover()); UNWRAP.paint(ui.painter(), r.center(), 16.0, false, theme().dim); note(ui, tr("This model has no UVs yet, so they will be made for you.")); }); }
                _ => { toggle(ui, unwrap, tr("Unwrap automatically")); note(ui, tr("This model's UVs overlap, so paint would show up twice. Unwrapping fixes that.")); }
            }
            let (m, p, s, c, u) = (mesh.clone(), path.clone(), *side, *crisp, *unwrap);
            match foot(ui, true, tr("Start painting"), true) { (true, _) => go(move |st| st.start_model(m, p, s, c, u)), (_, true) => Close, _ => Keep }
        }
        Dialog::Size { w, h, scale } => {
            head(ui, tr("Canvas size"));
            let model = st.has_model();
            let small = st.crisp();
            let square = w == h;
            if let Some(s) = sizes(ui, square.then_some(*w), if small { &[16, 32, 64, 128, 256] } else { &[512, 1024, 2048, 4096] }, width) { (*w, *h) = (s, s); }
            if !model { two(ui, w, h, "size"); pick(ui, scale, &[(true, tr("Scale image")), (false, tr("Crop or extend"))], width); }
            let (w, h, s) = (*w, *h, *scale);
            match foot(ui, true, tr("Resize"), true) { (true, _) => go(move |st| st.resize(w, h, s)), (_, true) => Close, _ => Keep }
        }
        Dialog::Export(e) => export(ui, st, e, width),
        Dialog::Settings => { settings(ui, st, width); if foot(ui, false, tr("Done"), true).0 { Close } else { Keep } }
        Dialog::Keys => { keys(ui, width, st.class.is_some()); if foot(ui, false, tr("Done"), true).0 { Close } else { Keep } }
        Dialog::Blender => crate::ui::dialogs::blender(ui, st, width),
        Dialog::Unsaved(n) => {
            head(ui, tr("Save changes?"));
            let name = st.doc.as_ref().map_or(String::new(), |d| d.name.clone());
            note(ui, &format!("“{name}” {}", tr("has unsaved changes.")));
            ui.add_space(8.0);
            let mut then = Keep;
            let n = n.clone();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let m = n.clone();
                if button(ui, Some(SAVE), tr("Save"), true).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) { then = go(move |s| s.save(Some(m))); }
                if button(ui, None, tr("Don't save"), false).clicked() { then = go(move |s| { if let Some(d) = &mut s.doc { d.saved = s.engine.edits; } s.engine.drop_lift(false); s.follow(n) }); }
                if button(ui, None, tr("Cancel"), false).clicked() { then = Close; }
            });
            then
        }
    }
}
fn group(n: usize) -> String { let s = n.to_string(); let mut o = String::new(); for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { o.push(if crate::i18n::now() == Lang::Vi { '.' } else { ',' }); } o.push(c); } o }

fn export(ui: &mut Ui, st: &mut Studio, e: &mut Export, width: f32) -> Then {
    let t = theme();
    head(ui, tr("Export"));
    let s = &st.engine.state;
    let model = s.mesh.is_some();
    let mats: Vec<_> = s.layers.iter().filter(|l| l.visible && l.mat.on).map(|l| l.mat).collect();
    let vectors = s.layers.iter().any(|l| l.visible && matches!(l.kind, crate::engine::doc::Kind::Vector(_)));
    let row = |ui: &mut Ui, on: &mut bool, name: &str, file: String, tip: &str| { let r = toggle(ui, on, name); let g = ui.painter().layout_no_wrap(name.into(), font(13.0), t.text); let left = r.rect.left() + g.size().x + 10.0; ui.painter().with_clip_rect(Rect::from_min_max(pos2(left, r.rect.top()), pos2(r.rect.right() - 40.0, r.rect.bottom()))).text(pos2(left, r.rect.center().y), Align2::LEFT_CENTER, file, font(11.5), t.dim); if !tip.is_empty() { r.on_hover_text(tip); } };
    let n = e.name.clone();
    if model { row(ui, &mut e.glb, tr("Painted model"), format!("{n}.glb"), tr("One file with everything inside. Drag it into Godot")); }
    row(ui, &mut e.color, if model { tr("Color texture") } else { tr("Image") }, format!("{n}.png"), "");
    if !mats.is_empty() { row(ui, &mut e.orm, tr("Shine and metal map"), format!("{n}_orm.png"), ""); }
    if mats.iter().any(|m| m.bump > 0.0 || m.raise != 0.0) { row(ui, &mut e.normal, tr("Bump depth"), format!("{n}_normal.png"), ""); }
    if mats.iter().any(|m| m.glow > 0.0) { row(ui, &mut e.glow, tr("Glow"), format!("{n}_glow.png"), ""); }
    if vectors && !model {
        if s.has_visible_adjustments() {
            e.svg = false;
            note(ui, tr("Turn off adjustment layers to export editable SVG, or export PNG."));
        } else { row(ui, &mut e.svg, tr("Vector shapes"), format!("{n}.svg"), tr("Shapes that stay sharp at any size")); }
    } else if s.has_visible_adjustments() { e.svg = false; }
    if st.crisp() && !model { ui.add_space(2.0); let mut k = e.scale; let scales=[(1,"1×"),(2,"2×"),(4,"4×"),(8,"8×"),(16,"16×")]; let options:Vec<_>=scales.into_iter().filter(|(k,_)|crate::io::export_dimensions(s.w,s.h,*k).is_some()).collect(); if crate::io::export_dimensions(s.w,s.h,k).is_none(){k=1;e.scale=1;} if pick(ui, &mut k, &options, width) { e.scale = k; } if let Some((w,h))=crate::io::export_dimensions(s.w,s.h,e.scale){note(ui,&format!("{w} × {h} {}",tr("pixels")));} if options.len()<scales.len(){note(ui,tr("Larger scales exceed the safe export size"));} } else { e.scale=1; }
    ui.add_space(4.0);
    let mut then = Keep;
    let (r, b) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    let h = motion::ease(ui.ctx(), b.id.with("h"), b.hovered(), 0.12);
    ui.painter().rect_filled(r, 11.0, t.raised.lerp_to_gamma(t.hover, h));
    FOLDER.live(ui.painter(), &b, pos2(r.left() + 22.0, r.center().y), 17.0, false, t.text);
    let p = ui.painter().with_clip_rect(r.shrink2(vec2(12.0, 0.0)));
    p.text(pos2(r.left() + 42.0, r.center().y - 8.0), Align2::LEFT_CENTER, tr("Save as"), font(11.0), t.dim);
    let path = e.dir.join(&e.name).display().to_string();
    let short = if path.chars().count() > 46 { format!("…{}", path.chars().rev().take(45).collect::<Vec<_>>().into_iter().rev().collect::<String>()) } else { path };
    p.text(pos2(r.left() + 42.0, r.center().y + 8.0), Align2::LEFT_CENTER, short, font(12.5), t.text);
    b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Save as")));
    let any = (e.color || e.orm || e.normal || e.glow || e.glb || e.svg) && crate::io::export_dimensions(s.w,s.h,e.scale).is_some();
    if b.clicked() { st.choose(Want::Folder, None); }
    note(ui, tr("Next time, press Ctrl+E to export the same way."));
    let x = e.clone();
    match foot(ui, true, tr("Export"), any) { (true, _) => then = go(move |s| s.export(x)), (_, true) => then = Close, _ => {} }
    then
}

fn settings(ui: &mut Ui, st: &mut Studio, width: f32) {
    let t = theme();
    head(ui, tr("Settings"));
    title(ui, tr("Language"));
    let mut l = st.set.lang;
    if pick(ui, &mut l, &[(Lang::En, "English"), (Lang::Vi, "Tiếng Việt")], width) { st.set.lang = l; crate::i18n::set(l); }
    title(ui, tr("Appearance"));
    let mut d = st.set.dark;
    if pick(ui, &mut d, &[(true, tr("Dark")), (false, tr("Light"))], width) { st.set.dark = d; }
    toggle(ui, &mut st.set.calm, tr("Reduce motion"));
    toggle(ui, &mut st.set.large, tr("Larger interface"));
    rule(ui);
    title(ui, tr("Pen"));
    note(ui, tr("Adjust how firmly you need to press, then try it below."));
    slide(ui, &mut st.set.press, Slide { name: tr("Pressure"), min: 0.35, max: 2.6, curve: false, show: &|v| tr(if v < 0.8 { "light" } else if v < 1.3 { "normal" } else { "firm" }).into() }, width);
    pen_box(ui, st, width);
    ui.add_space(2.0);
    note(ui, tr("Lower pen button"));
    let mut p = st.set.pen;
    if pick(ui, &mut p, &[(PenButton::View, tr("Move view")), (PenButton::Pick, tr("Pick color")), (PenButton::Erase, tr("Erase")), (PenButton::Colors, tr("Colors"))], width) { st.set.pen = p; }
    rule(ui);
    let i = st.gpu.adapter.get_info();
    let (bytes, used) = st.engine.pool.size();
    let _ = (used, t);
    note(ui, &format!("{} {} · {} · {:.0} MB", crate::brand::NAME, crate::brand::VERSION, i.name, bytes as f64 / 1048576.0));
}
/// Shows the pressure as it comes in, as a line that gets thicker.
fn pen_box(ui: &mut Ui, st: &mut Studio, width: f32) {
    let t = theme();
    let (r, resp) = ui.allocate_exact_size(vec2(width, 92.0), Sense::drag());
    ui.painter().rect_filled(r, 11.0, t.raised);
    let id = Id::unique("pen-box");
    let mut v: Vec<(egui::Pos2, f32)> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if resp.drag_started() { v.clear(); }
    if resp.dragged() && let Some(p) = resp.interact_pointer_pos() { let k = if st.hand.pen { st.hand.pressure } else { 0.5 }; v.push((p, k)); if v.len() > 900 { v.remove(0); } ui.data_mut(|d| d.insert_temp(id, v.clone())); }
    let p = ui.painter().with_clip_rect(r);
    let wide = |k: f32| 1.0 + 15.0 * k.clamp(0.0, 1.0).powf(st.set.press);
    for w in v.windows(2) { let (a, b) = (w[0], w[1]); let s = wide(b.1); p.line_segment([a.0, b.0], Stroke::new(s, t.text)); p.circle_filled(b.0, s * 0.5, t.text); }
    if v.is_empty() { p.text(r.center(), Align2::CENTER_CENTER, tr("Try your pen here"), font(12.5), t.dim); }
    else if !st.hand.pen { p.text(pos2(r.right() - 10.0, r.bottom() - 12.0), Align2::RIGHT_CENTER, tr("That was the mouse, not the pen"), font(11.0), t.dim); }
    else { p.text(pos2(r.right() - 10.0, r.bottom() - 12.0), Align2::RIGHT_CENTER, format!("{:.0}%", st.hand.pressure * 100.0), font(11.0), t.dim); }
}

fn keys(ui: &mut Ui, width: f32, course: bool) {
    let t=theme();
    head(ui,tr("Keyboard shortcuts"));
    let studio:[(&str,&[(&str,&str)]);4]=[
        ("Tools",&[("B","Brush"),("E","Eraser"),("S","Smudge"),("G","Fill"),("D","Gradient"),("I","Pick color"),("M","Select"),("J","Cut parts"),("V","Move"),("U","Shapes"),("K","Stickers"),("P","Perspective"),("1–8","Brushes")]),
        ("Painting",&[("[ ] / , .","Brush size"),("F","Drag to resize the brush"),("Alt","Pick a color while painting"),("Shift","Straight line from the last stroke"),("C","Colors at the pointer"),("X","Swap colors"),("H","Toggle left/right symmetry"),("Ctrl+Z","Undo"),("Ctrl+Shift+Z / Ctrl+Y","Redo"),("Enter","Finish curve, apply move or gradient"),("Esc","Cancel current action")]),
        ("View",&[("Space","Pan the texture, orbit the model"),("Middle mouse","Same, with a mouse"),("Scroll / + −","Zoom"),("Shift+Space","Rotate view / shift model"),("Ctrl+Space","Drag to zoom"),("0 / Home / Num 0 / Num .","Fit to view"),("Numpad 1 3 7","Front, right, top"),("N","Mirror the view"),("L","Switch lighting"),("W","Show edges"),("R","Reference pictures"),("Tab","Hide the interface"),("F11","Full screen"),("F1","Keyboard shortcuts")]),
        ("File and selection",&[("Ctrl+N","New…"),("Ctrl+O","Open…"),("Ctrl+S","Save"),("Ctrl+Shift+S","Save as…"),("Ctrl+E","Export again"),("Ctrl+Shift+E","Export…"),("Ctrl+P","Send to Ply"),("Ctrl+,","Settings"),("Ctrl+Q / Ctrl+W","Close Smock"),("Ctrl+C / Ctrl+V","Copy and paste"),("Ctrl+X","Cut"),("Ctrl+A","Select all"),("Ctrl+D","Deselect"),("Ctrl+I","Invert selection"),("Del / Backspace","Delete selected content"),("Ctrl+Shift+N","New layer"),("Ctrl+click / Shift+click","Choose several layers"),("Ctrl+G","New layer group"),("Ctrl+L","Lock or unlock layer"),("Ctrl+Shift+M","Add or edit layer mask"),("Ctrl+J","Duplicate layer, or copy the selection to one"),("Ctrl+Shift+J","Cut selection to new layer"),("Ctrl+M","Merge down"),("Arrow keys","Move selection"),("Shift+Arrow keys","Move selection farther")]),
    ];
    let lessons:[(&str,&[(&str,&str)]);4]=[
        ("Tools",&[("B","Brush"),("E","Eraser"),("S","Smudge"),("G","Fill"),("I","Pick color")]),
        ("Painting",&[("[ ] / , .","Brush size"),("Ctrl+Z","Undo"),("H","Symmetry"),("P","Perspective lines")]),
        ("View",&[("Space","Pan"),("0","Fit to view"),("F11","Full screen"),("F1","Keyboard shortcuts")]),
        ("Course navigation",&[("Enter","Next step"),("Esc","Back to lessons"),("Ctrl+,","Settings"),("Ctrl+Q / Ctrl+W","Close Smock")]),
    ];
    let list=if course{lessons}else{studio};
    let columns=if width<580.0{1}else{2};
    let half=if columns==1{width}else{(width-28.0)*0.5};
    egui::Grid::new("keys").spacing(vec2(28.0,18.0)).show(ui,|ui|for(i,(name,rows))in list.iter().enumerate(){
        ui.vertical(|ui|{
            ui.set_width(half);ui.spacing_mut().item_spacing.y=3.0;
            title(ui,crate::i18n::find(name));
            for (key,what) in *rows {
                let k=ui.painter().layout_no_wrap(crate::i18n::find(key).into(),font(11.5),t.dim);
                let chip=k.size().x+14.0;
                let label=ui.painter().layout(crate::i18n::find(what).into(),font(12.5),t.text,(half-chip-10.0).max(72.0));
                let h=label.size().y.max(k.size().y+6.0).max(21.0);
                let (r,_)=ui.allocate_exact_size(vec2(half,h),Sense::hover());
                ui.painter().galley(pos2(r.left(),r.center().y-label.size().y*0.5),label,t.text);
                let b=Rect::from_center_size(pos2(r.right()-chip*0.5,r.center().y),vec2(chip,k.size().y+5.0));
                ui.painter().rect_filled(b,6.0,t.raised);
                ui.painter().galley(b.center()-k.size()*0.5,k,t.dim);
            }
        });
        if (i+1)%columns==0{ui.end_row();}
    });
}

fn blender(ui: &mut Ui, st: &mut Studio, width: f32) -> Then {
    let t = theme();
    head(ui, "Blender");
    let on = st.link.linked();
    let found: Vec<String> = { let id = Id::unique("blenders"); ui.data_mut(|d| d.get_temp_mut_or_insert_with(id, || (std::time::Instant::now(), crate::link::blenders().into_iter().map(|b| b.0).collect::<Vec<_>>())).1.clone()) };
    let step = |ui: &mut Ui, n: &str, done: bool, name: &str, text: &str| {
        let w = width - 38.0;
        let g = ui.painter().layout(text.into(), font(12.0), t.dim, w - 8.0);
        let (r, _) = ui.allocate_exact_size(vec2(width, g.size().y + 26.0), Sense::hover());
        let c = pos2(r.left() + 13.0, r.top() + 13.0);
        ui.painter().circle_filled(c, 12.0, if done { t.good } else { t.raised });
        if done { CHECK.paint(ui.painter(), c, 14.0, false, t.panel); } else { ui.painter().text(c, Align2::CENTER_CENTER, n, bold(12.0), t.text); }
        ui.painter().text(pos2(r.left() + 38.0, r.top() + 11.0), Align2::LEFT_CENTER, name, bold(13.5), t.text);
        ui.painter().galley(pos2(r.left() + 38.0, r.top() + 22.0), g, t.dim);
    };
    let added = st.set.blender && !found.is_empty();
    let where_ = if found.is_empty() { tr("No Blender found yet. Open Blender once, then come back here.").to_string() } else if added { format!("{} {}. {}", tr("Added to Blender"), found.join(", "), tr("Restart Blender if it is open.")) } else { format!("{} {}.", tr("Found Blender"), found.join(", ")) };
    step(ui, "1", added, tr("Add the button, once"), &where_);
    ui.horizontal(|ui| {
        ui.add_space(38.0);
        ui.spacing_mut().item_spacing.x = 8.0;
        if !added { if ui.add_enabled_ui(!found.is_empty(), |ui| button(ui, Some(PLUS), tr("Add to Blender"), true)).inner.clicked() { if crate::link::add_button().is_empty() { st.fail(tr("Could not write into Blender's folder")); } else { st.set.blender = true; } } }
        else if button(ui, None, tr("Remove"), false).clicked() { crate::link::remove_button(); st.set.blender = false; }
        if button(ui, Some(SAVE), tr("Save as a file…"), false).on_hover_text(tr("For adding it by hand: drag the file into Blender")).clicked() { st.choose(Want::Addon, None); }
    });
    ui.add_space(8.0);
    step(ui, "2", on, tr("Press Paint in Smock"), tr("Select your character in Blender. The button is at the top right of the 3D view."));
    ui.add_space(8.0);
    step(ui, "3", on && st.link.id.is_some(), tr("Paint"), tr("Your strokes appear in Blender as you paint. When you change the shape there, it changes here too, and the paint stays on."));
    if foot(ui, false, tr("Done"), true).0 { Close } else { Keep }
}
