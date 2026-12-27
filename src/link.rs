//! The line to Blender. The app waits at a door of its own on this computer; the add-on knocks with a
//! word that only programs of the same person can read. Models come in, paint and layouts go out.
//!
//! Every message: two lengths (u32), a head in JSON, then plain bytes.
use crate::{engine::{pool::{Cel, TILE}}, gpu::Gpu, i18n::tr, mesh::{BlenderPart, Mesh, Source, UvState, unwrap}, studio::{News, Next, Studio, Wake}};
use glam::{Mat3, Mat4, Vec2, Vec3, vec2, vec3};
use serde::{Deserialize, Serialize};
use std::{io::{Read, Write}, net::{Shutdown, TcpListener, TcpStream}, path::PathBuf, rc::Rc, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, mpsc}, time::{Duration, Instant}};

/// A model as it came from Blender, ready to be painted on.
pub struct Incoming { pub id: String, pub mesh: Mesh, pub ready: Option<Mesh>, pub fresh: bool, pub picture: Option<(u32, u32, Vec<u8>)> }
pub enum FromBlender { Board(PathBuf), Linked(bool), Model(Box<Incoming>), Shown(f64) }

#[derive(Deserialize)]
struct Item { name: String, verts: usize, loops: usize, tris: usize, uv: bool, matrix: Vec<f32> }
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Head {
    Hello { token: String, /// Not Blender but a second start of this app, with a board to show; and the leave to come to the front.
        #[serde(default)] board: Option<PathBuf>, #[serde(default)] activate: Option<String> },
    Model { id: String, name: String, #[serde(default)] new: bool, objects: Vec<Item>, #[serde(default)] picture: Option<[u32; 2]> },
    Shown { t: f64 },
    #[serde(other)]
    Other,
}
#[derive(Serialize, Deserialize)]
struct Word { port: u16, token: String, pid: u32, exe: String }

/// One picture on its way out: a buffer the card is still filling.
struct Load { map: &'static str, buffers: Vec<wgpu::Buffer>, rects: Vec<[u32; 4]>, size: [u32; 2], crisp: bool, t: f64 }
enum Out { Say(String, Vec<u8>), Loads(Arc<Gpu>, wgpu::SubmissionIndex, Vec<Load>), End }

#[derive(Default)]
struct Shared { on: AtomicBool, busy: AtomicU32, out: Mutex<Option<mpsc::Sender<Out>>>, sock: Mutex<Option<TcpStream>> }

pub struct Link {
    shared: Arc<Shared>,
    /// Which model Blender and this app are talking about.
    pub id: Option<String>,
    /// The places Blender knows of already.
    layout: Option<Arc<Vec<[Vec2; 3]>>>,
    pub pending: Option<Box<Incoming>>,
    sent: Instant,
    maps: Vec<&'static str>,
    /// Tiles whose shine and bumps still have to follow.
    late: Vec<bool>,
    start: Instant,
    pub lags: Vec<f64>,
    word: Option<String>,
    pub raise: bool,
}

fn folders() -> Vec<PathBuf> {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) { var("LOCALAPPDATA").map(|p| p.join(crate::brand::NAME)).into_iter().collect() }
    else { [var("XDG_RUNTIME_DIR").map(|p| p.join(crate::brand::ID)), var("HOME").map(|p| p.join(".cache").join(crate::brand::ID))].into_iter().flatten().collect() }
}
/// Only for the eyes of this person.
fn leave(w: &Word) {
    let Ok(text) = serde_json::to_vec(w) else { return };
    for d in folders() {
        if std::fs::create_dir_all(&d).is_err() { continue; }
        let p = d.join("link.part");
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
        if o.open(&p).and_then(|mut f| f.write_all(&text)).is_ok() { let _ = std::fs::rename(&p, d.join("link.json")); }
    }
}
fn token() -> String {
    // The system's own randomness, by way of the hash maps' keys.
    use std::hash::{BuildHasher, Hasher};
    (0..4).map(|i| { let mut h = std::collections::hash_map::RandomState::new().build_hasher(); h.write_u32(i); format!("{:016x}", h.finish()) }).collect()
}

/// Hands a board to the app that runs already. Answers whether there is one that took it.
pub fn knock(board: &std::path::Path) -> bool {
    let go = |w: Word| -> std::io::Result<bool> {
        let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], w.port).into(), Duration::from_millis(400))?;
        s.set_read_timeout(Some(Duration::from_secs(2)))?;
        // The one in front may let another come to the front.
        #[cfg(windows)]
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(w.pid); }
        let h = serde_json::json!({ "op": "hello", "token": w.token, "board": board, "activate": std::env::var("XDG_ACTIVATION_TOKEN").ok() }).to_string();
        let mut v = vec![];
        v.extend((h.len() as u32).to_le_bytes()); v.extend([0; 4]); v.extend(h.as_bytes());
        s.write_all(&v)?;
        let (h, _) = message(&mut s)?;
        Ok(serde_json::from_slice::<serde_json::Value>(&h).is_ok_and(|v| v["op"] == "board"))
    };
    folders().iter().find_map(|d| serde_json::from_slice::<Word>(&std::fs::read(d.join("link.json")).ok()?).ok()).filter(|w| w.port != 0).is_some_and(|w| go(w).unwrap_or(false))
}

