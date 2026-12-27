//! Reads and writes .glb and .gltf. Only what painting needs is understood; everything else in the
//! file (bones, animations, names, other materials) is kept as it was and goes out again untouched.
use super::{Mesh, Source};
use glam::{Mat4, Quat, Vec2, Vec3};
use serde_json::{Value, json};
use std::{collections::HashMap, path::Path, sync::Arc};

/// The file a model came from.
pub struct Origin {
    pub json: Value,
    pub bin: Vec<u8>,
    /// For every run of triangles: which mesh and primitive of the file, its first triangle here, and its corners there.
    pub runs: Vec<Run>,
}
#[derive(Clone)]
pub struct Run { pub mesh: usize, pub prim: usize, pub first: usize, pub index: Vec<[u32; 3]> }

type Res<T> = Result<T, String>;

pub fn load(path: &Path) -> Res<Mesh> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    parse(&name, &data, path.parent())
}

pub fn parse(name: &str, data: &[u8], dir: Option<&Path>) -> Res<Mesh> {
    let (json, bin) = split(data)?;
    let mut buffers = vec![];
    for (i, b) in arr(&json, "buffers").iter().enumerate() {
        let want = b["byteLength"].as_u64().unwrap_or(0) as usize;
        let d = match b["uri"].as_str() {
            None if i == 0 => bin.to_vec(),
            Some(u) if u.starts_with("data:") => base64(u.split_once(',').ok_or("bad data in the file")?.1).ok_or("bad data in the file")?,
            Some(u) => {
                // Only a file next to the model, never a path that leads elsewhere.
                let u = u.replace("%20", " ");
                if u.contains("..") || u.contains(':') || u.starts_with(['/', '\\']) { return Err("the model points to a file outside of its folder".into()); }
                std::fs::read(dir.ok_or("a part of the model is missing")?.join(&u)).map_err(|e| format!("{u}: {e}"))?
            }
            None => return Err("a part of the model is missing".into()),
        };
        if d.len() < want { return Err("the model file is cut off".into()); }
        buffers.push(d);
    }
    for e in arr(&json, "extensionsRequired") {
        let e = e.as_str().unwrap_or("");
        if ["KHR_draco_mesh_compression", "EXT_meshopt_compression", "KHR_mesh_quantization"].contains(&e) { return Err("the model is compressed. Export it from Blender with Compression switched off".into()); }
    }
    let file = File { json: &json, buffers: &buffers };
    let (mut pos, mut tri, mut uv, mut normal, mut part, mut parts, mut runs) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    let nodes = arr(&json, "nodes");
    let roots: Vec<usize> = match json["scenes"][json["scene"].as_u64().unwrap_or(0) as usize]["nodes"].as_array() { Some(a) => a.iter().filter_map(|v| v.as_u64()).map(|v| v as usize).collect(), None => (0..nodes.len()).collect() };
    let mut stack: Vec<(usize, Mat4, u32)> = roots.into_iter().rev().map(|r| (r, Mat4::IDENTITY, 0)).collect();
    while let Some((n, up, deep)) = stack.pop() {
        let Some(node) = nodes.get(n) else { continue };
        if deep > 200 { return Err("the model's parts are nested in a circle".into()); }
        let m = up * matrix(node);
        for c in arr(node, "children").iter().rev() { if let Some(c) = c.as_u64() { stack.push((c as usize, m, deep + 1)); } }
        let Some(mesh) = node["mesh"].as_u64() else { continue };
        let mesh = mesh as usize;
        let label = node["name"].as_str().or(json["meshes"][mesh]["name"].as_str()).unwrap_or("Object").to_string();
        // Bones put a skinned mesh in place, not the node it hangs on.
        let m = if node["skin"].is_null() { m } else { Mat4::IDENTITY };
        let me = parts.len() as u16;
        parts.push(label);
        for (pi, p) in arr(&json["meshes"][mesh], "primitives").iter().enumerate() {
            let mode = p["mode"].as_u64().unwrap_or(4);
            if !(4..=6).contains(&mode) { continue; }
            let Some(a) = p["attributes"]["POSITION"].as_u64() else { continue };
            let pts = file.floats(a as usize, 3)?;
            let count = pts.len() / 3;
            let uvs = match p["attributes"]["TEXCOORD_0"].as_u64() { Some(a) => Some(file.floats(a as usize, 2)?), None => None };
            let nor = match p["attributes"]["NORMAL"].as_u64() { Some(a) => Some(file.floats(a as usize, 3)?), None => None };
            let flat: Vec<u32> = match p["indices"].as_u64() { Some(a) => file.ints(a as usize)?, None => (0..count as u32).collect() };
            let index: Vec<[u32; 3]> = match mode {
                4 => flat.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
                5 => (0..flat.len().saturating_sub(2)).map(|i| if i % 2 == 0 { [flat[i], flat[i + 1], flat[i + 2]] } else { [flat[i + 1], flat[i], flat[i + 2]] }).collect(),
                _ => (1..flat.len().saturating_sub(1)).map(|i| [flat[0], flat[i], flat[i + 1]]).collect(),
            };
            if index.iter().flatten().any(|i| *i as usize >= count) { return Err("the model file is damaged".into()); }
            let base = pos.len() as u32;
            let flip = m.determinant() < 0.0;
            let nm = m.inverse().transpose();
            pos.extend(pts.chunks_exact(3).map(|p| m.transform_point3(Vec3::new(p[0], p[1], p[2]))));
            if pos[base as usize..].iter().any(|p: &Vec3| !p.is_finite()) { return Err("the model has corners without a place".into()); }
            let first = tri.len();
            for t in &index {
                let o = if flip { [t[0], t[2], t[1]] } else { *t };
                tri.push(o.map(|i| i + base));
                uv.push(o.map(|i| uvs.as_ref().and_then(|u| Some(Vec2::new(*u.get(i as usize * 2)?, *u.get(i as usize * 2 + 1)?))).filter(|u| u.is_finite()).unwrap_or(Vec2::ZERO)));
                let face = { let [a, b, c] = o.map(|i| pos[(i + base) as usize]); (b - a).cross(c - a).normalize_or(Vec3::Y) };
                normal.push(o.map(|i| nor.as_ref().and_then(|n| { let i = i as usize * 3; Some(Vec3::new(*n.get(i)?, *n.get(i + 1)?, *n.get(i + 2)?)) }).map_or(face, |n| nm.transform_vector3(n).normalize_or(face))));
                part.push(me);
            }
            runs.push(Run { mesh, prim: pi, first, index: if flip { index.iter().map(|t| [t[0], t[2], t[1]]).collect() } else { index } });
        }
    }
    if tri.is_empty() { return Err("there is no model in this file".into()); }
    if tri.len() > 2_000_000 { return Err("the model has more than two million triangles, too many to paint on".into()); }
    // One buffer is simpler to write out again.
    let mut all = vec![];
    let mut json = json;
    let starts: Vec<usize> = buffers.iter().map(|b| { while all.len() % 4 != 0 { all.push(0); } let s = all.len(); all.extend_from_slice(b); s }).collect();
    if let Some(v) = json["bufferViews"].as_array_mut() { for b in v { let i = b["buffer"].as_u64().unwrap_or(0) as usize; let o = b["byteOffset"].as_u64().unwrap_or(0) as usize + starts.get(i).copied().unwrap_or(0); b["buffer"] = 0.into(); b["byteOffset"] = o.into(); } }
    json["buffers"] = json!([{ "byteLength": all.len() }]);
    Ok(Mesh::new(name.into(), pos, tri, uv, normal, part, parts, Source::Glb(Arc::new(Origin { json, bin: all, runs }))))
}

