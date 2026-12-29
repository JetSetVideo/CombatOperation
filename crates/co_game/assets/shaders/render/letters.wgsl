// Drawn sound (wave 6, lane FX): letters, stun stars, ink trails and snow prints as ONE draw between the ink pass and the
// flash overlay. Everything here is an inker's mark: opaque, worn away at the end of its life, never faded.
// Host: plugins/letter_pass.rs (`Mark`). Fields: 0.5 = outline of the shape, larger = inside.
#import bevy_render::view::View

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var depth_tex: texture_depth_2d;
@group(0) @binding(2) var atlas: texture_2d<f32>;
@group(0) @binding(3) var atlas_samp: sampler;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    // xy = place inside the mark, 0..1; z = height / width of the mark; w = which hand (0, 1, 2)
    @location(2) cell: vec4<f32>,
    @location(3) fill: vec4<f32>,
    @location(4) line: vec4<f32>,
    // x contour (share of the cap height), y worn 0..1, z jag 0..1, w kind: 0 letter 1 ribbon 2 star 3 boot print 4 balloon
    @location(5) a: vec4<f32>,
    // x seed, y depth slack in metres (negative = always on top), z hollow 0..1, w free (points of a star, light side of a print)
    @location(6) b: vec4<f32>,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) cell: vec4<f32>,
    @location(2) @interpolate(flat) fill: vec4<f32>,
    @location(3) @interpolate(flat) ink: vec4<f32>,
    @location(4) @interpolate(flat) a: vec4<f32>,
    @location(5) @interpolate(flat) b: vec4<f32>,
};

@vertex
fn vertex(v: VIn) -> VOut {
    var o: VOut;
    o.clip = view.clip_from_world * vec4(v.pos, 1.0);
    o.uv = v.uv;
    o.cell = v.cell;
    o.fill = v.fill;
    o.ink = v.line;
    o.a = v.a;
    o.b = v.b;
    return o;
}

fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x * 7.13);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2(1.0, 0.0)), u.x), mix(hash2(i + vec2(0.0, 1.0)), hash2(i + vec2(1.0, 1.0)), u.x), u.y);
}

// Signed distance to a star with n points, radius 1, inner / outer = 0.42.
fn star(p0: vec2<f32>, n: f32) -> f32 {
    let an = 3.14159265 / n;
    let r = length(p0);
    var t = atan2(p0.x, p0.y);
    t = abs(t - 2.0 * an * round(t / (2.0 * an)));
    let p = vec2(sin(t), cos(t)) * r;
    let a = vec2(0.0, 1.0);
    let b = vec2(sin(an), cos(an)) * 0.42;
    let e = b - a;
    let d = p - a;
    let h = clamp(dot(d, e) / dot(e, e), 0.0, 1.0);
    let s = sign(e.x * d.y - e.y * d.x);
    return length(d - e * h) * s;
}

@fragment
fn fragment(i: VOut) -> @location(0) vec4<f32> {
    let kind = i32(i.a.w + 0.5);
    let grain = noise(i.cell.xy * vec2(1.0, i.cell.z) * 9.0 + i.b.x * 17.0);
    let fine = noise(i.cell.xy * vec2(1.0, i.cell.z) * 31.0 + i.b.x * 5.0);
    // d = signed distance inside the shape, in cap heights (letters) or in shares of the mark (others)
    var d = 0.0;
    if (kind == 0) {
        let t = textureSample(atlas, atlas_samp, i.uv).rgb;
        let f = select(select(t.r, t.g, i.cell.w > 0.5), t.b, i.cell.w > 1.5);
        d = (f - 0.5) * 0.5;
        // hard sounds have pointed letters: the outline breaks into small teeth
        d += i.a.z * (fine - 0.5) * 0.05;
    } else if (kind == 1) {
        // ribbon: x along (0 = at the star), y across; tapers to nothing
        d = (0.5 - abs(i.cell.y - 0.5)) - 0.5 * i.cell.x;
        d -= 0.10 * (grain - 0.4) * i.cell.x;
    } else if (kind == 2) {
        d = -star((i.cell.xy - 0.5) * 2.6, i.b.w) * 0.5;
    } else if (kind == 3) {
        return print(i, fine);
    } else {
        d = balloon(i.cell.xy, i.cell.z, i.b.x, i.b.w);
    }
    let w = max(fwidth(d), 1e-4);
    // worn away from the thin parts inward
    let worn = i.a.y * (0.10 + 0.55 * grain) + step(0.001, i.a.y) * 0.02;
    let gone = select(0.0, 1.0, i.a.y > grain * 0.6 + 0.4 * fine + 0.02);
    let outer = clamp((d + i.a.x - worn) / w + 0.5, 0.0, 1.0) * (1.0 - gone);
    let inner = clamp((d - worn) / w + 0.5, 0.0, 1.0);
    if (outer <= 0.004) { discard; }
    // the world in front of the word covers it
    if (i.b.y >= 0.0) {
        let scene = textureLoad(depth_tex, vec2<i32>(i.clip.xy), 0);
        let near = view.clip_from_view[3][2];
        let z_scene = near / max(scene, 1e-7);
        let z_word = near / max(i.clip.z, 1e-7);
        if (z_word > z_scene + i.b.y) { discard; }
    }
    // hollow: only the contour, the page shows through
    let body = inner * (1.0 - i.b.z);
    let alpha = select(outer, outer - inner * i.b.z, i.b.z > 0.0);
    return vec4(mix(i.ink.rgb, i.fill.rgb, body / max(alpha, 1e-3)), alpha);
}