impl Link {
    pub fn new(tell: mpsc::Sender<News>, wake: Wake) -> Self {
        let shared = Arc::new(Shared::default());
        let mut word = None;
        if let Ok(door) = TcpListener::bind(("127.0.0.1", 0)) && let Ok(at) = door.local_addr() {
            let t = token();
            let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
            leave(&Word { port: at.port(), token: t.clone(), pid: std::process::id(), exe });
            word = Some(t.clone());
            let sh = shared.clone();
            let _ = std::thread::Builder::new().name("blender".into()).spawn(move || for s in door.incoming().flatten() {
                let (sh, t, tell, wake) = (sh.clone(), t.clone(), tell.clone(), wake.clone());
                let _ = std::thread::Builder::new().name("from blender".into()).spawn(move || { let _ = talk(s, &sh, &t, &tell, &wake); });
            });
        }
        Self { shared, id: None, layout: None, pending: None, sent: Instant::now(), maps: vec![], late: vec![], start: Instant::now(), lags: vec![], word, raise: false }
    }
    /// Something still has to go out as soon as the last one is through.
    pub fn waiting(&self, changed: &[bool], stroking: bool) -> bool { self.id.is_some() && self.linked() && self.shared.busy.load(Relaxed) == 0 && (changed.contains(&true) || !stroking && self.late.contains(&true)) }
    pub fn linked(&self) -> bool { self.shared.on.load(Relaxed) }
    /// The picture is another one now; nothing of it goes to Blender.
    pub fn stop(&mut self) { self.id = None; self.layout = None; self.maps.clear(); self.late.clear(); }
    fn put(&self, o: Out) { if let Some(s) = &*self.shared.out.lock().unwrap() { let _ = s.send(o); } }
    fn say(&self, head: serde_json::Value, data: Vec<u8>) { self.put(Out::Say(head.to_string(), data)); }
}
impl Drop for Link {
    fn drop(&mut self) {
        // The word stays, without a door: from it the add-on knows where the app is.
        for d in folders() {
            if let Some(w) = std::fs::read(d.join("link.json")).ok().and_then(|b| serde_json::from_slice::<Word>(&b).ok()) && Some(&w.token) == self.word.as_ref() { leave(&Word { port: 0, token: String::new(), ..w }); break; }
        }
        if let Some(s) = &*self.shared.sock.lock().unwrap() { let _ = s.shutdown(Shutdown::Both); }
    }
}

fn message(s: &mut TcpStream) -> std::io::Result<(Vec<u8>, Vec<u8>)> {
    let mut n = [0u8; 8];
    s.read_exact(&mut n)?;
    let (a, b) = (u32::from_le_bytes(n[..4].try_into().unwrap()) as usize, u32::from_le_bytes(n[4..].try_into().unwrap()) as usize);
    if a > 16 << 20 || b > 2 << 30 { return Err(std::io::ErrorKind::InvalidData.into()); }
    let mut head = vec![0; a];
    s.read_exact(&mut head)?;
    let mut data = vec![];
    // Grows as the bytes come, so that a false length costs nothing.
    s.take(b as u64).read_to_end(&mut data)?;
    if data.len() != b { return Err(std::io::ErrorKind::UnexpectedEof.into()); }
    Ok((head, data))
}

