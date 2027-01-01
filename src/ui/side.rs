//! The panel on the right: colour, surface, layers.
use super::{icons::*, theme::*, widgets::*, *};
use crate::{engine::{byte, doc::*, pool::{Cel, TILE}}, stock, studio::{Studio, Tool, layers::Thumb}};
use egui::{Color32, Mesh, Sense, Stroke, StrokeKind, TextureHandle, epaint::Vertex};
use std::rc::Rc;

const W: f32 = super::SIDE - 24.0;
const LAYER_MENU_WIDTH: f32 = 246.0;

// The divider is independent of the selected layer. Keep enough room for
// compact properties, the layer controls and at least two visible rows.
const DIVIDER: f32 = 12.0;
const DEFAULT_SPLIT: f32 = 0.51;
fn split_height(height: f32, fraction: f32) -> f32 {
    let usable = (height - DIVIDER).max(0.0);
    let lo = 130.0_f32.min(usable * 0.45);
    let hi = usable - 164.0_f32.min(usable * 0.48);
    (usable * if fraction.is_finite() { fraction.clamp(0.15, 0.85) } else { DEFAULT_SPLIT }).clamp(lo, hi)
}

pub fn show(ui: &mut Ui, st: &mut Studio, shelf: &mut Shelf) {
    let t = theme();
    let r = ui.max_rect();
    ui.painter().rect_filled(r, egui::CornerRadius { nw: 0, ne: 0, sw: 0, se: 12 }, t.panel);
    ui.painter().vline(r.left() + 0.5, r.y_range(), Stroke::new(1.0, t.line));

    let inner = r.shrink2(vec2(12.0, 12.0));
    let height = inner.height().max(0.0);
    let mut top = split_height(height, st.set.side_split);
    let handle = |top: f32| Rect::from_min_size(pos2(r.left(), inner.top() + top), vec2(r.width(), DIVIDER));
    let id = Id::unique("sidebar-divider");
    let resp = ui.interact(handle(top), id, Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical);
    if resp.double_clicked() {
        st.set.side_split = DEFAULT_SPLIT;
        top = split_height(height, st.set.side_split);
    } else if resp.dragged() && let Some(p) = resp.interact_pointer_pos() {
        let usable = (height - DIVIDER).max(1.0);
        top = split_height(height, (p.y-inner.top()-DIVIDER*0.5)/usable);
        st.set.side_split = top / usable;
    }
    let _ = named(resp.clone(), tr("Drag to resize, double-click to reset"));
    let div = handle(top);
    let c = if resp.hovered() || resp.dragged() { t.text } else { t.dim };
    ui.painter().hline(div.x_range(), div.center().y, Stroke::new(1.0, t.line));
    ui.painter().rect_filled(Rect::from_center_size(div.center(),vec2(34.0,4.0)), 2.0, c);

    let props = Rect::from_min_max(inner.min, pos2(inner.right(), div.top()));
    let stack = Rect::from_min_max(pos2(inner.left(), div.bottom()), inner.max);
    let mut p = ui.new_child(egui::UiBuilder::new().id_salt("properties").max_rect(props));
    p.set_clip_rect(ui.clip_rect().intersect(Rect::from_min_max(pos2(r.left(),props.top()),pos2(r.right(),props.bottom()))));
    p.spacing_mut().item_spacing.y = 6.0;
    title(&mut p,tr("Properties"));
    let mode = if st.editing_mask(){1} else if st.engine.state.layer().is_some_and(|l|l.adjustment().is_some()){2}else{0};
    if mode==1 { mask_header(&mut p,st); }
    let body_height=p.available_height().max(0.0);
    egui::ScrollArea::vertical().id_salt(("properties-scroll",mode)).auto_shrink([false,false]).max_height(body_height).show(&mut p, |ui| in_scroll_panel(|| {
        ui.set_width(W);
        if mode==1 { mask_colors(ui,st); }
        else if let Some(l) = st.engine.state.layer().cloned() && let Some(a) = l.adjustment() { adjustment_panel(ui, st, l.id, a); }
        else { color(ui, st,body_height); line(ui); surface(ui, st, shelf); }
    }));

    let mut l = ui.new_child(egui::UiBuilder::new().id_salt("layers").max_rect(stack));
    l.set_clip_rect(ui.clip_rect().intersect(Rect::from_min_max(pos2(r.left(),stack.top()),pos2(r.right(),stack.bottom()))));
    l.spacing_mut().item_spacing.y = 6.0;
    layers(&mut l, st, shelf);
}

// Keep the return action in the fixed header, even if the mask controls are
// scrolled or the properties region is short.
fn mask_header(ui: &mut Ui, st: &mut Studio) {
    let Some(mask) = st.engine.state.layer().cloned() else {return};
    let Some(owner) = mask.mask_of else {return};
    let t=theme();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x=6.0;
        let (r, resp)=ui.allocate_exact_size(vec2(32.0,32.0),Sense::hover());
        checks(ui.painter(),r,5.0);
        if let Some(tex)=thumb(ui.ctx(),st,&mask) {
            let s=st.size();
            let s=vec2(s.x,s.y)*(28.0/s.max_element());
            ui.painter().image(tex.id(),Rect::from_center_size(r.center(),s),Rect::from_min_max(pos2(0.0,0.0),pos2(1.0,1.0)),Color32::WHITE);
        }
        ui.painter().rect_stroke(r,6.0,Stroke::new(1.5,t.text),StrokeKind::Inside);
        let _=hint(resp,tr("Active mask"),mask.name.as_str());
        let owner_name=st.engine.state.index(owner).map(|i|st.engine.state.layers[i].name.as_str()).unwrap_or("");
        let (name,name_resp)=ui.allocate_exact_size(vec2(W-76.0,32.0),Sense::hover());
        let _=hint(name_resp,mask.name.as_str(),owner_name);
        let p=ui.painter().with_clip_rect(name);
        p.text(pos2(name.left(),name.center().y-7.0),Align2::LEFT_CENTER,&mask.name,bold(13.0),t.text);
        p.text(pos2(name.left(),name.center().y+8.0),Align2::LEFT_CENTER,owner_name,font(11.5),t.dim);
        let b=tool(ui,LEFT,false,32.0,"");
        ui.painter().rect_stroke(b.rect,9.0,Stroke::new(1.0,t.line),StrokeKind::Inside);
        if hint(b,tr("Return to layer"),owner_name).clicked(){st.pick_layer(owner);}
    });
}

fn line(ui: &mut Ui) { let (r, _) = ui.allocate_exact_size(vec2(W, 7.0), Sense::hover()); ui.painter().hline(egui::Rangef::new(r.left() - 12.0, r.right() + 12.0), r.center().y, Stroke::new(1.0, theme().line)); }

