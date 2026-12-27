//! Unfolds the model onto the picture.
//!
//! Triangles are joined into pieces for as long as a piece can still be laid flat without much stretching;
//! edges that stay open become seams. Each piece is then flattened so that lengths are kept as well as
//! possible, turned so that up on the model is up in the picture, and all are packed at the same scale.
use super::{Mesh, Source, raster};
use glam::{Mat2, Vec2, Vec3};
use std::collections::{BinaryHeap, HashMap};

/// Most curvature one piece may hold. More means fewer seams and more stretching.
const CURVE: f32 = 2.3;

pub fn unwrap(m: &Mesh) -> Mesh {
    let mut uv = vec![[Vec2::ZERO; 3]; m.len()];
    // An object that stands in the scene twice shares its places, since the file has room for one set.
    let mut skip = vec![false; m.len()];
    let mut twins = vec![];
    if let Source::Glb(o) = &m.from {
        let mut seen: HashMap<(usize, usize), usize> = HashMap::new();
        for r in &o.runs { if let Some(&f) = seen.get(&(r.mesh, r.prim)) { twins.push((r.first, f, r.index.len())); skip[r.first..r.first + r.index.len()].fill(true); } else { seen.insert((r.mesh, r.prim), r.first); } }
    }
    let use_: Vec<u32> = (0..m.len() as u32).filter(|t| !skip[*t as usize]).collect();
    let topo = Topo::new(m, &use_);
    let tree = grow(m, &topo);
    let mut flat: Vec<(Vec<u32>, Vec<[Vec2; 3]>)> = vec![];
    let mut todo: Vec<usize> = tree.roots.clone();
    while let Some(n) = todo.pop() {
        let tris = tree.leaves(n);
        let glued = tree.glued(n);
        match flatten(m, &topo, &tris, &glued) {
            Some(f) => flat.push((tris, f)),
            None => match tree.nodes[n].kids { Some((a, b)) => { todo.push(a); todo.push(b); } None => { let f = tris.iter().map(|&t| project(m, t as usize)).collect(); flat.push((tris, f)); } },
        }
    }
    for (tris, f) in &mut flat { upright(m, tris, f); }
    let placed = pack(&flat.iter().map(|f| f.1.as_slice()).collect::<Vec<_>>());
    for ((tris, f), (s, o)) in flat.iter().zip(placed) { for (t, c) in tris.iter().zip(f) { uv[*t as usize] = c.map(|p| (p * s + o).clamp(Vec2::ZERO, Vec2::ONE)); } }
    for (to, from, n) in twins { for i in 0..n { uv[to + i] = uv[from + i]; } }
    m.with_uv(uv)
}

struct Edge { t: [u32; 2], v: [u32; 2], len: f32, sharp: f32 }
struct Topo { vert: Vec<[u32; 3]>, edges: Vec<Edge>, /// How far the angles around a corner are from lying flat.
    defect: Vec<f32>, tris: Vec<u32> }

impl Topo {
    fn new(m: &Mesh, tris: &[u32]) -> Self {
        let mut ids = HashMap::new();
        let mut vert = vec![[0u32; 3]; m.len()];
        for &t in tris { for c in 0..3 { let k = (m.key(m.pos[m.tri[t as usize][c] as usize]), m.part[t as usize]); let n = ids.len() as u32; vert[t as usize][c] = *ids.entry(k).or_insert(n); } }
        let mut sides: HashMap<(u32, u32), Vec<(u32, u8)>> = HashMap::new();
        let mut order = vec![];
        let mut defect = vec![std::f32::consts::TAU; ids.len()];
        for &t in tris {
            let v = vert[t as usize];
            if v[0] == v[1] || v[1] == v[2] || v[2] == v[0] { continue; }
            let p = m.corners(t as usize);
            for e in 0..3 {
                let (a, b) = (v[e], v[(e + 1) % 3]);
                let k = (a.min(b), a.max(b));
                sides.entry(k).or_insert_with(|| { order.push(k); vec![] }).push((t, e as u8));
                defect[a as usize] -= (p[(e + 1) % 3] - p[e]).angle_between(p[(e + 2) % 3] - p[e]);
            }
        }
        let mut edges = vec![];
        for k in order {
            let s = &sides[&k];
            // Exactly two triangles, running the opposite way along it: the ordinary case. Anything else stays a seam.
            if s.len() != 2 { continue; }
            let ((t, e), (u, f)) = (s[0], s[1]);
            let (a, b) = (vert[t as usize][e as usize], vert[u as usize][f as usize]);
            if a == b { continue; }
            let len = { let p = m.corners(t as usize); p[e as usize].distance(p[(e as usize + 1) % 3]) };
            edges.push(Edge { t: [t, u], v: [k.0, k.1], len, sharp: 1.0 - m.face_normal(t as usize).dot(m.face_normal(u as usize)) });
        }
        Self { vert, edges, defect, tris: tris.to_vec() }
    }
}

