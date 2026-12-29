//! Long frames. On macOS Bevy compiles a pipeline on the render thread the moment something first needs it, so the first
//! explosion, shot or puff of a run paid for all its shaders inside one frame (measured on a cold shader cache: 372 ms for the
//! first scorch mark, 280 to 304 ms for the first tracer, 150 to 180 ms for the first alarm tone).
//! So one speck of every kind of thing that can appear later is drawn far under the map while the level boots, then removed.
//! A new material kind (alpha, cull side, unlit, own shader) that first shows up in play needs a line in `specks`.
//! `CO_WARM=0` = without it. macOS keeps compiled shaders, so a second run looks harmless whatever we do: `CO_COLD=<n>` with a
//! number never used before moves every constant in every shader by n millionths, and the run is as cold as the first ever.
//! QA: `CO_FRAME_LOG=<file>` writes one JSON line per frame: length, what happened, which pipelines were built.
use crate::state::*;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{PipelineCache, PipelineDescriptor};
use bevy::render::view::NoFrustumCulling;
use bevy::render::{Render, RenderApp, RenderSet};
use std::io::Write;
use std::sync::Mutex;
use std::time::Instant;

/// Labels of the pipelines asked for since the last look, and how many there are.
static NEW: Mutex<(Vec<String>, usize)> = Mutex::new((Vec::new(), 0));

/// Lives for the first frames only. Other files add their own specks (`render/smoke.rs`).
#[derive(Component)]
pub struct WarmUp;

/// Rendered frames the specks stay: the harness starts its clock after 30, a player still reads the briefing.
pub const WARM_FRAMES: u32 = 20;

pub fn warm_on() -> bool {
    std::env::var("CO_WARM").map_or(true, |v| v != "0")
}

/// Far under every map, and exempt from culling, so that it is drawn whatever the camera looks at.
pub fn speck() -> impl Bundle {
    (Transform::from_xyz(0.0, -480.0, 0.0).with_scale(Vec3::splat(1e-3)), NoFrustumCulling, NotShadowCaster, WarmUp, Name::new("WarmUp"))
}

fn specks(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let ink = StandardMaterial { base_color: Color::srgba(0.1, 0.1, 0.1, 0.9), unlit: true, ..default() };
    let kinds = [
        // particles, tracers, stars
        StandardMaterial { cull_mode: None, fog_enabled: false, ..ink.clone() },
        // flames, fireballs, sparks of the props
        ink.clone(),
        // scorch marks, prop smoke
        StandardMaterial { alpha_mode: AlphaMode::Blend, ..ink.clone() },
        // debris and falling glass: lit, so RENDER turns them into cel materials
        StandardMaterial { unlit: false, ..ink.clone() },
        StandardMaterial { unlit: false, alpha_mode: AlphaMode::Blend, ..ink },
    ];
    for m in kinds {
        // see-through things throw shadows too, through a pipeline of their own
        let shadow = m.alpha_mode == AlphaMode::Blend;
        let mut e = commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(mats.add(m)), speck()));
        if shadow {
            e.remove::<NotShadowCaster>();
        }
    }
    // a two-sided thing that throws a shadow (NotShadowCaster is part of `speck`)
    let sheet = mats.add(StandardMaterial { cull_mode: None, double_sided: true, ..default() });
    commands.spawn((Mesh3d(cube), MeshMaterial3d(sheet), speck())).remove::<NotShadowCaster>();
    // UI: tiled dots (alarm) and a box shadow, one almost clear pixel each
    let faint = Color::srgba(0.0, 0.0, 0.0, 0.004);
    let px = || Node { position_type: PositionType::Absolute, width: Val::Px(1.0), height: Val::Px(1.0), ..default() };
    let dot = images.add(Image::default());
    commands.spawn((px(), ImageNode { image: dot, color: faint, image_mode: NodeImageMode::Tiled { tile_x: true, tile_y: true, stretch_value: 1.0 }, ..default() }, WarmUp));
    commands.spawn((px(), BoxShadow::new(faint, Val::Px(0.0), Val::Px(0.0), Val::Px(0.0), Val::Px(1.0)), WarmUp));
}

/// Tracers and darts are gizmo lines. Then everything goes.
fn cool(mut n: Local<u32>, mut commands: Commands, mut gizmos: Gizmos, q: Query<Entity, With<WarmUp>>) {
    *n += 1;
    if *n < WARM_FRAMES {
        gizmos.line(Vec3::Y * -480.0, Vec3::new(0.01, -480.0, 0.0), Color::BLACK);
    } else if *n == WARM_FRAMES {
        for e in &q {
            commands.entity(e).despawn();
        }
    }
}

/// Every plain decimal of a shader x (1 + n / 1e6): the same picture, but nothing the system has ever compiled.
fn salted(src: &str, n: u32) -> String {
    let b = src.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'.';
    let (mut out, mut i) = (String::with_capacity(src.len() * 2), 0);
    while i < b.len() {
        let end = i + b[i..].iter().take_while(|c| word(**c)).count();
        let t = &src[i..end.max(i)];
        let decimal = t.contains('.') && t.bytes().all(|c| c.is_ascii_digit() || c == b'.') && t.as_bytes()[0] != b'.' && !t.ends_with('.');
        match t.parse::<f64>() {
            Ok(v) if decimal && v > 0.0 => out.push_str(&format!("{:.9}", v * (1.0 + n as f64 * 1e-6))),
            _ => out.push_str(t),
        }
        i = end;
        // everything that is no word, up to the next one
        let gap = b[i..].iter().take_while(|c| !word(**c)).count();
        out.push_str(&src[i..i + gap]);
        i += gap;
    }
    out
}

