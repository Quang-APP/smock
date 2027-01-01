//! What the app remembers between two evenings.
use super::{FillKind, Pane, SelKind, ShapeKind};
use crate::{engine::{brush::{Brush, Tip}, gradient::GradientKind}, i18n::Lang, stock, view::Look};
use serde::{Deserialize, Serialize};
use std::{io::{self, Write}, path::{Path, PathBuf}};
use serde_json::{Map, Value};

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
    /// The brushes used last, the newest first.
    pub brush_last: Vec<usize>,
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
    /// A fill takes an opening in a line up to this many pixels for closed.
    pub gap: f32,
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
            lang: Lang::En, dark: true, calm: false, brushes: stock::BRUSHES.iter().map(|b| b.brush).collect(), kind: 0, brush_last: vec![],
            eraser: Brush { size: 40.0, thin: 0.3, hard: 0.9, ..Brush::new(Tip::Round, 40.0) }, smear: Brush { hard: 0.4, thin: 0.6, faint: 0.3, steady: 0.2, ..Brush::new(Tip::Round, 60.0) }, smear_by: 0.7,
            color: f([232, 78, 62]), other: f([40, 38, 46]), last: vec![], palette: stock::PALETTE.map(f).to_vec(), recent: vec![],
            fill: FillKind::Area, tolerance: 0.12, gap: 12.0, gradient_kind: GradientKind::Linear, gradient_fade:false, gradient_start_alpha:1.0, gradient_end_alpha:1.0, gradient_mask_end:1.0, sel: SelKind::Rect, shape: ShapeKind::Rect, shape_fill: true, shape_line: false, shape_width: 8.0, material_new: true, shape_round: 0.0, shape_sides: 5,
            pane: Pane::Both, split: 0.56, side_split: 0.51, look: Look::Lit, press: 1.0, pen: PenButton::View, material_open: false, window: None, large: false, blender: false, refs_width: 320.0, boards: None, refs_hint: true,
        }
    }
}
fn file() -> PathBuf { crate::desk::config().join("settings.json") }
impl Settings {
    pub fn load() -> Self {
        Self::load_from(&file())
    }
    fn load_from(path: &Path) -> Self {
        // Keep valid settings independently, so an old/new brush or enum (or one
        // malformed field) cannot reset the language, appearance and everything else.
        let mut s = Self::default();
        let fields = match read_fields(path) {
            Ok(Some(fields)) => fields,
            Ok(None) => return s,
            Err(e) => { eprintln!("Smock settings: {e}"); return s; }
        };
        macro_rules! read { ($($f:ident),* $(,)?) => { $(if let Some(value) = fields.get(stringify!($f)) {
            if let Ok(value) = serde_json::from_value(value.clone()) { s.$f = value; }
        })* }; }
        read!(lang, dark, calm, brushes, kind, brush_last, eraser, smear, smear_by, color, other, last, palette,
            blender, recent, fill, tolerance, gap, gradient_kind, gradient_fade, gradient_start_alpha,
            gradient_end_alpha, gradient_mask_end, sel, shape, shape_fill, shape_line, shape_width,
            material_new, shape_round, shape_sides, pane, split, side_split, look, press, pen,
            material_open, window, large, refs_width, boards, refs_hint);
        // A file from an older or newer version may know another number of brushes.
        let d = Self::default();
        // New brushes join at the end, so what both know stays as the user set it.
        let known = s.brushes.iter().zip(&d.brushes).take_while(|(a, b)| a.tip == b.tip).count();
        s.brushes.truncate(known);
        s.brushes.extend_from_slice(&d.brushes[known..]);
        s.brush_last.retain(|i| *i < d.brushes.len());
        s.kind = s.kind.min(s.brushes.len() - 1);
        s.split = s.split.clamp(0.2, 0.8);
        s.side_split = if s.side_split.is_finite() { s.side_split.clamp(0.15, 0.85) } else { d.side_split };
        s.gap = if s.gap.is_finite() { s.gap.clamp(0., 60.) } else { d.gap };
        s.gradient_start_alpha = s.gradient_start_alpha.clamp(0.,1.);
        s.gradient_end_alpha = s.gradient_end_alpha.clamp(0.,1.);
        s.gradient_mask_end = s.gradient_mask_end.clamp(0.,1.);
        s
    }
    /// Publish only changed preferences, merging with the latest disk file so
    /// another window changing a different preference cannot silently undo it.
    /// The caller acknowledges the snapshot only after this succeeds.
    pub fn save_since(&self, previous: &Self) -> io::Result<()> {
        self.save_to(&file(), previous)
    }
    fn save_to(&self, path: &Path, previous: &Self) -> io::Result<()> {
        let values = |s: &Self| -> io::Result<Map<String, Value>> {
            serde_json::to_value(s).map_err(io::Error::other)?.as_object().cloned()
                .ok_or_else(|| io::Error::other("invalid preference object"))
        };
        let before = values(previous)?;
        let after = values(self)?;
        // Lock a stable sibling for the entire read/merge/write transaction.
        // The output helper also guards publication against external revisions.
        // Never wait on the UI thread; a busy lock is retried by the event loop.
        let _lock = lock_settings(path)?;
        for _ in 0..3 {
            let expected = crate::io::stamp(path)?;
            // A malformed whole file must stay intact. Returning this error
            // keeps the snapshot pending and shows the existing save-error toast,
            // instead of destroying settings that could still be recovered.
            let mut current = read_fields(path)?.unwrap_or_else(|| after.clone());
            for (key, value) in &after {
                if before.get(key) != Some(value) { current.insert(key.clone(), value.clone()); }
            }
            let data = serde_json::to_vec_pretty(&current).map_err(io::Error::other)?;
            match crate::io::atomic_output_expected(path, expected, |f| f.write_all(&data)) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                result => return result,
            }
        }
        Err(io::Error::new(io::ErrorKind::WouldBlock, "preferences changed in another window"))
    }
    pub fn seen(&mut self, path: &std::path::Path, name: &str, link: Option<String>) {
        self.recent.retain(|r| r.path != path);
        self.recent.insert(0, Recent { path: path.into(), name: name.into(), link });
        self.recent.truncate(12);
    }
}