fn adjustment_panel(ui: &mut Ui, st: &mut Studio, id: u32, old: Adjustment) {
    let t=theme();
    let has_mask=st.engine.state.mask_for(id).is_some();
    let enabled=st.engine.state.index(id).is_some_and(|i|st.engine.state.layers[i].visible);
    let (reset,mask)=ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x=4.0;
        let (r,resp)=ui.allocate_exact_size(vec2(W-56.0,28.0),Sense::hover());
        let g=ui.painter().layout(tr(old.name()).into(),bold(13.5),if enabled{t.text}else{t.dim},r.width());
        ui.painter().with_clip_rect(r).galley(pos2(r.left(),r.center().y-g.size().y*0.5),g,if enabled{t.text}else{t.dim});
        let _=hint(resp,tr(old.name()),tr("Changes colors below without changing the paint, alpha or material."));
        let reset=ui.add_enabled_ui(!old.is_identity(),|ui|small(ui,RESET,false,tr("Reset adjustment"))).inner.clicked();
        let mask=mask_button(ui,if has_mask{tr("Edit layer mask")}else{tr("Add layer mask")}).clicked();
        (reset,mask)
    }).inner;
    let mut a=if reset{old.neutral()}else{old};
    let signed=|v:f32|format!("{:+.0}%",v*100.0);
    let degrees=|v:f32|format!("{:+.0}°",v);
    let number=|v:f32|format!("{v:.0}");
    let gamma_text=|v:f32|format!("{v:.2}");
    let pct=||RampNumber{units:100.,suffix:"%",decimals:0,step:1.};
    let degree=||RampNumber{units:1.,suffix:"°",decimals:0,step:1.};
    let point=||RampNumber{units:1.,suffix:"",decimals:0,step:1.};
    let (mut dragging,mut started,mut stopped)=(false,false,false);
    let mut track=|r:egui::Response| { dragging |= r.dragged(); started |= r.drag_started(); stopped |= r.drag_stopped(); };
    match &mut a {
        Adjustment::HueSaturation { hue, saturation } => {
            track(ramp_slide(ui,hue,Slide{name:tr("Hue shift"),min:-180.,max:180.,curve:false,show:&degrees},W,Ramp::Hue,degree()));
            track(ramp_slide(ui,saturation,Slide{name:tr("Saturation"),min:-1.,max:1.,curve:false,show:&signed},W,Ramp::Saturation,pct()));
        }
        Adjustment::BrightnessContrast { brightness,contrast } => {
            track(ramp_slide(ui,brightness,Slide{name:tr("Brightness"),min:-1.,max:1.,curve:false,show:&signed},W,Ramp::Gray,pct()));
            track(ramp_slide(ui,contrast,Slide{name:tr("Contrast"),min:-1.,max:1.,curve:false,show:&signed},W,Ramp::Contrast,pct()));
        }
        Adjustment::Levels { black,white,gamma } => {
            let (mut b,mut w)=(*black*255.,*white*255.);
            let bmax=(w-2.55).clamp(0.,252.45);
            let r=ramp_slide(ui,&mut b,Slide{name:tr("Black point"),min:0.,max:bmax.max(0.001),curve:false,show:&number},W,Ramp::Gray,point());
            if r.changed(){*black=(b/255.).clamp(0.,(*white-0.01).max(0.));} track(r);
            let wmin=(*black*255.+2.55).clamp(2.55,255.);
            let r=ramp_slide(ui,&mut w,Slide{name:tr("White point"),min:wmin.min(254.999),max:255.,curve:false,show:&number},W,Ramp::Gray,point());
            if r.changed(){*white=(w/255.).clamp((*black+0.01).min(1.),1.);} track(r);
            track(ramp_slide(ui,gamma,Slide{name:tr("Midtone gamma"),min:0.2,max:5.,curve:true,show:&gamma_text},W,Ramp::Gray,
                RampNumber{units:1.,suffix:"",decimals:2,step:0.01}));
        }
    }
    if started || reset {st.again=None;}
    if a!=old {st.change_adjustment(id,a,dragging && !reset);}
    if stopped || reset {st.again=None;}
    if mask {mask_layer(ui.ctx(),st,id);}
}


fn adjustment_choices(ui: &mut Ui, st: &mut Studio, target: Option<u32>) {
    for a in Adjustment::ALL {
        let help=match a {
            Adjustment::HueSaturation{..}=>tr("Change hue and color intensity."),
            Adjustment::BrightnessContrast{..}=>tr("Lighten, darken or change contrast."),
            Adjustment::Levels{..}=>tr("Set the black, white and midpoint tones."),
        };
        if item(ui,Some(TUNE),tr(a.name()),"").on_hover_text(help).clicked() {
            if let Some(id)=target {st.pick_layer(id);}
            st.add_adjustment(a);
            if let Some(g)=st.engine.state.layer().and_then(|l|l.group) {ui.data_mut(|d|d.insert_temp(Id::unique(("group-closed",g)),false));}
            ui.close();
        }
    }
}

pub fn hsv(c: [f32; 3]) -> [f32; 3] {
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let d = hi - lo;
    let h = if d < 1e-5 { 0.0 } else if hi == c[0] { ((c[1] - c[2]) / d).rem_euclid(6.0) } else if hi == c[1] { (c[2] - c[0]) / d + 2.0 } else { (c[0] - c[1]) / d + 4.0 } / 6.0;
    [h, if hi > 0.0 { d / hi } else { 0.0 }, hi]
}
pub fn rgb([h, s, v]: [f32; 3]) -> [f32; 3] { let f = |n: f32| { let k = (n + h * 6.0).rem_euclid(6.0); v - v * s * k.min(4.0 - k).clamp(0.0, 1.0) }; [f(5.0), f(3.0), f(1.0)] }

