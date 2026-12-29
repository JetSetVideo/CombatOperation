// INK2 (wave 2) / INK3 (wave 3, G5) — full-screen "ink & tones" pass. Runs after RENDER2's RenderGrade (sky, fog, halos) and before
// RenderFlash / FXAA. Reads the depth + normal prepass, the cel band carried in alpha (cel.wgsl: 1 lit, 0.55 mid,
// 0.30 shadow, 0.08 deep -> a = 0.25 + 0.75 tone) and Bevy's View uniform (binding 5) for world positions.
//
// Lines (F4): silhouettes from the 2nd difference of RAW reverse-Z depth (exactly 0 on any plane, so grazing floors
//   and walls never self-ink), creases from normals, material edges from colour steps inside one cel band.
//   Weight hierarchy: silhouette radius = 2x interior radius; x(1 .. 1.6) on the shadow side of the FRONT surface;
//   tapered with distance (1.3 near .. 0.5 far). Night: silhouettes of dark figures on dark ground flip to a light rim.
// Tones (F4): world-anchored (plane-projected world position, octave LOD by distance) so nothing slides on pans.
//   Halftone dots in the MID band, dot size from N.L toward the terminator (vanish in light); directional hatching in
//   the SHADOW band (ground: along the light, walls: 60 deg), tapered broken strokes; cross-hatch in the DEEP band;
//   spotted blacks (g.x) fill deep (and with g.x > 1 shadow) bands with solid ink for the night pages.
// INK3 (G5): fractional (anti-aliased) silhouette radius, stronger distance taper + a world-anchored brush swell
//   (silhouette heavy, creases ~0.4x), tone periods ~13 px @1800 rows (~8 px @1080p), dark ground planes lifted to a
//   dark grey with a 2.2x coarser hatch, foliage (cel alpha + 2 flag from RENDER3, R1) gets scalloped contours, leaf
//   cup strokes and solid blacks in its deep band, thermal keeps the ink (white lines on cold, black around hot).
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import bevy_render::view::View

@group(0) @binding(0) var screen_texture: texture_2d<f32>;
@group(0) @binding(1) var texture_sampler: sampler;
@group(0) @binding(2) var depth_texture: texture_depth_2d;
@group(0) @binding(3) var normal_texture: texture_2d<f32>;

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
    // wave 6 seat (LETTER-16): x hand-drawn accidents (row I4, lane FX) 0 clean, 1 hand, 1.4 lavish; yzw reserved
    j: vec4<f32>,
    // wave 8 (P1): brush of the level: x half width of a shadow border px @1800 (0 = none), y taper, z dryness, w opacity
    k: vec4<f32>,
    // x wobble px, y half tone (0 dots, 1 hatch, 2 wash, 3 empty), z 1 = sky without a sun, w 1 = the negative is a blow
    l: vec4<f32>,
}
@group(0) @binding(4) var<uniform> s: InkSettings;
@group(0) @binding(5) var<uniform> view: View;
// quarter-resolution pre-pass (ink_pre.wgsl): r line possible / colour varies, g paper fibre, b sky wash
@group(0) @binding(6) var pre_texture: texture_2d<f32>;

// night page 1 / day page 0 (InkSettings.b.w), known when the pipeline is built
#ifdef NIGHT
const NIGHT_K = 1.0;
#else
const NIGHT_K = 0.0;
#endif

fn lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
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

fn cl(ip: vec2<i32>, dims: vec2<i32>) -> vec2<i32> {
    return clamp(ip, vec2<i32>(0), dims - vec2<i32>(1));
}
// raw reverse-Z depth (1/z-like: larger = nearer, 0 = sky)
fn rd(ip: vec2<i32>, dims: vec2<i32>) -> f32 {
    return textureLoad(depth_texture, cl(ip, dims), 0);
}
fn lin(d: f32) -> f32 {
    return s.a.y / max(d, s.a.y / 800.0);
}
fn nrm(ip: vec2<i32>, dims: vec2<i32>) -> vec3<f32> {
    return textureLoad(normal_texture, cl(ip, dims), 0).xyz * 2.0 - 1.0;
}
fn colr(ip: vec2<i32>, dims: vec2<i32>) -> vec4<f32> {
    return textureLoad(screen_texture, cl(ip, dims), 0);
}
// perceptual value (sqrt of the brightest channel) of one ring tap
fn rv(uv: vec2<f32>) -> f32 {
    let q = textureSampleLevel(screen_texture, texture_sampler, uv, 0.0).rgb;
    return sqrt(clamp(max(q.r, max(q.g, q.b)), 0.0, 1.0));
}
// INK3 R1: foliage pixels carry cel band alpha + 2 (RENDER3 cel.wgsl); decode the band alpha / the flag
fn ba(a: f32) -> f32 {
    return select(a, a - 2.0, a > 1.5);
}
fn fol(a: f32) -> f32 {
    return select(0.0, 1.0, a > 1.5);
}
fn band(a: f32) -> f32 {
    return clamp((ba(a) - 0.25) / 0.75, 0.0, 1.0);
}
// line radius factor by distance (INK3: stronger): 1.6 up close (3 m) .. 0.35 far (~40 m+)
fn taper(z: f32) -> f32 {
    return clamp(1.6 - 0.36 * log2(max(z, 0.5) / 3.0), 0.35, 1.6);
}
// world position of a pixel from its raw depth
fn wpos(ip: vec2<i32>, d: f32, fdims: vec2<f32>) -> vec3<f32> {
    let uv = (vec2<f32>(ip) + 0.5) / fdims;
    let h = view.world_from_clip * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(d, 1e-7), 1.0);
    return h.xyz / h.w;
}
// approximate 3D Worley F1 (2x2x2 nearest cells, jitter 0.25..0.75): leaf-cluster lumps for foliage contours
fn worley3(p: vec3<f32>) -> f32 {
    let b = floor(p - 0.5);
    var dm = 9.0;
    for (var i = 0; i < 8; i++) {
        let c = b + vec3<f32>(f32(i & 1), f32((i >> 1u) & 1), f32((i >> 2u) & 1));
        let j = vec3<f32>(hash21(c.xy + c.z * 17.13), hash21(c.yz + c.x * 31.71), hash21(c.zx + c.y * 7.37));
        dm = min(dm, length(p - (c + 0.25 + 0.5 * j)));
    }
    return dm;
}
// line silhouette test: 2nd difference of raw reverse-Z depth (0 on any plane) at the integer radii r and r + 1.
// INKPERF: the two radii are neighbour texels, so one gather per direction returns both.
fn sil2(oi: vec2<i32>, r: i32, d0: f32, fd: f32, fdims: vec2<f32>) -> vec2<f32> {
    let c = vec2<f32>(oi) + 0.5;
    let q = f32(r) + 0.5;
    // gather order: w = (x0,y0) z = (x1,y0) x = (x0,y1) y = (x1,y1) of the 2x2 block around the sample point
    let gl = textureGather(depth_texture, texture_sampler, (c + vec2<f32>(-q, 0.5)) / fdims);
    let gr = textureGather(depth_texture, texture_sampler, (c + vec2<f32>(q, 0.5)) / fdims);
    let gu = textureGather(depth_texture, texture_sampler, (c + vec2<f32>(0.5, -q)) / fdims);
    let gd = textureGather(depth_texture, texture_sampler, (c + vec2<f32>(0.5, q)) / fdims);
    let near = abs(vec2<f32>(gl.z + gr.w, gu.x + gd.w) - 2.0 * d0);
    let far = abs(vec2<f32>(gl.w + gr.z, gu.w + gd.x) - 2.0 * d0);
    let d2 = vec2<f32>(max(near.x, near.y), max(far.x, far.y)) / max(max(d0, fd * 0.02), 1e-7);
    return smoothstep(vec2<f32>(0.015), vec2<f32>(0.05), d2);
}
// a colour step inside ONE cel band = a material / object edge (a band step is light, not form)
fn mat_edge(a: vec4<f32>, b: vec4<f32>) -> f32 {
    let same = 1.0 - smoothstep(0.03, 0.08, abs(ba(a.a) - ba(b.a)));
    let diff = length(a.rgb - b.rgb) / (max(lum(a.rgb), lum(b.rgb)) + 0.06);
    return smoothstep(0.5, 0.95, diff) * same;
}

