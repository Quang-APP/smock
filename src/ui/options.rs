//! The tools on the left, and above the picture what the chosen one can do.
use super::{icons::*, theme::*, widgets::*, *};
use crate::{engine::{Pattern, brush::{Brush, Tip}, doc::Place}, stock, studio::{FillKind, SelKind, ShapeKind, Studio, Tool, Want, layers::tr_name}, vector::Geo};
use egui::{Color32, Sense, Stroke};

pub const TOOLS: [(Tool, Icon, &str, &str); 12] = [(Tool::Brush, BRUSH, "Brush", "B"), (Tool::Eraser, ERASER, "Eraser", "E"), (Tool::Blend, BLEND, "Smudge", "S"), (Tool::Fill, BUCKET, "Fill", "G"), (Tool::Gradient, GRADIENT, "Gradient", "D"), (Tool::Pick, PICK, "Pick color", "I"), (Tool::Select, SELECT, "Select", "M"), (Tool::Cut, SCISSORS, "Cut parts", "J"), (Tool::Move, MOVE, "Move", "V"), (Tool::Shape, SHAPES, "Shapes", "U"), (Tool::Sticker, STICKER, "Stickers", "K"), (Tool::Guide, PERSPECTIVE, "Perspective", "P")];

pub fn rail(ctx: &egui::Context, st: &mut Studio, area: Rect, k: f32) {
    let t = theme();
    // Keep the rail clear of the options bar even at the minimum window
    // height or when large controls cause options to wrap onto two rows.
    let opts = ctx.memory(|m| m.area_rect(Id::unique("options")));
    let top = opts.map_or(area.top()+60.0, |r| r.bottom()+8.0).max(area.top()+60.0);
    let bottom = area.bottom()-10.0;
    let n = TOOLS.len() as f32;
    let tile = ((bottom-top-10.0-18.0-2.0*(n-1.0))/n).clamp(22.0,38.0);
    let h = n*tile+2.0*(n-1.0)+18.0+10.0;
    let y = area.center().y.max(top+h*0.5).min(bottom-h*0.5);
    egui::Area::new(Id::unique("rail")).order(Order::Middle).pivot(Align2::LEFT_CENTER).fixed_pos(pos2(area.left() + 12.0 - 70.0 * (1.0 - k), y)).constrain(false).show(ctx, |ui| {
        ui.set_opacity(k);
        card().inner_margin(5).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.set_width(tile);
            // The tile slides from the old tool to the new one and takes its colour on the way.
            let top = ui.cursor().top();
            let gap = |i: usize| [5usize, 9].iter().filter(|g| i >= **g).count() as f32 * 9.0;
            let i = TOOLS.iter().position(|x| x.0 == st.tool).unwrap_or(0);
            let y = ctx.animate_value_with_time(Id::unique("rail-y"), top + i as f32 * (tile+2.0) + gap(i), if motion::calm() { 0.0 } else { 0.14 });
            ui.painter().rect_filled(Rect::from_min_size(pos2(ui.cursor().left(), y), vec2(tile, tile)), 10.0, t.tile(TOOLS[i].1.family()));
            for (i, (tool_, icon, name, key)) in TOOLS.into_iter().enumerate() {
                if i == 5 || i == 9 { let (r, _) = ui.allocate_exact_size(vec2(tile, 7.0), Sense::hover()); ui.painter().hline(r.shrink2(vec2(9.0, 0.0)).x_range(), r.center().y, Stroke::new(1.0, t.line)); }
                let (r, resp) = ui.allocate_exact_size(vec2(tile, tile), Sense::click());
                let on = st.tool == tool_;
                let h = motion::ease(ctx, resp.id.with("h"), resp.hovered() && !on, 0.12);
                ui.painter().rect_filled(r, 10.0, t.hover.gamma_multiply(h));
                icon.live(ui.painter(), &resp, r.center(), (tile*0.55).clamp(16.0,21.0), false, t.text);
                if shortcut(resp,tr(name),key).clicked() { if tool_ == Tool::Gradient { st.gradient_tool(); } else { st.go(tool_); } }
            }
        });
    });
}

/// Which options there are, so the bar can change its content softly.
fn key(st: &Studio) -> (Tool, u8) { (st.tool, match st.tool { Tool::Sticker | Tool::Move => st.box_now().is_some() as u8 | (st.sticker_now().is_some() as u8) << 1 | (st.engine.lifted() as u8) << 2 | (st.tracing as u8) << 3, Tool::Guide => st.block.is_some() as u8, Tool::Cut => st.parts() as u8, Tool::Shape => (st.set.shape == ShapeKind::Edit) as u8 | (st.shape_now().is_some() as u8) << 1, _ => 0 }) }

