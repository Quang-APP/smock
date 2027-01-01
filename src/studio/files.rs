//! Opening, saving, exporting, and the emergency copy.
use super::*;
use crate::{desk::{self, Ask}, io, mesh::{UvState, glb, unwrap}};
use std::path::Path;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Export { pub dir: PathBuf, pub name: String, pub color: bool, pub orm: bool, pub normal: bool, pub glow: bool, pub glb: bool, pub svg: bool, pub scale: u32 }

/// Snapshot identity and revision, not the document that happens to be open when I/O finishes.
pub struct SaveRevision { identity: u64, edits: u64, board: Option<String>, link: Option<String>, meta: serde_json::Value }

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Extra { name: String, crisp: bool, model: Option<PathBuf>, export: Option<Export>, cam: Option<([f32; 3], f32, f32, f32)>, #[serde(default)] link: Option<String>, #[serde(default)] board: Option<refs::Kept>, #[serde(default)] guide: scene::Guide }

/// A copy that is written every minute, in case the computer gives up before the picture is saved.
pub struct Rescue { pub file: PathBuf, pub name: String, pub path: Option<PathBuf>, lock: Option<std::fs::File> }
impl Rescue {
    fn dir() -> PathBuf { desk::data().join("rescue") }
    fn new(name: &str, path: Option<&Path>) -> Option<Self> {
        let dir = Self::dir();
        std::fs::create_dir_all(&dir).ok()?;
        let id = format!("{}-{}", std::process::id(), SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()));
        let file = dir.join(format!("{id}.{}", crate::brand::EXT));
        // Held as long as the app runs: whoever can take the lock knows that this app is gone.
        let lock = std::fs::File::create(file.with_extension("lock")).ok()?;
        lock.try_lock().ok()?;
        std::fs::write(file.with_extension("json"), serde_json::to_vec(&(name, path)).unwrap()).ok()?;
        Some(Self { file, name: name.into(), path: path.map(Into::into), lock: Some(lock) })
    }
    pub fn left_over() -> Vec<Self> {
        let mut out = vec![];
        for e in std::fs::read_dir(Self::dir()).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().is_none_or(|e| e != "json") { continue; }
            let file = p.with_extension(crate::brand::EXT);
            let free = std::fs::File::open(p.with_extension("lock")).map_or(true, |f| f.try_lock().is_ok());
            if !free { continue; }
            let told: Option<(String, Option<PathBuf>)> = std::fs::read(&p).ok().and_then(|d| serde_json::from_slice(&d).ok());
            let r = Self { file, name: String::new(), path: None, lock: None };
            match told { Some((name, path)) if r.file.exists() => out.push(Self { name, path, ..r }), _ => r.remove() }
        }
        // The newest first.
        out.sort_by_key(|r| std::cmp::Reverse(std::fs::metadata(&r.file).and_then(|m| m.modified()).ok()));
        out
    }
    pub fn remove(self) { let Self { file, lock, .. } = self; drop(lock); for e in [crate::brand::EXT, "json", "lock", "part"] { let _ = std::fs::remove_file(file.with_extension(e)); } }
}

pub fn thumb_file(p: &Path) -> PathBuf { use std::hash::{DefaultHasher, Hash, Hasher}; let mut h = DefaultHasher::new(); p.hash(&mut h); desk::data().join("thumbs").join(format!("{:016x}.png", h.finish())) }

impl Studio {
    // ---- starting ----

    fn begin(&mut self, name: String, path: Option<PathBuf>, crisp: bool) {
        self.settle_down();
        if let Some(d) = self.doc.take() { if let Some(r) = d.rescue { r.remove(); } }
        let rescue = Rescue::new(&name, path.as_deref());
        let disk=path.as_ref().map(|p|(p.clone(),io::stamp(p).ok().flatten()));
        self.doc = Some(Doc { identity: io::new_id(), disk, name, path, saved: self.engine.edits, board: None, model: None, model_time: None, crisp, export: None, rescue, rescued: self.engine.edits, link: None });
        (self.shape, self.frame, self.pattern, self.armed) = (None, None, None, None);
        self.hand = hand::Hand::default();
        self.owners = None;
        self.thumbs.clear(); self.with = Default::default(); self.sheet.flip = false;
        self.dialog = None;
        (self.tracing, self.quick, self.block, self.guide) = (false, None, None, Default::default());
        // A picture that comes while the course is open, from Blender for example, puts the course away.
        if let Some(c) = self.class.take() { c.store.save(); }
        self.refs_begin();
        self.engine.mirror = Mirror::default();
        self.sheet = Sheet::default();
        self.sheet_area = None; self.space_area = None;
        self.view.no_model();
        self.link.stop();
        if crisp { self.set.kind = stock::PIXEL; self.tool = Tool::Brush; } else if self.set.kind == stock::PIXEL { self.set.kind = 0; }
        if self.tool == Tool::Move { self.tool = Tool::Brush; }
        self.swap_pattern();
    }
    pub fn new_picture(&mut self, w: u32, h: u32, crisp: bool, tiling: bool) {
        let max = self.gpu.max_size.min(16384);
        let mut s = State::new(w.clamp(1, max), h.clamp(1, max));
        s.tiling = tiling;
        s.add(tr("Paint"));
        self.engine.load(s);
        self.begin(tr("Untitled").into(), None, crisp);
    }
    /// Starts a picture for a model.
    pub fn new_for(&mut self, mesh: Mesh, path: Option<PathBuf>, side: u32, crisp: bool) {
        let mut s = State::new(side, side);
        let base = s.add(tr("Base"));
        // A model starts out in a light grey that takes any colour well.
        let grey = [201, 199, 195, 255];
        base.cels = Rc::new(vec![crate::engine::pool::Cel::Solid(grey); base.cels.len()]);
        s.add(tr("Paint"));
        let name = mesh.name.clone();
        s.mesh = Some(Rc::new(mesh));
        self.engine.load(s);
        self.begin(name, None, crisp);
        self.cam = Camera::fit(self.engine.state.mesh.as_ref().unwrap());
        self.set.pane = if self.set.pane == Pane::Picture { Pane::Both } else { self.set.pane };
        if let Some(d) = &mut self.doc { d.model_time = path.as_deref().and_then(changed); d.model = path; }
    }
    pub fn home(&mut self) {
        self.settle_down();
        if let Some(d) = self.doc.take() { if let Some(r) = d.rescue { r.remove(); } }
        self.link.stop();
        self.drop_board();
        self.engine.load(State::new(1, 1));
        self.view.no_model();
        self.thumbs.clear(); self.with = Default::default(); self.sheet.flip = false;
        self.rescues = Rescue::left_over();
    }

