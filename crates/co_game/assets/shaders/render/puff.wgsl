// Gun smoke (wave 6, C2): one printed puff. Ink wears away, it never turns transparent: the edge is hard, and with age a noise
// threshold eats the shape into shrinking islands. Drawn from LIGHT's own 48 puffs (render/smoke.rs).
#import bevy_pbr::forward_io::VertexOutput

struct Puff {
    // rgb fill (page value), a = erosion 0 (whole) .. 1 (gone)
    fill: vec4<f32>,
    // rgb ink, a = seed
    ink: vec4<f32>,
    // x outline width (share of the radius), y alpha written (0.97 = lit, so no hatching; the grade knows it by this value in front of the night sky), zw reserved
    p: vec4<f32>,
}
@group(2) @binding(0) var<uniform> s: Puff;

fn h2(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}
fn vn(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(h2(i), h2(i + vec2<f32>(1.0, 0.0)), u.x), mix(h2(i + vec2<f32>(0.0, 1.0)), h2(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

// > 0 inside the smoke, in shares of the radius
fn body(q: vec2<f32>) -> f32 {
    let seed = s.ink.a;
    // a comic cloud: one core and seven round lobes, each with its own size, so the edge is scallops and never corners
    var round = 0.56 - length(q);
    for (var i = 0; i < 7; i++) {
        let h = h2(vec2<f32>(f32(i) * 1.7 + 0.3, seed));
        let a = (f32(i) + 0.55 * h) * 0.8975979 + seed;
        round = max(round, 0.24 + 0.14 * h - length(q - vec2<f32>(cos(a), sin(a)) * 0.54));
    }
    // wear: the threshold climbs through a coarse field, so the puff breaks into islands and does not just shrink
    let wear = vn(q * 2.6 + vec2<f32>(seed * 3.1, 7.0)) * 0.7 + vn(q * 6.1 + vec2<f32>(3.0, seed)) * 0.3;
    return min(round, (wear - s.fill.a * 1.05) * 0.8 + select(0.0, 1.0, s.fill.a <= 0.0));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let q = in.uv * 2.0 - vec2<f32>(1.0);
    let b = body(q);
    let aa = max(fwidth(b), 1e-4) * 0.75;
    let shape = smoothstep(-aa, aa, b);
    // printed: no see-through edge. The pixel is smoke or it is not (FXAA runs after the ink)
    if (shape < 0.5) { discard; }
    let line = 1.0 - smoothstep(s.p.x - aa, s.p.x + aa, b);
    // two flat tones: lit crown, shaded belly
    let belly = smoothstep(-aa, aa, q.y - 0.12 - 0.35 * (vn(q * 1.9 + vec2<f32>(s.ink.a, 1.0)) - 0.5));
    let c = mix(mix(s.fill.rgb, s.fill.rgb * 0.62, belly), s.ink.rgb, line);
    return vec4<f32>(c, s.p.y);
}