fn talk(mut s: TcpStream, sh: &Arc<Shared>, word: &str, tell: &mpsc::Sender<News>, wake: &Wake) -> std::io::Result<()> {
    s.set_nodelay(true)?;
    s.set_read_timeout(Some(Duration::from_secs(3)))?;
    let (h, _) = message(&mut s)?;
    let Ok(Head::Hello { token, board, activate }) = serde_json::from_slice(&h) else { return Ok(()) };
    if token != word { return Ok(()); }
    if let Some(p) = board {
        #[cfg(target_os = "linux")]
        { *winit_wayland::ACTIVATE.lock().unwrap() = activate; }
        #[cfg(not(target_os = "linux"))]
        { let _ = activate; }
        let _ = tell.send(News::Link(FromBlender::Board(p)));
        wake();
        let h = br#"{"op":"board"}"#;
        s.write_all(&(h.len() as u32).to_le_bytes())?; s.write_all(&[0; 4])?;
        return s.write_all(h);
    }
    s.set_read_timeout(None)?;
    // One Blender at a time: the newest.
    if let Some(old) = sh.sock.lock().unwrap().replace(s.try_clone()?) { let _ = old.shutdown(Shutdown::Both); }
    let (tx, rx) = mpsc::channel();
    let old = sh.out.lock().unwrap().replace(tx.clone());
    if let Some(o) = old { let _ = o.send(Out::End); }
    sh.busy.store(0, Relaxed);
    let (w, sh2, wake2) = (s.try_clone()?, sh.clone(), wake.clone());
    std::thread::Builder::new().name("to blender".into()).spawn(move || { let _ = write(w, rx, &sh2, &wake2); })?;
    let lang = if crate::i18n::shared() == crate::i18n::Lang::Vi { "vi" } else { "en" };
    let _ = tx.send(Out::Say(serde_json::json!({ "op": "welcome", "version": crate::brand::VERSION, "lang": lang }).to_string(), vec![]));
    sh.on.store(true, Relaxed);
    let send = |m| { let _ = tell.send(News::Link(m)); wake(); };
    send(FromBlender::Linked(true));
    let me = s.local_addr().ok().zip(s.peer_addr().ok());
    while let Ok((h, data)) = message(&mut s) {
        match serde_json::from_slice::<Head>(&h) {
            Ok(Head::Model { id, name, new, objects, picture }) => if let Some(m) = build(id, name, new, objects, picture, &data) { send(FromBlender::Model(Box::new(m))); },
            Ok(Head::Shown { t }) => send(FromBlender::Shown(t)),
            _ => {}
        }
    }
    let _ = tx.send(Out::End);
    // Only if no newer one took the place.
    let mut sock = sh.sock.lock().unwrap();
    if sock.as_ref().and_then(|o| o.local_addr().ok().zip(o.peer_addr().ok())).is_none_or(|a| Some(a) == me) { *sock = None; *sh.out.lock().unwrap() = None; sh.on.store(false, Relaxed); send(FromBlender::Linked(false)); }
    Ok(())
}