fn lock_settings(path: &Path) -> io::Result<std::fs::File> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let mut name = path.file_name().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing settings filename"))?.to_os_string();
    name.push(".lock");
    let lock = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(parent.join(name))?;
    lock.try_lock().map_err(|_| io::Error::new(io::ErrorKind::WouldBlock, "another Smock window is saving preferences"))?;
    // Leave the sibling in place even after the lock is released, so no
    // concurrent window can lock a different inode for the same preferences.
    Ok(lock)
}

fn read_fields(path: &Path) -> io::Result<Option<Map<String, Value>>> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    serde_json::from_slice::<Map<String, Value>>(&bytes).map(Some)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn folder() -> PathBuf {
        let p = std::env::temp_dir().join(format!("smock-settings-{}-{}", std::process::id(), crate::io::new_id()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }
    #[test]
    fn load_keeps_good_fields_when_other_fields_are_invalid_or_new() {
        let dir = folder(); let p = dir.join("settings.json");
        std::fs::write(&p, br#"{"lang":"Vi","dark":false,"press":1.7,"large":true,"brushes":[{"tip":"Unknown"}],"fill":"Future","unknown":42}"#).unwrap();
        let s = Settings::load_from(&p);
        assert_eq!(s.lang, Lang::Vi); assert!(!s.dark); assert!(s.large);
        assert_eq!(s.press, 1.7); assert_eq!(s.brushes, Settings::default().brushes);
        assert_eq!(s.fill, Settings::default().fill);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn brushes_from_an_older_version_stay_as_they_were_set() {
        let dir = folder(); let p = dir.join("settings.json");
        let mut old: Vec<Value> = Settings::default().brushes[..8].iter().map(|b| serde_json::to_value(b).unwrap()).collect();
        for b in &mut old { for k in ["stray", "uneven", "twist", "vary"] { b.as_object_mut().unwrap().remove(k); } }
        old[1]["size"] = Value::from(77.0);
        std::fs::write(&p, serde_json::to_vec(&serde_json::json!({ "brushes": old, "kind": 1, "brush_last": [3, 999] })).unwrap()).unwrap();
        let (s, d) = (Settings::load_from(&p), Settings::default());
        assert_eq!(s.brushes.len(), d.brushes.len()); assert_eq!(s.brushes[1].size, 77.0); assert_eq!(s.kind, 1);
        assert_eq!(s.brushes[8..], d.brushes[8..]); assert_eq!(s.brush_last, [3]);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn roundtrip_and_independent_windows_preserve_each_others_fields() {
        let dir = folder(); let p = dir.join("settings.json");
        let first = Settings::default();
        let mut a = first.clone(); a.lang = Lang::Vi; a.dark = false;
        a.save_to(&p, &first).unwrap();
        let loaded = Settings::load_from(&p);
        assert_eq!(loaded, a);
        let mut raw = read_fields(&p).unwrap().unwrap(); raw.insert("future".into(), Value::from(42));
        std::fs::write(&p, serde_json::to_vec(&raw).unwrap()).unwrap();
        let mut b = first.clone(); b.press = 1.7; b.large = true; b.palette.push([0.1,0.2,0.3]);
        b.save_to(&p, &first).unwrap();
        let loaded = Settings::load_from(&p);
        assert_eq!(loaded.lang, Lang::Vi); assert!(!loaded.dark); assert!(loaded.large);
        assert_eq!(loaded.press, 1.7); assert_eq!(loaded.palette, b.palette);
        assert_eq!(read_fields(&p).unwrap().unwrap()["future"], 42);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn config_lock_is_nonblocking_and_retry_merges_latest_values() {
        let dir = folder(); let p = dir.join("settings.json");
        let old = Settings::default();
        let mut a = old.clone(); a.dark = false; a.save_to(&p, &old).unwrap();
        let original = std::fs::read(&p).unwrap();
        let lock = lock_settings(&p).unwrap();
        let mut b = old.clone(); b.lang = Lang::Vi;
        assert_eq!(b.save_to(&p, &old).unwrap_err().kind(), io::ErrorKind::WouldBlock);
        assert_eq!(std::fs::read(&p).unwrap(), original);
        drop(lock);
        b.save_to(&p, &old).unwrap();
        let loaded = Settings::load_from(&p);
        assert!(!loaded.dark); assert_eq!(loaded.lang, Lang::Vi);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn malformed_json_is_reported_and_preserved_byte_for_byte() {
        let dir = folder(); let p = dir.join("settings.json");
        let damaged = br#"{"lang":"Vi","dark":false,"palette": ["#;
        std::fs::write(&p, damaged).unwrap();
        let old = Settings::default();
        let mut next = old.clone(); next.dark = false;
        assert_eq!(next.save_to(&p, &old).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(std::fs::read(&p).unwrap(), damaged);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn failed_write_is_reported_without_replacing_existing_file() {
        let dir = folder(); let p = dir.join("settings.json");
        std::fs::write(&p, b"not a directory").unwrap();
        let previous = Settings::default();
        let mut next = previous.clone(); next.dark = false;
        assert!(next.save_to(&p.join("settings.json"), &previous).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"not a directory");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