struct Node { kids: Option<(usize, usize)>, tri: u32, glue: Vec<u32> }
struct Tree { nodes: Vec<Node>, roots: Vec<usize> }
impl Tree {
    fn leaves(&self, n: usize) -> Vec<u32> {
        let (mut out, mut s) = (vec![], vec![n]);
        while let Some(i) = s.pop() { match self.nodes[i].kids { Some((a, b)) => { s.push(a); s.push(b); } None => out.push(self.nodes[i].tri) } }
        out
    }
    fn glued(&self, n: usize) -> Vec<u32> {
        let (mut out, mut s) = (vec![], vec![n]);
        while let Some(i) = s.pop() { out.extend(&self.nodes[i].glue); if let Some((a, b)) = self.nodes[i].kids { s.push(a); s.push(b); } }
        out
    }
}

struct Chart { node: usize, curve: f32, area: f32, rim: f32, /// Open edges towards each neighbour.
    near: HashMap<u32, Vec<u32>>, stamp: u32 }

#[derive(PartialEq)]
struct Join { cost: f32, a: u32, b: u32, sa: u32, sb: u32 }
impl Eq for Join {}
impl PartialOrd for Join { fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }
impl Ord for Join { fn cmp(&self, o: &Self) -> std::cmp::Ordering { o.cost.total_cmp(&self.cost).then((o.a, o.b).cmp(&(self.a, self.b))) } }

/// The longest unbroken run of edges, without closing a ring, and its inner corners.
fn run(topo: &Topo, edges: &[u32]) -> (Vec<u32>, Vec<u32>) {
    let mut at: HashMap<u32, Vec<u32>> = HashMap::new();
    for &e in edges { for v in topo.edges[e as usize].v { at.entry(v).or_default().push(e); } }
    let mut used = std::collections::HashSet::new();
    let (mut best, mut long) = ((vec![], vec![]), -1.0);
    // Start at the loose ends, then whatever is left are rings.
    let mut starts: Vec<u32> = edges.iter().copied().filter(|e| topo.edges[*e as usize].v.iter().any(|v| at[v].len() != 2)).collect();
    starts.extend(edges);
    for s in starts {
        if used.contains(&s) { continue; }
        let v = topo.edges[s as usize].v;
        let mut end = if at[&v[0]].len() != 2 { v[1] } else { v[0] };
        let first = if end == v[0] { v[1] } else { v[0] };
        let (mut path, mut inner) = (vec![s], vec![]);
        used.insert(s);
        while at[&end].len() == 2 && end != first {
            let Some(&n) = at[&end].iter().find(|e| !used.contains(e)) else { break };
            inner.push(end);
            used.insert(n);
            path.push(n);
            let w = topo.edges[n as usize].v;
            end = if w[0] == end { w[1] } else { w[0] };
        }
        if end == first && path.len() > 1 { path.pop(); inner.pop(); }
        let l: f32 = path.iter().map(|e| topo.edges[*e as usize].len).sum();
        if l > long { long = l; best = (path, inner); }
    }
    best
}

