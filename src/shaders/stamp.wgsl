// Lays a picture over tiles: a part being moved, a sticker on the flat picture.
struct Op { m0: vec4f, m1: vec4f, size: vec2f, opacity: f32, crisp: u32, lod: f32, repeats: u32, pad: vec2f }
@group(0) @binding(0) var<uniform> op: Op;
@group(0) @binding(1) var pool: texture_2d_array<f32>;
@group(0) @binding(2) var pic: texture_2d<f32>;
@group(0) @binding(3) var soft: sampler;
struct Out { @builtin(position) pos: vec4f, @location(0) l: vec2f, @location(1) @interpolate(flat) at: vec2u, @location(2) @interpolate(flat) code: vec2u }
@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) cell: u32, @location(1) at: vec2u, @location(2) code: vec2u) -> Out {
    let q = vec2f(f32(i & 1u), f32(i >> 1u));
    let c = (vec2f(f32(cell & 7u), f32(cell >> 3u)) + q) / 8.0;
    var o: Out;
    o.pos = vec4f(c.x * 2.0 - 1.0, 1.0 - c.y * 2.0, 0.0, 1.0);
    o.l = q * 128.0; o.at = at; o.code = code;
    return o;
}
/// Premultiplied, clear outside of the picture.
fn look(p: vec2f) -> vec4f {
    let u = vec2f(dot(op.m0.xyz, vec3f(p, 1.0)), dot(op.m1.xyz, vec3f(p, 1.0)));
    let size = vec2f(textureDimensions(pic));
    if (op.crisp != 0u) {
        if (any(u < vec2f(0.0)) || any(u >= vec2f(1.0))) { return vec4f(0.0); }
        return textureLoad(pic, vec2u(u * size), 0);
    }
    let k = size / exp2(op.lod);
    let e = clamp(min(u, 1.0 - u) * k + 0.5, vec2f(0.0), vec2f(1.0));
    return textureSampleLevel(pic, soft, u, op.lod) * e.x * e.y;
}
@fragment fn fs(i: Out) -> @location(0) vec4f {
    let l = min(vec2u(i.l), vec2u(127u));
    let p = i.at * TILE + l;
    if (f32(p.x) >= op.size.x || f32(p.y) >= op.size.y) { return vec4f(0.0); }
    var out = tile_px(pool, i.code, l);
    let q = vec2f(p) + 0.5;
    let n = select(0, 1, op.repeats != 0u);
    for (var y = -n; y <= n; y++) { for (var x = -n; x <= n; x++) {
        let s = look(q + vec2f(f32(x), f32(y)) * op.size);
        if (s.a > 0.0) { out = over(out, s.rgb / s.a, s.a * op.opacity); }
    } }
    return out;
}