// Heat ramp: cold black-violet -> red -> orange -> yellow -> white (iron-bow like).
fn heat_ramp(h: f32) -> vec3<f32> {
    let x = clamp(h, 0.0, 1.0);
    let c0 = vec3<f32>(0.02, 0.01, 0.08);
    let c1 = vec3<f32>(0.30, 0.02, 0.45);
    let c2 = vec3<f32>(0.85, 0.10, 0.12);
    let c3 = vec3<f32>(1.00, 0.55, 0.05);
    let c4 = vec3<f32>(1.00, 0.95, 0.55);
    let c5 = vec3<f32>(1.00, 1.00, 1.00);
    if (x < 0.2) { return mix(c0, c1, x / 0.2); }
    if (x < 0.45) { return mix(c1, c2, (x - 0.2) / 0.25); }
    if (x < 0.65) { return mix(c2, c3, (x - 0.45) / 0.2); }
    if (x < 0.85) { return mix(c3, c4, (x - 0.65) / 0.2); }
    return mix(c4, c5, (x - 0.85) / 0.15);
}

// Dot screen in world-plane coordinates (metres). cov = ink coverage 0..0.75, aa = pixel footprint in cell units.
fn dots(uv: vec2<f32>, cell: f32, cov: f32, aa: f32) -> f32 {
    let q = mat2x2<f32>(0.7071, -0.7071, 0.7071, 0.7071) * (uv / cell);
    let f = fract(q) - 0.5;
    let c = clamp(cov, 0.0, 0.75);
    let rad = sqrt(c / 3.14159);
    let m = (1.0 - smoothstep(rad - aa, rad + aa, length(f))) * smoothstep(0.0, 0.02, c);
    // cells under ~3 px: print the mean tone instead of a moire
    return mix(m, c, smoothstep(0.12, 0.3, aa));
}

// Row I4 (LETTER-16): how far the hand may err on this surface: s.j.x on flat walls and floors, 0 on anything curved (people).
var<private> hand: f32 = 0.0;

// Broken, tapered hatch strokes along `dir` (plane coordinates, metres). width = ink fraction of the spacing.
fn hatch(uv: vec2<f32>, dir_in: vec2<f32>, cell_in: f32, width: f32, aa: f32, seed: f32) -> f32 {
    var dir = dir_in;
    var cell = cell_in;
    var miss = 1.0;
    if (hand > 0.0) {
        // the hand moves on every 2.5 m: another angle (+-5 degrees) and another spacing (+-18 %), the same tomorrow
        let patch_id = floor(uv / 2.5);
        let a = (hash21(patch_id + 3.7) - 0.5) * 0.1745 * hand;
        dir = vec2<f32>(dir_in.x - dir_in.y * a, dir_in.y + dir_in.x * a);
        cell = cell_in * (1.0 + (hash21(patch_id + 11.3) - 0.5) * 0.36 * hand);
        // 7 strokes in 100 were forgotten
        miss = step(0.07 * hand, hash21(vec2<f32>(floor(dot(uv, vec2<f32>(-dir.y, dir.x)) / cell), seed + 29.0)));
    }
    let h = dot(uv, vec2<f32>(-dir.y, dir.x)) / cell;
    let li = floor(h);
    let r1 = hash21(vec2<f32>(li, seed));
    let r2 = hash21(vec2<f32>(li + 17.0, seed + 3.1));
    // strokes 5..11 spacings long, short gaps, each one thinner at both ends
    let sp = fract(dot(uv, dir) / (cell * (5.0 + 6.0 * r1)) + r2 * 7.31);
    let tp = smoothstep(0.0, 0.18, sp) * (1.0 - smoothstep(0.80, 0.96, sp));
    let wd = min(width, 0.9) * tp * (0.375 + 0.25 * r2);
    return (1.0 - smoothstep(wd - aa, wd + aa, abs(h - li - 0.5))) * miss;
}
// the parts of a hatch that do not vary along it: cells under ~3 px print the mean tone, faint hatches fade in
fn hatch_tone(m: f32, width: f32, aa: f32) -> f32 {
    return mix(m, width * 0.7, smoothstep(0.15, 0.35, aa)) * smoothstep(0.0, 0.03, width);
}

// two dot-screen octaves (cell ca and 2 ca) blended by fr; aa in units of ca
fn dots2(uv: vec2<f32>, ca: f32, cov: f32, aa: f32, fr: f32) -> f32 {
    return mix(dots(uv, ca, cov, aa), dots(uv, ca * 2.0, cov, aa * 0.5), fr);
}

// leaf shorthand: one "cup" stroke (lower half of a small circle) in a share `dens` of the cells (plane coords, cell ca)
fn cups(uv: vec2<f32>, ca: f32, dens: f32, aa: f32) -> f32 {
    let q = uv / ca;
    let c = floor(q);
    let h = hash21(c + 3.7);
    let ctr = c + 0.3 + 0.4 * vec2<f32>(hash21(c + 11.1), hash21(c + 23.9));
    let l = q - ctr;
    let wd = 0.075 + 0.05 * h;
    let ring = 1.0 - smoothstep(wd - aa, wd + aa, abs(length(l) - 0.3));
    let lower = smoothstep(0.08, -0.12, l.y);
    let on = step(h, dens);
    return mix(ring * lower * on, dens * 0.12, smoothstep(0.15, 0.35, aa));
}
fn cups2(uv: vec2<f32>, ca: f32, dens: f32, aa: f32, fr: f32) -> f32 {
    return mix(cups(uv, ca, dens, aa), cups(uv, ca * 2.0, dens, aa * 0.5), fr);
}

// hatch (w1) + crossing hatch at 70 degrees (w2), two octaves blended by fr
fn hatch_pair(uv: vec2<f32>, dir: vec2<f32>, ca: f32, w1: f32, w2: f32, aa: f32, fr: f32) -> f32 {
    let h1 = hatch_oct(uv, dir, ca, w1, aa, fr, 1.0);
    if (w2 <= 0.0) { return h1; }
    return max(h1, hatch_oct(uv, vec2<f32>(dir.x * 0.342 - dir.y * 0.940, dir.x * 0.940 + dir.y * 0.342), ca, w2, aa, fr, 5.0));
}

// INK4 (H5): sky page. View ray of a screen uv (world, unit); a cloud field on a virtual cloud plane overhead
// (p = ray.xz / ray.y: converges to the horizon like a real cloud deck, anchored to the world -> never slides on pans)
fn sky_dir(uv: vec2<f32>) -> vec3<f32> {
    let h = view.world_from_clip * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 1e-7, 1.0);
    return normalize(h.xyz / h.w - view.world_position);
}
// value noise with its analytic gradient (yz)
fn vnoise_g(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    let k = a - b - c + d;
    return vec3<f32>(a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y, du * (vec2<f32>(b - a, c - a) + k * u.yx));
}
fn cloud_p(d: vec3<f32>) -> vec2<f32> {
    return d.xz / max(d.y + 0.18, 0.08);
}

