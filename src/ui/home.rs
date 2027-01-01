//! The first screen: what to start with, and what was open before.
use super::{icons::*, theme::*, widgets::*, *};
use crate::studio::{Dialog, Next, Studio, Want, files::thumb_file};
use egui::{Color32, Sense, Stroke, StrokeKind};

pub fn show(ui: &mut Ui, st: &mut Studio, shelf: &mut Shelf) {
    let t = theme();
    let full = ui.max_rect();
    let mut do_: Option<Box<dyn FnOnce(&mut Studio)>> = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let w = (full.width() - 96.0).clamp(300.0, 940.0);
        let left = (full.width() - w) * 0.5;
        ui.add_space((full.height() * 0.09).clamp(18.0, 90.0));
        ui.horizontal(|ui| { ui.add_space(left); ui.vertical(|ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
            ui.label(egui::RichText::new(tr("What will you paint today?")).font(bold(30.0)));
            ui.add_space(8.0);
            // Something was left behind by a crash: that comes first.
            let more = Id::unique("older-rescues");
            let few = if ui.data(|d| d.get_temp::<bool>(more)).unwrap_or(false) { st.rescues.len() } else { 2 };
            for (i, r) in st.rescues.iter().enumerate().take(few) {
                let (b, _) = ui.allocate_exact_size(vec2(w, 56.0), Sense::hover());
                ui.painter().rect_filled(b, 13.0, t.raised);
                RECENT.paint(ui.painter(), pos2(b.left() + 26.0, b.center().y), 20.0, false, t.text);
                ui.painter().text(pos2(b.left() + 50.0, b.center().y - 8.0), Align2::LEFT_CENTER, format!("“{}”", r.name), bold(13.5), t.text);
                ui.painter().text(pos2(b.left() + 50.0, b.center().y + 10.0), Align2::LEFT_CENTER, tr("was not saved when the app closed"), font(12.0), t.dim);
                let mut u = ui.new_child(egui::UiBuilder::new().id_salt(("rescue", i)).max_rect(b.shrink(12.0)).layout(egui::Layout::right_to_left(egui::Align::Center)));
                if button(&mut u, None, tr("Restore"), true).clicked() { do_ = Some(Box::new(move |s| s.restore(i))); }
                if button(&mut u, None, tr("Discard"), false).clicked() { do_ = Some(Box::new(move |s| s.forget(i))); }
            }
            if st.rescues.len() > few && button(ui, None, tr("Show the older ones too"), false).clicked() { ui.data_mut(|d| d.insert_temp(more, true)); }
            // A board came before there was a picture: it goes with the next one.
            if st.refs.waiting && let Some(b) = &st.refs.board {
                let (r, _) = ui.allocate_exact_size(vec2(w, 56.0), Sense::hover());
                let k = motion::enter(ui.ctx(), Id::unique("board-waits"), 0.0, 0.25);
                ui.painter().rect_filled(r, 13.0, t.raised.gamma_multiply(k));
                IMAGES.paint(ui.painter(), pos2(r.left() + 26.0, r.center().y), 20.0, false, t.text.gamma_multiply(k));
                ui.painter().text(pos2(r.left() + 50.0, r.center().y - 8.0), Align2::LEFT_CENTER, format!("“{}”", b.name), bold(13.5), t.text.gamma_multiply(k));
                ui.painter().text(pos2(r.left() + 50.0, r.center().y + 10.0), Align2::LEFT_CENTER, tr("opens beside whatever you paint next"), font(12.0), t.dim.gamma_multiply(k));
                let mut u = ui.new_child(egui::UiBuilder::new().id_salt("board-waits").max_rect(r.shrink(16.0)).layout(egui::Layout::right_to_left(egui::Align::Center)));
                if small(&mut u, X, false, tr("Cancel")).clicked() { do_ = Some(Box::new(|s| s.drop_board())); }
            }
            // Two large ways in for characters, three small ones for everything else.
            let half = (w - 12.0) * 0.5;
            ui.horizontal(|ui| {
                if big(ui, vec2(half, 118.0), 0, LINK, tr("A character from Blender"), tr("Send it with one click, watch your paint appear live")).clicked() { do_ = Some(Box::new(|s| s.dialog = Some(Dialog::Blender))); }
                if big(ui, vec2(half, 118.0), 1, MODEL, tr("A model file"), tr("Open a .glb and paint right on it")).clicked() { do_ = Some(Box::new(|s| s.next(Next::Pick(Want::Model)))); }
            });
            let third = (w - 24.0) / 3.0;
            ui.horizontal(|ui| {
                if shortcut(wide(ui, third, 2, IMAGE, tr("Image"), tr("Icons, UI, concept art")),tr("Image"),"Ctrl+N").clicked() { do_ = Some(Box::new(|s| s.dialog = Some(Dialog::New { w: 1024, h: 1024, crisp: false, tiling: false }))); }
                if wide(ui, third, 3, PIXELS, tr("Pixel art"), tr("Sharp pixels, small canvas")).clicked() { do_ = Some(Box::new(|s| s.dialog = Some(Dialog::New { w: 32, h: 32, crisp: true, tiling: false }))); }
                if wide(ui, third, 4, TILE, tr("Seamless pattern"), tr("Walls, floors, cloth")).clicked() { do_ = Some(Box::new(|s| s.dialog = Some(Dialog::New { w: 512, h: 512, crisp: false, tiling: true }))); }
            });
            if wide(ui, w, 5, SCRIBBLE, tr("Learn to draw"), tr("Short lessons with a pen, from the first line to your own game art")).clicked() { do_ = Some(Box::new(|s| s.class_open())); }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tr("Recent")).font(bold(16.0)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if shortcut(button(ui, Some(FOLDER), tr("Open…"), false),tr("Open…"),"Ctrl+O").clicked() { do_ = Some(Box::new(|s| s.next(Next::Pick(Want::Open)))); });
            });
            if st.set.recent.is_empty() { note(ui, tr("Saved work shows up here. You can also drop a file anywhere in this window.")); }
            let n = ((w + 12.0) / 168.0).floor().max(2.0);
            let s = (w - 12.0 * (n - 1.0)) / n;
            ui.horizontal_wrapped(|ui| for (i, r) in st.set.recent.clone().into_iter().enumerate() {
                let (b, resp) = ui.allocate_exact_size(vec2(s, s * 0.78 + 30.0), Sense::click());
                let k = motion::enter(ui.ctx(), Id::unique(("recent", i)), 0.1 + i as f32 * 0.03, 0.3);
                let h = motion::ease(ui.ctx(), resp.id, resp.hovered(), 0.16);
                let b = b.translate(vec2(0.0, 10.0 * (1.0 - k) - 2.0 * h));
                ui.set_opacity(k);
                let pic = Rect::from_min_size(b.min, vec2(s, s * 0.78));
                ui.painter().rect_filled(pic, 12.0, t.raised);
                let f = thumb_file(&r.path);
                let stamp = std::fs::metadata(&f).and_then(|m| m.modified()).ok();
                if let Some(at) = stamp {
                    use std::hash::{DefaultHasher, Hash, Hasher};
                    let mut hash = DefaultHasher::new(); (&f, at).hash(&mut hash);
                    let img = shelf.get(ui.ctx(), (5, hash.finish()), || std::fs::read(&f).ok().and_then(|d| crate::io::picture(&d, 1024).ok()).unwrap_or((1, 1, vec![0; 4])));
                    let z = img.resolution_vec2();
                    // Fills the card, cut to fit.
                    let (a, c) = (z.x / z.y, pic.width() / pic.height());
                    let uv = if a > c { let k = c / a; Rect::from_min_max(pos2(0.5 - k * 0.5, 0.0), pos2(0.5 + k * 0.5, 1.0)) } else { let k = a / c; Rect::from_min_max(pos2(0.0, 0.5 - k * 0.5), pos2(1.0, 0.5 + k * 0.5)) };
                    egui::Image::new(&img).uv(uv).corner_radius(12).paint_at(ui, pic);
                }
                ui.painter().rect_stroke(pic, 12.0, Stroke::new(1.0 + 0.6 * h, t.line.lerp_to_gamma(t.text, h * 0.8)), StrokeKind::Inside);
                ui.painter().with_clip_rect(Rect::from_min_max(pos2(b.left(), pic.bottom()), b.max)).text(pos2(b.left() + 3.0, pic.bottom() + 16.0), Align2::LEFT_CENTER, &r.name, font(12.5), t.text);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &r.name));
                let p = r.path.clone();
                if resp.clicked() { do_ = Some(Box::new(move |s| s.next(Next::Open(p)))); }
                let p = r.path.clone();
                resp.context_menu(|ui| if item(ui, Some(X), tr("Remove from list"), "").clicked() { do_ = Some(Box::new(move |s| s.set.recent.retain(|r| r.path != p))); ui.close(); });
                ui.set_opacity(1.0);
            });
            ui.add_space(40.0);
        }); });
    });
    if let Some(f) = do_ { f(st); }
}