fn grow(m: &Mesh, topo: &Topo) -> Tree {
    let mut nodes: Vec<Node> = topo.tris.iter().map(|&t| Node { kids: None, tri: t, glue: vec![] }).collect();
    let mut of = vec![u32::MAX; m.len()];
    let mut charts: Vec<Option<Chart>> = topo.tris.iter().enumerate().map(|(i, &t)| {
        of[t as usize] = i as u32;
        let [a, b, c] = m.corners(t as usize);
        Some(Chart { node: i, curve: 0.0, area: (b - a).cross(c - a).length() * 0.5, rim: a.distance(b) + b.distance(c) + c.distance(a), near: HashMap::new(), stamp: 0 })
    }).collect();
    for (i, e) in topo.edges.iter().enumerate() {
        let (a, b) = (of[e.t[0] as usize], of[e.t[1] as usize]);
        charts[a as usize].as_mut().unwrap().near.entry(b).or_default().push(i as u32);
        charts[b as usize].as_mut().unwrap().near.entry(a).or_default().push(i as u32);
    }
    let total: f32 = charts.iter().flatten().map(|c| c.area).sum::<f32>().max(1e-12);
    let cost = |charts: &[Option<Chart>], a: u32, b: u32| -> Option<f32> {
        let (x, y) = (charts[a as usize].as_ref()?, charts[b as usize].as_ref()?);
        let (path, inner) = run(topo, x.near.get(&b)?);
        let bend: f32 = inner.iter().map(|v| topo.defect[*v as usize].abs()).sum();
        if x.curve + y.curve + bend > CURVE { return None; }
        let len: f32 = path.iter().map(|e| topo.edges[*e as usize].len).sum();
        let sharp: f32 = path.iter().map(|e| topo.edges[*e as usize].len * topo.edges[*e as usize].sharp).sum::<f32>() / len.max(1e-12);
        let hold = (len / (0.35 * x.rim.min(y.rim)).max(1e-12)).min(1.0);
        // A piece that hangs on by a thin strip wastes room and tears the paint apart.
        if hold < 0.18 && x.area.min(y.area) > total * 0.002 { return None; }
        Some(bend * 1.2 + sharp * 1.5 + (1.0 - hold) * 0.7 + (x.area.min(y.area) / total) * 0.6)
    };
    let mut heap = BinaryHeap::new();
    for a in 0..charts.len() as u32 { for &b in charts[a as usize].as_ref().unwrap().near.keys() { if a < b && let Some(c) = cost(&charts, a, b) { heap.push(Join { cost: c, a, b, sa: 0, sb: 0 }); } } }
    while let Some(j) = heap.pop() {
        let ok = |c: &Option<Chart>, s| c.as_ref().is_some_and(|c| c.stamp == s);
        if !ok(&charts[j.a as usize], j.sa) || !ok(&charts[j.b as usize], j.sb) { continue; }
        if j.cost > 2.2 { break; }
        // The one with more neighbours stays.
        let (a, b) = if charts[j.a as usize].as_ref().unwrap().near.len() >= charts[j.b as usize].as_ref().unwrap().near.len() { (j.a, j.b) } else { (j.b, j.a) };
        let y = charts[b as usize].take().unwrap();
        let mut x = charts[a as usize].take().unwrap();
        let shared = x.near.remove(&b).unwrap();
        let (path, inner) = run(topo, &shared);
        let len: f32 = path.iter().map(|e| topo.edges[*e as usize].len).sum();
        nodes.push(Node { kids: Some((x.node, y.node)), tri: 0, glue: path });
        x.node = nodes.len() - 1;
        x.curve += y.curve + inner.iter().map(|v| topo.defect[*v as usize].abs()).sum::<f32>();
        x.area += y.area;
        x.rim += y.rim - 2.0 * len;
        x.stamp += 1;
        for (n, e) in y.near {
            if n == a { continue; }
            x.near.entry(n).or_default().extend(&e);
            let o = charts[n as usize].as_mut().unwrap();
            o.near.remove(&b);
            o.near.entry(a).or_default().extend(e);
        }
        let near: Vec<u32> = x.near.keys().copied().collect();
        let sa = x.stamp;
        charts[a as usize] = Some(x);
        for n in near { let sb = charts[n as usize].as_ref().unwrap().stamp; if let Some(c) = cost(&charts, a, n) { heap.push(Join { cost: c, a, b: n, sa, sb }); } }
    }
    let roots = charts.iter().flatten().map(|c| c.node).collect();
    Tree { nodes, roots }
}

/// One triangle laid flat, true to size.
fn project(m: &Mesh, t: usize) -> [Vec2; 3] {
    let [a, b, c] = m.corners(t);
    let x = (b - a).normalize_or(Vec3::X);
    let e = c - a;
    let u = e.dot(x);
    [Vec2::ZERO, Vec2::new((b - a).length(), 0.0), Vec2::new(u, -(e - x * u).length())]
}

