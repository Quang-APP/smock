//! Filling, picking out and picking up: everything that looks at pixels.
use super::*;
use glam::Vec3;
/// A bounded shared readback for repeated wand/selection actions on unchanged pixels.
pub(super) struct PlainCache {key:(u64,u64,u32),px:Arc<[u8]>}

/// The pixels that hang together with one and look like it. 255 inside, less on the soft edge.
/// `across`: pixels that touch on the model though they lie apart in the picture.
fn flood(px: &[u8], w: usize, h: usize, x: usize, y: usize, tol: f32, tiling: bool, soft: bool, allowed: Option<&dyn Fn(usize) -> bool>, across: &[[usize; 2]]) -> Vec<u8> {
    let of = |i: usize| -> [i32; 4] { let p = &px[i * 4..i * 4 + 4]; [p[0] as i32, p[1] as i32, p[2] as i32, p[3] as i32] };
    let c = of(y * w + x);
    let limit = (tol * 255.0) as i32;
    let far = |i: usize| -> i32 { let p = of(i); (0..4).map(|k| (p[k] - c[k]).abs()).max().unwrap() };
    let ok = |i: usize| far(i) <= limit && allowed.is_none_or(|a| a(i));
    let mut out = vec![0u8; w * h];
    let mut todo = vec![(x, y)];let(mut min_x,mut min_y,mut max_x,mut max_y)=(w,h,0usize,0usize);
    // Row by row: fast on large even areas.
    loop {
        if todo.is_empty() {
            for [a, b] in across { for (a, b) in [(*a, *b), (*b, *a)] { if out[a] != 0 && out[b] == 0 && ok(b) { todo.push((b % w, b / w)); } } }
        }
        let Some((x, y)) = todo.pop() else { break };
        if out[y * w + x] != 0 || !ok(y * w + x) { continue; }
        let (mut a, mut b) = (x, x);
        while a > 0 && out[y * w + a - 1] == 0 && ok(y * w + a - 1) { a -= 1; }
        while b + 1 < w && out[y * w + b + 1] == 0 && ok(y * w + b + 1) { b += 1; }
        out[y * w + a..=y * w + b].fill(255);min_x=min_x.min(a);max_x=max_x.max(b+1);min_y=min_y.min(y);max_y=max_y.max(y+1);
        if tiling { if a == 0 { todo.push((w - 1, y)); } if b == w - 1 { todo.push((0, y)); } }
        for ny in [if y > 0 { Some(y - 1) } else if tiling { Some(h - 1) } else { None }, if y + 1 < h { Some(y + 1) } else if tiling { Some(0) } else { None }].into_iter().flatten() {
            let mut open = false;
            for i in a..=b { let k = ny * w + i; let good = out[k] == 0 && ok(k); if good && !open { todo.push((i, ny)); } open = good; }
        }
    }
    if soft && max_x>min_x && max_y>min_y {
        // A marked fringe is 160, not an interior 255, so it cannot spread.
        // Scan only the occupied bounds plus one pixel; no full-size mask clone.
        for y in min_y.saturating_sub(1)..(max_y+1).min(h) { for x in min_x.saturating_sub(1)..(max_x+1).min(w) {
            let i=y*w+x;if out[i]!=0||allowed.is_some_and(|a|!a(i)){continue;}
            let near=(x>0&&out[i-1]==255)||(x+1<w&&out[i+1]==255)||(y>0&&out[i-w]==255)||(y+1<h&&out[i+w]==255);if near{out[i]=160;}
        }}
    }
    out
}

