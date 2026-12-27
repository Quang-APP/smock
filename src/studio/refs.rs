//! Reference pictures: a board from the picture library beside the painting, and one of its pictures
//! laid faintly under it. Neither is ever part of the painting. The format of a board is described in
//! the library's BOARD-FORMAT.md; this app only reads boards.
use super::*;
use std::{collections::HashMap, path::Path, time::Duration};

/// Ending of a board's file.
pub const EXT: &str = "refboard";
/// The longest side a picture is ever kept at.
const MOST: u32 = 4096;

#[derive(Deserialize)]
struct BoardF { format: String, version: u32, #[serde(default)] id: String, #[serde(default)] name: String, #[serde(default)] items: Vec<serde_json::Value> }
#[derive(Deserialize)]
struct ItemF { #[serde(default)] id: String, file: String, width: f32, height: f32, x: f32, y: f32, w: f32, #[serde(default)] turn: f32, #[serde(default)] flip: bool, #[serde(default)] gray: bool, #[serde(default)] crop: Option<[f32; 4]>, #[serde(default)] title: Option<String>, #[serde(default)] artist: Option<String> }

/// Where a picture lies on the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot { pub c: Vec2, pub half: Vec2, pub turn: f32 }
#[derive(Clone)]
pub struct Item {
    pub key: (String, u32),
    pub file: PathBuf,
    pub size: Vec2,
    pub spot: Spot,
    pub flip: bool,
    pub gray: bool,
    pub crop: [f32; 4],
    pub title: String,
    pub artist: String,
    /// Where it is drawn: on its way to `spot`.
    pub now: Spot,
    /// 0 to 1: how much of it is there. Goes back to 0 when it was taken off the board.
    pub there: f32,
    pub gone: bool,
}
pub struct Board { pub path: PathBuf, pub id: String, pub name: String, pub items: Vec<Item>, time: Option<SystemTime> }

pub fn read(path: &Path) -> Result<Board, String> {
    let time = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let b: BoardF = serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?).map_err(|_| "the file is damaged")?;
    if b.format != "refboard" { return Err("the file is damaged".into()); }
    if b.version > 1 { return Err("the file was made by a newer version".into()); }
    let dir = path.parent().unwrap_or(Path::new(""));
    let mut seen: HashMap<String, u32> = HashMap::new();
    let items = b.items.into_iter().take(2000).filter_map(|v| {
        // One that makes no sense does not spoil the rest.
        let i: ItemF = serde_json::from_value(v).ok()?;
        let ok = |v: f32| v.is_finite() && v.abs() < 1e7;
        if ![i.width, i.height, i.x, i.y, i.w, i.turn].iter().all(|v| ok(*v)) || i.width < 1.0 || i.height < 1.0 || i.w <= 0.0 { return None; }
        let c = i.crop.unwrap_or([0.0, 0.0, 1.0, 1.0]).map(|v| v.clamp(0.0, 1.0));
        let crop = if c[2] - c[0] > 1e-3 && c[3] - c[1] > 1e-3 { c } else { [0.0, 0.0, 1.0, 1.0] };
        let part = vec2(i.width * (crop[2] - crop[0]), i.height * (crop[3] - crop[1]));
        let spot = Spot { c: vec2(i.x, i.y), half: vec2(i.w, i.w * part.y / part.x) * 0.5, turn: i.turn.to_radians() };
        let file = dir.join(&i.file);
        let title = i.title.filter(|t| !t.is_empty()).unwrap_or_else(|| file.file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned()));
        let n = seen.entry(i.id.clone()).or_default();
        *n += 1;
        Some(Item { key: (i.id, *n), file, size: vec2(i.width, i.height), spot, flip: i.flip, gray: i.gray, crop, title, artist: i.artist.unwrap_or_default(), now: spot, there: 0.0, gone: false })
    }).collect();
    let name = if b.name.is_empty() { path.file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned()) } else { b.name };
    Ok(Board { path: path.into(), id: b.id, name, items, time })
}

