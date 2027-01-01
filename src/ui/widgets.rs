//! The few controls the app is made of.
pub use super::motion::Icon;
use super::{motion::ease, theme::*};
use egui::{Align2, Color32, CornerRadius, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

fn mix(a: Color32, b: Color32, k: f32) -> Color32 { a.lerp_to_gamma(b, k) }
// A keyboard-opened dialog must not leave a tooltip from the covered toolbar above it.
thread_local! { static MODAL_HINT_BLOCK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
pub fn block_background_hints(on: bool) { MODAL_HINT_BLOCK.set(on); }
// Wheel input in a scrollable properties pane scrolls the pane, rather
// than silently editing whichever numerical control is under the cursor.
thread_local! { static SCROLL_PANEL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
pub fn in_scroll_panel<R>(add: impl FnOnce() -> R) -> R {
    let was=SCROLL_PANEL.replace(true);
    let result=add();
    SCROLL_PANEL.set(was);
    result
}


/// A round-cornered square with a sign in it. Chosen, it lies on its own colour.
pub fn tool(ui: &mut Ui, icon: Icon, on: bool, size: f32, tip: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let t = theme();
    let h = ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let k = ease(ui.ctx(), resp.id.with("on"), on, 0.16);
    let enabled = ui.is_enabled();
    let bg = mix(mix(t.panel.gamma_multiply(0.0), t.hover, h), t.tile(icon.family()), k);
    let s = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    ui.painter().rect_filled(r.shrink(s), size * 0.27, bg);
    icon.live(ui.painter(), &resp, r.center(), size * 0.55, on, if enabled { t.text } else { t.dim.gamma_multiply(0.5) });
    named(resp, tip)
}
/// A small sign without a frame.
pub fn small(ui: &mut Ui, icon: Icon, on: bool, tip: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    let t = theme();
    let h = ease(ui.ctx(), resp.id.with("h"), resp.hovered() && ui.is_enabled(), 0.12);
    ui.painter().rect_filled(r, 7.0, t.hover.gamma_multiply(h));
    let c = if !ui.is_enabled() { t.dim.gamma_multiply(0.45) } else if on { t.text } else { mix(t.dim, t.text, h) };
    icon.live(ui.painter(), &resp, r.center(), 16.0, on, c);
    named(resp, tip)
}
// Legacy icon call sites separate label and hint with a newline. Recognize
// only the actual shortcuts used by those controls, not arbitrary prose.
fn legacy_key(s: &str) -> bool {
    matches!(s, "Ctrl+Z" | "Ctrl+Shift+Z / Ctrl+Y" | "Ctrl+Q / Ctrl+W" |
        "Ctrl+," | "Ctrl+I" | "Ctrl+D" | "R" | "L" | "H" | "Del" | "Esc" | "Enter")
}
pub fn named(r: Response, tip: &str) -> Response {
    let (label,detail)=tip.split_once('\n').unwrap_or((tip,""));
    if legacy_key(detail) { hover_hint(r,label,crate::i18n::find(detail),"") }
    else { hover_hint(r,label,"",detail) }
}
/// A shortcut is a real action, not descriptive text. The keycap sits at the
/// right of the title and explanations belong on a separate line.
pub fn shortcut(r: Response, label: &str, keys: &str) -> Response {
    hover_hint(r,label,crate::i18n::find(keys),"")
}
pub fn hint(r: Response, label: &str, detail: &str) -> Response {
    hover_hint(r,label,"",detail)
}
pub fn shortcut_hint(r: Response, label: &str, keys: &str, detail: &str) -> Response {
    hover_hint(r,label,crate::i18n::find(keys),detail)
}
fn hover_hint(r: Response, label: &str, keys: &str, detail: &str) -> Response {
    if label.is_empty(){return r;}
    let enabled=r.enabled();
    r.widget_info(||egui::WidgetInfo::labeled(egui::Role::Button,enabled,label));
    if MODAL_HINT_BLOCK.get() && matches!(r.layer_id.order,egui::Order::Background|egui::Order::Middle){return r;}
    let show=|ui:&mut Ui|{
        let t=theme();
        ui.set_max_width(280.0);
        if keys.is_empty() {
            ui.label(egui::RichText::new(label).font(bold(13.0)));
        } else {
            let key=ui.painter().layout_no_wrap(keys.into(),font(11.5),t.text);
            let kw=key.size().x+14.0;
            let title=ui.painter().layout(label.into(),bold(13.0),t.text,(280.0-kw-12.0).max(52.0));
            let (r,_)=ui.allocate_exact_size(vec2(title.size().x+kw+12.0,title.size().y.max(key.size().y+6.0)),Sense::hover());
            ui.painter().galley(pos2(r.left(),r.center().y-title.size().y*0.5),title,t.text);
            let b=Rect::from_center_size(pos2(r.right()-kw*0.5,r.center().y),vec2(kw,key.size().y+6.0));
            ui.painter().rect_filled(b,6.0,t.raised);
            ui.painter().rect_stroke(b,6.0,Stroke::new(1.0,t.line),StrokeKind::Inside);
            ui.painter().galley(b.center()-key.size()*0.5,key,t.text);
        }
        if !detail.is_empty(){ui.label(egui::RichText::new(detail).font(font(12.0)).color(t.dim));}
    };
    if enabled {r.on_hover_ui(show)}else{r.on_disabled_hover_ui(show)}
}

pub fn button(ui: &mut Ui, icon: Option<Icon>, text: &str, main: bool) -> Response { button_w(ui, icon, text, main, None) }
pub fn button_w(ui: &mut Ui, icon: Option<Icon>, text: &str, main: bool, width: Option<f32>) -> Response {
    let t = theme();
    let g = ui.painter().layout_no_wrap(text.into(), bold(13.0), Color32::PLACEHOLDER);
    let iw = if icon.is_some() { 22.0 } else { 0.0 };
    let w = width.unwrap_or(g.size().x + iw + 26.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    let h = ease(ui.ctx(), resp.id.with("h"), resp.hovered() && ui.is_enabled(), 0.12);
    let (bg, fg) = if main { (mix(t.on, if t.dark { Color32::WHITE } else { Color32::BLACK }, h), t.on_text) } else { (mix(t.raised, t.hover, h), t.text) };
    let (bg, fg) = if ui.is_enabled() { (bg, fg) } else { (bg.gamma_multiply(0.45), fg.gamma_multiply(0.45)) };
    ui.painter().rect_filled(if resp.is_pointer_button_down_on() { r.shrink(0.7) } else { r }, 9.0, bg);
    let x = r.center().x - (g.size().x + iw) * 0.5;
    if let Some(i) = icon { i.live(ui.painter(), &resp, pos2(x + 7.0, r.center().y), 16.0, main, fg); }
    ui.painter().galley(pos2(x + iw, r.center().y - g.size().y * 0.5), g, fg);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    resp
}

/// A row in a menu.
pub fn item(ui: &mut Ui, icon: Option<Icon>, text: &str, keys: &str) -> Response { item_on(ui, icon, text, keys, false) }
pub fn item_on(ui: &mut Ui, icon: Option<Icon>, text: &str, keys: &str, on: bool) -> Response {
    let t = theme();
    let g = ui.painter().layout_no_wrap(text.into(), font(13.0), Color32::PLACEHOLDER);
    let k = (!keys.is_empty()).then(|| ui.painter().layout_no_wrap(keys.into(), font(11.5), t.dim));
    let need = g.size().x + if icon.is_some() { 30.0 } else { 12.0 } + k.as_ref().map_or(0.0, |k| k.size().x + 24.0) + 12.0;
    let (r, resp) = ui.allocate_exact_size(vec2(need.max(ui.available_width().min(400.0)), 30.0), Sense::click());
    let hot = (resp.hovered() || resp.has_focus()) && ui.is_enabled();
    if hot || on { ui.painter().rect_filled(r, 7.0, if hot { t.hover } else { t.raised }); }
    let c = if ui.is_enabled() { t.text } else { t.dim.gamma_multiply(0.6) };
    let mut x = r.left() + 10.0;
    if let Some(i) = icon { i.live(ui.painter(), &resp, pos2(x + 7.0, r.center().y), 16.0, on, c); x += 24.0; }
    ui.painter().galley(pos2(x, r.center().y - g.size().y * 0.5), g, c);
    if let Some(k) = k {
        let chip=Rect::from_center_size(pos2(r.right()-10.0-(k.size().x+12.0)*0.5,r.center().y),k.size()+vec2(12.0,6.0));
        ui.painter().rect_filled(chip,6.0,t.raised);
        ui.painter().rect_stroke(chip,6.0,Stroke::new(1.0,t.line),StrokeKind::Inside);
        ui.painter().galley(chip.center()-k.size()*0.5,k,t.dim);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    if keys.is_empty(){resp}else{shortcut(resp,text,keys)}
}

/// Direction for the trailing submenu chevron. Use the actual popup rect
/// when open and predict the same right-then-left viewport fit when closed.
fn submenu_points_left(row: Rect, viewport: Rect, width: f32, opened: Option<Rect>) -> bool {
    if let Some(child)=opened.filter(|r|r.is_positive()) {return child.center().x<row.center().x;}
    let right=viewport.right()-row.right();
    let left=row.left()-viewport.left();
    right<width+20.0 && left>right
}

/// A native egui submenu with the same row geometry, icon and type as item().
/// The menu library still manages hover intent, click, keyboard and dismissal.
/// Set the child width explicitly: its default justified layout is too wide
/// for the layer actions and can change the apparent open direction.
pub fn submenu<R>(ui:&mut Ui, icon:Icon, text:&str, width:f32, add:impl FnOnce(&mut Ui)->R)->Option<R> {
    let t=theme();
    let title=ui.painter().layout_no_wrap(text.into(),font(13.0),Color32::PLACEHOLDER);
    let need=title.size().x+60.0;
    let (r,resp)=ui.allocate_exact_size(vec2(need.max(ui.available_width().min(400.0)),30.0),Sense::click());
    resp.widget_info(||egui::WidgetInfo::labeled(egui::Role::Button,ui.is_enabled(),text));
    if !ui.is_rect_visible(r) {return None;}
    let opened=egui::containers::menu::SubMenu::new().show(ui,&resp,|ui| {
        ui.set_width(width);
        add(ui)
    });
    let hot=(resp.hovered() || resp.has_focus()) && ui.is_enabled();
    if hot || opened.is_some() {ui.painter().rect_filled(r,7.0,if hot{t.hover}else{t.raised});}
    let c=if ui.is_enabled(){t.text}else{t.dim.gamma_multiply(0.6)};
    icon.live(ui.painter(),&resp,pos2(r.left()+17.0,r.center().y),16.0,false,c);
    let label=Rect::from_min_max(pos2(r.left()+34.0,r.top()),pos2(r.right()-26.0,r.bottom()));
    ui.painter().with_clip_rect(label).galley(pos2(label.left(),r.center().y-title.size().y*0.5),title,c);
    let left=submenu_points_left(r,ui.ctx().content_rect(),width,opened.as_ref().map(|p|p.response.rect));
    let chevron=if left{super::icons::LEFT}else{super::icons::RIGHT};
    chevron.paint(ui.painter(),pos2(r.right()-12.0,r.center().y),14.0,false,t.dim);
    opened.map(|p|p.inner)
}

/// One of a few choices, side by side.
pub fn pick<T: PartialEq + Copy>(ui: &mut Ui, now: &mut T, all: &[(T, &str)], width: f32) -> bool {
    let t = theme();
    let (r, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    ui.painter().rect_filled(r, 8.0, t.raised);
    let w = (r.width() - 4.0) / all.len() as f32;
    let mut hit = false;
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let at = all.iter().position(|a| a.0 == *now);
    if let Some(i) = at {
        let x = ui.ctx().animate_value_with_time(id.with("x"), i as f32, 0.13);
        ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(2.0 + x * w, 2.0), vec2(w, r.height() - 4.0)), 6.5, t.chosen());
    }
    for (i, (v, name)) in all.iter().enumerate() {
        let c = Rect::from_min_size(r.min + vec2(2.0 + i as f32 * w, 0.0), vec2(w, r.height()));
        let resp = ui.interact(c, id.with(i), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, Some(i) == at, *name));
        let col = if Some(i) == at { t.text } else if resp.hovered() { t.text } else { t.dim };
        ui.painter().with_clip_rect(c).text(c.center(), Align2::CENTER_CENTER, name, if Some(i) == at { bold(12.0) } else { font(12.0) }, col);
        if resp.clicked() && *now != *v { *now = *v; hit = true; }
    }
    hit
}

pub struct Slide<'a> { pub name: &'a str, pub min: f32, pub max: f32, /// Fine steps for small values, coarse ones for large.
    pub curve: bool, pub show: &'a dyn Fn(f32) -> String }
/// A bar to pull. The name and the value stand in it; a double click types a value.
pub fn slide(ui: &mut Ui, v: &mut f32, o: Slide<'_>, width: f32) -> Response {
    let t = theme();
    let (r, mut resp) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click_and_drag());
    let to = |v: f32| -> f32 { let k = ((v - o.min) / (o.max - o.min)).clamp(0.0, 1.0); if o.curve { k.powf(1.0 / 2.6) } else { k } };
    let from = |k: f32| -> f32 { let k = k.clamp(0.0, 1.0); o.min + (o.max - o.min) * if o.curve { k.powf(2.6) } else { k } };
    let edit = resp.id.with("text");
    let typing: Option<String> = ui.data(|d| d.get_temp(edit));
    if let Some(mut s) = typing {
        ui.painter().rect_filled(r, 8.0, t.raised);
        let e = put(ui, r.shrink2(vec2(8.0, 4.0)), egui::TextEdit::singleline(&mut s).frame(egui::Frame::NONE).font(font(13.0)));
        if !e.has_focus() && !e.lost_focus() { e.request_focus(); }
        if e.lost_focus() {
            let n: String = s.chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-' || *c == ',').map(|c| if c == ',' { '.' } else { c }).collect();
            if let Ok(x) = n.parse::<f32>() && !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                // Percentages are typed as they are shown.
                let x = if (o.show)(o.max).ends_with('%') { x / 100.0 } else { x };
                *v = x.clamp(o.min, o.max);
                resp.mark_changed();
            }
            ui.data_mut(|d| d.remove::<String>(edit));
        } else { ui.data_mut(|d| d.insert_temp(edit, s)); }
        return resp;
    }
    if resp.double_clicked() { ui.data_mut(|d| d.insert_temp(edit, String::new())); }
    if (resp.dragged() || resp.clicked()) && !resp.double_clicked() && let Some(p) = resp.interact_pointer_pos() {
        let n = from((p.x - r.left()) / r.width());
        if n != *v { *v = n; resp.mark_changed(); }
    }
    if resp.hovered() && !SCROLL_PANEL.get() {
        let d = ui.input(|i| i.smooth_scroll_delta().y);
        if d != 0.0 { *v = from(to(*v) + d * 0.0012); resp.mark_changed(); }
    }
    let k = to(*v);
    ui.painter().rect_filled(r, 8.0, t.raised);
    let hot = resp.hovered() || resp.dragged();
    let fill = Rect::from_min_max(r.min, pos2(r.left() + r.width() * k, r.bottom()));
    ui.painter().with_clip_rect(fill.intersect(ui.clip_rect())).rect_filled(r, 8.0, if hot { mix(t.hover, t.text, 0.10) } else { mix(t.hover, t.text, 0.03) });
    ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, o.name, font(12.0), t.dim);
    ui.painter().text(pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, (o.show)(*v), bold(12.0), t.text);
    resp.widget_info(|| egui::WidgetInfo::slider(true, *v as f64, o.name));
    resp
}
/// A real adjustment control: a small visual ramp, a draggable marker and
/// a numeric value which can be clicked and typed. Numeric display units
/// are separate from engine units, so e.g. -100..100% maps to -1..1.
pub enum Ramp { Gray, Hue, Saturation, Contrast }
pub struct RampNumber { pub units: f32, pub suffix: &'static str, pub decimals: usize, pub step: f32 }
// The shell distinguishes a focused ramp (arrows edit the ramp, app
// shortcuts still work) from a numeric/text editor (typing stays local).
fn ramp_focus_id()->egui::Id {egui::Id::unique("smock-focused-ramp")}
pub fn ramp_keyboard_focus(ctx:&egui::Context)->bool {
    let focused=ctx.memory(|m|m.focused());
    focused.is_some() && focused==ctx.data(|d|d.get_temp::<egui::Id>(ramp_focus_id()))
}


pub fn ramp_slide(ui: &mut Ui, v: &mut f32, o: Slide<'_>, width: f32, ramp: Ramp, fmt: RampNumber) -> Response {
    let t=theme();
    let (label,_)=ui.allocate_exact_size(vec2(width,22.0),Sense::hover());
    let number=Rect::from_min_max(pos2(label.right()-70.0,label.top()),label.max);
    ui.painter().with_clip_rect(Rect::from_min_max(label.min,pos2(number.left()-6.0,label.bottom()))).text(
        pos2(label.left(),label.center().y),Align2::LEFT_CENTER,o.name,font(12.5),t.text);
    let mut n=*v*fmt.units;
    let mut child=ui.new_child(egui::UiBuilder::new().id_salt(("ramp-value",o.name)).max_rect(number).layout(egui::Layout::right_to_left(egui::Align::Center)));
    let value=child.add_sized(number.size(),egui::DragValue::new(&mut n)
        .range((o.min*fmt.units)..=(o.max*fmt.units)).speed(fmt.step as f64)
        .fixed_decimals(fmt.decimals).suffix(fmt.suffix).update_while_editing(false).clip_text(true));
    if value.changed() { *v=(n/fmt.units).clamp(o.min,o.max); }

    let (r,mut response)=ui.allocate_exact_size(vec2(width,24.0),Sense::click_and_drag());
    let track=Rect::from_center_size(r.center(),vec2((width-14.0).max(1.0),14.0));
    let from=|k:f32| o.min+(o.max-o.min)*if o.curve{k.clamp(0.,1.).powf(2.6)}else{k.clamp(0.,1.)};
    let to=|v:f32| { let k=((v-o.min)/(o.max-o.min).max(0.0001)).clamp(0.,1.); if o.curve{k.powf(1./2.6)}else{k} };
    if response.clicked() || response.drag_started() { response.request_focus(); }
    if (response.clicked() || response.dragged()) && let Some(p)=response.interact_pointer_pos() {
        let next=from((p.x-track.left())/track.width());
        if next!=*v { *v=next; response.mark_changed(); }
    }
    if response.has_focus() {
        if !ramp_keyboard_focus(ui.ctx()) {ui.data_mut(|d|d.insert_temp(ramp_focus_id(),response.id));}
        let d=ui.input(|i| (i.key_pressed(egui::Key::ArrowRight) as i32 + i.key_pressed(egui::Key::ArrowUp) as i32
            - i.key_pressed(egui::Key::ArrowLeft) as i32 - i.key_pressed(egui::Key::ArrowDown) as i32) as f32);
        if d!=0. { let next=(*v+d*fmt.step/fmt.units).clamp(o.min,o.max); if next!=*v {*v=next;response.mark_changed();} }
    }
    let painter=ui.painter();
    painter.rect_filled(track.expand(1.0),7.0,t.line);
    let draw=|r:Rect,stops:&[Color32]| {
        let mut m=egui::Mesh::default();
        for (i,&c) in stops.iter().enumerate() {
            let x=r.left()+r.width()*i as f32/(stops.len()-1) as f32;
            m.colored_vertex(pos2(x,r.top()),c);
            m.colored_vertex(pos2(x,r.bottom()),c);
            if i>0 { let k=2*i as u32; m.add_triangle(k-2,k-1,k);m.add_triangle(k-1,k+1,k); }
        }
        painter.add(egui::Shape::mesh(m));
    };
    let gray=[Color32::BLACK,Color32::from_gray(128),Color32::WHITE];
    let hue=[Color32::from_rgb(0,220,220),Color32::from_rgb(80,100,245),Color32::from_rgb(225,65,215),
        Color32::from_rgb(235,65,55),Color32::from_rgb(240,215,45),Color32::from_rgb(65,215,75),Color32::from_rgb(0,220,220)];
    let sat=[Color32::from_gray(145),Color32::from_rgb(185,140,120),Color32::from_rgb(243,78,38)];
    match ramp {
        Ramp::Gray=>draw(track,&gray),
        Ramp::Hue=>draw(track,&hue),
        Ramp::Saturation=>draw(track,&sat),
        Ramp::Contrast=>{
            let half=track.center().y;
            draw(Rect::from_min_max(track.min,pos2(track.right(),half)),&[Color32::from_gray(128),Color32::from_gray(18)]);
            draw(Rect::from_min_max(pos2(track.left(),half),track.max),&[Color32::from_gray(128),Color32::from_gray(240)]);
        }
    }
    super::side::round_corners(painter,track,7.0,t.panel);
    // The small marker is high contrast on every ramp and either theme.
    if o.min<0. && o.max>0. {
        let x=track.left()+track.width()*to(0.);
        painter.line_segment([pos2(x,track.top()-3.),pos2(x,track.top())],Stroke::new(1.0,t.dim));
    }
    let k=to(*v);
    let q=pos2(track.left()+track.width()*k,track.center().y);
    painter.circle(q,6.5,Color32::from_gray(245),Stroke::new(1.4,Color32::from_gray(20)));
    if response.hovered() || response.has_focus() { painter.circle_stroke(q,8.0,Stroke::new(1.0,t.text)); }
    response.widget_info(||egui::WidgetInfo::slider(ui.is_enabled(),*v as f64,o.name));
    response.union(value)
}
/// Puts something in a place of its own, without moving what comes after it.
pub fn put(ui: &mut Ui, r: Rect, w: impl egui::Widget) -> Response { let mut u = ui.new_child(egui::UiBuilder::new().id_salt(("put", r.left() as i32)).max_rect(r).layout(egui::Layout::centered_and_justified(egui::Direction::TopDown))); u.add(w) }
pub fn percent(v: f32) -> String { format!("{:.0}%", v * 100.0) }

pub fn toggle(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    let t = theme();
    let (r, mut resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    if resp.clicked() { *on = !*on; resp.mark_changed(); }
    let k = ease(ui.ctx(), resp.id, *on, 0.18);
    let s = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(30.0, 18.0));
    ui.painter().rect_filled(s, 9.0, mix(t.hover, t.on, k));
    ui.painter().circle_filled(pos2(s.left() + 9.0 + k * 12.0, s.center().y), 6.5, mix(t.dim, t.on_text, k));
    ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, name, font(13.0), if ui.is_enabled() { t.text } else { t.dim });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, name));
    resp
}