pub fn show(ctx: &egui::Context, st: &mut Studio, area: Rect, k: f32, shelf: &mut Shelf) {
    let id = Id::unique("options");
    let key = key(st);
    let u = motion::enter(ctx, id.with(key), 0.0, 0.2);
    // The left end stays put whatever is shown, so nothing slips away from under the pointer.
    let wide = ctx.memory(|m| m.area_rect(id)).map_or(510.0, |r| r.width());
    let left = (area.center().x - 255.0).min(area.right() - 12.0 - wide).max(area.left() + 12.0);
    let max = (area.right()-left-12.0-10.0).max(100.0);
    egui::Area::new(id).order(Order::Middle).fixed_pos(pos2(left.round(), area.top() + 12.0 - 60.0 * (1.0 - k))).constrain(false).show(ctx, |ui| {
        ui.set_opacity(k);
        card().inner_margin(5).show(ui, |ui| {
            ui.set_height(32.0);
            ui.set_max_width(max);
            ui.horizontal_wrapped(|ui| {
                ui.set_opacity(0.25 + 0.75 * u);
                ui.spacing_mut().item_spacing.x = 5.0;
                match st.tool {
                    Tool::Brush | Tool::Eraser | Tool::Blend => brush(ui, st, shelf),
                    Tool::Fill => fill(ui, st, shelf),
                    Tool::Gradient => super::gradient::options(ui,st),
                    Tool::Pick => { ui.add_space(6.0); note(ui, tr("Click to pick a color. While painting, just hold Alt")); ui.add_space(6.0); }
                    Tool::Select => select(ui, st),
                    Tool::Cut => super::cut::options(ui, st),
                    Tool::Move if st.tracing => tracing(ui, st),
                    Tool::Move => moving(ui, st),
                    Tool::Guide => perspective(ui, st),
                    Tool::Shape => shape(ui, st),
                    Tool::Sticker => sticker(ui, st, shelf),
                }
            });
        });
    });
}

fn px(v: f32) -> String { if v < 10.0 && v.fract() > 0.05 { format!("{v:.1}") } else { format!("{v:.0}") } }

fn brush(ui: &mut Ui, st: &mut Studio, shelf: &mut Shelf) {
    let t = theme();
    if st.tool == Tool::Brush {
        // The brush shows itself as a stroke.
        let (r, resp) = ui.allocate_exact_size(vec2(122.0, 32.0), Sense::click());
        let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        ui.painter().rect_filled(r, 9.0, t.raised.lerp_to_gamma(t.hover, h));
        let img = sample(ui.ctx(), shelf, st, st.set.kind, t.dark);
        ui.painter().image(img.id(), Rect::from_min_size(r.min + vec2(4.0, 2.0), vec2(56.0, 28.0)), full_uv(), Color32::WHITE);
        ui.painter().text(pos2(r.left() + 64.0, r.center().y), Align2::LEFT_CENTER, tr(stock::BRUSHES[st.set.kind].name), bold(12.5), t.text);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Brushes")));
        popup(&resp, 268.0, |ui| {
            egui::Grid::new("brushes").spacing(vec2(6.0, 6.0)).show(ui, |ui| for i in 0..stock::BRUSHES.len() {
                let (r, b) = ui.allocate_exact_size(vec2(131.0, 58.0), Sense::click());
                let on = st.set.kind == i;
                let k = motion::ease(ui.ctx(), b.id.with("on"), on, 0.14);
                let h = motion::ease(ui.ctx(), b.id.with("h"), b.hovered(), 0.12);
                ui.painter().rect_filled(r, 9.0, t.raised.lerp_to_gamma(t.hover, h));
                ui.painter().rect_stroke(r, 9.0, Stroke::new(1.5 * k, t.on), egui::StrokeKind::Inside);
                let img = sample(ui.ctx(), shelf, st, i, t.dark);
                ui.painter().image(img.id(), Rect::from_min_size(r.min + vec2(18.0, 0.0), vec2(96.0, 38.0)), full_uv(), Color32::WHITE);
                ui.painter().text(pos2(r.left() + 9.0, r.bottom() - 11.0), Align2::LEFT_CENTER, tr(stock::BRUSHES[i].name), font(11.5), t.text);
                ui.painter().text(pos2(r.right() - 9.0, r.bottom() - 11.0), Align2::RIGHT_CENTER, i + 1, font(11.0), t.dim);
                if shortcut(b,tr(stock::BRUSHES[i].name),if i<8{["1","2","3","4","5","6","7","8"][i]}else{""}).clicked() { st.set.kind = i; ui.close(); }
                if i % 2 == 1 { ui.end_row(); }
            });
        });
    }
    let tip = st.brush().tip;
    let mut b = *st.brush();
    let top = if tip == Tip::Pixel { 64.0 } else { 600.0 };
    let mut c = slide(ui, &mut b.size, Slide { name: tr("Size"), min: 1.0, max: top, curve: true, show: &px }, 128.0).on_hover_text(tr("Press [ or ] to change it, or hold F and drag")).changed();
    if tip == Tip::Pixel { b.size = b.size.round(); }
    if st.tool == Tool::Blend { c |= slide(ui, &mut st.set.smear_by, Slide { name: tr("Strength"), min: 0.1, max: 0.95, curve: false, show: &percent }, 128.0).changed(); }
    else { c |= slide(ui, &mut b.opacity, Slide { name: tr("Opacity"), min: 0.02, max: 1.0, curve: false, show: &percent }, 128.0).changed(); }
    if c { *st.brush_mut() = b; }
    if tip != Tip::Pixel {
        let more = tool(ui, TUNE, false, 32.0, tr("Brush settings"));
        popup(&more, 232.0, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            let mut b: Brush = *st.brush();
            title(ui, tr("Pen pressure"));
            let mut w = 1.0 - b.thin;
            let mut c = slide(ui, &mut w, Slide { name: tr("Size"), min: 0.0, max: 1.0, curve: false, show: &percent }, 232.0).changed();
            let mut f = 1.0 - b.faint;
            c |= slide(ui, &mut f, Slide { name: tr("Opacity"), min: 0.0, max: 1.0, curve: false, show: &percent }, 232.0).changed();
            (b.thin, b.faint) = (1.0 - w, 1.0 - f);
            ui.add_space(4.0);
            title(ui, tr("Stroke"));
            c |= slide(ui, &mut b.hard, Slide { name: tr("Hardness"), min: 0.0, max: 1.0, curve: false, show: &percent }, 232.0).changed();
            c |= slide(ui, &mut b.flow, Slide { name: tr("Flow"), min: 0.02, max: 1.0, curve: false, show: &percent }, 232.0).changed();
            c |= slide(ui, &mut b.steady, Slide { name: tr("Smoothing"), min: 0.0, max: 1.0, curve: false, show: &percent }, 232.0).on_hover_text(tr("Smooths shaky lines. Higher values trail behind the pen")).changed();
            c |= toggle(ui, &mut b.build, tr("Build up when overlapping")).changed();
            if c { *st.brush_mut() = b; }
            ui.add_space(2.0);
            if button_w(ui, Some(RESET), tr("Reset brush"), false, Some(232.0)).clicked() {
                let d = crate::studio::settings::Settings::default();
                match st.tool { Tool::Eraser => st.set.eraser = d.eraser, Tool::Blend => st.set.smear = d.smear, _ => { let i = st.set.kind; st.set.brushes[i] = d.brushes[i]; } }
            }
        });
    }
    if st.tool == Tool::Brush { pattern(ui, st, shelf); }
    mirror(ui, st);
    if st.scene().is_some() { rails(ui, st); }
}
fn full_uv() -> Rect { Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)) }

