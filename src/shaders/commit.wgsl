// Makes the new pixels of a tile from the old ones: a stroke, a fill, an erased part.
struct Op { ink: vec4f, size: vec2f, pat_scale: f32, pat_turn: f32, pat_size: vec2f, opacity: f32, mode: u32, sel: u32, pattern: u32, wrap: u32, look: u32, vary: f32, pa: f32, pb: f32, pc: f32 }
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
fn h21(p: vec2f) -> f32 { let q = fract(p * vec2f(0.1031, 0.11369)); let k = q + dot(q, q.yx + 19.19); return fract((k.x + k.y) * k.x * 7.13); }
fn n21(p: vec2f) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(h21(i), h21(i + vec2f(1.0, 0.0)), u.x), mix(h21(i + vec2f(0.0, 1.0)), h21(i + vec2f(1.0, 1.0)), u.x), u.y);
}
// Lighter goes towards warm light, darker towards a cool shadow, so that one ink gives a whole family of colours.
fn toned(c: vec3f, t: f32) -> vec3f {
    if (t > 0.0) {
        // Weak channels rise faster than strong ones: orange turns to yellow before it turns to white.
        let k = min(t, 1.5);
        return mix(pow(max(c, vec3f(0.02)), vec3f(1.0 / (1.0 + 1.5 * k))), vec3f(1.0, 0.985, 0.92), k * k * 0.2);
    }
    return c * mix(vec3f(1.0), vec3f(0.4, 0.38, 0.5), min(-t, 1.3));
}
@fragment fn fs(i: Out) -> @location(0) vec4f {
    let l = min(vec2u(i.l), vec2u(127u));
    let p = i.at * TILE + l;
    let old = tile_px(pool, i.code, l);
    if (f32(p.x) >= op.size.x || f32(p.y) >= op.size.y) { return vec4f(0.0); }
    let got = textureLoad(mask, p, 0).rg;
    var m = min(got.r, 1.0);
    var tone = 0.0;
    if (op.look == 1u) { tone = select(0.0, got.g / max(got.r, 0.0001), got.r > 0.002) * op.vary; }
    else if (op.look > 1u) {
        // The mask says how deep a pixel lies inside the stroke, from 0 at its edge to 1 at its middle.
        let f = m; let at = vec2i(p);
        let g = vec2f(textureLoad(mask, at + vec2i(1, 0), 0).r - textureLoad(mask, at - vec2i(1, 0), 0).r, textureLoad(mask, at + vec2i(0, 1), 0).r - textureLoad(mask, at - vec2i(0, 1), 0).r) * 0.5;
        let px = max(length(g), 0.0015);
        if (op.look == 2u) { // watercolour: pale inside, paint gathers along the edge
            let q = vec2f(p);
            let pool_ = n21(q * 0.021) * 0.6 + n21(q * 0.055 + 9.0) * 0.4;
            let e = f + (n21(q * 0.09) - 0.5) * 0.14 * smoothstep(0.0, 0.2, f);
            let rim = 1.0 - smoothstep(0.03, 0.2, e);
            m = clamp(e / max(px, 0.02), 0.0, 1.0) * clamp(0.3 + 0.34 * pool_ + rim * 0.38, 0.0, 1.0) * (0.9 + 0.2 * n21(q * 0.55));
        } else if (op.look == 3u) { // light: a white heart and a glow around it; `vary` thins the heart
            let e = 0.68 + 0.14 * op.vary; let heart = smoothstep(e - px, e + 0.04 + px, f);
            m = max(heart, f * f * 0.8 + f * 0.1);
            tone = heart * 1.45;
        } else { // filled, with a dark edge
            m = clamp(f / px, 0.0, 1.0);
            tone = -1.15 * (1.0 - clamp((f - 0.26) / px + 0.5, 0.0, 1.0)) + 0.55 * op.vary * smoothstep(0.62, 0.95, f);
        }
    }
    m *= op.opacity;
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
    if (tone != 0.0) { ink = vec4f(toned(ink.rgb, tone), ink.a); }
    if (op.mode == 1u) { return vec4f(old.rgb, old.a * (1.0 - m)); }
    if (op.mode == 2u) { return vec4f(mix(old.rgb, ink.rgb, m), old.a); }
    if (op.mode == 3u) { // only what is picked stays
        return vec4f(old.rgb, old.a * m);
    }
    return over(old, ink.rgb, m);
}
