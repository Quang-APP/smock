// Lays tiles out on the wet sheet, premultiplied.
struct Op { size: vec2f, pad: vec2f }
@group(0) @binding(0) var<uniform> op: Op;
@group(0) @binding(1) var pool: texture_2d_array<f32>;
struct Out { @builtin(position) pos: vec4f, @location(0) l: vec2f, @location(1) @interpolate(flat) code: vec2u }
@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) cell: u32, @location(1) at: vec2u, @location(2) code: vec2u) -> Out {
    let q = vec2f(f32(i & 1u), f32(i >> 1u));
    let p = (vec2f(at) + q) * 128.0 / op.size;
    var o: Out; o.pos = vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0); o.l = q * 128.0; o.code = code; return o;
}
@fragment fn fs(i: Out) -> @location(0) vec4f { let c = tile_px(pool, i.code, min(vec2u(i.l), vec2u(127u))); return vec4f(c.rgb * c.a, c.a); }
