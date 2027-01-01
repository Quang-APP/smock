//! Sending a drawing on to Ply, where its parts get bones and move: every part as a picture of its own, where
//! it lies, the joint it turns about and the part it hangs on. Sending again updates what is open there.
use super::{cut::{meet, seen}, *};
use crate::{engine::parts, io};
use std::path::Path;

/// One part as Ply will see it: a layer with all that belongs to it, or a whole group.
struct Unit { key: String, name: String, layers: Vec<u32>, joint: Option<Vec2>, parent: Option<usize>, visible: bool }

#[derive(Serialize)]
struct Manifest { schema: &'static str, version: u32, canvas: Canvas, source_project: Option<PathBuf>, assets: Vec<Asset> }
#[derive(Serialize)]
struct Canvas { width: u32, height: u32 }
#[derive(Serialize)]
struct Asset { id: String, name: String, image: String, x: u32, y: u32, width: u32, height: u32, visible: bool, #[serde(skip_serializing_if = "Option::is_none")] joint: Option<[f32; 2]>, #[serde(skip_serializing_if = "Option::is_none")] parent: Option<String> }

/// What came of it: the folder, how many parts, and whether Ply has it open.
pub struct Sent { pub dir: PathBuf, pub parts: usize, pub open: bool }

/// The folder beside the drawing that Ply reads.
pub fn folder(p: &Path) -> PathBuf { let mut n = p.file_stem().unwrap_or_default().to_os_string(); n.push(".ply-assets"); p.with_file_name(n) }

impl Studio {
    /// How many layers can be seen and are parts already.
    pub fn parts(&self) -> usize { let s = &self.engine.state; s.layers.iter().filter(|l| seen(s, l) && s.is_part(l.id)).count() }

    pub fn send_to_ply(&mut self) {
        if self.doc.is_none() { return; }
        if self.jobs.iter().any(|j| j.what == "Sending to Ply") { self.say(tr("Still sending. One moment")); return; }
        self.settle_down();
        // The parts live beside the drawing, so it needs a place first.
        let Some(path) = self.doc.as_ref().and_then(|d| d.path.clone()) else { self.say(tr("First choose where to keep this drawing")); self.save(Some(Next::Ply)); return };
        let (units, left_out) = self.units();
        if units.is_empty() { self.say(tr("There is nothing to send yet. Draw something first")); return; }
        let units = self.link_units(units);
        let (w, h) = (self.engine.state.w, self.engine.state.h);
        let mut pics = vec![];
        for u in &units { pics.push(self.unit_picture(u)); }
        let dir = folder(&path);
        let (keys, joints): (Vec<String>, Vec<Option<[f32; 2]>>) = units.iter().map(|u| (u.key.clone(), u.joint.map(|j| j.to_array()))).unzip();
        let rest: Vec<(String, String, bool, Option<usize>)> = units.into_iter().map(|u| (u.key, u.name, u.visible, u.parent)).collect();
        if left_out { self.say(tr("The background layer stays here. Ply gets the parts")); }
        self.job("Sending to Ply", move |p| News::Sent((|| {
            let mut assets = vec![];
            let n = rest.len();
            std::fs::create_dir_all(dir.join("textures")).map_err(|e| e.to_string())?;
            for (i, ((key, name, visible, parent), px)) in rest.into_iter().zip(&pics).enumerate() {
                p(i as f32 / n as f32);
                // A little room around it keeps its edge soft when it turns.
                let b = parts::around(px, w as usize, h as usize).map_or([0, 0, 1, 1], |b| [b[0].saturating_sub(2), b[1].saturating_sub(2), (b[2] + 2).min(w), (b[3] + 2).min(h)]);
                let (cw, ch) = (b[2] - b[0], b[3] - b[1]);
                let cut: Vec<u8> = (b[1]..b[3]).flat_map(|y| px[((y * w + b[0]) * 4) as usize..((y * w + b[2]) * 4) as usize].iter().copied()).collect();
                // The name tells one content from another, so Ply never meets a half-written picture.
                let image = format!("textures/{}-{:016x}.png", key.replace(':', "-"), print(&cut, cw));
                let file = dir.join(&image);
                if !file.exists() { io::atomic_output(&file, |f| std::io::Write::write_all(f, &io::png(cw, ch, &cut, true))).map_err(|e| e.to_string())?; }
                assets.push(Asset { id: key, name, image, x: b[0], y: b[1], width: cw, height: ch, visible, joint: joints[i], parent: parent.map(|p| keys[p].clone()) });
            }
            let keep: Vec<String> = assets.iter().map(|a| a.image.clone()).collect();
            let m = Manifest { schema: "ply.smock.assets", version: 1, canvas: Canvas { width: w, height: h }, source_project: Some(path), assets };
            let text = serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?;
            let file = dir.join("manifest.json");
            let old = std::fs::read(&file).ok();
            if old.as_deref() != Some(&text[..]) { io::atomic_output(&file, |f| std::io::Write::write_all(f, &text)).map_err(|e| e.to_string())?; }
            tidy(&dir, old.as_deref(), &keep);
            Ok(Sent { parts: n, open: in_use(&dir), dir })
        })()));
    }
    pub(super) fn sent(&mut self, r: Result<Sent, String>) {
        match r {
            Ok(s) => {
                let text = if s.parts == 1 { format!("1 {}", tr("part sent to Ply")) } else { format!("{} {}", s.parts, tr("parts sent to Ply")) };
                if s.open { self.say(tr("Updated in Ply")); return; }
                let file = s.dir.join("manifest.json");
                match open_ply(&file) { true => self.say(format!("{text}. {}", tr("Opening it"))), false => self.toast(format!("{text}. {}", tr("Ply was not found here: open this folder in it")), false, Some((tr("Show in folder"), Act::Reveal(file)))) }
            }
            Err(e) => self.fail(format!("{}: {e}", tr("Could not send it to Ply"))),
        }
    }
    /// Joints for layers that were drawn apart from the start, or that lost theirs: where they meet the others.
    pub fn find_joints(&mut self) {
        self.settle_down();
        let (units, _) = self.units();
        if units.len() < 2 { self.say(tr("Cut the drawing into parts first")); return; }
        self.link_units(units);
    }

