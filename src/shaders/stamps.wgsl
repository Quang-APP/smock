// Marks that are little pictures of their own: leaves, blades of grass, puffs, links of a chain. Everything is
// worked out here, no picture is loaded. What lies on top hides what is below, and every mark carries how much
// lighter or darker than the ink it is: red holds the coverage, green the tone times the coverage.
struct View { size: vec2f, tip: u32, grain: f32, hard: f32, round: f32, pad: vec2f }
@group(0) @binding(0) var<uniform> v: View;

struct Out { @builtin(position) pos: vec4f, @location(0) l: vec3f, @location(1) @interpolate(flat) d: vec4f, @location(2) @interpolate(flat) turn: vec2f, @location(3) @interpolate(flat) e: vec3f }

fn clip(p: vec2f) -> vec4f { return vec4f(p.x / v.size.x * 2.0 - 1.0, 1.0 - p.y / v.size.y * 2.0, 0.0, 1.0); }

// c: centre x, y, radius, flow   t: angle, seed   e: tone, mirrored or not (-1, 1), which mark
@vertex fn flat_vs(@builtin(vertex_index) i: u32, @location(0) c: vec4f, @location(1) t: vec2f, @location(4) e: vec3f) -> Out {
    let q = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    let r = max(c.z, 0.5) + 1.0;
    var o: Out;
    o.pos = clip(c.xy + q * r);
    o.l = vec3f(q * r, 0.0);
    o.d = vec4f(c.zw, t.y, 1.0);
    o.turn = vec2f(cos(t.x), sin(t.x));
    o.e = e;
    return o;
}
@vertex fn model_vs(@location(0) uv: vec2f, @location(1) l: vec3f, @location(2) d: vec4f, @location(3) turn: vec2f, @location(4) e: vec3f) -> Out {
    var o: Out;
    o.pos = clip(uv);
    o.l = l; o.d = d; o.turn = turn; o.e = e;
    return o;
}

const TAU = 6.2831853;
fn h11(p: f32) -> f32 { var q = fract(p * 0.1031); q *= q + 33.33; q *= q + q; return fract(q); }
fn h21(p: vec2f) -> f32 { let q = fract(p * vec2f(0.1031, 0.11369)); let k = q + dot(q, q.yx + 19.19); return fract((k.x + k.y) * k.x * 7.13); }
fn n21(p: vec2f) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(h21(i), h21(i + vec2f(1.0, 0.0)), u.x), mix(h21(i + vec2f(0.0, 1.0)), h21(i + vec2f(1.0, 1.0)), u.x), u.y);
}
fn cloudy(p: vec2f) -> f32 { return n21(p) * 0.55 + n21(p * 2.1 + 7.3) * 0.29 + n21(p * 4.3 + 1.7) * 0.16; }
fn turned(p: vec2f, a: f32) -> vec2f { let c = cos(a); let s = sin(a); return vec2f(p.x * c + p.y * s, -p.x * s + p.y * c); }
fn rod(p: vec2f, a: vec2f, b: vec2f, w: f32) -> f32 { let q = p - a; let d = b - a; return length(q - d * clamp(dot(q, d) / dot(d, d), 0.0, 1.0)) - w; }

// A blade that grows along x from 0 to `len`, bends by `bend` and ends in a point. Answers its edge and how far along.
fn blade(p: vec2f, len: f32, bend: f32, w: f32) -> vec2f {
    let t = p.x / len;
    let c = clamp(t, 0.0, 1.0);
    let y = p.y - bend * c * c;
    let wide = w * pow(1.0 - c, 0.75) * mix(0.72, 1.0, smoothstep(0.0, 0.25, c));
    return vec2f(max(abs(y) / sqrt(1.0 + 4.0 * bend * bend * c * c / (len * len)) - wide, max(-p.x, p.x - len)), c);
}

