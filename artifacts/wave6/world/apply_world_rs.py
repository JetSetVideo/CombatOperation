#!/usr/bin/env python3
"""WORLD -> LIGHT: two edits for crates/co_game/src/plugins/world.rs. Run from the repo root; refuses if a place is not found exactly once.
1. patch_skirt: the side walls of a HeightPatch are wound inside out and get culled. 2. draw LevelDef.grown (rows I1 I2 I3)."""
P = 'crates/co_game/src/plugins/world.rs'
s = open(P).read()
EDITS = [
    ("            quad(t, [a, b, b.with_y(0.0), a.with_y(0.0)]);", "            quad(t, [b, a, a.with_y(0.0), b.with_y(0.0)]);"),
    ("    // --- interactives: InteractiveC + mesh", '    // --- grown things (wave 6, I1 far ring, I2 boats, I3 plants): one mesh per kind, one white material, colours in the vertices\n    if !def.grown.is_empty() {\n        let mut m = pbr(co_core::MaterialId::Wood, Color::WHITE);\n        // Leaves carry the normal of the crown they sit on: draw both sides, never flip.\n        (m.cull_mode, m.double_sided) = (None, false);\n        let mat = mats.add(m);\n        // The far landscape (I1): flat paper tones, no fog, no shadow.\n        let far = mats.add(StandardMaterial { base_color: Color::WHITE, unlit: true, fog_enabled: false, cull_mode: None, ..default() });\n        let mut kinds: HashMap<co_world::grown::Grown, Handle<Mesh>> = HashMap::new();\n        for g in &def.grown {\n            let mesh = kinds.entry(g.what).or_insert_with(|| meshes.add(grown_mesh(g.what.mesh()))).clone();\n            let ring = matches!(g.what, co_world::grown::Grown::Ring(_));\n            let mut e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(if ring { far.clone() } else { mat.clone() }), Transform { translation: g.pos, rotation: g.quat(), scale: Vec3::splat(g.scale) }, Name::new(format!("Grown {:?}", g.what))));\n            if ring {\n                e.insert(bevy::pbr::NotShadowCaster);\n            }\n        }\n        telemetry.set("world_grown", def.grown.len() as f64);\n    }\n\n' + "    // --- interactives: InteractiveC + mesh"),
    ("#[allow(clippy::too_many_arguments)]\nfn build_level(", '/// Vertex-coloured mesh of `co_world::grown`.\nfn grown_mesh(m: co_world::grown::GrownMesh) -> Mesh {\n    use bevy::render::mesh::{Indices, PrimitiveTopology};\n    let uv: Vec<[f32; 2]> = m.pos.iter().map(|p| [p[0] + p[2], p[1]]).collect();\n    Mesh::new(PrimitiveTopology::TriangleList, bevy::render::render_asset::RenderAssetUsages::default())\n        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.pos)\n        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.nrm)\n        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, m.rgba)\n        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)\n        .with_inserted_indices(Indices::U32(m.idx))\n}\n\n' + "#[allow(clippy::too_many_arguments)]\nfn build_level("),
]
for a, _ in EDITS:
    assert s.count(a) == 1, ('not found once', a[:60], s.count(a))
for a, b in EDITS:
    s = s.replace(a, b)
open(P, 'w').write(s)
print('patched', P)
