//! The course's own first page: the way from the first line to one's own game art.
use super::{Class, Wish, art, geo, ink::*, plan::{Track, plan}, room::{self, Run}, say2, store};
use crate::ui::{icons, motion, theme::*, widgets::*};
use egui::{Align2, Color32, Pos2, Rect, Sense, Ui, pos2, vec2 as ev};

#[derive(Clone, Copy, PartialEq)]
pub enum Page { Path, Practice, Past }

fn sign(p: &egui::Painter, name: &str, r: Rect, c: Color32, share: f32) {
    let (v, h) = art::drawing(name); let k = r.height().min(r.width()) / 104.0; let to = |q: glam::Vec2| -> Pos2 { r.center() + ev(q.x - 50.0, q.y - 50.0) * k };
    let n = v.len() as f32;
    for (i, l) in v.iter().enumerate() { line(p, l, &to, (2.6 * k).max(1.4), if i < h { see(BLUE, 0.6) } else { c }, if share >= 1.0 { 1.0 } else { motion::soft(share * (n + 1.0) * 0.9 - i as f32 * 0.9) }); }
}

pub fn show(c: &mut Class, ui: &mut Ui, area: Rect) {
    let t = theme();
    ui.painter().rect_filled(area, egui::CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 }, if t.dark { Color32::from_gray(36) } else { t.panel });
    let mut u = ui.new_child(egui::UiBuilder::new().id_salt(("course", c.page as u8)).max_rect(area));
    egui::ScrollArea::vertical().id_salt(("course", c.page as u8)).auto_shrink([false, false]).show(&mut u, |ui| {
        let w = (area.width() - 48.0).clamp(1.0, 1040.0); let left = (area.width() - w).max(0.0) * 0.5;
        ui.add_space(26.0);
        ui.horizontal(|ui| { ui.add_space(left); ui.vertical(|ui| {
            ui.set_width(w); ui.spacing_mut().item_spacing = ev(12.0, 12.0);
            ui.horizontal_wrapped(|ui| {
                if tool(ui, icons::LEFT, false, 32.0, say2("Back to painting\nEsc", "Về phần tô màu\nEsc")).clicked() { c.wish = Some(Wish::Leave); }
                ui.label(egui::RichText::new(say2("Learn to draw", "Học vẽ")).font(bold(26.0)));
                let tabs = |ui: &mut Ui, c: &mut Class| { let mut p = c.page; if pick(ui, &mut p, &[(Page::Path, say2("Lessons", "Bài học")), (Page::Practice, say2("Practice", "Luyện tập")), (Page::Past, say2("Progress", "Tiến bộ"))], w.min(300.0)) { c.page = p; } };
                if w >= 620.0 { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| tabs(ui,c)); }
                else { tabs(ui,c); }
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
    let mut track = c.track;
    let track_width = w.min(440.0);
    if pick(ui, &mut track, &[(Track::Fundamentals, say2("Fundamentals", "Nền tảng")), (Track::Tools, say2("Digital tools", "Công cụ vẽ")), (Track::Game, say2("Game art", "Đồ họa game"))], track_width) { c.track = track; }
    let selected = c.track; let this_track = |l: &super::plan::Lesson| !l.steps.is_empty() && l.track() == selected;
    let track_indices: Vec<usize> = p.lessons.iter().enumerate().filter_map(|(i,l)| this_track(l).then_some(i)).collect();
    let all = track_indices.len();
    let ordinal = |i| track_indices.binary_search(&i).map_or(0, |j| j + 1);
    let practiced = p.lessons.iter().filter(|l| this_track(l) && done(c,l.id)).count();
    let intro = match c.track {
        Track::Fundamentals => say2("Observation, form, perspective, values, color and figures. Alternate drills with real studies.", "Quan sát, hình khối, phối cảnh, sáng tối, màu và dáng người. Xen kẽ bài tập với nghiên cứu mẫu thật."),
        Track::Tools => say2("Optional painting techniques. Learn them when your painting needs them.", "Kỹ thuật vẽ số tùy chọn. Học khi tranh của bạn cần."),
        Track::Game => say2("Optional specialization for readable assets and a game-ready workflow.", "Nhánh tùy chọn về tài nguyên đồ họa dễ đọc và quy trình làm game."),
    };
    note(ui,intro);
    ui.label(egui::RichText::new(format!("{practiced} / {all} {}",say2("practiced","bài đã luyện"))).font(font(12.0)).color(t.dim));
    let next = p.lessons.iter().position(|l| this_track(l) && !done(c, l.id));
    let mut open = None;
    // What comes next, large.
    if let Some(i) = next {
        let l = &p.lessons[i];
        let (r, resp) = ui.allocate_exact_size(ev(w, 172.0), Sense::click());
        let k = motion::enter(ui.ctx(), egui::Id::unique("next"), 0.0, 0.34); let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.16);
        let r = r.translate(ev(0.0, 14.0 * (1.0 - k) - 2.0 * h));
        ui.painter().rect_filled(r, 18.0, PAPER);
        let wide = w >= 640.0;
        let show_art = w >= 400.0;
        let art_w = if wide { 170.0 } else { 94.0 };
        let p = ui.painter().with_clip_rect(r.shrink(2.0));
        let x = if show_art {
            let a = Rect::from_min_size(r.min, ev(art_w, r.height())).shrink(12.0);
            let u = motion::enter(ui.ctx(), egui::Id::unique(("sign", i, resp.hovered())), 0.1, 1.5); sign(&p.with_clip_rect(a), l.art, a, INK, u);
            r.left() + art_w + 10.0
        } else { r.left() + 14.0 };
        let started = c.store.p.at.contains_key(l.id);
        let width = (r.right() - x - if wide { 160.0 } else { 14.0 }).max(20.0);
        p.text(pos2(x, r.top() + 22.0), Align2::LEFT_CENTER, format!("{} {}", say2("Lesson", "Bài"), ordinal(i)), font(12.0), Color32::from_gray(110));
        let title = p.layout(l.name.s().into(), bold(if wide { 23.0 } else { 17.0 }), INK, width);
        let bottom = r.top() + 36.0 + title.size().y;
        p.galley(pos2(x, r.top()+36.0), title, INK);
        let clip = Rect::from_min_max(pos2(x, bottom + 5.0), pos2(x + width, if wide {r.bottom()-12.0} else {r.bottom()-48.0}));
        if clip.is_positive() {
            let g = p.layout(l.goal.s().into(), font(13.0), Color32::from_gray(80), width);
            p.with_clip_rect(clip.intersect(r)).galley(clip.min, g, INK);
        }
        let b = if wide { Rect::from_center_size(pos2(r.right()-75.0,r.center().y), ev(114.0,42.0)) }
                else { Rect::from_min_size(pos2(x,r.bottom()-40.0),ev(width.min(114.0),29.0)) };
        p.rect_filled(b, 10.0, INK.lerp_to_gamma(Color32::BLACK,h));
        p.text(b.center(),Align2::CENTER_CENTER,if started {say2("Continue","Học tiếp")} else {say2("Start","Bắt đầu")},bold(13.0),PAPER);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, l.name.s()));
        if resp.clicked() { open = Some(i); }
    }
    let due = c.store.due_skills();
    if !due.is_empty() && next.is_none_or(|n| n > 1) { ui.horizontal_wrapped(|ui| { note(ui, say2("Worth repeating today:", "Hôm nay nên ôn:")); for s in due.iter().take(4) { if button(ui, Some(icons::RESET), room::name_of(s), false).clicked() && let Some(r) = Run::practise(s, &c.store) { c.run = Some(r); } } }); }
    else if done(c, "straight") && c.store.p.free * 5 < c.store.p.done.len() as u32 { note(ui, say2("You've been practising well. Take an evening to draw just what you like.", "Bạn luyện đều rồi đó. Dành một buổi chỉ để vẽ thứ mình thích nhé.")); }
    let cols = ((w + 12.0) / 200.0).floor().max(1.0); let cw = ((w - 12.0 * (cols - 1.0)) / cols - 0.5).floor();
    for (si, s) in p.stages.iter().enumerate() {
        let mine: Vec<usize> = (0..p.lessons.len()).filter(|i| p.lessons[*i].stage == si && this_track(&p.lessons[*i])).collect();
        if mine.is_empty() { continue; }
        ui.add_space(14.0);
        let n = mine.iter().filter(|i| done(c, p.lessons[**i].id)).count();
        ui.horizontal(|ui| { ui.label(egui::RichText::new(format!("{}. {}", si + 1, s.name.s())).font(bold(18.0))); if !mine.is_empty() { ui.label(egui::RichText::new(format!("{n} / {}", mine.len())).color(t.dim)); } });
        if c.track == Track::Fundamentals { note(ui, s.goal.s()); if !s.end.0.is_empty() { note(ui, &format!("{} {}", say2("At the end:", "Cuối chặng:"), s.end.s())); } }
        ui.horizontal_wrapped(|ui| for i in mine {
            let l = &p.lessons[i];
            let (r, resp) = ui.allocate_exact_size(ev(cw, 158.0), Sense::click());
            let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.16); let ok = done(c, l.id); let r = r.translate(ev(0.0, -2.0 * h));
            if !ui.is_rect_visible(r) { continue; }
            ui.painter().rect_filled(r, 14.0, t.panel.lerp_to_gamma(t.raised, 0.8).lerp_to_gamma(t.hover, h));
            let pic = Rect::from_min_size(r.min, ev(r.width(), 100.0)).shrink(12.0);
            let u = if resp.hovered() { motion::enter(ui.ctx(), resp.id.with("draw"), 0.0, 1.1) } else { 1.0 };
            sign(ui.painter(), l.art, pic, t.text.gamma_multiply(if ok || next == Some(i) { 0.95 } else { 0.6 }), u);
            ui.painter().text(pos2(r.left() + 13.0, r.top() + 16.0), Align2::LEFT_CENTER, format!("{}", ordinal(i)), font(11.5), t.dim);
            if ok { let q = pos2(r.right() - 18.0, r.top() + 18.0); ui.painter().circle_filled(q, 9.0, t.good); icons::CHECK.paint(ui.painter(), q, 12.0, true, t.panel); }
            let g = ui.painter().layout(l.name.s().into(), bold(13.0), t.text, (r.width() - 24.0).max(12.0)); ui.painter().with_clip_rect(r.shrink(6.0)).galley(pos2(r.left() + 13.0, r.bottom() - 50.0), g, t.text);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, l.name.s()));
            let (revisit, missing) = c.store.review_summary(l.id);
            let tip = if ok && revisit + missing > 0 { format!("{}\n{}", l.goal.s(), say2("Practiced; review again", "Đã luyện; cần tự kiểm lại")) } else { l.goal.s().to_owned() };
            if resp.on_hover_text(tip).clicked() { open = Some(i); }
        });
    }
    ui.add_space(12.0);
    note(ui, say2("Checks measure specific exercises, not artistic mastery. Use a reference, save your study, compare it, and try a different subject. Ask an artist for critique.", "Bài chấm đo kỹ năng cụ thể, không đo độ thành thạo nghệ thuật. Vẽ từ mẫu, lưu bài, so lại và thử chủ thể khác. Xin họa sĩ góp ý."));
    if let Some(i) = open { c.run = Some(Run::lesson(i, &c.store)); }
}