fn color(ui: &mut Ui, st: &mut Studio, height: f32) {
    let t = theme();
    let id = Id::unique("hsv");
    // Grey has no hue and black no strength: remember what they were.
    let mut c: [f32; 3] = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| hsv(st.set.color));
    if (0..3).any(|i| (rgb(c)[i] - st.set.color[i]).abs() > 0.003) { let n = hsv(st.set.color); c = [if n[1] < 0.004 { c[0] } else { n[0] }, if n[2] < 0.004 { c[1] } else { n[1] }, n[2]]; }
    let old = c;
    // Leave room for the layer rows when large controls are enabled
    // on a short display. The palette keeps its full height normally.
    let tall = (height-180.0).clamp(64.0,148.0);
    let (r, resp) = ui.allocate_exact_size(vec2(W, tall), Sense::click_and_drag());
    let quad = |c: [Color32; 4], r: Rect| { let mut m = Mesh::default(); for (p, c) in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].into_iter().zip(c) { m.vertices.push(Vertex { pos: p, uv: egui::epaint::WHITE_UV, color: c }); } m.indices = vec![0, 1, 2, 0, 2, 3]; m };
    let hue = color32(rgb([c[0], 1.0, 1.0]));
    ui.painter().add(quad([Color32::WHITE, hue, hue, Color32::WHITE], r));
    ui.painter().add(quad([Color32::TRANSPARENT, Color32::TRANSPARENT, Color32::BLACK, Color32::BLACK], r));
    round_corners(ui.painter(), r, 9.0, t.panel);
    if let Some(p) = resp.interact_pointer_pos() && (resp.dragged() || resp.clicked()) { c[1] = ((p.x - r.left()) / r.width()).clamp(0.0, 1.0); c[2] = 1.0 - ((p.y - r.top()) / r.height()).clamp(0.0, 1.0); }
    let at = pos2(r.left() + c[1] * r.width(), r.top() + (1.0 - c[2]) * r.height());
    let at = pos2(at.x.clamp(r.left() + 7.0, r.right() - 7.0), at.y.clamp(r.top() + 7.0, r.bottom() - 7.0));
    let k = motion::ease(ui.ctx(), resp.id, resp.is_pointer_button_down_on(), 0.12);
    ui.painter().circle(at, 6.5 + 3.0 * k, color32(rgb(c)), Stroke::new(2.0, Color32::WHITE));
    ui.painter().circle_stroke(at, 8.0 + 3.0 * k, Stroke::new(1.0, Color32::from_black_alpha(90)));
    let (r, resp) = ui.allocate_exact_size(vec2(W, 16.0), Sense::click_and_drag());
    for i in 0..6 { let (a, b) = (i as f32 / 6.0, (i + 1) as f32 / 6.0); let (x, y) = (color32(rgb([a, 1.0, 1.0])), color32(rgb([b, 1.0, 1.0]))); ui.painter().add(quad([x, y, y, x], Rect::from_min_max(pos2(r.left() + a * r.width(), r.top() + 2.0), pos2(r.left() + b * r.width(), r.bottom() - 2.0)))); }
    round_corners(ui.painter(), r.shrink2(vec2(0.0, 2.0)), 6.0, t.panel);
    if let Some(p) = resp.interact_pointer_pos() && (resp.dragged() || resp.clicked()) { c[0] = ((p.x - r.left()) / r.width()).clamp(0.0, 0.9999); }
    let x = (r.left() + c[0] * r.width()).clamp(r.left() + 8.0, r.right() - 8.0);
    ui.painter().circle(pos2(x, r.center().y), 7.0, hue, Stroke::new(2.0, Color32::WHITE));
    ui.painter().circle_stroke(pos2(x, r.center().y), 8.5, Stroke::new(1.0, Color32::from_black_alpha(90)));
    if c != old { st.set_color(rgb(c)); }
    ui.data_mut(|d| d.insert_temp(id, c));
    // The two colours at hand, and the number.
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (r, resp) = ui.allocate_exact_size(vec2(50.0, 30.0), Sense::click());
        let k = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
        let o = Rect::from_min_size(r.min + vec2(20.0, 6.0), vec2(30.0, 24.0)).translate(vec2(2.0, 1.0) * k);
        ui.painter().rect(o, 7.0, color32(st.set.other), Stroke::new(1.0, t.line), StrokeKind::Inside);
        let f = Rect::from_min_size(r.min, vec2(32.0, 26.0)).translate(vec2(-1.0, -1.0) * k);
        ui.painter().rect(f, 7.0, color32(st.set.color), Stroke::new(2.0, t.panel), StrokeKind::Outside);
        ui.painter().rect_stroke(f, 7.0, Stroke::new(1.0, t.line), StrokeKind::Inside);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Swap colors")));
        if shortcut(resp,tr("Swap colors"),"X").clicked() { swap(st); }
        hex(ui, st);
        if small(ui, PLUS, false, tr("Save this color")).clicked() { let c = st.set.color; if !st.set.palette.contains(&c) { st.set.palette.push(c); } }
    });
    // Last used, then the set.
    let dots = |ui: &mut Ui, list: Vec<[f32; 3]>, now: [f32; 3], own: bool| -> (Option<[f32; 3]>, Option<usize>) {
        let (mut hit, mut gone) = (None, None);
        let n = 12;
        let s = (W - 4.0 * (n as f32 - 1.0)) / n as f32;
        egui::Grid::new(("dots", own)).spacing(vec2(4.0, 4.0)).min_col_width(s).min_row_height(s).show(ui, |ui| for (i, c) in list.iter().enumerate() {
            let r = swatch(ui, *c, vec2(s, s), byte(*c) == byte(now));
            if r.clicked() { hit = Some(*c); }
            if own { r.context_menu(|ui| if item(ui, Some(TRASH), tr("Remove this color"), "").clicked() { gone = Some(i); ui.close(); }); }
            if i % n == n - 1 { ui.end_row(); }
        });
        (hit, gone)
    };
    if st.set.last.is_empty() { st.set.last = vec![st.set.color, st.set.other]; }
    if let (Some(c), _) = dots(ui, st.set.last.clone(), st.set.color, false) { st.set_color(c); }
    let (hit, gone) = dots(ui, st.set.palette.clone(), st.set.color, true);
    if let Some(c) = hit { st.set_color(c); }
    if let Some(i) = gone { st.set.palette.remove(i); }
}
pub fn swap(st: &mut Studio) {
    if st.editing_mask() { st.mask_gray = 1.0 - st.mask_gray; }
    else { let c = st.set.color; st.set_color(st.set.other); st.set.other = c; }
}
fn mask_colors(ui: &mut Ui, st: &mut Studio) {
    let t=theme();
    // Black and white are the existing brush endpoints, not additional
    // layers or colors. The ramp controls the actual mask brush gray.
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x=6.0;
        let width=(W-44.0)*0.5;
        for (gray,label,detail) in [(0.0,tr("Hide"),tr("Black hides")), (1.0,tr("Reveal"),tr("White reveals"))] {
            let (r,b)=ui.allocate_exact_size(vec2(width,32.0),Sense::click());
            let c=Color32::from_gray((gray*255.) as u8);
            let inverse=if gray==0.0{Color32::WHITE}else{Color32::BLACK};
            ui.painter().rect_filled(r,8.0,c);
            ui.painter().rect_stroke(r,8.0,Stroke::new(1.0,t.line),StrokeKind::Inside);
            ui.painter().text(r.center(),Align2::CENTER_CENTER,label,bold(12.5),inverse);
            if st.mask_gray==gray {
                ui.painter().rect_stroke(r.shrink(2.),6.0,Stroke::new(1.5,inverse),StrokeKind::Inside);
            } else if b.hovered() {
                ui.painter().rect_stroke(r.shrink(2.),6.0,Stroke::new(1.0,inverse.gamma_multiply(0.6)),StrokeKind::Inside);
            }
            if hint(b,label,detail).clicked(){st.mask_gray=gray;}
        }
        let b=tool(ui,SWAP,false,32.0,"");
        if shortcut_hint(b,tr("Swap colors"),"X",tr("Black hides, white reveals. Gray partially reveals. Erase to reveal.")).clicked(){
            if st.tool==Tool::Gradient {st.swap_gradient_colors();}else{swap(st);}
        }
    });
    ramp_slide(ui,&mut st.mask_gray,Slide{name:tr("Mask brush"),min:0.,max:1.,curve:false,show:&percent},W,Ramp::Gray,
        RampNumber{units:100.,suffix:"%",decimals:0,step:1.});
}

/// Strength to the right, light upwards.
pub fn field(p: &egui::Painter, r: Rect, hue: Color32, corner: f32, back: Color32) {
    for c in [[Color32::WHITE, hue, hue, Color32::WHITE], [Color32::TRANSPARENT, Color32::TRANSPARENT, Color32::BLACK, Color32::BLACK]] { let mut m = Mesh::default(); for (p, c) in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].into_iter().zip(c) { m.vertices.push(Vertex { pos: p, uv: egui::epaint::WHITE_UV, color: c }); } m.indices = vec![0, 1, 2, 0, 2, 3]; p.add(m); }
    round_corners(p, r, corner, back);
}
/// Cuts the corners of something square by painting over them.
pub fn round_corners(p: &egui::Painter, r: Rect, k: f32, back: Color32) {
    for (c, sx, sy) in [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.right_bottom(), -1.0, -1.0), (r.left_bottom(), 1.0, -1.0)] {
        let mut m = Mesh::default();
        m.colored_vertex(c - vec2(sx, sy) * 0.5, back);
        for i in 0..=8 { let a = i as f32 / 8.0 * std::f32::consts::FRAC_PI_2; m.colored_vertex(pos2(c.x + sx * k * (1.0 - a.sin()), c.y + sy * k * (1.0 - a.cos())), back); }
        for i in 1..=8 { m.add_triangle(0, i, i + 1); }
        p.add(m);
    }
}
fn hex(ui: &mut Ui, st: &mut Studio) {
    let t = theme();
    let id = Id::unique("hex");
    let focus = ui.memory(|m| m.has_focus(id));
    let mut s: String = if focus { ui.data(|d| d.get_temp(id)).unwrap_or_default() } else { crate::vector::hex(st.set.color)[1..].to_uppercase() };
    let (r, _) = ui.allocate_exact_size(vec2(W - 50.0 - 24.0 - 12.0, 28.0), Sense::hover());
    ui.painter().rect_filled(r, 8.0, t.raised);
    if focus { ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0, t.dim), StrokeKind::Inside); }
    ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, "#", font(12.5), t.dim);
    let e = super::widgets::put(ui, Rect::from_min_max(r.min + vec2(20.0, 5.0), r.max - vec2(6.0, 3.0)), egui::TextEdit::singleline(&mut s).id(id).frame(egui::Frame::NONE).font(bold(12.5)).char_limit(7));
    if e.gained_focus() { let n = s.chars().count(); let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default(); state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n)))); state.store(ui.ctx(), id); }
    if e.changed() || e.gained_focus() {
        let h: String = s.chars().filter(char::is_ascii_hexdigit).collect();
        let h = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h };
        if h.len() == 6 && e.changed() && let Ok(v) = u32::from_str_radix(&h, 16) { st.set_color([16, 8, 0].map(|k| (v >> k & 255) as f32 / 255.0)); }
        ui.data_mut(|d| d.insert_temp(id, s));
    }
}