fn write(mut s: TcpStream, rx: mpsc::Receiver<Out>, sh: &Shared, wake: &Wake) -> std::io::Result<()> {
    let put = |s: &mut TcpStream, head: &str, data: &[u8]| -> std::io::Result<()> {
        let mut v = Vec::with_capacity(8 + head.len());
        v.extend((head.len() as u32).to_le_bytes()); v.extend((data.len() as u32).to_le_bytes()); v.extend(head.as_bytes());
        s.write_all(&v)?; s.write_all(data)
    };
    for o in rx {
        match o {
            Out::End => break,
            Out::Say(h, d) => put(&mut s, &h, &d)?,
            Out::Loads(gpu, i, loads) => {
                let _ = gpu.device.poll(wgpu::PollType::Wait { submission_index: Some(i), timeout: Some(Duration::from_secs(5)) });
                for l in loads {
                    let parts: Vec<_> = l.buffers.iter().map(|b| b.get_mapped_range(..)).collect();
                    let Some(Ok(a)) = parts.first() else { continue };
                    let b = parts.get(1).and_then(|r| r.as_ref().ok());
                    let mut out = Vec::with_capacity(l.rects.iter().map(|r| (r[2] * r[3] * 4) as usize).sum());
                    for (n, r) in l.rects.iter().enumerate() {
                        for y in 0..r[3] {
                            let at = n * TILE_BYTES + (y * TILE * 4) as usize;
                            let row = &a[at..at + (r[2] * 4) as usize];
                            match l.map {
                                "orm" => out.extend(row.chunks_exact(4).flat_map(|p| [255, p[1], p[2], 255])),
                                "glow" => { let m = b.map(|b| &b[at..at + (r[2] * 4) as usize]).unwrap_or(row); out.extend(row.chunks_exact(4).zip(m.chunks_exact(4)).flat_map(|(c, m)| { let k = m[3] as u32; [(c[0] as u32 * k / 255) as u8, (c[1] as u32 * k / 255) as u8, (c[2] as u32 * k / 255) as u8, 255] })); }
                                _ => out.extend(row.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2], 255])),
                            }
                        }
                    }
                    put(&mut s, &serde_json::json!({ "op": "tiles", "map": l.map, "size": l.size, "rects": l.rects, "crisp": l.crisp, "t": l.t }).to_string(), &out)?;
                }
                sh.busy.fetch_sub(1, Relaxed);
                wake();
            }
        }
    }
    Ok(())
}
const TILE_BYTES: usize = (TILE * TILE * 4) as usize;

/// Blender looks along another axis: its up is z, here it is y.
fn turned(p: Vec3) -> Vec3 { vec3(p.x, p.z, -p.y) }

fn build(id: String, name: String, new: bool, objects: Vec<Item>, picture: Option<[u32; 2]>, data: &[u8]) -> Option<Incoming> {
    let mut at = 0;
    let mut next = |n: usize| -> Option<&[u8]> { let e = at + n * 4; let r = data.get(at..e)?; at = e; Some(r) };
    fn read<T: bytemuck::AnyBitPattern + bytemuck::NoUninit>(b: &[u8]) -> Vec<T> { bytemuck::pod_collect_to_vec(b) }
    let (mut pos, mut tri, mut uv, mut normal, mut part, mut parts, mut from) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    let mut has_uv = true;
    for (i, o) in objects.iter().enumerate() {
        let co: Vec<f32> = read(next(o.verts * 3)?);
        let corner: Vec<i32> = read(next(o.loops)?);
        let mut loops: Vec<i32> = read(next(o.tris * 3)?);
        let no: Vec<f32> = read(next(o.loops * 3)?);
        let u: Vec<f32> = if o.uv { read(next(o.loops * 2)?) } else { vec![] };
        if o.matrix.len() != 16 || corner.iter().any(|c| *c < 0 || *c as usize >= o.verts) || loops.iter().any(|l| *l < 0 || *l as usize >= o.loops) { return None; }
        let m = Mat4::from_cols_slice(&o.matrix).transpose();
        let straight = Mat3::from_mat4(m).inverse().transpose();
        let straight = if straight.is_finite() { straight } else { Mat3::IDENTITY };
        // An object turned inside out by its scale keeps its outside outside.
        if m.determinant() < 0.0 { for t in loops.chunks_exact_mut(3) { t.swap(1, 2); } }
        let base = pos.len() as u32;
        pos.extend(co.chunks_exact(3).map(|p| turned(m.transform_point3(vec3(p[0], p[1], p[2])))));
        from.push(BlenderPart { name: o.name.clone(), loops: o.loops as u32, corner: loops.iter().map(|l| *l as u32).collect(), first_tri: tri.len() as u32 });
        for t in loops.chunks_exact(3) {
            let l: [usize; 3] = [t[0] as usize, t[1] as usize, t[2] as usize];
            tri.push(l.map(|l| base + corner[l] as u32));
            uv.push(l.map(|l| u.get(l * 2..l * 2 + 2).map_or(Vec2::ZERO, |u| vec2(u[0], 1.0 - u[1]))));
            normal.push(l.map(|l| turned(straight * vec3(no[l * 3], no[l * 3 + 1], no[l * 3 + 2])).normalize_or(Vec3::Y)));
            part.push(i as u16);
        }
        parts.push(o.name.clone());
        has_uv &= o.uv;
    }
    if tri.is_empty() || pos.iter().any(|p: &Vec3| !p.is_finite()) { return None; }
    let picture = match picture { Some([w, h]) if has_uv => next((w * h) as usize).map(|p| (w, h, p.to_vec())), _ => None };
    let mesh = Mesh::new(name, pos, tri, uv, normal, part, parts, Source::Blender(Arc::new(from)));
    // Unfolding takes a moment on large models, so it is done here and not where the window is drawn.
    let ready = (new && picture.is_none() && mesh.uv_state() != UvState::Good).then(|| unwrap::unwrap(&mesh));
    Some(Incoming { id, mesh, ready, fresh: new, picture })
}