/// Where the library keeps its boards, as far as one can guess.
pub fn folder() -> Option<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)?;
    let conf = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    // The desktop's folder for pictures may have a name in another language.
    let named = if cfg!(windows) { None } else { std::fs::read_to_string(conf.join("user-dirs.dirs")).ok().and_then(|s| s.lines().find_map(|l| l.trim().strip_prefix("XDG_PICTURES_DIR=").map(|v| v.trim_matches('"').to_string()))).map(|v| v.strip_prefix("$HOME/").map_or(PathBuf::from(&v), |r| home.join(r))) };
    [named, Some(home.join("Pictures"))].into_iter().flatten().map(|p| p.join("Tearsheet").join("Boards")).find(|p| p.is_dir())
}
/// The boards in some folders, the newest first.
fn boards(dirs: &[PathBuf]) -> Vec<Known> {
    let mut out: Vec<(SystemTime, PathBuf)> = vec![];
    for d in dirs { for e in std::fs::read_dir(d).into_iter().flatten().flatten().take(5000) { let p = e.path(); if p.extension().is_some_and(|e| e == EXT) && let Ok(t) = e.metadata().and_then(|m| m.modified()) && !out.iter().any(|o| o.1 == p) { out.push((t, p)); } } }
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().take(24).filter_map(|(_, path)| read(&path).ok().map(|b| Known { path, id: b.id, name: b.name, count: b.items.len() })).collect()
}
#[derive(Clone)]
pub struct Known { pub path: PathBuf, pub id: String, pub name: String, pub count: usize }

/// What a .smock file remembers of its board.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Kept { pub path: PathBuf, pub id: String, pub name: String, pub open: bool, pub flip: bool, pub gray: bool, pub grid: u8, pub mine: bool, pub view: Option<([f32; 2], f32)> }

/// A picture's pixels on the graphics card, only as large as it is shown.
#[derive(Default)]
struct Pic { tex: Option<wgpu::Texture>, side: u32, asked: u32, missing: bool, k: f32, spare_since: Option<Instant> }
/// How the board is looked at: the place in the middle, and pixels of the window per unit of the board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look2 { pub mid: Vec2, pub zoom: f32 }
/// One picture for the window to draw.
pub struct Draw { pub tex: Option<wgpu::Texture>, pub c: Vec2, pub half: Vec2, pub turn: f32, pub mirrored: bool, pub crop: [f32; 4], pub gray: f32, pub alpha: f32, pub shown: f32, pub cells: Vec2 }

pub struct Refs {
    pub board: Option<Board>,
    /// The board that belongs here could not be found: its name.
    pub lost: Option<Kept>,
    pub open: bool,
    /// The list of boards is shown in place of the board.
    pub choosing: bool,
    pub known: Vec<Known>,
    /// Opened before there was a picture: it comes along with the next one.
    pub waiting: bool,
    pub flip: bool,
    pub gray: bool,
    /// Squares along the shorter side; 0 for none.
    pub grid: u8,
    /// The same squares on the painting.
    pub mine: bool,
    /// The same, on their way there.
    pub k_flip: f32,
    pub k_gray: f32,
    pub k_grid: f32,
    pub shown_grid: u8,
    pub view: Option<Look2>,
    /// The whole board is in view, and stays so when the panel changes.
    pub fitted: bool,
    to: Option<(Look2, Look2, Instant)>,
    /// In pixels of the window.
    pub area: Option<[f32; 4]>,
    /// The colour just taken, and where.
    pub taken: Option<(Vec2, [f32; 3], Instant)>,
    /// The colour before the first of two quick clicks.
    pub before: Option<([f32; 3], Instant)>,
    pics: HashMap<PathBuf, Pic>,
    ask: Option<mpsc::Sender<(PathBuf, u32)>>,
    last: Instant,
}
impl Default for Refs {
    fn default() -> Self { Self { board: None, lost: None, open: false, choosing: false, known: vec![], waiting: false, flip: false, gray: false, grid: 0, mine: false, k_flip: 0.0, k_gray: 0.0, k_grid: 0.0, shown_grid: 3, view: None, fitted: true, to: None, area: None, taken: None, before: None, pics: HashMap::new(), ask: None, last: Instant::now() } }
}