    /// Does it now, or asks first when something is not saved.
    pub fn next(&mut self, n: Next) { if self.dirty() { self.dialog = Some(Dialog::Unsaved(n)); } else { self.follow(n); } }
    pub fn follow(&mut self, n: Next) {
        self.dialog = None;
        match n {
            Next::Quit => self.quit = true,
            Next::Home => self.home(),
            Next::Open(p) => self.open(&p),
            Next::New { w, h, crisp, tiling } => self.new_picture(w, h, crisp, tiling),
            Next::Pick(w) => self.choose(w, None),
            Next::Link => self.start_link(),
            Next::Ply => self.send_to_ply(),
        }
    }

    // ---- opening ----

    pub fn choose(&mut self, want: Want, next: Option<Next>) {
        let pics = || (tr("Images").to_string(), vec!["png", "jpg", "jpeg", "webp", "gif"]);
        let own = || (format!("{} {}", crate::brand::NAME, tr("files")), vec![crate::brand::EXT]);
        let models = || (tr("Models").to_string(), vec!["glb", "gltf"]);
        let near = if want == Want::Board { refs::folder().or_else(|| self.set.boards.clone()) } else { None };
        let near = near.or_else(|| self.doc.as_ref().and_then(|d| d.path.as_ref().or(d.model.as_ref())).and_then(|p| p.parent()).map(Into::into)).or_else(|| self.set.recent.first().and_then(|r| r.path.parent()).map(Into::into));
        let (title, save, kinds) = match want {
            Want::Open => (tr("Open"), false, vec![(tr("All supported files").into(), [own().1, models().1, pics().1].concat()), own(), models(), pics()]),
            Want::Save => (tr("Save"), true, vec![own()]),
            Want::Folder => (tr("Export here"), true, vec![(tr("Images").into(), vec!["png"])]),
            Want::Picture => (tr("Add image"), false, vec![pics()]),
            Want::Sticker => (tr("Choose a sticker"), false, vec![pics()]),
            Want::Pattern => (tr("Choose a pattern"), false, vec![pics()]),
            Want::Model => (tr("Choose a model"), false, vec![models()]),
            Want::Board => (tr("Open a board"), false, vec![(tr("Boards").into(), vec![refs::EXT])]),
            Want::Addon => (tr("Save"), true, vec![("Blender".into(), vec!["zip"])]),
        };
        let name = self.doc.as_ref().map_or(String::new(), |d| if want == Want::Addon { String::new() } else if want == Want::Folder { format!("{}.png", d.name) } else { format!("{}.{}", d.name, crate::brand::EXT) });
        let name = if want == Want::Addon { "smock_link.zip".to_string() } else { name };
        let ask = Ask { title: title.into(), save, kinds, name, dir: near };
        let identity = self.doc.as_ref().map(|d| d.identity);
        let (tell, wake) = (self.tell.clone(), self.wake.clone());
        std::thread::spawn(move || { let p = desk::choose(&ask); let _ = tell.send(News::Chosen(want, p, next, identity)); wake(); });
    }
    pub(super) fn chosen(&mut self, want: Want, p: Option<PathBuf>, next: Option<Next>, identity: Option<u64>) {
        if want == Want::Save && identity != self.doc.as_ref().map(|d| d.identity) { return; }
        let Some(p) = p else { return };
        match want {
            Want::Open => self.open(&p),
            Want::Board => self.open_board(&p),
            Want::Model => if self.has_model() { self.new_model(&p) } else { self.open(&p) },
            Want::Save => { let p = if p.extension().is_some_and(|e| e == crate::brand::EXT) { p } else { p.with_extension(crate::brand::EXT) }; self.write(p, next); }
            Want::Addon => match std::fs::write(&p, crate::link::addon_file()) { Ok(()) => self.toast(tr("Saved. Drag it into Blender"), false, Some((tr("Show in folder"), Act::Reveal(p)))), Err(e) => self.fail(format!("{}: {e}", tr("Could not save"))) },
            Want::Folder => if let Some(Dialog::Export(mut e)) = self.dialog.take() { if let Some(d) = p.parent() { e.dir = d.into(); } if let Some(n) = p.file_stem() { e.name = n.to_string_lossy().into_owned(); } self.spare_model(&mut e); self.dialog = Some(Dialog::Export(e)); }
            Want::Picture | Want::Sticker | Want::Pattern => match std::fs::read(&p).map_err(|e| e.to_string()).and_then(|d| self.picture_of(&p, &d)) {
                Ok(pic) => match want { Want::Picture => self.paste(&pic.name.clone(), pic.w, pic.h, &pic.px), w => self.keep_picture(pic, w == Want::Sticker) },
                Err(e) => self.fail(tr_err(e)),
            },
        }
    }
    pub fn open(&mut self, p: &Path) {
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let r = match ext.as_str() {
            "glb" | "gltf" => glb::load(p).map(|m| self.ask_texture(m, Some(p.into()))),
            refs::EXT => { self.open_board(p); Ok(()) }
            "png" | "jpg" | "jpeg" | "webp" | "gif" => std::fs::read(p).map_err(|e| e.to_string()).and_then(|d| self.picture_of(p, &d)).map(|pic| {
                let crisp = pic.w.max(pic.h) <= 256;
                let mut s = State::new(pic.w, pic.h);
                s.add(tr("Paint"));
                self.engine.load(s);
                let cels = Rc::new(self.engine.cels_from(&pic.px));
                self.engine.state.layer_mut().unwrap().cels = cels;
                self.begin(pic.name.clone(), None, crisp);
            }),
            _ => self.load(p),
        };
        if let Err(e) = r {
            if !p.exists() { self.set.recent.retain(|r| r.path != p); }
            self.fail(format!("{} {}: {}", tr("Could not open"), p.file_name().unwrap_or_default().to_string_lossy(), tr_err(e)));
        }
    }
    fn load(&mut self, p: &Path) -> Result<(), String> {
        let (s, extra, trace) = io::read(p, &self.engine.pool)?;
        if s.w > self.gpu.max_size || s.h > self.gpu.max_size { return Err(tr("the image is too large for this graphics card").into()); }
        self.engine.load(s);
        let x: Extra = serde_json::from_value(extra).unwrap_or_default();
        let name = p.file_stem().map_or(x.name, |n| n.to_string_lossy().into_owned());
        let mine = self.refs.waiting;
        self.begin(name.clone(), Some(p.into()), x.crisp);
        self.recall_trace(trace);
        self.guide = x.guide;
        let board = x.board.as_ref().map(|b| b.id.clone());
        if let Some(b) = x.board && !mine { self.recall(b); }
        if let Some(d) = &mut self.doc { d.board = board; }
        self.redraw_kinds();
        self.engine.edits += 1;
        self.set.seen(p, &name, x.link.clone());
        let time = x.model.as_deref().and_then(changed);
        // The model may have been changed in Blender while this was closed.
        let newer = match (&time, std::fs::metadata(p).and_then(|m| m.modified()).ok()) { (Some(a), Some(b)) => *a > b, _ => false };
        if let Some(m) = &self.engine.state.mesh { self.cam = x.cam.map_or_else(|| Camera::fit(m), |(t, yaw, pitch, dist)| Camera { target: t.into(), yaw, pitch, dist, ..Camera::default() }); }
        if let Some(d) = &mut self.doc { (d.saved, d.rescued, d.model, d.export, d.model_time, d.link) = (self.engine.edits, self.engine.edits, x.model.clone(), x.export, time, x.link); }
        if newer && let Some(m) = x.model { self.new_model(&m); }
        Ok(())
    }
    /// Shapes and stickers are not stored as pixels: draw them.
    fn redraw_kinds(&mut self) {
        for (i, id) in self.engine.state.layers.iter().map(|l| l.id).enumerate().collect::<Vec<_>>() {
            match self.engine.state.layers[i].kind.clone() {
                Kind::Paint | Kind::Adjustment(_) => {}
                Kind::Vector(v) => { let mut c = (*self.engine.state.layers[i].cels).clone(); crate::vector::raster(&self.engine.pool, &self.engine.state, &v, &mut c, None); self.engine.state.edit(id).unwrap().cels = Rc::new(c); }
                Kind::Sticker(_) => self.engine.draw_sticker(id),
            }
        }
    }
    pub fn restore(&mut self, i: usize) {
        if i >= self.rescues.len() { return; }
        let r = self.rescues.remove(i);
        match self.load(&r.file) {
            Ok(()) => {
                self.set.recent.retain(|x| x.path != r.file);
                if let Some(d) = &mut self.doc { d.name = r.name.clone(); d.path = r.path.clone(); d.saved = u64::MAX; d.rescued = u64::MAX; }
                r.remove();
                self.say(tr("Your work is back. Save it to keep it"));
            }
            Err(e) => { self.fail(format!("{}: {}", tr("Could not restore it"), tr_err(e))); self.rescues.insert(i, r); }
        }
    }
    pub fn forget(&mut self, i: usize) { if i < self.rescues.len() { self.rescues.remove(i).remove(); } }

