//! Wave 8, lane LIGHT. L1 L2: how lit the agent is and from where a guard would suspect him. L3: searchlights.
//!
//! * A searchlight is one `WorldLight` whose cone MOVES, one drawn `SpotLight` with the same cone, one `InteractiveC` lamp on the
//!   power graph. So guards, meter, picture, bullets and switches meet the lamps they knew in wave 6: a round breaks the
//!   lens (`destruction/lamps.rs`), a cut cable or an open switch puts it out (`sync_power`), nobody here flips `on`.
//! * Frame: `turn` between RIG and AI (the light is in place before the guards read it), `measure` after AI.
//! * Law: `co_ai::{beam, exposure}`. Places: `co_world::maps::beams8`.
//!
//! Hooks: `CO_BEAM_AIM=x,y,z` every beam rests on that ground point; `CO_BEAM_LUMENS=<factor>` drawn light only. Telemetry: `beam_*`, `expo_*`.
use crate::state::*;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use co_ai::beam::{touch, BeamLaw, BeamPath, BeamState};
use co_ai::exposure::{points, seen_from, ExposureLaw, Shown, Watcher};
use co_core::{EntityId, MaterialId, Ray, RayHit};
use co_world::maps::beams8::{beams, BeamDef};
use co_world::InteractiveKind;

/// First id of a run-time lamp (SWITCH uses 80000).
const FIRST_ID: u32 = 88_000;
/// Actor id of `LevelDef::bots[0]` (`bots.rs::spawn_bots`).
const FIRST_BOT: u32 = 100;
/// Fall-off of these lamps in `light_level_at` (`(1 - d / this)^2`), m: a narrow beam loses little on its way, 0.89 of its light is
/// left at 45 m and 0.81 at 80 m. How far it reaches at all is `BeamDef::range`.
const FALL_M: f32 = 800.0;
/// A searchlight casts a shadow map while its pool or its lamp is this near to the agent, m.
const MAP_M: f32 = 45.0;
/// Nearer than this to the lamp nothing throws a shadow, m. M5's lamps stand 25 cm over the roof of their own tower: it filled the
/// whole map, and no pool was drawn where the guards' law had him fully lit.
const OWN_ROOF_M: f32 = 2.5;
/// Guards farther than this do not make a silhouette, m.
const SIL_M: f32 = 40.0;
/// `seen_from_m` is searched this often, s.
const SEEN_EVERY_S: f32 = 0.1;

pub struct BeamsPlugin;

impl Plugin for BeamsPlugin {
    fn build(&self, app: &mut App) {
        if !w8_off("L3") {
            app.init_resource::<Heads>()
                .add_systems(Startup, spawn)
                .add_systems(PostStartup, on_the_fuse)
                .add_systems(Update, turn.after(CoSet::Rig).before(CoSet::Ai))
                .add_systems(Update, shadow_maps.in_set(CoSet::Camera));
        }
        if !w8_off("L1") {
            app.add_systems(Update, measure.after(CoSet::Ai).before(CoSet::Combat));
        }
    }
}

struct Sight<'a>(&'a WorldSolids);

impl co_ai::Occluder for Sight<'_> {
    fn first_hit(&self, ray: &Ray, max_t: f32) -> Option<(MaterialId, RayHit)> {
        self.0.raycast(ray, max_t).map(|(i, h)| (self.0.solids[i].material, h))
    }
}

struct Head {
    def: BeamDef,
    path: BeamPath,
    state: BeamState,
    /// Index in `WorldLights.lights`.
    light: usize,
    /// Lens = the `InteractiveC` lamp. Barrel and spot are its children.
    lens: Entity,
    spot: Entity,
    operator: Option<EntityId>,
    calls: u32,
}

#[derive(Resource, Default)]
struct Heads {
    list: Vec<Head>,
    law: BeamLaw,
}

fn path_of(d: &BeamDef, aim: Option<Vec3>) -> BeamPath {
    let stops = aim.map_or_else(|| d.stops.clone(), |p| vec![(p, 1.0)]);
    BeamPath { rail: d.rail, rail_s: d.rail_s, stops, speed: d.speed_deg.to_radians(), phase_s: d.phase_s }
}

