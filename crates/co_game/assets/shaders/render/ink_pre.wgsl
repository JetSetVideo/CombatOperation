#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import bevy_render::view::View

@group(0) @binding(0) var screen_texture: texture_2d<f32>;
@group(0) @binding(1) var texture_sampler: sampler;
@group(0) @binding(2) var depth_texture: texture_depth_2d;
@group(0) @binding(3) var normal_texture: texture_2d<f32>;

// the same struct as in ink_post.wgsl (InkPostSettings in render.rs)
struct InkSettings {
    // x time, y near plane, z mode (0 full, 1 outline, 2 halftone, 3 hatching, 4 off), w outline px @1800 rows
    a: vec4<f32>,
    // x flash, y suppression, z eye_adaptation (0 day .. 1 night adapted), w night level (0/1)
    b: vec4<f32>,
    // x thermal, y night vision, z halftone cell px @1800 rows, w grain strength
    c: vec4<f32>,
    // xyz camera forward (world), w line boil fps
    d: vec4<f32>,
    paper: vec4<f32>,
    ink: vec4<f32>,
    // rgb accent used for the shadow tint, a = tint strength
    tint: vec4<f32>,
    // x night sky luminance, y exposure ratio vs base EV, z desaturation, w scotopic strength (RENDER2, per level)
    e: vec4<f32>,
    // xyz world direction TO the key light (sun/moon), w sun share of the key 0..1
    f: vec4<f32>,
    // x spotted blacks (0 off, 1 deep band, 2 deep + shadow), y tone strength, z line weight multiplier,
    // w retina contrast lift gate (RENDER2: 0 on scripted night levels, 1 elsewhere)
    g: vec4<f32>,
    // RENDER3 (G4): rgb enemy rim colour of the level (display linear), a = enemy silhouette alpha marker (0.17)
    h: vec4<f32>,
    // FX6 (E2/E3): x impact-frame ink inversion 0..1, y heat shimmer 0..1, zw impact point (uv)
    i: vec4<f32>,
    // wave 6 seat (LETTER-16): x hand-drawn accidents 0 clean, 1 hand, 1.4 lavish; yzw reserved; unread until lane FX draws them
    j: vec4<f32>,
    // wave 8 (P1): brush of the level: x half width of a shadow border px @1800 (0 = none), y taper, z dryness, w opacity
    k: vec4<f32>,
    // x wobble px, y half tone (0 dots, 1 hatch, 2 wash, 3 empty)
    l: vec4<f32>,
}
@group(0) @binding(4) var<uniform> s: InkSettings;
@group(0) @binding(5) var<uniform> view: View;

fn lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// value noise. INKPERF: the four corners share their per-axis hash terms (hash21 written out, half the work, same values)
fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let x = fract(vec2<f32>(i.x, i.x + 1.0) * 123.34);
    let y = fract(vec2<f32>(i.y, i.y + 1.0) * 456.21);
    let tx = x * (x + 45.32);
    let ty = y * (y + 45.32);
    let s0 = tx + ty.x;
    let s1 = tx + ty.y;
    let h0 = fract((x + s0) * (y.x + s0));
    let h1 = fract((x + s1) * (y.y + s1));
    let v = mix(h0, h1, u.y);
    return mix(v.x, v.y, u.x);
}

fn lin(d: f32) -> f32 {
    return s.a.y / max(d, s.a.y / 800.0);
}

// line radius factor by distance (INK3: stronger): 1.6 up close (3 m) .. 0.35 far (~40 m+)
fn taper(z: f32) -> f32 {
    return clamp(1.6 - 0.36 * log2(max(z, 0.5) / 3.0), 0.35, 1.6);
}

// INK4 (H5): sky page. View ray of a screen uv (world, unit); a cloud field on a virtual cloud plane overhead
// (p = ray.xz / ray.y: converges to the horizon like a real cloud deck, anchored to the world -> never slides on pans)
fn sky_dir(uv: vec2<f32>) -> vec3<f32> {
    let h = view.world_from_clip * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 1e-7, 1.0);
    return normalize(h.xyz / h.w - view.world_position);
}