    fn ask_texture(&mut self, mesh: Mesh, path: Option<PathBuf>) {
        let state = mesh.uv_state();
        self.dialog = Some(Dialog::Texture { unwrap: state != UvState::Good, state, mesh: Rc::new(mesh), path, side: 1024, crisp: false });
    }
    pub fn start_model(&mut self, mesh: Rc<Mesh>, path: Option<PathBuf>, side: u32, crisp: bool, unfold: bool) {
        let m = if unfold { unwrap::unwrap(&mesh) } else { (*mesh).clone() };
        self.new_for(m, path, side, crisp);
    }
    /// The file of the model was written again: takes the new shape and keeps the paint.
    pub fn new_model(&mut self, p: &Path) {
        match glb::load(p) {
            Ok(m) => { if let Some(d) = &mut self.doc { d.model = Some(p.into()); d.model_time = changed(p); } self.adopt(m); self.say(tr("Model updated, paint kept")); }
            // Blender may still be writing it; the next look will tell.
            Err(e) => self.fail(format!("{}: {}", tr("Could not read the model"), tr_err(e))),
        }
    }
    /// A changed model in place of the old one.
    pub fn adopt(&mut self, m: Mesh) {
        let Some(old) = self.engine.state.mesh.clone() else { return };
        if m.same(&old) { return; }
        let m = if m.uv_state() == UvState::Good { m } else if m.len() == old.len() && m.pos.len() == old.pos.len() { m.with_uv((*old.uv).clone()) } else { unwrap::patch(&m).unwrap_or_else(|| unwrap::unwrap(&m)) };
        self.replace_mesh(m, "Update model");
    }