/// Lays a piece flat. `None` if that would fold it over or stretch it too much.
fn flatten(m: &Mesh, topo: &Topo, tris: &[u32], glued: &[u32]) -> Option<Vec<[Vec2; 3]>> {
    if tris.len() == 1 { return Some(vec![project(m, tris[0] as usize)]); }
    let local: HashMap<u32, usize> = tris.iter().enumerate().map(|(i, t)| (*t, i)).collect();
    // Corners become one point where the piece hangs together, and stay apart along a seam.
    let mut root: Vec<u32> = (0..tris.len() as u32 * 3).collect();
    fn find(r: &mut [u32], mut i: u32) -> u32 { while r[i as usize] != i { r[i as usize] = r[r[i as usize] as usize]; i = r[i as usize]; } i }
    for &g in glued {
        let e = &topo.edges[g as usize];
        let (s, t) = (local[&e.t[0]], local[&e.t[1]]);
        for v in e.v {
            let c = |t: u32| topo.vert[t as usize].iter().position(|x| *x == v).unwrap();
            let (a, b) = (find(&mut root, (s * 3 + c(e.t[0])) as u32), find(&mut root, (t * 3 + c(e.t[1])) as u32));
            root[a as usize] = b;
        }
    }
    let mut names = HashMap::new();
    let idx: Vec<[usize; 3]> = (0..tris.len()).map(|i| std::array::from_fn(|c| { let r = find(&mut root, (i * 3 + c) as u32); let n = names.len(); *names.entry(r).or_insert(n) })).collect();
    let n = names.len();
    let rest: Vec<[Vec2; 3]> = tris.iter().map(|&t| project(m, t as usize)).collect();
    let area: Vec<f32> = rest.iter().map(|r| -(r[1] - r[0]).perp_dot(r[2] - r[0]) * 0.5).collect();
    let total: f32 = area.iter().sum::<f32>().max(1e-20);

    let mut uv = start(tris.len(), n, &idx, &rest, &area)?;
    // A few rounds of: turn every triangle to where it lies now, then move the corners to where the triangles want them.
    let w: Vec<[f32; 3]> = rest.iter().map(|r| std::array::from_fn(|c| { let (a, b) = (r[(c + 1) % 3] - r[c], r[(c + 2) % 3] - r[c]); (a.dot(b) / a.perp_dot(b).abs().max(1e-9)).clamp(0.02, 50.0) })).collect();
    let good = |uv: &[Vec2]| -> bool {
        let mut off = 0.0;
        for ((i, r), a) in idx.iter().zip(&rest).zip(&area) {
            let now = -(uv[i[1]] - uv[i[0]]).perp_dot(uv[i[2]] - uv[i[0]]) * 0.5;
            if *a > total * 1e-7 && now <= a * 0.02 { return false; }
            let _ = r;
            let k = (now / a.max(1e-20)).max(1e-6);
            off += a * k.max(1.0 / k);
        }
        off / total < 1.9
    };
    let mut best = good(&uv).then(|| uv.clone());
    let mut solver = Solver::new(n, &idx, &w);
    for _ in 0..12 {
        let mut b = vec![Vec2::ZERO; n];
        for ((i, r), w) in idx.iter().zip(&rest).zip(&w) {
            // The turn that fits best (a mirrored fit is not allowed).
            let (mut c, mut s) = (0.0, 0.0);
            for k in 0..3 { let (p, q) = (r[(k + 1) % 3] - r[(k + 2) % 3], uv[i[(k + 1) % 3]] - uv[i[(k + 2) % 3]]); c += w[k] * p.dot(q); s += w[k] * p.perp_dot(q); }
            let l = (c * c + s * s).sqrt().max(1e-20);
            let rot = Mat2::from_cols(Vec2::new(c / l, s / l), Vec2::new(-s / l, c / l));
            for k in 0..3 { let (x, y) = ((k + 1) % 3, (k + 2) % 3); let e = rot * (r[x] - r[y]) * w[k]; b[i[x]] += e; b[i[y]] -= e; }
        }
        solver.solve(&b, &mut uv);
        if uv.iter().any(|p| !p.is_finite()) { break; }
        if good(&uv) { best = Some(uv.clone()); }
    }
    let uv = best?;
    let out: Vec<[Vec2; 3]> = idx.iter().map(|i| i.map(|c| uv[c])).collect();
    (!overlaps(&out)).then_some(out)
}