/// A stroke of the brush, drawn once by the engine itself.
fn sample(ctx: &egui::Context, shelf: &mut Shelf, st: &Studio, i: usize, dark: bool) -> egui::TextureHandle {
    shelf.get(ctx, (if dark { 1 } else { 2 }, i as u64), || (192, 76, stroke_picture(st, i, if dark { 236 } else { 30 })))
}
// Borrow the live Studio rather than retaining a GPU in thread-local storage.
// Windows can destroy TLS under the DLL loader lock, where DXGI object release is unsafe.
fn stroke_picture(st: &Studio, i: usize, grey: u8) -> Vec<u8> {
    use crate::engine::{Engine, Ink, Mode, brush::Touch};
    let mut e = Engine::with(st.gpu.clone(), st.engine.pipes.clone(), 192, 76);
    e.state.add("");
    let mut b = stock::BRUSHES[i].brush;
    b.size = match b.tip { Tip::Pixel => 7.0, Tip::Spray => 40.0, Tip::Round if b.hard < 0.1 => 38.0, Tip::Round if b.thin < 0.5 => 17.0, Tip::Flat => 22.0, _ => 24.0 };
    if b.hard < 0.1 && b.tip == Tip::Round { b.flow = 0.3; }
    b.steady = 0.0;
    let v = grey as f32 / 255.0;
    e.stroke_begin(b, Ink { color: [v; 3], pattern: None }, Mode::Paint, None);
    let t: Vec<Touch> = (0..=60).map(|i| { let u = i as f32 / 60.0; let y = 38.0 - (u * std::f32::consts::TAU).sin() * 17.0; Touch { at: glam::vec2(22.0 + u * 148.0, if b.tip == Tip::Pixel { (y / 7.0).round() * 7.0 } else { y }), p: (u * std::f32::consts::PI).sin().powf(0.7).max(0.06), t: i as f64 * 0.008 } }).collect();
    e.stroke_flat(&t);
    e.stroke_end();
    let l = e.state.layer().unwrap().clone();
    e.layer_pixels(&l)
}

