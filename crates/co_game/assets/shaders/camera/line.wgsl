// Wave 8, C1, lane CAM: a thing between the lens and the agent, printed as pen lines. The edges of its box and a wide
// hatching stay, the faces are thrown away in the main pass AND in the prepass (else his depth test fails behind it).
#ifdef PREPASS_PIPELINE
#import bevy_pbr::prepass_io::{VertexOutput, FragmentOutput}
#else
#import bevy_pbr::forward_io::VertexOutput
#endif
#import bevy_pbr::mesh_view_bindings::view

struct Line {
    // xyz = centre of the box, w = 1 round thing (its rim is drawn, not the edges of its box)
    center: vec4<f32>,
    // xyz = half sizes, w = width of an edge in px at 1080 lines
    half: vec4<f32>,
    // turns world axes into the box's own
    turn: vec4<f32>,
    // rgb ink, w = px between two hatch lines at 1080 lines
    ink: vec4<f32>,
}
@group(2) @binding(0) var<uniform> line: Line;

fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

fn drawn(wp: vec3<f32>, px: vec2<f32>) -> bool {
    let k = view.viewport.w / 1080.0;
    let l = turned(line.turn, wp - line.center.xyz);
    // metres of one pixel here
    let m = max(length(fwidth(wp)) * 0.7, 1e-5);
    let gap = abs(line.half.xyz - abs(l));
    // on an edge two of the three walls of the box are near
    let low = min(gap.x, min(gap.y, gap.z));
    let mid = max(min(gap.x, gap.y), min(max(gap.x, gap.y), gap.z));
    let edge = line.center.w < 0.5 && mid < line.half.w * k * m + 0.004 && low < 0.05;
    let n = normalize(cross(dpdx(wp), dpdy(wp)));
    let rim = line.center.w > 0.5 && abs(dot(n, normalize(view.world_position - wp))) < 0.22;
    let hatch = fract((px.x + px.y) / (line.ink.w * k)) < 1.4 / line.ink.w;
    return edge || rim || hatch;
}

#ifdef PREPASS_PIPELINE
#ifdef PREPASS_FRAGMENT
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    var out: FragmentOutput;
    if (!drawn(in.world_position.xyz, in.position.xy)) { discard; }
#ifdef NORMAL_PREPASS
    out.normal = vec4<f32>(normalize(in.world_normal) * 0.5 + 0.5, 1.0);
#endif
    return out;
}
#else
@fragment
fn fragment(in: VertexOutput) {
    if (!drawn(in.world_position.xyz, in.position.xy)) { discard; }
}
#endif
#else
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    if (!drawn(in.world_position.xyz, in.position.xy)) { discard; }
    return vec4<f32>(line.ink.rgb, 1.0);
}
#endif
