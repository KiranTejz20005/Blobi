struct In {
  @location(0) rect: vec4f,   // x y w h in pixels
  @location(1) color: vec4f,  // straight alpha
  @location(2) param: vec4f,  // kind, radius, thickness, fraction
}
struct V {
  @builtin(position) pos: vec4f,
  @location(0) p: vec2f,      // pixels from the centre
  @location(1) uv: vec2f,
  @location(2) @interpolate(flat) half: vec2f,
  @location(3) @interpolate(flat) color: vec4f,
  @location(4) @interpolate(flat) param: vec4f,
}
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
const WIN = vec2f(800.0, 450.0);

@vertex fn vs(@builtin(vertex_index) i: u32, in: In) -> V {
  let c = vec2f(f32(i & 1u), f32(i >> 1u));
  let grow = c * 2.0 - 1.0;                      // one pixel margin for AA
  let xy = in.rect.xy + c * in.rect.zw + grow;
  var o: V;
  o.pos = vec4f(xy / WIN * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
  o.half = in.rect.zw * 0.5;
  o.p = xy - in.rect.xy - o.half;
  o.uv = c;
  o.color = in.color;
  o.param = in.param;
  return o;
}

@fragment fn fs(v: V) -> @location(0) vec4f {
  let t = textureSampleLevel(tex, smp, v.uv, 0.0);
  var cov: f32;
  var c = v.color;
  if (v.param.x < 0.5) {                         // rounded rectangle
    let q = abs(v.p) - v.half + v.param.y;
    let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - v.param.y;
    cov = clamp(0.5 - d, 0.0, 1.0);
  } else if (v.param.x < 1.5) {                  // ring arc with round caps
    let r = v.param.y;
    let hw = v.param.z * 0.5;
    let sweep = v.param.w * 6.2831853;
    let ang = atan2(v.p.x, -v.p.y);
    let a = select(ang, ang + 6.2831853, ang < 0.0);
    var d = abs(length(v.p) - r) - hw;
    if (a > sweep) {
      let e = vec2f(sin(sweep), -cos(sweep)) * r;
      d = min(length(v.p - vec2f(0.0, -r)), length(v.p - e)) - hw;
    }
    cov = clamp(0.5 - d, 0.0, 1.0);
  } else {                                       // image
    cov = 1.0;
    c = vec4f(t.rgb, t.a * v.color.a);
  }
  let al = c.a * cov;
  return vec4f(c.rgb * al, al);
}