@fragment fn fs(i: Out) -> @location(0) vec4f {
    let r = max(i.d.x, 0.5);
    let flow = i.d.y; let seed = i.d.z;
    let k = u32(i.e.z + 0.5);
    // One unit is the radius of the mark; `px` is a pixel in those units.
    var u = vec2f(i.l.x * i.turn.x + i.l.y * i.turn.y, -i.l.x * i.turn.y + i.l.y * i.turn.x) / r;
    let px = 1.0 / r;
    if (abs(i.l.z) > r * 0.7) { return vec4f(0.0); }
    let lit = normalize(vec2f(-0.55, -0.83));
    // Light comes from above however the mark is turned.
    var sun = vec2f(lit.x * i.turn.x + lit.y * i.turn.y, -lit.x * i.turn.y + lit.y * i.turn.x);
    u.y *= i.e.y; sun.y *= i.e.y;
    let far = length(u);
    var d = 1.0;        // edge: below 0 is inside
    var soft = px;      // how wide the edge is
    var a = -1.0;       // coverage, where it is not simply the edge
    var t = i.e.x;      // tone
    let s = seed * 113.0;
    switch k {
        case 12u: { // hair: strands side by side, each a little lighter or darker
            let n = clamp(r * 0.34, 3.0, 11.0);
            let q = u.y * n; let id = floor(q + 0.5); let f = q - id;
            let h = h11(id + 31.0); let w = 0.3 + 0.24 * h11(id + 7.0);
            let line = (abs(f) - w) / n;
            // Between the strands lies shadow; only at the rim does one see through.
            d = max(select(line, -px, abs(u.y) < 0.74), max(far - 1.0, abs(u.x) - 0.42));
            t = mix(-0.95, (h * 2.0 - 1.0) * 0.9 - abs(u.y) * 0.25, clamp(0.5 - line * r, 0.0, 1.0));
        }
        case 13u: { // fur: a tuft of fine hairs
            d = 9.0;
            for (var j = 0; j < 6; j++) {
                let f = f32(j); let a0 = (f - 2.5) * 0.13 + (h11(s + f) - 0.5) * 0.35;
                let b = blade(turned(u - vec2f(-0.9 + 0.3 * h11(s + f * 2.7), (f - 2.5) * 0.19), a0), 0.95 + 0.6 * h11(s + f * 3.7), (h11(s + f * 5.1) - 0.5) * 0.7, 0.062);
                if (b.x < d) { d = b.x; t = i.e.x * 0.35 + (h11(s + f * 9.0) - 0.5) * 0.9 + (b.y - 0.5) * 0.35; }
            }
        }
        case 14u: { // hatching: one stroke across, all of them at the same slant
            let m = (h11(s) - 0.5) * 0.22; let c = (u.x - m) / 0.86;
            d = max(abs(u.y - 0.04 * sin(u.x * 2.4 + s)) - 0.058 * sqrt(max(1.0 - c * c, 0.0)), abs(c) * 0.86 - 0.86);
            t = 0.0;
        }
        case 15u: { // grass: three blades from one root, darker below
            d = 9.0;
            let p = vec2f(0.94 - u.y, u.x);
            for (var j = 0; j < 3; j++) {
                let f = f32(j); let a0 = (f - 1.0) * 0.2 + (h11(s + f) - 0.5) * 0.3;
                let b = blade(turned(p - vec2f(0.0, (f - 1.0) * 0.08), a0), 1.3 + 0.5 * h11(s + f * 3.1), (h11(s + f * 7.7) - 0.5) * 1.1, 0.085 + 0.03 * h11(s + f * 2.3));
                if (b.x < d) { d = b.x; t = i.e.x * 0.45 + (h11(s + f * 5.9) - 0.5) * 0.55 + (b.y - 0.5) * 1.1; }
            }
        }
        case 16u: { // a leaf with its rib
            let x = (u.x + 0.92) / 1.84; let bend = (seed - 0.5) * 0.5;
            let y = u.y - bend * (x * x - x);
            let c = clamp(x, 0.0, 1.0);
            let w = 0.4 * pow(max(sin(3.1416 * pow(c, 0.72)), 0.0001), 0.85) * (1.0 - 0.25 * c);
            d = max(abs(y) - w, max(-x, x - 1.0));
            d = min(d, rod(u, vec2f(-1.0, -bend * 0.02), vec2f(-0.8, 0.0), 0.03));
            let rib = smoothstep(0.03 + px, 0.0, abs(y)) * step(x, 0.9);
            let side = smoothstep(px * 2.0, 0.02, abs(fract((x - abs(y) * 0.55) * 5.0) - 0.5) * 0.3) * smoothstep(8.0, 20.0, r);
            t = i.e.x * 0.75 + sign(y) * sign(sun.y) * 0.16 + rib * 0.5 - side * 0.12 - (1.0 - c) * 0.1;
        }
        case 18u: { // a twig of needles
            d = rod(u, vec2f(-0.98, 0.0), vec2f(0.72, 0.0), 0.028);
            t = i.e.x * 0.5 - 0.55;
            let y = abs(u.y);
            let n = 0.15; let base = (floor((u.x - y * 0.95) / n) + 0.5) * n;
            if (base > -0.8 && base < 0.8) {
                let h = h21(vec2f(base * 40.0, s + sign(u.y)));
                let l = (0.42 * (1.0 - smoothstep(0.1, 0.95, base)) + 0.16) * (0.8 + 0.3 * h);
                let b = blade(turned(vec2f(u.x - base, y), 0.81), l * 1.25, 0.04, 0.045);
                if (b.x < d) { d = b.x; t = i.e.x * 0.6 + (h - 0.5) * 0.5 + b.y * 0.45; }
            }
        }
        case 19u: { // a flower
            let n = 5.0 + floor(seed * 2.99) ;
            let g = atan2(u.y, u.x); let c = abs(cos(g * n * 0.5));
            d = far - (0.5 + 0.46 * pow(c, 0.6));
            t = i.e.x * 0.35 - 0.35 * (1.0 - smoothstep(0.15, 0.75, far)) - 0.45 * (1.0 - smoothstep(0.0, 0.35, c)) + 0.2 * smoothstep(0.6, 0.95, far);
            let m = far - 0.23;
            t = mix(t, 1.15 + 0.3 * dot(u, sun), clamp(0.5 - m * r, 0.0, 1.0));
        }
        case 20u: { // a puff of cloud, sun from above
            let n = cloudy(u * 2.3 + s) - 0.5;
            let e = far + n * 0.34;
            soft = max(0.16, px); d = e - 0.84;
            let up = dot(u, sun);
            t = clamp(up * 1.05 + n * 0.9 + 0.12, -0.75, 1.0) * 0.95 + i.e.x * 0.08;
        }
        case 21u: { // a rock with flat sides
            d = -9.0; var best = -9.0;
            let n = 7.0;
            for (var j = 0; j < 7; j++) {
                let g = (f32(j) + (h11(s + f32(j)) - 0.5) * 0.7) / n * TAU;
                let q = vec2f(cos(g), sin(g)); let h = 0.66 + 0.2 * h11(s + f32(j) * 3.3);
                let e = dot(u, q) - h; d = max(d, e);
                let in_ = dot(u - sun * 0.19, q) / h;
                if (in_ > best) { best = in_; t = dot(q, sun) * 0.85 + (h11(s + f32(j) * 8.1) - 0.5) * 0.3; }
            }
            if (best < 0.42) { t = 0.55 + i.e.x * 0.1; } // the top
            t += i.e.x * 0.25 - 0.12 + (n21(u * 9.0 + s) - 0.5) * 0.18;
        }
        case 22u: { // a pebble
            let g = atan2(u.y, u.x);
            let w = 0.8 + 0.1 * sin(g * 2.0 + s) + 0.07 * sin(g * 3.0 + s * 1.7);
            d = far - w;
            t = i.e.x * 0.55 + dot(u, sun) * 0.75 - 0.3 * smoothstep(0.55, 0.9, far / w) * step(dot(u, sun), 0.0);
            t += 0.5 * (1.0 - smoothstep(0.1, 0.2 + px, length(u - sun * 0.45)));
        }
        case 23u: { // smoke
            let n = cloudy(u * 1.9 + s); let m = cloudy(u * 3.1 - s * 0.7 + 20.0);
            a = smoothstep(1.0, 0.12, far + (n - 0.5) * 1.1) * smoothstep(1.0, 0.75, far);
            a *= mix(0.55, 1.0, m);
            t = (m - 0.5) * 1.5 + dot(u, sun) * 0.55 + i.e.x * 0.15;
        }
        case 24u: { // a tongue of fire, lightest at its heart
            let y = (0.95 - u.y) / 1.9; let c = clamp(y, 0.0, 1.0);
            let sway = sin(c * 4.2 + s) * 0.24 * c;
            let w = 0.48 * pow(max(sin(3.1416 * pow(c, 0.52)), 0.0001), 0.9) * (1.0 - 0.3 * c);
            d = max(abs(u.x - sway) - w, max(-y, y - 1.0));
            let heart = 1.0 - smoothstep(0.0, 1.0, abs(u.x - sway) / max(w * 0.95, 0.01));
            t = -0.35 + 1.5 * heart * (1.0 - smoothstep(0.12, 0.78, c)) - c * 0.45 + i.e.x * 0.2;
        }
        case 25u: { // a gleam with four points
            let q = abs(u);
            let e = pow(pow(q.x, 0.52) + pow(q.y, 0.52), 1.0 / 0.52) - 0.96;
            let star = clamp(0.5 - e * r * 0.55, 0.0, 1.0);
            let halo = pow(max(1.0 - far * 1.25, 0.0), 2.2) * 0.55;
            a = max(star, halo);
            t = mix(0.1, 1.5, smoothstep(0.5, 0.02, far) * star) + i.e.x * 0.15;
        }
        case 26u: { // a bubble
            let rim = abs(far - 0.88) - 0.05;
            let edge = clamp(0.5 - rim * r, 0.0, 1.0);
            let body = clamp(0.5 - (far - 0.88) * r, 0.0, 1.0) * (0.1 + 0.28 * smoothstep(0.35, 0.9, far));
            let g = dot(normalize(u + 0.0001), sun);
            let arc = clamp(0.5 - (abs(far - 0.66) - 0.055) * r, 0.0, 1.0) * smoothstep(0.84, 0.94, g);
            let dot_ = clamp(0.5 - (length(u + sun * 0.56) - 0.07) * r, 0.0, 1.0);
            a = max(max(edge, body), max(arc, dot_));
            t = mix(0.15 + g * 0.5, 1.6, max(arc, dot_));
        }
        case 27u: { // drops flung about
            d = far - 0.34 - 0.035 * sin(atan2(u.y, u.x) * 3.0 + s) - 0.02 * sin(atan2(u.y, u.x) * 7.0 - s);
            for (var j = 0; j < 8; j++) {
                let f = f32(j); let g = (f + h11(s + f)) / 8.0 * TAU; let l = mix(0.42, 0.9, h11(s + f * 2.9));
                let c = vec2f(cos(g), sin(g)) * l; let w = mix(0.1, 0.025, l) * (0.6 + 1.1 * h11(s + f * 6.1));
                d = min(d, length(u - c) - w);
                if (h11(s + f * 4.7) > 0.7) { d = min(d, rod(u, c * 0.35, c, w * 0.5)); }
            }
            t = i.e.x * 0.4;
        }
        case 28u: { d = far - 0.94; } // a dot
        case 29u: { // a stitch with its shadow
            d = rod(u, vec2f(-0.68, 0.0), vec2f(0.68, 0.0), 0.2);
            t = u.y * sun.y * 3.2 + 0.2 - 0.45 * smoothstep(0.5, 0.82, abs(u.x));
            let sh = rod(u + sun * 0.09, vec2f(-0.66, 0.0), vec2f(0.66, 0.0), 0.2);
            if (d > 0.0) { a = clamp(0.5 - sh * r, 0.0, 1.0) * 0.45 * step(px, d) + clamp(0.5 - d * r, 0.0, 1.0); t = mix(-1.2, t, clamp(0.5 - d * r, 0.0, 1.0)); }
        }
        case 30u: { // one turn of a rope
            let q = turned(u, 0.72); let e = length(q / vec2f(0.95, 0.4)) - 1.0;
            d = e * 0.4;
            let line = smoothstep(0.02, 0.07, abs(fract(q.y * 4.5) - 0.5)) ;
            t = dot(vec2f(0.0, u.y), sun) * 1.1 + 0.28 - 1.15 * smoothstep(-0.3, 0.0, e) - (1.0 - line) * 0.14;
        }
        case 31u: { // a link: from the front, then from the side
            if (seed < 0.5) {
                let e = rod(u, vec2f(-0.44, 0.0), vec2f(0.44, 0.0), 0.0);
                d = abs(e - 0.4) - 0.125;
                let n = normalize(vec2f(u.x - clamp(u.x, -0.44, 0.44), u.y) + 0.0001) * sign(e - 0.4);
                t = dot(n, sun) * abs(e - 0.4) * 7.0 + 0.1;
            } else {
                d = rod(u, vec2f(-0.62, 0.0), vec2f(0.62, 0.0), 0.13);
                t = dot(u, sun) * 5.0 + 0.1;
            }
            t = mix(t, -1.1, smoothstep(-0.05 - px, -0.02, d) * smoothstep(5.0, 9.0, r));
        }
        default: { // sponge: 32
            let n = n21(u * 3.4 + s) * 0.5 + n21(u * 8.0 + s * 1.3) * 0.5;
            a = smoothstep(0.5, 0.5 + max(px * 2.5, 0.05), n + 0.24 * (1.0 - far * far)) * smoothstep(1.0, 0.82, far);
            t = i.e.x * 0.55 + (n21(u * 5.0 - s) - 0.5) * 0.5;
        }
    }
    if (a < 0.0) { a = clamp(0.5 - d / max(soft, px), 0.0, 1.0); }
    a = clamp(a * flow, 0.0, 1.0);
    return vec4f(a, t * a, 0.0, a);
}