/// What the paint is: a plain colour, or a repeating picture.
fn pattern(ui: &mut Ui, st: &mut Studio, shelf: &mut Shelf) {
    if st.editing_mask() { return; }
    let b = tool(ui, PATTERN, st.pattern.is_some(), 32.0, tr("Pattern"));
    popup(&b, 260.0, |ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let t = theme();
        egui::ScrollArea::vertical().max_height(276.0).show(ui, |ui| ui.horizontal_wrapped(|ui| {
            let (r, plain) = ui.allocate_exact_size(vec2(60.0, 60.0), Sense::click());
            ui.painter().rect_filled(r, 9.0, color32(st.set.color));
            if st.pattern.is_none() { ui.painter().rect_stroke(r, 9.0, Stroke::new(2.0, t.text), egui::StrokeKind::Inside); }
            if plain.on_hover_text(tr("Plain color")).clicked() { st.pattern = None; ui.close(); }
            for i in 0..st.patterns.len() {
                let (name, pic) = st.patterns[i].clone();
                let img = shelf.get(ui.ctx(), (3, pic.id), || crate::io::thumb(pic.w, pic.h, &pic.px, 128));
                let (r, p) = ui.allocate_exact_size(vec2(60.0, 60.0), Sense::click());
                let on = st.pattern.as_ref().is_some_and(|x| x.picture.id == pic.id);
                egui::Image::new(&img).corner_radius(9).paint_at(ui, r);
                if on || p.hovered() { ui.painter().rect_stroke(r, 9.0, Stroke::new(if on { 2.0 } else { 1.0 }, t.text), egui::StrokeKind::Inside); }
                // The ones that come with the app take the colour chosen; one's own keep theirs.
                if p.on_hover_text(tr_name(&name)).clicked() { let own = i >= stock::PATTERNS.len(); st.pattern = Some(Pattern { picture: pic, scale: (st.size().min_element() / 1024.0).max(0.125), angle: 0.0, tinted: !own }); }
            }
        }));
        if let Some(p) = &mut st.pattern {
            slide(ui, &mut p.scale, Slide { name: tr("Size"), min: 0.05, max: 4.0, curve: true, show: &percent }, 260.0);
            slide(ui, &mut p.angle, Slide { name: tr("Texture angle"), min: 0.0, max: std::f32::consts::PI, curve: false, show: &|v| format!("{:.0}°", v.to_degrees()) }, 260.0);
            toggle(ui, &mut p.tinted, tr("Use current color"));
        }
        if button_w(ui, Some(PLUS), tr("Add your own…"), false, Some(260.0)).clicked() { st.choose(Want::Pattern, None); ui.close(); }
    });
}
/// Strokes that follow the vanishing points: the same switch wherever one paints.
fn rails(ui: &mut Ui, st: &mut Studio) { let on = st.guide.snap && st.guide.show; if tool(ui, MAGNET, on, 32.0, &format!("{}\n{}", tr("Strokes follow the perspective"), tr("Hold Ctrl to draw freely"))).clicked() { st.guide.snap = !on; if !on { st.guide.show = true; } } }

fn tracing(ui: &mut Ui, st: &mut Studio) {
    let Some(l) = st.trace().map(|t| t.lay) else { return };
    let mut o = l.opacity;
    if slide(ui, &mut o, Slide { name: tr("Opacity"), min: 0.05, max: 1.0, curve: false, show: &percent }, 132.0).changed() { let a = st.again == Some("Faint picture opacity"); st.set_trace("Faint picture opacity", a, |l| l.opacity = o); st.again = Some("Faint picture opacity"); }
    let mut over = l.over;
    if pick(ui, &mut over, &[(false, tr("Under")), (true, tr("Over"))], 124.0) { st.again = None; st.set_trace("Faint picture", false, |l| l.over = over); }
    if tool(ui, GRAY, l.gray, 32.0, tr("Black and white")).clicked() { st.again = None; st.set_trace("Faint picture", false, |l| l.gray = !l.gray); }
    if tool(ui, MIRROR_V, false, 32.0, tr("Flip horizontal")).clicked() { st.again = None; st.set_trace("Faint picture", false, |l| l.half[0] = -l.half[0]); }
    if tool(ui, TRASH, false, 32.0, &format!("{}\nDel", tr("Delete"))).clicked() { st.drop_trace(); return; }
    if shortcut(button(ui,Some(CHECK),tr("Done"),true),tr("Done"),"Enter").clicked() { st.go(Tool::Brush); }
}