/// The pictures that go with a model, as finished PNG files.
#[derive(Default)]
pub struct Maps { pub color: Vec<u8>, pub orm: Option<Vec<u8>>, pub normal: Option<Vec<u8>>, pub glow: Option<Vec<u8>>, pub clear: bool }

/// The model with its paint, as one .glb.
pub fn save(m: &Mesh, maps: &Maps) -> Res<Vec<u8>> {
    let (mut json, mut bin) = match &m.from {
        Source::Glb(o) => rebuild(m, o)?,
        _ => fresh(m),
    };
    let mut view = |json: &mut Value, data: &[u8]| -> usize {
        while bin.len() % 4 != 0 { bin.push(0); }
        let v = json!({ "buffer": 0, "byteOffset": bin.len(), "byteLength": data.len() });
        bin.extend_from_slice(data);
        push(json, "bufferViews", v)
    };
    let base = sanitize(&m.name);
    let mut texture = |json: &mut Value, label: &str, png: &[u8]| -> usize {
        let v = view(json, png);
        let i = push(json, "images", json!({ "bufferView": v, "mimeType": "image/png", "name": format!("{base}_{label}") }));
        push(json, "textures", json!({ "source": i, "sampler": 0 }))
    };
    // What the file brought in the way of pictures is replaced by ours.
    for k in ["images", "textures", "samplers", "materials"] { if let Some(o) = json.as_object_mut() { o.remove(k); } }
    json["samplers"] = json!([{ "magFilter": 9729, "minFilter": 9987 }]);
    let color = texture(&mut json, "color", &maps.color);
    let mut mat = json!({ "name": base, "pbrMetallicRoughness": { "baseColorTexture": { "index": color }, "metallicFactor": 0.0, "roughnessFactor": 0.65 } });
    if let Some(p) = &maps.orm { let t = texture(&mut json, "orm", p); mat["pbrMetallicRoughness"]["metallicRoughnessTexture"] = json!({ "index": t }); mat["pbrMetallicRoughness"]["metallicFactor"] = json!(1.0); mat["pbrMetallicRoughness"]["roughnessFactor"] = json!(1.0); }
    if let Some(p) = &maps.normal { let t = texture(&mut json, "normal", p); mat["normalTexture"] = json!({ "index": t }); }
    if let Some(p) = &maps.glow { let t = texture(&mut json, "glow", p); mat["emissiveTexture"] = json!({ "index": t }); mat["emissiveFactor"] = json!([1.0, 1.0, 1.0]); }
    if maps.clear { mat["alphaMode"] = json!("MASK"); mat["alphaCutoff"] = json!(0.5); }
    json["materials"] = json!([mat]);
    if let Some(meshes) = json["meshes"].as_array_mut() { for me in meshes { if let Some(ps) = me["primitives"].as_array_mut() { for p in ps { p["material"] = 0.into(); if let Some(o) = p.as_object_mut() { o.remove("extensions"); } } } } }
    for k in ["extensionsUsed", "extensionsRequired"] { if let Some(a) = json[k].as_array_mut() { a.retain(|e| !e.as_str().unwrap_or("").starts_with("KHR_materials") && e != "KHR_texture_transform" && e != "EXT_texture_webp"); if a.is_empty() { json.as_object_mut().unwrap().remove(k); } } else if let Some(o) = json.as_object_mut() { o.remove(k); } }
    while bin.len() % 4 != 0 { bin.push(0); }
    json["buffers"] = json!([{ "byteLength": bin.len() }]);
    Ok(join(&json, &bin))
}

