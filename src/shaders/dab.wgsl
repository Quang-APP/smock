// The marks a brush leaves in the stroke's mask. One mark is a quad on the flat picture,
// or the triangles of the model it touches, drawn at their place in the picture.
struct View { size: vec2f, tip: u32, grain: f32, hard: f32, round: f32, pad: vec2f }
@group(0) @binding(0) var<uniform> v: View;

struct Out { @builtin(position) pos: vec4f, @location(0) l: vec3f, @location(1) @interpolate(flat) d: vec4f, @location(2) @interpolate(flat) turn: vec2f }

fn clip(p: vec2f) -> vec4f { return vec4f(p.x / v.size.x * 2.0 - 1.0, 1.0 - p.y / v.size.y * 2.0, 0.0, 1.0); }

// c: centre x, y, radius, flow   t: angle, seed
@vertex fn flat_vs(@builtin(vertex_index) i: u32, @location(0) c: vec4f, @location(1) t: vec2f) -> Out {
    let q = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    let r = max(c.z, 0.5) + 1.0;
    var o: Out;
    o.pos = clip(c.xy + q * r);
    o.l = vec3f(q * r, 0.0);
    o.d = vec4f(c.zw, t.y, 1.0);
    o.turn = vec2f(cos(t.x), sin(t.x));
    return o;
}
// On the model `l` is already the place relative to the mark, in pixels: across, along, and off the surface.
@vertex fn model_vs(@location(0) uv: vec2f, @location(1) l: vec3f, @location(2) d: vec4f, @location(3) turn: vec2f) -> Out {
    var o: Out;
    o.pos = clip(uv);
    o.l = l; o.d = d; o.turn = turn;
    return o;
}

fn h21(p: vec2f) -> f32 { let q = fract(p * vec2f(0.1031, 0.11369)); let k = q + dot(q, q.yx + 19.19); return fract((k.x + k.y) * k.x * 7.13); }
fn n21(p: vec2f) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(h21(i), h21(i + vec2f(1.0, 0.0)), u.x), mix(h21(i + vec2f(0.0, 1.0)), h21(i + vec2f(1.0, 1.0)), u.x), u.y);
}

@fragment fn fs(i: Out) -> @location(0) vec4f {
    let px = i.pos.xy;
    let r = max(i.d.x, 0.5);
    // Off the surface counts too, so a mark goes round an edge but not through to the other side.
    var l = vec2f(i.l.x * i.turn.x + i.l.y * i.turn.y, -i.l.x * i.turn.y + i.l.y * i.turn.x);
    var a = 0.0;
    if (v.tip == 1u) { // pixels: whole or nothing, square
        let k = max(abs(i.l.x), abs(i.l.y));
        a = select(0.0, 1.0, max(k, abs(i.l.z)) <= r + 0.001);
        if (v.round > 0.5) { a = select(0.0, 1.0, length(i.l) <= r + 0.05); }
        return vec4f(a * i.d.y);
    }
    if (v.tip == 4u) { l.x *= 3.2; } // flat, for lettering
    let dist = length(vec3f(l, i.l.z));
    let edge = max(r * (1.0 - v.hard), 1.0 * i.d.w);
    a = clamp((r - dist) / edge + 0.5 * min(i.d.w / edge, 1.0), 0.0, 1.0);
    a = mix(a, a * a * (3.0 - 2.0 * a), step(1.5, edge));
    if (i.d.x < 0.5) { a *= i.d.x * 2.0; }
    if (v.tip == 2u) { // chalk: catches on the paper
        let g = n21(px * 0.42) * 0.45 + n21(px * 0.95 + 40.0) * 0.55;
        let press = i.d.y;
        a = smoothstep(0.0, 0.2, a * mix(0.42, 0.74, press) - g * (0.82 + 0.25 * dist / r) + 0.04);
        return vec4f(clamp(a, 0.0, 1.0) * mix(0.55, 1.0, press));
    } else if (v.tip == 3u) { // bristles: thin tracks along the stroke
        let s = l.y / r * 11.0 + i.d.z * 17.0;
        let b = n21(vec2f(s * 0.9, 3.0)) * 0.6 + n21(vec2f(s * 2.7, 9.0)) * 0.4;
        let paper = n21(px * 0.6) * 0.16;
        a *= smoothstep(0.24, 0.52, b + (1.0 - dist / r) * 0.16 - paper + 0.04);
    } else if (v.tip == 5u) { // spray: loose drops
        let k = h21(floor(px * 0.7) + i.d.z * 91.7);
        a = select(0.0, 1.0, k > 1.0 - 0.16 * a * a);
    }
    if (v.tip >= 8u) { return vec4f(clamp(1.0 - dist / r, 0.0, 1.0)); } // how deep inside the stroke: commit.wgsl makes the look from it
    if (v.tip == 6u) { // pencil: fine grain that fills in under pressure
        let g = n21(px * 0.72) * 0.5 + n21(px * 1.55 + 11.0) * 0.5;
        let press = i.d.y;
        a = smoothstep(0.0, 0.34, a * mix(0.3, 0.78, press) - g * 0.78 + 0.1) * mix(0.5, 0.92, press);
        return vec4f(clamp(a, 0.0, 1.0));
    } else if (v.tip == 7u) { // dry ink: a full line that breaks up into streaks where it is light
        let s = l.y / r;
        let b = n21(vec2f(s * 6.0 + 3.0, 5.0)) * 0.55 + n21(vec2f(s * 15.0, 2.0)) * 0.45;
        let long = n21(px * 0.22) * 0.5 + n21(px * 0.9) * 0.5;
        let press = i.d.y;
        a *= smoothstep(-0.03, 0.09, b * 0.95 + press * 0.62 - long * 0.62 - 0.36);
        return vec4f(clamp(a, 0.0, 1.0));
    }
    if (v.grain > 0.0) { a *= mix(1.0, 0.35 + 0.9 * n21(px * 0.8), v.grain); }
    return vec4f(clamp(a, 0.0, 1.0) * i.d.y);
}