fn surface(ui: &mut Ui, st: &mut Studio, shelf: &mut Shelf) {
    let t = theme();
    let Some(l) = st.engine.state.layer().cloned() else { return };
    let m = l.mat;
    let now = m.on.then(|| (m.preset as usize).saturating_sub(1).min(stock::STUFF.len() - 1));
    let name = now.map_or(tr("Color only"), |i| tr(stock::STUFF[i].name));
    let (r, resp) = ui.allocate_exact_size(vec2(W, 40.0), Sense::click());
    let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    ui.painter().rect_filled(r.expand2(vec2(6.0, 0.0)), 9.0, t.raised.gamma_multiply(h));
    let c = Rect::from_min_size(r.min + vec2(0.0, 4.0), vec2(32.0, 32.0));
    match now { Some(i) => { let b = ball(ui.ctx(), shelf, i); ui.painter().image(b.id(), c, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); } None => { ui.painter().circle_filled(c.center(), 14.0, t.raised); MATERIAL.live(ui.painter(), &resp, c.center(), 16.0, false, t.dim); } }
    ui.painter().text(pos2(c.right() + 9.0, r.center().y - 7.5), Align2::LEFT_CENTER, tr("Material"), font(11.0), t.dim);
    ui.painter().text(pos2(c.right() + 9.0, r.center().y + 8.0), Align2::LEFT_CENTER, name, bold(13.0), t.text);
    DOWN.paint(ui.painter(), pos2(r.right() - 9.0, r.center().y), 15.0, false, t.dim);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Material")));
    popup_at(&resp, 268.0, egui::RectAlign::LEFT_START, |ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        super::widgets::pick(ui, &mut st.set.material_new, &[(true, tr("On a new layer")), (false, tr("On this layer"))], 268.0);
        ui.add_space(2.0);
        egui::Grid::new("stuff").spacing(vec2(4.0, 4.0)).show(ui, |ui| for i in 0..stock::STUFF.len() {
            let (r, b) = ui.allocate_exact_size(vec2(64.0, 72.0), Sense::click());
            let on = now == Some(i);
            let h = motion::ease(ui.ctx(), b.id.with("h"), b.hovered(), 0.14);
            ui.painter().rect_filled(r, 10.0, if on { t.hover } else { t.raised.gamma_multiply(h) });
            let img = ball(ui.ctx(), shelf, i);
            ui.painter().image(img.id(), Rect::from_center_size(pos2(r.center().x, r.top() + 30.0), vec2(44.0, 44.0) * (1.0 + 0.07 * h)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            ui.painter().text(pos2(r.center().x, r.bottom() - 10.0), Align2::CENTER_CENTER, tr(stock::STUFF[i].name), if on { bold(11.0) } else { font(11.0) }, t.text);
            if b.clicked() { st.set_material(l.id, Some(i)); if l.is_blank() || st.set.material_new { st.set_color(stock::STUFF[i].color); } }
            if i % 4 == 3 { ui.end_row(); }
        });
        rule(ui);
        if item_on(ui, Some(EMPTY), tr("Color only"), "", now.is_none()).on_hover_text(tr("Keeps the material of the layers below")).clicked() { st.set_material(l.id, None); ui.close(); }
    });
    if !m.on { return; }
    let (r, open) = ui.allocate_exact_size(vec2(W, 20.0), Sense::click());
    let k = motion::ease(ui.ctx(), open.id, st.set.material_open, 0.18);
    ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, tr("Adjust material"), font(12.0), if open.hovered() { t.text } else { t.dim });
    if st.set.material_open { DOWN } else { RIGHT }.paint(ui.painter(), pos2(r.right() - 9.0, r.center().y), 14.0, false, t.dim);
    if open.clicked() { st.set.material_open = !st.set.material_open; }
    if k <= 0.01 { return; }
    let mut n = m;
    let half = (W - 6.0) * 0.5;
    ui.scope(|ui| {
        ui.set_opacity(k);
        ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
        ui.horizontal(|ui| { slide(ui, &mut n.shine, Slide { name: tr("Shine"), min: 0.0, max: 1.0, curve: false, show: &percent }, half); slide(ui, &mut n.metal, Slide { name: tr("Metal"), min: 0.0, max: 1.0, curve: false, show: &percent }, half); });
        ui.horizontal(|ui| { slide(ui, &mut n.raise, Slide { name: tr("Paint height"), min: -1.0, max: 1.0, curve: false, show: &percent }, half).on_hover_text(tr("Raises your strokes, or presses them in")); slide(ui, &mut n.glow, Slide { name: tr("Glow"), min: 0.0, max: 1.0, curve: false, show: &percent }, half); });
        if n.pattern > 0 {
            ui.horizontal(|ui| { slide(ui, &mut n.bump, Slide { name: tr("Bump depth"), min: 0.0, max: 1.5, curve: false, show: &percent }, half); slide(ui, &mut n.tint, Slide { name: tr("Color variation"), min: 0.0, max: 1.0, curve: false, show: &percent }, half).on_hover_text(tr("How much the texture also changes the color")); });
            ui.horizontal(|ui| { slide(ui, &mut n.scale, Slide { name: tr("Texture scale"), min: 0.1, max: 6.0, curve: true, show: &percent }, half); slide(ui, &mut n.angle, Slide { name: tr("Texture angle"), min: 0.0, max: std::f32::consts::PI, curve: false, show: &|v| format!("{:.0}°", v.to_degrees()) }, half); });
        }
    });
    if n != m { st.layer(l.id, "Surface", |l| l.mat = n); }
}
fn ball(ctx: &egui::Context, shelf: &mut Shelf, i: usize) -> TextureHandle { shelf.get(ctx, (4, i as u64), || (112, 112, stock::ball(i, 112))) }

pub fn blend_name(b: Blend) -> &'static str { match b { Blend::Normal => "Normal", Blend::Multiply => "Multiply", Blend::Screen => "Screen", Blend::Overlay => "Overlay", Blend::SoftLight => "Soft light", Blend::Add => "Add", Blend::Darken => "Darken", Blend::Lighten => "Lighten", Blend::Color => "Color blend" } }

