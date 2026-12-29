// RENDER lane — cel shading on top of Bevy's StandardMaterial (ExtendedMaterial).
// Keeps Bevy's lights + shadow maps (apply_pbr_lighting), then re-quantises the
// light that reached the surface into 3-4 flat tones with a hard (fwidth-AA)
// terminator, stamps a specular blob and a rim line. Water solids get animated
// colour bands + foam lines. In thermal mode the material writes a grey "heat"
// value that the post pass maps through a heat ramp.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_fog},
    pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT,
    mesh_view_bindings::{view, lights, globals, fog},
}

#ifdef PREPASS_PIPELINE
#import bevy_pbr::{
    prepass_io::{VertexOutput, FragmentOutput},
    pbr_deferred_functions::deferred_output,
}
#else
#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}
#endif

struct CelParams {
    // x = band count (3 or 4), y = specular stamp strength, z = rim strength, w = kind (0 solid, 1 water)
    p0: vec4<f32>,
    // x = heat signature 0..1, y = thermal view on (0/1), z = foam width (m), w = night (0/1)
    p1: vec4<f32>,
    // water box (world AABB) for foam lines
    bmin: vec4<f32>,
    bmax: vec4<f32>,
    // x = actor (0/1), y = night actor floor (display), z = night rim strength, w = night (0/1)
    p2: vec4<f32>,
    // rgb = night rim / inner-line colour (display linear; enemies: the level's enemy rim), a = INK3 foliage flag
    rim: vec4<f32>,
    // RENDER3 (G4): x = enemy actor (0/1), y = enemy rim strength outside night, z = pool halftone dot cell (cm),
    // w = RENDER4 (H8) enemy distance-contrast strength
    p3: vec4<f32>,
    // wave 6 (F1): x breakup of the specular stamp (0 = off; wet stone, metal, ice only), y wet film 0..1 on faces that
    // look up, z night sky dome 0..1 (walls darker than slopes and roofs; 0 = off), w half tone of the level (wave 8, P1):
    // 0 dots, 1 hatch, 2 wash, 3 empty
    p4: vec4<f32>,
}

@group(2) @binding(100) var<uniform> cel: CelParams;

const PI: f32 = 3.14159265;

fn lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Hard step with a ~1px anti-aliased edge (the "terminator").
fn hard(t: f32, edge: f32) -> f32 {
    let w = max(fwidth(t) * 0.75, 0.003);
    return smoothstep(edge - w, edge + w, t);
}

fn n3h(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
// World-anchored value noise, 0..1.
fn n3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(n3h(i), n3h(i + vec3<f32>(1., 0., 0.)), u.x), mix(n3h(i + vec3<f32>(0., 1., 0.)), n3h(i + vec3<f32>(1., 1., 0.)), u.x), u.y);
    let b = mix(mix(n3h(i + vec3<f32>(0., 0., 1.)), n3h(i + vec3<f32>(1., 0., 1.)), u.x), mix(n3h(i + vec3<f32>(0., 1., 1.)), n3h(i + vec3<f32>(1., 1., 1.)), u.x), u.y);
    return mix(a, b, u.z);
}

// Same tone ladder as `render::cel_tone` in render.rs (unit tested there).
fn cel_tone(t: f32, bands: f32) -> f32 {
    var tone = 0.08 + 0.22 * hard(t, 0.05) + 0.25 * hard(t, 0.30) + 0.45 * hard(t, 0.62);
    if (bands > 3.5) {
        // Night lamp pools: 3 concentric FLAT rings (BD cut-out light shapes) 1.35 / 2.43 / 4.37 — the core
        // is capped (G4: pools below paper white; the grade pass soft-caps the display luma too).
        // Mirror: render::cel_tone (POOL_RINGS).
        // H6: each ring PRINTS at 2.0 / 3.6 / 6.5 x the lit value (render::POOL_LEVELS) — a hard-edged lit shape
        // (an 8x core went cream-white through the tonemapper: the sodium hue must survive)
        var hot = tone;
        var e = 1.35;
        var lvl = 2.0;
        for (var k = 0; k < 3; k++) {
            hot = mix(hot, lvl, hard(t, e));
            e = e * 1.8;
            lvl = select(6.5, 3.6, k == 0);
        }
        tone = hot;
    }
    return tone;
}

