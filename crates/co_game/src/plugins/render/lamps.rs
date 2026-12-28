//! Lamps as one object (wave 6, F2): the drawn cone, who casts a shadow map, who gets an ink shadow. `WorldLights` is the
//! only list: DESTRUCTION/PROPS switch a lamp off or break it there, and cone, shadow and ink shadow follow in the same frame.
use super::*;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, NotShadowCaster, NotShadowReceiver};
use bevy::render::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

const BEAM_SHADER: &str = "shaders/render/beam.wgsl";

/// Lamp spots that may cast a shadow map at once (nearest to the player). `CO_LAMP_MAPS=0..2`.
pub const LAMP_MAPS: usize = 2;
/// Lamps next in line whose body shadows are drawn in ink.
pub const LAMP_INKS: usize = 4;
/// A lamp farther than this from the player casts nothing, metres.
const SHADOW_REACH: f32 = 26.0;
/// A caster keeps its place until another lamp is this much nearer, metres.
const HYSTERESIS: f32 = 1.5;
/// Longest drawn beam, metres.
const BEAM_MAX: f32 = 24.0;

/// Index of a light entity in `WorldLights.lights` (lamps are only ever appended there).
#[derive(Component, Clone, Copy)]
pub struct LampRef(pub usize);

#[derive(Component)]
pub struct LampCone(usize);

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct BeamMaterial {
    #[uniform(0)]
    pub col: Vec4,
    #[uniform(0)]
    pub p: Vec4,
}

