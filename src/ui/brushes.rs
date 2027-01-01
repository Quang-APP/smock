//! The brush rack: every brush shows its own stroke, sorted by the part of a game it is for.
use super::{icons::*, theme::*, widgets::*, *};
use crate::{engine::brush::Tip, stock::{BRUSHES, Rack}, studio::Studio};
use egui::{Color32, CornerRadius, Response, Sense, Stroke};

const WIDE: f32 = 604.0;
const LEFT: f32 = 158.0;
const CARD: egui::Vec2 = egui::vec2(140.0, 82.0);
/// How many of the last brushes are kept at hand.
pub const LAST: usize = 4;

fn face(r: Rack) -> Icon { match r { Rack::Basics => BRUSH, Rack::Figures => FIGURE, Rack::Nature => LEAF, Rack::Effects => FLAME, Rack::Trims => PATTERN } }

/// The brush in hand, in the options bar. It opens the rack.
pub fn button(ui: &mut Ui, st: &mut Studio, shelf: &mut Shelf) {
    let t = theme();
    let name = tr(BRUSHES[st.set.kind].name);
    let label = ui.painter().layout_no_wrap(name.into(), bold(12.5), t.text);
    let (r, resp) = ui.allocate_exact_size(vec2(76.0 + label.size().x.max(46.0), 32.0), Sense::click());
    let h = motion::ease(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    ui.painter().rect_filled(r, 9.0, t.raised.lerp_to_gamma(t.hover, h));
    stroke(ui, st, shelf, st.set.kind, Rect::from_min_size(r.min + vec2(3.0, 3.0), vec2(61.0, 26.0)), 7.0, true);
    ui.painter().galley(pos2(r.left() + 69.0, r.center().y - label.size().y * 0.5), label, t.text);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Brushes")));
    let wide = WIDE.min(ui.ctx().content_rect().width() - 40.0);
    let id = resp.id.with("rack");
    if resp.clicked() { ui.data_mut(|d| d.insert_temp(id, BRUSHES[st.set.kind].rack as u8)); }
    popup(&resp, wide, |ui| panel(ui, st, shelf, id, wide));
}

fn panel(ui: &mut Ui, st: &mut Studio, shelf: &mut Shelf, id: Id, wide: f32) {
    let t = theme();
    let mut rack = Rack::ALL[(ui.data(|d| d.get_temp::<u8>(id)).unwrap_or(0) as usize).min(Rack::ALL.len() - 1)];
    let mut told = st.set.kind;
    let mut take = None;
    // As tall as the fullest rack, so that nothing jumps when another one is chosen.
    let cols = (((wide - LEFT - 12.0 + 6.0) / (CARD.x + 6.0)).floor() as usize).clamp(1, 3);
    let rows = Rack::ALL.iter().map(|k| BRUSHES.iter().filter(|b| b.rack == *k).count().div_ceil(cols)).max().unwrap_or(1);
    let tall = rows as f32 * (CARD.y + 6.0) - 6.0;
    let room = (ui.ctx().content_rect().height() - 190.0).max(CARD.y);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.allocate_ui_with_layout(vec2(LEFT, tall.min(room)), egui::Layout::top_down(egui::Align::LEFT), |ui| {
            ui.set_width(LEFT);
            ui.spacing_mut().item_spacing.y = 3.0;
            for k in Rack::ALL { if row(ui, k, rack == k).clicked() { rack = k; ui.data_mut(|d| d.insert_temp(id, k as u8)); } }
            let last: Vec<usize> = st.set.brush_last.iter().copied().filter(|i| *i != st.set.kind && *i < BRUSHES.len()).take(LAST).collect();
            if !last.is_empty() && ui.available_height() > 62.0 {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(tr("Used last")).font(font(11.5)).color(t.dim));
                egui::Grid::new("brush-last").spacing(vec2(5.0, 5.0)).show(ui, |ui| for (n, i) in last.into_iter().enumerate() {
                    let (r, b) = ui.allocate_exact_size(vec2((LEFT - 5.0) * 0.5, 30.0), Sense::click());
                    let h = motion::ease(ui.ctx(), b.id.with("h"), b.hovered(), 0.12);
                    ui.painter().rect_filled(r, 8.0, t.raised.lerp_to_gamma(t.hover, h));
                    stroke(ui, st, shelf, i, r.shrink2(vec2(5.0, 2.0)), 6.0, true);
                    if b.hovered() { told = i; }
                    if named(b, i).clicked() { take = Some(i); }
                    if n % 2 == 1 { ui.end_row(); }
                });
            }
        });
        ui.add_space(12.0);
        egui::ScrollArea::vertical().id_salt(("rack", rack as u8)).max_height(room).auto_shrink([false, true]).show(ui, |ui| {
            ui.set_min_height(tall.min(room));
            let u = motion::enter(ui.ctx(), id.with(rack as u8), 0.0, 0.16);
            ui.set_opacity(0.3 + 0.7 * u);
            egui::Grid::new(("brushes", rack as u8)).spacing(vec2(6.0, 6.0)).show(ui, |ui| for (n, i) in (0..BRUSHES.len()).filter(|i| BRUSHES[*i].rack == rack).enumerate() {
                let (b, own) = card_of(ui, st, shelf, i);
                if b.hovered() || b.has_focus() { told = i; }
                if b.clicked() { take = Some(i); }
                if own && let Some(c) = BRUSHES[i].dress { take = Some(i); st.set_color(c.map(|v| v as f32 / 255.0)); }
                if n % cols == cols - 1 { ui.end_row(); }
            });
        });
    });
    ui.add_space(6.0);
    let b = &BRUSHES[told];
    ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 7.0; ui.label(egui::RichText::new(tr(b.name)).font(bold(12.5)).color(t.text)); note(ui, tr(b.about)); });
    if let Some(i) = take { st.take_brush(i); ui.close(); }
}

