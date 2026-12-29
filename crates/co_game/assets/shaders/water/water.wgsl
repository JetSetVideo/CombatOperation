// Wave 8, lane RAIN (R2 R3). Every puddle, wet strip and open water sheet of a level is ONE mesh with this material. Drawn as
// ink: a flat dark wash, one contour, a few flat sheen strokes, and rings that grow thin and end; nothing fades to glass.
// Laws (ring radius, echo path) mirror co_core/src/water.rs.
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

const RINGS: i32 = 48;
// alpha goes into the light band as it is (water.rs): 0.86 = just under "lit", no hatching, no gold
const CALM: f32 = 0.86;

struct Water {
    // rgb wash, a its opacity
    wash: vec4<f32>,
    // rgb sheen and ring line, a white of a drop
    sheen: vec4<f32>,
    // rgb ink, a opacity of a wet strip
    ink: vec4<f32>,
    // x rings in use, y wave speed m/s, z echo 0..1, w share of the full radius the puddles have now
    p: vec4<f32>,
    // xz place, z age s, w height 0..1
    rings: array<vec4<f32>, 48>,
}
@group(2) @binding(0) var<uniform> s: Water;

fn h2(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}
fn vn(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(h2(i), h2(i + vec2<f32>(1.0, 0.0)), u.x), mix(h2(i + vec2<f32>(0.0, 1.0)), h2(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

// distance from the middle to the edge of the puddle in the direction of q
fn rim(q: vec2<f32>, ab: vec2<f32>, seed: f32, full: f32) -> f32 {
    let d = q / max(length(q), 1e-4);
    let e = ab.x * ab.y / max(length(vec2<f32>(ab.y * d.x, ab.x * d.y)), 1e-4);
    let a = atan2(d.y, d.x);
    if (seed < 0.0) { return e * 0.97; }
    let lobes = 0.08 * sin(2.0 * a + seed * 40.0) + 0.06 * sin(3.0 * a + seed * 90.0) + 0.04 * sin(5.0 * a + seed * 17.0);
    return e * full * (0.9 + lobes);
}

// > 0 on the line of a ring whose wave has gone `way` metres, 1 in its middle; the line gets thinner with its height and then ends
fn line(way: f32, r: f32, h: f32, px: f32) -> f32 {
    if (h < 0.12) { return 0.0; }
    let w = 0.020 * h + 0.9 * px;
    return 1.0 - abs(way - r) / w;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
#ifdef VERTEX_UVS_B
#ifdef VERTEX_COLORS
    let q = in.uv;
    let ab = in.uv_b;
    let kind = in.color.x;
    let seed = in.color.y;
    let px = max(length(fwidth(q)) * 0.7, 1e-4);

    // ---- wet strip under a drip line: q.x metres across, q.y metres along
    if (kind > 1.5 && kind < 2.5) {
        let half_w = ab.x * (0.62 + 0.38 * vn(vec2<f32>(q.y * 1.7, seed * 50.0)));
        let end = min(q.y, ab.y - q.y);
        let e = min(half_w - abs(q.x), end * 0.6 - 0.12 * vn(vec2<f32>(q.x * 9.0, seed * 31.0)));
        let on = smoothstep(-px, px, e);
        if (on < 0.5) { discard; }
        // a wet stripe is a shade darker than its ground
        return vec4<f32>(s.ink.rgb, max(s.ink.a, 0.36));
    }

    // ---- a drop, a bead, a thread of water: pale with its own ink rim (the ink pass would fill anything so small with black)
    if (kind > 2.5 && kind < 3.5) {
        let nv = abs(dot(normalize(in.world_normal), normalize(view.world_position - in.world_position.xyz)));
        let t = clamp(1.1 * fwidth(nv), 0.5, 0.78);
        return vec4<f32>(mix(s.ink.rgb, mix(s.sheen.rgb, vec3<f32>(s.sheen.a), 0.65), step(t, nv)), CALM);
    }
    // ---- a leaf of a splash: q.x across, q.y up
    if (kind > 3.5) {
        return vec4<f32>(mix(s.ink.rgb, mix(s.sheen.rgb, vec3<f32>(s.sheen.a), 0.65), step(abs(q.x), 0.58) * step(q.y, 0.8)), CALM);
    }

    // ---- rings
    let yaw = in.color.w;
    let cs = vec2<f32>(cos(yaw), sin(yaw));
    let full = select(1.0, s.p.w, in.color.z > 0.5);
    let round = kind < 0.5;
    // open water is seen from farther off: a bolder pen
    let pen = select(1.8, 1.0, round);
    var edge = 0.0;
    if (round) { edge = rim(q, ab, seed, full) - length(q); } else { edge = min(ab.x - abs(q.x), ab.y - abs(q.y)); }
    if (edge < -px) { discard; }
    var ring = 0.0;
    if (distance(view.world_position, in.world_position.xyz) < 32.0) {
        let n = i32(s.p.x);
        for (var i = 0; i < min(n, RINGS); i++) {
            let g = s.rings[i];
            let d = in.world_position.xz - g.xy;
            let r = s.p.y * g.z;
            let way = length(d);
            if (way > r + 2.2) { continue; }
            ring = max(ring, line(way, r, g.w, px * pen));
            // second crest, half as high
            ring = max(ring, line(way, r - 0.075 * pen, g.w * 0.55, px * pen) * step(0.09, r));
            // the edge sends it back
            let c = q - vec2<f32>(d.x * cs.x - d.y * cs.y, d.x * cs.y + d.y * cs.x);
            var back = 1e3;
            if (round) {
                if (length(c) < rim(c, ab, seed, full)) {
                    let b = q / max(length(q), 1e-4) * rim(q, ab, seed, full);
                    back = distance(c, b) + distance(b, q);
                }
            } else if (all(abs(c) < ab)) {
                // mirror place behind the nearest bank
                let gap = ab - abs(c);
                if (gap.x < gap.y) { back = distance(q, vec2<f32>(sign(c.x) * (2.0 * ab.x) - c.x, c.y)); }
                else { back = distance(q, vec2<f32>(c.x, sign(c.y) * (2.0 * ab.y) - c.y)); }
            }
            ring = max(ring, line(back, r, g.w * s.p.z, px * pen));
        }
    }
    if (!round) {
        // open water is light: the pale line gets an ink line on both sides
        if (ring <= 0.0) { discard; }
        return vec4<f32>(mix(s.ink.rgb, s.sheen.rgb, step(0.42, ring)), CALM);
    }
    // ---- wash, sheen strokes, contour
    ring = smoothstep(0.0, 0.35, ring);
    if (edge < 0.0) { discard; }
    let stroke = vn(vec2<f32>(q.x * 1.3 + seed * 20.0, q.y * 8.0));
    let sheen = smoothstep(0.72, 0.75, stroke) * step(0.10, edge);
    var col = mix(s.wash.rgb, s.sheen.rgb, sheen * 0.7);
    // a neon sign above it: short dashes under each other, towards the eye
    let hue = in.world_normal;
    if (hue.y < 0.99) {
        let eye = normalize(view.world_position.xz - in.world_position.xz);
        let c = vec2<f32>(q.x * cs.x + q.y * cs.y, -q.x * cs.y + q.y * cs.x);
        let far = dot(c, eye);
        let row = floor(far * 7.0);
        let side = dot(c, vec2<f32>(-eye.y, eye.x)) - 0.10 * (h2(vec2<f32>(row, seed * 9.0)) - 0.5);
        let dash = step(abs(side), 0.10 + 0.16 * h2(vec2<f32>(row, seed * 31.0))) * step(0.42, fract(far * 7.0)) * step(0.10, edge);
        col = mix(col, max(hue, vec3<f32>(0.0)) * max(s.sheen.r, 0.5), dash * 0.85);
    }
    col = mix(col, s.sheen.rgb, ring);
    // the edge: an ink line, and inside it a thin pale one where the water stands up against the ground
    let w = max(0.022, 1.4 * px);
    let lip = smoothstep(w, w + px, edge) * (1.0 - smoothstep(w * 1.9, w * 1.9 + px, edge)) * step(0.35, vn(vec2<f32>(atan2(q.y, q.x) * 1.5 + seed * 11.0, 3.0)));
    col = mix(col, s.sheen.rgb, lip * 0.8);
    let contour = 1.0 - smoothstep(w, w + px, edge);
    col = mix(col, s.ink.rgb, contour);
    return vec4<f32>(col, CALM);
#else
    return vec4<f32>(0.0);
#endif
#else
    return vec4<f32>(0.0);
#endif
}