impl Studio {
    pub fn from_blender(&mut self, m: FromBlender) {
        match m {
            FromBlender::Board(p) => { self.link.raise = true; self.open_board(&p); }
            FromBlender::Linked(on) => { if on { self.say(tr("Blender is connected")); } else { self.link.maps.clear(); } }
            FromBlender::Shown(t) => { let l = self.link.start.elapsed().as_secs_f64() * 1000.0 - t; self.link.lags.push(l); if std::env::var_os("SMOCK_STATS").is_some() { eprintln!("shown in Blender after {l:.0} ms"); } }
            FromBlender::Model(m) => {
                if self.doc.as_ref().is_some_and(|d| d.link.as_ref() == Some(&m.id)) { self.take_model(*m); }
                else if m.fresh { self.link.raise = true; self.link.pending = Some(m); self.next(Next::Link); }
            }
        }
    }
    /// The model that waits: its own picture is opened again, or a new one begins.
    pub fn start_link(&mut self) {
        let Some(m) = self.link.pending.take() else { return };
        let old = self.set.recent.iter().find(|r| r.link.as_ref() == Some(&m.id) && r.path.exists()).map(|r| r.path.clone());
        if let Some(p) = old { self.open(&p); if self.doc.as_ref().is_some_and(|d| d.link.as_ref() == Some(&m.id)) { return self.take_model(*m); } }
        let Incoming { id, mesh, ready, picture, .. } = *m;
        let side = picture.as_ref().map_or(1024, |p| p.0.max(p.1)).clamp(16, self.gpu.max_size.min(8192));
        let known = mesh.uv.clone();
        let crisp = side <= 256;
        self.new_for(ready.unwrap_or(mesh), None, side, crisp);
        if let Some((w, h, px)) = picture {
            let px = if (w, h) == (side, side) { px } else { crate::studio::layers::resample(&px, w, h, side, side, None, crisp) };
            let cels = self.engine.cels_from(&px);
            if let Some(b) = self.engine.state.layers.first_mut() { Rc::make_mut(b).cels = Rc::new(cels.into_iter().map(|c| match c { Cel::Empty => Cel::Solid([201, 199, 195, 255]), c => c }).collect()); }
            self.engine.comp.forget();
        }
        if let Some(d) = &mut self.doc { d.link = Some(id.clone()); }
        self.link.id = Some(id);
        self.link.layout = Some(known);
        self.link.maps.clear();
        self.send_layout();
    }
    /// The shape was changed in Blender.
    fn take_model(&mut self, m: Incoming) {
        self.link.id = Some(m.id);
        self.link.layout = Some(m.mesh.uv.clone());
        if m.fresh { self.link.maps.clear(); self.link.raise = true; }
        let same = self.engine.state.mesh.as_ref().is_some_and(|o| *o.tri == *m.mesh.tri && *o.pos == *m.mesh.pos);
        let uv = same && self.engine.state.mesh.as_ref().is_some_and(|o| *o.uv == *m.mesh.uv);
        if uv { return; }
        // Only a new layout, and one that can't be used: ours goes back.
        if same && m.mesh.uv_state() != UvState::Good { self.send_layout(); return; }
        self.adopt(m.mesh);
    }
    /// Tells Blender where every corner lies in the picture now.
    pub fn send_layout(&mut self) {
        if self.link.id.is_none() || !self.link.linked() { return; }
        let Some(m) = self.engine.state.mesh.clone() else { return };
        let Source::Blender(parts) = &m.from else { return };
        if self.link.layout.as_ref().is_some_and(|u| Arc::ptr_eq(u, &m.uv) || **u == *m.uv) { self.link.layout = Some(m.uv.clone()); return; }
        self.link.layout = Some(m.uv.clone());
        let (mut heads, mut data) = (vec![], vec![]);
        for p in parts.iter() {
            let mut out = vec![0.0f32; p.loops as usize * 2];
            for (i, l) in p.corner.iter().enumerate() { let u = m.uv[p.first_tri as usize + i / 3][i % 3]; out[*l as usize * 2] = u.x; out[*l as usize * 2 + 1] = 1.0 - u.y; }
            data.extend_from_slice(bytemuck::cast_slice(&out));
            heads.push(serde_json::json!({ "name": p.name, "loops": p.loops }));
        }
        self.link.say(serde_json::json!({ "op": "layout", "objects": heads }), data);
    }
    /// Sends what was painted since the last time. Never waits for the card or for the net.
    pub fn link_tick(&mut self) {
        if self.link.id.is_none() || !self.link.linked() || self.engine.state.mesh.is_none() || self.doc.is_none() { return; }
        if self.link.shared.busy.load(Relaxed) > 0 || self.link.sent.elapsed() < Duration::from_millis(24) { return; }
        self.engine.update();
        let n = self.engine.state.count();
        let mats: Vec<_> = self.engine.state.layers.iter().filter(|l| l.visible && l.mat.on).map(|l| l.mat).collect();
        let mut want = vec!["color"];
        if !mats.is_empty() || self.link.maps.contains(&"orm") { want.push("orm"); }
        if mats.iter().any(|m| m.bump > 0.0 || m.raise != 0.0) || self.link.maps.contains(&"normal") { want.push("normal"); }
        if mats.iter().any(|m| m.glow > 0.0) || self.link.maps.contains(&"glow") { want.push("glow"); }
        let mut dirty = std::mem::take(&mut self.engine.comp.changed);
        dirty.resize(n, false);
        self.link.late.resize(n, false);
        for (l, d) in self.link.late.iter_mut().zip(&dirty) { *l |= *d; }
        let stroking = self.engine.stroking();
        let t = self.link.start.elapsed().as_secs_f64() * 1000.0;
        let g = self.gpu.clone();
        let (w, h) = (self.engine.state.w, self.engine.state.h);
        let mut e = g.encoder();
        let mut loads = vec![];
        for map in want.iter().copied() {
            let first = !self.link.maps.contains(&map);
            // Shine and bumps follow when the pen is lifted; only the colour has to keep up with it.
            if map != "color" && stroking && !first { continue; }
            let which = if map == "color" { &dirty } else { &self.link.late };
            let rects: Vec<[u32; 4]> = (0..n).filter(|i| first || which[*i]).map(|i| { let r = self.engine.state.tile_rect(i); [r[0], r[1], r[2] - r[0], r[3] - r[1]] }).collect();
            if rects.is_empty() { continue; }
            let comp = &self.engine.comp;
            let bumps;
            let from: Vec<(&wgpu::Texture, [u32; 2])> = match map {
                "orm" => vec![(&comp.mat, [0, 0])],
                "glow" => vec![(&comp.color, [0, 0]), (&comp.mat, [0, 0])],
                "normal" => {
                    let b = rects.iter().fold([w, h, 0, 0], |b, r| [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[0] + r[2]), b[3].max(r[1] + r[3])]);
                    bumps = comp.normals(&self.engine.pipes, b[0], b[1], b[2] - b[0], b[3] - b[1]);
                    vec![(&bumps, [b[0], b[1]])]
                }
                _ => vec![(&comp.color, [0, 0])],
            };
            let buffers = from.iter().map(|(tex, o)| {
                let buf = g.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (rects.len() * TILE_BYTES) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
                for (i, r) in rects.iter().enumerate() {
                    e.copy_texture_to_buffer(
                        wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d { x: r[0] - o[0], y: r[1] - o[1], z: 0 }, aspect: wgpu::TextureAspect::All },
                        wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: (i * TILE_BYTES) as u64, bytes_per_row: Some(TILE * 4), rows_per_image: None } },
                        wgpu::Extent3d { width: r[2], height: r[3], depth_or_array_layers: 1 },
                    );
                }
                buf
            }).collect();
            if first { self.link.maps.push(map); }
            loads.push(Load { map, buffers, rects, size: [w, h], crisp: self.doc.as_ref().is_some_and(|d| d.crisp), t });
        }
        if !stroking || want.len() == 1 { self.link.late.fill(false); }
        if loads.is_empty() { return; }
        let i = g.queue.submit([e.finish()]);
        for l in &loads { for b in &l.buffers { b.map_async(wgpu::MapMode::Read, .., |_| {}); } }
        self.link.shared.busy.fetch_add(1, Relaxed);
        self.link.sent = Instant::now();
        self.link.put(Out::Loads(g, i, loads));
    }
}

