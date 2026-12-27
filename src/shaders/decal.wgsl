// A sticker on the model: every triangle near it is drawn at its place in the picture.
struct Op { size: vec2f, origin: vec2f, crisp: u32, lod: f32, pad: vec2f }
@group(0) @binding(0) var<uniform> op: Op;
@group(0) @binding(1) var pic: texture_2d<f32>;
@group(0) @binding(2) var soft: sampler;
struct Out { @builtin(position) pos: vec4f, @location(0) l: vec3f }
// l: place on the sticker 0..1, and distance from its plane (-1..1 is on it)
@vertex fn vs(@location(0) uv: vec2f, @location(1) l: vec3f) -> Out {
    var o: Out;
    let p = (uv - op.origin) / 128.0;
    o.pos = vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    o.l = l;
    return o;
}
// Where a sticker and its mirrored twin meet, the more solid one stays: the depth keeps score.
struct Px { @location(0) color: vec4f, @builtin(frag_depth) score: f32 }
@fragment fn fs(i: Out) -> Px {
    if (any(i.l.xy < vec2f(0.0)) || any(i.l.xy >= vec2f(1.0)) || abs(i.l.z) > 1.0) { discard; }
    var s: vec4f;
    if (op.crisp != 0u) { s = textureLoad(pic, vec2u(i.l.xy * vec2f(textureDimensions(pic))), 0); }
    else { s = textureSampleLevel(pic, soft, i.l.xy, op.lod); }
    if (s.a <= 0.002) { discard; }
    return Px(vec4f(s.rgb / s.a, s.a), 1.0 - s.a);
}