impl Refs {
    pub fn over(&self, at: Vec2) -> bool { self.open && self.area.is_some_and(|a| at.x >= a[0] && at.y >= a[1] && at.x < a[0] + a[2] && at.y < a[1] + a[3]) }
    fn middle(&self) -> Vec2 { self.area.map_or(Vec2::ZERO, |a| vec2(a[0] + a[2] * 0.5, a[1] + a[3] * 0.5)) }
    pub fn to_window(&self, p: Vec2) -> Vec2 { let v = self.view.unwrap_or(Look2 { mid: Vec2::ZERO, zoom: 1.0 }); self.middle() + (p - v.mid) * v.zoom }
    pub fn to_board(&self, p: Vec2) -> Vec2 { let v = self.view.unwrap_or(Look2 { mid: Vec2::ZERO, zoom: 1.0 }); v.mid + (p - self.middle()) / v.zoom }
    /// The view that shows some of it as large as it fits.
    fn around(&self, spots: impl Iterator<Item = Spot>, room: f32) -> Option<Look2> {
        let a = self.area?;
        let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
        for s in spots { for q in [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)] { let p = s.c + Vec2::from_angle(s.turn).rotate(q * s.half); lo = lo.min(p); hi = hi.max(p); } }
        if lo.x > hi.x { return None; }
        let z = ((a[2] - room * 2.0) / (hi.x - lo.x).max(1e-3)).min((a[3] - room * 2.0) / (hi.y - lo.y).max(1e-3));
        Some(Look2 { mid: (lo + hi) * 0.5, zoom: z.clamp(0.005, 60.0) })
    }
    fn go(&mut self, to: Look2, smooth: bool) { match self.view { Some(v) if smooth && v != to => self.to = Some((v, to, Instant::now())), _ => { self.view = Some(to); self.to = None; } } }
    pub fn fit(&mut self, smooth: bool, scale: f32) {
        let v = self.board.as_ref().and_then(|b| self.around(b.items.iter().filter(|i| !i.gone).map(|i| i.spot), 14.0 * scale));
        self.fitted = true;
        if let Some(v) = v { self.go(v, smooth); }
    }
    /// One picture alone, or everything again if it is alone already.
    pub fn zoom_to(&mut self, i: usize, scale: f32) {
        let Some(s) = self.board.as_ref().and_then(|b| b.items.get(i)).map(|i| i.spot) else { return };
        let Some(to) = self.around(std::iter::once(s), 14.0 * scale) else { return };
        let there = self.view.is_some_and(|v| (v.zoom / to.zoom - 1.0).abs() < 0.02 && (v.mid - to.mid).length() * v.zoom < 4.0);
        if there { self.fit(true, scale); } else { self.fitted = false; self.go(to, true); }
    }
    /// The panel has another size: keeps what is seen in the middle, or everything in view.
    pub fn placed(&mut self, area: [f32; 4], scale: f32) {
        let old = self.area.replace(area);
        if self.view.is_none() || self.fitted && old.is_none_or(|o| o[2] != area[2] || o[3] != area[3]) && self.to.is_none() { self.fit(false, scale); }
    }
    pub fn pan(&mut self, by: Vec2) { self.to = None; self.fitted = false; if let Some(v) = &mut self.view { v.mid -= by / v.zoom; } }
    pub fn zoom_at(&mut self, at: Vec2, k: f32) {
        self.to = None; self.fitted = false;
        let p = self.to_board(at);
        let m = self.middle();
        if let Some(v) = &mut self.view { v.zoom = (v.zoom * k).clamp(0.005, 60.0); v.mid = p - (at - m) / v.zoom; }
    }
    pub fn wheel(&mut self, at: Vec2, by: Vec2, fine: bool, ctrl: bool) { if fine && !ctrl { self.pan(by); } else { self.zoom_at(at, if fine { 1.0 + by.y * 0.004 } else { 1.13f32.powf(by.y) }.clamp(0.2, 5.0)); } }

    /// The picture on top under a point of the window, and the place in its file, 0..1.
    pub fn hit(&self, at: Vec2) -> Option<(usize, Vec2)> {
        let p = self.to_board(at);
        self.board.as_ref()?.items.iter().enumerate().rev().filter(|(_, i)| !i.gone).find_map(|(n, i)| {
            let mut q = Vec2::from_angle(-i.now.turn).rotate(p - i.now.c) / i.now.half;
            if q.abs().max_element() > 1.0 { return None; }
            if i.flip != self.flip { q.x = -q.x; }
            let q = q * 0.5 + 0.5;
            Some((n, vec2(i.crop[0] + q.x * (i.crop[2] - i.crop[0]), i.crop[1] + q.y * (i.crop[3] - i.crop[1]))))
        })
    }
    /// The colour seen at a point.
    pub fn color(&self, gpu: &Gpu, at: Vec2) -> Option<[f32; 3]> {
        let (n, q) = self.hit(at)?;
        let i = &self.board.as_ref()?.items[n];
        let t = self.pics.get(&i.file)?.tex.as_ref()?;
        let (x, y) = (((q.x * t.width() as f32) as u32).min(t.width() - 1), ((q.y * t.height() as f32) as u32).min(t.height() - 1));
        let c = gpu.read(t, 0, 0, x, y, 1, 1);
        if c[3] < 8 { return None; }
        let c = [0, 1, 2].map(|k| (c[k] as f32 / c[3] as f32).min(1.0));
        Some(if self.gray || i.gray { [c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722; 3] } else { c })
    }
    pub fn missing(&self, i: &Item) -> bool { self.pics.get(&i.file).is_some_and(|p| p.missing) }

    /// Moves everything a bit further. Answers whether something is still under way.
    pub fn glide(&mut self) -> bool {
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        if self.area.is_none() { self.to = None; return false; }
        let calm = crate::ui::motion::calm();
        let k = if calm { 1.0 } else { 1.0 - (-dt * 15.0).exp() };
        let mut more = false;
        if let Some((a, b, t)) = self.to {
            let u = if calm { 1.0 } else { (t.elapsed().as_secs_f32() / 0.3).min(1.0) };
            let e = 1.0 - (1.0 - u).powi(4);
            // The zoom goes evenly for the eye, and the middle along with it.
            let z = a.zoom * (b.zoom / a.zoom).powf(e);
            let f = if (b.zoom / a.zoom - 1.0).abs() < 1e-3 { e } else { ((1.0 / a.zoom - 1.0 / z) / (1.0 / a.zoom - 1.0 / b.zoom)).clamp(0.0, 1.0) };
            self.view = Some(if u >= 1.0 { b } else { Look2 { mid: a.mid.lerp(b.mid, f), zoom: z } });
            if u >= 1.0 { self.to = None; } else { more = true; }
        }
        if let Some(b) = &mut self.board {
            for i in &mut b.items {
                let far = (i.now.c - i.spot.c).length() + (i.now.half - i.spot.half).length() + (i.now.turn - i.spot.turn).abs() * 50.0;
                if far > 0.05 { i.now = Spot { c: i.now.c.lerp(i.spot.c, k), half: i.now.half.lerp(i.spot.half, k), turn: i.now.turn + (i.spot.turn - i.now.turn) * k }; more = true; } else { i.now = i.spot; }
                let want = if i.gone { 0.0 } else { 1.0 };
                if i.there != want { i.there += (want - i.there) * k; if (i.there - want).abs() < 0.01 { i.there = want; } more = true; }
            }
            b.items.retain(|i| !i.gone || i.there > 0.0);
        }
        for p in self.pics.values_mut() { if p.tex.is_some() && p.k < 1.0 { p.k = if calm { 1.0 } else { (p.k + dt * 5.0).min(1.0) }; more = true; } }
        more
    }
    pub fn draws(&self) -> Vec<Draw> {
        let (Some(b), Some(v), Some(a)) = (&self.board, self.view, self.area) else { return vec![] };
        if self.choosing { return vec![]; }
        b.items.iter().filter_map(|i| {
            let (c, half) = (self.to_window(i.now.c), i.now.half * v.zoom);
            let r = half.length();
            if c.x + r < a[0] || c.x - r > a[0] + a[2] || c.y + r < a[1] || c.y - r > a[1] + a[3] { return None; }
            let p = self.pics.get(&i.file);
            let n = self.shown_grid.max(1) as f32;
            let cells = half.abs() / half.abs().min_element().max(1e-3) * n;
            Some(Draw { tex: p.and_then(|p| p.tex.clone()), c, half: half * vec2(1.0 - 2.0 * self.k_flip, 1.0) * (0.94 + 0.06 * i.there), turn: i.now.turn, mirrored: i.flip, crop: i.crop, gray: if i.gray { 1.0 } else { self.k_gray }, alpha: i.there, shown: p.map_or(0.0, |p| p.k), cells })
        }).collect()
    }
    /// Asks for pictures that are needed larger than they are here, and lets go of what is far too large.
    fn need(&mut self) -> Vec<(PathBuf, u32)> {
        let (Some(b), Some(v), Some(a)) = (&self.board, self.view, self.area) else { return vec![] };
        let mut want: HashMap<&PathBuf, u32> = HashMap::new();
        for i in b.items.iter().filter(|i| !i.gone) {
            let (c, half) = (self.middle() + (i.spot.c - v.mid) * v.zoom, i.spot.half * v.zoom);
            let r = half.length();
            let near = c.x + r > a[0] && c.x - r < a[0] + a[2] && c.y + r > a[1] && c.y - r < a[1] + a[3];
            let whole = vec2(half.x * 2.0 / (i.crop[2] - i.crop[0]), half.y * 2.0 / (i.crop[3] - i.crop[1])).max_element();
            let full = i.size.max_element().min(MOST as f32) as u32;
            let side = if near { (whole.ceil() as u32).next_power_of_two().clamp(256, MOST) } else { 256 };
            // Close to the picture's own size the last step would gain nothing.
            let side = if side as f32 >= full as f32 * 0.75 { full } else { side };
            let e = want.entry(&i.file).or_default();
            *e = (*e).max(side);
        }
        let mut out = vec![];
        for (f, side) in want {
            let p = self.pics.entry(f.clone()).or_default();
            if p.missing || p.asked != 0 { continue; }
            if side > p.side { p.asked = side; p.spare_since = None; out.push((f.clone(), side)); }
            else if side * 4 <= p.side { let t = *p.spare_since.get_or_insert_with(Instant::now); if t.elapsed().as_secs() > 8 { p.asked = side; p.spare_since = None; out.push((f.clone(), side)); } } else { p.spare_since = None; }
        }
        let used: std::collections::HashSet<&PathBuf> = b.items.iter().map(|i| &i.file).collect();
        self.pics.retain(|f, _| used.contains(f));
        out.sort_by_key(|o| o.1);
        out
    }
    /// The panel is shut: nothing of it stays on the graphics card.
    pub fn rest(&mut self) { if !self.pics.is_empty() { self.pics.clear(); } self.area = None; }
    pub fn keep(&self) -> Option<Kept> {
        if let Some(l) = &self.lost { return Some(Kept { open: self.open, ..l.clone() }); }
        let b = self.board.as_ref()?;
        Some(Kept { path: b.path.clone(), id: b.id.clone(), name: b.name.clone(), open: self.open, flip: self.flip, gray: self.gray, grid: self.grid, mine: self.mine, view: self.view.filter(|_| !self.fitted).map(|v| (v.mid.into(), v.zoom)) })
    }
    /// Which board this is, for knowing whether the file has to be saved again.
    pub fn name(&self) -> Option<String> { self.board.as_ref().map(|b| b.id.clone()).or_else(|| self.lost.as_ref().map(|l| l.id.clone())) }
}

