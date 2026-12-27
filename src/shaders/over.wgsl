// What lies on top of everything: the brush's ring, and the window's rounded corners.
struct U { at: vec2f, size: vec2f, r: f32, scale: f32, kind: u32, pad: u32 }
@group(0) @binding(0) var<uniform> u: U;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let q = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    let p = u.at + q * (max(u.r, 9.0 * u.scale) + 3.0 * u.scale);
    return vec4f(p.x / u.size.x * 2.0 - 1.0, 1.0 - p.y / u.size.y * 2.0, 0.0, 1.0);
}
fn line(d: f32, w: f32) -> f32 { return clamp(w * 0.5 + 0.5 - abs(d), 0.0, 1.0); }
@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let p = pos.xy - u.at; let s = u.scale;
    var a = 0.0; var b = 0.0;
    if (u.kind == 1u) { // square, for hard pixels
        let d = max(abs(p.x), abs(p.y)) - u.r;
        a = line(d - 0.5 * s, s); b = line(d - 1.5 * s, s);
    } else if (u.kind == 2u || u.r < 2.5 * s) { // too small for a ring, or nothing to paint on: a cross
        let q = abs(p); let gap = 2.5 * s; let len = 8.0 * s;
        let d = max(min(q.x, q.y) - 0.5 * s, max(max(q.x, q.y) - len, gap - max(q.x, q.y)));
        a = clamp(0.5 - d, 0.0, 1.0); b = clamp(0.5 - (d - s), 0.0, 1.0) * (1.0 - a);
    } else {
        let d = length(p) - u.r;
        a = line(d + 0.0 * s, 1.1 * s); b = line(d - 1.1 * s, 1.1 * s);
    }
    let k = max(a, b * 0.55);
    return vec4f(vec3f(1.0) * a * 0.95, k);
}
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, 0.0, 1.0);
}
@fragment fn fs_corner(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let p = abs(pos.xy - u.size * 0.5) - u.size * 0.5 + u.r;
    let d = length(max(p, vec2f(0.0))) - u.r;
    return vec4f(clamp(0.5 - d, 0.0, 1.0));
}