const SOLIDS: [(crate::studio::scene::Solid, Icon, &str); 5] = { use crate::studio::scene::Solid as S; [(S::Cube, CUBE, "Box"), (S::Cylinder, CYLINDER, "Cylinder"), (S::Cone, CONE, "Cone"), (S::Ball, BALL, "Ball"), (S::Wedge, WEDGE, "Ramp")] };
fn gap(ui: &mut Ui) { let (r, _) = ui.allocate_exact_size(vec2(7.0, 32.0), Sense::hover()); ui.painter().vline(r.center().x, r.shrink(7.0).y_range(), Stroke::new(1.0, theme().line)); }
fn perspective(ui: &mut Ui, st: &mut Studio) {
    let Some(s) = st.scene().cloned() else { if button(ui, Some(PERSPECTIVE), tr("Add perspective"), true).clicked() { st.begin_scene(); } return };
    if let Some(b) = st.block_now() {
        for (k, i, n) in SOLIDS { if tool(ui, i, b.solid == k, 32.0, crate::i18n::find(n)).clicked() { st.edit_block("Change solid", false, |b| b.solid = k); } }
        gap(ui);
        let more = tool(ui, TURN3D, false, 32.0, tr("Turn and tilt"));
        popup(&more, 224.0, |ui| {
            let deg = |v: f32| format!("{:.0}°", v.to_degrees());
            let (mut n, pi) = (b, std::f32::consts::PI);
            n.turn = (n.turn + pi).rem_euclid(pi * 2.0) - pi;
            let mut c = false;
            c |= slide(ui, &mut n.turn, Slide { name: tr("Turn"), min: -pi, max: pi, curve: false, show: &deg }, 224.0).changed();
            c |= slide(ui, &mut n.tip, Slide { name: tr("Tilt"), min: -pi, max: pi, curve: false, show: &deg }, 224.0).changed();
            c |= slide(ui, &mut n.roll, Slide { name: tr("Lean"), min: -pi, max: pi, curve: false, show: &deg }, 224.0).changed();
            c |= slide(ui, &mut n.at[1], Slide { name: tr("Lift"), min: 0.0, max: 4.0, curve: true, show: &percent }, 224.0).changed();
            if c { let a = st.again == Some("Turn solid"); st.edit_block("Turn solid", a, |b| *b = n); st.again = Some("Turn solid"); }
            if button_w(ui, Some(RESET), tr("Stand upright"), false, Some(224.0)).clicked() { st.again = None; st.edit_block("Turn solid", false, |b| (b.turn, b.tip, b.roll, b.at[1]) = (0.0, 0.0, 0.0, 0.0)); }
        });
        if tool(ui, COPY, false, 32.0, tr("Duplicate")).clicked() { st.copy_block(); }
        if tool(ui, TRASH, false, 32.0, &format!("{}\nDel", tr("Delete"))).clicked() { st.drop_block(); }
        if tool(ui, CHECK, false, 32.0, &format!("{}\nEsc", tr("Done"))).clicked() { st.block = None; }
        return;
    }
    let mut n = s.points;
    if pick(ui, &mut n, &[(1, tr("1 point")), (2, tr("2 points")), (3, tr("3 points"))], 216.0) { let size = st.size(); st.again = None; st.edit_scene("Perspective", false, |s| s.set_points(n, size)); st.fit_scene(false); }
    rails(ui, st);
    gap(ui);
    for (k, i, name) in SOLIDS { if tool(ui, i, false, 32.0, &format!("{}\n{}", crate::i18n::find(name), tr("Adds it to draw over"))).clicked() { st.guide.show = true; st.add_block(k); } }
    gap(ui);
    if tool(ui, if st.guide.show { EYE } else { EYE_OFF }, false, 32.0, tr("Show or hide")).clicked() { st.guide.show = !st.guide.show; }
    let more = tool(ui, DOTS, false, 32.0, tr("More"));
    popup(&more, 250.0, |ui| {
        let mut o = s.strength;
        if slide(ui, &mut o, Slide { name: tr("Strength"), min: 0.1, max: 1.0, curve: false, show: &percent }, 250.0).changed() { let a = st.again == Some("Perspective strength"); st.edit_scene("Perspective strength", a, |s| s.strength = o); st.again = Some("Perspective strength"); }
        let (mut a, mut b) = (s.through, s.over);
        if toggle(ui, &mut a, tr("See through the solids")).changed() { st.again = None; st.edit_scene("Perspective", false, |s| s.through = a); }
        if toggle(ui, &mut b, tr("In front of the paint")).changed() { st.again = None; st.edit_scene("Perspective", false, |s| s.over = b); }
        rule(ui);
        if item(ui, Some(FIT), tr("Show the vanishing points"), "").clicked() { st.fit_scene(true); ui.close(); }
        if !s.blocks.is_empty() && item(ui, Some(LAYER_PLUS), tr("Solids to a layer"), "").clicked() { st.scene_to_layer(false); ui.close(); }
        if item(ui, Some(LAYER_PLUS), tr("Lines to a layer"), "").clicked() { st.scene_to_layer(true); ui.close(); }
        rule(ui);
        if item(ui, Some(TRASH), tr("Remove perspective"), "").clicked() { st.drop_scene(); ui.close(); }
    });
}

fn mirror(ui: &mut Ui, st: &mut Studio) {
    let m = st.engine.mirror;
    let model = st.has_model();
    let b = shortcut_hint(tool(ui,MIRROR_V,m.active(),32.0,""),tr("Symmetry"),"H",tr("Toggle left/right symmetry"));
    popup(&b, 236.0, |ui| {
        toggle(ui, &mut st.engine.mirror.x, if model { tr("Left and right, on the model") } else { tr("Left and right") });
        if !model || st.pane() != crate::studio::Pane::Model { toggle(ui, &mut st.engine.mirror.y, if model { tr("Up and down, on the texture") } else { tr("Up and down") }); }
        if !model { let mut n = st.engine.mirror.turns.max(1) as f32; if slide(ui, &mut n, Slide { name: tr("Around the pivot"), min: 1.0, max: 16.0, curve: false, show: &|v| if v < 1.5 { tr("off").into() } else { format!("{v:.0}") } }, 236.0).changed() { st.engine.mirror.turns = n.round() as u32; } }
        if !model || st.pane()!=crate::studio::Pane::Model {
            rule(ui);
            note(ui,tr("Drag the blue handles to move the symmetry guides."));
            let changed=st.engine.mirror.origin.is_some();
            if ui.add_enabled_ui(changed, |ui|button_w(ui,Some(RESET),tr("Reset symmetry center"),false,Some(236.0))).inner.clicked(){ st.engine.mirror.origin=None; ui.close(); }
        }
    });
}