// Lamp-pool halftone edge: coverage of the 2nd ring's dots between ring 1 (1.35) and ring 2 (2.43).
// Mirror: render::pool_dot_coverage (unit tested).
fn pool_cov(t: f32) -> f32 {
    return clamp(log2(max(t, 1e-4) / 1.35) / log2(2.43 / 1.35), 0.0, 1.0);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let wp = pbr_input.world_position.xyz;

    // ---- stylised water: colour bands + foam lines (before lighting) ----
    if (cel.p0.w > 0.5 && cel.p0.w < 1.5) {
        let tm = globals.time;
        let k = max(cel.bmin.w, 0.25); // wave scale: longer waves on big water
        let w1 = sin(k * wp.x * 1.9 + tm * 1.1 + sin(k * wp.z * 0.7) * 1.5);
        let w2 = sin(k * wp.z * 2.6 - tm * 1.4 + k * wp.x * 0.5);
        let v = w1 + w2;
        let deep = vec3<f32>(0.05, 0.20, 0.42);
        let mid = vec3<f32>(0.14, 0.40, 0.68);
        let light = vec3<f32>(0.45, 0.72, 0.90);
        var c = mix(deep, mid, step(-0.5, v));
        c = mix(c, light, step(0.8, v));
        // thin ink ripple line on each band border (drawn water, BD style)
        let ripple = 1.0 - smoothstep(0.0, 0.09, abs(v - 0.8));
        c = mix(c, deep * 0.6, ripple * 0.8);
        let up = step(0.5, pbr_input.world_normal.y);
        // foam lines hugging the rim of the TOP surface, wobbling with the waves
        let dx = min(wp.x - cel.bmin.x, cel.bmax.x - wp.x);
        let dz = min(wp.z - cel.bmin.z, cel.bmax.z - wp.z);
        let edge = min(dx, dz);
        let fw = cel.p1.z * (1.0 + 0.45 * sin(tm * 2.0 + (wp.x + wp.z) * 5.0));
        let rim = (1.0 - step(fw, edge)) * up;
        // broken crest foam on the strongest wave ridge
        let crest = step(1.55, v) * step(0.45, fract(k * (wp.x * 3.0 + wp.z * 2.0) + tm * 0.5)) * up;
        let foam = max(rim, crest);
        // sides of the water body: deep colour, darker with depth below the surface
        let depth_k = clamp((cel.bmax.y - wp.y) / max(cel.bmax.y - cel.bmin.y, 0.01), 0.0, 1.0);
        c = mix(deep * (1.0 - 0.5 * depth_k), c, up);
        c = mix(c, vec3<f32>(0.97, 0.97, 0.95), foam);
        pbr_input.material.base_color = vec4<f32>(c, mix(pbr_input.material.base_color.a, 0.97, foam));
    }

    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);

#ifdef PREPASS_PIPELINE
    let out = deferred_output(in, pbr_input);
