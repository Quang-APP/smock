// Shared by all shaders that read tiles. A tile is known by two numbers:
// kind (0 empty, 1 one colour, 2 pixels) and value (the colour or its place in the pool).
const TILE = 128u;

fn tile_px(pool: texture_2d_array<f32>, code: vec2u, l: vec2u) -> vec4f {
    if (code.x == 0u) { return vec4f(0.0); }
    if (code.x == 1u) { return unpack4x8unorm(code.y); }
    let c = code.y & 255u;
    return textureLoad(pool, vec2u(c & 15u, c >> 4u) * TILE + l, code.y >> 8u, 0);
}
/// Straight colour `s` with coverage `a` over straight colour `b`.
fn over(b: vec4f, s: vec3f, a: f32) -> vec4f {
    let o = a + b.a * (1.0 - a);
    if (o <= 0.0) { return vec4f(b.rgb, 0.0); }
    return vec4f((s * a + b.rgb * b.a * (1.0 - a)) / o, o);
}
fn to_linear(c: vec3f) -> vec3f { return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045)); }
fn to_srgb(c: vec3f) -> vec3f { return select(1.055 * pow(max(c, vec3f(0.0)), vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308)); }

/// Where a pixel sits on the model: position in 0..1 of its size, and which way it mostly faces.
fn unpack_place(v: vec2u) -> vec4f {
    let m = 1048575u;
    return vec4f(f32(v.x & m), f32((v.x >> 20u) | ((v.y & 255u) << 12u)), f32((v.y >> 8u) & m), 0.0) / 1048575.0 + vec4f(0.0, 0.0, 0.0, f32(v.y >> 28u));
}
/// Flat coordinates for a pattern, in pixels of a 1024 picture: around the model if there is one.
fn pattern_at(place: texture_2d<u32>, q: vec2u, size: vec2f, wrap: bool) -> vec2f {
    if (wrap) {
        let p = unpack_place(textureLoad(place, q, 0).xy);
        let a = u32(p.w);
        var u = p.xy;
        if (a == 0u) { u = vec2f(p.z, p.y); } else if (a == 1u) { u = vec2f(p.x, p.z); }
        return vec2f(u.x, 1.0 - u.y) * 1024.0;
    }
    return vec2f(q) + 0.5;
}
