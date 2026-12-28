// RENDER2 — post-ink overlay pass (runs AFTER the ink pass; skipped when there is nothing to draw):
//   * lamp halos: cel-banded screen-space glow (3 flat rings) around the 8 nearest lamps (cheap stand-in
//     for the volumetric ray-march), dimmed when the lamp is hidden or the pixel is in front of it
//   * falling snow (M1): 3 parallax layers of round flakes, depth-tested, stable under camera rotation
//   * BD white-out burst with ink rays while flash > 0.
// The ink pass already turns the page white with bold line art at the flash peak; this pass
// adds the drawn flash: a jagged white star burst that floods the frame at the peak and shrinks
// as the eye recovers, plus thin tapered ink rays radiating from the burst centre.
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import bevy_render::view::View

@group(0) @binding(0) var screen_texture: texture_2d<f32>;
@group(0) @binding(1) var texture_sampler: sampler;
@group(0) @binding(2) var depth_texture: texture_depth_2d;

struct Grade {
    sky_top: vec4<f32>,
    sky_hor: vec4<f32>,
    fog: vec4<f32>,
    fog2: vec4<f32>,
    moon: vec4<f32>,
    moon_col: vec4<f32>,
    stars: vec4<f32>,
    snow: vec4<f32>,
    grade: vec4<f32>,
    shadow_tint: vec4<f32>,
    light_tint: vec4<f32>,
    misc: vec4<f32>,
    flash: vec4<f32>,
    paper: vec4<f32>,
    ink: vec4<f32>,
    lamps: array<vec4<f32>, 8>,
    lamp_cols: array<vec4<f32>, 8>,
    // RENDER3 (G4) — layout mirror of grade.wgsl (unused here)
    look: vec4<f32>,
    muzzles: array<vec4<f32>, 4>,
    muzzle_col: vec4<f32>,
    // RENDER4 (H6): x shadow mass (grade), y halo style (1 = flat core + one ring), z min rain stroke px @1080
    h6: vec4<f32>,
    // wave 6 seat (gate 6.0): spill colour per muzzle (rgb, a radius m); unread until lane LIGHT uses it
    muzzle_cols: array<vec4<f32>, 4>,
}
@group(0) @binding(3) var<uniform> g: Grade;
@group(0) @binding(4) var<uniform> view: View;

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn hash22(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(hash21(p), hash21(p + vec2<f32>(17.31, 91.7)));
}

fn ndc_of(uv: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
}

fn band(x: f32, edge: f32, aa: f32) -> f32 {
    return 1.0 - smoothstep(edge - aa, edge + aa, x);
}

const TAU: f32 = 6.2831853;

// Mirror of grade.wgsl / render::soft_cap.
fn soft_cap(l: f32, cap: f32) -> f32 {
    let k0 = 0.75 * cap;
    if (l <= k0) {
        return l;
    }
    return k0 + (cap - k0) * (1.0 - exp(-(l - k0) / (cap - k0)));
}

