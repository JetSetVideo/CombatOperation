// Lamp cone (wave 6, F2): a printed beam. Two flat tones (outer and inner shell) and a dot screen that thins toward the
// ground; never a gradient, never ray-marched. Additive, so the cel band in alpha stays what the surface behind wrote.
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

struct Beam {
    // rgb colour (linear), a = strength
    col: vec4<f32>,
    // x where the dots start (share of the length), y dot cell (px at 1800 rows), zw reserved
    p: vec4<f32>,
}
@group(2) @binding(0) var<uniform> beam: Beam;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // uv.x: shell (0 outer, 1 inner), uv.y: 0 at the lamp .. 1 at the ground
    let ink = clamp(1.0 - (in.uv.y - beam.p.x) / max(1.0 - beam.p.x, 0.01), 0.0, 1.0);
    let cell = beam.p.y * view.viewport.w / 1800.0;
    let q = vec2<f32>(in.position.x + in.position.y, in.position.y - in.position.x) * 0.70710678 / cell;
    let d = length(fract(q) - vec2<f32>(0.5)) * cell;
    // the dot covers the whole cell at ink = 1 and is gone at 0
    let r = 0.72 * cell * sqrt(ink);
    let dot = 1.0 - smoothstep(r - 0.6, r + 0.6, d);
    return vec4<f32>(beam.col.rgb * beam.col.a * dot * mix(1.0, 1.3, step(0.5, in.uv.x)), 0.0);
}