/// The file again, with new places in the picture. Corners that need more than one place are doubled,
/// together with everything else the file says about them.
fn rebuild(m: &Mesh, o: &Origin) -> Res<(Value, Vec<u8>)> {
    let mut json = o.json.clone();
    let mut bin = o.bin.clone();
    let mut done = std::collections::HashSet::new();
    for run in &o.runs {
        // The same mesh can stand in the scene several times; it has one set of places.
        if !done.insert((run.mesh, run.prim)) { continue; }
        let p = json["meshes"][run.mesh]["primitives"][run.prim].clone();
        let mut map: HashMap<(u32, u32, u32), u32> = HashMap::new();
        let mut old: Vec<u32> = vec![];
        let mut uv: Vec<f32> = vec![];
        let mut index: Vec<u32> = vec![];
        for (i, t) in run.index.iter().enumerate() {
            for (c, &corner) in t.iter().enumerate() {
                let q = m.uv[run.first + i][c];
                index.push(*map.entry((corner, q.x.to_bits(), q.y.to_bits())).or_insert_with(|| { old.push(corner); uv.extend([q.x, q.y]); old.len() as u32 - 1 }));
            }
        }
        // Turned over on reading if the object is mirrored: turn it back.
        if run_flipped(&o.json, run) { for t in index.chunks_exact_mut(3) { t.swap(1, 2); } }
        let file = File { json: &o.json, buffers: std::slice::from_ref(&o.bin) };
        let mut new = p.clone();
        for (k, a) in p["attributes"].as_object().into_iter().flatten() {
            if k.starts_with("TEXCOORD") || k == "TANGENT" { if let Some(o) = new["attributes"].as_object_mut() { o.remove(k); } continue; }
            let Some(a) = a.as_u64() else { continue };
            new["attributes"][k] = regather(&mut json, &mut bin, &file, a as usize, &old)?.into();
        }
        let v = add(&mut json, &mut bin, bytemuck::cast_slice(&uv), 34962);
        new["attributes"]["TEXCOORD_0"] = push(&mut json, "accessors", json!({ "bufferView": v, "componentType": 5126, "count": old.len(), "type": "VEC2" })).into();
        if let Some(ts) = p["targets"].as_array() {
            for (n, t) in ts.iter().enumerate() { for (k, a) in t.as_object().into_iter().flatten() {
                if k == "TANGENT" { if let Some(o) = new["targets"][n].as_object_mut() { o.remove(k); } continue; }
                if let Some(a) = a.as_u64() { new["targets"][n][k] = regather(&mut json, &mut bin, &file, a as usize, &old)?.into(); }
            } }
        }
        let v = add(&mut json, &mut bin, bytemuck::cast_slice(&index), 34963);
        new["indices"] = push(&mut json, "accessors", json!({ "bufferView": v, "componentType": 5125, "count": index.len(), "type": "SCALAR" })).into();
        new["mode"] = 4.into();
        json["meshes"][run.mesh]["primitives"][run.prim] = new;
    }
    Ok(compact(json, bin))
}
fn run_flipped(json: &Value, run: &Run) -> bool {
    fn walk(json: &Value, n: usize, up: Mat4, mesh: usize, deep: u32) -> Option<bool> {
        let node = &json["nodes"][n];
        let m = up * matrix(node);
        if node["mesh"].as_u64() == Some(mesh as u64) { return Some(node["skin"].is_null() && m.determinant() < 0.0); }
        if deep > 200 { return None; }
        arr(node, "children").iter().filter_map(|c| c.as_u64()).find_map(|c| walk(json, c as usize, m, mesh, deep + 1))
    }
    let roots: Vec<usize> = match json["scenes"][json["scene"].as_u64().unwrap_or(0) as usize]["nodes"].as_array() { Some(a) => a.iter().filter_map(|v| v.as_u64()).map(|v| v as usize).collect(), None => (0..arr(json, "nodes").len()).collect() };
    roots.into_iter().find_map(|r| walk(json, r, Mat4::IDENTITY, run.mesh, 0)).unwrap_or(false)
}

