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
type Res<T> = Result<T, String>;

#[derive(Serialize, Deserialize)]
struct Doc { w: u32, h: u32, tiling: bool, active: u32, layers: Vec<LayerD>, #[serde(default)] pictures: Vec<PicD>, #[serde(default)] mesh: Option<MeshD>, blobs: Vec<u32>, #[serde(default)] extra: serde_json::Value }
#[derive(Serialize, Deserialize)]
struct LayerD { id: u32, name: String, visible: bool, opacity: f32, blend: Blend, clip: bool, lock: bool, mat: Material, kind: KindD, /// Tile number, then a blob, or a colour.
    cels: Vec<(u32, CelD)> }
#[derive(Serialize, Deserialize, Clone, Copy)]
enum CelD { #[serde(rename = "b")] Blob(u32), #[serde(rename = "c")] Color(u32) }
#[derive(Serialize, Deserialize)]
enum KindD { Paint, Vector(Vec<Shape>), Sticker { picture: usize, place: Place, mirror: bool, crisp: bool } }
#[derive(Serialize, Deserialize)]
struct PicD { name: String, w: u32, h: u32, blob: u32 }
#[derive(Serialize, Deserialize)]
struct MeshD { name: String, parts: Vec<String>, points: u32, tris: u32, blob: u32, from: FromD }
#[derive(Serialize, Deserialize)]
enum FromD { None, Glb { json: u32, json_len: u32, bin: u32, bin_len: u32, runs: Vec<(u32, u32, u32, u32)>, index: u32 }, Blender(Vec<(String, u32, u32, u32, u32)>) }

/// A picture ready to be written: plain data that can go to another thread.
pub struct Packed { json: Vec<u8>, blobs: Vec<Arc<[u8]>> }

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
        // Shapes and stickers are drawn anew on opening.
        let cels = if matches!(l.kind, Kind::Paint) {
            l.cels.iter().enumerate().filter_map(|(i, c)| match c { Cel::Empty => None, Cel::Solid(v) => Some((i as u32, CelD::Color(u32::from_le_bytes(*v)))), Cel::Full(t) => t.packed().map(|b| (i as u32, CelD::Blob(sink.put(b)))) }).collect()
        } else { vec![] };
        LayerD { id: l.id, name: l.name.clone(), visible: l.visible, opacity: l.opacity, blend: l.blend, clip: l.clip, lock: l.lock, mat: l.mat, kind, cels }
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
    let doc = Doc { w: s.w, h: s.h, tiling: s.tiling, active: s.active, layers, pictures, mesh, blobs: sink.blobs.iter().map(|b| b.len() as u32).collect(), extra };
    kept.map.retain(|_, e| std::mem::take(&mut e.2));
    Packed { json: serde_json::to_vec(&doc).unwrap(), blobs: sink.blobs }
}

/// Writes next to the old file first and swaps the two at the end, so a crash never leaves half a file.
pub fn write(path: &Path, p: &Packed) -> Res<()> {
    let go = || -> std::io::Result<()> {
        if let Some(d) = path.parent() { std::fs::create_dir_all(d)?; }
        let tmp = path.with_extension("part");
        let mut f = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&tmp)?);
        f.write_all(NAME)?;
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

/// Reads a file. The second part is whatever the app stored beside the picture.
pub fn read(path: &Path, pool: &Pool) -> Res<(State, serde_json::Value)> {
    let bad = || "the file is damaged".to_string();
    let mut data = vec![];
    std::fs::File::open(path).and_then(|mut f| f.read_to_end(&mut data)).map_err(|e| e.to_string())?;
    if !data.starts_with(&NAME[..5]) { return Err(format!("this is not a {} file", crate::brand::NAME)); }
    if data[..8] != NAME[..] { return Err("the file was made by a newer version".into()); }
    let n = u64::from_le_bytes(data.get(8..16).ok_or_else(bad)?.try_into().unwrap()) as usize;
    let d: Doc = serde_json::from_slice(data.get(16..16usize.checked_add(n).ok_or_else(bad)?).ok_or_else(bad)?).map_err(|_| bad())?;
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
        let kind = match l.kind { KindD::Paint => Kind::Paint, KindD::Vector(v) => Kind::Vector(Rc::new(v)), KindD::Sticker { picture, place, mirror, crisp } => Kind::Sticker(Rc::new(Sticker { picture: pics.get(picture).ok_or_else(bad)?.clone(), place, mirror, crisp })) };
        s.layers.push(Rc::new(Layer { id: l.id, name: l.name, visible: l.visible, opacity: l.opacity, blend: l.blend, clip: l.clip, lock: l.lock, kind, mat: l.mat, cels: Rc::new(cels) }));
    }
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
    Ok((s, d.extra))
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

/// A PNG or JPEG as straight RGBA.
pub fn picture(data: &[u8], max: u32) -> Res<(u32, u32, Vec<u8>)> {
    let bad = "this image can't be read. PNG and JPEG work";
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
        return Ok((w as u32, h as u32, px));
    }
    Err(bad.into())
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