/// Reads a picture for the board: upright, and only as large as asked for.
fn load(file: &Path, side: u32) -> Result<(u32, u32, Vec<u8>), String> {
    let data = std::fs::read(file).map_err(|e| e.to_string())?;
    let (w, h, px) = crate::io::picture(&data, 16384)?;
    Ok(crate::io::shrink(w, h, px, side))
}

impl Studio {
    /// A board from the library, by hand or from its button.
    pub fn open_board(&mut self, path: &Path) {
        match read(path) {
            Ok(b) => {
                let same = self.refs.board.as_ref().is_some_and(|o| o.id == b.id && !b.id.is_empty() || o.path == b.path);
                if same { self.take_board(b); } else { self.set_board(b); }
                (self.refs.open, self.refs.choosing) = (true, false);
                if self.doc.is_none() { self.refs.waiting = true; }
                // A lesson covers the page that would show it.
                if self.class.is_some() { self.say(tr("The board opens with your next picture")); }
                if let Some(d) = path.parent() { self.set.boards = Some(d.into()); }
            }
            Err(e) => self.fail(format!("{} {}: {}", tr("Could not open"), path.file_name().unwrap_or_default().to_string_lossy(), files::tr_err(e))),
        }
    }
    fn set_board(&mut self, b: Board) {
        let r = &mut self.refs;
        r.board = Some(b);
        (r.lost, r.view, r.to, r.fitted, r.flip, r.gray, r.grid, r.taken) = (None, None, None, true, false, false, 0, None);
        r.pics.clear();
    }
    /// The same board, written anew by the library: what moved glides to its place.
    fn take_board(&mut self, mut b: Board) {
        let r = &mut self.refs;
        let Some(old) = r.board.take() else { r.board = Some(b); return };
        for i in &mut b.items { if let Some(o) = old.items.iter().find(|o| o.key == i.key) { i.now = o.now; i.there = o.there; } }
        // What was taken off fades away where it lies.
        for o in old.items { if !b.items.iter().any(|i| i.key == o.key) { b.items.insert(0, Item { gone: true, ..o }); } }
        for p in r.pics.values_mut() { p.missing = false; }
        r.board = Some(b);
        if r.fitted { let s = self.scale; r.fit(true, s); }
    }
    /// What a file remembered. The board may have another name or place by now: it is found by its number.
    pub(super) fn recall(&mut self, k: Kept) {
        let near: Vec<PathBuf> = [k.path.parent().map(Into::into), folder(), self.set.boards.clone()].into_iter().flatten().collect();
        let found = read(&k.path).ok().filter(|b| b.id == k.id || k.id.is_empty()).or_else(|| boards(&near).into_iter().find(|b| b.id == k.id && !k.id.is_empty()).and_then(|b| read(&b.path).ok()));
        match found {
            Some(b) => { self.set_board(b); let r = &mut self.refs; (r.open, r.flip, r.gray, r.grid, r.mine) = (k.open, k.flip, k.gray, k.grid, k.mine); (r.k_flip, r.k_gray) = (k.flip as u8 as f32, k.gray as u8 as f32); if let Some((m, z)) = k.view { (r.view, r.fitted) = (Some(Look2 { mid: m.into(), zoom: z.clamp(0.005, 60.0) }), false); } }
            None => { let r = &mut self.refs; r.open = k.open; r.board = None; r.lost = Some(k); }
        }
    }
    /// The painting goes: its board as well, unless it waits for the next one.
    pub(super) fn refs_begin(&mut self) { if std::mem::take(&mut self.refs.waiting) { self.refs.open = true; } else { self.refs = Refs { ask: self.refs.ask.take(), ..Refs::default() }; } }
    pub fn drop_board(&mut self) { self.refs = Refs { ask: self.refs.ask.take(), ..Refs::default() }; }
    pub fn toggle_refs(&mut self) { let o = !self.refs.open; self.refs.open = o; if o { self.refs.choosing = false; if self.refs.board.is_none() { self.list_boards(); } } }
    pub fn list_boards(&mut self) {
        let dirs: Vec<PathBuf> = [folder(), self.set.boards.clone(), self.refs.board.as_ref().and_then(|b| b.path.parent()).map(Into::into)].into_iter().flatten().collect();
        self.refs.known = boards(&dirs);
        self.refs.choosing = self.refs.board.is_some();
    }
    /// Once a second: did the library save the board?
    pub(super) fn refs_tick(&mut self) {
        let Some(b) = &self.refs.board else { return };
        if !self.refs.open && !self.refs.waiting { return; }
        let t = std::fs::metadata(&b.path).and_then(|m| m.modified()).ok();
        if t.is_none() || t == b.time { return; }
        let p = b.path.clone();
        // Half a file, or none: the next look will tell.
        match read(&p) { Ok(n) => { self.take_board(n); self.stir = true; } Err(_) => if let Some(b) = &mut self.refs.board { b.time = t; } }
    }
    /// Before each picture of the window: what else has to be read.
    pub fn refs_need(&mut self) {
        if !self.refs.open || self.refs.choosing || self.doc.is_none() { return; }
        for r in self.refs.need() {
            let (tell, wake) = (self.tell.clone(), self.wake.clone());
            let to = self.refs.ask.get_or_insert_with(|| {
                let (a, b) = mpsc::channel::<(PathBuf, u32)>();
                let _ = std::thread::Builder::new().name("references".into()).spawn(move || for (f, side) in b { let r = load(&f, side); if tell.send(News::Ref(f, side, r)).is_err() { break; } wake(); });
                a
            });
            let _ = to.send(r);
        }
    }
    pub(super) fn ref_came(&mut self, f: PathBuf, side: u32, r: Result<(u32, u32, Vec<u8>), String>) {
        let Some(p) = self.refs.pics.get_mut(&f) else { return };
        if p.asked != side { return; }
        p.asked = 0;
        match r { Ok((w, h, px)) => { p.tex = Some(self.engine.picture_texture(w, h, &px)); p.side = side; } Err(_) => { p.missing = true; p.tex = None; } }
    }
    /// Takes the colour under a point of the board.
    pub fn take_color(&mut self, at: Vec2) {
        let Some(c) = self.refs.color(&self.gpu, at) else { return };
        if self.refs.before.is_none_or(|b| b.1.elapsed() > Duration::from_millis(500)) { self.refs.before = Some((self.set.color, Instant::now())); }
        if c != self.set.color { self.set_color(c); }
        self.refs.taken = Some((at, c, Instant::now()));
        self.set.refs_hint = false;
    }