// ---------------------------------------------------------------------------------------------------------------------
// INKPERF (gate 6.0): the pass is written as short PHASES that each hand over a few scalars. On the M1 family a shader's
// register count is set by its worst point and decides how many pixels run at once: one long function with everything
// alive cost 5.5 ms at 3200x1800, the same maths in phases far less. Keep it so: compute, reduce to scalars, move on.
// ---------------------------------------------------------------------------------------------------------------------

// Phase 1 — mean perceptual value of an 8-tap ring (~4 % of the frame height) around the pixel (INK4: tone follows light).
// Written out: as a loop with cos/sin it cost 0.9 ms more. Texel centres: the sampler clamps at the frame edge.
fn ring_mean(ip: vec2<i32>, fdims: vec2<f32>) -> f32 {
    let rr = 0.04 * fdims.y;
    let tc = (vec2<f32>(ip) + 0.5) / fdims;
    return (rv(tc + trunc(vec2<f32>(0.9249091, 0.3801884) * rr) / fdims)
        + rv(tc + trunc(vec2<f32>(0.3851740, 0.9228440) * rr) / fdims)
        + rv(tc + trunc(vec2<f32>(-0.3801918, 0.9249077) * rr) / fdims)
        + rv(tc + trunc(vec2<f32>(-0.9228454, 0.3851706) * rr) / fdims)
        + rv(tc + trunc(vec2<f32>(-0.9249063, -0.3801952) * rr) / fdims)
        + rv(tc + trunc(vec2<f32>(-0.3851672, -0.9228468) * rr) / fdims)
        + rv(tc + trunc(vec2<f32>(0.3801986, -0.9249049) * rr) / fdims)
        + rv(tc + trunc(vec2<f32>(0.9228482, -0.3851638) * rr) / fdims)) / 8.0;
}

struct Lines {
    ink_a: f32,    // ink line opacity
    rim: f32,      // night light-rim share of the line
    enemy: f32,    // the front surface is a night enemy silhouette
    sil: f32, crease: f32, mat: f32, fade: f32,
    lit_side: f32, // 1 = this edge faces the key light
    rs_f: f32,     // silhouette radius, px
    zf: f32,       // linear depth of the front surface
    ffol: f32,     // front surface is foliage
    hf: f32, hb: f32, // luminance of the front / back surface
}

