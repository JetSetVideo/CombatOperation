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

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dims_u = textureDimensions(screen_texture);
    let fdims = vec2<f32>(dims_u);
    let px = in.uv * fdims;
    let scale = fdims.y / 1800.0;
    let src = textureSample(screen_texture, texture_sampler, in.uv);
    var col = src.rgb;
    // INK3 R1: foliage pixels carry cel band alpha + 2 (decode here, pass the flag through)
    let src_a = select(src.a, src.a - 2.0, src.a > 1.5);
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
            // ---------------- round stars, fixed in the sky ----------------
            let az = atan2(dir.x, dir.z);
            let ce = max(cos(asin(clamp(el, -1.0, 1.0))), 0.2);
            let cellpx = 26.0 * scale;
            let q = vec2<f32>(az * ce, asin(clamp(el, -1.0, 1.0))) * focal / cellpx;
            let cell = floor(q);
            let o = hash22(cell) * 0.7 + 0.15;
            let present = step(hash21(cell + vec2<f32>(7.1, 3.3)), g.stars.x);
            let rpx = g.stars.y * scale * mix(0.55, 1.35, hash21(cell + vec2<f32>(2.0, 9.0)));
            let dpx = length(fract(q) - o) * cellpx;
            let disc = band(dpx, rpx, 0.75);
            let tw = 0.8 + 0.2 * sin(time * (1.5 + 3.0 * hash21(cell)) + hash21(cell) * 40.0);
            let st = disc * present * g.stars.z * tw * smoothstep(0.03, 0.15, el);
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
        col = skyc;
    } else {
        // ---------------- night colour script (scene pixels) ----------------
        // H6: shadow-mass weight kept for the fog below (dark masses take less haze: no milky floor)
        var sm_fog = 0.0;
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
        // ---------------- G4 muzzle spill (screen-space warm light, day and night) ----------------
        for (var i = 0; i < 4; i++) {
            let m = g.muzzles[i];
            if (m.w > 0.0) {
                let dm = distance(wp, m.xyz);
                let f = 1.0 - smoothstep(0.0, g.muzzle_col.a, dm);
                let k2 = f * f * m.w;
                col += (col * 1.6 + vec3<f32>(0.02)) * g.muzzle_col.rgb * k2;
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

    col = dither(col, px, g.sky_hor.a);
    return vec4<f32>(col, src.a);
}