// INKPERF (gate 6.0): quarter-resolution pre-pass of the ink pass. One texel = one 4x4 block of the page:
//   r  1 = an ink line can touch the block, 0.5 = no line but the colour varies (the ink wash bleeds), 0 = empty page
//   g  low-frequency paper fibre noise of the block centre (cells of 33 px and more: read back bilinearly)
//   b  sky only: low-frequency pigment wash (cells of 80 px and more)
// ~93 % of a frame carries no line, and finding that out costs 1/16 here. The test is conservative: it may say "line" too often
// (the main pass then draws nothing), never too seldom except for things thinner than its ring gaps.
// Raw reverse-Z depth is an affine function of the screen on any plane, so outlines, creases and raised letters all show up as
// a 2nd difference of depth; colour borders on one plane are caught by the colour taps.
fn dz(c: vec2<f32>, o: vec2<f32>) -> f32 {
    return textureSampleLevel(depth_texture, texture_sampler, c + o / vec2<f32>(textureDimensions(depth_texture)), 0);
}
// largest 2nd difference on the axes and the diagonals at radius r
fn bend(c: vec2<f32>, r: f32, d0: f32) -> f32 {
    let g = floor(r * 0.7071 + 0.5);
    let e = abs(vec4<f32>(
        dz(c, vec2<f32>(-r, 0.0)) + dz(c, vec2<f32>(r, 0.0)), dz(c, vec2<f32>(0.0, -r)) + dz(c, vec2<f32>(0.0, r)),
        dz(c, vec2<f32>(-g, -g)) + dz(c, vec2<f32>(g, g)), dz(c, vec2<f32>(g, -g)) + dz(c, vec2<f32>(-g, g))) - 2.0 * d0);
    return max(max(e.x, e.y), max(e.z, e.w));
}
// the same on the axes only
fn bend4(c: vec2<f32>, r: f32, d0: f32) -> f32 {
    let e = abs(vec2<f32>(dz(c, vec2<f32>(-r, 0.0)) + dz(c, vec2<f32>(r, 0.0)), dz(c, vec2<f32>(0.0, -r)) + dz(c, vec2<f32>(0.0, r))) - 2.0 * d0);
    return max(e.x, e.y);
}
fn cs(c: vec2<f32>, o: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(screen_texture, texture_sampler, c + o / vec2<f32>(textureDimensions(screen_texture)), 0.0);
}
// squared relative colour step between two taps (the measure of the main pass' mat_edge)
fn cstep(a: vec4<f32>, b: vec4<f32>) -> f32 {
    let e = a.rgb - b.rgb;
    let y = max(lum(a.rgb), lum(b.rgb)) + 0.06;
    return dot(e, e) / (y * y);
}