fn fill(ui: &mut Ui, st: &mut Studio, shelf: &mut Shelf) {
    let mut k = st.set.fill;
    if st.has_model() { if pick(ui, &mut k, &[(FillKind::Area, tr("Same color")), (FillKind::Face, tr("Face")), (FillKind::Piece, tr("Part")), (FillKind::All, tr("All"))], 300.0) { st.set.fill = k; } }
    else { let mut all = k == FillKind::All; if pick(ui, &mut all, &[(false, tr("Same color")), (true, tr("All"))], 180.0) { st.set.fill = if all { FillKind::All } else { FillKind::Area }; } }
    if st.set.fill == FillKind::Area || !st.has_model() && st.set.fill != FillKind::All { slide(ui, &mut st.set.tolerance, Slide { name: tr("Tolerance"), min: 0.0, max: 0.8, curve: false, show: &|v| percent(v / 0.8) }, 140.0).on_hover_text(tr("How different a color can be and still get filled")); gaps(ui, st); }
    pattern(ui, st, shelf);
}
fn gaps(ui: &mut Ui, st: &mut Studio) {
    if !st.seals() { return; }
    slide(ui, &mut st.set.gap, Slide { name: tr("Close gaps"), min: 0.0, max: 60.0, curve: true, show: &|v| if v < 0.5 { tr("Off").to_string() } else { format!("{v:.0} px") } }, 140.0).on_hover_text(tr("Openings in a line up to this size count as closed, so the color does not run out"));
}
fn select(ui: &mut Ui, st: &mut Studio) {
    for (k, i, n) in [(SelKind::Rect, SELECT, "Rectangle"), (SelKind::Lasso, LASSO, "Lasso"), (SelKind::Wand, WAND, "Magic wand")] { if tool(ui, i, st.set.sel == k, 32.0, &format!("{}\n{}", tr(n), tr("Shift adds, Alt subtracts"))).clicked() { st.set.sel = k; } }
    if st.set.sel == SelKind::Wand {
        if st.has_model() { let mut k = if st.set.fill == FillKind::All { FillKind::Piece } else { st.set.fill }; if pick(ui, &mut k, &[(FillKind::Area, tr("Same color")), (FillKind::Face, tr("Face")), (FillKind::Piece, tr("Part"))], 230.0) { st.set.fill = k; } }
        if st.set.fill == FillKind::Area || !st.has_model() { slide(ui, &mut st.set.tolerance, Slide { name: tr("Tolerance"), min: 0.0, max: 0.8, curve: false, show: &|v| percent(v / 0.8) }, 140.0); gaps(ui, st); }
    }
    let on = st.engine.state.sel.is_some();
    ui.add_enabled_ui(on, |ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        if shortcut(button(ui, Some(SCISSORS), tr("Cut to new layer"), false), tr("Cut to new layer, in place"), "Ctrl+Shift+J").clicked() { st.cut_selected(); }
        if button(ui, Some(BUCKET), tr("Fill"), false).clicked() { st.fill_picked(); }
        if tool(ui, TRASH, false, 32.0, &format!("{}\nDel", tr("Clear selection contents"))).clicked() { st.delete_part(); }
        if tool(ui, INVERT, false, 32.0, &format!("{}\nCtrl+I", tr("Invert selection"))).clicked() { st.select_not(); }
        if tool(ui, X, false, 32.0, &format!("{}\nCtrl+D", tr("Deselect"))).clicked() { st.select(None); }
    });
}

fn moving(ui: &mut Ui, st: &mut Studio) {
    if st.box_now().is_none() && st.sticker_now().is_none() { ui.add_space(6.0); note(ui, tr("Click something on this layer to move it")); ui.add_space(6.0); return; }
    turns(ui, st);
    if st.engine.lifted() {
        if shortcut(button(ui, Some(CHECK), tr("Apply"), true),tr("Apply"),"Enter").clicked() { st.go(Tool::Brush); }
        if tool(ui, X, false, 32.0, &format!("{}\nEsc", tr("Cancel move"))).clicked() { st.undo(); }
    }
}
fn turns(ui: &mut Ui, st: &mut Studio) {
    if tool(ui, MIRROR_V, false, 32.0, tr("Flip horizontal")).clicked() { st.flip(true); }
    if tool(ui, MIRROR, false, 32.0, tr("Flip vertical")).clicked() { st.flip(false); }
    if tool(ui, ROTATE, false, 32.0, tr("Rotate 90°")).clicked() { st.turn(std::f32::consts::FRAC_PI_2); }
}

