//! TACTICS4 lane (wave 5b): D5 scripted enemy entrances.
//!
//! Entrances = `co_world::missions::entrances_for(level)` (SETS5's `LevelDef::entrances` when authored, else the
//! TACTICS4 defaults in `missions.rs`). Each one is checked once against the live level (`co_ai::entrance::validate`
//! on a nav grid built from `WorldSolids`): an invalid one is disabled with a warning. Cues (`EntranceCue`): player
//! inside a zone, an objective completed (`GameEvent::ObjectiveCompleted`), the alarm (`AlarmRaised` /
//! `MissionStatus.alarm_raised`), mission time. When a cue fires this plugin emits `state::EntranceTrigger` (bots.rs
//! spawns the squad with actor ids `co_ai::entrance::bot_id`, FX6 draws the comic panel cut-in, CAMERA5 may glance)
//! and plays the set piece on the SAME timeline as the bots (`co_ai::entrance`): ropes down a wall, the door kicked
//! open, a van braking in and opening its rear doors, lift doors sliding apart with a lamp, canopies over the
//! paratroopers that collapse on landing. Kicked doors (`KickHit` -> `KickTarget::Door`) swing open the same way.
//!
//! QA: `CO_TACTICS4_TEST_ENTRANCE=<id|all>@<s>` fires entrance(s) at mission time s (screenshots), telemetry
//! `tactics4_entr_*`. Kill switch for every runtime behaviour added here: `CO_TACTICS4_OFF=1`.
use crate::state::*;
use bevy::prelude::*;
use co_ai::entrance::{self, Kind};
use co_core::{Aabb, GameEvent};
use co_world::{EntranceCue, EntranceDef, EntranceKind, InteractiveKind};

pub struct EntrancesPlugin;

impl Plugin for EntrancesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EntrRt>().add_systems(Update, (entrance_cues, set_pieces, door_swing).chain().after(CoSet::Rig).before(CoSet::Ai));
    }
}

fn off() -> bool {
    std::env::var("CO_TACTICS4_OFF").is_ok_and(|v| v == "1")
}

fn kind_of(k: EntranceKind) -> Kind {
    match k {
        EntranceKind::Rappel => Kind::Rappel,
        EntranceKind::DoorBreach => Kind::DoorBreach,
        EntranceKind::Van => Kind::Van,
        EntranceKind::Lift => Kind::Lift,
        EntranceKind::Parachute => Kind::Parachute,
    }
}

#[derive(Resource, Default)]
struct EntrRt {
    init: bool,
    off: bool,
    defs: Vec<EntranceDef>,
    /// Floor height the squad ends on, None = disabled (failed the live check).
    ground: Vec<Option<f32>>,
    /// Sim time the entrance fired.
    fired: Vec<Option<f32>>,
    t: f32,
    alarm: bool,
    objectives_done: Vec<u32>,
    /// `CO_TACTICS4_TEST_ENTRANCE`: (entrance id or 0 = all, at s).
    test: Option<(u32, f32)>,
    check_ms: f64,
}

/// One set piece in the world, driven by the entrance timeline.
#[derive(Component)]
struct SetPiece {
    entrance: usize,
    part: Part,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Rope,
    /// Van body (drives in); the rear doors are children with `VanDoor`.
    Van,
    VanDoor(f32),
    LiftDoor(f32),
    LiftLamp,
    Canopy(usize),
}

/// A door leaf swinging open (breach or kick): hinge, closed position, target angle, clock, delay, duration.
#[derive(Component)]
struct Swing {
    hinge: Vec3,
    closed: Vec3,
    angle: f32,
    t: f32,
    delay: f32,
    dur: f32,
}