fn faint_row(ui: &mut Ui, st: &mut Studio, shelf: &mut Shelf) {
    let t = theme();
    let Some(tr_) = st.trace().cloned() else { return };
    let (r, resp) = ui.allocate_exact_size(vec2(W, 40.0), Sense::click());
    let k = motion::ease(ui.ctx(), resp.id.with("on"), st.tracing, 0.14);
    let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let bg = t.raised.gamma_multiply(0.6 * h).lerp_to_gamma(t.hover, k);
    ui.painter().rect_filled(r.expand2(vec2(6.0, 0.0)), 9.0, bg);
    let img = shelf.get(ui.ctx(), (5, tr_.id), || (*tr_.small).clone());
    let th = Rect::from_min_size(pos2(r.left(), r.center().y - 16.0), vec2(32.0, 32.0));
    let s = img.resolution_vec2();
    let v = tr_.lay.visible;
    ui.painter().rect_filled(th, 6.0, t.raised);
    ui.painter().image(img.id(), Rect::from_center_size(th.center(), s * (32.0 / s.max_elem())), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(if v { 190 } else { 80 }));
    round_corners(ui.painter(), th, 6.0, t.panel.lerp_to_gamma(t.raised, 0.6 * h).lerp_to_gamma(t.hover, k));
    ui.painter().text(pos2(th.right() + 9.0, r.center().y), Align2::LEFT_CENTER, tr("Faint picture"), if st.tracing { bold(12.5) } else { font(12.5) }, if v { t.text } else { t.dim });
    let c = pos2(r.right() - 13.0, r.center().y);
    let eye = ui.interact(Rect::from_center_size(c, vec2(26.0, 30.0)), resp.id.with("eye"), Sense::click());
    if v { EYE } else { EYE_OFF }.live(ui.painter(), &eye, c, 16.0, false, if eye.hovered() { t.text } else { t.dim });
    eye.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Show or hide")));
    if eye.clicked() { st.set_trace("Show or hide", false, |l| l.visible = !v); }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, st.tracing, tr("Faint picture")));
    if resp.clicked() { if !v { st.set_trace("Show or hide", false, |l| l.visible = true); } st.hold_trace(); }
    resp.context_menu(|ui| { ui.set_width(200.0); if item(ui, Some(TRASH), tr("Delete"), "").clicked() { st.drop_trace(); ui.close(); } });
}
/// The conventional rectangle-with-a-hole mask pictogram, distinct from
/// the clipping arrow already used for alpha clipping.
fn mask_button(ui: &mut Ui, label: &str) -> egui::Response {
    let (r,resp)=ui.allocate_exact_size(vec2(24.0,24.0),Sense::click());
    let t=theme();
    let hover=motion::ease(ui.ctx(),resp.id.with("h"),resp.hovered() && ui.is_enabled(),0.12);
    ui.painter().rect_filled(r,7.0,t.hover.gamma_multiply(hover));
    let c=if ui.is_enabled(){ t.text }else{t.dim.gamma_multiply(0.45)};
    MASK.live(ui.painter(),&resp,r.center(),16.0,false,c);
    shortcut_hint(resp,label,"Ctrl+Shift+M",tr("Black hides, white reveals. Gray partially reveals. Erase to reveal."))
}
fn open_group_of(ctx:&egui::Context,st:&Studio,id:u32) {
    let owner=st.engine.state.owner(id).unwrap_or(id);
    if let Some(g)=st.engine.state.index(owner).and_then(|i|st.engine.state.layers[i].group) {
        ctx.data_mut(|d|d.insert_temp(Id::unique(("group-closed",g)),false));
    }
}
pub fn new_layer(ctx: &egui::Context, st: &mut Studio) {
    st.add_layer();
    open_group_of(ctx,st,st.engine.state.active);
}
pub fn group_layer(ctx:&egui::Context,st:&mut Studio,id:u32) {
    if st.several() {
        st.group_chosen();
        open_group_of(ctx,st,id);
        return;
    }
    if st.engine.state.index(id).is_some_and(|i|st.engine.state.layers[i].mask_of.is_none() && st.engine.state.layers[i].group.is_none()) {
        st.make_group(id);
        open_group_of(ctx,st,id);
    }
}
pub fn mask_layer(ctx:&egui::Context,st:&mut Studio,id:u32) {
    if st.engine.state.index(id).is_some_and(|i|st.engine.state.layers[i].mask_of.is_none()) {
        st.add_layer_mask(id);
        open_group_of(ctx,st,id);
    }
}
fn layers(ui: &mut Ui, st: &mut Studio, shelf: &mut Shelf) {
    let t = theme();
    let Some(now) = st.engine.state.layer().cloned() else { return };
    ui.horizontal(|ui| {
        title(ui, tr("Layers"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if shortcut(small(ui,PLUS,false,""),tr("New layer"),"Ctrl+Shift+N").clicked(){new_layer(ui.ctx(),st);}
            if ui.add_enabled_ui(st.several() || now.mask_of.is_none() && now.group.is_none(), |ui| shortcut(small(ui,FOLDER,false,""),tr("New layer group"),"Ctrl+G")).inner.clicked() { group_layer(ui.ctx(),st,now.id); }
            // Masks have their own menu action and a direct button, so the
            // new workflow is visible without hunting through preferences.
            if ui.add_enabled_ui(now.mask_of.is_none(), |ui| mask_button(ui,tr(if st.engine.state.mask_for(now.id).is_some() {"Edit layer mask"}else{"Add layer mask"}))).inner.clicked() { mask_layer(ui.ctx(),st,now.id); }
            let adjustment = small(ui,TUNE,false,tr("New adjustment layer"));
            popup(&adjustment,LAYER_MENU_WIDTH,|ui| adjustment_choices(ui,st,None));
            let d = small(ui, DOTS, false, tr("Layer options"));
            popup(&d, LAYER_MENU_WIDTH, |ui| layer_menu(ui, st, &now));
        });
    });
    if now.mask_of.is_some() {
        let mut o = now.opacity;
        let r=slide(ui, &mut o, Slide { name: tr("Mask strength"), min: 0.0, max: 1.0, curve: false, show: &percent }, W); if r.drag_started() || (r.changed() && !r.dragged()){st.again=None;} if r.changed(){st.layer(now.id,"Mask strength",|l|l.opacity=o);} if r.drag_stopped() || (r.changed() && !r.dragged()){st.again=None;}
    } else if now.adjustment().is_some() {
        let mut o=now.opacity;
        let r=slide(ui,&mut o,Slide{name:tr("Adjustment opacity"),min:0.0,max:1.0,curve:false,show:&percent},W);
        if r.drag_started() {st.again=None;}
        if r.changed() {st.layer(now.id,"Adjustment opacity",|l|l.opacity=o);}
        if r.drag_stopped() || (r.changed() && !r.dragged()) {st.again=None;}
    } else { ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let half = (W - 6.0) * 0.5;
        let (r, b) = ui.allocate_exact_size(vec2(half, 28.0), Sense::click());
        let h = motion::ease(ui.ctx(), b.id.with("h"), b.hovered(), 0.12);
        ui.painter().rect_filled(r, 8.0, t.raised.lerp_to_gamma(t.hover, h));
        ui.painter().with_clip_rect(r.shrink2(vec2(10.0, 0.0))).text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, tr(blend_name(now.blend)), font(12.0), t.text);
        DOWN.paint(ui.painter(), pos2(r.right() - 12.0, r.center().y), 13.0, false, t.dim);
        b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tr("Blend mode")));
        popup(&b, 180.0, |ui| for k in Blend::ALL { if item_on(ui, None, tr(blend_name(k)), "", k == now.blend).clicked() { st.again = None; st.layer(now.id, "Blend mode", |l| l.blend = k); st.again = None; ui.close(); } });
        let mut o = now.opacity;
        let r=slide(ui, &mut o, Slide { name: tr("Opacity"), min: 0.0, max: 1.0, curve: false, show: &percent }, half); if r.drag_started() || (r.changed() && !r.dragged()){st.again=None;} if r.changed(){st.layer(now.id,"Opacity",|l|l.opacity=o);} if r.drag_stopped() || (r.changed() && !r.dragged()){st.again=None;}
    }); }
    ui.add_space(2.0);
    // From the top down.
    const H: f32 = 42.0;
    #[derive(Clone, Copy, PartialEq)]
    enum Row { Group(u32), Layer(u32, f32) }
    let mut rows = Vec::new();
    let mut group = None;
    for l in st.engine.state.layers.iter().rev().filter(|l| l.mask_of.is_none()) {
        if l.group != group {
            group = l.group;
            if let Some(id) = group { rows.push(Row::Group(id)); }
        }
        if group.is_some_and(|id| ui.data(|d| d.get_temp::<bool>(Id::unique(("group-closed", id))).unwrap_or(false))) { continue; }
        let indent = if group.is_some() { 14.0 } else { 0.0 };
        rows.push(Row::Layer(l.id, indent));
        if let Some(id) = st.engine.state.mask_for(l.id) { rows.push(Row::Layer(id, indent + 14.0)); }
    }
    let n = rows.len();
    if n == 0 { return; }
    let pull = Id::unique("pull-layer");
    let mut dropped = None;
    let complex = st.engine.state.layers.iter().any(|l| l.group.is_some() || l.mask_of.is_some());
    // The faint picture has its place at the end where it lies.
    let faint = st.trace().map(|t| t.lay.over);
    if faint == Some(true) { faint_row(ui, st, shelf); }
    let tall = ui.available_height() - if faint == Some(false) { H + 4.0 } else { 0.0 };
    egui::ScrollArea::vertical().id_salt("layer-rows").auto_shrink([false, false]).max_height(tall.max(0.0)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (all, _) = ui.allocate_exact_size(vec2(W, H * n as f32), Sense::hover());
        let held: Option<(u32, f32)> = ui.data(|d| d.get_temp(pull));
        let target = held.map(|(_, y)| (((y - all.top()) / H).floor().max(0.0) as usize).min(n - 1));
        let from = held.and_then(|(id, _)| rows.iter().position(|r| matches!(r, Row::Layer(i, _) if *i == id)));
        for (i, row) in rows.iter().enumerate() {
            let mut slot = i;
            if !complex && let (Some(f), Some(to)) = (from, target) && f != i { if f < i && i <= to { slot -= 1; } else if to <= i && i < f { slot += 1; } }
            let is_held = from == Some(i);
            match *row {
                Row::Group(id) => {
                    let r = Rect::from_min_size(pos2(all.left(), all.top() + i as f32 * H), vec2(W, H - 2.0));
                    if ui.is_rect_visible(r) { group_row(ui, st, id, r); }
                }
                Row::Layer(id, indent) => {
                    let Some(l) = st.engine.state.index(id).map(|i| st.engine.state.layers[i].clone()) else { continue; };
                    let y = ui.ctx().animate_value_with_time(Id::unique(("row", id)), slot as f32 * H, if motion::calm() { 0.0 } else { 0.13 });
                    let y = if is_held { held.unwrap().1 - all.top() - H * 0.5 } else { y };
                    let r = Rect::from_min_size(pos2(all.left() + indent, all.top() + y), vec2(W - indent, H - 2.0));
                    if ui.is_rect_visible(r) { layer_row(ui, st, &l, r, is_held, n); }
                }
            }
        }
        if let Some(i) = target && complex {
            let y = all.top() + i as f32 * H;
            ui.painter().hline(all.x_range(), y + 1.0, Stroke::new(2.0, t.text));
        }
        if held.is_some() && !ui.input(|i| i.pointer.any_down()) { ui.data_mut(|d| d.remove::<(u32, f32)>(pull)); dropped = held.zip(target); }
    });
    if faint == Some(false) { faint_row(ui, st, shelf); }
    if let Some(((id, _), to)) = dropped {
        let dest = match rows[to] {
            Row::Layer(id, _) => st.engine.state.owner(id),
            Row::Group(g) => st.engine.state.layers.iter().rev().find(|l| l.group == Some(g) && l.mask_of.is_none()).map(|l| l.id),
        };
        if let Some(to) = dest.and_then(|id| st.engine.state.index(id)) { st.move_layer(id, to); }
    }
}
fn group_row(ui: &mut Ui, st: &mut Studio, id: u32, r: Rect) {
    let Some(g) = st.engine.state.group(id).cloned() else { return };
    let t = theme();
    let base = Id::unique(("group-row", id));
    let closed_id = Id::unique(("group-closed", id));
    let closed = ui.data(|d| d.get_temp::<bool>(closed_id).unwrap_or(false));
    let body = Rect::from_min_max(r.min, pos2(r.right() - 54.0, r.bottom()));
    let resp = ui.interact(body, base, Sense::click());
    let box_ = r.expand2(vec2(6.0, 0.0));
    ui.painter().rect_filled(box_, 9.0, t.raised.gamma_multiply(if resp.hovered() { 1.0 } else { 0.6 }));
    let mine = st.in_group(id);
    let chosen = st.picks();
    let all = !mine.is_empty() && mine.iter().all(|i| chosen.contains(i));
    let k = motion::ease(ui.ctx(), base.with("all"), all, 0.14);
    ui.painter().rect_filled(box_, 9.0, t.hover.gamma_multiply(k));
    let fold_c = pos2(r.left()+9.0, r.center().y);
    let fold = ui.interact(Rect::from_center_size(fold_c, vec2(24.0, 30.0)), base.with("fold"), Sense::click());
    if closed { RIGHT } else { DOWN }.live(ui.painter(), &fold, fold_c, 14.0, false, if fold.hovered() { t.text } else { t.dim });
    if fold.on_hover_text(tr("Open or close the group")).clicked() { ui.data_mut(|d| d.insert_temp(closed_id, !closed)); }
    FOLDER.paint(ui.painter(), pos2(r.left()+25.0, r.center().y), 17.0, false, t.dim);
    let edit = base.with("name");
    let name = Rect::from_min_max(pos2(r.left()+39.0,r.center().y-10.0),pos2(body.right(),r.center().y+10.0));
    if let Some(mut s) = ui.data(|d| d.get_temp::<String>(edit)) {
        let e = super::widgets::put(ui, name, egui::TextEdit::singleline(&mut s).id(edit.with("e")).frame(egui::Frame::NONE).font(bold(12.5)));
        if !e.has_focus() && !e.lost_focus() { e.request_focus(); }
        if e.lost_focus() {
            ui.data_mut(|d| d.remove::<String>(edit));
            let s = s.trim();
            if !s.is_empty() && s != g.name && !ui.input(|i| i.key_pressed(egui::Key::Escape)) { st.group_edit(id, "Rename group", false, |g| g.name = s.to_string()); }
        } else { ui.data_mut(|d| d.insert_temp(edit, s)); }
    } else {
        let label = if g.opacity < 0.999 { format!("{} · {:.0}%",g.name,g.opacity*100.0) } else { g.name.clone() };
        ui.painter().with_clip_rect(name).text(name.left_center(), Align2::LEFT_CENTER, label, bold(12.5), if g.visible { t.text } else { t.dim });
    }
    let eye_c = pos2(r.right()-40.0, r.center().y);
    let eye = ui.interact(Rect::from_center_size(eye_c, vec2(24.0,30.0)), base.with("eye"), Sense::click());
    (if g.visible { EYE } else { EYE_OFF }).live(ui.painter(), &eye, eye_c, 16.0, false, t.dim);
    if eye.on_hover_text(tr("Show or hide group")).clicked() { st.group_edit(id, "Show or hide group", false, |g| g.visible = !g.visible); }
    let menu_c = pos2(r.right()-13.0, r.center().y);
    let menu = ui.interact(Rect::from_center_size(menu_c,vec2(26.0,30.0)),base.with("menu"),Sense::click());
    DOTS.live(ui.painter(), &menu, menu_c, 16.0, false, t.dim);
    popup(&menu, 236.0, |ui| {
        let mut opacity = g.opacity;
        let o = slide(ui, &mut opacity, Slide { name: tr("Group opacity"), min: 0.0, max: 1.0, curve: false, show: &percent }, 236.0);
        if o.drag_started() || (o.changed() && !o.dragged()){st.again=None;} if o.changed() { st.group_edit(id, "Group opacity", o.dragged() && st.again == Some("Group opacity"), |g| g.opacity = opacity); st.again = Some("Group opacity"); }
        if o.drag_stopped() || (o.changed() && !o.dragged()) { st.again = None; }
        if item(ui, Some(PEN_), tr("Rename"), "").clicked() { ui.data_mut(|d| d.insert_temp(edit,g.name.clone())); ui.close(); }
        let first = st.engine.state.layers.first().is_some_and(|l| l.group == Some(id));
        let last = st.engine.state.layers.last().is_some_and(|l| l.group == Some(id));
        if ui.add_enabled_ui(!last, |ui| item(ui, Some(RIGHT), tr("Move group up"), "")).inner.clicked() { st.group_move(id, true); ui.close(); }
        if ui.add_enabled_ui(!first, |ui| item(ui, Some(DOWN), tr("Move group down"), "")).inner.clicked() { st.group_move(id, false); ui.close(); }
        if item(ui, Some(MOVE), tr("Move the whole group"), "").clicked() { st.pick_group(id, false); st.go(Tool::Move); ui.close(); }
        let locked = mine.iter().all(|i| st.held(*i));
        if item(ui, Some(if locked { UNLOCK } else { LOCK }), if locked { tr("Unlock all layers") } else { tr("Lock all layers") }, "").clicked() { st.hold_all(mine.clone(), !locked); ui.close(); }
        if item(ui, Some(FOLDER), tr("Ungroup"), "").clicked() { st.ungroup(id); ui.close(); }
    });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, all, &g.name));
    if resp.double_clicked() { ui.data_mut(|d| d.insert_temp(edit, g.name.clone())); }
    let resp = resp.on_hover_text(tr("Click to choose the whole group. Then V moves, resizes and turns it as one"));
    if resp.clicked() { let m = ui.input(|i| i.modifiers); st.pick_group(id, m.command || m.shift); }
}
fn layer_row(ui: &mut Ui, st: &mut Studio, l: &Rc<Layer>, r: Rect, held: bool, n: usize) {
    let t = theme();
    let id = Id::unique(("layer", l.id));
    let now = st.engine.state.active == l.id;
    let on = now || st.picks().contains(&l.id) && l.mask_of.is_none();
    let shown = l.visible && l.group.and_then(|g|st.engine.state.group(g)).is_none_or(|g|g.visible);
    let resp = ui.interact(r, id, if l.mask_of.is_some() { Sense::click() } else { Sense::click_and_drag() });
    let k = motion::ease(ui.ctx(), id.with("on"), on, 0.14);
    let h = motion::ease(ui.ctx(), id.with("h"), resp.hovered(), 0.12);
    let p = if held { ui.ctx().layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("held"))) } else { ui.painter().clone() };
    let box_ = r.expand2(vec2(6.0, 0.0));
    if held { p.add(shadow().as_shape(box_, 9)); }
    p.rect_filled(box_, 9.0, if held { t.hover } else { t.raised.gamma_multiply(0.6 * h).lerp_to_gamma(t.hover, k) });
    let clip = if l.clip { 14.0 } else { 0.0 };
    if l.clip { CLIP.paint(&p, pos2(r.left() + 6.0, r.center().y), 13.0, false, t.dim); }
    let th = Rect::from_min_size(pos2(r.left() + clip, r.center().y - 16.0), vec2(32.0, 32.0));
    if l.adjustment().is_some() {
        p.rect_filled(th,6.0,t.raised);
        TUNE.paint(&p,th.center(),19.0,false,if shown {t.text} else {t.dim});
    } else {
        checks(&p, th, 6.0);
        if let Some(tex) = thumb(ui.ctx(), st, l) { let s = st.size(); let s = vec2(s.x, s.y) * (32.0 / s.max_element()); p.image(tex.id(), Rect::from_center_size(th.center(), s), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(if shown { 255 } else { 90 })); }
    }
    round_corners(&p, th, 6.0, if held { t.hover } else { t.panel.lerp_to_gamma(t.raised, 0.6 * h).lerp_to_gamma(t.hover, k) });
    if l.mask_of.is_some() {
        // White/black thumbnail is distinct even on a light UI. The active
        // mask gets a high-contrast keyline rather than a color-only cue.
        p.rect_stroke(th.expand(if on { 1.5 } else { 0.0 }),6.0,Stroke::new(if on { 1.5 } else { 1.0 },if on {t.text}else{t.dim}),StrokeKind::Inside);
    }
    let mut right = r.right() - 28.0;
    let eye = ui.interact(Rect::from_center_size(pos2(r.right() - 13.0, r.center().y), vec2(26.0, 30.0)), id.with("eye"), Sense::click());
    let i = if l.visible { EYE } else { EYE_OFF };
    i.live(&p, &eye, pos2(r.right() - 13.0, r.center().y), 16.0, false, if l.visible { if eye.hovered() { t.text } else { t.dim } } else { t.dim.gamma_multiply(0.6) });
    eye.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr(if l.mask_of.is_some() { "Enable or disable mask" } else { "Show or hide" })));
    let eye = eye.on_hover_text(tr(if l.mask_of.is_some() { "Enable or disable mask" } else { "Show or hide" }));
    if eye.clicked() { let v = !l.visible; st.again = None; st.layer(l.id, "Show or hide", |l| l.visible = v); st.again = None; }
    let sign = match l.kind { Kind::Vector(_) => Some(SHAPES), Kind::Sticker(_) => Some(STICKER), Kind::Paint | Kind::Adjustment(_) => None };
    let bolt = l.mask_of.is_none() && (l.hold || resp.hovered() || ui.rect_contains_pointer(r)) && l.adjustment().is_none() && !held;
    if bolt {
        let c = pos2(right - 6.0, r.center().y);
        let b = ui.interact(Rect::from_center_size(c, vec2(20.0, 30.0)), id.with("bolt"), Sense::click());
        if l.hold { LOCK } else { UNLOCK }.live(&p, &b, c, 15.0, l.hold, if l.hold || b.hovered() { t.text } else { t.dim.gamma_multiply(0.6) });
        let words = if l.hold { tr("Unlock layer") } else { tr("Lock layer") };
        b.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, l.hold, words));
        if shortcut_hint(b, words, "Ctrl+L", tr("A locked layer cannot be painted on, moved or deleted")).clicked() { st.hold(l.id, !l.hold); }
        right -= 20.0;
    }
    for s in [l.lock.then_some(SEE_THROUGH), sign].into_iter().flatten() { s.paint(&p, pos2(right - 6.0, r.center().y), 13.0, false, t.dim); right -= 18.0; }
    let edit = id.with("name");
    let tx = th.right() + 9.0;
    let name = Rect::from_min_max(pos2(tx, r.center().y - 10.0), pos2(right, r.center().y + 10.0));
    let writing: Option<String> = ui.data(|d| d.get_temp(edit));
    if let Some(mut s) = writing {
        let e = super::widgets::put(ui, name, egui::TextEdit::singleline(&mut s).id(edit.with("e")).frame(egui::Frame::NONE).font(bold(12.5)));
        if !e.has_focus() && !e.lost_focus() { e.request_focus(); }
        if e.lost_focus() { ui.data_mut(|d| d.remove::<String>(edit)); let s = s.trim().to_string(); if !s.is_empty() && s != l.name && !ui.input(|i| i.key_pressed(egui::Key::Escape)) { st.again = None; st.layer(l.id, "Rename", |l| l.name = s); st.again = None; } } else { ui.data_mut(|d| d.insert_temp(edit, s)); }
    } else {
        let effect = l.adjustment().map(|a|tr(a.name()));
        let sub = if l.mat.on { Some(tr(stock::STUFF[(l.mat.preset as usize).saturating_sub(1).min(15)].name)) } else { effect.filter(|n|*n != l.name) };
        let two = sub.is_some();
        let c = if shown { t.text } else { t.dim };
        let q = p.with_clip_rect(name.expand2(vec2(0.0, 8.0)).intersect(p.clip_rect()));
        q.text(pos2(tx, r.center().y - if two { 7.0 } else { 0.0 }), Align2::LEFT_CENTER, &l.name, if now { bold(12.5) } else { font(12.5) }, c);
        if let Some(sub)=sub { q.text(pos2(tx, r.center().y + 8.0), Align2::LEFT_CENTER, sub, font(10.5), t.dim); }
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &l.name));
    if resp.clicked() {
        let m = ui.input(|i| i.modifiers);
        if l.mask_of.is_none() && m.command { st.pick_also(l.id); } else if l.mask_of.is_none() && m.shift { st.pick_through(l.id); } else { st.pick_layer(l.id); }
    }
    if resp.double_clicked() { ui.data_mut(|d| d.insert_temp(edit, l.name.clone())); }
    if l.mask_of.is_none() && resp.dragged() && n > 1 && let Some(q) = resp.interact_pointer_pos() { if st.engine.state.active != l.id { st.pick_layer(l.id); } ui.data_mut(|d| d.insert_temp(Id::unique("pull-layer"), (l.id, q.y))); }
    resp.context_menu(|ui| { ui.set_width(LAYER_MENU_WIDTH); layer_menu(ui, st, l) });
}
fn layer_menu(ui: &mut Ui, st: &mut Studio, l: &Rc<Layer>) {
    ui.set_width(LAYER_MENU_WIDTH);
    let max_height=(ui.ctx().content_rect().height()-30.0).max(90.0);
    egui::ScrollArea::vertical().id_salt("layer-menu-scroll").auto_shrink([false,true]).max_height(max_height).min_scrolled_height(max_height).show(ui,|ui| {
        ui.set_width(LAYER_MENU_WIDTH);
        layer_menu_items(ui,st,l);
    });
}
fn layer_menu_items(ui: &mut Ui, st: &mut Studio, l: &Rc<Layer>) {
    let id = l.id;
    let mut done = false;
    if item(ui,Some(PLUS),tr("New layer"),"Ctrl+Shift+N").clicked() {
        st.pick_layer(id);new_layer(ui.ctx(),st);done=true;
    }
    if let Some(owner) = l.mask_of {
        if item(ui, Some(BRUSH), tr("Edit layer mask"), "").clicked() { st.pick_layer(id); done = true; }
        if item(ui, None, tr("Select masked layer"), "").clicked() { st.pick_layer(owner); done = true; }
        if item(ui, Some(TRASH), tr("Remove layer mask"), "").clicked() { st.drop_layer(id); done = true; }
        if done { ui.close(); }
        return;
    }
    let _=submenu(ui,TUNE,tr("New adjustment layer"),LAYER_MENU_WIDTH,|ui| adjustment_choices(ui,st,Some(id)));
    if st.engine.state.mask_for(id).is_none() {
        if item(ui, Some(GRAY), tr("Add layer mask"), "Ctrl+Shift+M").clicked() { mask_layer(ui.ctx(),st,id); done = true; }
    } else if item(ui, Some(GRAY), tr("Edit layer mask"), "Ctrl+Shift+M").clicked() { mask_layer(ui.ctx(),st,id); done = true; }
    if (l.group.is_none() || st.several()) && item(ui, Some(FOLDER), tr("New layer group"), "Ctrl+G").clicked() { group_layer(ui.ctx(),st,id); done = true; }
    let groups = st.engine.state.groups.clone();
    if !groups.is_empty() {
        for g in groups.iter().filter(|g| l.group != Some(g.id)) {
            let name = format!("{}: {}", tr("Move to group"), g.name);
            if item(ui, Some(FOLDER), &name, "").clicked() { st.assign_group(id, Some(g.id)); ui.data_mut(|d|d.insert_temp(Id::unique(("group-closed",g.id)),false)); done = true; }
        }
    }
    if l.group.is_some() && item(ui, Some(FOLDER), tr("Remove from group"), "").clicked() { st.assign_group(id, None); done = true; }
    rule(ui);
    if item(ui, Some(COPY), tr("Duplicate layer"), "Ctrl+J").clicked() { st.copy_layer(id); done = true; }
    if ui.add_enabled_ui(st.can_merge(id), |ui| item(ui, Some(MERGE), tr("Merge down"), "Ctrl+M")).inner.clicked() { st.merge(id); done = true; }
    if matches!(l.kind, Kind::Vector(_) | Kind::Sticker(_)) && item(ui, Some(BRUSH), tr("Convert to paint"), "").on_hover_text(tr("Lets you paint and erase on it, but its shapes can no longer be edited")).clicked() { st.to_paint(id); done = true; }
    if item(ui, Some(PEN_), tr("Rename"), "").clicked() { ui.data_mut(|d| d.insert_temp(Id::unique(("layer", id)).with("name"), l.name.clone())); done = true; }
    rule(ui);
    if l.adjustment().is_none() && item_on(ui, Some(CLIP), tr("Clip to layer below"), "", l.clip).on_hover_text(tr("Shows only where the layer below has paint")).clicked() { let v = !l.clip; st.again = None; st.layer(id, "Clip to layer below", |l| l.clip = v); st.again = None; done = true; }
    if matches!(l.kind, Kind::Paint) && item_on(ui, Some(SEE_THROUGH), tr("Lock transparency"), "", l.lock).on_hover_text(tr("Paint only where this layer already has paint")).clicked() { let v = !l.lock; st.again = None; st.layer(id, "Lock transparency", |l| l.lock = v); st.again = None; done = true; }
    if l.adjustment().is_none() && item_on(ui, Some(LOCK), tr("Lock layer"), "Ctrl+L", l.hold).on_hover_text(tr("A locked layer cannot be painted on, moved or deleted")).clicked() { st.hold(id, !l.hold); done = true; }
    rule(ui);
    if ui.add_enabled_ui(st.can_drop_layer(id), |ui| item(ui, Some(TRASH), tr("Delete layer"), "")).inner.clicked() { st.drop_layer(id); done = true; }
    if done { ui.close(); }
}
const PEN_: Icon = SCRIBBLE;