/// One rack on the left.
fn row(ui: &mut Ui, k: Rack, on: bool) -> Response {
    let t = theme();
    let (r, b) = ui.allocate_exact_size(vec2(LEFT, 34.0), Sense::click());
    let (h, o) = (motion::ease(ui.ctx(), b.id.with("h"), b.hovered(), 0.12), motion::ease(ui.ctx(), b.id.with("on"), on, 0.14));
    let i = face(k);
    ui.painter().rect_filled(r, 9.0, t.hover.gamma_multiply(h * 0.7).lerp_to_gamma(t.raised, o));
    if o > 0.0 { let y = r.center().y; ui.painter().rect_filled(Rect::from_min_max(pos2(r.left() + 1.0, y - 8.0 * o), pos2(r.left() + 4.0, y + 8.0 * o)), 2.0, t.on); }
    i.live(ui.painter(), &b, pos2(r.left() + 21.0, r.center().y), 18.0, on, t.text);
    ui.painter().text(pos2(r.left() + 38.0, r.center().y), Align2::LEFT_CENTER, tr(k.name()), if on { bold(12.5) } else { font(12.5) }, if on { t.text } else { t.dim.lerp_to_gamma(t.text, h) });
    b.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tr(k.name())));
    b
}

fn named(b: Response, i: usize) -> Response { shortcut(b, tr(BRUSHES[i].name), ["1", "2", "3", "4", "5", "6", "7", "8"].get(i).copied().unwrap_or("")) }

/// A brush with its stroke; and whether the dot with its own colour was pressed.
fn card_of(ui: &mut Ui, st: &mut Studio, shelf: &mut Shelf, i: usize) -> (Response, bool) {
    let t = theme();
    let (r, b) = ui.allocate_exact_size(CARD, Sense::click());
    let on = st.set.kind == i;
    let k = motion::ease(ui.ctx(), b.id.with("on"), on, 0.14);
    let h = motion::ease(ui.ctx(), b.id.with("h"), b.hovered(), 0.12);
    if !ui.is_rect_visible(r) { return (b, false); }
    ui.painter().rect_filled(r, 10.0, t.raised.lerp_to_gamma(t.hover, h));
    stroke(ui, st, shelf, i, Rect::from_min_size(r.min, vec2(CARD.x, 58.0)).shrink(3.0), 8.0, false);
    ui.painter().rect_stroke(r, 10.0, Stroke::new(1.5 * k, t.on), egui::StrokeKind::Inside);
    ui.painter().text(pos2(r.left() + 9.0, r.bottom() - 12.0), Align2::LEFT_CENTER, tr(BRUSHES[i].name), if on { bold(12.0) } else { font(12.0) }, t.text);
    if i < 8 { ui.painter().text(pos2(r.right() - 9.0, r.bottom() - 12.0), Align2::RIGHT_CENTER, i + 1, font(11.0), t.dim); }
    b.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tr(BRUSHES[i].name)));
    let Some(c) = BRUSHES[i].dress else { return (b, false) };
    let at = pos2(r.right() - 14.0, r.bottom() - 12.0);
    let d = ui.interact(Rect::from_center_size(at, vec2(26.0, 23.0)), b.id.with("own"), Sense::click());
    ui.painter().circle(at, 5.5 + motion::ease(ui.ctx(), d.id, d.hovered(), 0.1) * 1.5, Color32::from_rgb(c[0], c[1], c[2]), Stroke::new(1.0, t.text.gamma_multiply(0.35)));
    d.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Take the brush with this color")));
    let own = d.on_hover_text(tr("Take the brush with this color")).clicked();
    (b, own)
}