fn level_cues_init(rt: &mut EntrRt, mission: u32, solids: &WorldSolids) {
    rt.init = true;
    rt.off = off();
    let Some(l) = co_world::maps::level(mission) else { return };
    rt.defs = co_world::missions::entrances_for(&l);
    rt.fired = vec![None; rt.defs.len()];
    rt.test = std::env::var("CO_TACTICS4_TEST_ENTRANCE").ok().and_then(|v| {
        let (a, b) = v.split_once('@')?;
        Some((if a == "all" { 0 } else { a.parse().ok()? }, b.parse().ok()?))
    });
    if rt.defs.is_empty() {
        return;
    }
    let t0 = std::time::Instant::now();
    let boxes: Vec<Aabb> = solids.solids.iter().filter(|s| s.alive).map(|s| s.aabb).collect();
    let grid = co_ai::nav::NavGrid::build_on(l.bounds.min, l.bounds.max, &boxes, l.terrain(), co_ai::nav::NavParams::default());
    rt.ground = rt
        .defs
        .iter()
        .map(|d| match entrance::validate(kind_of(d.kind), d.pos, d.yaw, entrance::squad(&d.roles).len(), &boxes, &grid) {
            Ok(g) => Some(g),
            Err(why) => {
                warn!("[tactics4] entrance {} {:?} at {:?} disabled: {why}", d.id, d.kind, d.pos);
                None
            }
        })
        .collect();
    rt.check_ms = t0.elapsed().as_secs_f64() * 1e3;
}

#[allow(clippy::too_many_arguments)]
fn entrance_cues(
    mut rt: ResMut<EntrRt>,
    time: Res<Time>,
    level: Option<Res<LevelInfo>>,
    solids: Res<WorldSolids>,
    status: Res<MissionStatus>,
    mut sim: EventReader<SimEvent>,
    mut out: EventWriter<EntranceTrigger>,
    player: Query<&Transform, With<Player>>,
    mut tel: ResMut<Telemetry>,
) {
    let rt = &mut *rt;
    if !rt.init {
        level_cues_init(rt, level.as_ref().map_or(0, |l| l.mission_id), &solids);
        tel.set("tactics4_entr_defined", rt.defs.len() as f64);
        tel.set("tactics4_entr_valid", rt.ground.iter().filter(|g| g.is_some()).count() as f64);
        tel.set("tactics4_entr_check_ms", rt.check_ms);
    }
    if rt.off || rt.defs.is_empty() {
        sim.clear();
        return;
    }
    for SimEvent(e) in sim.read() {
        match e {
            GameEvent::ObjectiveCompleted { id } => rt.objectives_done.push(*id),
            GameEvent::AlarmRaised { .. } => rt.alarm = true,
            _ => {}
        }
    }
    if status.briefing_open {
        return;
    }
    rt.alarm |= status.alarm_raised;
    rt.t += time.delta_secs();
    let ppos = player.iter().next().map(|t| t.translation);
    for i in 0..rt.defs.len() {
        if rt.fired[i].is_some() || rt.ground[i].is_none() {
            continue;
        }
        let d = &rt.defs[i];
        let mut go = match d.cue {
            EntranceCue::Zone(z) => ppos.is_some_and(|p| p.x >= z.min.x && p.x <= z.max.x && p.z >= z.min.z && p.z <= z.max.z && p.y >= z.min.y - 0.5 && p.y <= z.max.y),
            EntranceCue::Objective(o) => rt.objectives_done.contains(&o),
            EntranceCue::Alarm => rt.alarm,
            EntranceCue::Time(s) => status.elapsed_s >= s,
        };
        if let Some((id, at)) = rt.test {
            go |= (id == 0 || id == d.id) && status.elapsed_s >= at;
        }
        if !go {
            continue;
        }
        rt.fired[i] = Some(rt.t);
        let n = entrance::squad(&d.roles).len();
        let bots: Vec<co_core::EntityId> = (0..n).map(|s| co_core::EntityId(entrance::bot_id(i, s))).collect();
        info!("[tactics4] entrance {} {:?} fires ({})", d.id, d.kind, kind_of(d.kind).caption());
        out.write(EntranceTrigger { id: d.id, kind: d.kind, pos: d.pos, bots });
        tel.add("tactics4_entr_fired", 1.0);
        tel.set("tactics4_entr_last_kind", kind_of(d.kind) as u8 as f64);
        tel.set("tactics4_entr_last_t", rt.t as f64);
    }
}

fn mat(mats: &mut Assets<StandardMaterial>, c: Color) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial { base_color: c, perceptual_roughness: 0.8, ..default() })
}