/// A first layout that keeps angles (least squares conformal map).
fn start(_t: usize, n: usize, idx: &[[usize; 3]], rest: &[[Vec2; 3]], area: &[f32]) -> Option<Vec<Vec2>> {
    // Unfold triangle after triangle first: exact for anything that is flat or bent like paper.
    let mut near: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (t, i) in idx.iter().enumerate() { for e in 0..3 { let (a, b) = (i[e], i[(e + 1) % 3]); near.entry((a.min(b), a.max(b))).or_default().push(t); } }
    let mut sum = vec![Vec2::ZERO; n];
    let mut cnt = vec![0.0f32; n];
    let first = (0..idx.len()).max_by(|a, b| area[*a].total_cmp(&area[*b]))?;
    let mut done = vec![false; idx.len()];
    let mut queue = std::collections::VecDeque::from([first]);
    for c in 0..3 { sum[idx[first][c]] = rest[first][c]; cnt[idx[first][c]] = 1.0; }
    done[first] = true;
    while let Some(t) = queue.pop_front() {
        for e in 0..3 {
            let (a, b) = (idx[t][e], idx[t][(e + 1) % 3]);
            for &o in &near[&(a.min(b), a.max(b))] {
                if done[o] { continue; }
                done[o] = true;
                let k = (0..3).find(|c| idx[o][*c] != a && idx[o][*c] != b)?;
                let (x, y) = ((k + 1) % 3, (k + 2) % 3);
                let (p, q) = (sum[idx[o][x]] / cnt[idx[o][x]], sum[idx[o][y]] / cnt[idx[o][y]]);
                let (r, s, z) = (rest[o][x], rest[o][y], rest[o][k]);
                let d = s - r;
                let l = d.length_squared().max(1e-20);
                let (u, v) = ((z - r).dot(d) / l, d.perp_dot(z - r) / l);
                let e = q - p;
                let at = p + e * u + e.perp() * v;
                sum[idx[o][k]] += at; cnt[idx[o][k]] += 1.0;
                queue.push_back(o);
            }
        }
    }
    if cnt.contains(&0.0) { return None; }
    let guess: Vec<Vec2> = sum.iter().zip(&cnt).map(|(s, c)| *s / *c).collect();
    // Pin the two points that lie farthest apart.
    let far = |p: Vec2| (0..n).max_by(|a, b| guess[*a].distance_squared(p).total_cmp(&guess[*b].distance_squared(p))).unwrap();
    let a = far(guess[0]);
    let b = far(guess[a]);
    if a == b { return Some(guess); }
    // Each triangle asks that its corners keep their shape: two rows of a least squares problem.
    let rows: Vec<([usize; 3], [Vec2; 3])> = idx.iter().zip(rest).zip(area).map(|((i, r), a)| {
        let s = 1.0 / (2.0 * a.abs().max(1e-12)).sqrt();
        (*i, [(r[2] - r[1]) * s, (r[0] - r[2]) * s, (r[1] - r[0]) * s])
    }).collect();
    // Complex numbers: sum of w_j * u_j = 0.
    let mul = |a: Vec2, b: Vec2| Vec2::new(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
    let conj = |a: Vec2| Vec2::new(a.x, -a.y);
    let apply = |x: &[Vec2]| -> Vec<Vec2> {
        let mut y = vec![Vec2::ZERO; n];
        for (i, w) in &rows { let r = mul(w[0], x[i[0]]) + mul(w[1], x[i[1]]) + mul(w[2], x[i[2]]); for k in 0..3 { y[i[k]] += mul(conj(w[k]), r); } }
        y[a] = Vec2::ZERO; y[b] = Vec2::ZERO;
        y
    };
    let mut diag = vec![0.0f32; n];
    for (i, w) in &rows { for k in 0..3 { diag[i[k]] += w[k].length_squared(); } }
    let mut x = guess.clone();
    let mut r: Vec<Vec2> = apply(&x).into_iter().map(|v| -v).collect();
    let pre = |r: &[Vec2]| -> Vec<Vec2> { r.iter().zip(&diag).map(|(r, d)| *r / d.max(1e-20)).collect() };
    let dot = |a: &[Vec2], b: &[Vec2]| -> f64 { a.iter().zip(b).map(|(a, b)| a.as_dvec2().dot(b.as_dvec2())).sum() };
    let mut z = pre(&r);
    let mut p = z.clone();
    let mut rz = dot(&r, &z);
    let stop = rz * 1e-10;
    for _ in 0..(n * 2).clamp(20, 600) {
        if rz <= stop || rz <= 0.0 { break; }
        let ap = apply(&p);
        let k = (rz / dot(&p, &ap).max(1e-300)) as f32;
        for i in 0..n { x[i] += p[i] * k; r[i] -= ap[i] * k; }
        z = pre(&r);
        let next = dot(&r, &z);
        let beta = (next / rz) as f32;
        rz = next;
        for i in 0..n { p[i] = z[i] + p[i] * beta; }
    }
    // Back to the true size.
    let now: f32 = idx.iter().map(|i| (x[i[1]] - x[i[0]]).perp_dot(x[i[2]] - x[i[0]]).abs() * 0.5).sum();
    let want: f32 = area.iter().map(|a| a.abs()).sum();
    if !(now > 0.0) { return Some(guess); }
    let s = (want / now).sqrt();
    Some(x.into_iter().map(|p| p * s).collect())
}

/// Solves for the corners of a piece, starting from the last answer.
struct Solver { start: Vec<usize>, to: Vec<(usize, f32)>, diag: Vec<f32> }
impl Solver {
    fn new(n: usize, idx: &[[usize; 3]], w: &[[f32; 3]]) -> Self {
        let mut rows: Vec<HashMap<usize, f32>> = vec![HashMap::new(); n];
        let mut diag = vec![0.0; n];
        for (i, w) in idx.iter().zip(w) { for k in 0..3 { let (a, b) = (i[(k + 1) % 3], i[(k + 2) % 3]); *rows[a].entry(b).or_default() -= w[k]; *rows[b].entry(a).or_default() -= w[k]; diag[a] += w[k]; diag[b] += w[k]; } }
        let (mut start, mut to) = (vec![0], vec![]);
        for r in rows { let mut r: Vec<_> = r.into_iter().collect(); r.sort_by_key(|x| x.0); to.extend(r); start.push(to.len()); }
        // Hold one corner, or the piece could drift anywhere.
        diag[0] *= 1.0 + 1e-3;
        Self { start, to, diag }
    }
    fn solve(&mut self, b: &[Vec2], x: &mut [Vec2]) {
        let n = b.len();
        let hold = x[0];
        let apply = |x: &[Vec2], y: &mut [Vec2]| for i in 0..n { let mut s = x[i] * self.diag[i]; for (j, w) in &self.to[self.start[i]..self.start[i + 1]] { s += x[*j] * *w; } y[i] = s; };
        for p in x.iter_mut() { *p -= hold; }
        let mut ap = vec![Vec2::ZERO; n];
        apply(x, &mut ap);
        let mut r: Vec<Vec2> = b.iter().zip(&ap).map(|(b, a)| *b - *a).collect();
        let mut p: Vec<Vec2> = r.iter().zip(&self.diag).map(|(r, d)| *r / d.max(1e-20)).collect();
        let mut rz: f64 = r.iter().zip(&p).map(|(a, b)| a.as_dvec2().dot(b.as_dvec2())).sum();
        let stop = rz * 1e-9;
        for _ in 0..(n * 2).clamp(20, 300) {
            if rz <= stop || rz <= 0.0 { break; }
            apply(&p, &mut ap);
            let pap: f64 = p.iter().zip(&ap).map(|(a, b)| a.as_dvec2().dot(b.as_dvec2())).sum();
            let k = (rz / pap.max(1e-300)) as f32;
            for i in 0..n { x[i] += p[i] * k; r[i] -= ap[i] * k; }
            let next: f64 = r.iter().zip(&self.diag).map(|(r, d)| r.as_dvec2().length_squared() / d.max(1e-20) as f64).sum();
            let beta = (next / rz) as f32;
            rz = next;
            for i in 0..n { p[i] = r[i] / self.diag[i].max(1e-20) + p[i] * beta; }
        }
        for p in x.iter_mut() { *p += hold; }
    }
}

/// Whether a piece lies on top of itself somewhere.
fn overlaps(f: &[[Vec2; 3]]) -> bool {
    let (lo, hi) = bounds(f);
    let size = hi - lo;
    let n = 400.0;
    let s = n / size.max_element().max(1e-12);
    let (w, h) = ((size.x * s) as i32 + 2, (size.y * s) as i32 + 2);
    let mut hit = vec![0u8; (w * h) as usize];
    for t in f { raster(t.map(|p| (p - lo) * s), 0, h, w, |x, y| { let i = &mut hit[(y * w + x) as usize]; *i = i.saturating_add(1); }); }
    let all = hit.iter().filter(|h| **h > 0).count();
    hit.iter().filter(|h| **h > 1).count() > all / 400 + 1
}
fn bounds(f: &[[Vec2; 3]]) -> (Vec2, Vec2) { f.iter().flatten().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(a, b), p| (a.min(*p), b.max(*p))) }