/// A sky as bright as the one under which no lamp cone is drawn (`render/lamps.rs`): the searchlight is not lit.
fn by_day(sky: f32) -> bool {
    sky >= 0.68
}

#[allow(clippy::too_many_arguments)]
fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    level: Res<LevelInfo>,
    mut heads: ResMut<Heads>,
    mut wl: ResMut<WorldLights>,
    mut ics: Query<(Entity, &mut InteractiveC)>,
    old: Query<(Entity, &Name, &Transform, Has<PointLight>, Has<SpotLight>)>,
) {
    let defs = beams(level.mission_id);
    if defs.is_empty() || by_day(wl.sky) {
        return;
    }
    let aim = std::env::var("CO_BEAM_AIM").ok().map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect::<Vec<f32>>()).filter(|v| v.len() == 3).map(|v| Vec3::new(v[0], v[1], v[2]));
    let bright = std::env::var("CO_BEAM_LUMENS").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
    let steel = mats.add(StandardMaterial { base_color: Color::srgb(0.13, 0.14, 0.16), perceptual_roughness: 0.6, metallic: 0.3, ..default() });
    let barrel = meshes.add(Cylinder::new(0.36, 0.55));
    let ring = meshes.add(Torus::new(0.33, 0.42));
    let glass = meshes.add(Cylinder::new(0.32, 0.06));
    let rail = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    for (n, def) in defs.into_iter().enumerate() {
        let path = path_of(&def, aim);
        let state = BeamState::new(&path);
        let (at, dir) = (state.lamp(&path), state.dir());
        let (dir, inner, outer) = def.cone(dir);
        let cone = Some(co_ai::Cone { dir, inner, outer });
        // the drawn head replaces the still one, the drawn light the still one
        for (e, name, tf, point, spot) in &old {
            let still = name.as_str().starts_with("Prop ") && name.as_str().contains("searchlight") && tf.translation.distance(at) < 1.8;
            let taken = (point || spot) && def.takes.is_some_and(|p| p.distance(tf.translation) < 0.1);
            if still || taken {
                commands.entity(e).despawn();
            }
        }
        let have = def.takes.and_then(|p| wl.lights.iter().position(|l| l.pos.distance(p) < 0.1));
        let (light, id) = match have {
            Some(i) => {
                let id = wl.lights[i].powered_by;
                (i, id.unwrap_or(FIRST_ID + n as u32))
            }
            None => {
                wl.lights.push(WorldLight::new(at, 1.0, FALL_M, Some(FIRST_ID + n as u32)));
                (wl.lights.len() - 1, FIRST_ID + n as u32)
            }
        };
        // `eye: false`: the retina is tuned without it, a pool 40 m away must not darken the page
        wl.lights[light] = WorldLight { pos: at, intensity: 1.0, range: FALL_M, powered_by: Some(id), cone, eye: false, ..wl.lights[light] };
        let mut links = vec![];
        let old_lamp = ics.iter().find(|(_, c)| c.id == id).map(|(e, c)| (e, c.links.clone()));
        if let Some((e, l)) = old_lamp {
            commands.entity(e).despawn();
            links = l;
        } else if def.wired {
            if let Some((_, mut sw)) = ics.iter_mut().filter(|(_, c)| c.kind == InteractiveKind::LightSwitch).min_by_key(|(_, c)| c.id) {
                links.push(sw.id);
                sw.links.push(id);
            }
        }
        let [r, g, b] = def.color;
        let lens_mat = mats.add(StandardMaterial { base_color: Color::linear_rgb(r * 6.0, g * 6.0, b * 6.0), unlit: true, ..default() });
        // the lens looks along -Z of its entity
        let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let mut spot = Entity::PLACEHOLDER;
        let lens = commands
            .spawn((
                InteractiveC { id, kind: InteractiveKind::Lamp, on: true, hp: 60.0, links },
                Transform::from_translation(at).looking_to(dir, Vec3::Y),
                Visibility::default(),
                Name::new(format!("SearchHead#{n}")),
            ))
            .with_children(|c| {
                c.spawn((Mesh3d(glass.clone()), MeshMaterial3d(lens_mat), Transform::from_rotation(flat), NotShadowCaster, Lens(n), Name::new("SearchLens")));
                c.spawn((Mesh3d(barrel.clone()), MeshMaterial3d(steel.clone()), Transform::from_xyz(0.0, 0.0, 0.32).with_rotation(flat), NotShadowCaster, Name::new("SearchBarrel")));
                c.spawn((Mesh3d(ring.clone()), MeshMaterial3d(steel.clone()), Transform::from_rotation(flat), NotShadowCaster, Name::new("SearchRing")));
                spot = c
                    .spawn((
                        SpotLight { intensity: def.lumens * bright, range: def.range, color: Color::linear_rgb(r, g, b), inner_angle: inner, outer_angle: outer, shadows_enabled: false, shadow_depth_bias: 0.05, shadow_map_near_z: OWN_ROOF_M, ..default() },
                        Transform::default(),
                        Name::new(format!("SearchSpot#{n}")),
                    ))
                    .id();
            })
            .id();
        let [a, z] = def.rail;
        if a.distance(z) > 0.1 {
            // the rail it runs on, just under the head
            let mid = (a + z) * 0.5 - Vec3::Y * 0.5;
            let tf = Transform::from_translation(mid).looking_to((z - a).normalize(), Vec3::Y);
            commands.spawn((Mesh3d(rail.clone()), MeshMaterial3d(steel.clone()), tf.with_scale(Vec3::new(0.16, 0.14, a.distance(z) + 1.0)), Name::new("SearchRail")));
        }
        let operator = def.operator.map(|i| EntityId(FIRST_BOT + i as u32));
        heads.list.push(Head { path, state, light, lens, spot, operator, def, calls: 0 });
    }
    info!("searchlights: {}", heads.list.len());
}