    /// The layers as parts, from the back to the front. Also says whether a background was left out.
    fn units(&self) -> (Vec<Unit>, bool) {
        let s = &self.engine.state;
        let mut out: Vec<Unit> = vec![];
        let mut ground = false;
        for (i, l) in s.layers.iter().enumerate() {
            if l.mask_of.is_some() || l.clip || l.adjustment().is_some() || l.blend != Blend::Normal || l.is_blank() { continue; }
            let g = l.group.and_then(|g| s.group(g));
            if g.is_some_and(|g| !g.visible || g.opacity <= 0.0) { continue; }
            if !seen(s, l) && !s.is_part(l.id) { continue; }
            let mut own = vec![l.id];
            own.extend(s.layers[i + 1..].iter().take_while(|x| x.mask_of.is_some() || x.clip).map(|x| x.id));
            // A group holds the pieces of one part, unless they are parts themselves.
            if let Some(g) = g && !s.layers.iter().any(|x| x.group == Some(g.id) && s.is_part(x.id)) {
                let key = format!("group:{}", g.id);
                if out.last().is_none_or(|u| u.key != key) { out.push(Unit { key, name: g.name.clone(), layers: s.layers.iter().filter(|x| x.group == Some(g.id)).map(|x| x.id).collect(), joint: None, parent: None, visible: true }); }
                continue;
            }
            out.push(Unit { key: format!("layer:{}", l.id), name: l.name.clone(), layers: own, joint: l.joint.map(Vec2::from), parent: None, visible: seen(s, l) });
        }
        if out.len() > 1 { out.retain(|u| { let back = !s.is_part(u.layers[0]) && s.index(u.layers[0]).is_some_and(|i| self.covers(&s.layers[i])); ground |= back; !back }); }
        for i in 0..out.len() {
            let Some(p) = s.parent(out[i].layers[0]) else { continue };
            out[i].parent = out.iter().position(|u| u.layers.contains(&p)).filter(|p| *p != i);
        }
        (out, ground)
    }
    /// A layer that fills the whole picture is a background, not a part.
    pub(super) fn covers(&self, l: &Layer) -> bool { use crate::engine::pool::Cel; if l.cels.iter().any(|c| c.is_empty()) { return false; } l.cels.iter().all(|c| matches!(c, Cel::Solid(v) if v[3] > 250)) || self.engine.layer_pixels(l).chunks_exact(4).filter(|p| p[3] < 250).count() * 200 < (self.engine.state.w * self.engine.state.h) as usize }