/// The layer in small. Made anew a moment after it changed, when nothing else is going on.
fn thumb(ctx: &egui::Context, st: &mut Studio, l: &Rc<Layer>) -> Option<TextureHandle> {
    let of = Rc::as_ptr(&l.cels) as usize;
    let have = st.thumbs.get(&l.id).map(|t| (t.of, t.at, t.tex.clone()));
    if let Some((o, at, tex)) = &have {
        if *o == of { return Some(tex.clone()); }
        if at.elapsed().as_millis() < 350 || st.engine.stroking() || st.hand.busy() || st.engine.pool.busy() { ctx.request_repaint_after(std::time::Duration::from_millis(180)); return Some(tex.clone()); }
    } else if st.engine.pool.busy() && l.cels.iter().any(|c| matches!(c, Cel::Full(_))) { ctx.request_repaint_after(std::time::Duration::from_millis(60)); return None; }
    let (w, h) = (st.engine.state.w, st.engine.state.h);
    let k = 64.0 / w.max(h) as f32;
    let (tw, th) = (((w as f32 * k) as usize).max(1), ((h as f32 * k) as usize).max(1));
    let cols = st.engine.state.cols();
    let mut out = vec![Color32::TRANSPARENT; tw * th];
    // Tile by tile, four looks per dot.
    let mut last: Option<(usize, Vec<u8>)> = None;
    let mut sum = vec![[0u32; 4]; tw * th];
    for (dy, dx) in [(0.25, 0.25), (0.25, 0.75), (0.75, 0.25), (0.75, 0.75)] {
        for row in 0..h.div_ceil(TILE) { for col in 0..cols {
            let i = (row * cols + col) as usize;
            if l.cels[i].is_empty() { continue; }
            let (x0, y0) = ((((col * TILE) as f32 * k - dx).ceil().max(0.0)) as usize, (((row * TILE) as f32 * k - dy).ceil().max(0.0)) as usize);
            for y in y0..th { let py = ((y as f32 + dy) / k) as u32; if py >= (row + 1) * TILE || py >= h { break; } for x in x0..tw { let px = ((x as f32 + dx) / k) as u32; if px >= (col + 1) * TILE || px >= w { break; }
                if py < row * TILE || px < col * TILE { continue; }
                let c = match &l.cels[i] { Cel::Solid(c) => *c, _ => { if last.as_ref().is_none_or(|l| l.0 != i) { last = Some((i, st.engine.pool.pixels(&l.cels[i]))); } let d = &last.as_ref().unwrap().1; let o = (((py % TILE) * TILE + px % TILE) * 4) as usize; [d[o], d[o + 1], d[o + 2], d[o + 3]] } };
                let s = &mut sum[y * tw + x]; let a = c[3] as u32; for i in 0..3 { s[i] += c[i] as u32 * a; } s[3] += a;
            } }
        } }
    }
    for (o, s) in out.iter_mut().zip(&sum) {
        if l.mask_of.is_some() {
            let lit = (s[0] as f32 * 0.3 + s[1] as f32 * 0.59 + s[2] as f32 * 0.11) / 255.0;
            let gray = (255.0 - (s[3] as f32 - lit) / 4.0).clamp(0.0,255.0) as u8;
            *o = Color32::from_gray(gray);
        } else if s[3] > 0 { *o = Color32::from_rgba_unmultiplied((s[0] / s[3]) as u8, (s[1] / s[3]) as u8, (s[2] / s[3]) as u8, (s[3] / 4) as u8); }
    }
    let img = egui::ColorImage::new([tw, th], out);
    let o = egui::TextureOptions::LINEAR;
    let tex = match have { Some((_, _, mut t)) if t.resolution() == [tw, th] => { t.set(img, o); t } _ => ctx.load_texture("layer", img, o) };
    st.thumbs.insert(l.id, Thumb { tex: tex.clone(), of, at: std::time::Instant::now() });
    let _ = Tool::Brush;
    Some(tex)
}

#[cfg(test)]
mod split_tests {
    use super::*;
    #[test]
    fn sidebar_split_bounds_and_restore() {
        for height in [320.0, 398.0, 492.0, 800.0, 1300.0] {
            let usable = height - DIVIDER;
            for f in [-10.0, 0.15, 0.51, 0.85, 10.0, f32::NAN] {
                let a = split_height(height,f);
                assert!(a >= 130.0_f32.min(usable*0.45));
                assert!(usable-a >= 164.0_f32.min(usable*0.48)-0.001);
            }
            assert!(split_height(height,0.2) <= split_height(height,0.8));
            assert_eq!(split_height(height,f32::NAN),split_height(height,DEFAULT_SPLIT));
        }
        assert_eq!(split_height(800.0,0.51), (800.0-DIVIDER)*0.51);
    }
}