    /// Files dropped on the window.
    pub fn dropped(&mut self, files: Vec<PathBuf>, at: Option<Vec2>) {
        for p in files {
            let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let pic = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif");
            if ext == refs::EXT { self.open_board(&p); continue; }
            if pic && self.doc.is_some() {
                match std::fs::read(&p).map_err(|e| e.to_string()).and_then(|d| self.picture_of(&p, &d)) {
                    // On the model it becomes a sticker right there; on the flat picture a layer.
                    Ok(pic) => if let Some(at) = at && self.over_space(at) { self.arm(pic); self.put_sticker(at); } else { self.paste(&pic.name.clone(), pic.w, pic.h, &pic.px); },
                    Err(e) => self.fail(tr_err(e)),
                }
            } else if matches!(ext.as_str(), "glb" | "gltf") && self.has_model() && self.doc.as_ref().is_some_and(|d| d.model.as_deref().is_none_or(|m| m == p || m.file_name() == p.file_name())) { self.new_model(&p); }
            else { self.next(Next::Open(p)); }
        }
    }

    // ---- saving ----

    pub fn save(&mut self, next: Option<Next>) { if self.saving { self.say(tr("Save in progress")); if let Some(n)=next { self.dialog=Some(Dialog::Unsaved(n)); } return; } match self.doc.as_ref().map(|d| d.path.clone()) { None => {} Some(Some(p)) => self.write(p, next), Some(None) => self.choose(Want::Save, next) } }
    fn document_meta(&self)->serde_json::Value {
        let d=self.doc.as_ref().unwrap(); let c=&self.cam;
        let x=Extra{name:d.name.clone(),crisp:d.crisp,model:d.model.clone(),export:d.export.clone(),cam:self.has_model().then_some((c.target.into(),c.yaw,c.pitch,c.dist)),link:d.link.clone(),board:self.refs.keep(),guide:self.guide};
        serde_json::to_value(x).unwrap()
    }
    fn packed(&mut self) -> io::Packed {
        self.engine.settle(); let meta=self.document_meta();
        io::gather(&self.engine.state, &mut self.kept, meta)
    }
    fn write(&mut self, p: PathBuf, next: Option<Next>) {
        if self.saving { self.say(tr("Save in progress")); if let Some(n)=next { self.dialog=Some(Dialog::Unsaved(n)); } return; }
        if self.doc.is_none() { return; }
        self.settle_down();
        let d = self.doc.as_ref().unwrap();
        let expected = match &d.disk {Some((old,stamp)) if io::same_destination(old,&p)=>stamp.clone(),_=>match io::stamp(&p){Ok(stamp)=>stamp,Err(e)=>{self.fail(format!("{}: {e}",tr("Could not save")));return;}}};
        let data=self.packed();let d=self.doc.as_ref().unwrap();
        let revision = SaveRevision { identity: d.identity, edits: self.engine.edits, board: self.refs.name(), link: d.link.clone(), meta:self.document_meta() };
        let thumb = self.thumbnail(320);
        self.saving = true;
        let (tell, wake) = (self.tell.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let r = io::write_manual(&p, &data,expected);
            if r.is_ok() && let Some((w, h, px)) = thumb { let f = thumb_file(&p); let _ = f.parent().map(std::fs::create_dir_all); let _=io::atomic_output(&f,|f|std::io::Write::write_all(f,&io::png(w,h,&px,true))); }
            let _ = tell.send(News::Saved(r, p, revision, next));
            wake();
        });
    }
    pub(super) fn saved(&mut self, r: Result<io::FileStamp, String>, p: PathBuf, revision: SaveRevision, next: Option<Next>) {
        self.saving = false;
        let active = self.doc.as_ref().is_some_and(|d| d.identity == revision.identity);
        let disk=match r {Ok(disk)=>disk,Err(e)=>{self.fail(format!("{}: {e}",tr("Could not save")));if active && let Some(n)=next {self.dialog=Some(Dialog::Unsaved(n));}return;}};
        let name = p.file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        self.set.seen(&p, &name, revision.link);
        if !active { return; }
        let exact=self.engine.edits==revision.edits && self.refs.name()==revision.board && self.document_meta()==revision.meta && !self.engine.lifted();
        let saved_revision=if !exact && self.engine.edits==revision.edits && self.refs.name()==revision.board {u64::MAX}else{revision.edits};
        if let Some(d) = &mut self.doc { d.name = name; d.disk=Some((p.clone(),Some(disk))); d.path = Some(p); d.saved = saved_revision; d.board = revision.board; }
        match next { Some(n) if exact=>self.follow(n),Some(n)=>self.dialog=Some(Dialog::Unsaved(n)),None=>self.say(tr("Saved")) }
    }
    /// A small picture for the list of recent files.
    fn thumbnail(&mut self, side: u32) -> Option<(u32, u32, Vec<u8>)> {
        if self.has_model() && let Some(t) = self.view.space_picture() {
            let (w, h) = (t.width(), t.height());
            let mut px = self.gpu.read(t, 0, 0, 0, 0, w, h);
            if matches!(t.format(), wgpu::TextureFormat::Bgra8Unorm) { for p in px.chunks_exact_mut(4) { p.swap(0, 2); } }
            for p in px.chunks_exact_mut(4) { p[3] = 255; }
            // The middle, as wide as it is high.
            let s = w.min(h);
            let (x0, y0) = ((w - s) / 2, (h - s) / 2);
            let cut: Vec<u8> = (y0..y0 + s).flat_map(|y| px[((y * w + x0) * 4) as usize..((y * w + x0 + s) * 4) as usize].iter().copied()).collect();
            return Some(io::thumb(s, s, &cut, side));
        }
        let (w, h) = (self.engine.state.w, self.engine.state.h);
        let px = self.engine.picture();
        let (tw, th, px) = io::thumb(w, h, &px, side);
        let k = (side / tw.max(th)).clamp(1, 16);
        Some(io::enlarge(tw, th, &px, k))
    }

    // ---- exporting ----

    pub fn ask_export(&mut self) {
        self.settle_down();
        let Some(d) = &self.doc else { return };
        let mats = self.engine.state.layers.iter().filter(|l| l.visible && l.mat.on).map(|l| l.mat).collect::<Vec<_>>();
        let model = self.has_model();
        let e = d.export.clone().unwrap_or_else(|| Export {
            dir: d.model.as_ref().or(d.path.as_ref()).and_then(|p| p.parent()).map(Into::into).unwrap_or_else(|| dirs()), name: d.name.clone(), color: true,
            orm: !mats.is_empty(), normal: mats.iter().any(|m| m.bump > 0.0 || m.raise != 0.0), glow: mats.iter().any(|m| m.glow > 0.0), glb: model, svg: false, scale: 1,
        });
        let mut e = e;
        self.spare_model(&mut e);
        self.dialog = Some(Dialog::Export(e));
    }
    /// The model as it came from Blender is never written over.
    fn spare_model(&self, e: &mut Export) {
        let Some(m) = self.doc.as_ref().and_then(|d| d.model.as_ref()) else { return };
        let to = e.dir.join(format!("{}.glb", e.name));
        if to == *m || to.canonicalize().is_ok_and(|a| m.canonicalize().is_ok_and(|b| a == b)) { e.name += "_painted"; }
    }
    /// Once more what was exported last, without questions.
    pub fn export_again(&mut self) { match self.doc.as_ref().and_then(|d| d.export.clone()) { Some(e) => self.export(e), None => self.ask_export() } }
    pub fn export(&mut self, mut e: Export) {
        if self.jobs.iter().any(|j| j.what == "Exporting") { self.say(tr("Export in progress")); return; }
        let (w,h)=(self.engine.state.w,self.engine.state.h);
        if io::export_dimensions(w,h,e.scale).is_none() { self.dialog=Some(Dialog::Export(e)); self.fail(tr("Export scale is too large for memory")); return; }
        self.settle_down();
        if e.svg && self.engine.state.has_visible_adjustments() {
            // Never silently export a visibly different editable SVG, even
            // when Ctrl+E is repeating an older export preset.
            e.svg = false;
            self.dialog = Some(Dialog::Export(e));
            self.say(tr("Turn off adjustment layers to export editable SVG, or export PNG."));
            return;
        }
        if e.glb { self.spare_model(&mut e); }
        let base=e.dir.join(&e.name);let file=|end:&str|{let mut p=base.as_os_str().to_os_string();p.push(end);PathBuf::from(p)};
        let mut expected=std::collections::HashMap::new();for (on,suffix) in [(e.color,".png"),(e.orm,"_orm.png"),(e.normal,"_normal.png"),(e.glow,"_glow.png"),(e.glb,".glb"),(e.svg,".svg")] {if on{let p=file(suffix);match io::stamp(&p){Ok(d)=>{expected.insert(p,d);},Err(err)=>{self.fail(format!("{}: {err}",tr("Could not export")));return;}}}}
        self.dialog = None;
        if let Some(d) = &mut self.doc { d.export = Some(e.clone()); }
        let (w, h) = (self.engine.state.w, self.engine.state.h);
        let maps = self.maps(e.orm || e.normal || e.glow || e.glb);
        let mesh = self.engine.state.mesh.as_ref().map(|m| (**m).clone());
        let svg = e.svg.then(|| svg_layers(&self.engine));
        self.job("Exporting", move |p| {
            let go = || -> Result<PathBuf, String> {
                std::fs::create_dir_all(&e.dir).map_err(|e| e.to_string())?;
                let base = e.dir.join(&e.name);
                let file=|end:&str|{let mut p=base.as_os_str().to_os_string();p.push(end);PathBuf::from(p)};
                let put=|p:&Path,d:&[u8]|->Result<(),String>{let expected=expected.get(p).ok_or_else(||"unexpected export destination".to_string())?.clone();io::atomic_output_expected(p,expected,|f|std::io::Write::write_all(f,d)).map_err(|e|e.to_string())};
                let clear = maps.color.chunks_exact(4).any(|p| p[3] < 255);
                let png = |px: &[u8], alpha: bool| io::png_scaled(w,h,px,alpha,e.scale);
                let mut first = None;
                if e.color { let f = file(".png"); put(&f, &png(&maps.color, clear || mesh.is_none())?)?; first = Some(f); }
                p(0.3);
                if e.orm && let Some(o) = &maps.orm { let f = file("_orm.png"); put(&f, &png(o, false)?)?; first.get_or_insert(f); }
                if e.normal && let Some(o) = &maps.normal { let f = file("_normal.png"); put(&f, &png(o, false)?)?; first.get_or_insert(f); }
                if e.glow && let Some(o) = &maps.glow { let f = file("_glow.png"); put(&f, &png(o, false)?)?; first.get_or_insert(f); }
                p(0.7);
                if e.glb && let Some(m) = &mesh {
                    let one = |px: &[u8], a| io::png(w, h, px, a);
                    let g = glb::save(m, &glb::Maps { color: one(&maps.color, clear), orm: maps.orm.as_ref().map(|o| one(o, false)), normal: maps.normal.as_ref().map(|o| one(o, false)), glow: maps.glow.as_ref().map(|o| one(o, false)), clear })?;
                    let f = file(".glb");
                    put(&f, &g)?;
                    first.get_or_insert(f);
                }
                if let Some(s) = svg { let f = file(".svg"); put(&f, s.as_bytes())?; first.get_or_insert(f); }
                first.ok_or_else(|| "nothing was selected".into())
            };
            News::Exported(go())
        });
    }
    /// All the pictures a game needs, as pixels.
    pub fn maps(&mut self, all: bool) -> Raw {
        // What goes out is the whole picture, also while one layer is looked at alone.
        self.engine.peek = None;
        let color = self.engine.picture();
        let (w, h) = (self.engine.state.w, self.engine.state.h);
        self.engine.update();
        let mut r = Raw { color, orm: None, normal: None, glow: None };
        if !all || !self.engine.comp.full() { return r; }
        let mat = self.gpu.read(&self.engine.comp.mat, 0, 0, 0, 0, w, h);
        let mats: Vec<Material> = self.engine.state.layers.iter().filter(|l| l.visible && l.mat.on).map(|l| l.mat).collect();
        if !mats.is_empty() { r.orm = Some(mat.chunks_exact(4).flat_map(|p| [255, p[1], p[2], 255]).collect()); }
        if mats.iter().any(|m| m.bump > 0.0 || m.raise != 0.0) { let t = self.engine.comp.normals(&self.engine.pipes, 0, 0, w, h); r.normal = Some(self.gpu.read(&t, 0, 0, 0, 0, w, h)); }
        if mats.iter().any(|m| m.glow > 0.0) { r.glow = Some(mat.chunks_exact(4).zip(r.color.chunks_exact(4)).flat_map(|(m, c)| { let k = m[3] as u32; [(c[0] as u32 * k / 255) as u8, (c[1] as u32 * k / 255) as u8, (c[2] as u32 * k / 255) as u8, 255] }).collect()); }
        r
    }

    // ---- now and then ----

    pub(super) fn files_tick(&mut self) {
        if self.watch.elapsed().as_secs_f32() < 0.9 { return; }
        self.watch = Instant::now();
        self.refs_tick();
        // The model's file was written again?
        if let Some(d) = &self.doc && let Some(p) = d.model.clone() && d.link.is_none() && let Some(t) = changed(&p) && Some(t) != d.model_time && t.elapsed().is_ok_and(|e| e.as_millis() > 300) && self.dialog.is_none() && !self.engine.lifted() { self.new_model(&p); }
        let edits = self.engine.edits;
        let due = self.doc.as_ref().is_some_and(|d| d.rescued != edits && d.saved != edits && d.rescue.is_some());
        if due && !self.engine.lifted() && !self.engine.stroking() && self.hand.quiet() && self.rescue_due() {
            let data = self.packed();
            let Some(d) = &mut self.doc else { return };
            let file = d.rescue.as_ref().unwrap().file.clone();
            d.rescued = edits;
            let (tell, wake) = (self.tell.clone(), self.wake.clone());
            std::thread::spawn(move || { let ok = io::write(&file, &data).is_ok(); if ok { let _ = tell.send(News::Rescued(edits)); } wake(); });
        }
    }
    fn rescue_due(&mut self) -> bool {
        let every = std::env::var("SMOCK_RESCUE").ok().and_then(|v| v.parse().ok()).unwrap_or(45.0f32);
        if self.hand.rescued.elapsed().as_secs_f32() < every { return false; }
        self.hand.rescued = Instant::now();
        true
    }
}
pub struct Raw { pub color: Vec<u8>, pub orm: Option<Vec<u8>>, pub normal: Option<Vec<u8>>, pub glow: Option<Vec<u8>> }

