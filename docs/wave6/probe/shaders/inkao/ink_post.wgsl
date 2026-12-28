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
}
@group(0) @binding(4) var<uniform> s: InkSettings;
@group(0) @binding(5) var<uniform> view: View;

fn lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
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
// line silhouette test at integer radius r: 2nd difference of raw reverse-Z depth (0 on any plane)
fn sil_at(oi: vec2<i32>, r: i32, d0: f32, fd: f32, dims: vec2<i32>) -> f32 {
    if (r < 1) {
        return 0.0;
    }
    let sl = rd(oi - vec2<i32>(r, 0), dims);
    let sr = rd(oi + vec2<i32>(r, 0), dims);
    let su = rd(oi - vec2<i32>(0, r), dims);
    let sd = rd(oi + vec2<i32>(0, r), dims);
    let d2 = max(abs(sl + sr - 2.0 * d0), abs(su + sd - 2.0 * d0)) / max(max(d0, fd * 0.02), 1e-7);
    return smoothstep(0.015, 0.05, d2);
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

// Broken, tapered hatch strokes along `dir` (plane coordinates, metres). width = ink fraction of the spacing.
fn hatch(uv: vec2<f32>, dir: vec2<f32>, cell: f32, width: f32, aa: f32, seed: f32) -> f32 {
    let perp = vec2<f32>(-dir.y, dir.x);
    let h = dot(uv, perp) / cell;
    let t = dot(uv, dir) / cell;
    let li = floor(h);
    let r1 = hash21(vec2<f32>(li, seed));
    let r2 = hash21(vec2<f32>(li + 17.0, seed + 3.1));
    // strokes 5..11 spacings long, short gaps, each one thinner at both ends
    let len = 5.0 + 6.0 * r1;
    let sp = fract(t / len + r2 * 7.31);
    let tp = smoothstep(0.0, 0.18, sp) * (1.0 - smoothstep(0.80, 0.96, sp));
    let wd = clamp(width, 0.0, 0.9) * tp * (0.75 + 0.5 * r2);
    let fh = abs(fract(h) - 0.5);
    let m = 1.0 - smoothstep(wd * 0.5 - aa, wd * 0.5 + aa, fh);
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
    let d2 = vec2<f32>(dir.x * 0.342 - dir.y * 0.940, dir.x * 0.940 + dir.y * 0.342);
    let h1 = mix(hatch(uv, dir, ca, w1, aa, 1.0), hatch(uv, dir, ca * 2.0, w1, aa * 0.5, 1.0), fr);
    var h2 = 0.0;
    if (w2 > 0.0) {
        h2 = mix(hatch(uv, d2, ca, w2, aa, 5.0), hatch(uv, d2, ca * 2.0, w2, aa * 0.5, 5.0), fr);
    }
    return max(h1, h2);
}

// INK4 (H5): sky page. View ray of a screen uv (world, unit); a cloud field on a virtual cloud plane overhead
// (p = ray.xz / ray.y: converges to the horizon like a real cloud deck, anchored to the world -> never slides on pans)
fn sky_dir(uv: vec2<f32>) -> vec3<f32> {
    let h = view.world_from_clip * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 1e-7, 1.0);
    return normalize(h.xyz / h.w - view.world_position);
}
fn cloud_field(d: vec3<f32>) -> f32 {
    let p = d.xz / max(d.y + 0.18, 0.08);
    return vnoise(p * 0.55 + 3.1) * 0.65 + vnoise(p * 1.45 + 11.7) * 0.35;
}