pub fn title(ui: &mut Ui, text: &str) { ui.label(egui::RichText::new(text).font(bold(13.0)).color(theme().text)); }
pub fn note(ui: &mut Ui, text: &str) { ui.label(egui::RichText::new(text).font(font(12.0)).color(theme().dim)); }
pub fn rule(ui: &mut Ui) { let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover()); ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, theme().line)); }

pub fn color32(c: [f32; 3]) -> Color32 { let [r, g, b, _] = crate::engine::byte(c); Color32::from_rgb(r, g, b) }
pub fn swatch(ui: &mut Ui, c: [f32; 3], size: Vec2, on: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let t = theme();
    ui.painter().rect_filled(r, 6.0, color32(c));
    let edge = if on { Stroke::new(2.0, t.text) } else { Stroke::new(1.0, t.text.gamma_multiply(if resp.hovered() { 0.6 } else { 0.14 })) };
    ui.painter().rect_stroke(r, 6.0, edge, StrokeKind::Inside);
    resp
}

/// A floating part of the window.
pub fn card() -> egui::Frame { let t = theme(); egui::Frame::new().fill(t.panel).corner_radius(CornerRadius::same(14)).stroke(Stroke::new(1.0, t.line)).inner_margin(6).shadow(shadow()) }

pub fn popup<R>(from: &Response, width: f32, add: impl FnOnce(&mut Ui) -> R) -> Option<R> { popup_at(from, width, egui::RectAlign::BOTTOM_START, add) }
pub fn popup_at<R>(from: &Response, width: f32, align: egui::RectAlign, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    egui::Popup::from_toggle_button_response(from).align(align).gap(8.0).width(width).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).frame(card().inner_margin(10)).show(|ui| { ui.set_width(width); add(ui) }).map(|r| r.inner)
}