fn changed(p: &Path) -> Option<SystemTime> { std::fs::metadata(p).and_then(|m| m.modified()).ok() }
fn dirs() -> PathBuf { std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default() }
/// Some reasons come from below in English; the ones we know are said in the person's language.
pub(super) fn tr_err(e: String) -> String {
    const KNOWN: [&str; 4] = ["the file is damaged", "the file was made by a newer version", "this image can't be read. PNG, JPEG, WebP and GIF work", "there is no model in this file"];
    KNOWN.iter().find(|k| ***k == *e).map_or(e.clone(), |k| tr(k).into())
}

/// The SVG export still contains editable vector shapes. Only painted masks
/// need raster data, embedded as alpha PNGs; group opacity stays on the group.
fn svg_layers(e: &crate::engine::Engine) -> String {
    let s = &e.state;
    let (w, h) = (s.w, s.h);
    if s.groups.is_empty() && !s.layers.iter().any(|l| l.mask_of.is_some()) {
        let l: Vec<(&str, f32, &[crate::vector::Shape])> = s.layers.iter().filter(|l| l.visible).filter_map(|l| if let Kind::Vector(v) = &l.kind { Some((l.name.as_str(), l.opacity, v.as_slice())) } else { None }).collect();
        return crate::vector::svg(w, h, &l);
    }
    let mut o = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#);
    let escape = |name: &str| name.chars().filter(|c| !c.is_control()).map(|c| match c { '&' => "&amp;".to_string(), '<' => "&lt;".into(), '>' => "&gt;".into(), '"' => "&quot;".into(), c => c.to_string() }).collect::<String>();
    let mut last = None;
    let mut opened = false;
    for l in &s.layers {
        if l.mask_of.is_some() { continue; }
        if l.group != last {
            if opened { o += "</g>\n"; opened = false; }
            last = l.group;
            if let Some(g) = last.and_then(|id| s.group(id)) && g.visible {
                o += &format!(r#"<g id="{}" opacity="{}">"#, escape(&g.name), g.opacity);
                opened = true;
            }
        }
        if !l.visible || l.group.is_some_and(|id| s.group(id).is_some_and(|g| !g.visible)) { continue; }
        let Kind::Vector(shapes) = &l.kind else { continue; };
        let mask = s.mask_for(l.id).and_then(|id| s.index(id)).map(|i| &s.layers[i]).filter(|m| m.visible && m.opacity > 0.0);
        let mask_attr = if let Some(m) = mask {
            let mut px = e.layer_pixels(m);
            for p in px.chunks_exact_mut(4) {
                let lum = (0.3*p[0] as f32 + 0.59*p[1] as f32 + 0.11*p[2] as f32) / 255.0;
                p[3] = (255.0 - p[3] as f32 * (1.0 - lum) * m.opacity).round().clamp(0.0,255.0) as u8;
                p[..3].fill(255);
            }
            let data = base64_svg(&crate::io::png(w,h,&px,true));
            let id = m.id;
            o += &format!(r#"<defs><mask id="smock-mask-{id}" maskUnits="userSpaceOnUse" x="0" y="0" width="{w}" height="{h}" style="mask-type:alpha"><image width="{w}" height="{h}" xlink:href="data:image/png;base64,{data}"/></mask></defs>"#);
            format!(r#" mask="url(#smock-mask-{id})""#)
        } else { String::new() };
        o += &format!(r#"<g id="{}" opacity="{}"{}>"#, escape(&l.name), l.opacity, mask_attr);
        for shape in shapes.iter() { o += &shape.svg(); o += "\n"; }
        o += "</g>\n";
    }
    if opened { o += "</g>\n"; }
    o + "</svg>\n"
}
fn base64_svg(bytes: &[u8]) -> String {
    const A: &[u8;64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3)*4);
    for b in bytes.chunks(3) {
        let n = (b[0] as u32)<<16 | (b.get(1).copied().unwrap_or(0) as u32)<<8 | b.get(2).copied().unwrap_or(0) as u32;
        out.push(A[(n>>18) as usize] as char);
        out.push(A[((n>>12)&63) as usize] as char);
        out.push(if b.len()>1 { A[((n>>6)&63) as usize] as char } else { '=' });
        out.push(if b.len()>2 { A[(n&63) as usize] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod layer_svg_tests {
    use super::*;
    use crate::{engine::{Engine,doc::State,pool::Cel},gpu::Gpu,vector::{Geo,Shape}};
    #[test]
    fn base64_data() {
        assert_eq!(base64_svg(b""),"");
        assert_eq!(base64_svg(b"f"),"Zg==");
        assert_eq!(base64_svg(b"fo"),"Zm8=");
        assert_eq!(base64_svg(b"foo"),"Zm9v");
        assert_eq!(base64_svg(b"foobar"),"Zm9vYmFy");
    }
    #[test]
    fn svg_preserves_group_and_mask() {
        let gpu=match Gpu::new(Gpu::instance(Gpu::ways()[0]),None) {
            Ok(g)=>g,
            Err(e) if std::env::var_os("SMOCK_REQUIRE_GPU_TESTS").is_none()=>{eprintln!("GPU not available: {e}");return},
            Err(e)=>panic!("GPU required: {e}"),
        };
        let mut e=Engine::new(gpu,8,8);
        let layer=e.state.add("shape & more").id;
        let mut shape=Shape::new(Geo::Rect{round:0.0},Some([1.0,0.0,0.0]),None,0.0);
        shape.c=[4.0,4.0];shape.half=[3.0,3.0];
        e.state.edit(layer).unwrap().kind=Kind::Vector(Rc::new(vec![shape]));
        let group=e.state.new_group(layer,"sample").unwrap();
        e.state.group_mut(group).unwrap().opacity=0.4;
        let mask=e.state.add_mask(layer,"mask").unwrap();
        e.state.edit(mask).unwrap().cels=Rc::new(vec![Cel::Solid([0,0,0,128])]);
        let svg=svg_layers(&e);
        assert!(svg.contains("id=\"sample\" opacity=\"0.4\""));
        assert!(svg.contains("shape &amp; more"));
        assert!(svg.contains("data:image/png;base64,iVBOR"));
        assert!(svg.contains(&format!("mask=\"url(#smock-mask-{mask})\"")));
        e.state.edit(mask).unwrap().visible=false;
        assert!(!svg_layers(&e).contains("smock-mask"));
        e.state.group_mut(group).unwrap().visible=false;
        assert!(!svg_layers(&e).contains("shape &amp; more"));
        let _=State::new(1,1);
    }
}

#[cfg(test)]
mod revision_tests{
    use super::*;
    fn doc(id:u64)->Doc{Doc{identity:id,disk:None,name:"Current".into(),path:None,saved:0,board:None,model:None,model_time:None,crisp:false,export:None,rescue:None,rescued:0,link:None}}
    #[test] fn stale_save_completion_cannot_redirect_document_or_close_new_edits(){
        let gpu=match Gpu::new(Gpu::instance(Gpu::ways()[0]),None){Ok(g)=>g,Err(e) if std::env::var_os("SMOCK_REQUIRE_GPU_TESTS").is_none()=>{eprintln!("GPU unavailable: {e}");return},Err(e)=>panic!("GPU required: {e}")};
        let mut st=Studio::new(gpu,wgpu::TextureFormat::Rgba8Unorm,Settings::default(),Arc::new(||{}));
        st.doc=Some(doc(91));let path=std::env::temp_dir().join(format!("smock-save-revision-{}-{}.smock",std::process::id(),io::new_id()));
        std::fs::write(&path,b"data").unwrap();let stamp=io::stamp(&path).unwrap().unwrap();
        let revision=SaveRevision{identity:90,edits:0,board:None,link:None,meta:serde_json::Value::Null};
        st.saved(Ok(stamp.clone()),path.clone(),revision,Some(Next::Quit));
        assert_eq!(st.doc.as_ref().unwrap().name,"Current");assert!(st.doc.as_ref().unwrap().path.is_none());assert!(!st.quit);
        st.doc=Some(doc(91));
        let revision=SaveRevision{identity:91,edits:st.engine.edits,board:st.refs.name(),link:None,meta:st.document_meta()};
        st.engine.edits+=1;st.saved(Ok(stamp),path.clone(),revision,Some(Next::Quit));
        assert!(matches!(st.dialog,Some(Dialog::Unsaved(Next::Quit))));assert!(!st.quit);assert!(st.dirty());std::fs::remove_file(path).unwrap();
    }
}