/// Spawn the set piece of a freshly fired entrance, then animate every live one from its timeline.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn set_pieces(
    mut commands: Commands,
    rt: Res<EntrRt>,
    level: Option<Res<LevelInfo>>,
    mut spawned: Local<Vec<bool>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut pieces: Query<(Entity, &SetPiece, &mut Transform, &mut Visibility), Without<InteractiveC>>,
    doors: Query<(Entity, &InteractiveC, &Transform), (Without<Swing>, Without<SetPiece>)>,
    mut tel: ResMut<Telemetry>,
) {
    if rt.off || rt.defs.is_empty() {
        return;
    }
    if spawned.len() != rt.defs.len() {
        *spawned = vec![false; rt.defs.len()];
    }
    let year = level.as_ref().map_or(1990, |l| l.era_year);
    let mission = level.as_ref().map_or(0, |l| l.mission_id);
    for i in 0..rt.defs.len() {
        let (Some(_), Some(ground), false) = (rt.fired[i], rt.ground[i], spawned[i]) else { continue };
        spawned[i] = true;
        let d = &rt.defs[i];
        let k = kind_of(d.kind);
        let f = co_ai::senses::yaw_forward(d.yaw);
        let r = Vec3::new(-f.z, 0.0, f.x);
        let rot = Quat::from_rotation_y(d.yaw);
        let n = entrance::squad(&d.roles).len();
        match k {
            Kind::Rappel => {
                let rope = mat(&mut mats, Color::srgb(0.55, 0.45, 0.30));
                let h = (d.pos.y - ground).max(0.5) + 0.3;
                let m = meshes.add(Cylinder::new(0.025, 1.0));
                for s in 0..n {
                    // Rope point = where the bot hangs (0.5 m out from the edge), from the parapet to the ground.
                    let p = entrance::step(k, d.pos, d.yaw, ground, s, entrance::slot_delay(k, s) + 0.51).pos;
                    let mid = Vec3::new(p.x, ground + h * 0.5, p.z);
                    commands.spawn((Name::new("EntrRope"), SetPiece { entrance: i, part: Part::Rope }, Mesh3d(m.clone()), MeshMaterial3d(rope.clone()), Transform::from_translation(mid).with_scale(Vec3::new(1.0, h, 1.0)), Visibility::Inherited));
                }
            }
            Kind::DoorBreach => {
                // The nearest door leaf swings open at the kick (entrance::doors_open), away from the squad... toward it.
                let door = co_world::maps::level(mission).and_then(|l| {
                    l.interactives
                        .iter()
                        .filter(|x| x.kind == InteractiveKind::Door)
                        .min_by(|a, b| a.center.with_y(0.0).distance(d.pos.with_y(0.0)).total_cmp(&b.center.with_y(0.0).distance(d.pos.with_y(0.0))))
                        .cloned()
                });
                if let Some(def) = door.filter(|x| x.center.with_y(0.0).distance(d.pos.with_y(0.0)) < 1.5) {
                    if let Some((e, _, tf)) = doors.iter().find(|(_, ic, _)| ic.id == def.id) {
                        commands.entity(e).insert(swing_for(&def, tf.translation, f, 0.6, 0.15));
                        tel.add("tactics4_doors_breached", 1.0);
                    }
                }
            }
            Kind::Van => {
                let col = if year < 1980 { Color::srgb(0.30, 0.34, 0.30) } else { Color::srgb(0.14, 0.15, 0.18) };
                let body = mat(&mut mats, col);
                let dark = mat(&mut mats, Color::srgb(0.05, 0.05, 0.06));
                let glass = mat(&mut mats, Color::srgb(0.35, 0.45, 0.55));
                let park = d.pos - f * 2.6;
                let bm = meshes.add(Cuboid::new(2.1, 1.9, 4.6));
                let cab = meshes.add(Cuboid::new(2.0, 0.7, 1.1));
                let wheel = meshes.add(Cylinder::new(0.38, 0.28));
                let door = meshes.add(Cuboid::new(1.0, 1.6, 0.05));
                // Van local frame = entrance yaw: local -Z = forward = toward the squad = the van's REAR.
                commands
                    .spawn((Name::new("EntrVan"), SetPiece { entrance: i, part: Part::Van }, Transform::from_translation(Vec3::new(park.x, ground, park.z) - f * 14.0).with_rotation(rot), Visibility::Inherited))
                    .with_children(|v| {
                        v.spawn((Mesh3d(bm), MeshMaterial3d(body.clone()), Transform::from_xyz(0.0, 1.35, 0.0)));
                        v.spawn((Mesh3d(cab), MeshMaterial3d(glass), Transform::from_xyz(0.0, 1.95, 1.6)));
                        for (x, z) in [(-1.0, -1.5), (1.0, -1.5), (-1.0, 1.5), (1.0, 1.5)] {
                            v.spawn((Mesh3d(wheel.clone()), MeshMaterial3d(dark.clone()), Transform::from_xyz(x, 0.38, z).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))));
                        }
                        for side in [-1.0f32, 1.0] {
                            v.spawn((SetPiece { entrance: i, part: Part::VanDoor(side) }, Transform::from_xyz(side * 1.0, 1.2, -2.32), Visibility::Inherited)).with_children(|h| {
                                h.spawn((Mesh3d(door.clone()), MeshMaterial3d(body.clone()), Transform::from_xyz(-side * 0.5, 0.0, 0.0)));
                            });
                        }
                    });
            }
            Kind::Lift => {
                let steel = mat(&mut mats, Color::srgb(0.62, 0.62, 0.60));
                let frame = mat(&mut mats, Color::srgb(0.12, 0.12, 0.13));
                let lamp = mats.add(StandardMaterial { base_color: Color::srgb(1.0, 0.7, 0.2), emissive: LinearRgba::rgb(6.0, 3.5, 0.8), unlit: true, ..default() });
                let base = Vec3::new(d.pos.x, ground, d.pos.z) + f * 0.06;
                let pm = meshes.add(Cuboid::new(0.62, 2.3, 0.06));
                let fm = meshes.add(Cuboid::new(1.6, 0.22, 0.12));
                let sm = meshes.add(Cuboid::new(0.14, 2.5, 0.12));
                commands.spawn((Name::new("EntrLiftFrame"), Mesh3d(fm), MeshMaterial3d(frame.clone()), Transform::from_translation(base + Vec3::Y * 2.42).with_rotation(rot)));
                for side in [-1.0f32, 1.0] {
                    commands.spawn((Name::new("EntrLiftJamb"), Mesh3d(sm.clone()), MeshMaterial3d(frame.clone()), Transform::from_translation(base + r * (side * 0.72) + Vec3::Y * 1.25).with_rotation(rot)));
                    commands.spawn((Name::new("EntrLiftDoor"), SetPiece { entrance: i, part: Part::LiftDoor(side) }, Mesh3d(pm.clone()), MeshMaterial3d(steel.clone()), Transform::from_translation(base + r * (side * 0.31) + Vec3::Y * 1.15).with_rotation(rot), Visibility::Inherited));
                }
                let lm = meshes.add(Sphere::new(0.09));
                commands.spawn((Name::new("EntrLiftLamp"), SetPiece { entrance: i, part: Part::LiftLamp }, Mesh3d(lm), MeshMaterial3d(lamp), Transform::from_translation(base + Vec3::Y * 2.7).with_rotation(rot), Visibility::Hidden));
            }
            Kind::Parachute => {
                let silk = mat(&mut mats, if year < 1990 { Color::srgb(0.45, 0.48, 0.30) } else { Color::srgb(0.20, 0.22, 0.24) });
                let cm = meshes.add(Sphere::new(1.0));
                for s in 0..n {
                    commands.spawn((Name::new("EntrCanopy"), SetPiece { entrance: i, part: Part::Canopy(s) }, Mesh3d(cm.clone()), MeshMaterial3d(silk.clone()), Transform::from_translation(d.pos + Vec3::Y * 30.0).with_scale(Vec3::new(2.6, 0.7, 1.9)), Visibility::Hidden));
                }
            }
        }
    }
    // Animate from the shared timeline.
    for (e, sp, mut tf, mut vis) in &mut pieces {
        let (Some(t0), Some(ground)) = (rt.fired[sp.entrance], rt.ground[sp.entrance]) else { continue };
        let t = rt.t - t0;
        let d = &rt.defs[sp.entrance];
        let k = kind_of(d.kind);
        let f = co_ai::senses::yaw_forward(d.yaw);
        let r = Vec3::new(-f.z, 0.0, f.x);
        match sp.part {
            Part::Rope => {}
            Part::Van => {
                // Brakes in from 14 m behind over the first second (ease-out), then parked.
                let k01 = t.clamp(0.0, 1.0);
                let back = 14.0 * (1.0 - k01) * (1.0 - k01);
                let park = d.pos - f * 2.6;
                tf.translation = Vec3::new(park.x, ground, park.z) - f * back;
            }
            Part::VanDoor(side) => {
                let a = entrance::doors_open(k, t) * 1.9;
                tf.rotation = Quat::from_rotation_y(-side * a);
            }
            Part::LiftDoor(side) => {
                let o = entrance::doors_open(k, t);
                let base = Vec3::new(d.pos.x, ground, d.pos.z) + f * 0.06;
                tf.translation = base + r * (side * (0.31 + 0.62 * o)) + Vec3::Y * 1.15;
            }
            Part::LiftLamp => {
                let want = if (0.75..4.0).contains(&t) { Visibility::Inherited } else { Visibility::Hidden };
                if *vis != want {
                    *vis = want;
                }
            }
            Part::Canopy(s) => {
                let st = entrance::step(k, d.pos, d.yaw, ground, s, t);
                let fall_end = entrance::slot_delay(k, s) + entrance::CHUTE_H / entrance::CHUTE_SINK;
                if st.hanging {
                    tf.translation = st.pos + Vec3::Y * 3.4;
                    tf.scale = Vec3::new(2.6, 0.7, 1.9);
                    if *vis != Visibility::Inherited {
                        *vis = Visibility::Inherited;
                    }
                } else if t > fall_end {
                    // Collapse over 1.2 s, drifting down-wind, then gone.
                    let c = ((t - fall_end) / 1.2).clamp(0.0, 1.0);
                    tf.translation = st.pos + Vec3::Y * (3.4 * (1.0 - c) + 0.15) + f * (1.5 * c);
                    tf.scale = Vec3::new(2.6 + 0.6 * c, 0.7 * (1.0 - c) + 0.05, 1.9);
                    if c >= 1.0 {
                        commands.entity(e).despawn();
                    }
                }
            }
        }
    }
}