/// Turns a piece so that up on the model is up in the picture; one that lies level takes the least room instead.
fn upright(m: &Mesh, tris: &[u32], f: &mut [[Vec2; 3]]) {
    let mut up = Vec2::ZERO;
    let mut area = 0.0;
    for (&t, u) in tris.iter().zip(f.iter()) {
        let c = m.corners(t as usize);
        let (e1, e2, d1, d2) = (u[1] - u[0], u[2] - u[0], c[1].y - c[0].y, c[2].y - c[0].y);
        let det = e1.perp_dot(e2);
        if det.abs() < 1e-20 { continue; }
        // How height changes across the flat piece, times its area.
        up += Vec2::new(d1 * e2.y - d2 * e1.y, d2 * e1.x - d1 * e2.x) * det.signum() * 0.5;
        area += det.abs() * 0.5;
    }
    let turn = if up.length() > area * 0.25 { Mat2::from_angle(-std::f32::consts::FRAC_PI_2 - up.to_angle()) } else {
        let mut best = (f32::MAX, Mat2::IDENTITY);
        for i in 0..90 { let r = Mat2::from_angle(i as f32 * std::f32::consts::PI / 180.0); let (a, b) = f.iter().flatten().map(|p| r * *p).fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(a, b), p| (a.min(p), b.max(p))); let s = (b - a).element_product(); if s < best.0 * 0.9999 { best = (s, r); } }
        best.1
    };
    for t in f.iter_mut() { *t = t.map(|p| turn * p); }
    let (lo, _) = bounds(f);
    for t in f.iter_mut() { *t = t.map(|p| p - lo); }
}