/// Copies the values of one accessor for the corners in `old`, in that order.
fn regather(json: &mut Value, bin: &mut Vec<u8>, file: &File<'_>, a: usize, old: &[u32]) -> Res<usize> {
    let acc = &file.json["accessors"][a];
    let (data, stride, size, _) = file.raw(a)?;
    let mut out = Vec::with_capacity(old.len() * size.next_multiple_of(4));
    for &i in old {
        let s = i as usize * stride;
        match data.as_ref() { Some(d) => out.extend_from_slice(d.get(s..s + size).ok_or("the model file is damaged")?), None => out.extend(std::iter::repeat_n(0, size)) }
        while out.len() % 4 != 0 { out.push(0); }
    }
    let mut n = json!({ "componentType": acc["componentType"], "type": acc["type"], "count": old.len() });
    if acc["normalized"] == true { n["normalized"] = true.into(); }
    if acc["sparse"].is_null() { for k in ["min", "max"] { if !acc[k].is_null() { n[k] = acc[k].clone(); } } }
    let v = add(json, bin, &out, 34962);
    if !size.is_multiple_of(4) { json["bufferViews"][v]["byteStride"] = size.next_multiple_of(4).into(); }
    n["bufferView"] = v.into();
    Ok(push(json, "accessors", n))
}