impl Material for BeamMaterial {
    fn fragment_shader() -> ShaderRef {
        BEAM_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
    /// Far walls only: one layer per shell, and the beam is still there when the camera stands inside it.
    fn specialize(_: &MaterialPipeline<Self>, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = Some(Face::Front);
        Ok(())
    }
}

pub struct LampPlugin;

impl Plugin for LampPlugin {
    fn build(&self, app: &mut App) {
        // pick_casters owns `draws_shadow` and the shadow maps only while F2 is on
        app.add_plugins(MaterialPlugin::<BeamMaterial> { prepass_enabled: false, shadows_enabled: false, ..default() })
            .add_systems(Update, (bind_lamps, pick_casters.run_if(|| !w6_off("F2")), show_cones).chain().after(CoSet::Destruction).before(CoSet::Camera));
    }
}

/// Beam strength per weather. The council asked for 0.10 clear and 0.16 rain; beside a lamp in clear air nobody saw that
/// (review by PROPS, sheet `beam_*`), so clear is 0.20 and rain 0.22. Snow 0.24 and fog 0.32 are the council's.
pub fn beam_strength(w: co_world::Weather) -> f32 {
    use co_world::Weather as W;
    match w {
        W::Clear | W::Overcast => 0.20,
        W::Rain | W::Storm => 0.22,
        W::Snow => 0.24,
        W::Fog => 0.32,
    }
}

/// Which lamps cast: `cand` = (index, distance to the player, may use a map). The nearest `maps` mappable ones get a map, the
/// next `inks` of the rest an ink shadow. A lamp that has a map now counts as `HYSTERESIS` nearer.
pub fn choose_casters(cand: &[(usize, f32, bool)], now: &[usize], maps: usize, inks: usize) -> (Vec<usize>, Vec<usize>) {
    let mut c: Vec<(usize, f32, bool)> = cand.iter().map(|&(i, d, m)| (i, if now.contains(&i) { d - HYSTERESIS } else { d }, m)).filter(|c| c.1 < SHADOW_REACH).collect();
    c.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    let map: Vec<usize> = c.iter().filter(|c| c.2).take(maps).map(|c| c.0).collect();
    let ink = c.iter().filter(|c| !map.contains(&c.0)).take(inks).map(|c| c.0).collect();
    (map, ink)
}

/// Open cone (no base: a disc would fight the ground), apex end at the origin, along -Z. Two shells, uv.x = shell.
fn beam_mesh(len: f32, outer: f32) -> Mesh {
    const N: usize = 40;
    let (mut pos, mut nor, mut uv, mut idx) = (vec![], vec![], vec![], vec![]);
    for (shell, k) in [(0.0f32, 1.0f32), (1.0, 0.6)] {
        let base = pos.len() as u32;
        for i in 0..=N {
            let (s, c) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            for v in [0.0f32, 1.0] {
                let r = (0.12 + (len * outer.tan() - 0.12).max(0.0) * v) * k;
                pos.push([c * r, s * r, -len * v]);
                nor.push([c, s, 0.0]);
                uv.push([shell, v]);
            }
        }
        for i in 0..N as u32 {
            let a = base + i * 2;
            idx.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

/// Length along the axis at which the whole rim has met floor or wall.
fn beam_len(solids: &WorldSolids, at: Vec3, rot: Quat, outer: f32, range: f32) -> f32 {
    let mut len = 1.0f32;
    for i in 0..9 {
        let (s, c) = (i as f32 / 8.0 * std::f32::consts::TAU).sin_cos();
        let t = if i == 8 { 0.0 } else { outer.tan() };
        let dir = rot * Vec3::new(c * t, s * t, -1.0).normalize();
        // start outside the lamp's own glass
        let ray = co_core::Ray::new(at + dir * 0.3, dir);
        let far = range / dir.dot(rot * Vec3::NEG_Z).max(0.1);
        let hit = solids.raycast(&ray, far).map_or(far, |h| h.1.t_enter).min(solids.ground_ray(&ray, far).map_or(far, |h| h.1.t_enter));
        len = len.max((hit + 0.3) * dir.dot(rot * Vec3::NEG_Z));
    }
    len.min(BEAM_MAX)
}

/// New level lamps get their index in the registry and, if they are spots, their cone.
#[allow(clippy::too_many_arguments)]
fn bind_lamps(
    mut commands: Commands,
    look: Res<RenderLook>,
    script: Res<NightScript>,
    env: Res<Environment>,
    wl: Res<WorldLights>,
    solids: Res<WorldSolids>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<BeamMaterial>>,
    new: Query<(Entity, &Name, &Transform, Option<&SpotLight>), (Or<(With<PointLight>, With<SpotLight>)>, Without<LampRef>, Without<MuzzleLight>)>,
) {
    for (e, name, tf, spot) in &new {
        if !name.as_str().starts_with("Lamp") {
            continue;
        }
        let Some(i) = wl.lights.iter().position(|l| l.pos.distance(tf.translation) < 0.02) else { continue };
        commands.entity(e).insert(LampRef(i));
        let lit = look.night || wl.sky < 0.68; // dusk and dawn too, never under a day sun
        let (Some(s), true, false) = (spot, lit, w6_off("F2")) else { continue };
        let c = lin3(s.color);
        let len = beam_len(&solids, tf.translation, tf.rotation, s.outer_angle, s.range);
        // The grade multiplies night pages by `gain`: the beam is a printed value, so take it out again. Long flood beams
        // fill the frame and get less.
        // CO_LIGHT_BEAM=<factor>: stronger or weaker beams, for A/B captures
        let test = std::env::var("CO_LIGHT_BEAM").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
        let k = test * beam_strength(env.weather) / script.gain.max(0.5) * if look.night { 1.0 } else { 0.6 } * (8.0 / len).clamp(0.12, 1.0);
        commands.spawn((
            Mesh3d(meshes.add(beam_mesh(len, s.outer_angle))),
            MeshMaterial3d(mats.add(BeamMaterial { col: (c / c.max_element().max(1e-3)).extend(k), p: Vec4::new(0.35, 9.0, 0.0, 0.0) })),
            *tf,
            NotShadowCaster,
            NotShadowReceiver,
            LampCone(i),
            Name::new(format!("Beam#{i}")),
        ));
    }
}

/// A cone is there exactly while its lamp burns.
fn show_cones(wl: Res<WorldLights>, mut cones: Query<(&LampCone, &mut Visibility)>, mut tel: ResMut<Telemetry>) {
    let mut on = 0;
    for (c, mut vis) in &mut cones {
        let lit = wl.lights.get(c.0).is_some_and(|l| l.src().on);
        on += lit as u32;
        vis.set_if_neq(if lit { Visibility::Inherited } else { Visibility::Hidden });
    }
    tel.set("lamp_cones", on as f64);
}

/// The nearest one or two burning spots cast a shadow map, the next lamps an ink shadow; written to `draws_shadow`, which
/// the guards read, so a shadow counts for them exactly when it is drawn.
fn pick_casters(
    time: Res<Time<Real>>,
    mut wl: ResMut<WorldLights>,
    player: Query<&Transform, With<Player>>,
    mut spots: Query<(&LampRef, &mut SpotLight)>,
    mut tel: ResMut<Telemetry>,
    mut st: Local<(f32, Vec<usize>, Option<usize>)>,
) {
    let t0 = std::time::Instant::now();
    let maps = *st.2.get_or_insert_with(|| std::env::var("CO_LAMP_MAPS").ok().and_then(|v| v.parse().ok()).unwrap_or(LAMP_MAPS).min(2));
    let now = time.elapsed_secs();
    // a lamp that just died gives its place away at once
    if now - st.0 < 0.3 && st.1.iter().all(|&i| wl.lights.get(i).is_some_and(|l| l.src().on)) {
        return;
    }
    st.0 = now;
    let Ok(p) = player.single() else { return };
    let mappable: Vec<usize> = spots.iter().map(|s| s.0.0).collect();
    let day = wl.sky >= 0.68;
    let cand: Vec<(usize, f32, bool)> = wl.lights.iter().enumerate().filter(|(_, l)| l.src().on && !day).map(|(i, l)| (i, l.pos.distance(p.translation), mappable.contains(&i))).collect();
    let (map, ink) = choose_casters(&cand, &st.1, maps, LAMP_INKS);
    for (r, mut s) in &mut spots {
        let on = map.contains(&r.0);
        if s.shadows_enabled != on {
            s.shadows_enabled = on;
        }
    }
    for (i, l) in wl.lights.iter_mut().enumerate() {
        l.draws_shadow = if map.contains(&i) { LampShadow::Map } else if ink.contains(&i) { LampShadow::Ink } else { LampShadow::None };
    }
    tel.set("spot_casters", map.len() as f64);
    tel.set("ink_lamps", ink.len() as f64);
    tel.set("light_casters_us", t0.elapsed().as_secs_f64() * 1e6);
    st.1 = map;
}

// ------------------------------------------------------------------ ink shadows

/// (actor, lamp) pairs drawn at once, and the actors behind them.
pub const INK_PAIRS: usize = 4;
pub const INK_ACTORS: usize = 2;
/// The council asked for the 16 largest; without neck, forearms and hands the outline fell apart into islands.
pub const INK_CAPS: usize = 32;
/// Guards this near to the agent show their ink shadow too (STEALTH-8).
const GUARD_SHADOW_M: f32 = 10.0;

/// The ink shadows of this frame, in the layout of grade.wgsl.
#[derive(Clone, Copy)]
pub struct InkShadows {
    /// per pair: lamp xyz + range | cone axis + cos outer (-2 = all round) | strength, actor, cos inner, 0
    pub pairs: [[Vec4; 3]; INK_PAIRS],
    /// per actor: bounding sphere
    pub balls: [Vec4; INK_ACTORS],
    /// per actor: up to 32 capsules (a + radius | b)
    pub caps: [[[Vec4; 2]; INK_CAPS]; INK_ACTORS],
    pub n: usize,
}

/// The lamps with `draws_shadow == Ink` that light `at`, strongest first, with their share 0..1.
pub fn ink_lamps(wl: &WorldLights, at: Vec3, seen: impl Fn(Vec3) -> bool) -> Vec<(usize, f32)> {
    let mut v: Vec<(usize, f32)> = wl
        .lights
        .iter()
        .enumerate()
        .filter(|(_, l)| l.draws_shadow == LampShadow::Ink && l.src().on)
        .map(|(i, l)| (i, lamp_light(l.intensity, l.pos.distance(at), l.range, l.cone.map_or(1.0, |c| c.factor(l.pos, at)))))
        .filter(|(i, k)| *k > 0.04 && seen(wl.lights[*i].pos))
        .collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

/// A shadow a guard may notice is ALWAYS drawn, and before any other: the lamp BRAIN names goes to the front even when the
/// agent's chest is hidden from it (his feet may be lit). Lamps with a shadow map draw their own.
fn noticed_first(lamps: &mut Vec<(usize, f32)>, wl: &WorldLights, cast: Option<&CastShadow>) {
    let Some((src, k)) = cast.filter(|c| c.strength > 0.0).and_then(|c| Some((c.source?, c.strength))) else { return };
    if wl.lights.get(src).is_some_and(|l| l.draws_shadow == LampShadow::Ink && l.src().on) {
        let k = lamps.iter().find(|l| l.0 == src).map_or(k, |l| l.1);
        lamps.retain(|l| l.0 != src);
        lamps.insert(0, (src, k));
    }
}

/// Fill the ink shadows: the agent's (the lamp BRAIN's `CastShadow` names comes first), then those of the nearest guard.
pub fn ink_shadows(wl: &WorldLights, solids: &WorldSolids, actors: &[(Vec3, &HitboxSet, Option<&CastShadow>)]) -> InkShadows {
    let mut out = InkShadows { pairs: [[Vec4::ZERO; 3]; INK_PAIRS], balls: [Vec4::ZERO; INK_ACTORS], caps: [[[Vec4::ZERO; 2]; INK_CAPS]; INK_ACTORS], n: 0 };
    if !wl.lights.iter().any(|l| l.draws_shadow == LampShadow::Ink) {
        return out;
    }
    for (a, (feet, hb, cast)) in actors.iter().take(INK_ACTORS).enumerate() {
        let chest = *feet + Vec3::Y * 1.1;
        let mut caps: Vec<&co_core::Capsule> = hb.parts.iter().map(|p| &p.1).collect();
        caps.sort_by(|a, b| (b.radius * (b.a.distance(b.b) + b.radius)).total_cmp(&(a.radius * (a.a.distance(a.b) + a.radius))));
        caps.truncate(INK_CAPS);
        let seen = |lamp: Vec3| {
            let d = lamp - chest;
            solids.raycast(&co_core::Ray::new(chest, d.normalize_or(Vec3::Y)), (d.length() - 0.3).max(0.0)).is_none()
        };
        let lamps = &mut ink_lamps(wl, chest, seen);
        noticed_first(lamps, wl, *cast);
        lamps.truncate(if a == 0 { 2 } else { INK_PAIRS - out.n });
        if caps.is_empty() || lamps.is_empty() {
            continue;
        }
        let (lo, hi) = caps.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), c| (l.min(c.a.min(c.b) - c.radius), h.max(c.a.max(c.b) + c.radius)));
        out.balls[a] = ((lo + hi) * 0.5).extend((hi - lo).length() * 0.5);
        for (k, c) in caps.iter().enumerate() {
            out.caps[a][k] = [c.a.extend(c.radius), c.b.extend(0.0)];
        }
        for &(i, k) in lamps.iter() {
            if out.n == INK_PAIRS {
                break;
            }
            let l = &wl.lights[i];
            let (axis, ci) = l.cone.map_or((Vec4::new(0.0, -1.0, 0.0, -2.0), -1.0), |c| (c.dir.extend(c.outer.cos()), c.inner.cos()));
            out.pairs[out.n] = [l.pos.extend(l.range), axis, Vec4::new((k * 6.0).clamp(0.45, 1.0), a as f32, ci, 0.0)];
            out.n += 1;
        }
    }
    out
}

/// The agent, then the living guards near him, nearest first.
pub fn shadow_actors<'a>(player: Option<(Vec3, &'a HitboxSet, Option<&'a CastShadow>)>, bots: impl Iterator<Item = (Vec3, &'a HitboxSet, Option<&'a CastShadow>)>) -> Vec<(Vec3, &'a HitboxSet, Option<&'a CastShadow>)> {
    let Some(p) = player else { return vec![] };
    let mut near: Vec<_> = bots.filter(|b| b.0.distance(p.0) < GUARD_SHADOW_M).collect();
    near.sort_by(|a, b| a.0.distance_squared(p.0).total_cmp(&b.0.distance_squared(p.0)));
    let mut v = vec![p];
    v.extend(near.into_iter().take(INK_ACTORS - 1));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_spots_cast_and_keep_their_place() {
        let c = [(0, 9.0, true), (1, 4.0, false), (2, 7.0, true), (3, 8.0, true), (4, 40.0, true)];
        let (map, ink) = choose_casters(&c, &[], 2, 4);
        assert_eq!((map, ink), (vec![2, 3], vec![1, 0]));
        // 1.0 m nearer is not enough to take a place, 2.0 m is
        assert_eq!(choose_casters(&[(0, 9.0, true), (3, 8.0, true)], &[0], 1, 4).0, vec![0]);
        assert_eq!(choose_casters(&[(0, 9.0, true), (3, 7.0, true)], &[0], 1, 4).0, vec![3]);
        // never both kinds, never without a lamp in reach
        assert_eq!(choose_casters(&[(4, 40.0, true)], &[], 2, 4), (vec![], vec![]));
    }

    #[test]
    fn a_dead_lamp_draws_no_ink_shadow() {
        let mut l = WorldLight::new(Vec3::new(0.0, 4.0, 0.0), 1.0, 15.0, None);
        l.draws_shadow = LampShadow::Ink;
        l.cone = Some(co_ai::Cone { dir: Vec3::NEG_Y, inner: 0.4, outer: 0.7 });
        let mut wl = WorldLights { lights: vec![l], ..default() };
        let at = Vec3::new(1.0, 1.1, 0.0);
        assert_eq!(ink_lamps(&wl, at, |_| true).len(), 1);
        assert!(ink_lamps(&wl, at + Vec3::X * 4.0, |_| true).is_empty(), "outside the drawn cone");
        assert!(ink_lamps(&wl, at, |_| false).is_empty(), "behind a wall");
        // what BRAIN lets a guard notice is drawn first, seen from the chest or not; never for a lamp with a map
        let cast = CastShadow { source: Some(0), strength: 0.4, ..default() };
        let mut v = vec![(7, 0.9)];
        noticed_first(&mut v, &wl, Some(&cast));
        assert_eq!(v, vec![(0, 0.4), (7, 0.9)]);
        wl.lights[0].draws_shadow = LampShadow::Map;
        noticed_first(&mut v, &wl, Some(&cast));
        assert_eq!(v.len(), 2);
        wl.lights[0].draws_shadow = LampShadow::Ink;
        wl.lights[0].broken = true;
        assert!(ink_lamps(&wl, at, |_| true).is_empty());
    }
}