// A boot sole pressed into snow: crescent of ink on the wall away from the light, hatching in the hollow, pale rim on the lit side.
// cell.xy: x across, y along (0 heel, 1 toe); b.w = angle of the light in the print's own frame; b.x = seed; a.y = filled by snow.
fn sole(p: vec2<f32>) -> f32 {
    let heel = 0.13 - length((p - vec2(0.0, -0.32)) * vec2(1.0, 0.85));
    let ball = 0.165 - length((p - vec2(0.015, 0.17)) * vec2(1.0, 0.62));
    let waist = min(0.085 - abs(p.x + 0.005), 0.30 - abs(p.y + 0.05));
    return max(max(heel, ball), waist);
}

fn print(i: VOut, fine: f32) -> vec4<f32> {
    let p = vec2((i.cell.x - 0.5) / i.cell.z, i.cell.y - 0.5);
    let l = vec2(cos(i.b.w), sin(i.b.w));
    let wob = (noise(p * 14.0 + i.b.x * 9.0) - 0.5) * 0.03;
    let d = sole(p) + wob;
    let w = max(fwidth(d), 1e-4);
    let depth = i.a.x * (1.0 - i.a.y);
    let inside = clamp(d / w + 0.5, 0.0, 1.0);
    // the wall that faces away from the light lies in shadow
    let wall = clamp((sole(p) - sole(p + l * 0.055 * (0.4 + depth))) / 0.03, 0.0, 1.0) * inside;
    let shade = clamp((0.055 * (0.5 + depth) - sole(p - l * 0.03)) / 0.02, 0.0, 1.0) * wall;
    let line = clamp(1.0 - abs(d) / (0.011 + 0.010 * depth) , 0.0, 1.0) * step(0.18, fine);
    let bars = step(0.60, fract((p.y + p.x * 0.35) * 11.0 + i.b.x)) * inside * step(0.03, d) * step(0.25, fine);
    // b.z = night: the page is dark and full of dots, so the hollow is one black shape and the lit edge is bright
    let night = i.b.z;
    let ink = clamp(max(max(shade, line * 1.3), max(bars * depth, inside * night * (0.70 + 0.25 * depth) * (1.0 - i.a.y))), 0.0, 1.0);
    let rim = clamp(1.0 - abs(d + 0.022) / 0.018, 0.0, 1.0) * step(-0.35 * night, dot(normalize(p + vec2(1e-4)), l)) * (1.0 - i.a.y * night);
    let a = max(ink, max(rim, inside * 0.55)) * step(i.a.y, 0.15 + fine);
    if (a <= 0.01) { discard; }
    let scene = textureLoad(depth_tex, vec2<i32>(i.clip.xy), 0);
    let near = view.clip_from_view[3][2];
    if (near / max(i.clip.z, 1e-7) > near / max(scene, 1e-7) + i.b.y) { discard; }
    let col = mix(mix(i.fill.rgb * 0.80, i.fill.rgb * (1.12 + 1.1 * night), rim * (1.0 - inside)), i.ink.rgb, ink);
    return vec4(col, a);
}

// Jagged balloon of a shout. cell 0..1 over the box, r = height / width; b.w = angle of the tail from the centre.
fn balloon(c: vec2<f32>, r: f32, seed: f32, tail: f32) -> f32 {
    let p = (c - 0.5) * 2.0;
    let a = atan2(p.y, p.x);
    let n = 13.0;
    let k = a / 6.2831853 * n;
    let teeth = abs(fract(k + seed) - 0.5) * 2.0;
    let big = hash2(vec2(floor(k + seed), seed * 7.0));
    // a superellipse keeps the corners for the letters
    let e = pow(pow(abs(p.x), 3.0) + pow(abs(p.y), 3.0), 1.0 / 3.0);
    var reach = 0.72 + 0.12 * teeth * (0.6 + 0.8 * big);
    let off = abs(atan2(sin(a - tail), cos(a - tail)));
    reach = max(reach, 0.98 - off * 3.2);
    return (reach - e) * 0.5 * min(r, 1.0);
}