const GRID: usize = 256;
/// Finds a common scale and a place for every piece in the unit square.
fn pack(f: &[&[[Vec2; 3]]]) -> Vec<(f32, Vec2)> {
    if f.is_empty() { return vec![]; }
    let size: Vec<Vec2> = f.iter().map(|f| bounds(f).1).collect();
    let area: f32 = f.iter().flat_map(|f| f.iter()).map(|t| (t[1] - t[0]).perp_dot(t[2] - t[0]).abs() * 0.5).sum();
    let mut order: Vec<usize> = (0..f.len()).collect();
    order.sort_by(|a, b| (size[*b].max_element() + size[*b].min_element() * 0.3).total_cmp(&(size[*a].max_element() + size[*a].min_element() * 0.3)));
    let widest = size.iter().map(|s| s.max_element()).fold(0.0, f32::max).max(1e-12);
    let top = (1.0 / area.max(1e-12)).sqrt().min((GRID as f32 - 2.0) / GRID as f32 / widest);
    let (mut lo, mut hi, mut best) = (0.0, top, None);
    let mut s = top * 0.8;
    for i in 0..9 {
        match try_pack(f, &size, &order, s) { Some(p) => { lo = s; best = Some((s, p)); } None => hi = s }
        if hi - lo < top * 0.012 && best.is_some() { break; }
        s = if best.is_none() { s * 0.78 } else { (lo + hi) * 0.5 };
        if i == 8 && best.is_none() { while best.is_none() { s *= 0.7; best = try_pack(f, &size, &order, s).map(|p| (s, p)); if s < top * 1e-4 { best = Some((s, vec![Vec2::ZERO; f.len()])); } } }
    }
    let (s, p) = best.unwrap();
    p.into_iter().map(|o| (s, o)).collect()
}
fn try_pack(f: &[&[[Vec2; 3]]], size: &[Vec2], order: &[usize], s: f32) -> Option<Vec<Vec2>> {
    const W: usize = GRID / 64;
    let g = GRID as f32;
    let mut sheet = vec![[0u64; W]; GRID];
    let mut out = vec![Vec2::ZERO; f.len()];
    let mut from = 0usize; // rows above are as good as full for pieces of this size
    let mut last = usize::MAX;
    for &i in order {
        // Which cells the piece needs, with one cell of air around it.
        let (w, h) = ((size[i].x * s * g).ceil() as usize + 3, (size[i].y * s * g).ceil() as usize + 3);
        if w > GRID || h > GRID { return None; }
        let mut need = vec![[0u64; W]; h];
        let mut put = |x: i32, y: i32| { for b in -1..=1 { for a in -1..=1 { let (x, y) = (x + a + 1, y + b + 1); if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h { need[y as usize][x as usize / 64] |= 1 << (x % 64); } } } };
        for t in f[i] {
            let q = t.map(|p| p * s * g);
            raster(q, 0, h as i32, w as i32, &mut put);
            // Thin ones can miss the middle of every cell.
            for e in 0..3 { let (a, b) = (q[e], q[(e + 1) % 3]); let n = (a.distance(b) * 1.5).ceil().max(1.0); for k in 0..=n as i32 { let p = a.lerp(b, k as f32 / n); put(p.x as i32, p.y as i32); } }
        }
        let key = w.min(h);
        if key < last { from = 0; last = key; }
        let mut found = None;
        'y: for y in from..=GRID - h {
            let mut x = 0;
            while x <= GRID - w {
                let (sw, sb) = (x / 64, x % 64);
                let mut skip = 0;
                for (r, n) in need.iter().enumerate() {
                    let row = &sheet[y + r];
                    for k in 0..W - sw {
                        let v = n[k] << sb | if sb > 0 && k > 0 { n[k - 1] >> (64 - sb) } else { 0 };
                        let c = v & row[k + sw];
                        if c != 0 { skip = 1 + (c.trailing_ones() as usize).min(1); break; }
                    }
                    if skip > 0 { break; }
                }
                if skip == 0 { found = Some((x, y)); break 'y; }
                x += skip;
            }
        }
        let (x, y) = found?;
        let (sw, sb) = (x / 64, x % 64);
        for (r, n) in need.iter().enumerate() { for k in 0..W - sw { sheet[y + r][k + sw] |= n[k] << sb | if sb > 0 && k > 0 { n[k - 1] >> (64 - sb) } else { 0 }; } }
        out[i] = Vec2::new(x as f32 + 1.0, y as f32 + 1.0) / g;
    }
    Some(out)
}

