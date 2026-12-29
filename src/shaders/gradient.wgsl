// Writes a parametric linear or radial gradient directly into the paint tiles.
struct Op { first: vec4f, last: vec4f, start: vec2f, axis: vec2f, size: vec2f, inv_len: f32, radial: u32, sel: u32, locked: u32, pad: vec2u }
@group(0) @binding(0) var<uniform> op: Op;
@group(0) @binding(1) var pool: texture_2d_array<f32>;
@group(0) @binding(2) var chosen: texture_2d<f32>;
struct Out { @builtin(position) pos: vec4f, @location(0) l: vec2f, @location(1) @interpolate(flat) at: vec2u, @location(2) @interpolate(flat) code: vec2u }
@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) cell: u32, @location(1) at: vec2u, @location(2) code: vec2u) -> Out {
    let q = vec2f(f32(i & 1u), f32(i >> 1u));
    let c = (vec2f(f32(cell & 7u), f32(cell >> 3u)) + q) / 8.0;
    var o: Out;
    o.pos = vec4f(c.x * 2.0 - 1.0, 1.0 - c.y * 2.0, 0.0, 1.0);
    o.l = q * 128.0; o.at = at; o.code = code;
    return o;
}
@fragment fn fs(i: Out) -> @location(0) vec4f {
    let l = min(vec2u(i.l), vec2u(127u));
    let p = i.at * TILE + l;
    let old = tile_px(pool, i.code, l);
    if (f32(p.x) >= op.size.x || f32(p.y) >= op.size.y) { return vec4f(0.0); }
    let q = vec2f(p) + 0.5 - op.start;
    var t = dot(q, op.axis) * op.inv_len;
    if (op.radial != 0u) { t = length(q) * op.inv_len; }
    t = clamp(t, 0.0, 1.0);
    let a = mix(op.first.a, op.last.a, t);
    var m = a;
    if (op.sel != 0u) { m *= textureLoad(chosen, p, 0).r; }
    if (m <= 0.0) { return old; }
    let ink = mix(op.first.rgb * op.first.a, op.last.rgb * op.last.a, t) / max(a, 0.000001);
    if (op.locked != 0u) { return vec4f(mix(old.rgb, ink, m), old.a); }
    return over(old, ink, m);
}