fn practice(c: &mut Class, ui: &mut Ui, w: f32) {
    let t = theme();
    note(ui, say2("Every page is new. Stop whenever you like; a few minutes a day beat an hour a week.", "Trang nào cũng mới. Muốn dừng lúc nào thì dừng, mỗi ngày vài phút hơn mỗi tuần một tiếng."));
    let all=room::practice_skills();
    let cols = (w / 250.0).floor().max(1.0); let cw = ((w - 12.0 * (cols - 1.0)) / cols - 0.5).floor();
    let due = c.store.due_skills();
    ui.horizontal_wrapped(|ui| for (s,variants) in all {
        let (r, resp) = ui.allocate_exact_size(ev(cw, 66.0), Sense::click()); let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.16);
        ui.painter().rect_filled(r, 13.0, t.panel.lerp_to_gamma(t.raised, 0.8).lerp_to_gamma(t.hover, h));
        let title=room::name_of(s); let paint=ui.painter().with_clip_rect(r.shrink2(ev(12.0,0.0))); paint.text(pos2(r.left()+16.0,r.top()+23.0),Align2::LEFT_CENTER,title,bold(14.0),t.text); if variants.len()>1{icons::DOWN.paint(ui.painter(),pos2(r.right()-15.0,r.top()+44.0),12.0,false,t.dim);}
        let k = c.store.p.skills.get(s); let x = match k { None => say2("Not tried yet", "Chưa thử").to_string(), Some(k) if k.weak => say2("Needs some more", "Cần thêm chút nữa").into(), Some(_) if due.contains(s) => say2("Time to repeat", "Tới lúc ôn lại").into(), Some(k) => format!("{} {}", say2("Drills passed:", "Bài tập đạt:"), k.good) };
        ui.painter().text(pos2(r.left() + 16.0, r.top() + 44.0), Align2::LEFT_CENTER, x, font(12.0), t.dim);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
        if variants.len()==1 {if resp.clicked(){ c.run=Run::practise_at(variants[0],&c.store); }} else {popup(&resp,cw.min(330.0),|ui|{egui::ScrollArea::vertical().max_height(270.0).show(ui,|ui|for &(l,j) in variants {let lesson=&plan().lessons[l];let name=format!("{} · {} {}",lesson.name.s(),say2("Step","Bước"),j+1);let tip=match &lesson.steps[j]{super::plan::Step::Drill{text,..}=>text.s(),_=>""};if item(ui,None,&name,"").on_hover_text(tip).clicked(){c.run=Run::practise_at((l,j),&c.store);ui.close();}});});}
    });
}