// LIGHT probe: contact ink. Fixed tap pattern (no noise = no shimmer), world radius 0.35 m.
fn contact_ao(ip: vec2<i32>, wp: vec3<f32>, n: vec3<f32>, zc: f32, fdims: vec2<f32>, dims: vec2<i32>) -> f32 {
    let focal = view.clip_from_view[1][1] * fdims.y * 0.5;
    let rpx = clamp(0.35 * focal / max(zc, 0.3), 3.0, 170.0);
    var occ = 0.0;
    for (var i = 0; i < 8; i++) {
        let a = f32(i) * 2.399963 + 0.4;
        let r = rpx * sqrt((f32(i) + 0.5) / f32(8));
        let q = cl(ip + vec2<i32>(vec2<f32>(cos(a), sin(a)) * r), dims);
        let v = wpos(q, rd(q, dims), fdims) - wp;
        let l = length(v);
        occ += max(dot(n, v) / max(l, 1e-3) - 0.15, 0.0) * (1.0 - smoothstep(0.35, 0.6, l));
    }
    return clamp(1.0 - occ * 2.4 / f32(8), 0.0, 1.0);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dims_u = textureDimensions(screen_texture);
    let dims = vec2<i32>(dims_u);
    let fdims = vec2<f32>(dims_u);
    let px = in.uv * fdims;
    let ip = vec2<i32>(px);
    let scale = fdims.y / 1800.0;
    let src = textureSample(screen_texture, texture_sampler, in.uv);
    var col = src.rgb;
    let shade = band(src.a);
    let foli = fol(src.a);
    let mode = i32(s.a.z + 0.5);
    if (mode == 4) {
        return vec4<f32>(col, 1.0);
    }
    let time = s.a.x;

    // ---------------- geometry at this pixel ----------------
    let dc = rd(ip, dims);
    let zc = lin(dc);
    let sky = zc > 700.0;
    let nc = nrm(ip, dims);
    let ndc = vec4<f32>(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0, max(dc, 1e-7), 1.0);
    let wh = view.world_from_clip * ndc;
    let wp = wh.xyz / wh.w;
    let to_cam = view.world_position - wp;
    let dist = max(length(to_cam), 1e-3);
    let vdir = to_cam / dist;

    // ---------------- ink lines ----------------
    // brush wobble: line "boil" at a few fps + a slow spatial wander
    let boil = floor(time * s.d.w);
    let wob = vec2<f32>(vnoise(px * 0.035 + boil * 7.13), vnoise(px * 0.035 + 31.7 + boil * 3.71)) - 0.5;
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
    let cf = colr(fq, dims);
    let cb = colr(bq, dims);
    let wpf = wpos(fq, fd, fdims);
    let ffol = fol(cf.a);

    // 2. silhouette (INK3): radius = 1.6 x base x taper(front distance) x (1 .. 1.5 on the front's shadow side)
    //    x a world-anchored brush swell (0.7 .. 1.3, ~1 m period: thick/thin along a stroke, fixed on pans)
    //    x foliage scallops (leaf-cluster lumps from a 3D Worley field on the front surface: the outer edge of the
    //    line traces arcs). The radius is FRACTIONAL: two integer radii blended -> sub-pixel width steps + soft ends.
    let swell = 0.75 + 0.5 * vnoise(vec2<f32>(dot(wpf, vec3<f32>(0.83, 0.31, 0.47)), dot(wpf, vec3<f32>(-0.41, 0.88, 0.23))) * 2.2);
    var scal = 1.0;
    if (ffol > 0.5) {
        let wl = worley3(wpf / 0.42);
        let arc = sqrt(clamp(1.0 - (wl / 0.62) * (wl / 0.62), 0.0, 1.0));
        scal = 0.35 + 1.45 * arc;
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
    let nf = nrm(fq, dims);
    let n2 = vec2<f32>(dot(nf, cam_r), dot(nf, cam_u));
    // outward direction of the edge on the screen: from the FRONT sample to the BACK sample (y up), always defined on a
    // silhouette (the front normal sampled a few px inside can face the camera -> n2 ~ 0 -> both sides read 0.5 = a halo)
    let eo = vec2<f32>(f32(bq.x - fq.x), f32(fq.y - bq.y));
    let ed = eo / max(length(eo), 1e-4) + n2 / max(length(n2), 1e-4) * smoothstep(0.3, 0.7, length(n2));
    let lit_dot = select(0.0, dot(ed / max(length(ed), 1e-4), l2n), length(ed) > 0.2);
    let lit_side = select(0.5, smoothstep(-0.3, 0.45, lit_dot), length(ed) > 0.2);
    // night rim gate (dark figure on dark ground), decided before the line width
    let rimc = (1.0 - smoothstep(0.025, 0.08, lum(cb.rgb))) * (1.0 - smoothstep(0.06, 0.2, lum(cf.rgb))) * clamp(s.g.x, 0.0, 1.0);
    // thermal has no key light: the wave-3 average weight all round (keeps the black ring around hot bodies)
    let side_k = select(mix(mix(1.6, 0.6, lit_side), mix(0.7, 1.25, lit_side), rimc), 1.25, s.c.x > 0.5);
    let rs_f = max(lw * 1.85 * taper(zf) * side_k * swell * scal, 0.6);
    let r0 = i32(floor(rs_f));
    let sil = mix(sil_at(oi, r0, d0, fd, dims), sil_at(oi, r0 + 1, d0, fd, dims), rs_f - f32(r0));

    // 3. interior lines at ~0.4 x the silhouette radius: creases (normals) + material edges (colour in one band)
    let ri = max(i32(round(rs_f * 0.4)), 1);
    let nl = nrm(oi - vec2<i32>(ri, 0), dims);
    let nr = nrm(oi + vec2<i32>(ri, 0), dims);
    let nu = nrm(oi - vec2<i32>(0, ri), dims);
    let nd = nrm(oi + vec2<i32>(0, ri), dims);
    let gn = max(length(nr - nl), length(nd - nu));
    let crease = smoothstep(0.35, 0.6, gn);
    let ml = colr(oi - vec2<i32>(ri, 0), dims);
    let mr = colr(oi + vec2<i32>(ri, 0), dims);
    let mu = colr(oi - vec2<i32>(0, ri), dims);
    let md = colr(oi + vec2<i32>(0, ri), dims);
    let mat = max(mat_edge(ml, mr), mat_edge(mu, md)) * select(1.0, 0.0, sky);

    // brush pressure varies along the stroke; far lines lighten a little
    let pressure = mix(0.8, 1.0, wob.x + 0.5);
    let fade = mix(1.0, 0.55, smoothstep(60.0, 250.0, zf));
    // x1.5 then clamp: line cores reach FULL ink; interior lines a step lighter than the silhouette
    var ink_a = clamp(max(sil, max(crease * 0.85, mat * 0.6)) * pressure * fade * 1.5, 0.0, 1.0);
    // thicker, harsher lines under suppression
    ink_a = min(1.0, ink_a * (1.0 + 0.6 * s.b.y));
    // night: a dark figure on a dark ground gets a light rim instead of an invisible black line
    // INK4 (H5): only on the edges facing the (side-leaned) screen light: the flank toward the key, not the top
    // (player: lost edge in shadow; enemies keep a half-strength rim there for H8)
    let enemy_f = step(0.15, cf.a) * (1.0 - step(0.185, cf.a)) * step(0.01, s.h.a);
    let rim = sil * rimc * mix(mix(0.0, 0.5, enemy_f), 1.0, smoothstep(0.35, 0.7, lit_dot));

    // INK4 (H5): tone follows LIGHT. The pixel's value vs the mean of an 8-tap ring (~4 % of the frame height): darker
    // than its surroundings (cast shadow, lamp fall-off, the far side of a pool) -> denser tone; a lit pool -> sparser.
    // dk = continuous darkness: cel band + 0.22 x the local light difference (the lit band stays flat colour, J22)
    let L = sqrt(clamp(max(col.r, max(col.g, col.b)), 0.0, 1.0));
    let rr = 0.04 * fdims.y;
    var lsum = 0.0;
    for (var i = 0; i < 8; i++) {
        let ang = f32(i) * 0.7854 + 0.39;
        let q = colr(ip + vec2<i32>(vec2<f32>(cos(ang), sin(ang)) * rr), dims).rgb;
        lsum += sqrt(clamp(max(q.r, max(q.g, q.b)), 0.0, 1.0));
    }
    let rel = clamp(log2((lsum / 8.0 + 0.05) / (L + 0.05)), -1.2, 1.2);
    let lit_w = smoothstep(0.75, 0.81, shade);
    let dk = clamp(1.0 - shade + 0.22 * rel * (1.0 - 0.8 * lit_w), 0.0, 1.0) * select(1.0, 0.0, sky);
    // INK4 debug decodes WITHOUT thermal (the cel band survives): CO_RENDER_MODE=5 -> (lit side of the edge 0..1, night
    // rim, tone darkness dk); 6 -> (drawn tone ink coverage, cel band tone, distance m / 100) — needs RENDER4's mode clamp 6
    if (mode == 5) { return vec4<f32>(lit_side, rim, dk, 1.0); }
    let dbg6 = mode == 6;
    var tone_ink = 0.0;

    // ---------------- debug: CO_RENDER_THERMAL=1 CO_RENDER_NV=1 (never both in play) ----------------
    // CO_RENDER_MODE 0: r = silhouette, g = crease, b = material (thermal makes cel colours grey: mat is off)
    // 1: world normal, 2: (tone period px / 32, dark-ground mask, FOLIAGE flag),
    // 3: (silhouette radius px / 10, FRONT linear depth m / 100, front-foliage flag) — PNG values are sRGB-encoded
    if (s.c.x > 0.5 && s.c.y > 0.5) {
        if (mode == 1) { return vec4<f32>(nc * 0.5 + 0.5, 1.0); }
        if (mode == 2) {
            // r = drawn tone period in px / 32 (cell of the dominant octave / pixel footprint), g = dark-ground mask,
            // b = FOLIAGE flag (sky: r = g = 0)
            let focal2 = view.clip_from_view[1][1] * fdims.y * 0.5;
            let foot2 = dist / max(focal2, 1.0) / max(abs(dot(nc, vdir)), 0.25);
            let lv2 = log2(max(max(s.c.z, 3.0) * 1.45 * scale * foot2, 1e-4) / 0.01);
            let k2 = floor(lv2);
            let ca2 = 0.01 * exp2(k2) * select(1.0, 2.0, lv2 - k2 > 0.5);
            let L2 = sqrt(clamp(max(col.r, max(col.g, col.b)), 0.0, 1.0));
            let dg2 = smoothstep(0.72, 0.88, nc.y) * (1.0 - foli) * (1.0 - smoothstep(0.12, 0.30, L2));
            let sol2 = select(1.0, 0.0, sky);
            return vec4<f32>(clamp(ca2 / foot2 / 32.0, 0.0, 1.0) * sol2, dg2 * sol2, foli, 1.0);
        }
        if (mode == 3) { return vec4<f32>(clamp(rs_f / 10.0, 0.0, 1.0), clamp(zf / 100.0, 0.0, 1.0), ffol, 1.0); }
        return vec4<f32>(sil, crease, mat, 1.0);
    }

    // ---------------- thermal + night vision replace the colour model ----------------
    if (s.c.x > 0.5) {
        var h = lum(col);
        if (sky) { h = 0.03; }
        var th = heat_ramp(h * 1.25);
        let g = hash21(px + fract(time) * 913.0) - 0.5;
        th += vec3<f32>(g * 0.05);
        // INK3 (G5): the drawing survives in thermal — white contours on cold geometry, black around hot bodies
        // (the line takes the heat of the FRONT surface: a hot figure's outline is black on both sides of the edge)
        // (post-tonemap heat: people ~0.5-0.7, warm ground ~0.25-0.35, cold < 0.16; or clearly hotter than behind)
        let hf = lum(cf.rgb);
        let hot = max(smoothstep(0.36, 0.48, hf), smoothstep(0.08, 0.2, hf - lum(cb.rgb)));
        let tline = mix(vec3<f32>(0.92, 0.90, 1.0), vec3<f32>(0.0), hot);
        // inside a hot body the creases stay light so the figure still reads as a hot mass
        th = mix(th, tline, clamp(max(sil * 1.5, max(crease * mix(0.7, 0.3, hot), mat * 0.5)) * fade, 0.0, 1.0) * 0.95);
        return vec4<f32>(th, 1.0);
    }
    if (s.c.y > 0.5) {
        let g = hash21(floor(px / (2.0 * scale)) + fract(time * 24.0) * 517.0) - 0.5;
        var l = sqrt(clamp(lum(col), 0.0, 1.0)) * 2.6;
        l = clamp(l + g * 0.16, 0.0, 1.4);
        var nv = vec3<f32>(0.10, 1.0, 0.22) * l;
        nv = mix(nv, nv * 0.4, ink_a * 0.5);
        let c = (in.uv - 0.5) * vec2<f32>(fdims.x / fdims.y, 1.0);
        let tube = smoothstep(0.62, 0.48, length(c));
        let scan = 0.92 + 0.08 * sin(px.y * 1.6 / scale);
        return vec4<f32>(nv * tube * scan, 1.0);
    }

    // ---------------- tones (perceptual value + cel band) ----------------
    let paper = s.paper.rgb;
    let ink = s.ink.rgb;
    let do_half = mode == 0 || mode == 2 || dbg6;
    let do_hatch = mode == 0 || mode == 3 || dbg6;
    let do_paper = mode == 0 || dbg6;
    let solid = select(1.0, 0.0, sky);
    // band weights (cel bands 1 / 0.55 / 0.30 / 0.08; the cel edge is AA'd)
    let shd_w = smoothstep(0.17, 0.22, shade) * (1.0 - smoothstep(0.40, 0.46, shade));
    let deep_w = (1.0 - smoothstep(0.17, 0.22, shade)) * solid;
    let dark_v = (1.0 - smoothstep(0.16, 0.24, L)) * s.b.w * solid;
    // INK3: dark GROUND planes (M7/M9 lower half): lift to a dark grey and print a 2.2x coarser hatch instead of fine
    // tone / spotted-black masses (fine tone on near-black ground never read at play scale: J11 #1)
    let ground = smoothstep(0.72, 0.88, nc.y) * solid * (1.0 - foli);
    // RENDER4 R4-1 (H6 true night blacks): the dark-ground lift is for the day-graded M7/M9; night ground keeps its blacks
    let dg = ground * (1.0 - smoothstep(0.12, 0.30, L)) * (1.0 - s.b.w);

    if (do_paper) {
        // colour bleed: ink-wash spreading a couple of px along the paper fibre
        let bl = wob.yx * 3.0 * scale / fdims;
        let bled = textureSample(screen_texture, texture_sampler, in.uv + bl).rgb;
        col = mix(col, bled, 0.35);
        // palette: shadows lean to the accent/ink hue, lights lean to paper
        let sh = 1.0 - smoothstep(0.15, 0.6, L);
        col = mix(col, col * (0.6 + 0.4 * s.tint.rgb / max(lum(s.tint.rgb), 0.05) * 0.5), sh * s.tint.a);
        col = mix(col, col * paper / max(lum(paper), 0.05), smoothstep(0.55, 0.95, L) * 0.12);
    }
    if (dg > 0.0) {
        // floor = the pixel's hue (half-way to the level tint) at a dark grey (max channel 0.035 linear ~ sRGB 52)
        let hue = mix(col / max(max(col.r, max(col.g, col.b)), 1e-4),
            s.tint.rgb / max(max(s.tint.r, max(s.tint.g, s.tint.b)), 1e-4), 0.5);
        col = mix(col, max(col, hue * 0.035), dg);
    }

    // world-plane coordinates (anchored, never slide): the three axis planes, blended by |n|^6 so boxes use ONE plane
    // (identical to a hard pick) and curved parts (figures) cross-fade instead of showing a chevron seam
    let an = abs(nc);
    let w3r = an * an * an;
    let w3s = w3r * w3r;
    let w3 = w3s / max(w3s.x + w3s.y + w3s.z, 1e-6);
    let uvx = wp.zy;
    let uvy = wp.xz;
    let uvz = wp.xy;
    // hatch direction: ground follows the light (strokes run like the cast shadow), walls at 60 degrees
    let lxz = s.f.xz;
    let gdir = select(vec2<f32>(0.7071, 0.7071), normalize(lxz), length(lxz) > 0.05);
    let wdir = vec2<f32>(0.5, 0.866);
    // pixel footprint in metres (foreshortened on slanted planes) and octave LOD per screen size
    let focal = view.clip_from_view[1][1] * fdims.y * 0.5;
    let foot = dist / max(focal, 1.0) / max(abs(dot(nc, vdir)), 0.25);
    let mpp = dist / max(focal, 1.0);
    let tone_k = clamp(s.g.y, 0.0, 2.0) * solid;
    // INK4 (H5): tone recedes with distance (lighter, sparser into the haze: 1 up to 10 m .. 0.15 at 70 m+)
    let recede = 1.0 - 0.85 * smoothstep(10.0, 70.0, dist);
    // INK3 (G5): tone period ~13 px @1800 rows (~8 px @1080p; octave LOD keeps it in ~0.7-1.4x of that); the octave
    // cross-fade is narrower (0.3..0.7) so one screen period dominates instead of two half-visible ones
    let tone_px = max(s.c.z, 3.0) * 1.45 * scale;

    if (do_half) {
        // dot size grows toward the terminator (N.L) inside the mid band, vanishes in the light band
        let form = clamp(dot(nc, normalize(s.f.xyz)) * 0.5 + 0.5, 0.0, 1.0);
        let sk = clamp(s.f.w, 0.0, 1.0);
        // + faces turning away from the eye print a little denser (illustrator's receding-plane darkening)
        // + INK3: the dot also follows the local VALUE (darker colour -> bigger dot; J12 "halftone follow tone")
        // INK4 (H5): coverage from the continuous darkness dk (band + local light); the dots give way to the hatch
        let formk = mix(0.6, 1.3, mix(0.5, 1.0 - form, sk)) + 0.25 * (1.0 - abs(dot(nc, vdir)));
        let cov = smoothstep(0.2, 0.62, dk) * 0.42 * formk * (1.0 - 0.55 * smoothstep(0.5, 0.72, dk))
            * tone_k * recede * (1.0 - dg) * (1.0 - foli * 0.5);
        if (cov > 0.0) {
            let lv = log2(max(tone_px * foot, 1e-4) / 0.01);
            let k = floor(lv);
            let fr = smoothstep(0.3, 0.7, lv - k);
            let ca = 0.01 * exp2(k);
            let aa = 0.8 * foot / ca;
            var dotm = 0.0;
            if (w3.x > 0.02) { dotm += w3.x * dots2(uvx, ca, cov, aa, fr); }
            if (w3.y > 0.02) { dotm += w3.y * dots2(uvy, ca, cov, aa, fr); }
            if (w3.z > 0.02) { dotm += w3.z * dots2(uvz, ca, cov, aa, fr); }
            col = mix(col, col * 0.45 + ink * 0.05, dotm);
            tone_ink = max(tone_ink, dotm);
        }
    }

    if (do_hatch) {
        // single directional hatch in the shadow band, cross-hatch in the deep band / very dark night values
        // INK4 (H5): single hatch from dk 0.5 (darker half of the mid band, shadow band), cross-hatch from dk 0.74
        let w1 = (smoothstep(0.5, 0.72, dk) * 0.36 + dark_v * 0.30) * tone_k * recede * (1.0 - dg);
        let w2 = (smoothstep(0.74, 0.92, dk) * 0.30 + dark_v * 0.25) * tone_k * recede * (1.0 - dg);
        if (w1 > 0.0) {
            let lv = log2(max(tone_px * foot, 1e-4) / 0.01);
            let k = floor(lv);
            let fr = smoothstep(0.3, 0.7, lv - k);
            let ca = 0.01 * exp2(k);
            let aa = 0.8 * foot / ca;
            var hm = 0.0;
            if (w3.x > 0.02) { hm += w3.x * hatch_pair(uvx, wdir, ca, w1, w2, aa, fr); }
            if (w3.y > 0.02) { hm += w3.y * hatch_pair(uvy, gdir, ca, w1, w2, aa, fr); }
            if (w3.z > 0.02) { hm += w3.z * hatch_pair(uvz, wdir, ca, w1, w2, aa, fr); }
            col = mix(col, ink, clamp(hm, 0.0, 1.0) * 0.8);
            tone_ink = max(tone_ink, clamp(hm, 0.0, 1.0));
        }
        // INK3: coarse ground hatch on dark ground (2.2x period, crossing strokes only where it is very dark)
        if (dg > 0.02) {
            let vd = 1.0 - smoothstep(0.08, 0.2, L);
            let g1 = 0.36 * dg * clamp(tone_k, 0.0, 1.0) * recede;
            let g2 = 0.26 * dg * vd * clamp(tone_k, 0.0, 1.0) * recede;
            let lv = log2(max(tone_px * 2.2 * foot, 1e-4) / 0.01);
            let k = floor(lv);
            let fr = smoothstep(0.15, 0.85, lv - k);
            let ca = 0.01 * exp2(k);
            let aa = 0.8 * foot / ca;
            let gh = clamp(hatch_pair(uvy, gdir, ca, g1, g2, aa, fr), 0.0, 1.0);
            col = mix(col, ink, gh * 0.85);
            tone_ink = max(tone_ink, gh);
        }
        // INK3: foliage — leaf "cup" strokes (denser in shade), world-anchored, ~26 px cells @1800 rows
        if (foli > 0.5 && tone_k > 0.0) {
            let dens = 0.18 + 0.30 * (1.0 - lit_w) + 0.30 * (shd_w + deep_w);
            let lv = log2(max(tone_px * 2.0 * foot, 1e-4) / 0.01);
            let k = floor(lv);
            let fr = smoothstep(0.3, 0.7, lv - k);
            let ca = 0.01 * exp2(k);
            let aa = 0.8 * foot / ca;
            var cm = 0.0;
            if (w3.x > 0.02) { cm += w3.x * cups2(uvx, ca, dens, aa, fr); }
            if (w3.y > 0.02) { cm += w3.y * cups2(uvy, ca, dens, aa, fr); }
            if (w3.z > 0.02) { cm += w3.z * cups2(uvz, ca, dens, aa, fr); }
            col = mix(col, ink, clamp(cm, 0.0, 1.0) * 0.9 * clamp(tone_k, 0.0, 1.0));
        }
        // spotted blacks: solid ink masses for the night page (g.x 0..1 deep band, 1..2 also the shadow band);
        // not on dark ground (coarse hatch instead); foliage deep band is always a solid black (under the canopy)
        // night figure silhouettes (cel marker alpha 0.15..0.24: player 0.2, enemy 0.17) keep RENDER3's lifted interior
        // under the cross-hatch instead of a flat black mass (J11/J15: "black figure, zero interior drawing")
        let figure = step(0.15, src.a) * (1.0 - step(0.24, src.a));
        let spot = (clamp(s.g.x, 0.0, 1.0) * deep_w + clamp(s.g.x - 1.0, 0.0, 1.0) * shd_w) * solid * (1.0 - dg)
            * (1.0 - 0.75 * figure);
        col = mix(col, ink, max(spot, deep_w * foli * 0.92));
    }

    if (dbg6) {
        return vec4<f32>(tone_ink, shade, clamp(dist / 100.0, 0.0, 1.0), 1.0);
    }
    if (do_paper) {
        // paper grain: fibres (low freq) + tooth (high freq), multiplied in (the paper is screen-fixed)
        let fib = vnoise(vec2<f32>(px.x * 0.008, px.y * 0.03) / scale) - 0.5;
        let tooth = hash21(floor(px / scale)) - 0.5;
        col *= 1.0 + s.c.w * (fib * 0.5 + tooth * 0.6);
        // INK4 (H5, J21 #2): the sky is a printed page, not a flat fill — a low-frequency wash (pigment pooling),
        // horizontal dry-brush strokes with bristle breaks, and on DAY skies a few drawn cloud shapes (lighter fill +
        // a thin broken contour). All anchored to the view ray (world) and low-frequency so the neighbour step stays
        // small (J22 grain metric); faded toward the horizon where the cloud plane compresses.
        if (sky) {
            let sd = normalize(wp - view.world_position);
            let el = sd.y;
            let hz = smoothstep(0.02, 0.14, el);
            let hp = sd.xz / max(length(sd.xz), 1e-4);
            let cp = sd.xz / max(el + 0.18, 0.08);
            let wash = (vnoise(cp * 1.3 + 7.0) * 0.35 + vnoise(cp * 3.1 + 19.0) * 0.25 + vnoise(cp * 9.0 + 3.0) * 0.25
                + vnoise(cp * 22.0 + 5.0) * 0.15 - 0.5) * hz;
            let az = vec2<f32>(hp.x * 2.6 + hp.y * 1.7, hp.y * 2.6 - hp.x * 1.3);
            let strk = vnoise(vec2<f32>(az.x * 1.5, el * 80.0)) * 0.5 + vnoise(vec2<f32>(az.y * 1.5 + 40.0, el * 80.0 + 5.0)) * 0.5;
            let bristle = vnoise(vec2<f32>(az.x * 14.0 + az.y * 9.0, el * 170.0));
            let brush = smoothstep(0.48, 0.7, strk) * (0.25 + 0.75 * bristle);
            let night = clamp(s.b.w, 0.0, 1.0);
            let amp = mix(0.17, 0.09, night);
            // drawn clouds (day): signed pixel distance to the field's iso-line from a one-pixel finite difference
            let day = (1.0 - night) * hz;
            if (day > 0.01) {
                let c0 = cloud_field(sd);
                let cx = cloud_field(sky_dir(in.uv + vec2<f32>(1.0 / fdims.x, 0.0)));
                let cy = cloud_field(sky_dir(in.uv + vec2<f32>(0.0, 1.0 / fdims.y)));
                let gpx = max(length(vec2<f32>(cx - c0, cy - c0)), 1e-5);
                let dpx = (c0 - 0.6) / gpx;
                let inside = smoothstep(-0.7, 0.7, dpx);
                col = mix(col, mix(col, paper * 1.05, 0.3), inside * day * 0.75);
                // thin contour, thick/thin with the brush, broken in ~20 % of its length
                let hw = max(0.9 * scale / 0.6, 0.6) * (0.55 + 0.7 * vnoise(cp * 4.0 + 2.0));
                let brk = smoothstep(0.15, 0.28, vnoise(cp * 2.3 + 31.0));
                let cl = 1.0 - smoothstep(hw - 0.6, hw + 0.6, abs(dpx));
                col = mix(col, mix(ink, col * 0.5, 0.35), cl * brk * day * 0.8);
            }
            col *= 1.0 + amp * (wash * 1.2 + (brush - 0.2) * 0.9);
            // paper tooth + laid fibres of the page (screen-fixed like the page itself, ~3-20 px @1080)
            let tooth2 = vnoise(px * 0.3 / scale) - 0.5;
            let fibre2 = vnoise(vec2<f32>(px.x * 0.05, px.y * 0.012) / scale) - 0.5;
            let fine2 = vnoise(vec2<f32>(px.x * 0.07 + px.y * 0.02, px.y * 0.55) / scale) - 0.5;
            col *= 1.0 + mix(1.0, 0.6, night) * (0.06 * tooth2 + 0.04 * fibre2 + 0.08 * fine2);
        }
    }

    // ---------------- retina: scotopic shift when night-adapted (strength per level from RENDER2) ----------------
    let eye = s.b.z;
    let y = lum(col);
    let scot = vec3<f32>(0.55, 0.68, 1.0) * y * 1.05;
    col = mix(col, scot, eye * s.e.w * s.b.w);
    col = (col - vec3<f32>(0.18)) * (1.0 - 0.18 * eye * s.b.w * s.g.w) + vec3<f32>(0.18);

    // ---------------- suppression: tunnel vignette + desaturation ----------------
    let sup = s.b.y;
    let cuv = (in.uv - 0.5) * vec2<f32>(fdims.x / fdims.y, 1.0);
    let vig = smoothstep(0.35, 0.95, length(cuv));
    col = mix(col, vec3<f32>(lum(col)), clamp(max(sup * 0.65, s.e.z), 0.0, 1.0));
    col = mix(col, ink, vig * sup * 0.8);

    // ---------------- flash: negative afterimage, then white page + inverted ink ----------------
    let fl = s.b.x;
    let neg = smoothstep(0.08, 0.30, fl) * (1.0 - smoothstep(0.40, 0.75, fl));
    col = mix(col, vec3<f32>(1.0) - col, neg * 0.85);
    // white page only at the very peak, so RENDER2's BD star burst reads during the recovery (RENDER2-7)
    let white = smoothstep(0.75, 0.95, fl);
    col = mix(col, paper * 1.15, white);

    // LIGHT probe: contact black + corner hatch
    if (!sky && dist < 25.0 && foli < 0.5) {
        let cao = contact_ao(ip, wp, normalize(nc), zc, fdims, dims);
        let blk = 1.0 - smoothstep(0.50, 0.56, cao);
        let hh = fract((wp.x + wp.y * 1.3 + wp.z) * 14.0);
        let hw2 = fwidth((wp.x + wp.y * 1.3 + wp.z) * 14.0);
        let hat = (1.0 - smoothstep(0.28, 0.28 + max(hw2, 0.02), hh)) * (1.0 - smoothstep(0.66, 0.72, cao)) * (1.0 - smoothstep(0.35, 0.6, hw2));
        let nearw = 1.0 - smoothstep(18.0, 25.0, dist);
        col = mix(col, ink, max(blk, hat * 0.8) * nearw * 0.95);
    }

    // ---------------- lay the ink last ----------------
    // white-out keeps only the line art (bolder); the negative phase inverts the ink to white; night rim = light line
    var rim_col = mix(paper, s.tint.rgb / max(lum(s.tint.rgb), 0.05) * 0.5, 0.2) * 0.9;
    // RENDER3-4: night ENEMY silhouettes (cel alpha marker 0.17 vs the player's 0.2) get the level's enemy rim hue
    let enemy = step(0.15, cf.a) * (1.0 - step(0.185, cf.a)) * step(0.01, s.h.a);
    rim_col = mix(rim_col, s.h.rgb, enemy);
    let ink_col = mix(mix(ink, rim_col, rim), paper, neg);
    col = mix(col, ink_col, clamp(ink_a * (1.0 + 1.5 * white), 0.0, 1.0));
    return vec4<f32>(max(col, vec3<f32>(0.0)), 1.0);
}
