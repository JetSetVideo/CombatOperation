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
    // rgb = night rim / inner-line colour (display linear)
    rim: vec4<f32>,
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

// Same tone ladder as `render::cel_tone` in render.rs (unit tested there).
fn cel_tone(t: f32, bands: f32) -> f32 {
    var tone = 0.08 + 0.22 * hard(t, 0.05) + 0.25 * hard(t, 0.30) + 0.45 * hard(t, 0.62);
    if (bands > 3.5) {
        // Night lamp pools: concentric FLAT rings (BD cut-out light shapes) on a geometric ladder
        // 1.35 x 1.8^k (k = 0..6), unbounded enough that a lamp/muzzle pool keeps its real punch.
        // Mirror: render::cel_tone.
        var hot = tone;
        var e = 1.35;
        for (var k = 0; k < 7; k++) {
            hot = mix(hot, e, hard(t, e));
            e = e * 1.8;
        }
        tone = hot;
    }
    return tone;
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
    let t = lum(lit.rgb) / max(lum(albedo), 0.02) / key;
    // Band input: DIRECT light share + 55 % of the ambient share, so a cast shadow (ambient only)
    // drops out of the lit band (day: mid band = halftone; night: shadow band) even under a strong
    // sky ambient. Mirror: render::band_input (unit tested). Hot rings / silhouettes use raw t.
    let amb_share = clamp(lum(lights.ambient_color.rgb) * view.exposure / key, 0.0, 0.95);
    let tb = 0.55 * amb_share + max(t - amb_share, 0.0) / (1.0 - amb_share);
    let bands = cel.p0.x;
    let tone = cel_tone(tb, bands);
    var col = albedo * tone * key;
    // hot band (lamp pools, muzzle light): keep the HUE of the received light (sodium orange,
    // warm muzzle) — the band ladder alone only carries luminance
    if (bands > 3.5) {
        let rec = lit.rgb / max(albedo, vec3<f32>(0.02));
        let hue = clamp(rec / max(lum(rec), 1e-6), vec3<f32>(0.0), vec3<f32>(3.0));
        col = col * mix(vec3<f32>(1.0), hue, hard(t, 1.35));
    }

    // stamped specular blob (hard-edged, only in lit areas)
    let rough = pbr_input.material.perceptual_roughness;
    let H = normalize(sun + V);
    let shin = mix(10.0, 90.0, 1.0 - rough);
    let s = pow(max(dot(N, H), 0.0), shin);
    let stamp = hard(s, 0.55) * hard(t, 0.5) * cel.p0.y * (1.0 - 0.7 * rough);
    col += vec3<f32>(stamp) * key * 0.8;

    // rim line: thin bright edge on the lit side of silhouettes
    let rim = 1.0 - clamp(dot(N, V), 0.0, 1.0);
    let r = hard(rim, 0.74) * cel.p0.z * hard(t, 0.25);
    col += albedo * key * r * 0.45;

    // keep emissive (muzzle flashes, lamps) on top of the bands
    col += pbr_input.material.emissive.rgb * view.exposure;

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
        col = mix(col, hue * cel.p2.y, sil * 0.9);
        let rimv = 1.0 - clamp(dot(N, V), 0.0, 1.0);
        rim_ln = clamp(hard(rimv, 0.62) * cel.p2.z * mix(0.5, 1.0, sil), 0.0, 1.0);
        col = mix(col, cel.rim.rgb * 1.2, rim_ln * 0.9);
    }

    // Opaque surfaces carry their cel band in alpha (bloom, volumetric fog and
    // tonemapping all preserve alpha) so the ink pass can put halftone/hatching
    // on SHADOW bands rather than on dark albedo. 1 = lit, 0.25 = deepest.
    var a = lit.a;
    if (lit.a > 0.999) {
        a = 0.25 + 0.75 * clamp(tone, 0.0, 1.0);
        // night silhouette marker for the grade pass (no lift) — the inner line stays "lit"
        if (sil > 0.5) {
            a = select(0.2, 1.0, rim_ln > 0.5);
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
