//! What the app remembers between two evenings.
use super::{FillKind, Pane, SelKind, ShapeKind};
use crate::{engine::{brush::{Brush, Tip}, gradient::GradientKind}, i18n::Lang, stock, view::Look};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Recent { pub path: PathBuf, pub name: String, /// The model in Blender it belongs to.
    #[serde(default)] pub link: Option<String> }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum PenButton { View, Pick, Erase, Colors }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    pub dark: bool,
    pub calm: bool,
    pub brushes: Vec<Brush>,
    pub kind: usize,
    pub eraser: Brush,
    pub smear: Brush,
    pub smear_by: f32,
    pub color: [f32; 3],
    pub other: [f32; 3],
    pub last: Vec<[f32; 3]>,
    pub palette: Vec<[f32; 3]>,
    /// The button was put into Blender; it is kept up to date from then on.
    pub blender: bool,
    pub recent: Vec<Recent>,
    pub fill: FillKind,
    pub tolerance: f32,
    pub gradient_kind: GradientKind,
    pub gradient_fade: bool,
    pub gradient_start_alpha: f32,
    pub gradient_end_alpha: f32,
    pub gradient_mask_end: f32,
    pub sel: SelKind,
    pub shape: ShapeKind,
    pub shape_fill: bool,
    pub shape_line: bool,
    pub shape_width: f32,
    /// A material chosen while the layer holds paint goes on a new layer.
    pub material_new: bool,
    pub shape_round: f32,
    pub shape_sides: u32,
    pub pane: Pane,
    pub split: f32,
    /// Height fraction of the right sidebar assigned to Properties.
    pub side_split: f32,
    pub look: Look,
    /// Below 1 a light touch already gives a lot, above 1 one has to press.
    pub press: f32,
    pub pen: PenButton,
    pub material_open: bool,
    pub window: Option<[u32; 2]>,
    pub large: bool,
    /// How wide the reference pictures are, and the folder the last board came from.
    pub refs_width: f32,
    pub boards: Option<PathBuf>,
    /// How to use them is said until it was used once.
    pub refs_hint: bool,
}
impl Default for Settings {
    fn default() -> Self {
        let f = |c: [u8; 3]| c.map(|v| v as f32 / 255.0);
        Self {
            lang: Lang::En, dark: true, calm: false, brushes: stock::BRUSHES.iter().map(|b| b.brush).collect(), kind: 0,
            eraser: Brush { size: 40.0, thin: 0.3, hard: 0.9, ..Brush::new(Tip::Round, 40.0) }, smear: Brush { hard: 0.4, thin: 0.6, faint: 0.3, steady: 0.2, ..Brush::new(Tip::Round, 60.0) }, smear_by: 0.7,
            color: f([232, 78, 62]), other: f([40, 38, 46]), last: vec![], palette: stock::PALETTE.map(f).to_vec(), recent: vec![],
            fill: FillKind::Area, tolerance: 0.12, gradient_kind: GradientKind::Linear, gradient_fade:false, gradient_start_alpha:1.0, gradient_end_alpha:1.0, gradient_mask_end:1.0, sel: SelKind::Rect, shape: ShapeKind::Rect, shape_fill: true, shape_line: false, shape_width: 8.0, material_new: true, shape_round: 0.0, shape_sides: 5,
            pane: Pane::Both, split: 0.56, side_split: 0.51, look: Look::Lit, press: 1.0, pen: PenButton::View, material_open: false, window: None, large: false, blender: false, refs_width: 320.0, boards: None, refs_hint: true,
        }
    }
}
fn file() -> PathBuf { crate::desk::config().join("settings.json") }
impl Settings {
    pub fn load() -> Self {
        let mut s: Self = std::fs::read(file()).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
        // A file from an older or newer version may know another number of brushes.
        let d = Self::default();
        if s.brushes.len() != d.brushes.len() || s.brushes.iter().zip(&d.brushes).any(|(a, b)| a.tip != b.tip) { s.brushes = d.brushes; }
        s.kind = s.kind.min(s.brushes.len() - 1);
        s.split = s.split.clamp(0.2, 0.8);
        s.side_split = if s.side_split.is_finite() { s.side_split.clamp(0.15, 0.85) } else { d.side_split };
        s.gradient_start_alpha = s.gradient_start_alpha.clamp(0.,1.);
        s.gradient_end_alpha = s.gradient_end_alpha.clamp(0.,1.);
        s.gradient_mask_end = s.gradient_mask_end.clamp(0.,1.);
        s
    }
    pub fn save(&self) {
        let p = file();
        let Some(dir) = p.parent() else { return };
        let _ = std::fs::create_dir_all(dir);
        let tmp = p.with_extension("part");
        if std::fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap()).is_ok() { let _ = std::fs::rename(tmp, p); }
    }
    pub fn seen(&mut self, path: &std::path::Path, name: &str, link: Option<String>) {
        self.recent.retain(|r| r.path != path);
        self.recent.insert(0, Recent { path: path.into(), name: name.into(), link });
        self.recent.truncate(12);
    }
}
