// The flat picture on the screen.
struct V { inv0: vec4f, inv1: vec4f, size: vec2f, zoom: f32, flags: u32, back: vec4f, check_a: vec4f, check_b: vec4f, origin: vec2f, scale: f32, dim: f32,
    // The faint picture: where it lies, then how strong, whether grey, which smaller copy, and 1 below the paint or 2 above.
    t0: vec4f, t1: vec4f, t: vec4f,
    // The solids: 1 below the paint or 2 above, how strong, and where their picture begins in the window.
    s: vec4f }
@group(0) @binding(0) var<uniform> v: V;
@group(0) @binding(1) var pic: texture_2d<f32>;
@group(0) @binding(2) var soft: sampler;
@group(0) @binding(3) var chosen: texture_2d<f32>;
@group(0) @binding(4) var faint: texture_2d<f32>;
@group(0) @binding(5) var solids: texture_2d<f32>;
const TILING = 1u; const GRID = 2u; const SEL = 4u;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, 0.0, 1.0);
}
fn at(s: vec2f) -> vec2f { return vec2f(dot(v.inv0.xyz, vec3f(s, 1.0)), dot(v.inv1.xyz, vec3f(s, 1.0))); }
fn picked(p: vec2f) -> f32 {
    if (any(p < vec2f(0.0)) || any(p >= v.size)) { return 0.0; }
    return step(0.5, textureLoad(chosen, vec2u(p), 0).r);
}
fn after(p: vec2f) -> vec4f {
    let q = vec2f(dot(v.t0.xyz, vec3f(p, 1.0)), dot(v.t1.xyz, vec3f(p, 1.0)));
    if (any(q < vec2f(0.0)) || any(q > vec2f(1.0))) { return vec4f(0.0); }
    let c = textureSampleLevel(faint, soft, q, v.t.z);
    return vec4f(mix(c.rgb, vec3f(dot(c.rgb, vec3f(0.2126, 0.7152, 0.0722))), v.t.y), c.a) * v.t.x;
}
@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let s = pos.xy - v.origin;
    var p = at(s);
    let raw = p;
    let e = min(p, v.size - p) * v.zoom; // distance to the edge on the screen
    let inside = min(e.x, e.y);
    let tiling = (v.flags & TILING) != 0u;
    // A soft shadow lifts the sheet off the table.
    let d = length(max(-e, vec2f(0.0)));
    let table = v.back.rgb * (1.0 - 0.22 * exp(-d / (9.0 * v.scale)));
    if (tiling) { p = p - floor(p / v.size) * v.size; }
    else if (inside < -1.0) { return vec4f(table, 1.0); }
    p = clamp(p, vec2f(0.0), v.size - 0.001);
    var c: vec4f;
    if (v.zoom >= 1.0) {
        // Hard pixels with clean edges, at any angle and size.
        let f = 1.0 / v.zoom; let b = floor(p - 0.5) + 0.5; let k = clamp((p - b - 0.5) / f + 0.5, vec2f(0.0), vec2f(1.0));
        c = textureSampleLevel(pic, soft, (b + k) / v.size, 0.0);
    } else {
        c = textureSampleLevel(pic, soft, p / v.size, max(log2(1.0 / v.zoom) - 0.25, 0.0));
    }
    let q = floor(s / (9.0 * v.scale));
    let check = select(v.check_a.rgb, v.check_b.rgb, (i32(q.x + q.y) & 1) == 0);
    let f = select(vec4f(0.0), after(p), v.t.w > 0.0);
    var ground = select(check, f.rgb + check * (1.0 - f.a), v.t.w == 1.0);
    var z = vec4f(0.0);
    if (v.s.x > 0.0) { z = textureLoad(solids, vec2i(pos.xy - v.s.zw), 0) * v.s.y; }
    if (v.s.x == 1.0) { ground = z.rgb + ground * (1.0 - z.a); }
    var o = c.rgb + ground * (1.0 - c.a);
    if (v.t.w == 2.0) { o = f.rgb + o * (1.0 - f.a); }
    if (v.s.x == 2.0) { o = z.rgb + o * (1.0 - z.a); }
    if (tiling && inside < 0.0) { o = mix(o, v.back.rgb, 0.25); }
    if ((v.flags & GRID) != 0u) {
        let g = abs(fract(p - 0.5) - 0.5) * v.zoom;
        let k = (1.0 - smoothstep(0.0, 1.2, min(g.x, g.y))) * clamp((v.zoom - 8.0) / 8.0, 0.0, 1.0) * 0.16;
        o = mix(o, vec3f(select(0.0, 1.0, dot(o, vec3f(0.33)) < 0.45)), k);
    }
    if ((v.flags & SEL) != 0u) {
        let w = v.scale;
        let m = picked(raw);
        let n = picked(at(s + vec2f(w, 0.0))) + picked(at(s - vec2f(w, 0.0))) + picked(at(s + vec2f(0.0, w))) + picked(at(s - vec2f(0.0, w)));
        if (m > 0.5 && n < 3.5) { let k = (i32(floor((s.x + s.y) / (4.0 * w))) & 1) == 0; return vec4f(vec3f(select(0.05, 1.0, k)), 1.0); }
        if (m < 0.5 && inside > 0.0) { o = mix(o, v.back.rgb, 0.12); }
    }
    o = mix(o, v.back.rgb, v.dim);
    if (!tiling) { o = mix(table, o, clamp(inside + 0.5, 0.0, 1.0)); }
    return vec4f(o, 1.0);
}