/// Swing a door leaf about one vertical edge so its free edge moves along `push`.
fn swing_for(def: &co_world::InteractiveDef, closed: Vec3, push: Vec3, delay: f32, dur: f32) -> Swing {
    let half = if def.size.x >= def.size.z { Vec3::X * def.size.x * 0.5 } else { Vec3::Z * def.size.z * 0.5 };
    let hinge = closed - half;
    let o = closed - hinge;
    let test = Quat::from_rotation_y(0.3) * o - o;
    let sign = if test.dot(push) >= 0.0 { 1.0 } else { -1.0 };
    Swing { hinge, closed, angle: sign * 1.75, t: 0.0, delay, dur }
}

/// Door leaves swinging open (breach / kick) + kicked doors (`KickTarget::Door`).
#[allow(clippy::type_complexity)]
fn door_swing(
    mut commands: Commands,
    time: Res<Time>,
    rt: Res<EntrRt>,
    level: Option<Res<LevelInfo>>,
    mut kicks: EventReader<KickHit>,
    mut swinging: Query<(&mut Swing, &mut Transform), Without<SetPiece>>,
    doors: Query<(Entity, &InteractiveC, &Transform), (Without<Swing>, Without<SetPiece>)>,
    mut tel: ResMut<Telemetry>,
) {
    if rt.off {
        kicks.clear();
        return;
    }
    for kh in kicks.read() {
        let KickTarget::Door(id) = kh.target else { continue };
        let Some(def) = co_world::maps::level(level.as_ref().map_or(0, |l| l.mission_id)).and_then(|l| l.interactives.into_iter().find(|x| x.id == id)) else { continue };
        if let Some((e, _, tf)) = doors.iter().find(|(_, ic, _)| ic.id == id) {
            commands.entity(e).insert(swing_for(&def, tf.translation, kh.dir, 0.0, 0.18));
            tel.add("tactics4_doors_kicked", 1.0);
        }
    }
    let dt = time.delta_secs();
    for (mut sw, mut tf) in &mut swinging {
        sw.t += dt;
        let k = ((sw.t - sw.delay) / sw.dur).clamp(0.0, 1.0);
        let q = Quat::from_rotation_y(sw.angle * k);
        tf.translation = sw.hinge + q * (sw.closed - sw.hinge);
        tf.rotation = q;
    }
}