    // ---- the faint picture ----

    pub fn trace(&self) -> Option<&Rc<Trace>> { self.engine.state.trace.as_ref() }
    /// Lays a picture of the board under the painting, to draw after.
    pub fn lay_trace(&mut self, i: usize) {
        let Some(it) = self.refs.board.as_ref().and_then(|b| b.items.get(i)).cloned() else { return };
        let (flip, gray) = (it.flip != self.refs.flip, it.gray || self.refs.gray);
        let (tell, wake) = (self.tell.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let r = std::fs::read(&it.file).map_err(|e| e.to_string()).and_then(|d| { let p = trace_picture(&d, it.crop)?; Ok((d.into(), p)) });
            let _ = tell.send(News::Trace(r.map(|(d, p)| Box::new(NewTrace { name: it.title, data: d, picture: p, crop: it.crop, flip, gray }))));
            wake();
        });
    }
    pub(super) fn trace_came(&mut self, r: Result<Box<NewTrace>, String>) {
        let t = match r { Ok(t) => t, Err(e) => { self.fail(format!("{}: {}", tr("Could not read the picture"), files::tr_err(e))); return; } };
        if self.doc.is_none() { return; }
        self.settle_down();
        let doc = self.size();
        let (w, h) = (t.picture.0 as f32, t.picture.1 as f32);
        let k = (doc / vec2(w, h)).min_element() * 0.5;
        // Where the ground is painted all over, nothing below it would be seen.
        let over = self.covered();
        let lay = Lay { c: (doc * 0.5).into(), half: [if t.flip { -w } else { w } * k, h * k], angle: 0.0, opacity: if over { 0.3 } else { 0.4 }, visible: true, over, gray: t.gray, crop: t.crop };
        let trace = self.make_trace(t.name, t.data, t.picture, lay);
        self.engine.change("Faint picture", |s| s.trace = Some(Rc::new(trace)));
        if self.pane() == Pane::Model { self.set.pane = Pane::Both; }
        self.hold_trace();
    }
    pub(super) fn make_trace(&self, name: String, data: Arc<[u8]>, (w, h, px): (u32, u32, Vec<u8>), lay: Lay) -> Trace {
        Trace { id: crate::io::new_id(), name, data, tex: self.engine.picture_texture(w, h, &px), small: Rc::new(crate::io::thumb(w, h, &px, 64)), lay }
    }
    /// From a file that has one.
    pub(super) fn recall_trace(&mut self, t: Option<(String, Arc<[u8]>, Lay)>) {
        let Some((name, data, lay)) = t else { return };
        if let Ok(p) = trace_picture(&data, lay.crop) { let t = self.make_trace(name, data, p, lay); self.engine.state.trace = Some(Rc::new(t)); }
    }
    /// Takes it in hand, to move and size it.
    pub fn hold_trace(&mut self) {
        if self.trace().is_none() { return; }
        self.settle_down();
        (self.tracing, self.shape, self.nodes) = (true, None, false);
        self.tool = Tool::Move;
        self.swap_pattern();
        self.armed = None;
    }
    pub fn set_trace(&mut self, label: &'static str, again: bool, f: impl FnOnce(&mut Lay)) {
        let Some(t) = self.trace() else { return };
        let mut t = (**t).clone();
        let was = t.lay;
        f(&mut t.lay);
        if t.lay != was { self.engine.adjust(label, again, |s| s.trace = Some(Rc::new(t))); }
    }
    pub fn drop_trace(&mut self) {
        if self.trace().is_none() { return; }
        self.engine.change("Remove faint picture", |s| s.trace = None);
        if self.tracing { self.go(Tool::Brush); }
    }
}
pub struct NewTrace { pub name: String, pub data: Arc<[u8]>, pub picture: (u32, u32, Vec<u8>), pub crop: [f32; 4], pub flip: bool, pub gray: bool }
fn trace_picture(data: &[u8], crop: [f32; 4]) -> Result<(u32, u32, Vec<u8>), String> {
    let (w, h, px) = crate::io::picture(data, 16384)?;
    let (w, h, px) = crate::io::crop(w, h, px, crop);
    Ok(crate::io::shrink(w, h, px, 2048))
}