// Phase 2 — the ink lines
fn lines(px: vec2<f32>, wob: vec2<f32>, sky: bool, scale: f32, dims: vec2<i32>, fdims: vec2<f32>) -> Lines {
    var o: Lines;
    let oi = vec2<i32>(px + wob * 2.2 * scale);
    let lw = max(s.a.w * s.g.z, 0.25) * scale;
    let d0 = rd(oi, dims);
    // 1. probe wide: which surface is in FRONT here (largest raw depth), which is behind
    let rp = max(i32(round(lw * 4.0)), 2);
    let pl = oi - vec2<i32>(rp, 0);
    let pr = oi + vec2<i32>(rp, 0);
    let pu = oi - vec2<i32>(0, rp);
    let pd = oi + vec2<i32>(0, rp);
    let dl = rd(pl, dims);
    let dr = rd(pr, dims);
    let du = rd(pu, dims);
    let dd = rd(pd, dims);
    var fq = oi;
    var fd = d0;
    var bq = oi;
    var bd = d0;
    if (dl > fd) { fd = dl; fq = pl; }
    if (dr > fd) { fd = dr; fq = pr; }
    if (du > fd) { fd = du; fq = pu; }
    if (dd > fd) { fd = dd; fq = pd; }
    if (dl < bd) { bd = dl; bq = pl; }
    if (dr < bd) { bd = dr; bq = pr; }
    if (du < bd) { bd = du; bq = pu; }
    if (dd < bd) { bd = dd; bq = pd; }
    let zf = lin(fd);
    let cfa = colr(fq, dims);
    o.hf = lum(cfa.rgb);
    o.ffol = fol(cfa.a);
    o.enemy = step(0.15, cfa.a) * (1.0 - step(0.185, cfa.a)) * step(0.01, s.h.a);
    o.hb = lum(colr(bq, dims).rgb);
    o.zf = zf;

    // 2. silhouette (INK3): radius = 1.6 x base x taper(front distance) x (1 .. 1.5 on the front's shadow side)
    //    x a world-anchored brush swell (0.7 .. 1.3, ~1 m period: thick/thin along a stroke, fixed on pans)
    //    x foliage scallops (leaf-cluster lumps from a 3D Worley field on the front surface: the outer edge of the
    //    line traces arcs). The radius is FRACTIONAL: two integer radii blended -> sub-pixel width steps + soft ends.
    let wpf = wpos(fq, fd, fdims);
    let swell = 0.75 + 0.5 * vnoise(vec2<f32>(dot(wpf, vec3<f32>(0.83, 0.31, 0.47)), dot(wpf, vec3<f32>(-0.41, 0.88, 0.23))) * 2.2);
    var scal = 1.0;
    if (o.ffol > 0.5) {
        let wl = worley3(wpf / 0.42);
        let arc = sqrt(clamp(1.0 - (wl / 0.62) * (wl / 0.62), 0.0, 1.0));
        scal = 0.35 + 1.45 * arc;
    }
    // row I4, flat surfaces only (boxes: walls, crates, vehicles; a round body never qualifies): the line wanders 1.35 px rms over
    // 110 to 160 px, fixed to the world, and 12 % of its length has a thin second line beside it.
    let nf = nrm(fq, dims);
    var op = oi;
    var dp = d0;
    var twice = 0.0;
    if (s.j.x > 0.0 && max(abs(nf.x), max(abs(nf.y), abs(nf.z))) > 0.9992) {
        let q = vec2<f32>(dot(wpf, vec3<f32>(0.71, 0.53, 0.64)), dot(wpf, vec3<f32>(-0.62, 0.77, 0.41)));
        let lv = log2(26.0 / max(zf, 0.5));
        let f0 = exp2(floor(lv));
        let fr = smoothstep(0.2, 0.8, fract(lv));
        // two crossed waves per axis: never more than 2.7 px, 1.35 px rms
        let w0 = sin(vec4<f32>(q, q.yx) * f0 * vec4<f32>(2.9, 2.3, 3.7, 1.9) + vec4<f32>(0.0, 1.3, 4.1, 2.6));
        let w1 = sin(vec4<f32>(q, q.yx) * f0 * vec4<f32>(5.8, 4.6, 7.4, 3.8) + vec4<f32>(0.0, 1.3, 4.1, 2.6));
        let n = mix(w0, w1, fr);
        op = oi + vec2<i32>(round((n.xy + n.zw) * 1.35 * s.j.x * scale));
        dp = rd(op, dims);
        // only inside the front surface, 3 to 40 m away
        if (dp > mix(bd, fd, 0.8)) {
            twice = smoothstep(0.58, 0.66, w0.x * w0.w) * step(3.0, zf) * (1.0 - smoothstep(30.0, 40.0, zf));
        }
    }
    // INK4 (H5): LIT-SIDE taper. The key light projected on the screen (fallback: the inker's top-left light when the
    // key is along the view axis) vs the FRONT surface normal projected on the screen: 1 = this edge faces the light.
    // Black contours thin toward the light (0.6x) and swell on the shadow side (1.6x); the night rim does the
    // opposite (a light-catching edge, J21 #3: M1-style lit-side rim instead of a constant-width halo).
    let cam_r = view.world_from_view[0].xyz;
    let cam_u = view.world_from_view[1].xyz;
    let kl = normalize(s.f.xyz + vec3<f32>(0.0, 1e-4, 0.0));
    let l2 = vec2<f32>(dot(kl, cam_r), dot(kl, cam_u));
    let l2a = normalize(mix(vec2<f32>(-0.5, 0.866), l2 / max(length(l2), 1e-4), smoothstep(0.15, 0.45, length(l2))));
    // the inker always picks a SIDE: an overhead key (moon high) would light both flanks equally (= a halo), so the
    // screen light leans to its own horizontal side (left when centred)
    let l2n = normalize(vec2<f32>(l2a.x + select(-0.7, 0.7, l2a.x > 0.05), l2a.y * 0.4));
    let n2 = vec2<f32>(dot(nf, cam_r), dot(nf, cam_u));
    // outward direction of the edge on the screen: from the FRONT sample to the BACK sample (y up), always defined on a
    // silhouette (the front normal sampled a few px inside can face the camera -> n2 ~ 0 -> both sides read 0.5 = a halo)
    let eo = vec2<f32>(f32(bq.x - fq.x), f32(fq.y - bq.y));
    let ed = eo / max(length(eo), 1e-4) + n2 / max(length(n2), 1e-4) * smoothstep(0.3, 0.7, length(n2));
    let lit_dot = select(0.0, dot(ed / max(length(ed), 1e-4), l2n), length(ed) > 0.2);
    let lit_side = select(0.5, smoothstep(-0.3, 0.45, lit_dot), length(ed) > 0.2);
    // night rim gate (dark figure on dark ground), decided before the line width
    let rimc = (1.0 - smoothstep(0.025, 0.08, o.hb)) * (1.0 - smoothstep(0.06, 0.2, o.hf)) * clamp(s.g.x, 0.0, 1.0);
    // thermal has no key light: the wave-3 average weight all round (keeps the black ring around hot bodies)
    let side_k = select(mix(mix(1.6, 0.6, lit_side), mix(0.7, 1.25, lit_side), rimc), 1.25, s.c.x > 0.5);
    let rs_f = max(lw * 1.85 * taper(o.zf) * side_k * swell * scal, 0.6);
    let r0 = i32(floor(rs_f));
    let e = sil2(op, r0, dp, fd, fdims);
    let sil = mix(select(e.x, 0.0, r0 < 1), e.y, rs_f - f32(r0));
    var second = 0.0;
    if (twice > 0.0) {
        let e2 = sil2(op, i32(rs_f + 3.0 * scale + 0.5), dp, fd, fdims);
        second = max(e2.y - e2.x, 0.0) * twice * 0.8;
    }

    // 3. interior lines at ~0.4 x the silhouette radius: creases (normals) + material edges (colour in one band)
    let ri = max(i32(round(rs_f * 0.4)), 1);
    let nl = nrm(op - vec2<i32>(ri, 0), dims);
    let nr = nrm(op + vec2<i32>(ri, 0), dims);
    let nu = nrm(op - vec2<i32>(0, ri), dims);
    let nd = nrm(op + vec2<i32>(0, ri), dims);
    let gn = max(length(nr - nl), length(nd - nu));
    // row I4: 6 % of the INTERIOR line is not there (gaps of 5 to 16 px), on flat surfaces beyond arm's length only. A silhouette
    // is never broken, and a round body (a guard) never qualifies.
    var kept = 1.0;
    if (s.j.x > 0.0) {
        let flat_k = step(0.99, max(abs(nf.x), max(abs(nf.y), abs(nf.z)))) * smoothstep(3.0, 5.0, o.zf);
        let per_m = 1.0 / max(o.zf * 0.012, 0.03);
        let oct = exp2(floor(log2(per_m)));
        let v = vnoise(vec2<f32>(dot(wpf, vec3<f32>(1.0, 0.37, 0.61)), dot(wpf, vec3<f32>(-0.53, 1.0, 0.29))) * oct);
        kept = 1.0 - flat_k * min(s.j.x, 1.0) * (1.0 - smoothstep(0.13, 0.17, v));
    }
    let crease = smoothstep(0.35, 0.6, gn) * kept;
    let ml = colr(op - vec2<i32>(ri, 0), dims);
    let mr = colr(op + vec2<i32>(ri, 0), dims);
    let mu = colr(op - vec2<i32>(0, ri), dims);
    let md = colr(op + vec2<i32>(0, ri), dims);
    let mat = max(mat_edge(ml, mr), mat_edge(mu, md)) * select(1.0, 0.0, sky) * kept;

    // brush pressure varies along the stroke; far lines lighten a little
    let pressure = mix(0.8, 1.0, wob.x + 0.5);
    let fade = mix(1.0, 0.55, smoothstep(60.0, 250.0, zf));
    // x1.5 then clamp: line cores reach FULL ink; interior lines a step lighter than the silhouette
    let ink_a = clamp(max(max(sil, second), max(crease * 0.85, mat * 0.6)) * pressure * fade * 1.5, 0.0, 1.0);
    // thicker, harsher lines under suppression
    o.ink_a = min(1.0, ink_a * (1.0 + 0.6 * s.b.y));
    // night: a dark figure on a dark ground gets a light rim instead of an invisible black line
    // INK4 (H5): only on the edges facing the (side-leaned) screen light: the flank toward the key, not the top
    // (player: lost edge in shadow; enemies keep a half-strength rim there for H8)
    o.rim = sil * rimc * mix(mix(0.0, 0.5, o.enemy), 1.0, smoothstep(0.35, 0.7, lit_dot));
    o.sil = sil;
    o.crease = crease;
    o.mat = mat;
    o.fade = fade;
    o.lit_side = lit_side;
    o.rs_f = rs_f;
    return o;
}

// Phase 2b (wave 8, P1): the drawn border of a CAST shadow, laid inside the shadow. cast NOT form: a flat face whose cel band
// changes was cut by a shadow; where the normal turns, the band step is form and gets no border. Reach = co_core::brush
// `border_px`: heavy near the eye, swelling along its way, eaten by bristles from the outer side, its core never breaks.
fn on_page(c: vec2<f32>, fdims: vec2<f32>) -> f32 {
    let a = textureSampleLevel(screen_texture, texture_sampler, c / fdims, 0.0).a;
    return clamp((select(a, a - 2.0, a > 1.5) - 0.25) / 0.75, 0.0, 1.0);
}
fn cast_border(px: vec2<f32>, ip: vec2<i32>, dc: f32, wob: vec2<f32>, scale: f32, dims: vec2<i32>, fdims: vec2<f32>) -> f32 {
    let wp = wpos(ip, dc, fdims);
    let q = vec2<f32>(dot(wp, vec3<f32>(0.83, 0.31, 0.47)), dot(wp, vec3<f32>(-0.41, 0.38, 0.83)));
    let press = 1.0 - s.k.y * (1.0 - vnoise(q * 1.7));
    var eaten = 0.0;
    // bristles: about 3 px apart at any distance
    if (s.k.z > 0.0) { eaten = s.k.z * vnoise(q * exp2(floor(log2(400.0 / max(lin(dc), 0.5))))); }
    let r = min(s.k.x * taper(lin(dc)) * press * (1.0 - eaten), 6.0) * scale;
    let c = px + wob * s.l.x * 2.0 * scale;
    let g = r * 0.7071;
    let here = on_page(c, fdims);
    let lit = max(max(max(on_page(c + vec2<f32>(r, 0.0), fdims), on_page(c - vec2<f32>(r, 0.0), fdims)), max(on_page(c + vec2<f32>(0.0, r), fdims), on_page(c - vec2<f32>(0.0, r), fdims))),
        max(max(on_page(c + vec2<f32>(g, g), fdims), on_page(c - vec2<f32>(g, g), fdims)), max(on_page(c + vec2<f32>(g, -g), fdims), on_page(c + vec2<f32>(-g, g), fdims))));
    // by day the soft edge of a shadow map steps twice (lit, half, shadow): only the border to full light is drawn. Under a
    // rain sky nothing is fully lit (l.z = 1)
    let edge = smoothstep(0.10, 0.20, lit - here) * mix(smoothstep(0.78, 0.9, lit), 1.0, max(NIGHT_K, s.l.z));
    if (edge <= 0.0) { return 0.0; }
    let n = nrm(ip, dims);
    let i = i32(ceil(r)) + 1;
    let turn = min(min(dot(n, nrm(ip + vec2<i32>(i, 0), dims)), dot(n, nrm(ip - vec2<i32>(i, 0), dims))), min(dot(n, nrm(ip + vec2<i32>(0, i), dims)), dot(n, nrm(ip - vec2<i32>(0, i), dims))));
    return edge * smoothstep(0.985, 0.996, turn) * s.k.w;
}

