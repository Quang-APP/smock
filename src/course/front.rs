//! The course's own first page: the way from the first line to one's own game art.
use super::{Class, Wish, art, geo, ink::*, plan::{Two, plan}, room::{self, Run}, say2, store};
use crate::ui::{icons, motion, theme::*, widgets::*};
use egui::{Align2, Color32, Pos2, Rect, Sense, Ui, pos2, vec2 as ev};

#[derive(Clone, Copy, PartialEq)]
pub enum Page { Path, Practice, Past }

fn sign(p: &egui::Painter, name: &str, r: Rect, c: Color32, share: f32) {
    let (v, h) = art::drawing(name); let k = r.height() / 104.0; let to = |q: glam::Vec2| -> Pos2 { r.center() + ev(q.x - 50.0, q.y - 50.0) * k };
    let n = v.len() as f32;
    for (i, l) in v.iter().enumerate() { line(p, l, &to, (2.6 * k).max(1.4), if i < h { see(BLUE, 0.6) } else { c }, if share >= 1.0 { 1.0 } else { motion::soft(share * (n + 1.0) * 0.9 - i as f32 * 0.9) }); }
}

pub fn show(c: &mut Class, ui: &mut Ui, area: Rect) {
    let t = theme();
    ui.painter().rect_filled(area, egui::CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 }, if t.dark { Color32::from_gray(36) } else { t.panel });
    let mut u = ui.new_child(egui::UiBuilder::new().id_salt(("course", c.page as u8)).max_rect(area));
    egui::ScrollArea::vertical().id_salt(("course", c.page as u8)).auto_shrink([false, false]).show(&mut u, |ui| {
        let w = (area.width() - 80.0).clamp(300.0, 1040.0); let left = (area.width() - w) * 0.5;
        ui.add_space(26.0);
        ui.horizontal(|ui| { ui.add_space(left); ui.vertical(|ui| {
            ui.set_width(w); ui.spacing_mut().item_spacing = ev(12.0, 12.0);
            ui.horizontal(|ui| {
                if tool(ui, icons::LEFT, false, 32.0, say2("Back to painting\nEsc", "Về phần tô màu\nEsc")).clicked() { c.wish = Some(Wish::Leave); }
                ui.label(egui::RichText::new(say2("Learn to draw", "Học vẽ")).font(bold(28.0)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { let mut p = c.page; if pick(ui, &mut p, &[(Page::Path, say2("Lessons", "Bài học")), (Page::Practice, say2("Practice", "Luyện tập")), (Page::Past, say2("Progress", "Tiến bộ"))], 300.0) { c.page = p; c.works = None; } });
            });
            match c.page { Page::Path => path(c, ui, w), Page::Practice => practice(c, ui, w), Page::Past => past(c, ui, w) }
            ui.add_space(50.0);
        }); });
    });
}