fn lift(ui: &Ui, resp: &egui::Response, r: Rect, i: usize) -> (Rect, f32) {
    let k = motion::enter(ui.ctx(), Id::unique(("card", i)), i as f32 * 0.04, 0.34);
    let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.16);
    let d = if resp.is_pointer_button_down_on() { 0.0 } else { 2.0 * h };
    (r.translate(vec2(0.0, 14.0 * (1.0 - k) - d)), h)
}
fn big(ui: &mut Ui, size: egui::Vec2, i: usize, icon: Icon, name: &str, what: &str) -> egui::Response {
    let t = theme();
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let (r, h) = lift(ui, &resp, r, i);
    ui.painter().rect_filled(r, 16.0, t.panel.lerp_to_gamma(t.raised, 0.75).lerp_to_gamma(t.hover, h));
    let c = pos2(r.left() + 38.0, r.top() + 36.0);
    ui.painter().rect_filled(Rect::from_center_size(c, vec2(44.0, 44.0)), 12.0, t.tile(icon.family()));
    icon.live(ui.painter(), &resp, c, 26.0, false, t.text);
    ui.painter().text(pos2(r.left() + 18.0, r.bottom() - 36.0), Align2::LEFT_CENTER, name, bold(15.0), t.text);
    let g = ui.painter().layout(what.into(), font(12.0), t.dim, r.width() - 30.0);
    ui.painter().galley(pos2(r.left() + 18.0, r.bottom() - 25.0), g, t.dim);
    RIGHT.live(ui.painter(), &resp, pos2(r.right() - 22.0, r.top() + 24.0), 16.0, false, Color32::TRANSPARENT.lerp_to_gamma(t.text, h));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    resp
}
fn wide(ui: &mut Ui, w: f32, i: usize, icon: Icon, name: &str, what: &str) -> egui::Response {
    let t = theme();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 62.0), Sense::click());
    let (r, h) = lift(ui, &resp, r, i);
    ui.painter().rect_filled(r, 14.0, t.panel.lerp_to_gamma(t.raised, 0.75).lerp_to_gamma(t.hover, h));
    icon.live(ui.painter(), &resp, pos2(r.left() + 30.0, r.center().y), 24.0, false, t.text);
    let p = ui.painter().with_clip_rect(r.shrink2(vec2(10.0, 0.0)));
    p.text(pos2(r.left() + 56.0, r.center().y - 9.0), Align2::LEFT_CENTER, name, bold(13.5), t.text);
    p.text(pos2(r.left() + 56.0, r.center().y + 9.0), Align2::LEFT_CENTER, what, font(11.5), t.dim);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    resp
}
