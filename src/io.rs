//! The app's own files, and pictures in and out.
//!
//! A .smock file is: 8 bytes of name, the length of a description (JSON), the description, then all
//! the data it points to, one after the other. Tiles are stored as they are kept in memory, packed,
//! so saving is mostly copying.
use crate::{engine::{doc::*, pool::{BYTES, Cel, Pool, pack, unpack}}, mesh::{BlenderPart, Mesh, Source, glb}, vector::Shape};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io::{Read, Write}, path::Path, rc::Rc, sync::Arc};

const NAME: &[u8; 8] = b"SMOCK\x01\0\0";
const NAME_GROUPS: &[u8; 8] = b"SMOCK\x02\0\0";
const NAME_ADJUSTMENTS: &[u8; 8] = b"SMOCK\x03\0\0";
type Res<T> = Result<T, String>;

#[derive(Serialize, Deserialize)]
struct Doc { w: u32, h: u32, tiling: bool, active: u32, layers: Vec<LayerD>, #[serde(default)] groups: Vec<Group>, #[serde(default)] pictures: Vec<PicD>, #[serde(default)] mesh: Option<MeshD>, #[serde(default)] trace: Option<TraceD>, #[serde(default)] scene: Option<crate::studio::scene::Scene>, blobs: Vec<u32>, #[serde(default)] extra: serde_json::Value }
#[derive(Serialize, Deserialize)]
struct LayerD { id: u32, name: String, visible: bool, opacity: f32, blend: Blend, clip: bool, lock: bool, mat: Material, kind: KindD, /// Tile number, then a blob, or a colour.
    cels: Vec<(u32, CelD)>, #[serde(default)] group: Option<u32>, #[serde(default)] mask_of: Option<u32>, #[serde(default, skip_serializing_if = "Option::is_none")] joint: Option<[f32; 2]>, #[serde(default, skip_serializing_if = "Option::is_none")] parent: Option<u32>, #[serde(default, skip_serializing_if = "std::ops::Not::not")] hold: bool }
#[derive(Serialize, Deserialize, Clone, Copy)]
enum CelD { #[serde(rename = "b")] Blob(u32), #[serde(rename = "c")] Color(u32) }
#[derive(Serialize, Deserialize)]
enum KindD { Paint, Vector(Vec<Shape>), Sticker { picture: usize, place: Place, mirror: bool, crisp: bool }, Adjustment(Adjustment) }
#[derive(Serialize, Deserialize)]
struct PicD { name: String, w: u32, h: u32, blob: u32 }
#[derive(Serialize, Deserialize)]
struct MeshD { name: String, parts: Vec<String>, points: u32, tris: u32, blob: u32, from: FromD }
#[derive(Serialize, Deserialize)]
enum FromD { None, Glb { json: u32, json_len: u32, bin: u32, bin_len: u32, runs: Vec<(u32, u32, u32, u32)>, index: u32 }, Blender(Vec<(String, u32, u32, u32, u32)>) }

/// The faint picture: how it lies, and its file as it was.
#[derive(Serialize, Deserialize)]
struct TraceD { name: String, blob: u32, #[serde(flatten)] lay: Lay }

/// A picture ready to be written: plain data that can go to another thread.
pub struct Packed { json: Vec<u8>, blobs: Vec<Arc<[u8]>>, version: &'static [u8; 8] }

#[derive(Default)]
struct Sink { blobs: Vec<Arc<[u8]>>, seen: HashMap<*const u8, u32> }
impl Sink {
    fn put(&mut self, b: Arc<[u8]>) -> u32 {
        let k = b.as_ptr();
        *self.seen.entry(k).or_insert_with(|| { self.blobs.push(b); self.blobs.len() as u32 - 1 })
    }
}

/// Things that are packed once and then remembered: the model and pictures hardly ever change.
/// Each entry also holds on to what it was made from, so that its address can't come to mean something else.
#[derive(Default)]
pub struct Kept { map: HashMap<(usize, usize), (Arc<dyn std::any::Any + Send + Sync>, Arc<[u8]>, bool)> }
impl Kept {
    fn get(&mut self, key: (usize, usize), owner: Arc<dyn std::any::Any + Send + Sync>, f: impl FnOnce() -> Arc<[u8]>) -> Arc<[u8]> {
        let e = self.map.entry(key).or_insert_with(|| (owner, f(), true));
        e.2 = true;
        e.1.clone()
    }
}

/// Gathers everything of a picture. All its tiles need their packed copy (see `Engine::settle`).
pub fn gather(s: &State, kept: &mut Kept, extra: serde_json::Value) -> Packed {
    let mut sink = Sink::default();
    let mut pictures: Vec<PicD> = vec![];
    let mut pic_at: HashMap<u64, usize> = HashMap::new();
    let layers = s.layers.iter().map(|l| {
        let kind = match &l.kind {
            Kind::Paint => KindD::Paint,
            Kind::Adjustment(a) => KindD::Adjustment(*a),
            Kind::Vector(v) => KindD::Vector((**v).clone()),
            Kind::Sticker(k) => {
                let p = &k.picture;
                let picture = *pic_at.entry(p.id).or_insert_with(|| {
                    let blob = sink.put(kept.get((0, p.id as usize), Arc::new(()), || pack(&p.px)));
                    pictures.push(PicD { name: p.name.clone(), w: p.w, h: p.h, blob });
                    pictures.len() - 1
                });
                KindD::Sticker { picture, place: k.place.clone(), mirror: k.mirror, crisp: k.crisp }
            }
        };
        // Shapes and stickers are drawn anew on opening; adjustments own no pixels.
        let cels = if matches!(l.kind, Kind::Paint) {
            l.cels.iter().enumerate().filter_map(|(i, c)| match c { Cel::Empty => None, Cel::Solid(v) => Some((i as u32, CelD::Color(u32::from_le_bytes(*v)))), Cel::Full(t) => t.packed().map(|b| (i as u32, CelD::Blob(sink.put(b)))) }).collect()
        } else { vec![] };
        LayerD { id: l.id, name: l.name.clone(), visible: l.visible, opacity: l.opacity, blend: l.blend, clip: l.clip, lock: l.lock, mat: l.mat, kind, cels, group: l.group, mask_of: l.mask_of, joint: l.joint, parent: l.parent, hold: l.hold }
    }).collect();
    let mesh = s.mesh.as_ref().map(|m| {
        let blob = sink.put(kept.get((Arc::as_ptr(&m.uv) as usize, 0), m.uv.clone(), || {
            let mut d: Vec<u8> = vec![];
            d.extend(bytemuck::cast_slice::<Vec3, u8>(&m.pos)); d.extend(bytemuck::cast_slice::<[u32; 3], u8>(&m.tri)); d.extend(bytemuck::cast_slice::<[Vec2; 3], u8>(&m.uv)); d.extend(bytemuck::cast_slice::<[Vec3; 3], u8>(&m.normal)); d.extend(bytemuck::cast_slice::<u16, u8>(&m.part));
            pack(&d)
        }));
        let from = match &m.from {
            Source::None => FromD::None,
            Source::Glb(o) => {
                let key = Arc::as_ptr(o) as usize;
                let text = serde_json::to_vec(&o.json).unwrap();
                let index: Vec<[u32; 3]> = o.runs.iter().flat_map(|r| r.index.iter().copied()).collect();
                FromD::Glb { json_len: text.len() as u32, json: sink.put(kept.get((key, 1), o.clone(), || pack(&text))), bin_len: o.bin.len() as u32, bin: sink.put(kept.get((key, 2), o.clone(), || pack(&o.bin))), runs: o.runs.iter().map(|r| (r.mesh as u32, r.prim as u32, r.first as u32, r.index.len() as u32)).collect(), index: sink.put(kept.get((key, 3), o.clone(), || pack(bytemuck::cast_slice(&index)))) }
            }
            Source::Blender(p) => FromD::Blender(p.iter().enumerate().map(|(i, b)| (b.name.clone(), b.loops, b.first_tri, b.corner.len() as u32, sink.put(kept.get((Arc::as_ptr(p) as usize, 1 + i), p.clone(), || pack(bytemuck::cast_slice(&b.corner)))))).collect()),
        };
        MeshD { name: m.name.clone(), parts: (*m.parts).clone(), points: m.pos.len() as u32, tris: m.len() as u32, blob, from }
    });
    let trace = s.trace.as_ref().map(|t| TraceD { name: t.name.clone(), blob: sink.put(t.data.clone()), lay: t.lay });
    let doc = Doc { w: s.w, h: s.h, tiling: s.tiling, active: s.active, layers, groups: (*s.groups).clone(), pictures, mesh, trace, scene: s.scene.as_ref().map(|s| (**s).clone()), blobs: sink.blobs.iter().map(|b| b.len() as u32).collect(), extra };
    kept.map.retain(|_, e| std::mem::take(&mut e.2));
    let version = if s.layers.iter().any(|l| l.adjustment().is_some()) { NAME_ADJUSTMENTS }
        else if !s.groups.is_empty() || s.layers.iter().any(|l| l.mask_of.is_some()) { NAME_GROUPS } else { NAME };
    Packed { json: serde_json::to_vec(&doc).unwrap(), blobs: sink.blobs, version }
}

/// Writes next to the old file first and swaps the two at the end, so a crash never leaves half a file.
pub fn write(path: &Path, p: &Packed) -> Res<()> {
    let go = || -> std::io::Result<()> {
        if let Some(d) = path.parent() { std::fs::create_dir_all(d)?; }
        let tmp = path.with_extension("part");
        let mut f = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&tmp)?);
        f.write_all(p.version)?;
        f.write_all(&(p.json.len() as u64).to_le_bytes())?;
        f.write_all(&p.json)?;
        for b in &p.blobs { f.write_all(b)?; }
        let f = f.into_inner().map_err(|e| e.into_error())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    };
    go().map_err(|e| e.to_string())
}

/// Revision of an output on disk, used to detect changes from another writer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStamp { len:u64, modified:std::time::SystemTime, created:Option<std::time::SystemTime>, #[cfg(unix)] inode:u64 }
pub fn stamp(path:&Path)->std::io::Result<Option<FileStamp>> {
    let m=match std::fs::metadata(path){Ok(m)=>m,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e)};
    #[cfg(unix)] use std::os::unix::fs::MetadataExt;
    Ok(Some(FileStamp{len:m.len(),modified:m.modified()?,created:m.created().ok(),#[cfg(unix)] inode:m.ino()}))
}
pub fn same_destination(a:&Path,b:&Path)->bool { a==b || a.canonicalize().ok().zip(b.canonicalize().ok()).is_some_and(|(a,b)|a==b) }
fn lock_for(path:&Path)->std::io::Result<std::fs::File>{
    use std::hash::{Hash,Hasher};
    let parent=path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or_else(||Path::new("."));
    let located=parent.canonicalize()?.join(path.file_name().ok_or_else(||std::io::Error::new(std::io::ErrorKind::InvalidInput,"missing output name"))?); let resolved=path.canonicalize().unwrap_or(located);
    let mut h=std::collections::hash_map::DefaultHasher::new(); #[cfg(windows)] resolved.to_string_lossy().to_lowercase().hash(&mut h); #[cfg(not(windows))] resolved.hash(&mut h);
    // Stable per-user lock. Never unlink while another process might hold it.
    let dir=crate::desk::data().join("write-locks");std::fs::create_dir_all(&dir)?;
    let f=std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(dir.join(format!("{:016x}.lock",h.finish())))?;
    f.try_lock().map_err(|_|std::io::Error::new(std::io::ErrorKind::WouldBlock,"another Smock instance is writing this output"))?;
    Ok(f)
}
fn atomic_checked(path:&Path, expected:Option<FileStamp>, write:impl FnOnce(&mut std::io::BufWriter<std::fs::File>)->std::io::Result<()>)->std::io::Result<FileStamp>{
    if let Some(d)=path.parent().filter(|p|!p.as_os_str().is_empty()){std::fs::create_dir_all(d)?;}
    let _lock=lock_for(path)?;
    let conflict=||std::io::Error::new(std::io::ErrorKind::AlreadyExists,"the output changed on disk; choose another name or reopen the file");
    if stamp(path)?!=expected{return Err(conflict());}
    let (tmp,f)=loop{
        let mut name=path.file_name().ok_or_else(||std::io::Error::new(std::io::ErrorKind::InvalidInput,"missing output name"))?.to_os_string();
        name.push(format!(".{}.{}.part",std::process::id(),new_id()));
        let tmp=path.with_file_name(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp){
            Ok(f)=>break (tmp,f),Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e)
        }
    };
    let result=(||{
        let mut f=std::io::BufWriter::with_capacity(1<<20,f);
        write(&mut f)?;f.flush()?;f.get_ref().sync_all()?;drop(f);
        if stamp(path)?!=expected{return Err(conflict());}
        std::fs::rename(&tmp,path)?;
        stamp(path)?.ok_or_else(||std::io::Error::new(std::io::ErrorKind::NotFound,"output disappeared after saving"))
    })();
    if result.is_err(){let _=std::fs::remove_file(&tmp);}
    result
}
pub fn atomic_output(path:&Path,write:impl FnOnce(&mut std::io::BufWriter<std::fs::File>)->std::io::Result<()>)->std::io::Result<()>{
    atomic_output_expected(path,stamp(path)?,write)
}
pub fn atomic_output_expected(path:&Path,expected:Option<FileStamp>,write:impl FnOnce(&mut std::io::BufWriter<std::fs::File>)->std::io::Result<()>)->std::io::Result<()>{atomic_checked(path,expected,write).map(|_|())}
/// Existing emergency-copy writer is intentionally unchanged.
pub fn write_manual(path:&Path,p:&Packed,expected:Option<FileStamp>)->Res<FileStamp>{
    atomic_checked(path,expected,|f|{
        f.write_all(p.version)?;
        f.write_all(&(p.json.len() as u64).to_le_bytes())?;f.write_all(&p.json)?;
        for b in &p.blobs {f.write_all(b)?;} Ok(())
    }).map_err(|e|e.to_string())
}

/// Reads a file. The second part is whatever the app stored beside the picture, the third the faint picture.
pub fn read(path: &Path, pool: &Pool) -> Res<(State, serde_json::Value, Option<(String, Arc<[u8]>, Lay)>)> {
    let bad = || "the file is damaged".to_string();
    let mut data = vec![];
    std::fs::File::open(path).and_then(|mut f| f.read_to_end(&mut data)).map_err(|e| e.to_string())?;
    if !data.starts_with(&NAME[..5]) { return Err(format!("this is not a {} file", crate::brand::NAME)); }
    let head = data.get(..8).ok_or_else(bad)?;
    if head != NAME && head != NAME_GROUPS && head != NAME_ADJUSTMENTS { return Err("the file was made by a newer version".into()); }
    let n = u64::from_le_bytes(data.get(8..16).ok_or_else(bad)?.try_into().unwrap()) as usize;
    let d: Doc = serde_json::from_slice(data.get(16..16usize.checked_add(n).ok_or_else(bad)?).ok_or_else(bad)?).map_err(|_| bad())?;
    if head != NAME_ADJUSTMENTS && d.layers.iter().any(|l| matches!(l.kind, KindD::Adjustment(_))) { return Err(bad()); }
    let mut at = 16 + n;
    let mut blobs: Vec<Arc<[u8]>> = Vec::with_capacity(d.blobs.len());
    for l in &d.blobs { let e = at.checked_add(*l as usize).ok_or_else(bad)?; blobs.push(data.get(at..e).ok_or_else(bad)?.into()); at = e; }
    drop(data);
    if d.w == 0 || d.h == 0 || d.w > 16384 || d.h > 16384 { return Err(bad()); }
    let blob = |i: u32, len: usize| -> Res<Vec<u8>> { blobs.get(i as usize).and_then(|b| unpack(b, len)).ok_or_else(bad) };
    let mut pics = vec![];
    for p in &d.pictures { let len = (p.w as usize).checked_mul(p.h as usize).and_then(|n| n.checked_mul(4)).filter(|n| *n < 1 << 30).ok_or_else(bad)?; pics.push(Picture { name: p.name.clone(), w: p.w, h: p.h, px: Rc::new(blob(p.blob, len)?), id: new_id() }); }
    let mut s = State::new(d.w, d.h);
    s.tiling = d.tiling;
    let mut groups = d.groups; groups.sort_by_key(|g|g.id); s.groups = Rc::new(groups);
    let count = s.count();
    let mut tiles: HashMap<u32, Cel> = HashMap::new();
    for l in d.layers {
        let mut cels = vec![Cel::Empty; count];
        for (i, c) in l.cels {
            *cels.get_mut(i as usize).ok_or_else(bad)? = match c {
                CelD::Color(v) => Cel::Solid(v.to_le_bytes()),
                CelD::Blob(b) => match tiles.get(&b) { Some(c) => c.clone(), None => {
                    // Looked at once here, so that a damaged tile is found now and not while painting.
                    let raw = blobs.get(b as usize).ok_or_else(bad)?;
                    unpack(raw, BYTES).ok_or_else(bad)?;
                    let c = Cel::Full(pool.from_packed(raw.clone()));
                    tiles.insert(b, c.clone());
                    c
                } },
            };
        }
        let kind = match l.kind { KindD::Paint => Kind::Paint, KindD::Adjustment(a) => Kind::Adjustment(a), KindD::Vector(v) => Kind::Vector(Rc::new(v)), KindD::Sticker { picture, place, mirror, crisp } => Kind::Sticker(Rc::new(Sticker { picture: pics.get(picture).ok_or_else(bad)?.clone(), place, mirror, crisp })) };
        s.layers.push(Rc::new(Layer { id: l.id, name: l.name, visible: l.visible, opacity: l.opacity, blend: l.blend, clip: l.clip, lock: l.lock, hold: l.hold, kind, mat: l.mat, cels: Rc::new(cels), group: l.group, mask_of: l.mask_of, joint: l.joint.filter(|j| j.iter().all(|v| v.is_finite())), parent: l.parent }));
    }
    if !s.valid_structure() { return Err(bad()); }
    s.set_next();
    s.active = if s.index(d.active).is_some() { d.active } else { s.layers.last().map_or(0, |l| l.id) };
    if let Some(m) = d.mesh {
        let (np, nt) = (m.points as usize, m.tris as usize);
        if np > 20_000_000 || nt > 4_000_000 { return Err(bad()); }
        let raw = blob(m.blob, np * 12 + nt * (12 + 24 + 36 + 2))?;
        let mut o = 0;
        let mut take = |n: usize| { let r = &raw[o..o + n]; o += n; r };
        let pos: Vec<Vec3> = bytemuck::pod_collect_to_vec(take(np * 12));
        let tri: Vec<[u32; 3]> = bytemuck::pod_collect_to_vec(take(nt * 12));
        let uv: Vec<[Vec2; 3]> = bytemuck::pod_collect_to_vec(take(nt * 24));
        let normal: Vec<[Vec3; 3]> = bytemuck::pod_collect_to_vec(take(nt * 36));
        let part: Vec<u16> = bytemuck::pod_collect_to_vec(take(nt * 2));
        if tri.iter().flatten().any(|i| *i as usize >= np) || part.iter().any(|p| *p as usize >= m.parts.len()) { return Err(bad()); }
        let from = match m.from {
            FromD::None => Source::None,
            FromD::Glb { json, json_len, bin, bin_len, runs, index } => {
                let total: usize = runs.iter().map(|r| r.3 as usize).sum();
                let idx: Vec<[u32; 3]> = bytemuck::pod_collect_to_vec(&blob(index, total * 12)?);
                let mut k = 0;
                let runs = runs.into_iter().map(|(mesh, prim, first, n)| { let index = idx[k..k + n as usize].to_vec(); k += n as usize; glb::Run { mesh: mesh as usize, prim: prim as usize, first: first as usize, index } }).collect::<Vec<_>>();
                if runs.iter().any(|r| r.first + r.index.len() > nt) { return Err(bad()); }
                Source::Glb(Arc::new(glb::Origin { json: serde_json::from_slice(&blob(json, json_len as usize)?).map_err(|_| bad())?, bin: blob(bin, bin_len as usize)?, runs }))
            }
            FromD::Blender(p) => Source::Blender(Arc::new(p.into_iter().map(|(name, loops, first_tri, n, b)| Ok(BlenderPart { name, loops, first_tri, corner: bytemuck::pod_collect_to_vec(&blob(b, n as usize * 4)?) })).collect::<Res<Vec<_>>>()?)),
        };
        s.mesh = Some(Rc::new(Mesh::new(m.name, pos, tri, uv, normal, part, m.parts, from)));
    }
    // Without the faint picture the painting is still whole.
    s.scene = d.scene.filter(|s| (1..=3).contains(&s.points)).map(Rc::new);
    let trace = d.trace.and_then(|t| Some((t.name, blobs.get(t.blob as usize)?.clone(), t.lay)));
    Ok((s, d.extra, trace))
}

pub fn new_id() -> u64 { use std::sync::atomic::*; static N: AtomicU64 = AtomicU64::new(1); N.fetch_add(1, Ordering::Relaxed) }

// ---- pictures ----

pub fn png(w: u32, h: u32, px: &[u8], alpha: bool) -> Vec<u8> {
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(if alpha { png::ColorType::Rgba } else { png::ColorType::Rgb });
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Balanced);
    let mut wr = e.write_header().unwrap();
    if alpha { wr.write_image_data(px).unwrap(); } else { wr.write_image_data(&px.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect::<Vec<u8>>()).unwrap(); }
    drop(wr);
    out
}

/// An unscaled large document remains exportable. Refuse unsafe magnification
/// before allocating any output buffer or starting a job.
pub fn export_dimensions(w:u32,h:u32,k:u32)->Option<(u32,u32)>{
    if !matches!(k,1|2|4|8|16) || w==0 || h==0 { return None; }
    let (a,b)=(w.checked_mul(k)?,h.checked_mul(k)?);
    let bytes=u64::from(a)*u64::from(b)*4;
    (a<=32768 && b<=32768 && (k==1 || bytes<=512*1024*1024)).then_some((a,b))
}
/// Encode scaled output by rows rather than allocating an enlarged RGBA image.
pub fn png_scaled(w:u32,h:u32,px:&[u8],alpha:bool,k:u32)->Res<Vec<u8>>{
    let (sw,sh)=export_dimensions(w,h,k).ok_or_else(||"export scale is too large for memory".to_string())?;
    if px.len()!=w as usize*h as usize*4 { return Err("invalid image size".into()); }
    let mut out=vec![];
    let mut e=png::Encoder::new(&mut out,sw,sh);
    e.set_color(if alpha {png::ColorType::Rgba}else{png::ColorType::Rgb}); e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Balanced);
    let mut wr=e.write_header().map_err(|e|e.to_string())?;
    {
        let mut stream=wr.stream_writer().map_err(|e|e.to_string())?;
        let n=if alpha {4}else{3};
        let mut line=Vec::with_capacity(sw as usize*n);
        for row in px.chunks_exact(w as usize*4) {
            line.clear();
            if k==1 && alpha { stream.write_all(row).map_err(|e|e.to_string())?; continue; }
            for p in row.chunks_exact(4) {for _ in 0..k {line.extend_from_slice(&p[..n]);}}
            for _ in 0..k {stream.write_all(&line).map_err(|e|e.to_string())?;}
        }
        stream.finish().map_err(|e|e.to_string())?;
    }
    drop(wr); Ok(out)
}

/// A PNG, JPEG, WebP or GIF (its first picture) as straight RGBA, upright.
pub fn picture(data: &[u8], max: u32) -> Res<(u32, u32, Vec<u8>)> {
    let bad = "this image can't be read. PNG, JPEG, WebP and GIF work";
    if data.starts_with(b"\x89PNG") {
        let mut d = png::Decoder::new(std::io::Cursor::new(data));
        d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut r = d.read_info().map_err(|_| bad)?;
        let (w, h) = (r.info().width, r.info().height);
        if w > max || h > max { return Err(format!("the picture is {w} × {h} pixels, more than the {max} this computer can take")); }
        let mut buf = vec![0; r.output_buffer_size().ok_or(bad)?];
        let i = r.next_frame(&mut buf).map_err(|_| bad)?;
        buf.truncate(i.buffer_size());
        let px = match i.color_type { png::ColorType::Rgba => buf, png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(), png::ColorType::Rgb => buf.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(), _ => buf.iter().flat_map(|v| [*v, *v, *v, 255]).collect() };
        return Ok((w, h, px));
    }
    if data.starts_with(&[0xff, 0xd8]) {
        use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
        let o = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA).set_max_width(max as usize).set_max_height(max as usize);
        let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(data), o);
        let px = d.decode().map_err(|_| bad)?;
        let (w, h) = d.dimensions().ok_or(bad)?;
        if px.len() != w * h * 4 { return Err(bad.into()); }
        let turn = d.exif().map_or(1, |e| orientation(e));
        return Ok(upright(w as u32, h as u32, px, turn));
    }
    let large = |w: u32, h: u32| (w > max || h > max).then(|| format!("the picture is {w} × {h} pixels, more than the {max} this computer can take"));
    if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(data)).map_err(|_| bad)?;
        let (w, h) = d.dimensions();
        if let Some(e) = large(w, h) { return Err(e); }
        let mut buf = vec![0; d.output_buffer_size().ok_or(bad)?];
        d.read_image(&mut buf).map_err(|_| bad)?;
        let px = if d.has_alpha() { buf } else { buf.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect() };
        let turn = d.exif_metadata().ok().flatten().map_or(1, |e| orientation(&e));
        return Ok(upright(w, h, px, turn));
    }
    if data.starts_with(b"GIF8") {
        let mut o = gif::DecodeOptions::new();
        o.set_color_output(gif::ColorOutput::RGBA);
        let mut d = o.read_info(std::io::Cursor::new(data)).map_err(|_| bad)?;
        let (w, h) = (d.width() as u32, d.height() as u32);
        if let Some(e) = large(w, h) { return Err(e); }
        let f = d.read_next_frame().map_err(|_| bad)?.ok_or(bad)?;
        // The first picture may cover only a part of the whole.
        let (l, t, fw, fh) = (f.left as u32, f.top as u32, f.width as u32, f.height as u32);
        let mut px = vec![0; (w * h * 4) as usize];
        for y in 0..fh.min(h.saturating_sub(t)) { let n = fw.min(w.saturating_sub(l)) as usize * 4; let (a, b) = ((y * fw * 4) as usize, (((y + t) * w + l) * 4) as usize); px[b..b + n].copy_from_slice(&f.buffer[a..a + n]); }
        return Ok((w, h, px));
    }
    Err(bad.into())
}
/// Which way up a camera was held, from the notes it leaves in a picture: 1 to 8.
fn orientation(e: &[u8]) -> u32 {
    let e = e.strip_prefix(b"Exif\0\0").unwrap_or(e);
    let little = e.starts_with(b"II");
    let n = |at: usize, len: usize| -> Option<usize> { let b = e.get(at..at + len)?; Some(if little { b.iter().rev().fold(0, |a, b| a << 8 | *b as usize) } else { b.iter().fold(0, |a, b| a << 8 | *b as usize) }) };
    let go = || { let at = n(4, 4)?; (0..n(at, 2)?.min(200)).map(|i| at + 2 + i * 12).find(|a| n(*a, 2) == Some(0x112)).and_then(|a| n(a + 8, 2)) };
    go().filter(|v| (1..=8).contains(v)).unwrap_or(1) as u32
}
fn upright(w: u32, h: u32, px: Vec<u8>, turn: u32) -> (u32, u32, Vec<u8>) {
    if turn <= 1 { return (w, h, px); }
    let (nw, nh) = if turn >= 5 { (h, w) } else { (w, h) };
    let mut out = vec![0; px.len()];
    crate::crew::rows(&mut out, nw as usize * 4, |y, row| for (x, p) in row.chunks_exact_mut(4).enumerate() {
        let (x, y, w, h) = (x as u32, y as u32, w, h);
        let (a, b) = match turn { 2 => (w - 1 - x, y), 3 => (w - 1 - x, h - 1 - y), 4 => (x, h - 1 - y), 5 => (y, x), 6 => (y, h - 1 - x), 7 => (w - 1 - y, h - 1 - x), _ => (w - 1 - y, x) };
        let i = ((b * w + a) * 4) as usize;
        p.copy_from_slice(&px[i..i + 4]);
    });
    (nw, nh, out)
}
/// Smaller, by the true average of what falls into each pixel. The longer side becomes `side` at most.
pub fn shrink(w: u32, h: u32, px: Vec<u8>, side: u32) -> (u32, u32, Vec<u8>) {
    let long = w.max(h);
    if long <= side { return (w, h, px); }
    let f = |v: u32| ((v as u64 * side as u64 + long as u64 / 2) / long as u64).max(1) as u32;
    let (nw, nh) = (f(w), f(h));
    // First across, then down; both in whole numbers.
    let cut = |i: u32, n: u32, o: u32| { let (a, b) = (i as f32 * o as f32 / n as f32, (i + 1) as f32 * o as f32 / n as f32); let (x0, x1) = (a as u32, (b.ceil() as u32).min(o)); (x0..x1).map(|x| (x as usize, ((b.min(x as f32 + 1.0) - a.max(x as f32)) * 256.0) as u32)).filter(|c| c.1 > 0).collect::<Vec<_>>() };
    let across: Vec<_> = (0..nw).map(|x| cut(x, nw, w)).collect();
    let mut mid = vec![0u8; (nw * h * 4) as usize];
    crate::crew::rows(&mut mid, nw as usize * 4, |y, row| { let from = &px[y * w as usize * 4..(y + 1) * w as usize * 4]; for (p, c) in row.chunks_exact_mut(4).zip(&across) { mean(p, c.iter().map(|(x, k)| (&from[x * 4..x * 4 + 4], *k))); } });
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    let s = nw as usize * 4;
    crate::crew::rows(&mut out, s, |y, row| { let c = cut(y as u32, nh, h); for (x, p) in row.chunks_exact_mut(4).enumerate() { mean(p, c.iter().map(|(y, k)| { let i = y * s + x * 4; (&mid[i..i + 4], *k) })); } });
    (nw, nh, out)
}
fn mean<'a>(to: &mut [u8], from: impl Iterator<Item = (&'a [u8], u32)>) {
    let (mut c, mut a, mut n) = ([0u64; 3], 0u64, 0u64);
    for (p, k) in from { let w = p[3] as u64 * k as u64; for i in 0..3 { c[i] += p[i] as u64 * w; } a += w; n += k as u64; }
    if a > 0 && n > 0 { for i in 0..3 { to[i] = ((c[i] + a / 2) / a) as u8; } to[3] = ((a + n / 2) / n) as u8; }
}
/// Only a part of it: left, top, right, bottom in 0..1.
pub fn crop(w: u32, h: u32, px: Vec<u8>, c: [f32; 4]) -> (u32, u32, Vec<u8>) {
    if c == [0.0, 0.0, 1.0, 1.0] { return (w, h, px); }
    let (x0, y0) = (((c[0] * w as f32).round() as u32).min(w - 1), ((c[1] * h as f32).round() as u32).min(h - 1));
    let (x1, y1) = (((c[2] * w as f32).round() as u32).clamp(x0 + 1, w), ((c[3] * h as f32).round() as u32).clamp(y0 + 1, h));
    let mut out = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
    for y in y0..y1 { out.extend_from_slice(&px[((y * w + x0) * 4) as usize..((y * w + x1) * 4) as usize]); }
    (x1 - x0, y1 - y0, out)
}
/// Every pixel as a block of `k` by `k`.
pub fn enlarge(w: u32, h: u32, px: &[u8], k: u32) -> (u32, u32, Vec<u8>) {
    if k <= 1 { return (w, h, px.to_vec()); }
    let mut out = Vec::with_capacity(px.len() * (k * k) as usize);
    for row in px.chunks_exact(w as usize * 4) { let line: Vec<u8> = row.chunks_exact(4).flat_map(|p| p.repeat(k as usize)).collect(); for _ in 0..k { out.extend_from_slice(&line); } }
    (w * k, h * k, out)
}
/// Smaller by averaging, for little previews.
pub fn thumb(w: u32, h: u32, px: &[u8], side: u32) -> (u32, u32, Vec<u8>) {
    let k = (w.max(h) as f32 / side as f32).max(1.0);
    let (tw, th) = (((w as f32 / k) as u32).max(1), ((h as f32 / k) as u32).max(1));
    let mut out = Vec::with_capacity((tw * th * 4) as usize);
    for y in 0..th { for x in 0..tw {
        let (x0, x1) = ((x as f32 * k) as u32, (((x + 1) as f32 * k) as u32).clamp((x as f32 * k) as u32 + 1, w));
        let (y0, y1) = ((y as f32 * k) as u32, (((y + 1) as f32 * k) as u32).clamp((y as f32 * k) as u32 + 1, h));
        let (mut c, mut n) = ([0u64; 4], 0u64);
        let (sx, sy) = (((x1 - x0) / 4).max(1), ((y1 - y0) / 4).max(1));
        for yy in (y0..y1).step_by(sy as usize) { for xx in (x0..x1).step_by(sx as usize) { let p = &px[((yy * w + xx) * 4) as usize..][..4]; let a = p[3] as u64; for i in 0..3 { c[i] += p[i] as u64 * a; } c[3] += a; n += 1; } }
        out.extend_from_slice(&if c[3] == 0 { [0; 4] } else { [(c[0] / c[3]) as u8, (c[1] / c[3]) as u8, (c[2] / c[3]) as u8, (c[3] / n) as u8] });
    } }
    (tw, th, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn smaller_and_upright() {
        // Left half red, right half clear.
        let px: Vec<u8> = (0..40 * 20).flat_map(|i| if i % 40 < 20 { [200, 10, 20, 255] } else { [0, 0, 0, 0] }).collect();
        let (w, h, s) = shrink(40, 20, px.clone(), 10);
        assert_eq!((w, h), (10, 5));
        assert_eq!((&s[..4], &s[36..40]), (&[200, 10, 20, 255][..], &[0, 0, 0, 0][..]));
        let (w, h, s) = shrink(40, 20, px.clone(), 3);
        assert_eq!((w, h), (3, 2));
        assert!((s[7] as i32 - 128).abs() < 3 && s[4] == 200);
        let (w, h, t) = upright(40, 20, px.clone(), 6);
        assert_eq!((w, h, &t[..3], t[(40 * 20 - 1) * 4 + 3]), (20, 40, &[200, 10, 20][..], 0));
        for k in 2..=8u32 { let (w, h, a) = upright(40, 20, px.clone(), k); let back = match k { 6 => 8, 8 => 6, k => k }; assert_eq!(upright(w, h, a, back), (40, 20, px.clone()), "{k}"); }
        let (w, h, c) = crop(40, 20, px, [0.25, 0.0, 0.75, 0.5]);
        assert_eq!((w, h, c[3], c[79]), (20, 10, 255, 0));
    }
}

#[cfg(test)]
mod hardening_tests {
    use super::*;
    fn temp()->std::path::PathBuf {std::env::temp_dir().join(format!("smock-io-test-{}-{}",std::process::id(),new_id()))}
    #[test] fn independent_outputs_and_failed_write_preserve_destination() {
        let dir=temp(); std::fs::create_dir_all(&dir).unwrap();
        let a=dir.join("same.smock");let b=dir.join("same.png");
        std::fs::write(&a,b"old doc").unwrap();
        std::fs::write(&b,b"old png").unwrap();
        let barrier=std::sync::Arc::new(std::sync::Barrier::new(2));
        std::thread::scope(|s|{
            let b1=barrier.clone();let a1=a.clone();
            s.spawn(move||atomic_output(&a1,|f|{b1.wait();f.write_all(b"new doc")}).unwrap());
            let b2=barrier.clone();let p=b.clone();
            s.spawn(move||atomic_output(&p,|f|{b2.wait();f.write_all(b"new png")}).unwrap());
        });
        assert_eq!(std::fs::read(&a).unwrap(),b"new doc");
        assert_eq!(std::fs::read(&b).unwrap(),b"new png");
        let r=atomic_output(&a,|f|{f.write_all(b"partial")?;Err(std::io::Error::other("failure"))});
        assert!(r.is_err());assert_eq!(std::fs::read(&a).unwrap(),b"new doc");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(),2);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test] fn old_revision_and_same_destination_lock_prevent_overwrite(){
        let dir=temp();std::fs::create_dir_all(&dir).unwrap();let p=dir.join("paint.smock");
        std::fs::write(&p,b"1").unwrap();let stale=stamp(&p).unwrap();
        atomic_output(&p,|f|f.write_all(b"newer")).unwrap();
        assert!(atomic_checked(&p,stale,|f|f.write_all(b"stale")).is_err());
        let lock=lock_for(&p).unwrap();
        assert!(atomic_output(&p,|f|f.write_all(b"concurrent")).is_err());
        drop(lock);assert_eq!(std::fs::read(&p).unwrap(),b"newer");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test] fn scaled_png_exact_pixels_and_budget(){
        assert!(export_dimensions(4096,4096,16).is_none());
        assert_eq!(export_dimensions(256,512,4),Some((1024,2048)));
        assert!(export_dimensions(u32::MAX,2,16).is_none());
        let p=[255,0,0,128,0,255,0,255];
        let enc=png_scaled(2,1,&p,true,2).unwrap();let (w,h,decoded)=picture(&enc,1024).unwrap();
        assert_eq!((w,h),(4,2));assert_eq!(decoded,[p[..4].repeat(2),p[4..].repeat(2)].concat().repeat(2));
    }
}