/// A new file for a model that did not come from one.
fn fresh(m: &Mesh) -> (Value, Vec<u8>) {
    let mut json = json!({ "asset": { "version": "2.0", "generator": format!("{} {}", crate::brand::NAME, crate::brand::VERSION) }, "scene": 0, "scenes": [{ "nodes": [] }], "nodes": [], "meshes": [], "accessors": [], "bufferViews": [] });
    let mut bin = vec![];
    for (pi, name) in m.parts.iter().enumerate() {
        let mut map: HashMap<[u32; 8], u32> = HashMap::new();
        let (mut p, mut n, mut u, mut index) = (vec![], vec![], vec![], vec![]);
        for t in (0..m.len()).filter(|t| m.part[*t] as usize == pi) {
            for c in 0..3 {
                let (a, b, q) = (m.pos[m.tri[t][c] as usize], m.normal[t][c], m.uv[t][c]);
                let k = [a.x, a.y, a.z, b.x, b.y, b.z, q.x, q.y].map(f32::to_bits);
                index.push(*map.entry(k).or_insert_with(|| { p.extend(a.to_array()); n.extend(b.to_array()); u.extend(q.to_array()); (p.len() / 3 - 1) as u32 }));
            }
        }
        if index.is_empty() { continue; }
        let (lo, hi) = p.chunks_exact(3).fold(([f32::MAX; 3], [f32::MIN; 3]), |(mut a, mut b), v| { for i in 0..3 { a[i] = a[i].min(v[i]); b[i] = b[i].max(v[i]); } (a, b) });
        let count = p.len() / 3;
        let v = add(&mut json, &mut bin, bytemuck::cast_slice(&p), 34962);
        let ap = push(&mut json, "accessors", json!({ "bufferView": v, "componentType": 5126, "count": count, "type": "VEC3", "min": lo, "max": hi }));
        let v = add(&mut json, &mut bin, bytemuck::cast_slice(&n), 34962);
        let an = push(&mut json, "accessors", json!({ "bufferView": v, "componentType": 5126, "count": count, "type": "VEC3" }));
        let v = add(&mut json, &mut bin, bytemuck::cast_slice(&u), 34962);
        let au = push(&mut json, "accessors", json!({ "bufferView": v, "componentType": 5126, "count": count, "type": "VEC2" }));
        let v = add(&mut json, &mut bin, bytemuck::cast_slice(&index), 34963);
        let ai = push(&mut json, "accessors", json!({ "bufferView": v, "componentType": 5125, "count": index.len(), "type": "SCALAR" }));
        let me = push(&mut json, "meshes", json!({ "name": name, "primitives": [{ "attributes": { "POSITION": ap, "NORMAL": an, "TEXCOORD_0": au }, "indices": ai }] }));
        let no = push(&mut json, "nodes", json!({ "name": name, "mesh": me }));
        json["scenes"][0]["nodes"].as_array_mut().unwrap().push(no.into());
    }
    (json, bin)
}