// Phase 3a — the sky as a printed page. INK4 (H5, J21 #2): not a flat fill — a low-frequency wash (pigment pooling),
// horizontal dry-brush strokes with bristle breaks, and on DAY skies a few drawn cloud shapes (lighter fill + a thin
// broken contour). All anchored to the view ray (world) and low-frequency so the neighbour step stays small (J22 grain
// metric); faded toward the horizon where the cloud plane compresses.
fn sky_page(base: vec3<f32>, wash: f32, uv: vec2<f32>, px: vec2<f32>, scale: f32, fdims: vec2<f32>) -> vec3<f32> {
    var col = base;
    let paper = s.paper.rgb;
    let ink = s.ink.rgb;
    let sd = sky_dir(uv);
    let el = sd.y;
    let hz = smoothstep(0.02, 0.14, el);
    let hp = sd.xz / max(length(sd.xz), 1e-4);
    let cp = sd.xz / max(el + 0.18, 0.08);
    let az = vec2<f32>(hp.x * 2.6 + hp.y * 1.7, hp.y * 2.6 - hp.x * 1.3);
    let strk = vnoise(vec2<f32>(az.x * 1.5, el * 80.0)) * 0.5 + vnoise(vec2<f32>(az.y * 1.5 + 40.0, el * 80.0 + 5.0)) * 0.5;
    var brush = smoothstep(0.48, 0.7, strk);
    if (brush > 0.0) { brush *= 0.25 + 0.75 * vnoise(vec2<f32>(az.x * 14.0 + az.y * 9.0, el * 170.0)); }
    let night = clamp(NIGHT_K, 0.0, 1.0);
    let amp = mix(0.17, 0.09, night);
    // drawn clouds (day): signed pixel distance to the field's iso-line from a one-pixel finite difference
    let day = (1.0 - night) * hz;
    if (day > 0.01) {
        // INKPERF: field + gradient from one evaluation, chained with the step of the cloud plane per pixel (was 3 evaluations)
        let cpc = cloud_p(sd);
        let n1 = vnoise_g(cpc * 0.55 + 3.1);
        let n2 = vnoise_g(cpc * 1.45 + 11.7);
        let c0 = n1.x * 0.65 + n2.x * 0.35;
        let gr = n1.yz * (0.55 * 0.65) + n2.yz * (1.45 * 0.35);
        let gx = dot(gr, cloud_p(sky_dir(uv + vec2<f32>(1.0 / fdims.x, 0.0))) - cpc);
        let gy = dot(gr, cloud_p(sky_dir(uv + vec2<f32>(0.0, 1.0 / fdims.y))) - cpc);
        let gpx = max(length(vec2<f32>(gx, gy)), 1e-5);
        let dpx = (c0 - 0.6) / gpx;
        let inside = smoothstep(-0.7, 0.7, dpx);
        col = mix(col, mix(col, paper * 1.05, 0.3), inside * day * 0.75);
        let hwm = max(0.9 * scale / 0.6, 0.6);
        if (abs(dpx) < hwm * 1.25 + 0.6) {
            // thin contour, thick/thin with the brush, broken in ~20 % of its length
            let hw = hwm * (0.55 + 0.7 * vnoise(cp * 4.0 + 2.0));
            let brk = smoothstep(0.15, 0.28, vnoise(cp * 2.3 + 31.0));
            let cl = 1.0 - smoothstep(hw - 0.6, hw + 0.6, abs(dpx));
            col = mix(col, mix(ink, col * 0.5, 0.35), cl * brk * day * 0.8);
    }
    }
    col *= 1.0 + amp * (wash * 1.2 + (brush - 0.2) * 0.9);
    // paper tooth + laid fibres of the page (screen-fixed like the page itself, ~3-20 px @1080)
    let tooth2 = vnoise(px * 0.3 / scale) - 0.5;
    let fibre2 = vnoise(vec2<f32>(px.x * 0.05, px.y * 0.012) / scale) - 0.5;
    let fine2 = vnoise(vec2<f32>(px.x * 0.07 + px.y * 0.02, px.y * 0.55) / scale) - 0.5;
    col *= 1.0 + mix(1.0, 0.6, night) * (0.06 * tooth2 + 0.04 * fibre2 + 0.08 * fine2);
    return col;
}

