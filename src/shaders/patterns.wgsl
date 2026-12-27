// Surfaces drawn by rule. `p` is in cells; `per` is how many cells fit the picture, so that a
// repeating picture gets a repeating surface (0 = never mind).
// Answer: x shade (-1 dark .. 1 light), y roughness change, z height 0..1.

fn wrapc(c: vec2i, per: vec2i) -> vec2i { return select(c, ((c % max(per, vec2i(1))) + per) % max(per, vec2i(1)), per > vec2i(0)); }
fn hash2(c: vec2i, seed: u32) -> vec2f {
    var v = vec3u(bitcast<vec2u>(c), seed) * vec3u(1664525u, 1013904223u, 2654435761u) + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v = v ^ (v >> vec3u(16u));
    v.x += v.y * v.z; v.y += v.z * v.x;
    return vec2f(v.xy & vec2u(65535u)) / 65535.0;
}
fn noise(p: vec2f, per: vec2i, seed: u32) -> f32 {
    let i = vec2i(floor(p)); let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash2(wrapc(i, per), seed).x; let b = hash2(wrapc(i + vec2i(1, 0), per), seed).x;
    let c = hash2(wrapc(i + vec2i(0, 1), per), seed).x; let d = hash2(wrapc(i + vec2i(1, 1), per), seed).x;
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}
fn fbm(p: vec2f, per: vec2i, seed: u32) -> f32 {
    return noise(p, per, seed) * 0.5 + noise(p * 2.0, per * 2, seed + 1u) * 0.27 + noise(p * 4.0, per * 4, seed + 2u) * 0.15 + noise(p * 8.0, per * 8, seed + 3u) * 0.08;
}
/// Distance to the nearest and to the second nearest point.
fn cells(p: vec2f, per: vec2i, seed: u32) -> vec3f {
    let i = vec2i(floor(p)); let f = fract(p);
    var a = 9.0; var b = 9.0; var id = 0.0;
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let o = vec2i(x, y); let h = hash2(wrapc(i + o, per), seed);
        let d = length(vec2f(o) + 0.15 + h * 0.7 - f);
        if (d < a) { b = a; a = d; id = h.x; } else if (d < b) { b = d; }
    } }
    return vec3f(a, b, id);
}
fn surface(kind: u32, p: vec2f, per: vec2i) -> vec3f {
    switch kind {
        case 1u: { let n = noise(p * 4.0, per * 4, 7u); return vec3f(n * 0.5 - 0.25, 0.0, n); } // grain
        case 2u: { // cloth: threads over and under
            let c = vec2i(floor(p)); let f = fract(p) - 0.5;
            let up = ((c.x + c.y) & 1) == 0;
            let t = select(f, f.yx, up);
            let h = (1.0 - pow(abs(t.x) * 2.0, 2.0) * 0.85) * (0.62 + 0.38 * cos(t.y * 3.14159));
            return vec3f(h * 1.3 - 0.75 + (hash2(wrapc(c, per), 3u).x - 0.5) * 0.25, 0.1 - h * 0.1, h);
        }
        case 3u: { // knit: little V shapes in columns
            let x = fract(p.x) * 2.0; let s = floor(x); let fx = fract(x);
            let y = fract(p.y * 1.3 + select(fx, 1.0 - fx, s > 0.5) * 0.75);
            let h = (1.0 - pow(abs(y - 0.5) * 2.0, 2.5)) * (1.0 - pow(abs(fx - 0.5) * 2.0, 4.0));
            return vec3f(h * 1.3 - 0.85, 0.05, h);
        }
        case 4u: { let c = cells(p, per, 11u); let h = smoothstep(0.02, 0.28, c.y - c.x); return vec3f(h * 0.8 - 0.6 + (c.z - 0.5) * 0.3, (1.0 - h) * 0.2, h * (0.8 + 0.2 * c.z)); } // leather
        case 5u: { // wood: long lines that bend round knots
            let q = vec2f(p.x * 0.22, p.y);
            let per2 = vec2i(vec2f(per) * vec2f(0.22, 1.0));
            let n = noise(q, per2, 21u) * 2.2 + p.y * 0.9;
            let r = abs(fract(n * 1.6) - 0.5) * 2.0;
            let f = noise(vec2f(p.x * 0.5, p.y * 9.0), vec2i(vec2f(per) * vec2f(0.5, 9.0)), 23u);
            let h = smoothstep(0.0, 0.55, r) * 0.75 + f * 0.25;
            return vec3f(h * 1.4 - 0.95, (1.0 - h) * 0.15, h);
        }
        case 6u: { let n = noise(vec2f(p.x * 0.35, p.y * 14.0), vec2i(vec2f(per) * vec2f(0.35, 14.0)), 31u); return vec3f(n * 0.5 - 0.25, n * 0.22 - 0.08, n * 0.5); } // brushed
        case 7u: { let c = cells(p * 0.8, vec2i(vec2f(per) * 0.8), 41u); let h = c.x * c.x; return vec3f(h * 0.6 - 0.2, 0.0, h); } // hammered
        case 8u: { let n = fbm(p, per, 51u); let m = smoothstep(0.42, 0.6, n); return vec3f(n - 0.7 + m * 0.5, m * 0.5, m * 0.6 + n * 0.4); } // rust
        case 9u: { // stone
            let c = cells(p * 0.7 + (fbm(p, per, 61u) - 0.5) * 0.8, vec2i(vec2f(per) * 0.7), 63u);
            let k = smoothstep(0.0, 0.09, c.y - c.x); let n = fbm(p * 2.0, per * 2, 65u);
            return vec3f((n - 0.5) * 0.9 + (k - 1.0) * 0.7 + (c.z - 0.5) * 0.35, 0.0, k * (0.65 + n * 0.35));
        }
        case 10u: { // fur: short strokes in rows
            var h = 0.0; var s = 0.0;
            for (var r = 0; r < 3; r++) {
                let q = p * vec2f(3.0, 1.1) + vec2f(f32(r) * 0.37, f32(r) * 0.33);
                let c = vec2i(floor(q)); let k = hash2(wrapc(c, vec2i(vec2f(per) * vec2f(3.0, 1.1))), 71u + u32(r)); let f = fract(q);
                let w = 1.0 - smoothstep(0.0, 0.5, abs(f.x - 0.5 - (f.y - 0.5) * (k.x - 0.5) * 0.9) + f.y * 0.22);
                if (w * (1.0 - f.y * 0.5) > h) { h = w * (1.0 - f.y * 0.5); s = k.y; }
            }
            return vec3f(h * 0.9 - 0.6 + (s - 0.5) * 0.5, 0.1, h);
        }
        default: { return vec3f(0.0, 0.0, 0.0); }
    }
}
/// How many pixels of a 1024 picture one cell takes.
fn cell_px(kind: u32) -> f32 {
    switch kind { case 1u: { return 10.0; } case 2u: { return 11.0; } case 3u: { return 22.0; } case 4u: { return 26.0; } case 5u: { return 46.0; } case 6u: { return 40.0; } case 7u: { return 44.0; } case 8u: { return 90.0; } case 9u: { return 90.0; } case 10u: { return 30.0; } default: { return 32.0; } }
}