/// The fuse box of SWITCH commands the lamps the level was built with: put the wired searchlights on its list as well. Before the
/// first frame, when `destruction.rs` reads the links.
fn on_the_fuse(level: Res<LevelInfo>, heads: Res<Heads>, wl: Res<WorldLights>, mut ics: Query<&mut InteractiveC>) {
    use co_world::maps::switches8::{boxes, BoxKind};
    let mine: Vec<u32> = heads.list.iter().filter(|h| h.def.wired).filter_map(|h| wl.lights.get(h.light)?.powered_by).collect();
    let Some(l) = (!mine.is_empty()).then(|| co_world::maps::level(level.mission_id)).flatten() else { return };
    for b in boxes(&l).into_iter().filter(|b| b.kind == BoxKind::Fuse) {
        if let Some(mut c) = ics.iter_mut().find(|c| c.id == b.id) {
            c.links.extend(&mine);
        }
    }
}

/// The burning glass of beam n.
#[derive(Component)]
struct Lens(usize);

/// Turn the heads, put their light where they look, feel for the agent, call.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn turn(
    time: Res<Time>,
    mut heads: ResMut<Heads>,
    mut wl: ResMut<WorldLights>,
    mut out: ResMut<Beams>,
    mut solids: ResMut<WorldSolids>,
    mut caught: EventWriter<BeamCaught>,
    player: Query<(&Transform, &Kinematics, &Health), (With<Player>, Without<InteractiveC>)>,
    men: Query<(&Actor, &Health, Option<&ConditionC>), Without<Player>>,
    mut tfs: Query<&mut Transform, With<InteractiveC>>,
    mut lenses: Query<(&Lens, &mut Visibility)>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let Heads { list, law } = &mut *heads;
    out.0.clear();
    if list.is_empty() {
        return;
    }
    let agent = player.single().ok().filter(|p| p.2.alive);
    let body = agent.map(|(tf, k, _)| {
        let (p, st) = (points(tf.translation, stance(k.stance)), stance(k.stance));
        let w = ExposureLaw::default().weights_for(st);
        std::array::from_fn::<_, 4, _>(|i| (p[i], w[i]))
    });
    let (mut on_n, mut top, mut sure, mut calls) = (0, 0.0f32, 0.0f32, 0);
    for (n, h) in list.iter_mut().enumerate() {
        let Some(l) = wl.lights.get_mut(h.light) else { continue };
        let on = l.src().on;
        let up = h.operator.is_none_or(|id| men.iter().any(|(a, hp, c)| a.id == id && hp.alive && c.is_none_or(|c| c.kind == CondKind::Fine)));
        let cone = |s: &BeamState| {
            let c = h.def.cone(s.dir());
            co_ai::Cone { dir: c.0, inner: c.1, outer: c.2 }
        };
        let feel = match &body {
            Some(b) if on => touch(h.state.lamp(&h.path), &cone(&h.state), h.def.range, b, &Sight(&solids)),
            _ => default(),
        };
        if let Some(pos) = h.state.step(time.delta_secs(), &h.path, law, feel, on && up) {
            h.calls += 1;
            caught.write(BeamCaught { beam: n, pos });
        }
        let (at, c) = (h.state.lamp(&h.path), cone(&h.state));
        if let Ok(mut tf) = tfs.get_mut(h.lens) {
            let moved = tf.translation.distance_squared(at) > 1e-8;
            *tf = Transform::from_translation(at).looking_to(c.dir, Vec3::Y);
            if moved {
                // the glass a bullet meets runs along with the head (`destruction/lamps.rs` owns when it is solid)
                for s in solids.bypass_change_detection().solids.iter_mut().filter(|s| s.entity == Some(h.lens)) {
                    s.aabb = co_core::Aabb::from_center_half(at, (s.aabb.max - s.aabb.min) * 0.5);
                }
            }
        }
        (l.pos, l.cone) = (at, Some(c));
        out.0.push(Beam { pos: at, dir: c.dir, inner: c.inner, outer: c.outer, range: h.def.range, on, dwell: h.state.dwell, powered_by: l.powered_by, operator: h.operator });
        on_n += on as u32;
        top = top.max(feel.amount);
        sure = sure.max(h.state.dwell);
        calls += h.calls;
        let spot = at + c.dir * (at.y / (-c.dir.y).max(0.05));
        for (k, v) in [("x", spot.x), ("z", spot.z), ("dwell", h.state.dwell), ("touch", feel.amount), ("lamp_x", at.x), ("lamp_z", at.z)] {
            tel.set(&format!("beam{n}_{k}"), v as f64);
        }
        tel.set(&format!("beam{n}_on"), on as u8 as f64);
        tel.set(&format!("beam{n}_turned"), (on && up) as u8 as f64);
    }
    for (l, mut v) in &mut lenses {
        let on = out.0.get(l.0).is_some_and(|b| b.on);
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (k, v) in [("beam_n", list.len() as f64), ("beam_on", on_n as f64), ("beam_touch", top as f64), ("beam_dwell", sure as f64), ("beam_calls", calls as f64), ("beam_us", t0.elapsed().as_secs_f64() * 1e6)] {
        tel.set(k, v);
    }
}

