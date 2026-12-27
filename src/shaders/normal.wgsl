// Heights to the bump picture Godot and Blender expect (green points up).
struct Op { origin: vec2f, strength: f32, pad: f32 }
@group(0) @binding(0) var<uniform> op: Op;
@group(0) @binding(1) var h: texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, 0.0, 1.0);
}
fn at(p: vec2i) -> f32 { return textureLoad(h, clamp(p, vec2i(0), vec2i(textureDimensions(h)) - 1), 0).r; }
@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let p = vec2i(pos.xy + op.origin);
    let x = (at(p + vec2i(1, -1)) + 2.0 * at(p + vec2i(1, 0)) + at(p + vec2i(1, 1)) - at(p + vec2i(-1, -1)) - 2.0 * at(p + vec2i(-1, 0)) - at(p + vec2i(-1, 1))) / 8.0;
    let y = (at(p + vec2i(-1, 1)) + 2.0 * at(p + vec2i(0, 1)) + at(p + vec2i(1, 1)) - at(p + vec2i(-1, -1)) - 2.0 * at(p + vec2i(0, -1)) - at(p + vec2i(1, -1))) / 8.0;
    let n = normalize(vec3f(-x * op.strength, y * op.strength, 1.0));
    return vec4f(n * 0.5 + 0.5, 1.0);
}