fn hash11(x: f32) -> f32 {
    return fract(sin(x * 127.1 + 311.7) * 43758.5453);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dims_u = textureDimensions(screen_texture);
    let fdims = vec2<f32>(dims_u);
    let px = in.uv * fdims;
    let scale = fdims.y / 1800.0;
    let time = g.misc.x;
    let d = textureLoad(depth_texture, vec2<i32>(px), 0);
    let ndc = ndc_of(in.uv);
    let cam = view.world_position;
    let focal = view.clip_from_view[1][1] * fdims.y * 0.5;
    let fwd = -normalize(view.world_from_view[2].xyz);
    var vdepth = 1e6;
    if (d > 1e-7) {
        let p = view.world_from_clip * vec4<f32>(ndc, d, 1.0);
        vdepth = dot(p.xyz / p.w - cam, fwd);
    }
    var col0 = textureSample(screen_texture, texture_sampler, in.uv);
    var col = col0.rgb;
    // ---------------- lamp halos (cel-banded glow in the air) ----------------
    let n = i32(g.misc.y + 0.5);
    for (var i = 0; i < 8; i++) {
        if (i >= n) { break; }
        let lp = g.lamps[i];
        let c = view.clip_from_world * vec4<f32>(lp.xyz, 1.0);
        if (c.w <= 0.2) { continue; }
        let suv = vec2<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5);
        let rpx = lp.w * focal / c.w;
        let dpx = length((in.uv - suv) * fdims);
        if (dpx > rpx * 1.05) { continue; }
        let x = dpx / max(rpx, 1.0);
        let aa = 1.0 / max(rpx, 1.0);
        var gl = 0.30 * band(x, 1.0, aa) + 0.30 * band(x, 0.55, aa) + 0.40 * band(x, 0.22, aa);
        // pixel in front of the lamp: no glow on it
        let front = smoothstep(c.w - lp.w * 0.3, c.w - lp.w * 1.2, vdepth);
        var vis = 1.0 - 0.9 * front;
        // lamp core hidden behind a wall: weak glow only
        let sp = clamp(vec2<i32>(suv * fdims), vec2<i32>(0), vec2<i32>(dims_u) - vec2<i32>(1));
        let dl = textureLoad(depth_texture, sp, 0);
        if (dl > 1e-7) {
            let pl = view.world_from_clip * vec4<f32>(ndc_of(suv), dl, 1.0);
            let ld = dot(pl.xyz / pl.w - cam, fwd);
            if (ld < c.w - 0.6) { vis *= 0.25; }
        }
        if (g.h6.y > 0.5) {
            // H6 (J22 #3 banded radial glow, J25 #5 translucent bokeh circles): a PRINTED lamp glow — a flat core disc
            // and one flat ring, drawn as a LIGHTEN of a fixed colour level (a flat shape, not a translucent wash over
            // the scene: pixels already brighter keep their value)
            let lc = g.lamp_cols[i].rgb * g.lamp_cols[i].a;
            let core = band(x, 0.34, aa) * vis;
            let ring = band(x, 0.62, aa) * (1.0 - band(x, 0.34, aa)) * vis;
            col = mix(col, max(col, lc * 2.2), core);
            col = mix(col, max(col, lc * 0.9), ring);
        } else {
            col += g.lamp_cols[i].rgb * g.lamp_cols[i].a * gl * vis;
        }
    }
    // G4: halos never push a pixel past the night cap (only pixels the halos brightened are touched)
    if (g.look.w > 0.0) {
        let Lh = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
        let L0 = dot(col0.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
        if (Lh > L0 + 1e-4 && Lh > 0.0) {
            col = col * (max(soft_cap(Lh, g.look.w), min(L0, Lh)) / Lh);
        }
    }

    // ---------------- falling snow (3 parallax layers, depth-tested) ----------------
    if (g.snow.x > 0.0) {
        let yaw = atan2(fwd.x, fwd.z);
        let pitch = asin(clamp(fwd.y, -1.0, 1.0));
        for (var l = 0; l < 3; l++) {
            let fl = f32(l);
            let ld = 2.5 * pow(2.6, fl);
            if (vdepth < ld) { continue; }
            let size = g.snow.z * scale * (1.7 - 0.5 * fl);
            let cellpx = size * 11.0;
            let fall = g.snow.y * focal / ld;
            let wind = g.snow.w * focal / ld;
            let off = vec2<f32>(-yaw * focal + time * wind, pitch * focal - time * fall);
            let q = (px + off + vec2<f32>(fl * 131.0, fl * 57.0)) / cellpx;
            let cell = floor(q);
            let h = hash22(cell + vec2<f32>(fl * 11.0, 0.0));
            let sway = sin(time * 1.3 + h.x * 6.28) * 0.18;
            let o = vec2<f32>(0.2 + 0.6 * h.x + sway, 0.2 + 0.6 * h.y);
            let dpx = length(fract(q) - o) * cellpx;
            let present = step(hash21(cell + vec2<f32>(3.7, fl)), g.snow.x * 0.55);
            let flake = band(dpx, size * 0.5, 0.8) * present;
            col = mix(col, vec3<f32>(0.92, 0.95, 1.0), flake * (0.95 - 0.2 * fl));
        }
    }

    // ---------------- falling rain (2 parallax layers of slanted streaks, depth-tested) ----------------
    if (g.stars.w > 0.0) {
        let yaw = atan2(fwd.x, fwd.z);
        let pitch = asin(clamp(fwd.y, -1.0, 1.0));
        for (var l = 0; l < 2; l++) {
            let fl = f32(l);
            let ld = 3.0 * pow(3.0, fl);
            if (vdepth < ld) { continue; }
            let cell = vec2<f32>(46.0, 110.0) * scale * (1.0 - 0.35 * fl);
            let fall = 9.0 * focal / ld;
            let off = vec2<f32>(-yaw * focal + time * fall * 0.18, pitch * focal - time * fall);
            // slant: streaks lean with the wind (shear x by y)
            let p = px + off + vec2<f32>(fl * 77.0, fl * 41.0);
            let ps = vec2<f32>(p.x - p.y * 0.18, p.y);
            let q = ps / cell;
            let c = floor(q);
            let h = hash22(c + vec2<f32>(fl * 13.0, 5.0));
            let f = fract(q) - vec2<f32>(0.2 + 0.6 * h.x, 0.5);
            let len = 0.18 + 0.3 * h.y;
            let dx = abs(f.x) * cell.x;
            let along = 1.0 - smoothstep(len - 0.05, len, abs(f.y));
            let present = step(hash21(c + vec2<f32>(9.1, fl)), g.stars.w * 0.35);
            // H6 AA: the streak core never goes sub-pixel (1080p: 0.3 px cores aliased into broken dashes, J25 M7_J9);
            // a min half-width of h6.z/2 px plus a 1 px ramp, thinner strokes fade instead of stair-stepping
            let r_in = max(0.5 * scale, 0.5 * g.h6.z * fdims.y / 1080.0);
            let streak = (1.0 - smoothstep(r_in, r_in + max(0.8 * scale, 1.0), dx)) * along * present
                * clamp(1.3 * scale / max(r_in + 0.4, 1e-3), 0.35, 1.0);
            col = mix(col, vec3<f32>(0.80, 0.86, 0.95), streak * (0.40 - 0.15 * fl) * (0.6 + 0.4 * h.x));
        }
    }

    let dims = fdims;
    let src = vec4<f32>(col, col0.a);
    let fl = clamp(g.flash.x, 0.0, 1.0);
    let aspect = dims.x / dims.y;
    let v = (in.uv - g.flash.yz) * vec2<f32>(aspect, 1.0);
    let r = length(v);
    let ang = atan2(v.y, v.x) / TAU + 0.5; // 0..1
    let aa = 1.5 / dims.y;

    // ---- jagged star burst (16 spikes of random length), radius grows with the flash ----
    let ns = 16.0;
    let a = ang * ns;
    let i = floor(a);
    let tri = 1.0 - abs(fract(a) - 0.5) * 2.0; // 0 at spike valleys, 1 at tips
    let len = mix(0.75, 1.25, hash11(i + g.flash.w));
    let grow = smoothstep(0.45, 1.0, fl);
    let base = mix(0.05, 1.45, grow);
    let rr = base * (0.62 + 0.38 * tri * len);
    let burst = (1.0 - smoothstep(rr - aa, rr + aa, r)) * smoothstep(0.3, 0.45, fl);
    col = mix(src.rgb, g.paper.rgb * 1.08, burst);

    // ---- ink rays: thin tapered radial strokes, outside a clear centre ----
    let nr = max(g.flash.w, 8.0);
    let b = ang * nr;
    let j = floor(b);
    let present = step(0.35, hash11(j * 3.1 + 7.0));
    let r0 = mix(0.22, 0.35, hash11(j * 1.7 + 2.0));
    // stroke half-width in px, tapering to a point toward the centre
    let wpx = (1.0 + 4.5 * smoothstep(r0, 1.1, r)) * dims.y / 1800.0;
    let dpx = abs(fract(b) - 0.5) / nr * TAU * r * dims.y;
    let stroke = (1.0 - smoothstep(wpx - 0.75, wpx + 0.75, dpx)) * smoothstep(r0, r0 + 0.05, r) * present;
    let ray_a = stroke * smoothstep(0.45, 0.75, fl) * 0.9;
    col = mix(col, g.ink.rgb, ray_a);
    return vec4<f32>(col, src.a);
}