fn path(c: &mut Class, ui: &mut Ui, w: f32) {
    let t = theme();
    let p = plan();
    let done = |c: &Class, id: &str| c.store.p.done.contains_key(id);
    let next = p.lessons.iter().position(|l| !l.steps.is_empty() && !done(c, l.id));
    let mut open = None;
    // What comes next, large.
    if let Some(i) = next {
        let l = &p.lessons[i];
        let (r, resp) = ui.allocate_exact_size(ev(w, 172.0), Sense::click());
        let k = motion::enter(ui.ctx(), egui::Id::unique("next"), 0.0, 0.34); let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.16);
        let r = r.translate(ev(0.0, 14.0 * (1.0 - k) - 2.0 * h));
        ui.painter().rect_filled(r, 18.0, PAPER);
        let a = Rect::from_min_size(r.min, ev(230.0, r.height())).shrink(18.0);
        let u = motion::enter(ui.ctx(), egui::Id::unique(("sign", i, resp.hovered())), 0.1, 1.5); sign(ui.painter(), l.art, a, INK, u);
        let x = a.right() + 26.0; let started = c.store.p.at.contains_key(l.id);
        ui.painter().text(pos2(x, r.top() + 34.0), Align2::LEFT_CENTER, format!("{} {}{}", say2("Lesson", "Bài"), i + 1, if started { say2(", continue", ", học tiếp") } else { "" }), font(13.0), Color32::from_gray(110));
        ui.painter().text(pos2(x, r.top() + 60.0), Align2::LEFT_CENTER, l.name.s(), bold(24.0), INK);
        let g = ui.painter().layout(l.goal.s().into(), font(14.0), Color32::from_gray(80), r.right() - x - 190.0); ui.painter().galley(pos2(x, r.top() + 82.0), g, INK);
        let b = Rect::from_center_size(pos2(r.right() - 98.0, r.center().y), ev(136.0, 44.0)); ui.painter().rect_filled(b, 13.0, INK.lerp_to_gamma(Color32::BLACK, h)); ui.painter().text(b.center(), Align2::CENTER_CENTER, if started { say2("Continue", "Học tiếp") } else { say2("Start", "Bắt đầu") }, bold(15.0), PAPER);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, l.name.s()));
        if resp.clicked() { open = Some(i); }
    }
    let due = c.store.due_skills();
    if !due.is_empty() && next.is_none_or(|n| n > 1) { ui.horizontal(|ui| { note(ui, say2("Worth repeating today:", "Hôm nay nên ôn:")); for s in due.iter().take(4) { if button(ui, Some(icons::RESET), room::name_of(s), false).clicked() && let Some(r) = Run::practise(s, &c.store) { c.run = Some(r); } } }); }
    else if done(c, "straight") && c.store.p.free * 5 < c.store.p.done.len() as u32 { note(ui, say2("You've been practising well. Take an evening to draw just what you like.", "Bạn luyện đều rồi đó. Dành một buổi chỉ để vẽ thứ mình thích nhé.")); }
    let cols = ((w + 12.0) / 200.0).floor().max(2.0); let cw = ((w - 12.0 * (cols - 1.0)) / cols - 0.5).floor();
    for (si, s) in p.stages.iter().enumerate() {
        ui.add_space(14.0);
        let mine: Vec<usize> = (0..p.lessons.len()).filter(|i| p.lessons[*i].stage == si).collect();
        let n = mine.iter().filter(|i| done(c, p.lessons[**i].id)).count();
        ui.horizontal(|ui| { ui.label(egui::RichText::new(format!("{}. {}", si + 1, s.name.s())).font(bold(18.0))); if !mine.is_empty() { ui.label(egui::RichText::new(format!("{n} / {}", mine.len())).color(t.dim)); } });
        note(ui, s.goal.s()); if !s.end.0.is_empty() { note(ui, &format!("{} {}", say2("At the end:", "Cuối chặng:"), s.end.s())); }
        if mine.is_empty() { ui.add_space(-2.0); let names: Vec<&str> = s.soon.iter().map(Two::s).collect(); let g = egui::Frame::new().fill(t.raised.gamma_multiply(0.6)).corner_radius(12).inner_margin(14); g.show(ui, |ui| { ui.set_width(w - 28.0); ui.label(egui::RichText::new(format!("{}  {}", say2("Not made yet. Planned:", "Chưa làm. Dự định:"), names.join("  ·  "))).font(font(12.5)).color(t.dim)); }); continue; }
        ui.horizontal_wrapped(|ui| for i in mine {
            let l = &p.lessons[i];
            let (r, resp) = ui.allocate_exact_size(ev(cw, 158.0), Sense::click());
            let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.16); let ok = done(c, l.id); let r = r.translate(ev(0.0, -2.0 * h));
            if !ui.is_rect_visible(r) { continue; }
            ui.painter().rect_filled(r, 14.0, t.panel.lerp_to_gamma(t.raised, 0.8).lerp_to_gamma(t.hover, h));
            let pic = Rect::from_min_size(r.min, ev(r.width(), 100.0)).shrink(12.0);
            let u = if resp.hovered() { motion::enter(ui.ctx(), resp.id.with("draw"), 0.0, 1.1) } else { 1.0 };
            sign(ui.painter(), l.art, pic, t.text.gamma_multiply(if ok || next == Some(i) { 0.95 } else { 0.6 }), u);
            ui.painter().text(pos2(r.left() + 13.0, r.top() + 16.0), Align2::LEFT_CENTER, format!("{}", i + 1), font(11.5), t.dim);
            if ok { let q = pos2(r.right() - 18.0, r.top() + 18.0); ui.painter().circle_filled(q, 9.0, t.good); icons::CHECK.paint(ui.painter(), q, 12.0, true, t.panel); }
            let g = ui.painter().layout(l.name.s().into(), bold(13.0), t.text, r.width() - 24.0); ui.painter().galley(pos2(r.left() + 13.0, r.bottom() - 50.0), g, t.text);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, l.name.s()));
            if resp.on_hover_text(l.goal.s()).clicked() { open = Some(i); }
        });
    }
    ui.add_space(12.0);
    note(ui, say2("This course measures what can be measured: how steady a line is, how far off an angle, whether a form stands right in space. It can't tell whether a drawing is beautiful. For that, show it to people.", "Khóa này chỉ đo được thứ đo được: nét có đều không, góc lệch bao nhiêu, khối có đứng đúng trong không gian không. Nó không biết tranh đẹp hay chưa. Cái đó bạn hãy đưa cho người khác xem."));
    if let Some(i) = open { c.run = Some(Run::lesson(i, &c.store)); }
}

