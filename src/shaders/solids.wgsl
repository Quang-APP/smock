struct Out { @builtin(position) pos: vec4f, @location(0) c: vec4f }
@vertex fn vs(@location(0) p: vec3f, @location(1) c: vec4f) -> Out { var o: Out; o.pos = vec4f(p, 1.0); o.c = c; return o; }
@fragment fn fs(i: Out) -> @location(0) vec4f { return i.c; }
