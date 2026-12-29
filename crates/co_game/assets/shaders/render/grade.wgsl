// RENDER2 — pre-ink "colour script" pass (runs after tonemapping, BEFORE the ink pass).
// Display-referred colours. Keeps ALPHA (the cel band written by cel.wgsl) untouched so the
// ink pass still knows which pixels are in shadow.
//   * sky: per-level gradient (zenith -> horizon), dithered in sRGB steps (no banding)
//   * night: moon disc with a cel-banded halo + ink rim, ROUND stars anchored to the sky
//   * depth + height fog tinted per scene (analytic exponential height fog)
//   * night colour script: designed spotted blacks (shadow band + dark value -> ink),
//     moonlit floor lift tinted per level, light tint on highlights
//   (lamp halos + falling snow are drawn POST-ink in flash.wgsl, so INK2's material-edge lines
//    do not ring them — INK2-2)
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import bevy_render::view::View

@group(0) @binding(0) var screen_texture: texture_2d<f32>;
@group(0) @binding(1) var texture_sampler: sampler;
@group(0) @binding(2) var depth_texture: texture_depth_2d;

struct Grade {
    // rgb zenith colour, a = night (0/1)
    sky_top: vec4<f32>,
    // rgb horizon colour, a = dither amplitude in 8-bit steps
    sky_hor: vec4<f32>,
    // rgb fog colour, a = density (1/m) at the fog base height
    fog: vec4<f32>,
    // x height falloff (1/m), y fog base height (m), z max fog amount, w fog start distance (m)
    fog2: vec4<f32>,
    // xyz direction to the moon (world), w angular radius (rad); w = 0 -> no moon
    moon: vec4<f32>,
    // rgb moon colour, a halo strength
    moon_col: vec4<f32>,
    // x star density 0..1, y star radius px @1800 rows, z brightness, w 0
    stars: vec4<f32>,
    // x snow amount 0..1, y fall speed m/s, z flake px @1800 rows, w wind m/s
    snow: vec4<f32>,
    // x floor lift (display linear), y spotted-black value threshold, z saturation, w gain
    grade: vec4<f32>,
    // rgb shadow tint, a strength
    shadow_tint: vec4<f32>,
    // rgb light tint, a strength
    light_tint: vec4<f32>,
    // x time, y lamp count, z eye adaptation, w ink black level
    misc: vec4<f32>,
    // x flash 0..1, yz burst centre (uv), w ray count
    flash: vec4<f32>,
    paper: vec4<f32>,
    ink: vec4<f32>,
    // xyz lamp world position, w halo radius (m)
    lamps: array<vec4<f32>, 8>,
    // rgb lamp colour (display), a halo intensity
    lamp_cols: array<vec4<f32>, 8>,
    // RENDER3 (G4): x day colour script on, y day shadow-band colour strength, z explicit day sky (3 bands),
    // w night pool cap (display-linear luma, 0 = off)
    look: vec4<f32>,
    // muzzle spill lights: xyz world pos, w pulse 0..1.5
    muzzles: array<vec4<f32>, 4>,
    // rgb spill colour, a radius (m)
    muzzle_col: vec4<f32>,
    // RENDER4 (H6): x night shadow-mass strength, y halo style (1 flat core + one ring), z min rain stroke px @1080,
    // w night: share of the shadow hue the moonlit band keeps, day: key tint
    h6: vec4<f32>,
    // wave 6 seat (gate 6.0): spill colour per muzzle (rgb, a radius m); unread until lane LIGHT uses it
    muzzle_cols: array<vec4<f32>, 4>,
    // wave 6 (F2): ink shadows of bodies under lamps without a shadow map (render/lamps.rs InkShadows). x = pairs
    ink_n: vec4<f32>,
    // per pair: lamp xyz + range | cone axis + cos outer (-2 = all round) | strength, actor, cos inner, 0
    ink_pairs: array<vec4<f32>, 12>,
    // per actor: bounding sphere
    ink_balls: array<vec4<f32>, 2>,
    // per actor: up to 32 capsules (a + radius | b)
    ink_caps: array<vec4<f32>, 128>,
    // wave 6 (I1): drifting decks. x cover 0..1 (0 = none), y decks (1 or 2), zw drift of the low deck (cloud-plane units)
    clouds: vec4<f32>,
    // wave 6 (F2): a = 1: at night keep what was drawn in front of the empty sky (the camera then clears to black); rgb reserved
    clear: vec4<f32>,
    // wave 8 (R1): volumes under a roof, min and max by turns; dry[0].w = how many
    dry: array<vec4<f32>, 12>,
    // wave 8 (P1): x camera inside 0..1, y light a corner loses, z its reach (m), w lean of lamp pools to warm light
    room: vec4<f32>,
    // rgb temperature of the page (luminance 1), a on
    mood: vec4<f32>,
    // rgb direction of the accent's hue, a danger 0..1
    accent: vec4<f32>,
    // x saturation the page loses in alarm, y the accent gains, z searchlights drawn, w reserved
    script: vec4<f32>,
    // wave 8 (P2): x core, y rim stroke, z strokes, w dust
    beam_law: vec4<f32>,
    // per searchlight: lens + length | axis + tan outer | inner share, strength, dwell, seed
    beams: array<vec4<f32>, 12>,
}
@group(0) @binding(3) var<uniform> g: Grade;
@group(0) @binding(4) var<uniform> view: View;

