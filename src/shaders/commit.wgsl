// Makes the new pixels of a tile from the old ones: a stroke, a fill, an erased part.
struct Op { ink: vec4f, size: vec2f, pat_scale: f32, pat_turn: f32, pat_size: vec2f, opacity: f32, mode: u32, sel: u32, pattern: u32, wrap: u32, pad: u32 }
@group(0) @binding(0) var<uniform> op: Op;
@group(0) @binding(1) var pool: texture_2d_array<f32>;
@group(0) @binding(2) var mask: texture_2d<f32>;
@group(0) @binding(3) var chosen: texture_2d<f32>;
@group(0) @binding(4) var pic: texture_2d<f32>;
@group(0) @binding(5) var samp: sampler;
@group(0) @binding(6) var place: texture_2d<u32>;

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
    var m = min(textureLoad(mask, p, 0).r, 1.0) * op.opacity;
    if (op.sel != 0u) { m *= textureLoad(chosen, p, 0).r; }
    var ink = op.ink;
    if (op.pattern != 0u) {
        let u = pattern_at(place, p, op.size, op.wrap != 0u) - vec2f(0.0);
        let c = cos(op.pat_turn); let s = sin(op.pat_turn);
        let t = vec2f(u.x * c + u.y * s, -u.x * s + u.y * c) / (op.pat_size * op.pat_scale);
        // A picture made smaller is looked at in several places, so it does not flicker.
        let lod = max(log2(1.0 / op.pat_scale), 0.0);
        let k = textureSampleLevel(pic, samp, t, lod);
        ink = vec4f(select(k.rgb / max(k.a, 0.001), vec3f(0.0), k.a <= 0.0), k.a * op.ink.a);
        if (op.pattern == 2u) { ink = vec4f(op.ink.rgb, dot(k.rgb, vec3f(0.333)) * op.ink.a); }
    }
    m *= ink.a;
    if (op.mode == 1u) { return vec4f(old.rgb, old.a * (1.0 - m)); }
    if (op.mode == 2u) { return vec4f(mix(old.rgb, ink.rgb, m), old.a); }
    if (op.mode == 3u) { // only what is picked stays
        return vec4f(old.rgb, old.a * m);
    }
    return over(old, ink.rgb, m);
}
