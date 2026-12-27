// From the wet sheet back to tiles.
@group(0) @binding(0) var w: texture_2d<f32>;
struct Out { @builtin(position) pos: vec4f, @location(0) l: vec2f, @location(1) @interpolate(flat) at: vec2u }
@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) cell: u32, @location(1) at: vec2u, @location(2) code: vec2u) -> Out {
    let q = vec2f(f32(i & 1u), f32(i >> 1u));
    let c = (vec2f(f32(cell & 7u), f32(cell >> 3u)) + q) / 8.0;
    var o: Out; o.pos = vec4f(c.x * 2.0 - 1.0, 1.0 - c.y * 2.0, 0.0, 1.0); o.l = q * 128.0; o.at = at; return o;
}
@fragment fn fs(i: Out) -> @location(0) vec4f {
    let p = i.at * 128u + min(vec2u(i.l), vec2u(127u));
    if (any(p >= textureDimensions(w))) { return vec4f(0.0); }
    let c = textureLoad(w, p, 0);
    return vec4f(select(c.rgb / max(c.a, 0.0001), vec3f(0.0), c.a < 0.0005), c.a);
}