fn salt(mut ev: EventReader<AssetEvent<Shader>>, mut shaders: ResMut<Assets<Shader>>, mut done: Local<bevy::platform::collections::HashSet<AssetId<Shader>>>) {
    let n: u32 = std::env::var("CO_COLD").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let ids: Vec<_> = shaders.ids().chain(ev.read().filter_map(|e| if let AssetEvent::Added { id } = e { Some(*id) } else { None })).collect();
    for id in ids {
        if !done.insert(id) {
            continue;
        }
        let Some(s) = shaders.get_mut(id) else { continue };
        if let bevy::render::render_resource::Source::Wgsl(w) = &s.source {
            s.source = bevy::render::render_resource::Source::Wgsl(salted(w, n).into());
        }
    }
}

pub struct WarmPlugin;

impl Plugin for WarmPlugin {
    fn build(&self, app: &mut App) {
        if warm_on() {
            app.add_systems(PostStartup, specks).add_systems(Update, cool);
        }
        if std::env::var("CO_COLD").is_ok() {
            app.add_systems(First, salt);
        }
        if std::env::var("CO_FRAME_LOG").is_ok() {
            app.add_systems(Last, frame_log);
            if let Some(r) = app.get_sub_app_mut(RenderApp) {
                r.add_systems(Render, watch_pipelines.in_set(RenderSet::Cleanup));
            }
        }
    }
}

fn watch_pipelines(cache: Res<PipelineCache>, mut seen: Local<usize>) {
    let names: Vec<String> = cache
        .pipelines()
        .skip(*seen)
        .map(|p| match &p.descriptor {
            PipelineDescriptor::RenderPipelineDescriptor(d) => {
                let defs = |v: &[bevy::render::render_resource::ShaderDefVal]| v.iter().map(|d| format!("{d:?}")).collect::<Vec<_>>().join(" ");
                let path = |h: &Handle<Shader>| h.path().map_or(format!("{:?}", h.id()), |p| p.to_string());
                let frag = d.fragment.as_ref().map_or(String::new(), |f| format!("{} {:?} | {}", path(&f.shader), f.targets.iter().flatten().map(|t| (t.format, t.blend.is_some())).collect::<Vec<_>>(), defs(&f.shader_defs)));
                format!("{} cull {:?} {} attributes, {}", d.label.as_deref().unwrap_or("?"), d.primitive.cull_mode, d.vertex.buffers.first().map_or(0, |b| b.attributes.len()), frag)
            }
            PipelineDescriptor::ComputePipelineDescriptor(d) => d.label.as_deref().unwrap_or("compute").to_string(),
        })
        .collect();
    *seen += names.len();
    if let Ok(mut n) = NEW.lock() {
        n.1 = *seen;
        n.0.extend(names);
    }
}

#[allow(clippy::too_many_arguments)]
fn frame_log(
    time: Res<Time>,
    mut last: Local<Option<Instant>>,
    mut file: Local<Option<std::fs::File>>,
    mut n: Local<u64>,
    mut sim: EventReader<SimEvent>,
    mut blasts: EventReader<Explosion>,
    tel: Res<Telemetry>,
) {
    let now = Instant::now();
    let ms = last.map_or(0.0, |l| now.duration_since(l).as_secs_f64() * 1000.0);
    *last = Some(now);
    let f = file.get_or_insert_with(|| std::fs::File::create(std::env::var("CO_FRAME_LOG").unwrap_or_default()).expect("CO_FRAME_LOG"));
    let mut what: Vec<&str> = sim
        .read()
        .filter_map(|e| match &e.0 {
            co_core::GameEvent::ShotFired { .. } => Some("shot"),
            co_core::GameEvent::Impact { .. } => Some("impact"),
            co_core::GameEvent::SmokeDeployed { .. } => Some("smoke"),
            co_core::GameEvent::BodyHit { .. } => Some("hit"),
            co_core::GameEvent::Destroyed { .. } => Some("destroyed"),
            _ => None,
        })
        .collect();
    what.extend(blasts.read().map(|_| "explosion"));
    what.dedup();
    let (names, total) = NEW.lock().map(|mut p| (std::mem::take(&mut p.0), p.1)).unwrap_or_default();
    let on = tel.counters.get("fx_impact_on").copied().unwrap_or(0.0);
    let _ = writeln!(f, "{}", serde_json::json!({"n": *n, "t": time.elapsed_secs(), "ms": ms, "what": what, "impact_on": on, "new": names, "pipelines": total}));
    *n += 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn salt_moves_decimals_and_nothing_else() {
        let src = "// v1.2 \u{e9}\n#import a::b\nlet x = a.xy * 0.5 - vec2(1.0, 0.0) + 1e-4 + b2.0x + 3u; // 2.5f";
        let s = salted(src, 1_000_000);
        assert_eq!(s, "// v1.2 \u{e9}\n#import a::b\nlet x = a.xy * 1.000000000 - vec2(2.000000000, 0.0) + 1e-4 + b2.0x + 3u; // 2.5f");
    }
}