    /// What a part looks like alone: its masks, what is clipped to it, and whatever shades or colours the
    /// whole drawing from above.
    fn unit_picture(&mut self, u: &Unit) -> Vec<u8> {
        let s = &self.engine.state;
        let top = u.layers.iter().filter_map(|id| s.index(*id)).max().unwrap_or(0);
        let mut all: Vec<Rc<Layer>> = s.layers.iter().filter(|l| u.layers.contains(&l.id)).cloned().collect();
        let mut from = None;
        for l in &s.layers[top + 1..] {
            let on = l.mask_of.is_none() && seen_or_adjusts(s, l) && (l.adjustment().is_some() || l.blend != Blend::Normal && !l.clip);
            if on { let mut l = l.clone(); if l.adjustment().is_none() { Rc::make_mut(&mut l).clip = true; } from = Some(l.id); all.push(l); }
            else if l.mask_of.is_some() && l.mask_of == from { all.push(l.clone()); }
        }
        let g = s.layers.iter().find(|l| l.id == u.layers[0]).and_then(|l| l.group).and_then(|g| s.group(g)).map_or(1.0, |g| g.opacity);
        if !u.visible { let l = Rc::make_mut(&mut all[0]); l.visible = true; }
        let mut px = if all.len() == 1 && all[0].opacity >= 1.0 { self.engine.layer_pixels(&all[0]) } else { self.look_of(all) };
        if g < 1.0 { for p in px.chunks_exact_mut(4) { p[3] = (p[3] as f32 * g + 0.5) as u8; } }
        px
    }

