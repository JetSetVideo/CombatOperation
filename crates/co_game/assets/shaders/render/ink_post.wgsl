// RENDER lane — full-screen "ink & tones" pass, runs after tonemapping.
// Screen-space only: ink outlines from a Sobel on the depth + normal prepass,
// halftone dots in mid shadows, cross-hatching in deep shadows, paper grain +
// colour bleed, palette tint, retina (scotopic) shift, suppression vignette,
// flash white-out with inverted ink, thermal heat ramp, night-vision.
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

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
    // x night sky luminance (pre-tonemap, exposure applied), y exposure ratio vs base EV, z desaturation
    e: vec4<f32>,
}
@group(0) @binding(4) var<uniform> s: InkSettings;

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

// Linear view depth from Bevy's reverse-Z infinite projection; sky -> far.
fn lin_depth(ip: vec2<i32>, dims: vec2<i32>) -> f32 {
    let q = clamp(ip, vec2<i32>(0), dims - vec2<i32>(1));
    let d = textureLoad(depth_texture, q, 0);
    return s.a.y / max(d, s.a.y / 800.0);
}

fn nrm(ip: vec2<i32>, dims: vec2<i32>) -> vec3<f32> {
    let q = clamp(ip, vec2<i32>(0), dims - vec2<i32>(1));
    return textureLoad(normal_texture, q, 0).xyz * 2.0 - 1.0;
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
    // cel band written by cel.wgsl in alpha: 1 lit, 0.55 mid, 0.30 shadow, 0.08 deep
    let shade = clamp((src.a - 0.25) / 0.75, 0.0, 1.0);
    let mode = i32(s.a.z + 0.5);
    if (mode == 4) {
        return vec4<f32>(col, 1.0);
    }
    let time = s.a.x;

    // ---------------- ink outlines (Sobel on depth + normals) ----------------
    let zc = lin_depth(ip, dims);
    // brush wobble: line "boil" at a few fps + a slow spatial wander
    let boil = floor(time * s.d.w);
    let wob = vec2<f32>(vnoise(px * 0.035 + boil * 7.13), vnoise(px * 0.035 + 31.7 + boil * 3.71)) - 0.5;
    // thickness: thicker close up, thinner far away
    let thick = s.a.w * scale * clamp(1.6 - zc / 40.0, 0.55, 1.6);
    let r = max(thick, 1.0);
    let o = px + wob * 2.6 * scale;
    let ri = i32(round(r));
    let oi = vec2<i32>(o);
    let dx = vec2<i32>(ri, 0);
    let dy = vec2<i32>(0, ri);
    // Perf: 4-tap cross Sobel (central differences at radius r) on depth and
    // normals = 8 loads instead of 16 (measured ~2x cheaper at 3200x1800).
    let zl = lin_depth(oi - dx, dims);
    let zr = lin_depth(oi + dx, dims);
    let zu = lin_depth(oi - dy, dims);
    let zd = lin_depth(oi + dy, dims);
    // second difference catches creases, first difference catches silhouettes
    let gz = (max(abs(zr - zl), abs(zd - zu)) * 0.5 + max(abs(zl + zr - 2.0 * zc), abs(zu + zd - 2.0 * zc))) / max(zc, 0.05);
    let nc = nrm(ip, dims);
    // grazing surfaces have large depth gradients by nature: raise the threshold there
    let facing = abs(dot(nc, s.d.xyz));
    let zthr = mix(0.5, 0.12, facing);
    let edge_z = smoothstep(zthr, zthr * 1.8, gz);
    let nl = nrm(oi - dx, dims);
    let nr = nrm(oi + dx, dims);
    let nu = nrm(oi - dy, dims);
    let nd = nrm(oi + dy, dims);
    let gn = length(nr - nl) + length(nd - nu);
    let edge_n = smoothstep(0.55, 0.95, gn);
    // brush pressure varies along the stroke; lines fade a little with distance
    let pressure = mix(0.6, 1.0, wob.x + 0.5);
    var ink_a = max(edge_z, edge_n) * pressure * mix(1.0, 0.45, smoothstep(60.0, 220.0, zc));
    // thicker, harsher lines under suppression
    ink_a = min(1.0, ink_a * (1.0 + 0.6 * s.b.y));

    // ---------------- thermal + night vision replace the colour model ----------------
    let sky = zc > 700.0;
    if (s.c.x > 0.5) {
        var h = lum(col);
        if (sky) { h = 0.03; }
        var th = heat_ramp(h * 1.25);
        let g = hash21(px + fract(time) * 913.0) - 0.5;
        th += vec3<f32>(g * 0.05);
        th = mix(th, th * 0.35, ink_a * 0.6);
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

    // ---------------- night sky (clear colour is the day paper) ----------------
    if (sky && s.b.w > 0.5) {
        let k = s.e.x * mix(1.3, 0.7, in.uv.y);
        let skyc = vec3<f32>(0.32, 0.45, 1.0) * k;
        col = skyc / (1.0 + skyc);
        // a few ink-dot stars, visible once the eye is adapted
        let cellp = floor(px / (14.0 * scale));
        let st = step(0.996, hash21(cellp)) * s.b.z;
        col += vec3<f32>(st * 0.35);
    }

    // ---------------- tones (perceptual luminance) ----------------
    // tone value = max channel (HSV value), so saturated lit reds/blues are not
    // mistaken for shadow; sqrt ~ perceptual.
    let L = sqrt(clamp(max(col.r, max(col.g, col.b)), 0.0, 1.0));
    let paper = s.paper.rgb;
    let ink = s.ink.rgb;
    let do_half = mode == 0 || mode == 2;
    let do_hatch = mode == 0 || mode == 3;
    let do_paper = mode == 0;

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

    if (do_half) {
        // 45-degree dot screen, dot radius grows with darkness, mid-shadow band only
        let cell = s.c.z * scale;
        let rot = mat2x2<f32>(0.7071, -0.7071, 0.7071, 0.7071);
        let q = rot * px / cell;
        let f = fract(q) - 0.5;
        // mid band (shade ~0.55) gets dots; dot size grows as the band and value darken
        let dark = clamp((1.0 - shade) * 1.1 + (0.6 - L) * 0.5, 0.15, 1.0);
        let band = smoothstep(0.40, 0.46, shade) * (1.0 - smoothstep(0.80, 0.86, shade));
        let rad = sqrt(dark) * 0.48;
        let dd = length(f);
        let aa = fwidth(dd) * 0.9 + 0.01;
        let dotm = (1.0 - smoothstep(rad - aa, rad + aa, dd)) * band;
        col = mix(col, col * 0.52, dotm);
    }

    if (do_hatch) {
        // cross-hatching on shadow bands (from alpha) and on very dark values
        let sp = 7.0 * scale;
        let jit = (vnoise(px * 0.02 + boil * 1.3) - 0.5) * 2.0 * scale;
        let h1 = abs(fract((px.x + px.y + jit) / sp) - 0.5) * sp;
        let h2 = abs(fract((px.x - px.y + jit * 0.7) / sp) - 0.5) * sp;
        let w = 0.9 * scale;
        // shadow band (shade ~0.30) -> single hatch; deep band or very dark value -> cross
        let sh1 = max(1.0 - smoothstep(0.38, 0.44, shade), 1.0 - smoothstep(0.26, 0.32, L));
        let sh2 = max(1.0 - smoothstep(0.14, 0.20, shade), 1.0 - smoothstep(0.16, 0.22, L));
        let l1 = (1.0 - smoothstep(w, w + scale, h1)) * sh1;
        let l2 = (1.0 - smoothstep(w, w + scale, h2)) * sh2;
        let hm = max(l1, l2) * (0.55 + 0.45 * hash21(floor(px / (3.0 * scale))));
        col = mix(col, ink, hm * 0.55);
    }

    if (do_paper) {
        // paper grain: fibres (low freq) + tooth (high freq), multiplied in
        let fib = vnoise(vec2<f32>(px.x * 0.004, px.y * 0.05) / scale) - 0.5;
        let tooth = hash21(floor(px / scale)) - 0.5;
        col *= 1.0 + s.c.w * (fib * 1.2 + tooth * 0.7);
    }

    // ---------------- retina: scotopic shift when night-adapted ----------------
    let eye = s.b.z;
    let y = lum(col);
    let scot = vec3<f32>(0.55, 0.68, 1.0) * y * 1.05;
    col = mix(col, scot, eye * 0.5 * s.b.w);
    col = (col - vec3<f32>(0.18)) * (1.0 - 0.18 * eye * s.b.w) + vec3<f32>(0.18);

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
    let white = smoothstep(0.30, 0.80, fl);
    col = mix(col, paper * 1.15, white);

    // ---------------- lay the ink last ----------------
    // white-out keeps only the line art (bolder); the negative phase inverts the ink to white
    let ink_col = mix(ink, paper, neg);
    col = mix(col, ink_col, clamp(ink_a * (1.0 + 1.5 * white), 0.0, 1.0));
    return vec4<f32>(max(col, vec3<f32>(0.0)), 1.0);
}