/// Leaves out the data nothing points to any more.
fn compact(mut json: Value, bin: Vec<u8>) -> (Value, Vec<u8>) {
    let mut acc_used = std::collections::BTreeSet::new();
    fn mark(v: &Value, s: &mut std::collections::BTreeSet<usize>) { for a in v.as_object().into_iter().flatten().filter_map(|(_, a)| a.as_u64()) { s.insert(a as usize); } }
    for m in arr(&json, "meshes") { for p in arr(m, "primitives") { mark(&p["attributes"], &mut acc_used); if let Some(i) = p["indices"].as_u64() { acc_used.insert(i as usize); } for t in arr(p, "targets") { mark(t, &mut acc_used); } } }
    for s in arr(&json, "skins") { if let Some(i) = s["inverseBindMatrices"].as_u64() { acc_used.insert(i as usize); } }
    for a in arr(&json, "animations") { for s in arr(a, "samplers") { for k in ["input", "output"] { if let Some(i) = s[k].as_u64() { acc_used.insert(i as usize); } } } }
    let acc_map: HashMap<usize, usize> = acc_used.iter().enumerate().map(|(n, o)| (*o, n)).collect();
    let mut accs: Vec<Value> = acc_used.iter().map(|i| json["accessors"][*i].clone()).collect();
    let (mut views, mut out, mut view_map) = (vec![], vec![], HashMap::new());
    let mut take = |i: &mut Value| {
        let Some(o) = i.as_u64() else { return };
        let n = *view_map.entry(o).or_insert_with(|| {
            let mut v = json["bufferViews"][o as usize].clone();
            let (s, l) = (v["byteOffset"].as_u64().unwrap_or(0) as usize, v["byteLength"].as_u64().unwrap_or(0) as usize);
            while out.len() % 4 != 0 { out.push(0u8); }
            v["byteOffset"] = out.len().into();
            out.extend_from_slice(bin.get(s..s + l).unwrap_or(&[]));
            views.push(v);
            views.len() - 1
        });
        *i = n.into();
    };
    for a in &mut accs { if !a["bufferView"].is_null() { take(&mut a["bufferView"]); } if !a["sparse"].is_null() { take(&mut a["sparse"]["indices"]["bufferView"]); take(&mut a["sparse"]["values"]["bufferView"]); } }
    let fix = |v: &mut Value| if let Some(i) = v.as_u64() { *v = acc_map[&(i as usize)].into(); };
    fn each(v: &mut Value, f: &dyn Fn(&mut Value)) { if let Some(o) = v.as_object_mut() { for (_, a) in o.iter_mut() { f(a); } } }
    if let Some(ms) = json["meshes"].as_array_mut() { for m in ms { if let Some(ps) = m["primitives"].as_array_mut() { for p in ps { each(&mut p["attributes"], &fix); if !p["indices"].is_null() { fix(&mut p["indices"]); } if let Some(ts) = p["targets"].as_array_mut() { for t in ts { each(t, &fix); } } } } } }
    if let Some(s) = json["skins"].as_array_mut() { for s in s { if !s["inverseBindMatrices"].is_null() { fix(&mut s["inverseBindMatrices"]); } } }
    if let Some(a) = json["animations"].as_array_mut() { for a in a { if let Some(s) = a["samplers"].as_array_mut() { for s in s { fix(&mut s["input"]); fix(&mut s["output"]); } } } }
    json["accessors"] = accs.into();
    json["bufferViews"] = views.into();
    (json, out)
}

