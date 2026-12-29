// Wave 8, lane GAUGE (U1 U2). One quad over the radar and the moon beside it. All shapes come from `co_core::gauge`; this file only
// inks them. Lengths: logical px, origin = middle of the radar, y down.
#import bevy_ui::ui_vertex_output::UiVertexOutput

const TAU: f32 = 6.2831853;

struct Gauge {
    // xy = top left corner of the quad, zw = its size
    quad: vec4<f32>,
    // x radius of the map, y logical px per physical px, z px per metre, w yaw
    disc: vec4<f32>,
    // xy middle, z radius, w where the shadow line crosses (-1 new .. +1 full)
    moon: vec4<f32>,
    // x rag height (share of the radius), y turn of the rags, z number of rags, w step
    rag: vec4<f32>,
    // x inner radius of the ticks, y outer, z thickness, w direction outward (radians, clockwise from up)
    tick: vec4<f32>,
    // x UI scale, y line between ink (above) and paper (below), z scale of wave 6's arrow, to be papered over (0 = none), w paper edge
    arrow: vec4<f32>,
    // tip.y, half width, foot.y, notch.y
    shape: vec4<f32>,
    // x radius (0 = none), y number of dots, z thickness, w 1 = beyond the map
    seen: vec4<f32>,
    // xy place, z torn 0..1 (negative = none), w 1 = beyond the map
    ghost: vec4<f32>,
    // x how much inside, y number of walls, z number of beams, w seed of the ghost's tears
    misc: vec4<f32>,
    paper: vec4<f32>,
    ink: vec4<f32>,
    light: vec4<f32>,
    // xy lamp, z direction (radians, clockwise from up), w half angle (negative = lamp is out)
    beam_a: array<vec4<f32>, 6>,
    // x near px, y far px, z how sure its operator is
    beam_b: array<vec4<f32>, 6>,
    // walls of this floor, metres from the agent, world axes: min xz, max xz
    wall: array<vec4<f32>, 32>,
}
@group(1) @binding(0) var<uniform> g: Gauge;

