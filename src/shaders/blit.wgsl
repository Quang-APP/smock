@group(0) @binding(0) var t: texture_2d<f32>;
@group(0) @binding(1) var s: sampler;
struct Out { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    var o: Out; o.pos = vec4f(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, 0.0, 1.0); o.uv = q; return o;
}
@fragment fn fs(i: Out) -> @location(0) vec4f { return textureSampleLevel(t, s, i.uv, 0.0); }