fn nr(p: vec2<f32>, fdims: vec2<f32>) -> vec3<f32> {
    return textureLoad(normal_texture, vec2<i32>(clamp(p, vec2<f32>(0.0), fdims - 1.0)), 0).xyz * 2.0;
}
// squared turn of the normal between opposite taps at radius r, on the axes and the diagonals
fn turn(p: vec2<f32>, r: f32, fdims: vec2<f32>) -> f32 {
    let g = floor(r * 0.7071 + 0.5);
    let a = nr(p + vec2<f32>(-r, 0.0), fdims) - nr(p + vec2<f32>(r, 0.0), fdims);
    let b = nr(p + vec2<f32>(0.0, -r), fdims) - nr(p + vec2<f32>(0.0, r), fdims);
    let d = nr(p + vec2<f32>(-g, -g), fdims) - nr(p + vec2<f32>(g, g), fdims);
    let e = nr(p + vec2<f32>(g, -g), fdims) - nr(p + vec2<f32>(-g, g), fdims);
    return max(max(dot(a, a), dot(b, b)), max(dot(d, d), dot(e, e)));
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let fdims = vec2<f32>(textureDimensions(screen_texture));
    // page pixel of the block centre
    let px = floor(in.position.xy) * 4.0 + 2.0;
    let scale = fdims.y / 1800.0;
    let c = (px + 0.5) / fdims;
    let lw = max(s.a.w * s.g.z, 0.25) * scale;
    let d0 = dz(c, vec2<f32>(0.0));
    // row I4: a line may wander 2.7 px from its edge
    let far = 2.7 * s.j.x * scale;

    // colour: 8 taps against the centre, out to the widest interior line radius + the block
    let q = 1.6 * lw + 2.5 + far;
    let h = floor(q * 0.5 + 0.5);
    let r = floor(q + 0.5);
    let c0 = cs(c, vec2<f32>(0.0));
    var st = max(max(cstep(c0, cs(c, vec2<f32>(-r, -r))), cstep(c0, cs(c, vec2<f32>(r, r)))), max(cstep(c0, cs(c, vec2<f32>(r, -r))), cstep(c0, cs(c, vec2<f32>(-r, r)))));
    let near = max(max(cstep(c0, cs(c, vec2<f32>(-h, 0.0))), cstep(c0, cs(c, vec2<f32>(h, 0.0)))), max(cstep(c0, cs(c, vec2<f32>(0.0, -h))), cstep(c0, cs(c, vec2<f32>(0.0, h)))));
    st = max(st, near);
    var line = st > 0.05;

    // depth: the nearest and the farthest surface on a wide ring
    let w = floor(6.0 * lw + 2.5 + far);
    let g = floor(w * 0.7071 + 0.5);
    var fo = vec2<f32>(0.0);
    var bo = vec2<f32>(0.0);
    var fd = d0;
    var bd = d0;
    let o = array<vec2<f32>, 4>(vec2<f32>(-g, -g), vec2<f32>(g, g), vec2<f32>(g, -g), vec2<f32>(-g, g));
    var wide = 0.0;
    var prev = 0.0;
    for (var i = 0; i < 4; i++) {
        let d = dz(c, o[i]);
        // the taps come in opposite pairs
        if ((i & 1) == 1) { wide = max(wide, abs(d + prev - 2.0 * d0)); }
        prev = d;
        if (d > fd) { fd = d; fo = o[i]; }
        if (d < bd) { bd = d; bo = o[i]; }
    }
    // a plane all around (no bend on the wide ring nor close by) carries neither outline nor crease: most of the page
    // every pixel out to 4: hairlines (panel seams, planks) must not slip between the taps
    let hair = max(max(bend4(c, 1.0, d0), bend4(c, 2.0, d0)), max(bend4(c, 3.0, d0), bend4(c, 4.0, d0)));
    if (max(wide, hair) > d0 * 2e-5) {
        // the widest line of the front surface at this place: the radius rule of the main pass (distance taper, thin on the lit side,
        // brush swell) + a margin; foliage contours swell up to 1.8 x
        let cam_r = view.world_from_view[0].xyz;
        let cam_u = view.world_from_view[1].xyz;
        let kl = normalize(s.f.xyz + vec3<f32>(0.0, 1e-4, 0.0));
        let l2 = vec2<f32>(dot(kl, cam_r), dot(kl, cam_u));
        let l2a = normalize(mix(vec2<f32>(-0.5, 0.866), l2 / max(length(l2), 1e-4), smoothstep(0.15, 0.45, length(l2))));
        // the inker always picks a SIDE: an overhead key (moon high) would light both flanks equally (= a halo), so the
        // screen light leans to its own horizontal side (left when centred)
        let l2n = normalize(vec2<f32>(l2a.x + select(-0.7, 0.7, l2a.x > 0.05), l2a.y * 0.4));
        // screen direction front -> back (y up); no clear direction = the widest side
        let eo = vec2<f32>(bo.x - fo.x, fo.y - bo.y);
        let nf = textureLoad(normal_texture, vec2<i32>(clamp(px + fo, vec2<f32>(0.0), fdims - 1.0)), 0).xyz * 2.0 - 1.0;
        let n2 = vec2<f32>(dot(nf, cam_r), dot(nf, cam_u));
        let ed = eo / max(length(eo), 1e-4) + n2 / max(length(n2), 1e-4) * smoothstep(0.3, 0.7, length(n2));
        let lit = select(0.0, smoothstep(-0.3, 0.45, dot(ed / max(length(ed), 1e-4), l2n) - 0.25), length(ed) > 0.2);
        let side = max(mix(1.6, 0.6, lit), 1.25 * clamp(s.g.x, 0.0, 1.0));
        let leaf = select(1.0, 1.8, textureLoad(screen_texture, vec2<i32>(clamp(px + fo, vec2<f32>(0.0), fdims - 1.0)), 0).a > 1.5);
        let h4 = view.world_from_clip * vec4<f32>((px.x + fo.x) / fdims.x * 2.0 - 1.0, 1.0 - (px.y + fo.y) / fdims.y * 2.0, max(fd, 1e-7), 1.0);
        let wpf = h4.xyz / h4.w;
        let swell = 0.75 + 0.5 * vnoise(vec2<f32>(dot(wpf, vec3<f32>(0.83, 0.31, 0.47)), dot(wpf, vec3<f32>(-0.41, 0.88, 0.23))) * 2.2);
        let rs = lw * 1.85 * taper(lin(fd)) * side * swell * leaf * 1.15;
        // outlines (threshold of the main pass 0.015): rings out to that radius; creases: much weaker bends, but a 0.4 x radius
        let rb = rs + 3.5 + far;
        let sil = max(max(bend(c, ceil(rb), d0), hair), bend4(c, floor(rb * 0.55 + 0.5), d0));
        let ri = max(rs * 0.4 + 0.5, 1.0) + 2.5 + far;
        // creases need a turn of the normal of 0.35 between two opposite taps
        let cr = max(turn(px, ceil(ri), fdims), turn(px, 2.0, fdims));
        line = line || sil > max(d0, fd * 0.02) * 0.008 || cr > 0.09 || hair > d0 * 1e-3;
    }

    let fib = vnoise(vec2<f32>(px.x * 0.008, px.y * 0.03) / scale) - 0.5;
    var wash = 0.0;
    if (lin(d0) > 700.0) {
        let sd = sky_dir(px / fdims);
        let cp = sd.xz / max(sd.y + 0.18, 0.08);
        wash = (vnoise(cp * 1.3 + 7.0) * 0.35 + vnoise(cp * 3.1 + 19.0) * 0.25 + vnoise(cp * 9.0 + 3.0) * 0.25
            + vnoise(cp * 22.0 + 5.0) * 0.15 - 0.5) * smoothstep(0.02, 0.14, sd.y);
    }
    return vec4<f32>(select(select(0.0, 0.5, near > 3e-3), 1.0, line), fib, wash, 1.0);
}