struct File<'a> { json: &'a Value, buffers: &'a [Vec<u8>] }
impl File<'_> {
    /// Bytes of an accessor (none = all zero), distance between values, size of one, their count.
    fn raw(&self, a: usize) -> Res<(Option<std::borrow::Cow<'_, [u8]>>, usize, usize, usize)> {
        let bad = "the model file is damaged";
        let acc = arr(self.json, "accessors").get(a).ok_or(bad)?;
        let count = acc["count"].as_u64().ok_or(bad)? as usize;
        let n = match acc["type"].as_str() { Some("SCALAR") => 1, Some("VEC2") => 2, Some("VEC3") => 3, Some("VEC4") | Some("MAT2") => 4, Some("MAT3") => 9, Some("MAT4") => 16, _ => return Err(bad.into()) };
        let size = n * match acc["componentType"].as_u64() { Some(5120 | 5121) => 1, Some(5122 | 5123) => 2, Some(5125 | 5126) => 4, _ => return Err(bad.into()) };
        let look = |v: &Value, extra: usize, want: usize| -> Res<&[u8]> {
            let v = arr(self.json, "bufferViews").get(v.as_u64().ok_or(bad)? as usize).ok_or(bad)?;
            let b = self.buffers.get(v["buffer"].as_u64().unwrap_or(0) as usize).ok_or(bad)?;
            let s = v["byteOffset"].as_u64().unwrap_or(0) as usize;
            let e = s.checked_add(v["byteLength"].as_u64().ok_or(bad)? as usize).ok_or(bad)?;
            let d = b.get(s..e).ok_or(bad)?.get(extra..).ok_or(bad)?;
            if d.len() < want { return Err(bad.into()); }
            Ok(d)
        };
        let off = acc["byteOffset"].as_u64().unwrap_or(0) as usize;
        let mut stride = size;
        let mut data = None;
        if !acc["bufferView"].is_null() {
            stride = self.json["bufferViews"][acc["bufferView"].as_u64().unwrap_or(0) as usize]["byteStride"].as_u64().map_or(size, |s| s as usize).max(size);
            let want = if count == 0 { 0 } else { (count - 1).checked_mul(stride).and_then(|x| x.checked_add(size)).ok_or(bad)? };
            data = Some(std::borrow::Cow::Borrowed(look(&acc["bufferView"], off, want)?));
        }
        let sp = &acc["sparse"];
        if !sp.is_null() {
            let k = sp["count"].as_u64().ok_or(bad)? as usize;
            let is = match sp["indices"]["componentType"].as_u64() { Some(5121) => 1, Some(5123) => 2, Some(5125) => 4, _ => return Err(bad.into()) };
            let idx = look(&sp["indices"]["bufferView"], sp["indices"]["byteOffset"].as_u64().unwrap_or(0) as usize, k * is)?;
            let val = look(&sp["values"]["bufferView"], sp["values"]["byteOffset"].as_u64().unwrap_or(0) as usize, k * size)?;
            let mut d = data.map_or_else(|| vec![0; count * stride], |d| d.into_owned());
            for i in 0..k {
                let at = idx[i * is..(i + 1) * is].iter().rev().fold(0usize, |a, b| a << 8 | *b as usize);
                if at >= count { return Err(bad.into()); }
                d[at * stride..at * stride + size].copy_from_slice(&val[i * size..(i + 1) * size]);
            }
            data = Some(std::borrow::Cow::Owned(d));
        }
        Ok((data, stride, size, count))
    }
    fn floats(&self, a: usize, n: usize) -> Res<Vec<f32>> {
        let (data, stride, size, count) = self.raw(a)?;
        let Some(d) = data else { return Ok(vec![0.0; count * n]) };
        let kind = self.json["accessors"][a]["componentType"].as_u64().unwrap_or(0);
        let one = size / n;
        if one * n != size || one == 0 { return Err("the model file is damaged".into()); }
        let mut out = Vec::with_capacity(count * n);
        for i in 0..count { for c in 0..n {
            let b = &d[i * stride + c * one..][..one];
            out.push(match kind { 5126 => f32::from_le_bytes(b.try_into().unwrap()), 5121 => b[0] as f32 / 255.0, 5123 => u16::from_le_bytes(b.try_into().unwrap()) as f32 / 65535.0, 5120 => (b[0] as i8 as f32 / 127.0).max(-1.0), 5122 => (i16::from_le_bytes(b.try_into().unwrap()) as f32 / 32767.0).max(-1.0), _ => return Err("the model file is damaged".into()) });
        } }
        Ok(out)
    }
    fn ints(&self, a: usize) -> Res<Vec<u32>> {
        let (data, stride, size, count) = self.raw(a)?;
        let d = data.ok_or("the model file is damaged")?;
        Ok((0..count).map(|i| d[i * stride..][..size].iter().rev().fold(0u32, |a, b| a << 8 | *b as u32)).collect())
    }
}

fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] { v[k].as_array().map_or(&[], |a| a.as_slice()) }
fn push(json: &mut Value, k: &str, v: Value) -> usize { if !json[k].is_array() { json[k] = json!([]); } let a = json[k].as_array_mut().unwrap(); a.push(v); a.len() - 1 }
fn add(json: &mut Value, bin: &mut Vec<u8>, data: &[u8], target: u32) -> usize {
    while !bin.len().is_multiple_of(4) { bin.push(0); }
    let v = json!({ "buffer": 0, "byteOffset": bin.len(), "byteLength": data.len(), "target": target });
    bin.extend_from_slice(data);
    push(json, "bufferViews", v)
}
fn matrix(n: &Value) -> Mat4 {
    let f = |k: &str| n[k].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect::<Vec<_>>());
    if let Some(m) = f("matrix").filter(|m| m.len() == 16) { return Mat4::from_cols_slice(&m); }
    let t = f("translation").filter(|v| v.len() == 3).map_or(Vec3::ZERO, |v| Vec3::from_slice(&v));
    let r = f("rotation").filter(|v| v.len() == 4).map_or(Quat::IDENTITY, |v| Quat::from_slice(&v).normalize());
    let s = f("scale").filter(|v| v.len() == 3).map_or(Vec3::ONE, |v| Vec3::from_slice(&v));
    Mat4::from_scale_rotation_translation(s, r, t)
}
pub fn sanitize(s: &str) -> String { let s: String = s.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect(); if s.is_empty() { "model".into() } else { s } }

fn split(data: &[u8]) -> Res<(Value, &[u8])> {
    let bad = "this is not a .glb or .gltf file";
    if !data.starts_with(b"glTF") { return Ok((serde_json::from_slice(data).map_err(|_| bad)?, &[])); }
    let word = |i: usize| data.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    if word(4) != Some(2) { return Err("this .glb is of an older kind. Export it as glTF 2.0".into()); }
    let (mut at, mut json, mut bin) = (12, None, &data[..0]);
    while let (Some(n), Some(kind)) = (word(at), word(at + 4)) {
        let part = data.get(at + 8..at + 8 + n).ok_or("the model file is cut off")?;
        if kind == 0x4E4F_534A { json = Some(serde_json::from_slice(part).map_err(|_| bad)?); } else if kind == 0x004E_4942 && bin.is_empty() { bin = part; }
        at += 8 + n.next_multiple_of(4);
    }
    Ok((json.ok_or(bad)?, bin))
}
fn join(json: &Value, bin: &[u8]) -> Vec<u8> {
    let mut j = serde_json::to_vec(json).unwrap();
    while j.len() % 4 != 0 { j.push(b' '); }
    let mut out = Vec::with_capacity(28 + j.len() + bin.len());
    out.extend(b"glTF"); out.extend(2u32.to_le_bytes()); out.extend(((28 + j.len() + bin.len()) as u32).to_le_bytes());
    out.extend((j.len() as u32).to_le_bytes()); out.extend(b"JSON"); out.extend(j);
    out.extend((bin.len() as u32).to_le_bytes()); out.extend(b"BIN\0"); out.extend(bin);
    out
}
fn base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut n) = (0u32, 0);
    for b in s.bytes() {
        let v = match b { b'A'..=b'Z' => b - b'A', b'a'..=b'z' => b - b'a' + 26, b'0'..=b'9' => b - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, b'=' | b'\n' | b'\r' => continue, _ => return None };
        acc = acc << 6 | v as u32; n += 6;
        if n >= 8 { n -= 8; out.push((acc >> n) as u8); }
    }
    Some(out)
}