// ---- getting the button into Blender ----

const ADDON: [(&str, &str); 2] = [("__init__.py", include_str!("../blender/smock_link/__init__.py")), ("blender_manifest.toml", include_str!("../blender/smock_link/blender_manifest.toml"))];

/// Every Blender this person has opened so far: its version and where its settings are.
pub fn blenders() -> Vec<(String, PathBuf)> {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = var("HOME");
    let roots = if cfg!(windows) { vec![var("APPDATA").map(|p| p.join("Blender Foundation").join("Blender"))] }
        else { vec![var("XDG_CONFIG_HOME").or_else(|| home.clone().map(|h| h.join(".config"))).map(|p| p.join("blender")), home.map(|h| h.join(".var/app/org.blender.Blender/config/blender"))] };
    let mut out: Vec<(String, PathBuf)> = roots.into_iter().flatten().filter_map(|r| std::fs::read_dir(r).ok()).flat_map(|d| d.flatten()).filter_map(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        let v: Vec<u32> = n.split('.').filter_map(|x| x.parse().ok()).collect();
        (v.len() == 2 && v[0] >= 4 && e.path().is_dir()).then(|| (n, e.path()))
    }).collect();
    out.sort();
    out
}
/// Puts the button into each of them. Blender loads what lies in this folder by itself, so there is
/// nothing to switch on. Answers the versions that have it now.
pub fn add_button() -> Vec<String> {
    blenders().into_iter().filter(|(_, d)| {
        let d = d.join("scripts").join("startup").join("smock_link");
        let code = ADDON[0].1;
        if std::fs::read_to_string(d.join(ADDON[0].0)).is_ok_and(|c| c == code) { return true; }
        std::fs::create_dir_all(&d).and_then(|_| std::fs::write(d.join("part"), code)).and_then(|_| std::fs::rename(d.join("part"), d.join(ADDON[0].0))).is_ok()
    }).map(|(v, _)| v).collect()
}
pub fn remove_button() { for (_, d) in blenders() { let _ = std::fs::remove_dir_all(d.join("scripts").join("startup").join("smock_link")); } }