/// How much of each pixel lies inside a closed line.
pub fn inside(w: u32, h: u32, pts: &[Vec2], crisp: bool) -> Vec<u8> {
    use tiny_skia as sk;
    let mut b = sk::PathBuilder::new();
    let Some(f) = pts.first() else { return vec![0; (w * h) as usize] };
    b.move_to(f.x, f.y);
    for p in &pts[1..] { b.line_to(p.x, p.y); }
    b.close();
    let mut m = sk::Mask::new(w, h).unwrap();
    if let Some(p) = b.finish() { m.fill_path(&p, sk::FillRule::Winding, !crisp, sk::Transform::identity()); }
    m.data().to_vec()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How { New, Add, Less }

impl Studio {
    /// The whole picture as it is seen.
    fn seen(&mut self) -> Vec<u8> { self.engine.update(); let (w, h) = (self.engine.state.w, self.engine.state.h); self.gpu.read(&self.engine.comp.color, 0, 0, 0, 0, w, h) }

    /// The same without shade and light laid over it: a shaded crease is no border for a fill.
    fn plain(&mut self)->Arc<[u8]>{
        use crate::engine::doc::Blend;
        self.engine.update();let key=(self.doc.as_ref().map_or(0,|d|d.identity),self.engine.comp.version,self.engine.state.active);
        if let Some(c)=&self.plain_cache && c.key==key{return c.px.clone();}self.plain_cache=None;
        let mut plain=self.engine.state.clone();
        let filtered=plain.layers.iter().any(|l|l.visible && l.blend!=Blend::Normal && l.id!=plain.active);
        let px:Arc<[u8]>=if !filtered{self.seen().into()}else{let active=plain.active;for l in &mut plain.layers {if l.blend!=Blend::Normal && l.id!=active{std::rc::Rc::make_mut(l).visible=false;}}self.engine.comp.read_composite(&self.engine.pipes,&self.engine.pool,&plain,false).into()};
        if px.len()<=32*1024*1024{self.plain_cache=Some(PlainCache{key,px:px.clone()});}px
    }

    /// Triangles that belong with one: the flat face it is part of, or everything that hangs together.
    fn group(&self, t: usize, piece: bool) -> Vec<bool> {
        let m = self.engine.state.mesh.as_ref().unwrap();
        let ids = &m.pieces().0;
        if piece { return ids.iter().map(|i| *i == ids[t]).collect(); }
        let mut out = vec![false; m.len()];
        out[t] = true;
        let key = |p: Vec3| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
        let mut edges: std::collections::HashMap<_, Vec<usize>> = Default::default();
        let edge = |t: usize, e: usize| { let c = m.corners(t); let (a, b) = (key(c[e]), key(c[(e + 1) % 3])); if a < b { (a, b) } else { (b, a) } };
        for i in 0..m.len() { if ids[i] == ids[t] { for e in 0..3 { edges.entry(edge(i, e)).or_default().push(i); } } }
        let mut todo = vec![t];
        while let Some(i) = todo.pop() { for e in 0..3 { for &o in &edges[&edge(i, e)] { if !out[o] && m.face_normal(o).dot(m.face_normal(i)) > 0.9995 { out[o] = true; todo.push(o); } } } }
        out
    }
    fn mask_of(&mut self, tris: &[bool]) -> Vec<u8> { let o = self.owners().unwrap(); o.iter().map(|t| if tris.get(*t as usize).copied().unwrap_or(false) { 255 } else { 0 }).collect() }
    /// Under the pen: the pixel, and the triangle if there is a model.
    fn under(&mut self, at: Vec2) -> Option<(usize, usize, Option<usize>)> {
        let (w, h) = (self.engine.state.w as f32, self.engine.state.h as f32);
        if self.over_space(at) { let (t, p, _) = self.aim(at)?; let m = self.engine.state.mesh.clone()?; let q = m.uv_at(t, p) * vec2(w, h); return Some((q.x.clamp(0.0, w - 1.0) as usize, q.y.clamp(0.0, h - 1.0) as usize, Some(t))); }
        let q = self.on_sheet(at)?;
        if q.x < 0.0 || q.y < 0.0 || q.x >= w || q.y >= h { return None; }
        let t = self.owners().and_then(|o| o.get(q.y as usize * w as usize + q.x as usize).copied()).filter(|t| *t != u32::MAX);
        Some((q.x as usize, q.y as usize, t.map(|t| t as usize)))
    }
    fn area(&mut self, at: Vec2, kind: FillKind) -> Option<Vec<u8>> {
        let (w, h) = (self.engine.state.w as usize, self.engine.state.h as usize);
        if kind == FillKind::All { return Some(vec![255; w * h]); }
        let (x, y, t) = self.under(at)?;
        match (kind, t) {
            (FillKind::Face | FillKind::Piece, Some(t)) => { let g = self.group(t, kind == FillKind::Piece); Some(self.mask_of(&g)) }
            _ => {
                let px = self.plain();
                let own = self.owners();
                // Gutters between the pieces belong to nobody: a fill stays on the surface.
                let on = own.as_ref().map(|o| { let o = o.clone(); let inside = o[y * w + x] != u32::MAX; move |i: usize| (o[i] != u32::MAX) == inside });
                let across = match (&self.engine.state.mesh, t) { (Some(m), Some(_)) => m.joints(w as u32, h as u32), _ => vec![] };
                Some(flood(&px, w, h, x, y, self.set.tolerance, self.engine.state.tiling, !self.crisp(), on.as_ref().map(|f| f as &dyn Fn(usize) -> bool), &across))
            }
        }
    }
    pub fn fill_at(&mut self, at: Vec2, erase: bool) {
        if !self.engine.state.active_visible(){self.say(tr("This layer is hidden. Show it or pick another one"));return;}
        if self.engine.state.layer().is_some_and(|l| l.adjustment().is_some()) { self.say(tr("Choose a paint layer, or edit the adjustment's mask.")); return; }
        let kind = if self.has_model() { self.set.fill } else if self.set.fill == FillKind::All { FillKind::All } else { FillKind::Area };
        let Some(m) = self.area(at, kind) else { return };
        let ink = self.ink();
        self.engine.fill(if erase { "Clear" } else { "Fill" }, &m, &ink, 1.0, erase);
        self.used(self.set.color);
    }
    /// Everything that is picked, or the whole layer, gets the colour.
    pub fn fill_picked(&mut self) {
        if !self.engine.state.active_visible(){self.say(tr("This layer is hidden. Show it or pick another one"));return;}
        if self.engine.state.layer().is_some_and(|l| l.adjustment().is_some()) { self.say(tr("Choose a paint layer, or edit the adjustment's mask.")); return; }
        self.settle_down(); let m = self.engine.picked(); let ink = self.ink(); self.engine.fill("Fill", &m, &ink, 1.0, false); self.used(self.set.color); }

    fn join(&mut self, new: Vec<u8>, how: How) {
        let (w, h) = (self.engine.state.w, self.engine.state.h);
        let px = match (how, &self.engine.state.sel) {
            (How::New, _) | (How::Add, None) => new,
            (How::Add, Some(s)) => s.px.iter().zip(&new).map(|(a, b)| *a.max(b)).collect(),
            (How::Less, None) => new.iter().map(|b| 255 - b).collect(),
            (How::Less, Some(s)) => s.px.iter().zip(&new).map(|(a, b)| (*a).min(255 - b)).collect(),
        };
        self.select(if how==How::Less {Some(Selection::explicit(w,h,px))}else{Selection::new(w,h,px)});
    }
    pub fn wand(&mut self, at: Vec2, how: How) {
        let kind = if self.has_model() && self.over_space(at) && self.set.fill == FillKind::All { FillKind::Piece } else if self.has_model() { self.set.fill } else { FillKind::Area };
        match self.area(at, kind) { Some(m) => { let m = m.into_iter().map(|v| if v > 0 { 255 } else { 0 }).collect(); self.join(m, how); } None => if how == How::New { self.select(None); } }
    }
    /// A closed line around a part. `pts` in the window; on the model it takes what can be seen inside.
    pub fn around(&mut self, pts: &[Vec2], how: How) {
        let (w, h) = (self.engine.state.w, self.engine.state.h);
        let Some(first) = pts.first().copied() else { return };
        let m = if self.over_space(first) {
            let Some(area) = self.space_area else { return };
            let mesh = self.engine.state.mesh.clone().unwrap();
            let line: Vec<Vec2> = pts.iter().map(|p| *p - vec2(area[0], area[1])).collect();
            let (aw, ah) = (area[2].max(1.0) as u32, area[3].max(1.0) as u32);
            let stencil = inside(aw, ah, &line, true);
            let (a, b) = mesh.bounds();
            let k = self.cam.matrix(area[2], area[3], (b - a).length());
            let eye = self.cam.eye();
            let near = (b - a).length() * 2e-3;
            mesh.ray(eye, Vec3::X);
            let mesh = &*mesh;
            mesh.bake(w, h, 0u8, |t, wt| {
                let c = mesh.corners(t);
                let p = c[0] * wt.x + c[1] * wt.y + c[2] * wt.z;
                let v = eye - p;
                if mesh.face_normal(t).dot(v) <= 0.0 { return 0; }
                let q = k.project_point3(p);
                let (x, y) = ((q.x * 0.5 + 0.5) * aw as f32, (0.5 - q.y * 0.5) * ah as f32);
                if x < 0.0 || y < 0.0 || x >= aw as f32 || y >= ah as f32 || stencil[(y as u32 * aw + x as u32) as usize] == 0 { return 0; }
                // Something in front of it?
                let d = v.length();
                match mesh.ray(eye, -v / d) { Some((_, hit)) if hit < d - near => 0, _ => 255 }
            })
        } else {
            let line: Vec<Vec2> = pts.iter().filter_map(|p| self.on_sheet(*p)).collect();
            inside(w, h, &line, self.crisp())
        };
        if how == How::New && !m.iter().any(|v| *v > 0) { self.select(None); } else { self.join(m, how); }
    }

    pub fn color_under(&mut self, at: Vec2) -> Option<[f32; 3]> { let (x, y, _) = self.under(at)?; self.engine.color_at(x as i32, y as i32) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_fill_stops_at_a_line() {
        let (w, h) = (16, 16);
        let mut px = vec![255u8; w * h * 4];
        for y in 0..h { px[(y * w + 8) * 4] = 0; }
        let m = flood(&px, w, h, 2, 2, 0.1, false, false, None, &[]);
        assert_eq!(m.iter().filter(|v| **v == 255).count(), 8 * 16);
        // Across the edge of a repeating picture it reaches the other side.
        let m = flood(&px, w, h, 2, 2, 0.1, true, false, None, &[]);
        assert_eq!(m.iter().filter(|v| **v == 255).count(), 15 * 16);
        // Over a joint of the model it goes on behind the line.
        let m = flood(&px, w, h, 2, 2, 0.1, false, false, None, &[[7 * w + 7, 3 * w + 12]]);
        assert_eq!(m.iter().filter(|v| **v == 255).count(), 15 * 16);
        let m = flood(&px, w, h, 2, 2, 0.1, false, true, None, &[]);
        assert_eq!(m[8], 160);
    }
}
