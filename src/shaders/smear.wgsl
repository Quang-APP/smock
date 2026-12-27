// Drags paint along: a mark mixes in what lay behind it. `w` is a copy of the place from before the mark.
struct Op { rect: vec4f, size: vec2f, center: vec2f, delta: vec2f, r: f32, hard: f32, amount: f32, sel: u32, lock: u32, pad: u32 }
@group(0) @binding(0) var<uniform> op: Op;
@group(0) @binding(1) var w: texture_2d<f32>;
@group(0) @binding(2) var soft: sampler;
@group(0) @binding(3) var chosen: texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let q = vec2f(f32(i & 1u), f32(i >> 1u));
    let p = mix(op.rect.xy, op.rect.zw, q) / op.size;
    return vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let p = pos.xy; let l = p - op.rect.xy;
    let size = vec2f(textureDimensions(w));
    let old = textureLoad(w, vec2u(l), 0);
    let behind = textureSampleLevel(w, soft, (l - op.delta) / size, 0.0);
    let d = distance(p, op.center);
    var a = clamp((op.r - d) / max(op.r * (1.0 - op.hard), 1.0), 0.0, 1.0);
    a = a * a * (3.0 - 2.0 * a) * op.amount;
    if (op.sel != 0u) { a *= textureLoad(chosen, vec2u(p), 0).r; }
    var o = mix(old, behind, a);
    if (op.lock != 0u) { o = select(o / max(o.a, 0.0001) * old.a, old, o.a < 0.0001); }
    return o;
}