fn practice(c: &mut Class, ui: &mut Ui, w: f32) {
    let t = theme();
    note(ui, say2("Every page is new. Stop whenever you like; a few minutes a day beat an hour a week.", "Trang nào cũng mới. Muốn dừng lúc nào thì dừng, mỗi ngày vài phút hơn mỗi tuần một tiếng."));
    let mut all: Vec<String> = vec![];
    for l in &plan().lessons { for s in &l.steps { if let super::plan::Step::Drill { kind, with, .. } = s { let k = room::skill(kind, with); if !all.iter().any(|a| room::name_of(a) == room::name_of(&k)) { all.push(k); } } } }
    let cols = (w / 250.0).floor().max(1.0); let cw = ((w - 12.0 * (cols - 1.0)) / cols - 0.5).floor();
    let due = c.store.due_skills();
    ui.horizontal_wrapped(|ui| for s in all {
        let (r, resp) = ui.allocate_exact_size(ev(cw, 66.0), Sense::click()); let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.16);
        ui.painter().rect_filled(r, 13.0, t.panel.lerp_to_gamma(t.raised, 0.8).lerp_to_gamma(t.hover, h));
        ui.painter().text(pos2(r.left() + 16.0, r.top() + 23.0), Align2::LEFT_CENTER, room::name_of(&s), bold(14.0), t.text);
        let k = c.store.p.skills.get(&s); let x = match k { None => say2("Not tried yet", "Chưa thử").to_string(), Some(k) if k.weak => say2("Needs some more", "Cần thêm chút nữa").into(), Some(_) if due.contains(&s) => say2("Time to repeat", "Tới lúc ôn lại").into(), Some(k) => format!("{} {}", say2("Good pages:", "Số trang đạt:"), k.good) };
        ui.painter().text(pos2(r.left() + 16.0, r.top() + 44.0), Align2::LEFT_CENTER, x, font(12.0), t.dim);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, room::name_of(&s)));
        if resp.clicked() && let Some(r) = Run::practise(&s, &c.store) { c.run = Some(r); }
    });
}