// Phase 3b — printed tones on surfaces: dots (cov) + hatch (w1, crossing w2) on the axis planes, blended by w3 = |n|^6 (boxes
// use ONE plane, curved parts cross-fade without a chevron seam). Returns (dots, hatch) coverage.
fn tones(wp: vec3<f32>, w3: vec3<f32>, gdir: vec2<f32>, per: f32, foot: f32, cov: f32, w1: f32, w2: f32) -> vec2<f32> {
    let lv = log2(max(per * foot, 1e-4) / 0.01);
    let k = floor(lv);
    let f = smoothstep(0.3, 0.7, lv - k);
    // the octave cross-fade: outside it only ONE octave is drawn (f = 1 -> the coarse one)
    let up = f >= 1.0;
    let ca = 0.01 * exp2(k) * select(1.0, 2.0, up);
    let fr = select(f, 0.0, up);
    let wdir = vec2<f32>(0.5, 0.866);
    let ym = w3.y >= max(w3.x, w3.z);
    let xm = w3.x >= w3.z;
    let uv = select(select(wp.xy, wp.zy, xm), wp.xz, ym);
    let m = max(w3.y, max(w3.x, w3.z));
    hand = select(0.0, s.j.x, m >= 0.98);
    var sum = m * tone_plane(uv, select(wdir, gdir, ym), ca, 0.8 * foot / ca, fr, cov, w1, w2);
    if (m < 0.98) {
        if (w3.x > 0.02 && (ym || !xm)) { sum += w3.x * tone_plane(wp.zy, wdir, ca, 0.8 * foot / ca, fr, cov, w1, w2); }
        if (w3.y > 0.02 && !ym) { sum += w3.y * tone_plane(wp.xz, gdir, ca, 0.8 * foot / ca, fr, cov, w1, w2); }
        if (w3.z > 0.02 && (ym || xm)) { sum += w3.z * tone_plane(wp.xy, wdir, ca, 0.8 * foot / ca, fr, cov, w1, w2); }
    }
    return sum;
}
fn tone_plane(uv: vec2<f32>, dir: vec2<f32>, ca: f32, aa: f32, fr: f32, cov: f32, w1: f32, w2: f32) -> vec2<f32> {
    var d = 0.0;
    if (cov > 0.0) {
        d = dots(uv, ca, cov, aa);
        if (fr > 0.0) { d = mix(d, dots(uv, ca * 2.0, cov, aa * 0.5), fr); }
    }
    var h = 0.0;
    if (w1 > 0.0) {
        h = hatch_oct(uv, dir, ca, w1, aa, fr, 1.0);
        if (w2 > 0.0) { h = max(h, hatch_oct(uv, vec2<f32>(dir.x * 0.342 - dir.y * 0.940, dir.x * 0.940 + dir.y * 0.342), ca, w2, aa, fr, 5.0)); }
    }
    return vec2<f32>(d, h);
}
fn hatch_oct(uv: vec2<f32>, dir: vec2<f32>, ca: f32, w: f32, aa: f32, fr: f32, seed: f32) -> f32 {
    let h = hatch_tone(hatch(uv, dir, ca, w, aa, seed), w, aa);
    if (fr <= 0.0) { return h; }
    return mix(h, hatch_tone(hatch(uv, dir, ca * 2.0, w, aa * 0.5, seed), w, aa * 0.5), fr);
}
fn leaf_cups(wp: vec3<f32>, w3: vec3<f32>, per: f32, foot: f32, dens: f32) -> f32 {
    let lv = log2(max(per * foot, 1e-4) / 0.01);
    let k = floor(lv);
    let fr = smoothstep(0.3, 0.7, lv - k);
    let ca = 0.01 * exp2(k);
    let aa = 0.8 * foot / ca;
    var cm = 0.0;
    for (var i = 0; i < 3; i++) {
        if (w3[i] > 0.02) {
            var uv = wp.xy;
            if (i == 0) { uv = wp.zy; }
            if (i == 1) { uv = wp.xz; }
            cm += w3[i] * cups2(uv, ca, dens, aa, fr);
        }
    }
    return cm;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dims_u = textureDimensions(screen_texture);
    let dims = vec2<i32>(dims_u);
    let fdims = vec2<f32>(dims_u);
    let px = in.uv * fdims;
    let ip = vec2<i32>(px);
    let scale = fdims.y / 1800.0;
#ifdef VISION
    let mode = i32(s.a.z + 0.5);
#else
    let mode = 0;
#endif
    let time = s.a.x;
    // FX6 E3: heat shimmer on hot dry days — a 1-2 px horizontal wobble below the horizon band, colour only
    let shim = clamp(s.i.y, 0.0, 1.0) * smoothstep(0.38, 0.62, in.uv.y) * (1.6 / fdims.x)
        * sin(in.uv.y * fdims.y * 0.11 + time * 7.0) * sin(in.uv.x * 23.0 + time * 2.3);
    let src_uv = in.uv + vec2<f32>(shim, 0.0);
    if (mode == 4) {
        return vec4<f32>(textureSampleLevel(screen_texture, texture_sampler, src_uv, 0.0).rgb, 1.0);
    }

    let dc = textureLoad(depth_texture, ip, 0);
    let sky = lin(dc) > 700.0;
    let pre = textureSampleLevel(pre_texture, texture_sampler, px / (4.0 * vec2<f32>(textureDimensions(pre_texture))), 0.0);
#ifdef VISION
    let busy = vec2<bool>(true, true);
#else
    let block = textureLoad(pre_texture, ip / 4, 0).x;
    let busy = vec2<bool>(block > 0.75, block > 0.25);
#endif
    // brush wobble: line "boil" at a few fps + a slow spatial wander
    var wob = vec2<f32>(0.0);
    var ln: Lines;
    if (busy.y) {
        let boil = floor(time * s.d.w);
        wob = vec2<f32>(vnoise(px * 0.035 + boil * 7.13), vnoise(px * 0.035 + 31.7 + boil * 3.71)) - 0.5;
        if (busy.x) { ln = lines(px, wob, sky, scale, dims, fdims); }
    }

    // ---------------- colour, cel band, darkness ----------------
    let src = textureSampleLevel(screen_texture, texture_sampler, src_uv, 0.0);
    var col = src.rgb;
    let shade = band(src.a);
    let foli = fol(src.a);
    let L = sqrt(clamp(max(col.r, max(col.g, col.b)), 0.0, 1.0));
    // INK4 (H5): tone follows LIGHT. The pixel's value vs the mean of the ring: darker than its surroundings (cast
    // shadow, lamp fall-off, the far side of a pool) -> denser tone; a lit pool -> sparser.
    // dk = continuous darkness: cel band + 0.22 x the local light difference (the lit band stays flat colour, J22)
    let lit_w = smoothstep(0.75, 0.81, shade);
    // INKPERF: |rel| <= 1.2 and every tone starts at dk > 0.2: where the ring cannot lift dk to 0.2 it is not sampled
    var rel = 0.0;
    let shaded = 1.0 - shade + 0.264 * (1.0 - 0.8 * lit_w) > 0.2;
    if (!sky && (mode >= 5 || shaded)) {
        rel = clamp(log2((ring_mean(ip, fdims) + 0.05) / (L + 0.05)), -1.2, 1.2);
    }
    let solid = select(1.0, 0.0, sky);
    let dk = clamp(1.0 - shade + 0.22 * rel * (1.0 - 0.8 * lit_w), 0.0, 1.0) * solid;
    let dbg6 = mode == 6;
#ifdef VISION
    // INK4 debug decodes WITHOUT thermal (the cel band survives): CO_RENDER_MODE=5 -> (lit side of the edge 0..1, night
    // rim, tone darkness dk); 6 -> (drawn tone ink coverage, cel band tone, distance m / 100) — needs RENDER4's mode clamp 6
    if (mode == 5) { return vec4<f32>(ln.lit_side, ln.rim, dk, 1.0); }

    // ---------------- thermal + night vision replace the colour model ----------------
    // CO_RENDER_THERMAL=1 CO_RENDER_NV=1 together (never both in play) = debug. CO_RENDER_MODE
    // 0: r = silhouette, g = crease, b = material (thermal makes cel colours grey: mat is off)
    // 1: world normal, 2: (tone period px / 32, dark-ground mask, FOLIAGE flag),
    // 3: (silhouette radius px / 10, FRONT linear depth m / 100, front-foliage flag) — PNG values are sRGB-encoded
    let debug = s.c.x > 0.5 && s.c.y > 0.5;
    if (debug && mode == 3) { return vec4<f32>(clamp(ln.rs_f / 10.0, 0.0, 1.0), clamp(ln.zf / 100.0, 0.0, 1.0), ln.ffol, 1.0); }
    if (debug && mode != 1 && mode != 2) { return vec4<f32>(ln.sil, ln.crease, ln.mat, 1.0); }
    if (s.c.x > 0.5 && !debug) {
        var h = lum(col);
        if (sky) { h = 0.03; }
        var th = heat_ramp(h * 1.25);
        let g = hash21(px + fract(time) * 913.0) - 0.5;
        th += vec3<f32>(g * 0.05);
        // INK3 (G5): the drawing survives in thermal — white contours on cold geometry, black around hot bodies
        // (the line takes the heat of the FRONT surface: a hot figure's outline is black on both sides of the edge)
        // (post-tonemap heat: people ~0.5-0.7, warm ground ~0.25-0.35, cold < 0.16; or clearly hotter than behind)
        let hot = max(smoothstep(0.36, 0.48, ln.hf), smoothstep(0.08, 0.2, ln.hf - ln.hb));
        let tline = mix(vec3<f32>(0.92, 0.90, 1.0), vec3<f32>(0.0), hot);
        // inside a hot body the creases stay light so the figure still reads as a hot mass
        th = mix(th, tline, clamp(max(ln.sil * 1.5, max(ln.crease * mix(0.7, 0.3, hot), ln.mat * 0.5)) * ln.fade, 0.0, 1.0) * 0.95);
        return vec4<f32>(th, 1.0);
    }
    if (s.c.y > 0.5 && !debug) {
        let g = hash21(floor(px / (2.0 * scale)) + fract(time * 24.0) * 517.0) - 0.5;
        var l = sqrt(clamp(lum(col), 0.0, 1.0)) * 2.6;
        l = clamp(l + g * 0.16, 0.0, 1.4);
        var nv = vec3<f32>(0.10, 1.0, 0.22) * l;
        nv = mix(nv, nv * 0.4, ln.ink_a * 0.5);
        let c = (in.uv - 0.5) * vec2<f32>(fdims.x / fdims.y, 1.0);
        let tube = smoothstep(0.62, 0.48, length(c));
        let scan = 0.92 + 0.08 * sin(px.y * 1.6 / scale);
        return vec4<f32>(nv * tube * scan, 1.0);
    }

#else
    let debug = false;
#endif

    let paper = s.paper.rgb;
    let ink = s.ink.rgb;
    let do_half = mode == 0 || mode == 2 || dbg6;
    let do_hatch = mode == 0 || mode == 3 || dbg6;
    let do_paper = mode == 0 || dbg6;
    var border = 0.0;
    if (busy.x && !sky && s.k.x > 0.0 && src.a > 0.24 && foli < 0.5 && shade < 0.9) { border = cast_border(px, ip, dc, wob, scale, dims, fdims); }
    if (do_paper) {
        // colour bleed: ink-wash spreading a couple of px along the paper fibre
        if (busy.y) {
            let bled = textureSampleLevel(screen_texture, texture_sampler, in.uv + wob.yx * 3.0 * scale / fdims, 0.0).rgb;
            col = mix(col, bled, 0.35);
        }
        // palette: shadows lean to the accent/ink hue, lights lean to paper
        let sh = 1.0 - smoothstep(0.15, 0.6, L);
        col = mix(col, col * (0.6 + 0.4 * s.tint.rgb / max(lum(s.tint.rgb), 0.05) * 0.5), sh * s.tint.a);
        col = mix(col, col * paper / max(lum(paper), 0.05), smoothstep(0.55, 0.95, L) * 0.12);
    }

    // ---------------- tones on surfaces (perceptual value + cel band); the sky has none ----------------
    if (!sky && (shaded || L < 0.30 || foli > 0.5 || debug || dbg6)) {
        let nc = textureLoad(normal_texture, ip, 0).xyz * 2.0 - 1.0;
        let wp = wpos(ip, dc, fdims);
        let to_cam = view.world_position - wp;
        let dist = max(length(to_cam), 1e-3);
        let ndv = abs(dot(nc, to_cam / dist));
        // pixel footprint in metres (foreshortened on slanted planes) and octave LOD per screen size
        let foot = dist / max(view.clip_from_view[1][1] * fdims.y * 0.5, 1.0) / max(ndv, 0.25);
        // INK3 (G5): tone period ~13 px @1800 rows (~8 px @1080p; octave LOD keeps it in ~0.7-1.4x of that); the octave
        // cross-fade is narrow (0.3..0.7) so one screen period dominates instead of two half-visible ones
        let tone_px = max(s.c.z, 3.0) * 1.45 * scale;
        // INK3: dark GROUND planes (M7/M9 lower half): lift to a dark grey and print a 2.2x coarser hatch instead of fine
        // tone / spotted-black masses (fine tone on near-black ground never read at play scale: J11 #1)
        // RENDER4 R4-1 (H6 true night blacks): that lift is for the day-graded M7/M9; night ground keeps its blacks
        let gmask = smoothstep(0.72, 0.88, nc.y) * (1.0 - foli) * (1.0 - smoothstep(0.12, 0.30, L));
        if (debug) {
            if (mode == 1) { return vec4<f32>(nc * 0.5 + 0.5, 1.0); }
            let lv2 = log2(max(tone_px * foot, 1e-4) / 0.01);
            let k2 = floor(lv2);
            return vec4<f32>(clamp(0.01 * exp2(k2) * select(1.0, 2.0, lv2 - k2 > 0.5) / foot / 32.0, 0.0, 1.0), gmask, foli, 1.0);
        }
        let dg = gmask * (1.0 - NIGHT_K);
#ifndef NIGHT
        if (dg > 0.0) {
            // floor = the pixel's hue (half-way to the level tint) at a dark grey (max channel 0.035 linear ~ sRGB 52)
            let hue = mix(col / max(max(col.r, max(col.g, col.b)), 1e-4),
                s.tint.rgb / max(max(s.tint.r, max(s.tint.g, s.tint.b)), 1e-4), 0.5);
            col = mix(col, max(col, hue * 0.035), dg);
        }
#endif
        let tone_k = clamp(s.g.y, 0.0, 2.0);
        // INK4 (H5): tone recedes with distance (lighter, sparser into the haze: 1 up to 10 m .. 0.15 at 70 m+)
        let amt = tone_k * (1.0 - 0.85 * smoothstep(10.0, 70.0, dist));
        // hatch direction: ground follows the light (strokes run like the cast shadow), walls at 60 degrees
        let gdir = select(vec2<f32>(0.7071, 0.7071), normalize(s.f.xz), length(s.f.xz) > 0.05);
        let an = abs(nc);
        let w3r = an * an * an;
        let w3s = w3r * w3r;
        let w3 = w3s / max(w3s.x + w3s.y + w3s.z, 1e-6);

        // dots: size grows toward the terminator (N.L) inside the mid band, vanishes in the light band
        // + faces turning away from the eye print a little denser (illustrator's receding-plane darkening)
        // INK4 (H5): coverage from the continuous darkness dk (band + local light); the dots give way to the hatch
        let form = clamp(dot(nc, normalize(s.f.xyz)) * 0.5 + 0.5, 0.0, 1.0);
        let formk = mix(0.6, 1.3, mix(0.5, 1.0 - form, clamp(s.f.w, 0.0, 1.0))) + 0.25 * (1.0 - ndv);
        let cov = select(0.0, smoothstep(0.2, 0.62, dk) * 0.42 * formk * (1.0 - 0.55 * smoothstep(0.5, 0.72, dk))
            * amt * (1.0 - dg) * (1.0 - foli * 0.5), do_half);
        // wave 8 (P1): the half tone is printed the way of the level: dots, a light hatch, a watered wash, or nothing
        // single directional hatch from dk 0.5 (darker half of the mid band, shadow band), cross-hatch from dk 0.74
        // (deep band / very dark night values)
        let dark_v = (1.0 - smoothstep(0.16, 0.24, L)) * NIGHT_K;
        let w1 = select(0.0, (smoothstep(0.5, 0.72, dk) * 0.36 + dark_v * 0.30) * amt * (1.0 - dg), do_hatch);
        // a rich page (row I4, j.x above 1) crosses its shadows too
        let w2 = (smoothstep(0.74, 0.92, dk) * 0.30 + dark_v * 0.25 + max(s.j.x - 1.0, 0.0) * 0.55 * smoothstep(0.5, 0.72, dk)) * amt * (1.0 - dg);
        var tone_ink = 0.0;
        let kind = i32(s.l.y + 0.5);
        let thin = select(0.0, 0.62 * cov, kind == 1);
        if (kind == 2 && cov > 0.0) {
            // two flat pools of watered ink with a drying edge, fixed to the world
            let pool = vnoise(vec2<f32>(dot(wp, vec3<f32>(0.71, 0.53, 0.64)), dot(wp, vec3<f32>(-0.62, 0.37, 0.77))) * 1.3);
            let rim = 1.0 - smoothstep(0.0, 0.035, abs(pool - 0.5));
            // by night the men are paler than their ground: the wash keeps the full value of the dots it replaces
            let body = mix(0.55, 0.72, NIGHT_K) + 0.55 * smoothstep(0.48, 0.52, pool) + 0.5 * rim;
            col = mix(col, col * 0.45 + ink * 0.05, min(cov * body, 1.0));
        }
        // clean paper by night: no strokes, but the value the dots gave
        if (kind == 3) { col = mix(col, col * 0.45 + ink * 0.05, cov * NIGHT_K); }
        if (select(0.0, cov, kind == 0) + w1 + thin > 0.0) {
            let t = tones(wp, w3, gdir, tone_px, foot, select(0.0, cov, kind == 0), w1 + thin, w2);
            col = mix(col, col * 0.45 + ink * 0.05, t.x);
            col = mix(col, ink, clamp(t.y, 0.0, 1.0) * 0.8);
            tone_ink = max(t.x, clamp(t.y, 0.0, 1.0));
        }
        if (do_hatch) {
#ifndef NIGHT
            // INK3: coarse ground hatch on dark ground (2.2x period, crossing strokes only where it is very dark)
            if (dg > 0.02) {
                let g1 = 0.36 * dg * min(tone_k, 1.0) * (1.0 - 0.85 * smoothstep(10.0, 70.0, dist));
                let g2 = g1 * 0.7222222 * (1.0 - smoothstep(0.08, 0.2, L));
                let lv = log2(max(tone_px * 2.2 * foot, 1e-4) / 0.01);
                let k = floor(lv);
                let ca = 0.01 * exp2(k);
                let gh = clamp(hatch_pair(wp.xz, gdir, ca, g1, g2, 0.8 * foot / ca, smoothstep(0.15, 0.85, lv - k)), 0.0, 1.0);
                col = mix(col, ink, gh * 0.85);
                tone_ink = max(tone_ink, gh);
            }
#endif
            // INK3: foliage — leaf "cup" strokes (denser in shade), world-anchored, ~26 px cells @1800 rows
            if (foli > 0.5 && tone_k > 0.0) {
                // + 0.30 in the shadow and deep bands
                let shd_deep = 1.0 - smoothstep(0.40, 0.46, shade);
                let cm = leaf_cups(wp, w3, tone_px * 2.0, foot, 0.18 + 0.30 * (1.0 - lit_w) + 0.30 * shd_deep);
                col = mix(col, ink, clamp(cm, 0.0, 1.0) * 0.9 * min(tone_k, 1.0));
            }
            if (shade < 0.46 && (s.g.x > 0.0 || foli > 0.5)) {
                // band weights (cel bands 1 / 0.55 / 0.30 / 0.08; the cel edge is AA'd)
                let shd_w = smoothstep(0.17, 0.22, shade) * (1.0 - smoothstep(0.40, 0.46, shade));
                let deep_w = 1.0 - smoothstep(0.17, 0.22, shade);
                // spotted blacks: solid ink masses for the night page (g.x 0..1 deep band, 1..2 also the shadow band);
                // not on dark ground (coarse hatch instead); foliage deep band is always a solid black (under the canopy)
                // night figure silhouettes (cel marker alpha 0.15..0.24: player 0.2, enemy 0.17) keep RENDER3's lifted interior
                // under the cross-hatch instead of a flat black mass (J11/J15: "black figure, zero interior drawing")
                let figure = step(0.15, src.a) * (1.0 - step(0.24, src.a));
                let spot = (clamp(s.g.x, 0.0, 1.0) * deep_w + clamp(s.g.x - 1.0, 0.0, 1.0) * shd_w) * (1.0 - dg) * (1.0 - 0.75 * figure);
                col = mix(col, ink, max(spot, deep_w * foli * 0.92));
            }
        }
        if (dbg6) { return vec4<f32>(tone_ink, shade, clamp(dist / 100.0, 0.0, 1.0), 1.0); }
    }
    if (debug) { return vec4<f32>(0.0, 0.0, foli, 1.0); }
    if (dbg6) { return vec4<f32>(0.0, shade, 1.0, 1.0); }

    // the border lies over the tone and under the contour
    col = mix(col, ink, border);
    if (do_paper) {
        // paper grain: fibres (low freq) + tooth (high freq), multiplied in (the paper is screen-fixed)
        let tooth = hash21(floor(px / scale)) - 0.5;
        col *= 1.0 + s.c.w * (pre.g * 0.5 + tooth * 0.6);
        if (sky) { col = sky_page(col, pre.b, in.uv, px, scale, fdims); }
    }

    // ---------------- retina: scotopic shift when night-adapted (strength per level from RENDER2) ----------------
    let eye = s.b.z;
    let y = lum(col);
    let scot = vec3<f32>(0.55, 0.68, 1.0) * y * 1.05;
    col = mix(col, scot, eye * s.e.w * NIGHT_K);
    col = (col - vec3<f32>(0.18)) * (1.0 - 0.18 * eye * NIGHT_K * s.g.w) + vec3<f32>(0.18);

    // ---------------- suppression: tunnel vignette + desaturation ----------------
    let sup = s.b.y;
    if (sup + s.e.z > 0.0) {
        col = mix(col, vec3<f32>(lum(col)), clamp(max(sup * 0.65, s.e.z), 0.0, 1.0));
        let cuv = (in.uv - 0.5) * vec2<f32>(fdims.x / fdims.y, 1.0);
        col = mix(col, ink, smoothstep(0.35, 0.95, length(cuv)) * sup * 0.8);
    }

    // ---------------- flash: negative afterimage, then white page + inverted ink ----------------
    let fl = s.b.x;
    // FX6 E2: impact frames drive the same negative phase (inverted ink, paper lines) for their first frame(s)
    let neg = max(smoothstep(0.08, 0.30, fl) * (1.0 - smoothstep(0.40, 0.75, fl)), clamp(s.i.x, 0.0, 1.0));
    // wave 8 (P3): a blow turns the page as a printer does, by printed value: sand goes night, ink goes paper
    let page = sqrt(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)));
    let printed = (vec3<f32>(1.0) - page) * (vec3<f32>(1.0) - page);
    col = mix(col, select(vec3<f32>(1.0) - col, printed, s.l.w > 0.5), neg * 0.85);
    // white page only at the very peak, so RENDER2's BD star burst reads during the recovery (RENDER2-7)
    let white = smoothstep(0.75, 0.95, fl);
    col = mix(col, paper * 1.15, white);

    // ---------------- lay the ink last ----------------
    // white-out keeps only the line art (bolder); the negative phase inverts the ink to white; night rim = light line
    var rim_col = mix(paper, s.tint.rgb / max(lum(s.tint.rgb), 0.05) * 0.5, 0.2) * 0.9;
    // RENDER3-4: night ENEMY silhouettes (cel alpha marker 0.17 vs the player's 0.2) get the level's enemy rim hue
    rim_col = mix(rim_col, s.h.rgb, ln.enemy);
    let ink_col = mix(mix(ink, rim_col, ln.rim), paper, neg);
    col = mix(col, ink_col, clamp(ln.ink_a * (1.0 + 1.5 * white), 0.0, 1.0));
    return vec4<f32>(max(col, vec3<f32>(0.0)), 1.0);
}