fn shape(ui: &mut Ui, st: &mut Studio) {
    for (k, i, n) in [(ShapeKind::Edit, POINTER, "Select and edit"), (ShapeKind::Rect, RECTANGLE, "Rectangle"), (ShapeKind::Ellipse, CIRCLE, "Ellipse"), (ShapeKind::Poly, POLYGON, "Polygon"), (ShapeKind::Star, STAR, "Star"), (ShapeKind::Line, LINE, "Line"), (ShapeKind::Curve, PEN, "Curve\nClick for corners, drag for curves. Enter to finish"), (ShapeKind::Free, SCRIBBLE, "Freehand\nFreehand, smoothed into a curve")] {
        let tip: String = match n.split_once('\n') { Some((a, b)) => format!("{}\n{}", crate::i18n::find(a), crate::i18n::find(b)), None => crate::i18n::find(n).into() };
        if tool(ui, i, st.set.shape == k, 32.0, &tip).clicked() { st.end_curve(); st.set.shape = k; st.nodes = false; if k != ShapeKind::Edit { st.shape = None; } }
    }
    let (r, _) = ui.allocate_exact_size(vec2(7.0, 32.0), Sense::hover());
    ui.painter().vline(r.center().x, r.shrink(7.0).y_range(), Stroke::new(1.0, theme().line));
    let now = st.shape_now().cloned();
    if now.is_none() && st.set.shape == ShapeKind::Edit { if st.shapes_now().is_some_and(|v| !v.is_empty()) { let more = tool(ui, DOTS, false, 32.0, tr("More")); popup(&more, 230.0, |ui| if item(ui, Some(STICKER), tr("Use layer as a sticker"), "").clicked() { st.shapes_to_sticker(); ui.close(); }); } note(ui, tr("Click a shape to select it. Double-click to edit its points")); ui.add_space(6.0); return; }
    // Fill, line, and how wide the line is: of the chosen shape, or of the next one.
    let (mut fill, mut line, mut width) = now.as_ref().map_or((st.set.shape_fill.then_some(st.set.color), st.set.shape_line.then_some(st.set.other), st.set.shape_width), |s| (s.fill, s.line, s.width));
    let open = now.as_ref().is_some_and(|s| matches!(s.geo, Geo::Path { closed: false, .. }));
    if !open && paint_button(ui, tr("Fill color"), fill, false).clicked() { fill = if fill.is_some() && line.is_some() { None } else if fill.is_some() { line = Some(fill.unwrap()); None } else { Some(st.set.color) }; }
    if paint_button(ui, tr("Outline"), line, true).clicked() { line = if line.is_some() && (fill.is_some() && !open) { None } else { Some(st.set.other) }; }
    let mut again = false;
    if line.is_some() { let r = slide(ui, &mut width, Slide { name: tr("Width"), min: 0.5, max: 120.0, curve: true, show: &px }, 110.0); again = r.changed(); }
    if let Some(s) = &now { if fill != s.fill || line != s.line || width != s.width { let i = st.shape.unwrap(); let a = again && st.again == Some("Shape style"); st.shapes("Shape style", a, |v| (v[i].fill, v[i].line, v[i].width) = (fill, line, width)); st.again = again.then_some("Shape style"); } }
    (st.set.shape_fill, st.set.shape_line, st.set.shape_width) = (fill.is_some() || open && st.set.shape_fill, if open { st.set.shape_line } else { line.is_some() }, width);
    // What belongs to this kind of shape alone.
    let kind = now.as_ref().map(|s| s.geo.clone());
    let set = |st: &mut Studio, label: &'static str, f: &dyn Fn(&mut Geo)| if let Some(i) = st.shape { let a = st.again == Some(label); st.shapes(label, a, |v| f(&mut v[i].geo)); st.again = Some(label); };
    if matches!(kind, Some(Geo::Rect { .. })) || kind.is_none() && st.set.shape == ShapeKind::Rect { let mut v = if let Some(Geo::Rect { round }) = kind { round } else { st.set.shape_round }; if slide(ui, &mut v, Slide { name: tr("Roundness"), min: 0.0, max: 400.0, curve: true, show: &px }, 104.0).changed() { st.set.shape_round = v; set(st, "Roundness", &|g| if let Geo::Rect { round } = g { *round = v; }); } }
    if matches!(kind, Some(Geo::Poly { .. })) || kind.is_none() && matches!(st.set.shape, ShapeKind::Poly | ShapeKind::Star) {
        let star = match &kind { Some(Geo::Poly { inner, .. }) => *inner < 0.999, _ => st.set.shape == ShapeKind::Star };
        let mut v = if let Some(Geo::Poly { sides, .. }) = kind { sides } else { st.set.shape_sides } as f32;
        if slide(ui, &mut v, Slide { name: if star { tr("Points") } else { tr("Sides") }, min: 3.0, max: 24.0, curve: false, show: &|v| format!("{v:.0}") }, 104.0).changed() { let n = v.round() as u32; st.set.shape_sides = n; set(st, "Sides", &|g| if let Geo::Poly { sides, .. } = g { *sides = n; }); }
        if let Some(Geo::Poly { inner, .. }) = kind && inner < 0.999 { let mut v = inner; if slide(ui, &mut v, Slide { name: tr("Depth"), min: 0.1, max: 0.99, curve: false, show: &|v| percent(1.0 - v) }, 96.0).changed() { set(st, "Depth", &|g| if let Geo::Poly { inner, .. } = g { *inner = v; }); } }
    }
    if let Some(s) = &now {
        if tool(ui, NODES, st.nodes, 32.0, &format!("{}\n{}", tr("Edit points"), tr("Double-click the line to add a point, or a point to make it round or sharp. Delete removes it"))).clicked() { st.edit_points(!st.nodes); }
        let more = tool(ui, DOTS, false, 32.0, tr("More"));
        popup(&more, 230.0, |ui| {
            let mut a = s.alpha;
            if slide(ui, &mut a, Slide { name: tr("Opacity"), min: 0.02, max: 1.0, curve: false, show: &percent }, 230.0).changed() { let i = st.shape.unwrap(); let g = st.again == Some("Shape opacity"); st.shapes("Shape opacity", g, |v| v[i].alpha = a); st.again = Some("Shape opacity"); }
            if item(ui, Some(LAYERS), tr("Bring forward"), "").clicked() { st.shape_up(true); }
            if item(ui, Some(LAYERS), tr("Send backward"), "").clicked() { st.shape_up(false); }
            if item(ui, Some(COPY), tr("Duplicate"), "").clicked() { let mut c = s.clone(); let f = glam::Vec2::splat(st.size().max_element() * 0.02); c.place(glam::Vec2::from(c.c) + f, c.half.into(), c.angle); st.add_shape(c); st.set.shape = ShapeKind::Edit; ui.close(); }
            if item(ui, Some(MIRROR_V), tr("Flip horizontal"), "").clicked() { st.flip(true); }
            if item(ui, Some(STICKER), tr("Use layer as a sticker"), "").clicked() { st.shapes_to_sticker(); ui.close(); }
            rule(ui);
            if item(ui, Some(TRASH), tr("Delete"), if st.nodes{""}else{"Del"}).clicked() { st.drop_shape(); ui.close(); }
        });
    }
}
fn paint_button(ui: &mut Ui, name: &str, c: Option<[f32; 3]>, ring: bool) -> egui::Response {
    let t = theme();
    let g = ui.painter().layout_no_wrap(name.into(), font(12.5), t.text);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 36.0, 32.0), Sense::click());
    let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    ui.painter().rect_filled(r, 9.0, t.raised.lerp_to_gamma(t.hover, h));
    let o = pos2(r.left() + 16.0, r.center().y);
    match c {
        Some(c) if ring => { ui.painter().circle_stroke(o, 6.0, Stroke::new(4.0, color32(c))); }
        Some(c) => { ui.painter().circle(o, 8.0, color32(c), Stroke::new(1.0, t.text.gamma_multiply(0.2))); }
        None => { ui.painter().circle_stroke(o, 7.0, Stroke::new(1.5, t.dim)); ui.painter().line_segment([o + vec2(-5.0, 5.0), o + vec2(5.0, -5.0)], Stroke::new(1.5, t.dim)); }
    }
    ui.painter().galley(pos2(r.left() + 29.0, r.center().y - g.size().y * 0.5), g, t.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, c.is_some(), name));
    resp
}