/// Without a shadow map the drawn light would go through the walls that stop it for the guards. After `pick_casters`, so that
/// a searchlight never has a map and an ink shadow both.
fn shadow_maps(heads: Res<Heads>, mut wl: ResMut<WorldLights>, player: Query<&Transform, With<Player>>, mut spots: Query<&mut SpotLight>, mut tel: ResMut<Telemetry>) {
    let Ok(p) = player.single() else { return };
    let mut n = 0;
    for h in &heads.list {
        let Some(l) = wl.lights.get(h.light) else { continue };
        let axis = l.cone.map_or(Vec3::NEG_Y, |c| c.dir);
        let along = (p.translation - l.pos).dot(axis).clamp(0.0, h.def.range);
        let near = l.src().on && (l.pos + axis * along).distance(p.translation) < MAP_M;
        n += near as u32;
        if let Ok(mut s) = spots.get_mut(h.spot) {
            if s.shadows_enabled != near {
                s.shadows_enabled = near;
            }
        }
        let draws = if near { LampShadow::Map } else { LampShadow::None };
        if l.draws_shadow != draws {
            wl.lights[h.light].draws_shadow = draws;
        }
    }
    tel.set("beam_maps", n as f64);
}

fn stance(s: Stance) -> co_ai::Stance {
    match s {
        Stance::Stand => co_ai::Stance::Stand,
        Stance::Crouch => co_ai::Stance::Crouch,
        Stance::Prone => co_ai::Stance::Prone,
    }
}

