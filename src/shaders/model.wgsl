// The painted model in space.
struct U { m: mat4x4f, eye: vec4f, light: vec4f, size: vec2f, look: u32, flags: u32, steep: f32, px: f32, outline: f32, mark: f32 }
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var color: texture_2d<f32>;
@group(0) @binding(2) var mat: texture_2d<f32>;
@group(0) @binding(3) var height: texture_2d<f32>;
@group(0) @binding(4) var soft: sampler;
@group(0) @binding(5) var hard: sampler;
struct In { @location(0) pos: vec3f, @location(1) normal: vec3f, @location(2) uv: vec2f, @location(3) hull: vec3f }
struct Out { @builtin(position) pos: vec4f, @location(0) w: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f }
@vertex fn vs(i: In) -> Out { var o: Out; o.pos = u.m * vec4f(i.pos, 1.0); o.w = i.pos; o.n = i.normal; o.uv = i.uv; return o; }
/// The dark line round a cartoon: the inside of a slightly larger copy.
@vertex fn vs_hull(i: In) -> Out {
    var o: Out;
    let c = u.m * vec4f(i.pos, 1.0); let d = u.m * vec4f(i.pos + i.hull * 0.001, 1.0);
    let n = normalize((d.xy / d.w - c.xy / c.w) * u.size + vec2f(0.00001, 0.0));
    o.pos = vec4f(c.xy + n / u.size * 2.0 * u.outline * c.w, c.z + 0.0002 * c.w, c.w);
    o.w = i.pos; o.n = i.normal; o.uv = i.uv;
    return o;
}
fn lin(c: vec3f) -> vec3f { return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045)); }
fn srgb(c: vec3f) -> vec3f { return select(1.055 * pow(max(c, vec3f(0.0)), vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308)); }
/// A plain studio: bright above, a wide lamp left and right, a warm floor.
fn room(d: vec3f, rough: f32) -> vec3f {
    let s = 0.06 + rough * 0.55;
    var c = mix(vec3f(0.20, 0.19, 0.185), vec3f(0.62, 0.64, 0.68), smoothstep(-s - 0.15, s + 0.45, d.y));
    let a = normalize(vec3f(0.55, 0.62, 0.56)); let b = normalize(vec3f(-0.85, 0.25, 0.35));
    c += vec3f(1.9, 1.8, 1.65) * smoothstep(0.86 - rough * 0.7, 0.97, dot(d, a)) * (1.0 - rough * 0.72);
    c += vec3f(0.75, 0.85, 1.0) * smoothstep(0.88 - rough * 0.7, 0.98, dot(d, b)) * (1.0 - rough * 0.72);
    return c;
}
@fragment fn fs(i: Out, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let dx = dpdx(i.w); let dy = dpdy(i.w); let ux = dpdx(i.uv); let uy = dpdy(i.uv);
    var c: vec4f;
    // Large pixels stay hard, as in the game with "Nearest" filtering.
    let texel = max(length(ux * u.px), length(uy * u.px));
    if ((u.flags & 1u) != 0u && texel < 1.0) {
        let p = i.uv * u.px; let f = max(vec2f(texel), vec2f(0.0001)); let b = floor(p - 0.5) + 0.5;
        c = textureSampleGrad(color, soft, (b + clamp((p - b - 0.5) / f + 0.5, vec2f(0.0), vec2f(1.0))) / u.px, ux * 0.01, uy * 0.01);
    } else { c = textureSample(color, soft, i.uv); }
    var n = normalize(i.n);
    if (!front) { n = -n; }
    // Unpainted: plain clay, so the shape is easy to see.
    let clay = vec3f(0.78, 0.76, 0.74);
    let s = c.rgb + clay * (1.0 - c.a);
    if (u.look == 2u) { return vec4f(s, 1.0); }
    let m = textureSample(mat, soft, i.uv);
    var rough = m.g; let metal = m.b; let glow = m.a;
    if (textureDimensions(height).x > 1u) {
        let e = 1.0 / vec2f(textureDimensions(height));
        let hx = (textureSample(height, soft, i.uv + vec2f(e.x, 0.0)).r - textureSample(height, soft, i.uv - vec2f(e.x, 0.0)).r) * 0.5 * u.steep;
        let hy = (textureSample(height, soft, i.uv + vec2f(0.0, e.y)).r - textureSample(height, soft, i.uv - vec2f(0.0, e.y)).r) * 0.5 * u.steep;
        let px = cross(dy, n); let py = cross(n, dx);
        let t = px * ux.x + py * uy.x; let b = px * ux.y + py * uy.y;
        let k = max(dot(t, t), dot(b, b));
        if (k > 0.0) { let q = inverseSqrt(k); n = normalize(n - (t * hx + b * hy) * q * sign(dot(cross(dx, dy), n))); }
    }
    let base = lin(s);
    let v = normalize(u.eye.xyz - i.w); let l = normalize(u.light.xyz);
    let nl = dot(n, l); let nv = max(dot(n, v), 0.02);
    let h = normalize(v + l); let nh = max(dot(n, h), 0.0);
    if (u.look == 1u) { // cartoon: two steps of light, a hard shine, a thin bright rim
        let w = fwidth(nl) + 0.012;
        let lit = smoothstep(-0.02 - w, -0.02 + w, nl) * 0.62 + smoothstep(0.55 - w, 0.55 + w, nl) * 0.16;
        let shade = mix(vec3f(0.42, 0.40, 0.52), vec3f(1.0), 0.16 + lit);
        let g = 1.0 - rough;
        let spot = smoothstep(0.0, 0.02, nh - (0.9995 - rough * rough * 0.16)) * smoothstep(0.3, 0.5, g);
        let edge = smoothstep(0.62, 0.66, 1.0 - nv) * step(0.0, nl) * 0.18;
        let refl = room(reflect(-v, n), 0.5) * 0.55;
        let body = mix(base * shade * 1.12, base * (shade * 0.55 + refl), metal);
        return vec4f(srgb(body + mix(vec3f(1.0), base * 2.2, metal) * spot * 0.65 + base * edge + base * glow * 1.4), 1.0);
    }
    rough = max(rough, 0.05);
    let f0 = mix(vec3f(0.04), base, metal);
    let a = rough * rough; let a2 = a * a;
    let dd = nh * nh * (a2 - 1.0) + 1.0; let D = a2 / (3.14159 * dd * dd);
    let k = (rough + 1.0) * (rough + 1.0) / 8.0; let nlp = max(nl, 0.0);
    let V = 0.25 / ((nlp * (1.0 - k) + k) * (nv * (1.0 - k) + k));
    let F = f0 + (1.0 - f0) * pow(1.0 - max(dot(v, h), 0.0), 5.0);
    let key = vec3f(1.0, 0.97, 0.92) * 3.3;
    var o = (base * (1.0 - metal) * (1.0 - F) / 3.14159 + F * D * V) * nlp * key;
    let sky = mix(vec3f(0.30, 0.285, 0.275), vec3f(0.60, 0.62, 0.66), n.y * 0.5 + 0.5);
    let Fe = f0 + (max(vec3f(1.0 - rough), f0) - f0) * pow(1.0 - nv, 5.0);
    o += base * (1.0 - metal) * sky * 0.72 + room(reflect(-v, n), rough) * Fe * mix(1.0, 0.55, rough);
    o += base * glow * 2.2;
    // Soft shoulder, so that shine does not clip to white at once.
    o = select(1.0 - exp(-(o - 0.7) / 0.3) * 0.3, o, o < vec3f(0.7));
    return vec4f(srgb(o), 1.0);
}
@fragment fn fs_hull(i: Out) -> @location(0) vec4f {
    let c = textureSample(color, soft, i.uv);
    return vec4f((c.rgb + vec3f(0.6) * (1.0 - c.a)) * 0.16, 1.0);
}