fn sticker(ui: &mut Ui, st: &mut Studio, shelf: &mut Shelf) {
    let t = theme();
    let b = button(ui, Some(STICKER), tr("Choose a sticker"), st.armed.is_none() && st.sticker_now().is_none());
    popup(&b, 326.0, |ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| ui.horizontal_wrapped(|ui| for i in 0..st.stickers.len() {
            let (name, pic) = st.stickers[i].clone();
            let img = shelf.get(ui.ctx(), (3, pic.id), || crate::io::thumb(pic.w, pic.h, &pic.px, 160));
            let (r, p) = ui.allocate_exact_size(vec2(60.0, 60.0), Sense::click());
            let h = motion::ease(ui.ctx(), p.id, p.hovered(), 0.14);
            // Stickers have dark lines: they need light paper in both looks.
            ui.painter().rect_filled(r, 9.0, Color32::from_gray(214).lerp_to_gamma(Color32::from_gray(244), h));
            let s = img.resolution_vec2();
            let s = s * ((42.0 + 5.0 * h) / s.max_elem());
            ui.painter().image(img.id(), Rect::from_center_size(r.center(), s), full_uv(), Color32::WHITE);
            if p.on_hover_text(tr_name(&name)).clicked() { st.arm(pic); ui.close(); }
        }));
        if button_w(ui, Some(PLUS), tr("Add your own…"), false, Some(326.0)).clicked() { st.choose(Want::Sticker, None); ui.close(); }
    });
    if let Some((pic, _)) = &st.armed {
        let img = shelf.get(ui.ctx(), (3, pic.id), || crate::io::thumb(pic.w, pic.h, &pic.px, 160));
        let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
        ui.painter().rect_filled(r, 8.0, Color32::from_gray(226));
        let s = img.resolution_vec2(); let s = s * (24.0 / s.max_elem());
        ui.painter().image(img.id(), Rect::from_center_size(r.center(), s), full_uv(), Color32::WHITE);
        // The sticker goes along with the pointer until it is put down.
        if let Some(at) = st.hand.at && ui.ctx().layer_id_at(pos2(at.x, at.y) / ui.ctx().pixels_per_point()).is_none_or(|l| l.order == Order::Background) {
            let k = ui.ctx().pixels_per_point();
            let big = if st.over_space(at) { 0.12 * st.space_area.map_or(400.0, |a| a[2].min(a[3])) / k } else { 0.28 * st.size().max_element() * st.sheet.zoom / k };
            let big = img.resolution_vec2() * (big.min(400.0) / img.resolution_vec2().max_elem());
            ui.ctx().layer_painter(egui::LayerId::new(Order::Middle, Id::unique("ghost"))).image(img.id(), Rect::from_center_size(pos2(at.x, at.y) / k, big), full_uv(), Color32::from_white_alpha(170));
        }
        note(ui, if st.has_model() { tr("Click the model or the texture to place it") } else { tr("Click where you want it") });
        if small(ui, X, false, tr("Cancel")).clicked() { st.armed = None; }
        return;
    }
    let Some(s) = st.sticker_now() else { return };
    turns(ui, st);
    let mut m = s.mirror;
    let on_model = matches!(s.place, Place::Model { .. });
    if tool(ui, SWAP, m, 32.0, if on_model { tr("Mirror on the model") } else { tr("Mirror your strokes") }).clicked() { m = !m; st.again = None; st.sticker("Both sides", false, |s| s.mirror = m); }
    if tool(ui, PIXELS, s.crisp, 32.0, tr("Sharp pixels")).clicked() { st.sticker("Sharp pixels", false, |s| s.crisp = !s.crisp); }
    if tool(ui, TRASH, false, 32.0, &format!("{}\nDel", tr("Delete"))).clicked() { st.delete_part(); }
    let _ = t;
}
