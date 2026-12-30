//! A drawing course inside the app. It keeps to itself: nothing here is made or read before it is opened.
pub mod art;
pub mod body;
pub mod game;
pub mod color;
pub mod drills;
pub mod front;
pub mod geo;
pub mod ink;
pub mod judge;
pub mod light;
pub mod place;
pub mod plan;
pub mod references;
pub mod room;
pub mod scenes;
pub mod sim;
pub mod solid;
pub mod store;
pub mod tone;
pub mod views;

use egui::{Pos2, Rect, Ui};
use room::Run;
use store::Store;

pub fn say2(en: &'static str, vi: &'static str) -> &'static str { if crate::i18n::now() == crate::i18n::Lang::Vi { vi } else { en } }

/// What the course would like the app to do.
pub enum Wish { Leave, /// Goes on in the painting side with these lines, and with what was painted.
    Paint(u32, u32, Vec<u8>, Option<Vec<u8>>), /// Saves a picture with these lines.
    Save(u32, u32, Vec<u8>) }
pub struct Class { pub store: Store, pub run: Option<Run>, pub page: front::Page, pub track: plan::Track, pub wish: Option<Wish>, /// Where one can draw, in points.
    pub paper: Option<Rect>, pub works: Option<store::Gallery>, pub gallery_task:Option<(u32,std::sync::mpsc::Receiver<store::Gallery>)>, pub gallery_at:u32 }

/// Keys with a meaning in the course, the same ones as on the painting side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act { Undo, Pan, Turn, Zoom, Fit, Bigger, Smaller, Brush, Eraser, Mirror, Grid, Fill, Blend, Pick, Next, Back }

impl Class {
    pub fn open(dir: std::path::PathBuf) -> Self { Self { store: Store::open(dir), run: None, page: front::Page::Path, track: plan::Track::Fundamentals, wish: None, paper: None, works: None, gallery_task:None,gallery_at:u32::MAX } }
    pub fn over(&self, p: Pos2) -> bool { self.run.as_ref().is_some_and(|r| r.drawable()) && self.paper.is_some_and(|r| r.contains(p)) }
    /// A button or the pen went down. `kind` 0: draws, 1: moves the page, 2: rubs out.
    pub fn press(&mut self, p: Pos2, kind: u8, k: f32, mouse: bool, t: f64) { if let Some(r) = &mut self.run { r.press(p, kind, k, mouse, t, self.store.p.width); } }
    pub fn moved(&mut self, p: Pos2, k: f32, t: f64) { if let Some(r) = &mut self.run { r.moved(p, k, t); } }
    pub fn release(&mut self) { if let Some(r) = &mut self.run { r.release(&self.store); } }
    pub fn hover(&mut self, p: Pos2) { if let Some(r) = &mut self.run { r.hover(p); } }
    pub fn wheel(&mut self, p: Pos2, d: f32) { if let Some(r) = &mut self.run { r.wheel(p, d); } }
    pub fn hold(&mut self, space: bool, shift: bool) { if let Some(r) = &mut self.run { (r.space, r.shift) = (space, shift); } }
    pub fn key(&mut self, a: Act) { if let Some(r) = &mut self.run { r.key(a, &mut self.store); } else if a == Act::Back { self.wish = Some(Wish::Leave); } }
    pub fn show(&mut self, ui: &mut Ui, area: Rect) {
        self.paper = None;
        if let Some(mut r) = self.run.take() {
            self.paper = r.show(ui, area, &mut self.store, &mut self.wish);
            match r.over.take() { None => self.run = Some(r), Some(room::Over::Home) => { self.store.save(); } Some(room::Over::Lesson(i)) => { self.store.save(); self.run = Some(Run::lesson(i, &self.store)); } }
        } else { front::show(self, ui, area); }
    }
}