const PI: f32 = 3.14159265;

fn lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn hash22(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(hash21(p), hash21(p + vec2<f32>(17.31, 91.7)));
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2<f32>(1.0, 0.0)), u.x), mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}
fn from_srgb(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

// Triangular-PDF dither of `amp` 8-bit steps, applied in (approx.) sRGB space where the
// swapchain quantises: kills gradient banding without visible noise.
fn dither(c: vec3<f32>, px: vec2<f32>, amp: f32) -> vec3<f32> {
    let n = hash21(px) + hash21(px + vec2<f32>(0.37, 0.71)) - 1.0;
    let s = to_srgb(c) + vec3<f32>(n * amp / 255.0);
    return from_srgb(s);
}

fn ndc_of(uv: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
}

// Cloud decks (I1): flat printed shapes in three tones (belly, body, lit rim) on a virtual plane overhead, so they converge
// to the horizon and never slide on a pan. One warped field read for each deck; nothing is ray-marched.
fn cloud_field(p: vec2<f32>) -> f32 {
    let w = vec2<f32>(vnoise(p * 0.9 + vec2<f32>(5.2, 1.3)), vnoise(p * 0.9 + vec2<f32>(9.7, 8.1))) - vec2<f32>(0.5);
    let q = p + w * 1.4;
    return vnoise(q) * 0.62 + vnoise(q * 2.3 + vec2<f32>(3.1, 7.7)) * 0.26 + vnoise(q * 5.1) * 0.12;
}

fn clouds(sky: vec3<f32>, dir: vec3<f32>, night: bool) -> vec3<f32> {
    var c = sky;
    let fade = smoothstep(0.05, 0.16, dir.y);
    if (g.clouds.x <= 0.0 || fade <= 0.0) { return c; }
    let toward = normalize(g.moon.xyz).xz;
    let base = dir.xz / max(dir.y, 0.05);
    let n = i32(g.clouds.y + 0.5);
    for (var k = 0; k < n; k++) {
        // the high deck first (k = n - 1): smaller shapes, slower
        let hi = f32(n - 1 - k);
        let p = base * (1.1 + 0.9 * hi) + g.clouds.zw * (1.0 - 0.6 * hi) + vec2<f32>(17.0 * hi);
        let f = cloud_field(p);
        let edge = 0.70 - 0.42 * g.clouds.x * (1.0 - 0.35 * hi);
        // one plane step per pixel, so an edge is 1 to 2 px soft at any height
        let aa = clamp(0.0016 / max(dir.y * dir.y, 0.02), 0.002, 0.05);
        let body = smoothstep(edge - aa, edge + aa, f) * fade;
        let belly = smoothstep(edge + 0.10 - aa, edge + 0.10 + aa, f - 0.05 * dot(normalize(base + vec2<f32>(1e-4)), toward));
        let rim = body * (1.0 - smoothstep(edge + 0.028 - aa, edge + 0.028 + aa, f));
        let up = select(vec3<f32>(1.0, 0.98, 0.94), g.moon_col.rgb, night);
        let lift = select(vec3<f32>(0.55, 0.30, 0.85), vec3<f32>(0.10, 0.05, 0.24), night) * (1.0 - 0.35 * hi);
        c = mix(c, mix(sky, up, lift.x), body);
        c = mix(c, mix(sky * 0.86, up, lift.y), belly * body);
        c = mix(c, mix(sky, up, lift.z), rim);
    }
    return c;
}

// Wave 8 (P1): the colour script. One temperature, one accent, moving with danger. The LUMINANCE of every pixel stays, so a man
// keeps his contrast. Mirror: co_core::brush::graded (tested there).
fn mood(c_in: vec3<f32>) -> vec3<f32> {
    let c = clamp(c_in, vec3<f32>(0.0), vec3<f32>(1.0));
    let y = lum(c);
    if (y < 1e-5) { return c_in; }
    let e = c - y;
    let el = length(e);
    let near = smoothstep(0.6, 0.9, dot(e, g.accent.rgb) / max(el, 1e-6)) * smoothstep(0.15, 0.5, el / y);
    let w = c * mix(g.mood.rgb, vec3<f32>(1.0), near);
    let sat = 1.0 + g.accent.a * mix(-g.script.x, g.script.y, near);
    let q = (w * (y / max(lum(w), 1e-6)) - y) * sat;
    let hi = max(q.r, max(q.g, q.b));
    let lo = min(q.r, min(q.g, q.b));
    let k = clamp(min(select(1.0, (1.0 - y) / hi, hi > 1e-6), select(1.0, y / -lo, lo < -1e-6)), 0.0, 1.0);
    return y + q * k;
}

// Wave 8 (P1): 0..1 share of a corner of a room at `p`: near two faces of the volume under a roof. Mirror: RoomLaw::corner_at.
fn corner(p: vec3<f32>) -> f32 {
    // the first volume that holds the place is its room (the one round the lens comes first, `hand.rs`); no other is asked
    for (var i = 0; i < i32(g.dry[0].w); i++) {
        let d = min(p - g.dry[2 * i].xyz, g.dry[2 * i + 1].xyz - p);
        let lo = min(d.x, d.y);
        if (min(lo, d.z) < -0.4) { continue; }
        let mid = max(lo, min(d.z, max(d.x, d.y)));
        // a wall is near one face, a corner near two: most of the page is neither
        if (mid >= 0.25 + g.room.z) { return 0.0; }
        let c = 1.0 - smoothstep(0.25, 0.25 + g.room.z, mid);
        // two flat steps: a printed corner, not a gradient
        return 0.5 * smoothstep(0.28, 0.32, c) + 0.5 * smoothstep(0.76, 0.80, c);
    }
    return 0.0;
}

// Hard band edge with ~1 px AA.
fn band(x: f32, edge: f32, aa: f32) -> f32 {
    return 1.0 - smoothstep(edge - aa, edge + aa, x);
}

// Display-referred soft cap: luminance above 75 % of `cap` compressed so it never exceeds `cap` (hue kept).
// Mirror: render::soft_cap (unit tested).
fn soft_cap(l: f32, cap: f32) -> f32 {
    let k0 = 0.75 * cap;
    if (l <= k0) {
        return l;
    }
    return k0 + (cap - k0) * (1.0 - exp(-(l - k0) / (cap - k0)));
}

// 0..1: how much of the lamp of pair `i` a body keeps from the surface point `wp` (normal `n`). The segment lamp -> point is
// tested against the body's own hit capsules, so the shadow folds over kerbs and walls by itself and is the same body the
// guards reason about. `px` = metres per pixel at the point.
fn ink_shadow(i: i32, wp: vec3<f32>, n: vec3<f32>, px: f32) -> f32 {
    let p0 = g.ink_pairs[i * 3];
    let p1 = g.ink_pairs[i * 3 + 1];
    let p2 = g.ink_pairs[i * 3 + 2];
    let who = i32(p2.y + 0.5);
    let ball = g.ink_balls[who];
    let v = wp - p0.xyz;
    let len = length(v);
    let dir = v / max(len, 1e-3);
    let bc = ball.xyz - p0.xyz;
    let tb = dot(bc, dir);
    // cheap way out for nearly every pixel
    if (len > p0.w || tb < 0.0 || tb - ball.w > len || dot(bc, bc) - tb * tb > ball.w * ball.w || dot(n, dir) > -0.04) {
        return 0.0;
    }
    let cone = select(clamp((dot(dir, p1.xyz) - p1.w) / max(p2.z - p1.w, 1e-3), 0.0, 1.0), 1.0, p1.w < -1.5);
    var cover = 0.0;
    var own = 1e3;
    for (var k = who * 64; k < who * 64 + 64; k += 2) {
        let a = g.ink_caps[k];
        let b = g.ink_caps[k + 1];
        if (a.w <= 0.0) { break; }
        let ab = b.xyz - a.xyz;
        let ll = max(dot(ab, ab), 1e-6);
        // the body itself keeps the light the page gave it
        let h0 = clamp(dot(wp - a.xyz, ab) / ll, 0.0, 1.0);
        own = min(own, length(wp - a.xyz - ab * h0) - a.w);
        // nearest points of the ray and the capsule's axis
        let w0 = a.xyz - p0.xyz;
        let bd = dot(ab, dir);
        let den = max(ll - bd * bd, 1e-6);
        let h = clamp((dot(w0, dir) * bd - dot(w0, ab)) / den, 0.0, 1.0);
        let q = w0 + ab * h;
        let t = clamp(dot(q, dir), 0.0, len);
        let d = length(q - dir * t) - a.w;
        let aa = 0.8 * px * t / max(len, 1e-3) + 1e-4;
        cover = max(cover, 1.0 - smoothstep(-aa, aa, d));
    }
    return cover * p2.x * smoothstep(0.0, 0.25, cone) * step(0.05, own);
}

// ---------------- W7 INK (E4): stars on a cube nailed to the sky. No azimuth, no lens: one continuous field ----------------
const STAR_CELLS: f32 = 96.0;
const STAR_W: f32 = 1.3476;
fn pcg3(p: vec3<u32>) -> vec3<u32> {
    var v = p * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v = v ^ (v >> vec3<u32>(16u));
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return v;
}
// x light 0..1, y seed 0..1. The whole disc lies inside its cell, so the field is 0 on every cell border and cube edge.
// Mirror: lab/co_law/src/ink.rs star_light (tested there).
fn star_field(dir: vec3<f32>, px: vec2<f32>, fdims: vec2<f32>) -> vec2<f32> {
    let a = abs(dir);
    let fx = a.x >= a.y && a.x >= a.z;
    let fy = !fx && a.y >= a.z;
    let m = select(select(dir.z, dir.y, fy), dir.x, fx);
    let uv = select(select(dir.xy, dir.xz, fy), dir.yz, fx) / abs(m);
    let face = select(select(4u, 2u, fy), 0u, fx) + select(0u, 1u, m < 0.0);
    let q = uv * (vec2<f32>(STAR_W) - (STAR_W - 1.0) * abs(uv));
    let cell = clamp(floor((q * 0.5 + 0.5) * STAR_CELLS), vec2<f32>(0.0), vec2<f32>(STAR_CELLS - 1.0));
    let h = pcg3(vec3<u32>(u32(cell.x), u32(cell.y), face));
    let present = f32(h.x & 0xffffu) / 65536.0;
    // 1.34 = just above the largest chance factor of any cell (1.336 at u = v = 0.22): most of the sky leaves here
    if (present > g.stars.x * 1.34) { return vec2<f32>(0.0); }
    let size = f32(h.x >> 16u) / 65536.0;
    let r = g.stars.y * mix(0.55, 1.35, size * size);
    let k = min((r + 1.25) / 13.4, 0.5);
    let o = vec2<f32>(f32(h.y & 0xffffu), f32(h.y >> 16u)) / 65536.0;
    let s = (cell + k + (1.0 - 2.0 * k) * o) * (2.0 / STAR_CELLS) - 1.0;
    let root = sqrt(max(vec2<f32>(STAR_W * STAR_W) - 4.0 * (STAR_W - 1.0) * abs(s), vec2<f32>(0.0)));
    let u = (vec2<f32>(STAR_W) - root) / (2.0 * (STAR_W - 1.0)) * sign(s);
    let inv = inverseSqrt(1.0 + dot(u, u));
    if (present >= g.stars.x * 2.185 * inv * inv * inv / max(root.x * root.y, 1e-3)) { return vec2<f32>(0.0); }
    let e = sign(m);
    let sd = select(select(vec3<f32>(u.x, u.y, e), vec3<f32>(u.x, e, u.y), fy), vec3<f32>(e, u.x, u.y), fx);
    let c = view.clip_from_world * vec4<f32>(sd, 0.0);
    if (c.w <= 1e-3) { return vec2<f32>(0.0); }
    let at = (c.xy / c.w * vec2<f32>(0.5, -0.5) + 0.5) * fdims;
    return vec2<f32>(band(distance(px, at), r * fdims.y / 1800.0, 0.75), f32(h.z & 0xffffu) / 65536.0);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dims_u = textureDimensions(screen_texture);
    let fdims = vec2<f32>(dims_u);
    let px = in.uv * fdims;
    let scale = fdims.y / 1800.0;
    let src = textureSample(screen_texture, texture_sampler, in.uv);
    var col = src.rgb;
    // INK3 R1: foliage pixels carry cel band alpha + 2 (decode here, pass the flag through)
    var src_a = select(src.a, src.a - 2.0, src.a > 1.5);
    let night = g.sky_top.a > 0.5;
    let time = g.misc.x;

    let d = textureLoad(depth_texture, vec2<i32>(px), 0);
    let ndc = ndc_of(in.uv);
    let cam = view.world_position;
    let pn = view.world_from_clip * vec4<f32>(ndc, 1.0, 1.0);
    let dir = normalize(pn.xyz / pn.w - cam);
    // focal length in px (vertical): px per radian near the centre
    let focal = view.clip_from_view[1][1] * fdims.y * 0.5;
    let fwd = -normalize(view.world_from_view[2].xyz);
    let sky = d <= 1e-7;

    var vdepth = 1e6;
    var dist = 1e6;
    var wp = cam + dir * 1e6;
    if (!sky) {
        let p = view.world_from_clip * vec4<f32>(ndc, d, 1.0);
        wp = p.xyz / p.w;
        dist = length(wp - cam);
        vdepth = dot(wp - cam, fwd);
    }

    // geometric normal of the visible surface (for the ink shadows); outside any branch, as WGSL derivatives demand
    let gn = normalize(cross(dpdy(wp), dpdx(wp)) + vec3<f32>(0.0, 1e-9, 0.0));
    var out_a = src.a;

    if (sky) {
        // ---------------- sky gradient ----------------
        let el = dir.y;
        let k = pow(smoothstep(-0.04, 0.75, el), 0.75);
        var skyc: vec3<f32>;
        if (night) {
            skyc = mix(g.sky_hor.rgb, g.sky_top.rgb, k);
        } else if (g.look.z > 0.5) {
            // G4 day sky (M3/M6): explicit horizon/zenith colours in 3 flat BD bands with a soft 1-2 px edge
            let ko = smoothstep(-0.02, 0.38, el);
            let kb = clamp(ko * 2.999, 0.0, 2.999);
            let e = fract(kb);
            let aa = 0.04;
            let step_k = (floor(kb) + smoothstep(1.0 - aa, 1.0, e)) / 2.0;
            skyc = mix(g.sky_hor.rgb, g.sky_top.rgb, clamp(step_k, 0.0, 1.0));
        } else {
            // day: the level's clear colour at the horizon, deeper towards the zenith
            skyc = mix(col, col * g.sky_top.rgb, k);
        }
        if (night) {
            // ---------------- round stars, fixed in the sky (W7 INK E4) ----------------
            let sf = star_field(dir, px, fdims);
            let tw = 0.8 + 0.2 * sin(time * (1.5 + 3.0 * sf.y) + sf.y * 40.0);
            let st = sf.x * g.stars.z * tw * smoothstep(0.03, 0.15, el);
            skyc = mix(skyc, vec3<f32>(1.0, 0.98, 0.9), clamp(st, 0.0, 1.0));
        }
        if (g.moon.w > 0.0) {
            // ---------------- moon disc + cel-banded halo + ink rim ----------------
            let ang = acos(clamp(dot(dir, normalize(g.moon.xyz)), -1.0, 1.0));
            let r = g.moon.w;
            let aa = 1.0 / focal;
            let halo = 0.55 * band(ang, r * 2.0, aa * 2.0) + 0.45 * band(ang, r * 3.4, aa * 2.0);
            skyc = mix(skyc, mix(skyc, g.moon_col.rgb, 0.5), clamp(halo * g.moon_col.a, 0.0, 1.0));
            let disc = band(ang, r, aa);
            // mottled maria: two-tone flat shapes (value noise on the disc's tangent plane)
            let m = normalize(g.moon.xyz);
            let tx = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), m));
            let ty = cross(m, tx);
            let uvm = vec2<f32>(dot(dir, tx), dot(dir, ty)) / max(r, 1e-4);
            let maria = step(0.62, vnoise(uvm * 2.3 + vec2<f32>(3.0, 1.0)));
            let mc = mix(g.moon_col.rgb, g.moon_col.rgb * vec3<f32>(0.78, 0.80, 0.86), maria);
            skyc = mix(skyc, mc, disc);
            let rim = band(abs(ang - r), aa * 1.3 * scale, aa);
            skyc = mix(skyc, g.ink.rgb, rim * 0.85);
        }
        skyc = clouds(skyc, dir, night);
        // eye adaptation: the night sky brightens a little as the eye adapts
        if (night) {
            skyc *= mix(0.75, 1.0, g.misc.z);
            // G4: the moon disc obeys the same cap as the lamp pools (cream, never paper white)
            if (g.look.w > 0.0) {
                let Ls = lum(skyc);
                if (Ls > 0.0) {
                    skyc = skyc * (soft_cap(Ls, g.look.w) / Ls);
                }
            }
        }
        // F2 / C2: the painted night sky replaced everything without depth, so a lamp cone stopped at the skyline and gun smoke
        // vanished above it. A puff (alpha 0.97) keeps its own print; a beam is added, as it was over the walls.
        if (night && g.clear.a > 0.5) {
            let puff = step(0.955, src_a) * (1.0 - step(0.985, src_a));
            // the faint veil of the camera's bloom is not a drawing: it would lift the whole sky
            let beam = src.rgb * smoothstep(0.004, 0.007, max(src.r, max(src.g, src.b)));
            skyc = mix(skyc + beam * g.grade.w, src.rgb * g.grade.w, puff);
        }
        col = skyc;
    } else {
        // ---------------- night colour script (scene pixels) ----------------
        // H6: shadow-mass weight kept for the fog below (dark masses take less haze: no milky floor)
        var sm_fog = 0.0;
        // ---------------- ink shadows of bodies (F2): the lit band drops to the shadow band, before grade and ink ----------------
        let pairs = i32(g.ink_n.x + 0.5);
        if (pairs > 0) {
            var s = 0.0;
            let nn = select(-gn, gn, dot(gn, cam - wp) > 0.0);
            for (var i = 0; i < pairs; i++) {
                s = max(s, ink_shadow(i, wp, nn, vdepth / focal));
            }
            // only what is lit can lose light; the figure's own marker (0.17 / 0.20) stays
            s *= smoothstep(0.50, 0.66, src_a);
            col *= 1.0 - 0.80 * s;
            src_a = mix(src_a, min(src_a, 0.475), step(0.35, s));
            out_a = src_a + select(0.0, 2.0, src.a > 1.5);
        }
        if (night) {
            let shade = clamp((src_a - 0.25) / 0.75, 0.0, 1.0);
            let L = lum(col);
            // spotted blacks: shadow/deep cel band AND a dark value -> flat ink mass
            let blk = (1.0 - smoothstep(g.grade.y * 0.6, g.grade.y, L)) * (1.0 - smoothstep(0.36, 0.46, shade));
            // moonlit floor: lift the darks toward the level's shadow colour, except the night
            // character silhouettes (cel.wgsl marks them with alpha 0.2: kept as designed dark masses)
            let tint_n = g.shadow_tint.rgb / max(lum(g.shadow_tint.rgb), 0.02);
            let sil = step(0.15, src_a) * (1.0 - step(0.24, src_a));
            // lift falls off with height: the ground (where figures stand) glows with the city/fog
            // light, facades and roofs stay night-dark so lit windows/neon pop
            let hfall = mix(0.3, 1.0, exp(-max(wp.y - 0.3, 0.0) / 2.5));
            // H6 shadow masses (J25 #7 milky night, J25 #2 M5 no shadows): pixels NOT in the moonlit/lamp-lit band
            // (moon shadow, unlit faces, interiors: cel band < lit) keep most of their value instead of the floor lift
            // and sink by up to 55 %; the lift stays on the moonlit band, so shadows read as dark shapes on lit ground
            let sm = clamp(g.h6.x, 0.0, 1.0) * (1.0 - smoothstep(0.7, 0.9, shade)) * (1.0 - sil);
            sm_fog = sm;
            let lw = (1.0 - smoothstep(0.05, 0.3, L)) * (1.0 - sil) * hfall * (1.0 - 0.85 * sm);
            let lifted = col * mix(g.grade.w, 1.0, sil) * (1.0 - 0.55 * sm) + tint_n * g.grade.x * lw;
            // highlights lean to the light tint (lamp colour of the level)
            let hl = smoothstep(0.25, 0.8, L) * g.light_tint.a;
            var c2 = mix(lifted, lifted * g.light_tint.rgb / max(lum(g.light_tint.rgb), 0.05), hl);
            // shadow hue (H6: with shadow masses on, only on the unlit bands — a dim sodium pool keeps its amber)
            let sh = (1.0 - smoothstep(0.02, 0.2, L)) * g.shadow_tint.a
                * mix(1.0, max(1.0 - smoothstep(0.7, 0.9, shade), g.h6.w), step(0.001, g.h6.x));
            c2 = mix(c2, g.shadow_tint.rgb * max(lum(c2), 0.0) / max(lum(g.shadow_tint.rgb), 0.05), sh);
            // saturation
            c2 = mix(vec3<f32>(lum(c2)), c2, g.grade.z);
            // H6: the darkest shadow-mass values become flat ink (a hard, AA'd value cut: spotted blacks, not a ramp)
            let L2 = lum(c2);
            let blk2 = step(0.5, sm) * (1.0 - smoothstep(0.0105, 0.0135, L2));
            col = mix(c2, g.ink.rgb * g.misc.w, max(blk, blk2));
            // debug (CO_RENDER_BAND_DEBUG=1 + CO_RENDER_MODE=4): r = cel band shade^2, g = shadow-mass weight, b = 0
            if (g.look.y < 0.0) {
                col = vec3<f32>(shade * shade, sm * sm, 0.0);
            }
            // G4: lamp pools / moonlit snow capped below paper white (~luma 200), hue kept
            if (g.look.w > 0.0) {
                let Lc = lum(col);
                if (Lc > 0.0) {
                    col = col * (soft_cap(Lc, g.look.w) / Lc);
                }
            }
        } else if (g.look.x > 0.5) {
            // ---------------- G4 day colour script (M3 / M6 / M7 / M9) ----------------
            let shade = clamp((src_a - 0.25) / 0.75, 0.0, 1.0);
            let L = lum(col);
            // exposure gain + darks lifted toward the level's shadow hue (no black-on-black aplats)
            let tint_n = g.shadow_tint.rgb / max(lum(g.shadow_tint.rgb), 0.02);
            let lw = 1.0 - smoothstep(0.02, 0.25, L);
            var c2 = col * g.grade.w + tint_n * g.grade.x * lw;
            // shadow-band colour: the cel shadow/mid bands (cast shadows included) MULTIPLIED by the band colour
            // (hue REPLACED by the band colour at the same value x0.9 — a multiply cannot turn yellow sand blue)
            // H6/H8: strongly saturated pixels (enemy-hue fills, neon signs, flags) keep their own hue under the band
            // colours — a hue replace would turn the H8 enemy fill violet (M3) or gold (M9)
            let mxc = max(c2.r, max(c2.g, c2.b));
            let satc = (mxc - min(c2.r, min(c2.g, c2.b))) / max(mxc, 1e-4);
            let keep = 1.0 - smoothstep(0.80, 0.92, satc);
            let sb = (1.0 - smoothstep(0.62, 0.8, shade)) * max(g.look.y, 0.0) * keep;
            c2 = mix(c2, tint_n * lum(c2) * 0.9, sb);
            // highlights lean to the hour's light colour
            let hl = smoothstep(0.3, 0.85, lum(c2)) * g.light_tint.a;
            c2 = mix(c2, c2 * g.light_tint.rgb / max(lum(g.light_tint.rgb), 0.05), hl);
            // H6 (M9 "Golden", J22 #4): the LIT band takes the key light's hue at its own value (hue replace, h6.w) —
            // gold-lit planes over the blue-teal shadow band
            let kt = smoothstep(0.8, 0.95, shade) * clamp(g.h6.w, 0.0, 1.0) * keep;
            c2 = mix(c2, g.light_tint.rgb / max(lum(g.light_tint.rgb), 0.05) * lum(c2), kt);
            col = mix(vec3<f32>(lum(c2)), c2, g.grade.z);
            if (g.look.y < 0.0) {
                col = vec3<f32>(shade * shade);
            }
            if (g.look.w > 0.0) {
                let Lc = lum(col);
                if (Lc > 0.0) {
                    col = col * (soft_cap(Lc, g.look.w) / Lc);
                }
            }
        }
        // ---------------- wave 8 (P1): inside, corners go dark and hatched, lamp pools lean to warm light ----------------
        if (g.room.x > 0.01) {
            let fig = step(0.15, src_a) * (1.0 - step(0.24, src_a));
            let c = corner(wp) * (1.0 - fig);
            if (c > 0.0) {
                col *= 1.0 - g.room.y * c;
                // the ink pass hatches by the band: a corner counts as a quarter tone darker
                if (src_a > 0.24) { out_a -= min(0.08 * c * g.room.x, src_a - 0.25); }
            }
            if (src_a > 0.92) {
                let pool = smoothstep(0.92, 0.98, src_a) * smoothstep(0.12, 0.35, lum(col)) * g.room.w;
                let warm = col * vec3<f32>(1.25, 0.98, 0.55);
                col = mix(col, warm * (lum(col) / max(lum(warm), 1e-5)), pool);
            }
        }
        // ---------------- muzzle spill (screen-space light of each flash, day and night) ----------------
        for (var i = 0; i < 4; i++) {
            let m = g.muzzles[i];
            if (m.w > 0.0) {
                let mc = g.muzzle_cols[i];
                let to = m.xyz - wp;
                let dm = length(to);
                let f = 1.0 - smoothstep(0.0, mc.a, dm);
                let k2 = f * f * m.w;
                if (night) {
                    // C1: the weapon's hue REPLACES the page's (blue ambient + yellow light printed violet-grey), in two flat
                    // steps with a hard edge; only on surfaces that face the muzzle, never on the figures' dark mass
                    let facing = step(0.0, dot(select(-gn, gn, dot(gn, cam - wp) > 0.0), to));
                    let st = (0.45 * smoothstep(0.045, 0.06, k2) + 0.55 * smoothstep(0.26, 0.29, k2)) * facing;
                    let fig = step(0.15, src_a) * (1.0 - step(0.24, src_a));
                    let hue = mc.rgb / max(lum(mc.rgb), 0.05);
                    let L = lum(col);
                    let v = min(L * (1.0 + 1.2 * st) + 0.10 * st, max(L, 0.85 * max(g.look.w, 0.4)));
                    col = mix(col, hue * v, 0.88 * st * (1.0 - fig));
                } else {
                    col += (col * 1.6 + vec3<f32>(0.02)) * mc.rgb * k2;
                }
            }
        }
        // ---------------- depth + height fog (analytic) ----------------
        if (g.fog.a > 0.0) {
            let a = g.fog.a;
            let b = max(g.fog2.x, 1e-4);
            let h0 = cam.y - g.fog2.y;
            let rd = (wp - cam) / max(dist, 1e-4);
            let l = max(dist - g.fog2.w, 0.0);
            var fa = a * exp(-h0 * b) * l;
            if (abs(rd.y) > 1e-3) {
                fa = a / b * exp(-h0 * b) * (1.0 - exp(-rd.y * l * b)) / rd.y;
            }
            let f = clamp(1.0 - exp(-max(fa, 0.0)), 0.0, g.fog2.z) * (1.0 - 0.6 * sm_fog);
            col = mix(col, g.fog.rgb, f);
        }
    }

    if (g.mood.a > 0.5) { col = mood(col); }
    col = dither(col, px, g.sky_hor.a);
    return vec4<f32>(col, out_a);
}