#else
    var out: FragmentOutput;
    let albedo = pbr_input.material.base_color.rgb;
    let N = pbr_input.N;
    let V = pbr_input.V;

    // ---- thermal view: emit heat as grey, the post pass maps it to a ramp ----
    if (cel.p1.y > 0.5) {
        var sun = vec3<f32>(0.0, 1.0, 0.0);
        if (lights.n_directional_lights > 0u) {
            sun = lights.directional_lights[0].direction_to_light;
        }
        // Approximation (documented in RENDER-NOTES): per-material heat id +
        // sun soak on sun-facing faces in the day + cooling with distance.
        let soak = max(dot(N, sun), 0.0) * 0.16 * (1.0 - cel.p1.w);
        let ambient_t = 0.16 + 0.10 * lum(albedo);
        var heat = max(cel.p1.x, ambient_t + soak);
        let dist = distance(wp, view.world_position);
        heat = heat * mix(0.55, 1.0, exp(-dist / 90.0));
        out.color = vec4<f32>(vec3<f32>(heat), 1.0);
        return out;
    }

    let lit = apply_pbr_lighting(pbr_input);

    // Key light = what a white, sun-facing, unshadowed Lambert surface receives
    // (directional colour already carries illuminance; Burley diffuse ~ 1/pi).
    var key = lum(lights.ambient_color.rgb);
    var sun = vec3<f32>(0.0, 1.0, 0.0);
    if (lights.n_directional_lights > 0u) {
        key += lum(lights.directional_lights[0].color.rgb) / PI;
        sun = lights.directional_lights[0].direction_to_light;
    }
    key = max(key * view.exposure, 1e-5);

    // Light ratio actually received (shadow maps, point lights, NdotL included).
    var t = lum(lit.rgb) / max(lum(albedo), 0.02) / key;
    // Band input: DIRECT light share + 55 % of the ambient share, so a cast shadow (ambient only)
    // drops out of the lit band (day: mid band = halftone; night: shadow band) even under a strong
    // sky ambient. Mirror: render::band_input (unit tested). Hot rings / silhouettes use raw t.
    // H6: clamp 0.995 (render::band_input): night moons are 1-2 % of the key; 0.95 put moon shadows in the lit band
    let amb_share = clamp(lum(lights.ambient_color.rgb) * view.exposure / key, 0.0, 0.995);
    var tb = 0.55 * amb_share + max(t - amb_share, 0.0) / (1.0 - amb_share);
    // NIGHT (LIGHT-18, gate 6.0): the ambient is 96-99 % of a night key, so what is subtracted must be the ambient this material
    // REALLY received (diffuse + specular), not the white-surface share: dark asphalt reflects more than its albedo says and
    // printed as the hottest band, white paint a little less and printed as shadow. Mirror: render::night_band.
    // the light received beyond the ambient (night: exact), for the pool's hue
    var beam = vec3<f32>(0.0);
    if (cel.p1.w > 0.5) {
        // = bevy_pbr::ambient::ambient_light with the shared terms computed once
        let metal = pbr_input.material.metallic;
        let refl = pbr_input.material.reflectance;
        let f0 = 0.16 * refl * refl * (1.0 - metal) + albedo * metal;
        let e = exp2(-9.28 * max(dot(N, V), 0.0001));
        let q = pbr_input.material.perceptual_roughness * vec4<f32>(-1.0, -0.0275, -0.572, 0.022) + vec4<f32>(1.0, 0.0425, 1.04, -0.04);
        let sa = min(q.x * q.x, e) * q.x + q.y;
        // roughness 1: q = (0, 0.015, 0.468, -0.018)
        let dif = albedo * (1.0 - metal) * 0.4524 - 0.0024;
        let spc = f0 * (q.z - 1.04 * sa) + (1.04 * sa + q.w);
        let amb = (dif + spc * saturate(dot(f0, vec3<f32>(16.5)))) * lights.ambient_color.rgb * pbr_input.diffuse_occlusion;
        beam = max(lit.rgb - amb * view.exposure, vec3<f32>(0.0)) / max(albedo, vec3<f32>(0.02));
        let direct = max(lum(lit.rgb) - lum(amb) * view.exposure, 0.0) / max(lum(albedo), 0.02) / key;
        t = amb_share + direct;
        // the moon alone (at most 1 - amb_share of the key) never reaches a pool ring; a lamp does once it gives 0.10 of the key
        let pd = direct / 0.35;
        tb = max(0.20 + 0.40 * min(direct / (1.0 - amb_share), 1.0), 1.35 * pd * pd * pd * sqrt(pd));
    }
    // pools: lit by a lamp (night: the ladder's own measure, day: the raw ratio)
    let pool = hard(select(t, tb, cel.p1.w > 0.5), 1.35);
    let bands = cel.p0.x;
    let tone = cel_tone(tb, bands);
    var col = albedo * tone * key;
    // hot band (lamp pools, muzzle light): keep the HUE of the received light (sodium orange,
    // warm muzzle) — the band ladder alone only carries luminance
    if (bands > 3.5) {
        let rec = lit.rgb / max(albedo, vec3<f32>(0.02));
        // H6: the pool's hue = the LAMP's light (received minus the ambient sky), not the grey mix of a blue night
        // ambient + an amber lamp (V3/wave-4 probe: M5 pools printed pink-grey 104/93/101 instead of sodium)
        let rec_l = max(rec - lights.ambient_color.rgb * view.exposure, vec3<f32>(0.0));
        // the pool's thin outer ring on a night page: the lamp's own hue (it printed lavender from the blue ambient)
        let rec_h = select(select(rec, beam, cel.p1.w > 0.5), rec_l, lum(rec_l) > 0.25 * lum(rec));
        let hue = clamp(rec_h / max(lum(rec_h), 1e-6), vec3<f32>(0.0), vec3<f32>(3.0));
        col = col * mix(vec3<f32>(1.0), hue, pool);
        // G4: printed falloff at the pool edge — world-anchored halftone dots of the 2nd ring's colour on the
        // 1st ring (dot area grows toward the core), instead of a soft gradient or one flat step. Not on figures.
        if (cel.p3.z > 0.5 && cel.p2.x < 0.5) {
            let cov = pool_cov(tb) * (1.0 - hard(tb, 2.43)) * hard(tb, 1.35);
            let an = abs(N);
            var q = wp.xz;
            if (an.y < 0.6) {
                q = select(wp.xy, wp.zy, an.x > an.z);
            }
            let uv = vec2<f32>(q.x + q.y, q.y - q.x) * 0.70710678 / (cel.p3.z * 0.01);
            let f = fract(uv) - vec2<f32>(0.5);
            // wave 8 (P1): the edge of a pool is printed the way of the level: dots, strokes, or two flat steps
            let strokes = cel.p4.w > 0.5 && cel.p4.w < 1.5;
            let dd = select(length(f), abs(f.y), strokes);
            let rr = select(sqrt(cov / PI), 0.5 * cov, strokes);
            let aa = max(fwidth(dd), 1e-4);
            let dotm = 1.0 - smoothstep(rr - aa, rr + aa, dd);
            // cells under ~4 px (no moire in the distance) become ONE flat step half-way through the edge band
            // (H6, J25 #6: the wave-3 mean-tone fade was a smooth radial gradient at distance)
            let cpx = 1.0 / max(length(fwidth(uv)), 1e-4);
            let m = mix(hard(cov, 0.5), dotm, smoothstep(3.0, 6.0, cpx) * step(cel.p4.w, 1.5));
            col = mix(col, col * 1.8, m); // ring 2 / ring 1 = 3.6 / 2.0
        }
    }

    // M11 (gate 6.1): under a closed storm sky the moon separates nothing. What a surface sees of the sky does: walls print
    // darkest, slopes in the middle, roofs and ground full. Three flat steps, never on lamp pools or figures.
    if (cel.p4.z > 0.0 && cel.p1.w > 0.5 && cel.p2.x < 0.5) {
        let dome = 0.30 + 0.45 * hard(N.y, 0.15) + 0.25 * hard(N.y, 0.80);
        col *= mix(1.0, dome, cel.p4.z * (1.0 - pool));
    }

    // stamped specular blob (hard-edged, only in lit areas)
    var rough = pbr_input.material.perceptual_roughness;
    let H = normalize(sun + V);
    // F1: roughness that varies in the world breaks the stamp into pencil-like islands. The lit area keeps its value: the
    // noise only moves the stamp's own edge. Matte stone, cloth and plaster have p4 = 0 and pay one compare.
    var cut = 0.55;
    if (cel.p4.x > 0.0) {
        let film = cel.p4.y * smoothstep(0.6, 0.9, N.y);
        rough = mix(rough, 0.25, film);
        let v = 0.65 * n3(wp / 0.8) + 0.35 * n3(wp / 0.15);
        cut = 0.55 + cel.p4.x * (v - 0.5);
    }
    let shin = mix(10.0, 90.0, 1.0 - rough);
    let s = pow(max(dot(N, H), 0.0), shin);
    let stamp = hard(s, cut) * hard(t, 0.5) * cel.p0.y * (1.0 - 0.7 * rough);
    col += vec3<f32>(stamp) * key * 0.8;

    // rim line: thin bright edge on the lit side of silhouettes
    let rim = 1.0 - clamp(dot(N, V), 0.0, 1.0);
    let r = hard(rim, 0.74) * cel.p0.z * hard(t, 0.25);
    col += albedo * key * r * 0.45;

    // keep emissive (muzzle flashes, lamps) on top of the bands
    col += pbr_input.material.emissive.rgb * view.exposure;

    // G4: enemies outside night levels (dusk/dawn/rain, shade) carry a coloured rim on their SHADOWED side, so a
    // dark guard never reads as black-on-black (J12/J16/J17). Hue = the level's enemy rim (render.rs NightScript).
    if (cel.p3.x > 0.5 && cel.p2.w < 0.5 && cel.p3.y > 0.0) {
        let rime = 1.0 - clamp(dot(N, V), 0.0, 1.0);
        let e_ln = hard(rime, 0.58) * cel.p3.y * (1.0 - hard(tb, 0.62));
        col = mix(col, cel.rim.rgb, clamp(e_ln, 0.0, 1.0) * 0.9);
    }

    // ---- night characters (F1): Sin-City silhouette + light inner ink line ----
    // Moonlit/unlit parts of a figure become a designed dark mass in the costume's hue (the sets
    // are lifted by the grade pass, so the figure separates by value); a level-coloured inner
    // line just inside the silhouette draws the form. In a lamp pool (hot band) the costume shows.
    var sil = 0.0;
    var rim_ln = 0.0;
    if (cel.p2.x > 0.5 && cel.p2.w > 0.5) {
        let a_l = max(lum(albedo), 0.03);
        let hue = clamp(mix(vec3<f32>(a_l), albedo, 0.7) / a_l, vec3<f32>(0.0), vec3<f32>(2.5));
        sil = 1.0 - smoothstep(1.25, 1.6, t);
        // G4 lifted interior: a TWO-tone costume mass (moonlit side x2.2) so folds/belts/INK3's interior lines
        // read inside the figure instead of a crushed black cut-out
        // two tones follow the KEY direction (N.L to the moon), not the shadowed light, so the figure keeps its
        // form indoors / in cast shadow too
        let nl_key = dot(N, sun);
        // CHAR4-R1: the PLAYER keeps its costume value (an ivory blazer is not a black bodysuit); enemies stay ink masses
        let keep_v = mix(1.0, 3.0, smoothstep(0.35, 0.75, a_l) * (1.0 - step(0.5, cel.p3.x)));
        col = mix(col, hue * cel.p2.y * mix(1.0, 2.6, hard(nl_key, 0.15)) * keep_v, sil * 0.9);
        let rimv = 1.0 - clamp(dot(N, V), 0.0, 1.0);
        // enemies: a thicker rim in the level's enemy hue (distinct from the player's)
        let rthr = select(0.62, 0.52, cel.p3.x > 0.5);
        // INK4 (H5, J21 #3): the PLAYER's night rim only on the edge facing the key light (projected on the screen;
        // fallback = the inker's top-left light when the key is along the view axis); enemies keep it all round (H8)
        let rim_cr = view.world_from_view[0].xyz;
        let rim_cu = view.world_from_view[1].xyz;
        let rim_l2 = vec2<f32>(dot(sun, rim_cr), dot(sun, rim_cu));
        let rim_l2n = normalize(mix(vec2<f32>(-0.5, 0.866), rim_l2 / max(length(rim_l2), 1e-4), smoothstep(0.15, 0.45, length(rim_l2))));
        let rim_n2 = vec2<f32>(dot(N, rim_cr), dot(N, rim_cu));
        let rim_side = select(smoothstep(-0.2, 0.4, dot(rim_n2 / max(length(rim_n2), 1e-4), rim_l2n)), 1.0, cel.p3.x > 0.5);
        rim_ln = clamp(hard(rimv, rthr) * cel.p2.z * mix(0.5, 1.0, sil) * rim_side, 0.0, 1.0);
        col = mix(col, cel.rim.rgb * 1.2, rim_ln * 0.9);
    }

    // ---- H6 night spotted blacks (RENDER4, J25 #7 "no real blacks"): DARK materials (albedo luma < ~0.16 linear) on
    // the moon-shadow / unlit bands print as near-black masses; light materials (snow, plaster) keep their cool shadow
    // value, lamp pools (hot band) and figures are untouched — BD night: black shapes against a lifted moonlit page.
    if (cel.p1.w > 0.5 && cel.p2.x < 0.5 && cel.p0.w < 0.5) {
        let dark_alb = 1.0 - smoothstep(0.12, 0.20, lum(albedo));
        let unlit = 1.0 - hard(tb, 0.62);
        let not_pool = 1.0 - pool;
        col = mix(col, col * 0.12, dark_alb * unlit * not_pool);
    }

    // ---- H8 (RENDER4, with TACTICS3): distant enemies stay readable without the reticle (J25 #3, J24) ----
    // With distance (10 -> 32 m) and darkness (unlit band, 5 -> 15 m) the enemy rim widens into a flat enemy-hue fill
    // (the level's enemy rim colour, a printed value, never an emissive glow); the centre of the figure keeps its
    // costume so it reads as a coloured cut-out with a dark core, not a marker blob.
    if (cel.p3.x > 0.5 && cel.p3.w > 0.0) {
        let de = distance(wp, view.world_position);
        let dark = 1.0 - hard(tb, 0.62);
        let kf = clamp(smoothstep(10.0, 32.0, de) + 0.5 * dark * smoothstep(5.0, 15.0, de), 0.0, 1.0) * cel.p3.w;
        let rimf = 1.0 - clamp(dot(N, V), 0.0, 1.0);
        // at 32 m+ the fill covers all but the front-facing core (rim threshold 0.62 -> 0.05); measured wave 4: with ink
        // off the fill took the enemy-hue share of the box 0.08 -> 0.12 at 30-35 m (M3), so it widens further
        let fill = hard(rimf, mix(0.62, 0.05, kf)) * kf;
        // value OPPOSITE to the page: a deep enemy red on a day page (sand/stone at luma 150-180: VERIFY2 mid1 M0 day
        // contrast 32), a bright enemy hue on a night page
        let lvl = mix(0.3, 1.1, cel.p2.w);
        col = mix(col, cel.rim.rgb * lvl, clamp(fill, 0.0, 1.0) * 0.85);
    }

    // Opaque surfaces carry their cel band in alpha (bloom, volumetric fog and
    // tonemapping all preserve alpha) so the ink pass can put halftone/hatching
    // on SHADOW bands rather than on dark albedo. 1 = lit, 0.25 = deepest.
    var a = lit.a;
    if (lit.a > 0.999) {
        a = 0.25 + 0.75 * clamp(tone, 0.0, 1.0);
        // night silhouette marker for the grade pass (no lift) — the inner line stays "lit"
        if (sil > 0.5) {
            // enemies' silhouette marker 0.17 (player 0.2): both read as "silhouette" (0.15..0.24) by the grade and
            // the ink pass; INK3 may tint its night contour with InkPostSettings.h (enemy rim) where a < 0.185
            a = select(select(0.2, 0.17, cel.p3.x > 0.5), 1.0, rim_ln > 0.5);
        }
        // INK3 R1: foliage flag for the ink pass (band alpha + 2; readers decode a > 1.5 => a - 2)
        if (cel.rim.a > 0.5) {
            a = a + 2.0;
        }
    }
    out.color = vec4<f32>(col, a);
#ifdef DISTANCE_FOG
    // Night: Bevy's fog colour is NOT exposure-scaled, so a fixed night fog
    // would ignore the retina. Re-light it as in-scattered ambient/moon light
    // (hue kept, brightness = 0.25 x key) and skip Bevy's own fog pass.
    if (cel.p1.w > 0.5 && (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT) != 0u) {
        var fp = fog;
        let hue = fp.base_color.rgb / max(lum(fp.base_color.rgb), 1e-4);
        fp.base_color = vec4<f32>(hue * key * 0.25, fp.base_color.a);
        out.color = apply_fog(fp, out.color, wp, view.world_position);
        pbr_input.material.flags = pbr_input.material.flags & ~STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    }
#endif
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
#endif
    return out;
}