/// Finds a place only for the faces that have none: parts that were pulled out or doubled after the
/// painting began. Everything else stays where it is, so its paint is not touched at all.
/// Answers nothing when that can't be done well; then all of it has to be unfolded.
pub fn patch(m: &Mesh) -> Option<Mesh> {
    const N: usize = 256;
    let real = |t: usize| { let [a, b, c] = m.corners(t); (b - a).cross(c - a).length() };
    let flat = |t: usize| { let u = m.uv[t]; (u[1] - u[0]).perp_dot(u[2] - u[0]).abs() < 1e-8 };
    if m.uv.iter().flatten().any(|p| !(-0.001..=1.001).contains(&p.x) || !(-0.001..=1.001).contains(&p.y)) { return None; }
    let (ids, n) = m.islands();
    let mut groups = vec![vec![]; *n as usize];
    let mut need = vec![];
    for t in 0..m.len() { if flat(t) { need.push(t); } else { groups[ids[t] as usize].push(t); } }
    groups.sort_by_key(|g| g.first().copied().unwrap_or(usize::MAX));
    let mut taken = vec![false; N * N];
    for g in groups.iter().filter(|g| !g.is_empty()) {
        let mut mine = vec![];
        for &t in g { raster(m.uv[t].map(|p| p * N as f32), 0, N as i32, N as i32, |x, y| mine.push(y as usize * N + x as usize)); }
        mine.sort_unstable();
        let all = mine.len();
        let twice = mine.windows(2).filter(|w| w[0] == w[1]).count();
        mine.dedup();
        // A piece that lies on top of itself can't be helped here.
        if twice * 8 > all && all > 40 { return None; }
        let on_others = mine.iter().filter(|i| taken[**i]).count();
        if on_others * 4 > mine.len() && on_others > 2 { need.extend(g); } else { for i in mine { taken[i] = true; } }
    }
    if need.is_empty() { return None; }
    let (mut part, mut all) = (0.0, 0.0);
    for t in 0..m.len() { all += real(t); }
    for &t in &need { part += real(t); }
    if part > all * 0.6 { return None; }
    // A little room around everything.
    let old = taken.clone();
    for y in 0..N { for x in 0..N { if old[y * N + x] { for (a, b) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] { let (a, b) = (x as i32 + a, y as i32 + b); if a >= 0 && b >= 0 && a < N as i32 && b < N as i32 { taken[b as usize * N + a as usize] = true; } } } } }
    let pick = |v: &dyn Fn(usize) -> bool| -> Vec<usize> { (0..m.len()).filter(|t| v(*t)).collect() };
    let sub = |l: &[usize]| Mesh::new(String::new(), (*m.pos).clone(), l.iter().map(|t| m.tri[*t]).collect(), l.iter().map(|t| m.uv[*t]).collect(), l.iter().map(|t| m.normal[*t]).collect(), l.iter().map(|t| m.part[*t]).collect(), (*m.parts).clone(), Source::None);
    let mut lost = vec![false; m.len()];
    for t in &need { lost[*t] = true; }
    let rest = sub(&pick(&|t| !lost[t]));
    let new = unwrap(&sub(&need));
    let k = rest.typical(Vec2::ONE) / new.typical(Vec2::ONE).max(1e-9);
    let (ids, n) = new.islands();
    if *n > 300 { return None; }
    let mut boxes = vec![(Vec2::MAX, Vec2::MIN); *n as usize];
    for t in 0..new.len() { let b = &mut boxes[ids[t] as usize]; for p in new.uv[t] { b.0 = b.0.min(p); b.1 = b.1.max(p); } }
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|a, b| { let s = |i: &usize| (boxes[*i].1 - boxes[*i].0).max_element(); s(b).total_cmp(&s(a)) });
    'size: for shrink in [1.0, 0.8, 0.62, 0.45, 0.3] {
        let s = k * shrink;
        let mut full = taken.clone();
        let mut at = vec![Vec2::ZERO; boxes.len()];
        for &i in &order {
            let size = (boxes[i].1 - boxes[i].0) * s * N as f32;
            let (w, h) = (size.x.ceil() as usize + 2, size.y.ceil() as usize + 2);
            if w > N || h > N { continue 'size; }
            // Sums over everything above and left tell at once whether a box is free.
            let mut sum = vec![0u32; (N + 1) * (N + 1)];
            for y in 0..N { let mut row = 0; for x in 0..N { row += full[y * N + x] as u32; sum[(y + 1) * (N + 1) + x + 1] = sum[y * (N + 1) + x + 1] + row; } }
            let free = |x: usize, y: usize| { let q = |x: usize, y: usize| sum[y * (N + 1) + x]; q(x + w, y + h) + q(x, y) == q(x + w, y) + q(x, y + h) };
            let Some((x, y)) = (0..=N - h).flat_map(|y| (0..=N - w).map(move |x| (x, y))).find(|(x, y)| free(*x, *y)) else { continue 'size };
            for yy in y..y + h { full[yy * N + x..yy * N + x + w].fill(true); }
            at[i] = (Vec2::new(x as f32, y as f32) + 1.0) / N as f32;
        }
        let mut uv = (*m.uv).clone();
        for (i, t) in need.iter().enumerate() { let b = ids[i] as usize; uv[*t] = new.uv[i].map(|p| ((p - boxes[b].0) * s + at[b]).clamp(Vec2::ZERO, Vec2::ONE)); }
        return Some(m.with_uv(uv));
    }
    None
}