/// L1 L2. `lit` and `step` come from his own four points; `silhouette` from the nearest guard who has a clear line to him;
/// `seen_from_m` from exactly what the guards read (`StealthSignature`), so it cannot promise more than they keep.
#[allow(clippy::type_complexity)]
fn measure(
    time: Res<Time>,
    wl: Res<WorldLights>,
    solids: Res<WorldSolids>,
    beams: Res<Beams>,
    heads: Option<Res<Heads>>,
    player: Query<(&Transform, &Kinematics, &StealthSignature), With<Player>>,
    men: Query<(&Transform, &Health), (With<Bot>, Without<Player>)>,
    mut out: ResMut<Exposure>,
    mut tel: ResMut<Telemetry>,
    mut wait: Local<f32>,
) {
    let t0 = std::time::Instant::now();
    let Ok((tf, k, sig)) = player.single() else { return };
    let (law, st, occ) = (ExposureLaw::default(), stance(k.stance), Sight(&solids));
    let feet = tf.translation;
    let lights: Vec<co_ai::LightSrc> = wl.lights.iter().map(|l| l.src()).collect();
    out.lit = law.lit(feet, st, &lights, wl.sky, -wl.sun_dir, &occ);
    out.step = law.step(out.lit, out.step);
    out.beam = heads.map_or(0.0, |h| {
        let w = law.weights_for(st);
        let p = points(feet, st);
        let body: [_; 4] = std::array::from_fn(|i| (p[i], w[i]));
        beams.0.iter().zip(&h.list).filter(|(b, _)| b.on).map(|(b, _)| touch(b.pos, &co_ai::Cone { dir: b.dir, inner: b.inner, outer: b.outer }, b.range, &body, &occ).amount).fold(0.0, f32::max)
    });
    *wait -= time.delta_secs();
    if *wait <= 0.0 {
        *wait = SEEN_EVERY_S;
        let mut near: Vec<(f32, Vec3)> = men.iter().filter(|m| m.1.alive).map(|m| (m.0.translation.distance(feet), m.0.translation + Vec3::Y * 1.62)).filter(|m| m.0 < SIL_M).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.silhouette = near.iter().take(3).map(|m| law.silhouette(m.1, feet, st, out.lit, &lights, wl.sky, -wl.sun_dir, &occ)).fold(0.0, f32::max);
        if !w8_off("L2") {
            let speed = k.velocity.with_y(0.0).length();
            let visibility = if sig.visibility > 0.0 { sig.visibility } else { co_ai::senses::default_visibility(st, speed) };
            out.seen_from_m = seen_from(&Shown { light: sig.light_level, visibility, speed, stance: st }, &Watcher::default(), law.within_s);
        }
    }
    for (k, v) in [
        ("expo_lit", out.lit as f64),
        ("expo_step", out.step as f64),
        ("expo_silhouette", out.silhouette as f64),
        ("expo_seen_from_m", out.seen_from_m as f64),
        ("expo_beam", out.beam as f64),
        ("expo_guard_light", sig.light_level as f64),
        ("expo_us", t0.elapsed().as_secs_f64() * 1e6),
    ] {
        tel.set(k, v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn world(level: u32, sky: f32) -> (World, Schedule) {
        let mut w = World::new();
        w.init_resource::<Assets<Mesh>>();
        w.init_resource::<Assets<StandardMaterial>>();
        w.init_resource::<Time>();
        w.init_resource::<Telemetry>();
        w.init_resource::<Heads>();
        w.init_resource::<Beams>();
        w.init_resource::<Exposure>();
        w.init_resource::<WorldSolids>();
        w.init_resource::<Events<BeamCaught>>();
        w.insert_resource(LevelInfo { mission_id: level, ..default() });
        w.insert_resource(WorldLights { lights: vec![], sky, sun_dir: Vec3::NEG_Y });
        w.spawn(InteractiveC { id: 7, kind: InteractiveKind::LightSwitch, on: true, hp: 100.0, links: vec![] });
        for i in 0..5 {
            w.spawn((Actor { id: EntityId(FIRST_BOT + i), team: 1 }, Bot, Transform::from_xyz(500.0, 0.0, 0.0), Health { alive: true, ..default() }, ConditionC::default()));
        }
        let mut start = Schedule::default();
        start.add_systems(spawn);
        start.run(&mut w);
        let mut s = Schedule::default();
        s.add_systems((turn, measure, shadow_maps).chain());
        (w, s)
    }

    fn agent(w: &mut World, at: Vec3) -> Entity {
        w.spawn((Player, Transform::from_translation(at), Kinematics::default(), Health { alive: true, ..default() }, StealthSignature::default())).id()
    }

    fn run(w: &mut World, s: &mut Schedule, secs: f32) -> usize {
        for _ in 0..(secs * 60.0) as usize {
            w.resource_mut::<Time>().advance_by(Duration::from_micros(16_667));
            s.run(w);
        }
        w.resource_mut::<Events<BeamCaught>>().drain().count()
    }

    /// Put him where beam 0 looks and keep him there.
    fn stand_in_it(w: &mut World) -> Entity {
        let p = w.resource::<Heads>().list[0].path.goal(0.0);
        agent(w, p)
    }

    #[test]
    fn the_light_moves_and_the_guards_light_law_sees_it() {
        let (mut w, mut s) = world(0, 0.05);
        let me = stand_in_it(&mut w);
        run(&mut w, &mut s, 0.05);
        let (lit, beam) = { let e = w.resource::<Exposure>(); (e.lit, e.beam) };
        assert!(lit > 0.8 && beam > 0.7 && w.resource::<Exposure>().step == 4, "lit {lit} beam {beam}");
        // the law the guards use, on the same registry
        let l = w.resource::<WorldLights>();
        let src: Vec<_> = l.lights.iter().map(|l| l.src()).collect();
        let p = w.get::<Transform>(me).unwrap().translation;
        assert!(co_ai::light_level_at(p + Vec3::Y * 1.1, &src, l.sky, Vec3::Y, &co_ai::SolidList::default()) > 0.5);
        let d0 = w.resource::<Beams>().0[0].dir;
        w.get_mut::<Transform>(me).unwrap().translation = Vec3::new(0.0, 0.0, 300.0);
        run(&mut w, &mut s, 6.0);
        let b = w.resource::<Beams>().0[0];
        assert!(b.dir.angle_between(d0) > 0.1, "it sweeps");
        assert_eq!(w.resource::<WorldLights>().lights[0].cone.unwrap().dir, b.dir, "one light truth");
        assert!(w.resource::<Exposure>().lit < 0.08 && w.resource::<Exposure>().step == 0);
    }

    #[test]
    fn it_calls_the_operator_and_not_without_one() {
        let (mut w, mut s) = world(0, 0.05);
        stand_in_it(&mut w);
        assert_eq!(run(&mut w, &mut s, 3.0), 1);
        let (mut w, mut s) = world(0, 0.05);
        stand_in_it(&mut w);
        w.query::<(&Actor, &mut ConditionC)>().iter_mut(&mut w).filter(|a| a.0.id == EntityId(FIRST_BOT + 3)).for_each(|mut a| a.1.kind = CondKind::Asleep);
        assert_eq!(run(&mut w, &mut s, 3.0), 0, "he sleeps");
        assert!(w.resource::<Beams>().0[0].on, "his lamp still burns");
    }

    #[test]
    fn dark_when_the_wire_or_the_glass_is_gone() {
        for broken in [false, true] {
            let (mut w, mut s) = world(0, 0.05);
            stand_in_it(&mut w);
            run(&mut w, &mut s, 0.5);
            {
                let mut l = w.resource_mut::<WorldLights>();
                (l.lights[0].on, l.lights[0].broken) = (broken, broken);
            }
            assert_eq!(run(&mut w, &mut s, 4.0), 0);
            let (b, e) = (w.resource::<Beams>().0[0], *w.resource::<Exposure>());
            assert!(!b.on && b.dwell == 0.0 && e.beam == 0.0 && e.lit < 0.08, "{b:?} {e:?}");
        }
    }

    #[test]
    fn it_hangs_on_the_level_switch_and_burns_only_at_night() {
        let (mut w, _) = world(0, 0.05);
        let id = w.resource::<WorldLights>().lights[0].powered_by.unwrap();
        let links: Vec<(u32, Vec<u32>)> = w.query::<&InteractiveC>().iter(&w).map(|c| (c.id, c.links.clone())).collect();
        assert!(links.contains(&(7, vec![id])) && links.contains(&(id, vec![7])), "{links:?}");
        let (w, _) = world(0, 1.0);
        assert!(w.resource::<WorldLights>().lights.is_empty() && w.resource::<Heads>().list.is_empty());
    }

    #[test]
    fn pulling_the_fuse_takes_the_searchlight_too() {
        use co_world::maps::switches8::{boxes, BoxKind};
        for m in [0, 3, 5, 11] {
            let (mut w, _) = world(m, 0.05);
            let b = boxes(&co_world::maps::level(m).unwrap());
            for x in &b {
                w.spawn(InteractiveC { id: x.id, kind: InteractiveKind::LightSwitch, on: true, hp: 1.0, links: x.links.clone() });
            }
            let mut s = Schedule::default();
            s.add_systems(on_the_fuse);
            s.run(&mut w);
            let ids: Vec<u32> = w.resource::<WorldLights>().lights.iter().map(|l| l.powered_by.unwrap()).collect();
            let fuses: Vec<u32> = b.iter().filter(|x| x.kind == BoxKind::Fuse).map(|x| x.id).collect();
            assert!(!fuses.is_empty() && !ids.is_empty(), "M{m}");
            for c in w.query::<&InteractiveC>().iter(&w).filter(|c| b.iter().any(|x| x.id == c.id)) {
                assert_eq!(ids.iter().all(|i| c.links.contains(i)), fuses.contains(&c.id), "M{m} box {}", c.id);
            }
        }
    }

    /// The bullets' glass box goes with the head on its rail.
    #[test]
    fn a_head_on_rails_takes_its_glass_along() {
        let (mut w, mut s) = world(11, 0.05);
        let lens = w.resource::<Heads>().list[0].lens;
        w.resource_mut::<WorldSolids>().solids.push(Solid { aabb: co_core::Aabb::from_center_half(Vec3::ZERO, Vec3::splat(0.175)), material: MaterialId::Glass, chunk: u32::MAX, alive: false, entity: Some(lens), surface: co_core::Surface::of(MaterialId::Glass, "") });
        run(&mut w, &mut s, 5.0);
        let (glass, at) = (w.resource::<WorldSolids>().solids[0].aabb.center(), w.resource::<Beams>().0[0].pos);
        assert!(glass.distance(at) < 1e-3 && at.distance(w.resource::<Heads>().list[0].def.rail[0]) > 1.0, "{glass} {at}");
    }

    #[test]
    fn every_system_starts() {
        let mut w = World::new();
        IntoSystem::into_system(spawn).initialize(&mut w);
        IntoSystem::into_system(on_the_fuse).initialize(&mut w);
        IntoSystem::into_system(turn).initialize(&mut w);
        IntoSystem::into_system(measure).initialize(&mut w);
        IntoSystem::into_system(shadow_maps).initialize(&mut w);
    }
}