/// The add-on as one file, for putting it in by hand.
pub fn addon_file() -> Vec<u8> {
    fn crc(d: &[u8]) -> u32 { !d.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 != 0 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })) }
    let (mut out, mut list) = (vec![], vec![]);
    for (n, text) in ADDON {
        let (n, d) = (format!("smock_link/{n}"), text.as_bytes());
        let mut h = vec![];
        for v in [20u16, 0x0800, 0, 0, 0x5B9B] { h.extend(v.to_le_bytes()); }
        for v in [crc(d), d.len() as u32, d.len() as u32] { h.extend(v.to_le_bytes()); }
        h.extend((n.len() as u16).to_le_bytes()); h.extend(0u16.to_le_bytes());
        list.extend(0x0201_4B50u32.to_le_bytes()); list.extend(20u16.to_le_bytes()); list.extend(&h);
        list.extend([0; 10]); list.extend((out.len() as u32).to_le_bytes()); list.extend(n.as_bytes());
        out.extend(0x0403_4B50u32.to_le_bytes()); out.extend(h); out.extend(n.as_bytes()); out.extend(d);
    }
    let at = out.len() as u32;
    out.extend(&list);
    out.extend(0x0605_4B50u32.to_le_bytes()); out.extend([0; 4]);
    for _ in 0..2 { out.extend((ADDON.len() as u16).to_le_bytes()); }
    out.extend((list.len() as u32).to_le_bytes()); out.extend(at.to_le_bytes()); out.extend([0; 2]);
    out
}
