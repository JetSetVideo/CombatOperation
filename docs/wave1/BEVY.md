# Bevy 0.16 notes for this repo (verified against code that compiles here)

Source of truth when unsure: grep the registry sources, e.g.
`grep -rn "pub struct VolumetricFog" ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/bevy_pbr-0.16.1/src`
All bevy sub-crates live at `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/bevy_*-0.16.1/`.
Official 0.16 examples (render/post-process/materials):
`https://raw.githubusercontent.com/bevyengine/bevy/v0.16.1/examples/shader/post_processing.rs`,
`.../examples/shader/extended_material.rs`, `.../examples/shader/shader_material.rs`,
`.../examples/3d/volumetric_fog.rs`, `.../examples/3d/fog_volumes.rs`, `.../examples/ui/render_ui_to_texture.rs`,
`.../examples/3d/render_to_texture.rs`, `.../assets/shaders/*.wgsl` (same tag). Fetch with `web_extract` or `curl -sL`.

## Idioms that compile here
- glam is shared: `co_core::Vec3` IS `bevy::prelude::Vec3` (glam 0.29.3 in both).
- `Query::single()` / `single_mut()` return `Result` → `let Ok(x) = q.single() else { return };`
- Events: `EventWriter<T>::write(e)`, `EventReader<T>::read()`. Reading AND writing `SimEvent` in one system:
  use `crate::state::SimBus` (`read_new()`, `emit()`), never EventReader+EventWriter of the same type.
- `Children::iter()` yields `Entity` (not `&Entity`).
- Spawning meshes: `(Mesh3d(meshes.add(Cuboid::new(x,y,z))), MeshMaterial3d(mats.add(StandardMaterial{..})), Transform)`.
  Primitives: `Cuboid`, `Capsule3d::new(radius, length)`, `Sphere::new(r)`, `Cylinder::new(r,h)`, `Plane3d::default().mesh().size(w,h)`.
- Camera (camera.rs): `Camera3d`, `Camera { hdr: true, .. }`, `Projection::Perspective(..)`, `Tonemapping`,
  `bevy::core_pipeline::bloom::Bloom`, `bevy::pbr::{DistanceFog, FogFalloff}`. RENDER adds its own components to the
  camera entity on `Added<MainCamera>` (prepass: `bevy::core_pipeline::prepass::{DepthPrepass, NormalPrepass}`).
- Volumetrics (0.16): camera gets `bevy::pbr::VolumetricFog { .. }`, lights get `VolumetricLight`, fog lives in a
  `FogVolume` entity with a scaled `Transform`.
- UI: `Node { position_type: PositionType::Absolute, left/top: Val::Px(..), .. }`, `BackgroundColor`, `BorderColor`,
  `Outline`, `Text::new(..)` + `TextFont { font: asset_server.load("fonts/Bangers-Regular.ttf"), font_size, .. }` +
  `TextColor`, update text with `text.0 = ..`. `ImageNode::new(handle)` for images/render targets.
- Screenshots are taken by the harness only (`Screenshot::primary_window()` + `save_to_disk`).
- Gizmos: `mut gizmos: Gizmos` → `gizmos.line(a, b, color)`, `gizmos.sphere(Isometry3d::from_translation(p), r, color)`.
- Time: `time.delta_secs()`; real time `Res<Time<Real>>`.
- Input (INPUT lane, parent for now): `ButtonInput<KeyCode>` are PHYSICAL positions → `KeyW` is `Z` on AZERTY.
  Gamepads are entities: `Query<&Gamepad>`, `pad.get(GamepadAxis::LeftStickX)`, `pad.just_pressed(GamepadButton::South)`.
- Assets load from `crates/co_game/assets/` (absolute path set in main.rs). Fonts available:
  `fonts/Bangers-Regular.ttf` (onomatopoeia/SFX), `fonts/ComicNeue-Bold.ttf` + `ComicNeue-Regular.ttf` (HUD/dialogue),
  `fonts/PermanentMarker-Regular.ttf` (hand lettering), `fonts/SpecialElite-Regular.ttf` (typewriter dossiers).
  The default Bevy font lacks glyphs like `°`.
- Ordering inside your set: `.in_set(CoSet::X)`; chain your own systems with `.chain()`.
- Startup ordering: WORLD builds in `PreStartup`; spawners use `Startup`; anything that needs spawned actors uses
  `PostStartup` or reacts to `Added<T>`.