    /// Finds the joints that are missing and ties every part to one it touches. The drawing remembers them.
    fn link_units(&mut self, mut u: Vec<Unit>) -> Vec<Unit> {
        let n = u.len();
        let loose: Vec<usize> = (0..n).filter(|i| u[*i].parent.is_none()).collect();
        let (w, h) = (self.engine.state.w, self.engine.state.h);
        let k = (w.max(h) as f32 / 560.0).max(1.0);
        let mut small: Vec<(usize, usize, Vec<u8>, usize)> = vec![];
        if loose.len() > 1 || u.iter().any(|u| u.joint.is_none()) {
            for x in &u { let px = self.unit_picture(x); let (a, b, p) = if k > 1.0 { io::shrink(w, h, px, 560) } else { (w, h, px) }; let area = p.chunks_exact(4).filter(|p| p[3] > 100).count(); small.push((a as usize, b as usize, p, area)); }
        }
        if loose.len() > 1 {
            let under = |u: &[Unit], i: usize, root: usize| { let mut at = Some(i); for _ in 0..=n { match at { Some(a) if a == root => return true, Some(a) => at = u[a].parent, None => return false } } false };
            let touch = |a: usize, b: usize| { let (w, h, p, _) = &small[a]; let m: Vec<u8> = p.chunks_exact(4).map(|p| p[3]).collect(); meet(p, &m, &small[b].2, *w, *h) };
            let hangs: Vec<usize> = (0..n).map(|r| (0..n).filter(|i| *i != r && under(&u, *i, r)).count()).collect();
            // The one most others hang on; without any, the one that touches most, and then the largest.
            let degree = |i: usize| if hangs.iter().any(|h| *h > 0) { 0 } else { (0..n).filter(|j| *j != i && touch(i, *j).is_some()).count() };
            let root = loose.iter().copied().filter(|i| u[*i].visible).max_by_key(|i| (hangs[*i], degree(*i), small[*i].3)).unwrap_or(loose[0]);
            let mut todo: Vec<usize> = loose.into_iter().filter(|i| *i != root).collect();
            loop {
                let mut best: Option<(f32, usize, usize, Vec2)> = None;
                for i in &todo { for j in 0..n { if !under(&u, j, root) { continue; } if let Some((s, much)) = touch(*i, j) && best.is_none_or(|b| much > b.0) { best = Some((much, *i, j, s.at * k)); } } }
                let Some((_, i, j, at)) = best else { break };
                u[i].parent = Some(j);
                u[i].joint.get_or_insert(at);
                todo.retain(|t| *t != i);
            }
        }
        for i in 0..n {
            if u[i].joint.is_some() { continue; }
            let Some(b) = bulk(&small[i].2, small[i].0) else { continue };
            let mid = vec2(b[0] + b[2], b[1] + b[3]) * 0.5 * k;
            // A body turns about its hips: between the legs, if it has any.
            let low: Vec<Vec2> = u.iter().filter(|c| c.parent == Some(i)).filter_map(|c| c.joint).filter(|j| j.y > mid.y).collect();
            u[i].joint = Some(if u[i].parent.is_none() && !low.is_empty() { low.iter().sum::<Vec2>() / low.len() as f32 } else { mid });
        }
        let found: Vec<(u32, [f32; 2], Option<u32>)> = u.iter().filter(|x| x.key.starts_with("layer")).map(|x| (x.layers[0], x.joint.unwrap_or_default().to_array(), x.parent.map(|p| u[p].layers[0]))).collect();
        let s = &self.engine.state;
        if n > 1 && found.iter().any(|(id, j, p)| s.index(*id).is_some_and(|i| s.layers[i].joint != Some(*j) || s.parent(*id) != *p)) {
            self.engine.change("Find joints", |s| for (id, j, p) in found { if let Some(l) = s.edit(id) { l.joint = Some(j); l.parent = p; } });
        }
        u
    }
}
/// The box around nearly all of a picture; a few stray pixels far out do not stretch it. Left, top, right, bottom.
fn bulk(px: &[u8], w: usize) -> Option<[f32; 4]> {
    let (mut xs, mut ys) = (vec![0usize; w], vec![0usize; px.len() / 4 / w]);
    for (i, p) in px.chunks_exact(4).enumerate() { if p[3] > 60 { xs[i % w] += 1; ys[i / w] += 1; } }
    let all: usize = xs.iter().sum();
    if all == 0 { return None; }
    let ends = |v: &[usize]| { let few = all / 100; let mut n = 0; let a = v.iter().position(|c| { n += c; n > few }).unwrap_or(0); n = 0; let b = v.len() - v.iter().rev().position(|c| { n += c; n > few }).unwrap_or(0); (a as f32, b as f32) };
    let ((a, c), (b, d)) = (ends(&xs), ends(&ys));
    Some([a, b, c, d])
}
fn seen_or_adjusts(s: &State, l: &Layer) -> bool { if l.adjustment().is_some() { l.visible && l.opacity > 0.0 && l.group.and_then(|g| s.group(g)).is_none_or(|g| g.visible && g.opacity > 0.0) } else { seen(s, l) } }
fn print(px: &[u8], w: u32) -> u64 { use std::hash::{DefaultHasher, Hash, Hasher}; let mut h = DefaultHasher::new(); w.hash(&mut h); px.hash(&mut h); h.finish() }

/// Takes away pictures that the last version named and this one does not.
fn tidy(dir: &Path, old: Option<&[u8]>, keep: &[String]) {
    let Some(v) = old.and_then(|o| serde_json::from_slice::<serde_json::Value>(o).ok()) else { return };
    for a in v["assets"].as_array().into_iter().flatten() {
        let Some(i) = a["image"].as_str() else { continue };
        // Only files this app named itself, and only in their own folder.
        let Some(n) = i.strip_prefix("textures/").filter(|n| !n.contains(['/', '\\']) && (n.starts_with("layer-") || n.starts_with("group-")) && n.ends_with(".png")) else { continue };
        if keep.iter().all(|k| k != i) { let _ = std::fs::remove_file(dir.join("textures").join(n)); }
    }
}
/// Ply holds this file while it has the parts open.
fn in_use(dir: &Path) -> bool { std::fs::File::open(dir.join(".ply-open")).is_ok_and(|f| matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock))) }
/// Where Ply is installed, if it is.
pub fn find_ply() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("SMOCK_PLY") { return Some(PathBuf::from(p)).filter(|p| p.is_file()); }
    let exe = if cfg!(windows) { "ply.exe" } else { "ply" };
    let home = std::env::var_os(if cfg!(windows) { "LOCALAPPDATA" } else { "HOME" }).map(PathBuf::from);
    let own = home.map(|h| if cfg!(windows) { h.join("Programs").join("Ply").join(exe) } else { h.join(".local/bin").join(exe) });
    // Side by side, as when both were unpacked into one folder.
    let near = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join(exe)));
    own.into_iter().chain(near).find(|p| p.is_file())
}
fn open_ply(manifest: &Path) -> bool {
    let Some(p) = find_ply() else { return false };
    use std::process::{Command, Stdio};
    let Ok(mut c) = Command::new(p).arg(manifest).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false };
    // Somebody has to notice when it ends, or it stays in the list of processes.
    std::thread::spawn(move || { let _ = c.wait(); });
    true
}
