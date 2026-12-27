// Thin, smooth lines: the edges of the model, flat or in space.
struct U { m: mat4x4f, size: vec2f, width: f32, bias: f32, color: vec4f }
@group(0) @binding(0) var<uniform> u: U;
struct Out { @builtin(position) pos: vec4f, @location(0) @interpolate(linear) d: f32 }
@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) a: vec3f, @location(1) b: vec3f) -> Out {
    let p = u.m * vec4f(a, 1.0); let q = u.m * vec4f(b, 1.0);
    let s = p.xy / p.w * u.size * 0.5; let t = q.xy / q.w * u.size * 0.5;
    let dir = normalize(t - s + vec2f(0.0001, 0.0)); let n = vec2f(-dir.y, dir.x);
    let side = select(-1.0, 1.0, (i & 1u) == 1u); let e = i >> 1u;
    let c = select(p, q, e == 1u);
    let w = u.width * 0.5 + 0.75;
    var o: Out;
    o.pos = vec4f((c.xy / c.w + n * side * w / (u.size * 0.5)) * c.w, c.z - u.bias * c.w, c.w);
    if (p.w <= 0.0 || q.w <= 0.0) { o.pos = vec4f(2.0, 2.0, 2.0, 1.0); }
    o.d = side * w;
    return o;
}
@fragment fn fs(i: Out) -> @location(0) vec4f { let a = u.color.a * clamp(u.width * 0.5 + 0.5 - abs(i.d), 0.0, 1.0); return vec4f(u.color.rgb * a, a); }