/// The brush's stroke in `r`. What glows lies on a dark ground, whatever the theme.
fn stroke(ui: &mut Ui, st: &Studio, shelf: &mut Shelf, i: usize, r: Rect, round: f32, small: bool) {
    let t = theme();
    let glows = BRUSHES[i].rack == Rack::Effects;
    if glows { ui.painter().rect_filled(r, CornerRadius::same(round as u8), Color32::from_rgb(28, 28, 40)); }
    let key = (if t.dark { 1 } else { 2 }, i as u64);
    if !shelf.map.contains_key(&key) {
        // A few at a time, so that the rack opens at once.
        let (made, at) = (Id::unique("brush-made"), ui.ctx().cumulative_pass_nr());
        let n = ui.data(|d| d.get_temp::<(u64, u32)>(made)).filter(|m| m.0 == at).map_or(0, |m| m.1);
        if n >= 3 && !small { ui.ctx().request_repaint(); return; }
        ui.data_mut(|d| d.insert_temp(made, (at, n + 1)));
    }
    let img = shelf.get(ui.ctx(), key, || (WAVE.0, WAVE.1, wave(st, i, if t.dark { 236 } else { 30 })));
    let k = (r.width() / WAVE.0 as f32).min(r.height() / WAVE.1 as f32);
    ui.painter().image(img.id(), Rect::from_center_size(r.center(), vec2(WAVE.0 as f32, WAVE.1 as f32) * k), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

const WAVE: (u32, u32) = (280, 108);
// Borrow the live Studio rather than retaining a GPU in thread-local storage.
// Windows can destroy TLS under the DLL loader lock, where DXGI object release is unsafe.
/// A wave drawn with the brush by the engine itself.
fn wave(st: &Studio, i: usize, grey: u8) -> Vec<u8> {
    use crate::engine::{Engine, Ink, Mode, brush::Touch};
    let (w, h) = (WAVE.0 as f32, WAVE.1 as f32);
    let mut e = Engine::with(st.gpu.clone(), st.engine.pipes.clone(), WAVE.0, WAVE.1);
    e.state.add("");
    let kind = &BRUSHES[i];
    let mut b = kind.brush;
    b.size = match b.tip {
        Tip::Pixel => 8.0, Tip::Spray => 54.0, Tip::Round if b.hard < 0.1 => 52.0, Tip::Round if b.thin < 0.5 => 22.0, Tip::Flat => 30.0, Tip::Pencil => 11.0, Tip::Dry => 22.0, Tip::Water => 50.0,
        Tip::Neon => 32.0, Tip::Bolt => 20.0, Tip::Hair | Tip::Hatch => 42.0, Tip::Fur => 46.0, Tip::Grass | Tip::Vine | Tip::Pine => 50.0, Tip::Leaf | Tip::Flower | Tip::Bubble => 32.0, Tip::Cloud => 54.0, Tip::Rock | Tip::Spark => 42.0,
        Tip::Pebble => 24.0, Tip::Smoke => 70.0, Tip::Flame => 62.0, Tip::Splat => 58.0, Tip::Dot => 11.0, Tip::Stitch => 24.0, Tip::Rope => 24.0, Tip::Chain => 30.0, Tip::Sponge => 56.0, _ => 32.0,
    };
    if b.hard < 0.1 && b.tip == Tip::Round { b.flow = 0.3; }
    b.steady = 0.0;
    let color = kind.dress.unwrap_or([grey; 3]).map(|v| v as f32 / 255.0);
    e.stroke_begin(b, Ink { color, pattern: None }, Mode::Paint, None);
    let t: Vec<Touch> = (0..=90).map(|i| { let u = i as f32 / 90.0; let y = h * 0.5 - (u * std::f32::consts::TAU).sin() * 20.0; Touch { at: glam::vec2(32.0 + u * (w - 64.0), if b.tip == Tip::Pixel { (y / 8.0).round() * 8.0 } else { y }), p: (u * std::f32::consts::PI).sin().powf(0.6).max(0.06), t: i as f64 * 0.008 } }).collect();
    e.stroke_flat(&t);
    e.stroke_end();
    let l = e.state.layer().unwrap().clone();
    e.layer_pixels(&l)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The keys 1 to 8 and saved settings go by the place in the list.
    #[test]
    fn the_first_eight_brushes_keep_their_places() {
        let names: Vec<&str> = BRUSHES[..8].iter().map(|b| b.name).collect();
        assert_eq!(names, ["Ink", "Marker", "Soft", "Gouache", "Chalk", "Flat", "Spray", "Pixel"]);
        assert_eq!(BRUSHES[crate::stock::PIXEL].brush.tip, Tip::Pixel);
        for k in Rack::ALL { assert!(BRUSHES.iter().any(|b| b.rack == k)); }
        for (i, a) in BRUSHES.iter().enumerate() { assert!(!a.about.is_empty() && BRUSHES[..i].iter().all(|b| b.name != a.name), "{}", a.name); }
    }
}
