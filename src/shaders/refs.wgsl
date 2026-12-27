// One reference picture in the window: turned, flipped, without colour, with a grid over it.
struct V { mx: vec4f, crop: vec4f, fill: vec4f, half: vec2f, cells: vec2f, gray: f32, alpha: f32, shown: f32, grid: f32, scale: f32, mirrored: f32, pad: vec2f }
// mx: middle in the window, and the direction of its own x; window size is folded in by `win`.
@group(0) @binding(0) var<uniform> v: V;
@group(0) @binding(1) var<uniform> win: vec4f;
@group(0) @binding(2) var pic: texture_2d<f32>;
@group(0) @binding(3) var soft: sampler;
struct Out { @builtin(position) pos: vec4f, @location(0) q: vec2f }
@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    // A little larger than the picture, so that its edge can fade.
    let k = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    let q = k * (1.0 + 1.5 / max(abs(v.half), vec2f(1.0)));
    let l = q * v.half;
    let d = v.mx.zw;
    let p = v.mx.xy + vec2f(l.x * d.x - l.y * d.y, l.x * d.y + l.y * d.x);
    var o: Out;
    o.pos = vec4f(p.x / win.x * 2.0 - 1.0, 1.0 - p.y / win.y * 2.0, 0.0, 1.0);
    o.q = q;
    return o;
}
@fragment fn fs(i: Out) -> @location(0) vec4f {
    let h = abs(v.half);
    // Softly rounded corners.
    let r = min(3.0 * v.scale, min(h.x, h.y));
    let e = abs(i.q) * h - (h - r);
    let edge = clamp(r - length(max(e, vec2f(0.0))) - min(max(e.x, e.y), 0.0) + 0.5, 0.0, 1.0);
    var q = clamp(i.q, vec2f(-1.0), vec2f(1.0));
    if (v.mirrored > 0.5) { q.x = -q.x; }
    let uv = v.crop.xy + (q * 0.5 + 0.5) * (v.crop.zw - v.crop.xy);
    var c = textureSampleBias(pic, soft, uv, -0.4);
    c = vec4f(mix(c.rgb, vec3f(dot(c.rgb, vec3f(0.2126, 0.7152, 0.0722))), v.gray), c.a);
    var o = mix(vec4f(v.fill.rgb, 1.0), c, v.shown);
    if (v.grid > 0.0) {
        // Even squares, counted from the middle outwards so that both ends are cut alike.
        let g = (q * 0.5) * v.cells + fract(round(v.cells) * 0.5);
        let d = abs(fract(g + 0.5) - 0.5) / v.cells * 2.0 * h;
        let inner = step(abs(q.x), 0.999) * step(abs(q.y), 0.999);
        let m = min(d.x, d.y) / v.scale;
        let k = v.grid * v.shown * inner;
        o = mix(o, vec4f(0.0, 0.0, 0.0, 1.0), (1.0 - smoothstep(0.7, 1.6, m)) * 0.35 * k);
        o = mix(o, vec4f(1.0), (1.0 - smoothstep(0.2, 0.9, m)) * 0.75 * k);
    }
    return o * edge * v.alpha;
}