// coverage of a shape from its signed distance (negative inside)
fn cov(d: f32) -> f32 {
    return clamp(0.5 - d / g.disc.y, 0.0, 1.0);
}
fn over(base: vec4<f32>, rgb: vec3<f32>, a: f32) -> vec4<f32> {
    let out_a = a + base.a * (1.0 - a);
    return vec4<f32>((rgb * a + base.rgb * base.a * (1.0 - a)) / max(out_a, 1e-4), out_a);
}
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let d = b - a;
    return length(p - a - d * clamp(dot(p - a, d) / max(dot(d, d), 1e-6), 0.0, 1.0));
}
// clockwise from up
fn dir(a: f32) -> vec2<f32> {
    return vec2<f32>(sin(a), -cos(a));
}
fn hash(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}
// distance to a line through a and b, positive on the right of a -> b
fn side(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let d = normalize(b - a);
    return (p.x - a.x) * -d.y + (p.y - a.y) * d.x;
}
fn arrow_sd(q: vec2<f32>) -> f32 {
    let p = vec2<f32>(abs(q.x), q.y);
    let tip = vec2<f32>(0.0, g.shape.x);
    let foot = vec2<f32>(g.shape.y, g.shape.z);
    let notch = vec2<f32>(0.0, g.shape.w);
    let edge = min(seg(p, tip, foot), seg(p, foot, notch));
    let inside = side(p, tip, foot) > 0.0 && side(p, foot, notch) > 0.0;
    return select(edge, -edge, inside);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = g.quad.xy + in.uv * g.quad.zw;
    let u = g.arrow.x;
    let paper = g.paper.rgb;
    let ink = g.ink.rgb;
    var c = vec4<f32>(ink, 0.0);
    let r = length(p);
    let on_map = cov(r - g.disc.x + 2.0);

    if on_map > 0.0 {
        // floor plan: walls of this floor as pen lines. No clean paper under them: this quad lies OVER wave 6's disc and would hide his men
        let home = g.misc.x;
        if home > 0.01 {
            let s = sin(g.disc.w);
            let k = cos(g.disc.w);
            let m = p / g.disc.z;
            let w = vec2<f32>(m.x * k + m.y * s, m.y * k - m.x * s);
            var d = 1e6;
            for (var i = 0; i < i32(g.misc.y); i++) {
                let b = g.wall[i];
                let q = abs(w - 0.5 * (b.xy + b.zw)) - 0.5 * (b.zw - b.xy);
                d = min(d, length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0));
            }
            c = over(c, ink, home * cov(d * g.disc.z - 0.6));
        }
        for (var i = 0; i < i32(g.misc.z); i++) {
            let a = g.beam_a[i];
            let b = g.beam_b[i];
            let q = p - a.xy;
            let l = length(q);
            if a.w > 0.0 {
                var t = atan2(q.x, -q.y) - a.z;
                t = t - TAU * floor(t / TAU + 0.5);
                let edge = max((abs(t) - a.w) * l, max(b.x - l, l - b.y));
                let body = cov(edge);
                // printed yellow, hatched along the beam's own direction; the hatching closes as the operator gets sure
                c = over(c, g.light.rgb, 0.55 * body);
                let across = dot(q, vec2<f32>(0.7071, 0.7071)) / (4.6 * u);
                let hatch = abs(fract(across) - 0.5) * 4.6 * u - (0.55 + 1.1 * b.z) * u;
                c = over(c, ink, 0.9 * min(body, cov(hatch)));
                c = over(c, ink, cov(abs(edge) - 0.7 * u));
            }
            // the lamp: paper = burning, ink = out
            c = over(c, ink, cov(l - 4.0 * u));
            c = over(c, paper, select(0.0, cov(l - 2.4 * u), a.w > 0.0));
        }
        if g.seen.x > 0.0 {
            let n = g.seen.y;
            let k = round(atan2(p.x, -p.y) / TAU * n);
            let e = dir(k / n * TAU);
            let long = select(0.0, 5.0 * u, g.seen.w > 0.5);
            let d = seg(p, e * (g.seen.x - long), e * g.seen.x) - 0.5 * g.seen.z;
            c = over(c, paper, 0.9 * cov(d - 1.0 * u));
            c = over(c, ink, cov(d));
        }
    }
    c.a *= on_map;

    // the ghost: head and shoulders cut from paper, bottom edge torn, more and more of it gone
    if g.ghost.z >= 0.0 {
        let q = (p - g.ghost.xy) / u;
        if abs(q.x) < 14.0 && abs(q.y) < 16.0 {
            let foot = 7.0 + 1.6 * abs(fract(q.x / 4.0 + 0.2) * 2.0 - 1.0);
            let head = length(q - vec2<f32>(0.0, -5.0)) - 3.9;
            let wide = 6.6 - 3.0 * pow(clamp((3.0 - q.y) / 4.5, 0.0, 1.0), 2.0);
            let bust = max(abs(q.x) - wide, max(-1.5 - q.y, q.y - foot));
            let man = min(head, bust);
            let gone = hash(floor((q + 40.0) / 2.3) + g.misc.w) < g.ghost.z;
            let keep = select(1.0, 0.0, gone);
            c = over(c, paper, 0.5 * keep * cov((man - 2.6) * u));
            c = over(c, ink, keep * cov((abs(man) - 0.8) * u));
            // hatched, never filled: nobody stands there
            let h = abs(fract((q.x - q.y) / 3.4) - 0.5) * 3.4 - 0.55;
            c = over(c, ink, keep * min(cov(man * u), cov(h * u)));
        }
    }

    // the arrow
    if g.arrow.z > 0.0 {
        // exactly his triangle and one px more, so that a man close by stays in the picture
        let q = p / g.arrow.z;
        let half = (q.y + 8.8) * 0.442 + 1.6;
        c = over(c, paper, cov(max(abs(q.x) - half, max(-10.2 - q.y, q.y - 9.6)) * g.arrow.z));
    }
    if r < 24.0 * u {
        let q = p / u;
        let d = arrow_sd(q) * u;
        c = over(c, paper, cov(d - 2.4 * u));
        c = over(c, ink, cov(d - 1.2 * u));
        c = over(c, paper, min(cov(d + 0.4 * u), cov((g.arrow.y - q.y) * u)));
    }

    // the moon
    let q = p - g.moon.xy;
    let l = length(q);
    let halo = g.arrow.w;
    if l < g.tick.y + 4.0 * u {
        let t = atan2(q.x, -q.y);
        if g.rag.x > 0.0 {
            let x = fract(t / TAU * g.rag.z + g.rag.y);
            let edge = l - g.moon.z * (1.0 + g.rag.x * (1.0 - abs(2.0 * x - 1.0)));
            c = over(c, paper, cov(edge - halo));
            c = over(c, ink, cov(edge));
            c = over(c, g.light.rgb, cov(edge + 1.8 * u));
        } else {
            c = over(c, paper, cov(l - g.moon.z - halo));
        }
        c = over(c, ink, cov(l - g.moon.z));
        // lit side toward the upper right, the way the moon is drawn in every almanac
        let rin = g.moon.z - 2.6 * u;
        let tilt = -0.42;
        let m = vec2<f32>(q.x * cos(tilt) - q.y * sin(tilt), q.x * sin(tilt) + q.y * cos(tilt)) / rin;
        let line = -g.moon.w * sqrt(max(1.0 - m.y * m.y, 0.0));
        c = over(c, paper, min(cov(l - rin), cov((line - m.x) * rin)));
        for (var i = 0; i < 5; i++) {
            let e = dir(g.tick.w + (f32(i) - 2.0) * 0.5410521);
            let on = f32(i) <= g.rag.w;
            let far = select(mix(g.tick.x, g.tick.y, 0.3), g.tick.y, on);
            let d = seg(q, e * (g.tick.x + 0.5 * g.tick.z), e * far) - 0.5 * g.tick.z;
            c = over(c, paper, cov(d - halo));
            c = over(c, ink, cov(d));
        }
    }
    return c;
}
