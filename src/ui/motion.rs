//! How things move: short, soft, and not at all for people who asked for less.
pub use super::sheets::{Icon, calm, set_calm, still};
use egui::{Context, Id};

fn out(u: f32) -> f32 { 1.0 - (1.0 - u).powi(3) }
fn inout(u: f32) -> f32 { if u < 0.5 { 4.0 * u * u * u } else { 1.0 - (-2.0 * u + 2.0).powi(3) / 2.0 } }

/// 0 to 1 and back, softly.
pub fn ease(ctx: &Context, id: Id, on: bool, secs: f32) -> f32 { if calm() { return on as u8 as f32; } ctx.animate_bool_with_time_and_easing(id, on, secs, |u| 1.0 - (1.0 - u).powi(3)) }
/// Since this first showed: 0 to 1, for things that come in. Starts over after they were gone.
pub fn enter(ctx: &Context, id: Id, delay: f32, secs: f32) -> f32 {
    if calm() { return 1.0; }
    let (now, frame) = (ctx.input(|i| i.time), ctx.cumulative_frame_nr());
    let (mut start, last): (f64, u64) = ctx.data(|d| d.get_temp(id)).unwrap_or((now, 0));
    if frame > last + 2 && last != 0 || last == 0 { start = now; }
    ctx.data_mut(|d| d.insert_temp(id, (start, frame)));
    let u = ((now - start) as f32 - delay) / secs;
    if u < 1.0 { ctx.request_repaint(); }
    out(u.clamp(0.0, 1.0))
}
pub fn soft(u: f32) -> f32 { inout(u.clamp(0.0, 1.0)) }
