// Adjustment/group/mask variant of the tile compositor. The plain and group-only shaders remain unchanged.
// Keep blend and material calculations in sync with the plain compositor.
struct Doc { size: vec2f, count: u32, cols: u32, rows: u32, wrap: u32, seams: u32, straight: u32 }
struct L { opacity: f32, blend: u32, flags: u32, pattern: u32, rough: f32, metal: f32, bump: f32, raise: f32, glow: f32, scale: f32, angle: f32, tint: f32, group: u32, group_opacity: f32, mask: u32, pad: u32, adjustment: u32, p0: f32, p1: f32, p2: f32 }
@group(0) @binding(0) var<uniform> doc: Doc;
@group(0) @binding(1) var pool: texture_2d_array<f32>;
@group(0) @binding(2) var<storage, read> layers: array<L>;
@group(0) @binding(3) var<storage, read> codes: array<vec2u>;
@group(0) @binding(4) var place: texture_2d<u32>;
@group(0) @binding(5) var seams: texture_2d<i32>;

@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) at: vec2u) -> @builtin(position) vec4f {
    let q = vec2f(f32(i & 1u), f32(i >> 1u));
    let p = (vec2f(at) + q) * 128.0 / doc.size;
    return vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
fn lum(c: vec3f) -> f32 { return dot(c, vec3f(0.3, 0.59, 0.11)); }
fn blend(mode: u32, b: vec3f, s: vec3f) -> vec3f {
    switch mode {
        case 1u: { return b * s; }
        case 2u: { return b + s - b * s; }
        case 3u: { return select(1.0 - 2.0 * (1.0 - b) * (1.0 - s), 2.0 * b * s, b <= vec3f(0.5)); }
        case 4u: {
            let d = select(sqrt(b), ((16.0 * b - 12.0) * b + 4.0) * b, b <= vec3f(0.25));
            return select(b + (2.0 * s - 1.0) * (d - b), b - (1.0 - 2.0 * s) * b * (1.0 - b), s <= vec3f(0.5));
        }
        case 5u: { return min(b + s, vec3f(1.0)); }
        case 6u: { return min(b, s); }
        case 7u: { return max(b, s); }
        case 8u: { // colour of the layer, light and dark of what lies below
            var c = s + (lum(b) - lum(s));
            let l = lum(c); let n = min(c.x, min(c.y, c.z)); let x = max(c.x, max(c.y, c.z));
            if (n < 0.0) { c = l + (c - l) * l / (l - n); }
            if (x > 1.0) { c = l + (c - l) * (1.0 - l) / (x - l); }
            return c;
        }
        default: { return s; }
    }
}
// HSL operates on the same unassociated RGB values as the paint compositor.
// Neutral grays stay neutral, and hue can wrap both directions.
fn hue_sat(c: vec3f, turn: f32, amount: f32) -> vec3f {
    let hi = max(c.r, max(c.g, c.b));
    let lo = min(c.r, min(c.g, c.b));
    let d = hi - lo;
    if (d < 0.00001) { return c; }
    let light = (hi + lo) * 0.5;
    var hue = 0.0;
    if (hi == c.r) { hue = (c.g - c.b) / d; }
    else if (hi == c.g) { hue = 2.0 + (c.b - c.r) / d; }
    else { hue = 4.0 + (c.r - c.g) / d; }
    let span = 1.0 - abs(2.0 * light - 1.0);
    let sat = clamp(d / max(span, 0.00001) * (1.0 + amount), 0.0, 1.0);
    let rgb = clamp(abs(fract(vec3f(hue / 6.0 + turn) + vec3f(0.0, 2.0/3.0, 1.0/3.0)) * 6.0 - 3.0) - 1.0, vec3f(0.0), vec3f(1.0));
    return clamp(vec3f(light) + (rgb - 0.5) * span * sat, vec3f(0.0), vec3f(1.0));
}
fn corrected(c: vec3f, y: L) -> vec3f {
    switch y.adjustment {
        case 1u: { return hue_sat(c, y.p0, y.p1); }
        case 2u: {
            let gain = select(1.0 + y.p1, 1.0 / (1.0 - 0.95 * y.p1), y.p1 > 0.0);
            return clamp((c - 0.5) * gain + 0.5 + y.p0, vec3f(0.0), vec3f(1.0));
        }
        case 3u: {
            let v = clamp((c - y.p0) / max(y.p1 - y.p0, 0.001), vec3f(0.0), vec3f(1.0));
            return pow(v, vec3f(1.0 / y.p2));
        }
        default: { return c; }
    }
}
fn cover_mask(y: L, tile: u32, l: vec2u) -> f32 {
    if (y.mask == 0xffffffffu) { return 1.0; }
    let m = tile_px(pool, codes[y.mask * doc.cols * doc.rows + tile], l);
    return 1.0 - m.a * (1.0 - lum(m.rgb)) * layers[y.mask].opacity;
}
struct Out { @location(0) color: vec4f, @location(1) mat: vec4f, @location(2) height: vec4f }

fn compose(at: vec2u) -> Out {
    var q = at;
    if (doc.seams != 0u) { q = vec2u(vec2i(at) + textureLoad(seams, at, 0).xy); }
    let t = q / TILE; let l = q % TILE; let tile = t.y * doc.cols + t.x;
    var acc = vec4f(0.0); // premultiplied
    var rough = 0.65; var metal = 0.0; var glow = 0.0; var height = 0.0;
    var base = 0.0;
    var pos = vec2f(0.0); var have = false;
    // Group opacity mixes the whole composited result with what lay below
    // the group, rather than multiplying each overlapping child separately.
    // This preserves existing pass-through blending and material coverage.
    var group = 0u; var strength = 1.0;
    var old_color = acc;
    var old_mat = vec4f(rough, metal, glow, height);
    var old_base = base;
    // An extra iteration closes the last group even at the top of the stack.
    for (var n = 0u; n <= doc.count; n++) {
        var next_group = 0u;
        if (n < doc.count) { next_group = layers[n].group; }
        if (next_group != group) {
            if (group != 0u) {
                acc = mix(old_color, acc, strength);
                let m = mix(old_mat, vec4f(rough, metal, glow, height), strength);
                rough = m.x; metal = m.y; glow = m.z; height = m.w;
                base = mix(old_base, base, strength);
            }
            group = next_group;
            if (group != 0u) {
                old_color = acc; old_mat = vec4f(rough, metal, glow, height); old_base = base;
                strength = layers[n].group_opacity;
            } else { strength = 1.0; }
        }
        if (n == doc.count) { break; }
        let y = layers[n];
        // A mask is sampled only by its owner; it is never a color layer.
        if ((y.flags & 8u) != 0u || strength == 0.0) { continue; }
        // Adjustment rows transform the accumulated unassociated color,
        // preserving coverage, clipping base and all material maps.
        // Code 4 is an exact identity, including on partially clear pixels.
        if (y.adjustment != 0u) {
            if (y.adjustment != 4u && (y.flags & 1u) != 0u && y.opacity > 0.0 && acc.a > 0.0) {
                let a = y.opacity * cover_mask(y, tile, l);
                if (a > 0.0) {
                    let c = acc.rgb / acc.a;
                    acc = vec4f(mix(c, corrected(c,y), a) * acc.a, acc.a);
                }
            }
            continue;
        }
        let clip = (y.flags & 2u) != 0u;
        if ((y.flags & 1u) == 0u) { if (!clip) { base = 0.0; } continue; }
        var s = tile_px(pool, codes[n * doc.cols * doc.rows + tile], l);
        let coverage = s.a * cover_mask(y, tile, l);
        var a = coverage * y.opacity;
        if (clip) { a *= base; } else { base = coverage; }
        if (a <= 0.0) { continue; }
        if ((y.flags & 4u) != 0u) {
            var f = vec3f(0.0);
            if (y.pattern != 0u) {
                if (!have) { pos = pattern_at(place, q, doc.size, doc.wrap != 0u); have = true; }
                let px = cell_px(y.pattern) * y.scale;
                let size = select(doc.size, vec2f(0.0), doc.wrap != 0u);
                var per = vec2i(round(size / px));
                var u = pos / px;
                if (y.angle != 0.0) { let c = cos(y.angle); let k = sin(y.angle); u = vec2f(u.x * c + u.y * k, -u.x * k + u.y * c); per = vec2i(0); }
                else if (doc.wrap == 0u) { per = max(per, vec2i(1)); if (y.pattern == 2u) { per = (per + 1) / 2 * 2; } if (y.pattern == 5u || y.pattern == 6u || y.pattern == 10u) { per = max((per + 5) / 10 * 10, vec2i(10)); } u = pos / doc.size * vec2f(per); }
                f = surface(y.pattern, u, per);
            }
            s = vec4f(clamp(s.rgb * (1.0 + f.x * y.tint * 0.9) + max(f.x, 0.0) * y.tint * 0.08, vec3f(0.0), vec3f(1.0)), s.a);
            rough = mix(rough, clamp(y.rough + f.y * step(0.01, y.bump + y.tint), 0.04, 1.0), a);
            metal = mix(metal, y.metal, a);
            glow = mix(glow, y.glow, a);
            height = mix(height, y.raise + f.z * y.bump, a);
        }
        let b = select(acc.rgb / max(acc.a, 0.0001), vec3f(0.0), acc.a <= 0.0);
        let c = mix(s.rgb, blend(y.blend, b, s.rgb), acc.a);
        acc = vec4f(c * a + acc.rgb * (1.0 - a), a + acc.a * (1.0 - a));
    }
    var o: Out;
    if (doc.straight != 0u) { acc = vec4f(select(acc.rgb / max(acc.a, 0.0001), vec3f(0.0), acc.a <= 0.0), acc.a); }
    o.color = acc;
    o.mat = vec4f(1.0, rough, metal, glow);
    o.height = vec4f(height);
    return o;
}
@fragment fn fs_color(@builtin(position) p: vec4f) -> @location(0) vec4f { return compose(vec2u(p.xy)).color; }
@fragment fn fs_all(@builtin(position) p: vec4f) -> Out { return compose(vec2u(p.xy)); }