fn past(c: &mut Class, ui: &mut Ui, w: f32) {
    let t = theme();
    if c.works.is_none() { c.works = Some(c.store.works()); }
    let works = c.works.as_ref().unwrap();
    let days = c.store.p.days.len(); let min: f32 = c.store.p.days.values().sum();
    ui.horizontal(|ui| for (n, x) in [(format!("{}", c.store.p.done.len()), say2("lessons", "bài đã xong")), (format!("{days}"), say2("days", "ngày luyện")), (format!("{:.0}", min + 0.0), say2("minutes", "phút")), (format!("{}", works.iter().map(|w| w.strokes.len()).sum::<usize>()), say2("strokes", "nét đã vẽ"))] { let (r, _) = ui.allocate_exact_size(ev((w - 36.0) / 4.0, 76.0), Sense::hover()); ui.painter().rect_filled(r, 13.0, t.raised.gamma_multiply(0.7)); ui.painter().text(r.center() - ev(0.0, 10.0), Align2::CENTER_CENTER, n, bold(24.0), t.text); ui.painter().text(r.center() + ev(0.0, 18.0), Align2::CENTER_CENTER, x, font(12.0), t.dim); });
    let mut kinds: Vec<&str> = vec![]; for w in works { if !kinds.contains(&w.kind.as_str()) { kinds.push(&w.kind); } }
    if kinds.is_empty() { note(ui, say2("Your drawings are kept here, so that you can see how far you've come.", "Bài vẽ của bạn được giữ ở đây, để bạn thấy mình đã đi được bao xa.")); return; }
    for k in kinds {
        let v: Vec<&store::Work> = works.iter().filter(|w| w.kind == k).collect(); let (a, b) = (v[0], v[v.len() - 1]);
        ui.add_space(8.0); ui.label(egui::RichText::new(if k == "free" { say2("Your own drawings", "Bài vẽ tự do") } else { room::name_of(k) }).font(bold(15.0)));
        let show: Vec<(&store::Work, String)> = if k == "free" { v.iter().rev().take(3).map(|w| (*w, String::new())).collect() } else if v.len() > 1 { vec![(a, say2("the first time", "lần đầu").to_string()), (b, say2("the last time", "lần mới nhất").to_string())] } else { vec![(a, say2("the first time", "lần đầu").to_string())] };
        ui.horizontal(|ui| for (x, cap) in &show { let s = (w - 24.0) / 3.0; let (r, _) = ui.allocate_exact_size(ev(s, s * 0.667), Sense::hover()); if !ui.is_rect_visible(r) { continue; } ui.painter().rect_filled(r, 12.0, PAPER); let k = r.width() / 1200.0; let p = ui.painter().with_clip_rect(r); let to = |q: glam::Vec2| r.min + ev(q.x, q.y) * k; if let Some((w, h, px)) = &x.small { let id = egui::Id::unique(("small", x.day, x.step, x.lesson.as_str(), px.len(), px.iter().step_by(97).map(|v| *v as u64).sum::<u64>())); let t = ui.data_mut(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| { let t = ui.ctx().load_texture("small", egui::ColorImage::from_rgb([*w as usize, *h as usize], px), egui::TextureOptions::LINEAR); ui.data_mut(|d| d.insert_temp(id, t.clone())); t }); p.add(egui::epaint::RectShape::filled(r, 12.0, Color32::WHITE).with_texture(t.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))); } for s in &x.strokes { stroke(&p, s, &to, k.max(0.27), INK); } p.text(r.left_bottom() + ev(12.0, -16.0), Align2::LEFT_CENTER, cap, font(12.0), Color32::from_gray(120)); });
        // The way from then to now: lower is better, so it is drawn upside down.
        if k != "free" && v.len() > 2 { let (r, _) = ui.allocate_exact_size(ev(w, 46.0), Sense::hover()); let n = v.len(); let y = |m: f32| r.bottom() - 6.0 - (1.0 - (m / 3.0).min(1.0)) * 36.0; let q: Vec<glam::Vec2> = v.iter().enumerate().map(|(i, w)| glam::vec2(r.left() + 6.0 + (r.width() - 12.0) * i as f32 / (n - 1) as f32, y(w.miss))).collect(); let to = |p: glam::Vec2| pos2(p.x, p.y); line(ui.painter(), &q, &to, 2.0, t.dim, 1.0); let e = q[n - 1]; ui.painter().circle_filled(to(e), 4.0, t.text); }
    }
    let _ = geo::long(&[]);
}