fn past(c: &mut Class, ui: &mut Ui, w: f32) {
    let t = theme();
    if let Some((at,rx))=&c.gallery_task {match rx.try_recv(){Ok(g)=>{c.works=Some(g);c.gallery_at=*at;c.gallery_task=None;},Err(std::sync::mpsc::TryRecvError::Disconnected)=>{c.gallery_task=None;},_=>{}}}
    if c.gallery_at!=c.store.p.works && c.gallery_task.is_none(){let at=c.store.p.works;let dir=c.store.dir.clone();let ctx=ui.ctx().clone();let (tx,rx)=std::sync::mpsc::channel();c.gallery_task=Some((at,rx));std::thread::spawn(move||{let _=tx.send(store::Store::gallery(&dir,at));ctx.request_repaint();});}
    let Some(works)=c.works.as_ref() else{note(ui,say2("Loading your practice history…","Đang đọc lịch sử luyện tập…"));return;};
    let days = c.store.p.days.len(); let min: f32 = c.store.p.days.values().sum();
    ui.horizontal(|ui| for (n, x) in [(format!("{}", c.store.p.done.len()), say2("practiced", "bài đã luyện")), (format!("{days}"), say2("days", "ngày luyện")), (format!("{:.0}", min + 0.0), say2("minutes", "phút")), (format!("{}", works.strokes), say2("strokes", "nét đã vẽ"))] { let (r, _) = ui.allocate_exact_size(ev((w - 36.0) / 4.0, 76.0), Sense::hover()); ui.painter().rect_filled(r, 13.0, t.raised.gamma_multiply(0.7)); ui.painter().text(r.center() - ev(0.0, 10.0), Align2::CENTER_CENTER, n, bold(24.0), t.text); ui.painter().text(r.center() + ev(0.0, 18.0), Align2::CENTER_CENTER, x, font(12.0), t.dim); });
    if works.unread>0 {note(ui,say2("Some old drawings could not be read; originals are still on disk.","Một số bài vẽ cũ không đọc được; bản gốc vẫn được giữ."));}
    if works.groups.is_empty() { note(ui, say2("Your drawings are kept here, so that you can see how far you've come.", "Bài vẽ của bạn được giữ ở đây, để bạn thấy mình đã đi được bao xa.")); return; }
    for group in &works.groups {
        let k=group.kind.as_str();let v=&group.examples; let (a,b)=(&v[0],&v[v.len()-1]);
        ui.add_space(8.0); ui.label(egui::RichText::new(if k == "free" { say2("Your own drawings", "Bài vẽ tự do") } else { room::name_of(k) }).font(bold(15.0)));
        let show: Vec<(&store::Work, String)> = if k == "free" { v.iter().rev().take(3).map(|w| (w, String::new())).collect() } else if v.len() > 1 { vec![(a, say2("the first time", "lần đầu").to_string()), (b, say2("the last time", "lần mới nhất").to_string())] } else { vec![(a, say2("the first time", "lần đầu").to_string())] };
        ui.horizontal(|ui| for (x, cap) in &show { let s = (w - 24.0) / 3.0; let (r, _) = ui.allocate_exact_size(ev(s, s * 0.667), Sense::hover()); if !ui.is_rect_visible(r) { continue; } ui.painter().rect_filled(r, 12.0, PAPER); let k = r.width() / 1200.0; let p = ui.painter().with_clip_rect(r); let to = |q: glam::Vec2| r.min + ev(q.x, q.y) * k; if let Some((w, h, px)) = &x.small { let id = egui::Id::unique(("small", x.day, x.step, x.lesson.as_str(), px.len(), px.iter().step_by(97).map(|v| *v as u64).sum::<u64>())); let t = ui.data_mut(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| { let t = ui.ctx().load_texture("small", egui::ColorImage::from_rgb([*w as usize, *h as usize], px), egui::TextureOptions::LINEAR); ui.data_mut(|d| d.insert_temp(id, t.clone())); t }); p.add(egui::epaint::RectShape::filled(r, 12.0, Color32::WHITE).with_texture(t.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))); } for s in &x.strokes { stroke(&p, s, &to, k.max(0.27), INK); } p.text(r.left_bottom() + ev(12.0, -16.0), Align2::LEFT_CENTER, cap, font(12.0), Color32::from_gray(120)); });
        // The way from then to now: lower is better, so it is drawn upside down.
        if k != "free" && group.misses.len() > 2 { let (r, _) = ui.allocate_exact_size(ev(w, 46.0), Sense::hover()); let n = group.misses.len(); let y = |m: f32| r.bottom() - 6.0 - (1.0 - (m / 3.0).min(1.0)) * 36.0; let q: Vec<glam::Vec2> = group.misses.iter().enumerate().map(|(i, miss)| glam::vec2(r.left() + 6.0 + (r.width() - 12.0) * i as f32 / (n - 1) as f32, y(*miss))).collect(); let to = |p: glam::Vec2| pos2(p.x, p.y); line(ui.painter(), &q, &to, 2.0, t.dim, 1.0); let e = q[n - 1]; ui.painter().circle_filled(to(e), 4.0, t.text); }
    }
    let _ = geo::long(&[]);
}