/// A checkerboard, for see-through pictures.
pub fn checks(p: &egui::Painter, r: Rect, size: f32) {
    let t = theme();
    let (a, b) = if t.dark { (Color32::from_gray(74), Color32::from_gray(92)) } else { (Color32::from_gray(214), Color32::from_gray(238)) };
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    p.rect_filled(r, 0.0, a);
    let (nx, ny) = ((r.width() / size).ceil() as i32, (r.height() / size).ceil() as i32);
    for y in 0..ny { for x in 0..nx { if (x + y) & 1 == 0 { p.rect_filled(Rect::from_min_size(r.min + vec2(x as f32, y as f32) * size, Vec2::splat(size)), 0.0, b); } } }
}

#[cfg(test)]
mod ramp_tests {
    use super::*;
    use egui::{Context,Event,Key,Modifiers,PointerButton,RawInput};
    fn frame(ctx:&Context,v:&mut f32,events:Vec<Event>)->(Rect,bool,bool) {
        let mut result=None;
        let mut out=ctx.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(pos2(0.,0.),vec2(320.,180.))),events,..Default::default()}, |ui| {
            let r=ramp_slide(ui,v,Slide{name:"Mask brush",min:0.,max:1.,curve:false,show:&percent},240.,Ramp::Gray,
                RampNumber{units:100.,suffix:"%",decimals:0,step:1.});
            result=Some((r.rect,r.changed(),r.dragged()));
        });
        out.textures_delta.clear();
        result.unwrap()
    }

    #[test]
    fn ramp_drag_keyboard_and_numeric_entry() {
        let ctx=Context::default();
        super::super::theme::setup(&ctx,true);
        let mut v=0.5;
        let (r,_,_)=frame(&ctx,&mut v,vec![]);
        let a=pos2(r.left()+20.,r.bottom()-12.);
        let b=pos2(r.right()-20.,a.y);
        let button=|p,pressed| Event::PointerButton{pos:p,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE};
        frame(&ctx,&mut v,vec![Event::PointerMoved(a),button(a,true)]);
        let (_,changed,dragged)=frame(&ctx,&mut v,vec![Event::PointerMoved(b)]);
        assert!(v>0.85 && changed && dragged);
        assert!(ramp_keyboard_focus(&ctx));
        frame(&ctx,&mut v,vec![button(b,false)]);
        let old=v;
        let key=|key,modifiers| Event::Key{key,physical_key:None,pressed:true,repeat:false,modifiers};
        frame(&ctx,&mut v,vec![key(Key::ArrowLeft,Modifiers::NONE)]);
        assert!((v-(old-0.01)).abs()<0.001);
        let number=pos2(r.right()-35.,r.top()+11.);
        frame(&ctx,&mut v,vec![Event::PointerMoved(number),button(number,true)]);
        frame(&ctx,&mut v,vec![button(number,false)]);
        frame(&ctx,&mut v,vec![]);
        assert!(!ramp_keyboard_focus(&ctx));
        let ctrl=Modifiers{ctrl:true,command:true,..Modifiers::NONE};
        let old=v;
        frame(&ctx,&mut v,vec![key(Key::A,ctrl),Event::Text("37".into())]);
        assert_eq!(v,old,"typing is not an undo step or live change");
        frame(&ctx,&mut v,vec![key(Key::Enter,Modifiers::NONE)]);
        assert!((v-0.37).abs()<0.001);
    }
}


#[cfg(test)]
mod submenu_tests {
    use super::*;
    #[test]
    fn chevron_tracks_real_popup_or_available_side() {
        let viewport=Rect::from_min_size(pos2(0.,0.),vec2(820.,560.));
        let left=Rect::from_min_size(pos2(20.,50.),vec2(246.,30.));
        let right=Rect::from_min_size(pos2(550.,50.),vec2(246.,30.));
        assert!(!submenu_points_left(left,viewport,246.,None));
        assert!(submenu_points_left(right,viewport,246.,None));
        let actual=Rect::from_min_size(pos2(270.,50.),vec2(246.,90.));
        assert!(submenu_points_left(right,viewport,246.,Some(actual)));
        assert!(!submenu_points_left(left,viewport,246.,Some(actual)));
    }
}
