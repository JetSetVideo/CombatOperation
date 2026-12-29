//! Wave 8, lane SWITCH. S2: door leaves on hinges: hand, kick, guards; collision, sight and nav follow the leaf.
//!
//! * A leaf turns about its low end (`DoorC.hinge`, `along`): yaw = `swing * open01 * 100 deg` about +Y. Leaves wider than
//!   1.6 m slide along `along` instead (`swing` = 0). The law is `co_destruction::hinge`.
//! * Below `open01` 0.15 the leaf is a solid of `WorldSolids`: it stops feet, sight and rounds. Above, it is only drawn.
//!   It never closes on a body.
//! * Guards plan THROUGH doors: a leaf is hidden while `nav_sync` looks (it looks only on frames on which some solid has
//!   changed), else a shut door would cut their route and nobody would come to open it. `guards_at_doors` opens in front of
//!   them, and on calm rounds they pull it shut behind them.
//! * Every push is a `DoorPush`: the agent's hand, a guard, a kick (`KickHit`), a blast, a squad that breaks in.
//! * Locked is locked for the agent only. A kick, a round at the lock or a blast breaks it.
//!
//! Telemetry: `doors_total`, `doors_shut`, `doors_{hand,kicked,guard,guard_shut,blast,locked_tries,locks_broken}`, `door_last_open01`,
//! `door_last_loud`, `doors_us`.
use super::switches::{clear_line, hand_reaches, HandJob, EYE_M, REACH_M};
use super::world::CurrentLevel;
use crate::state::*;
use bevy::prelude::*;
use co_core::events::NoiseKind;
use co_core::{Aabb, CueId, EntityId, GameEvent, MaterialId, Surface};
use co_destruction::hinge::{Hinge, HingeLaw, KICK};
use co_input::context::{Candidate, Hand, Target};
use co_world::maps::switches8::{doors, Door8};
use co_world::{EntranceKind, InteractiveKind};

pub struct DoorsPlugin;

/// `open01` = 1 is this angle.
const FULL_RAD: f32 = 100.0 * std::f32::consts::PI / 180.0;
/// Below this it blocks.
const BLOCKS_01: f32 = 0.15;
/// Wider leaves slide.
const SLIDES_M: f32 = 1.6;
/// A guard's hand goes out this far before the leaf.
const GUARD_REACH_M: f32 = 1.5;
/// Delay between the cue of a breach and the boot on the door (`entrances.rs`).
const BREACH_S: f32 = 0.6;
const LOCK_M: f32 = 0.25;
/// `Solid.chunk` of a leaf. Not `PROP_CHUNK`: loose props must hit a shut door. Destruction never cuts it (it comes after the cells are built).
pub const LEAF_CHUNK: u32 = u32::MAX - 1;

impl Plugin for DoorsPlugin {
    fn build(&self, app: &mut App) {
        if w8_off("S2") {
            return;
        }
        app.init_resource::<DoorNav>()
            .add_systems(Startup, hang_doors)
            .add_systems(Update, offer_doors.in_set(ContextSet::Submit))
            .add_systems(Update, hide_from_nav.after(CoSet::Rig).before(CoSet::Ai))
            .add_systems(Update, (guards_at_doors, move_doors).chain().after(CoSet::Ai).before(CoSet::Combat));
    }
}

/// Are the leaves hidden from `nav_sync` this frame?
#[derive(Resource, Default)]
struct DoorNav {
    hidden: bool,
}

#[derive(Component)]
struct DoorRt {
    id: u32,
    size: Vec3,
    /// Centre of the shut leaf.
    shut_at: Vec3,
    material: MaterialId,
    hinge: Hinge,
    law: HingeLaw,
    /// How far it can turn with swing -1 / +1 before it meets a wall, radians.
    free: [f32; 2],
    /// Index in `WorldSolids`.
    solid: Option<usize>,
    blocks: bool,
    /// Starts ajar (a route goes through): nobody tidies it.
    stays_open: bool,
    by: EntityId,
    /// Calm guard who walks through it.
    passer: Option<EntityId>,
    /// Seconds in which nobody tidies it: it was just kicked in.
    kicked_s: f32,
    /// Breach on its way: seconds left, and where the boots stand.
    breach: Option<(f32, Vec3)>,
}

impl DoorRt {
    fn width(&self) -> f32 {
        self.size.x.max(self.size.z)
    }
    fn floor(&self) -> f32 {
        self.shut_at.y - self.size.y * 0.5
    }
}

/// The side a positive yaw opens to.
fn normal(along: Vec3) -> Vec3 {
    Vec3::Y.cross(along)
}

/// Which way a shut leaf swings so that it goes away from `from`.
fn swing_away(hinge: Vec3, along: Vec3, from: Vec3) -> f32 {
    if (from - hinge).dot(normal(along)) >= 0.0 { -1.0 } else { 1.0 }
}

fn side(swing: f32) -> usize {
    (swing > 0.0) as usize
}

/// Direction from the hinge along the leaf as it stands.
fn leaf_dir(d: &DoorC) -> Vec3 {
    Quat::from_rotation_y(d.swing * d.open01 * FULL_RAD) * d.along
}

/// Drawn place of a leaf.
fn leaf_transform(d: &DoorC, rt: &DoorRt) -> Transform {
    if d.swing == 0.0 {
        return Transform::from_translation(rt.shut_at + d.along * (rt.width() * 0.95 * d.open01));
    }
    let at = d.hinge.with_y(rt.shut_at.y) + leaf_dir(d) * (rt.width() * 0.5);
    Transform::from_translation(at).with_rotation(Quat::from_rotation_y(d.swing * d.open01 * FULL_RAD))
}

/// Handle on the side of `from`.
fn handle(d: &DoorC, rt: &DoorRt, from: Vec3) -> Vec3 {
    let dir = if d.swing == 0.0 { d.along } else { leaf_dir(d) };
    let foot = if d.swing == 0.0 { d.hinge + d.along * (rt.width() * 0.95 * d.open01) } else { d.hinge };
    let n = normal(dir);
    let s = if (from - foot).dot(n) >= 0.0 { 1.0 } else { -1.0 };
    // Shut: at the handle. Open: wherever the leaf is nearest to him, or he could not shut it from where he opened it.
    let edge = rt.width() - 0.12;
    let r = if d.open01 < BLOCKS_01 { edge } else { (from - foot).dot(dir).clamp(rt.width() * 0.35, edge) };
    (foot + dir * r + n * s * 0.1).with_y(rt.floor() + 1.02)
}

/// (metres along the doorway from the hinge, metres in front of it, signed)
fn local(d: &DoorC, p: Vec3) -> (f32, f32) {
    let q = p - d.hinge;
    (q.dot(d.along), q.dot(normal(d.along)))
}

/// How far a leaf turns this way before its outer part is inside a solid.
fn free_turn(solids: &WorldSolids, d: &DoorC, rt: &DoorRt, swing: f32) -> f32 {
    let near: Vec<Aabb> = solids.solids.iter().filter(|s| s.alive && rt.shut_at.distance(rt.shut_at.clamp(s.aabb.min, s.aabb.max)) < rt.width() + 0.5).map(|s| s.aabb).collect();
    for deg in (25..=100).step_by(5) {
        let dir = Quat::from_rotation_y(swing * (deg as f32).to_radians()) * d.along;
        let hits = (5..=10).any(|k| {
            let p = d.hinge.with_y(rt.shut_at.y) + dir * (rt.width() * k as f32 * 0.1);
            near.iter().any(|b| b.contains(p))
        });
        if hits {
            return ((deg - 5) as f32).to_radians();
        }
    }
    FULL_RAD
}

fn new_door(x: &Door8) -> (DoorC, DoorRt) {
    let along = if x.size.x >= x.size.z { Vec3::X } else { Vec3::Z };
    let w = x.size.x.max(x.size.z);
    let open = if x.ajar { 1.0 } else { 0.0 };
    let hinge = (x.center - along * w * 0.5).with_y(x.center.y - x.size.y * 0.5);
    let law = HingeLaw { max_rad: FULL_RAD, ..default() };
    let d = DoorC { open01: open, speed: 0.0, locked: x.locked, swing: if w > SLIDES_M { 0.0 } else { 1.0 }, hinge, along, guards_left01: open };
    let rt = DoorRt { id: x.id, size: x.size, shut_at: x.center, material: x.material, hinge: Hinge::at(open, &law), law, free: [FULL_RAD; 2], solid: None, blocks: false, stays_open: x.ajar, by: EntityId(u32::MAX), passer: None, kicked_s: 0.0, breach: None };
    (d, rt)
}

fn hang_doors(mut commands: Commands, level: Option<Res<CurrentLevel>>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, old: Query<(Entity, &InteractiveC)>, mut tel: ResMut<Telemetry>) {
    let Some(level) = level else { return };
    let l = &level.0;
    let all = doors(l);
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let (tube, ball) = (meshes.add(Cylinder::new(0.5, 1.0)), meshes.add(Sphere::new(0.5)));
    for x in &all {
        let c = new_door(x);
        if !x.added {
            if let Some((e, _)) = old.iter().find(|o| o.1.id == x.id) {
                commands.entity(e).insert(c);
            }
            continue;
        }
        let ic = InteractiveC { id: x.id, kind: InteractiveKind::Door, on: true, hp: 150.0, links: vec![] };
        // The entity needs a mesh of the leaf's size: the camera reads its box.
        let core = meshes.add(Cuboid::new(x.size.x - 0.02, x.size.y - 0.02, x.size.z * 0.5));
        let st = co_world::maps::kit_f::style(l.mission_id);
        let mut paint = |c: [f32; 3]| mats.add(StandardMaterial { base_color: Color::linear_rgb(c[0], c[1], c[2]), perceptual_roughness: 0.9, ..default() });
        let wood = paint([0.28, 0.17, 0.08]);
        let e = commands.spawn((Name::new(format!("Door#{}", x.id)), ic, c, Mesh3d(core), MeshMaterial3d(wood.clone()), Transform::from_translation(x.center))).id();
        let turn = Quat::from_rotation_y(co_world::maps::kit_f::leaf_yaw(x.size));
        for p in co_world::maps::kit_f::leaf_parts(&st, x.size.x.max(x.size.z), x.size.y, &co_world::maps::kit_f::PLAIN) {
            use co_world::PropShape as S;
            let mesh = match p.shape {
                S::Cylinder | S::Capsule | S::Torus => &tube,
                S::Sphere => &ball,
                _ => &cube,
            };
            let rot = Quat::from_euler(EulerRot::YXZ, p.rot.x, p.rot.y, p.rot.z);
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(paint(p.color)), Transform { translation: turn * p.center, rotation: turn * rot, scale: p.size.max(Vec3::splat(0.002)) }, ChildOf(e)));
        }
        if l.mission_id == 0 {
            // The practice door stands free: two posts and a head.
            let along = if x.size.x >= x.size.z { Vec3::X } else { Vec3::Z };
            let (w, h) = (x.size.x.max(x.size.z), x.size.y);
            let across = normal(along).abs() * 0.16;
            for s in [-1.0f32, 1.0] {
                commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(wood.clone()), Transform::from_translation(x.center + along * s * (w * 0.5 + 0.08)).with_scale(along * 0.12 + across + Vec3::Y * h)));
            }
            commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(wood.clone()), Transform::from_translation(x.center + Vec3::Y * (h * 0.5 + 0.08)).with_scale(along * (w + 0.4) + across + Vec3::Y * 0.12)));
        }
    }
    tel.set("doors_total", all.len() as f64);
}

fn offer_doors(q: Query<(&DoorC, &DoorRt)>, player: Query<(&Transform, &Kinematics), With<Player>>, solids: Res<WorldSolids>, mut hj: ResMut<HandJob>, mut out: ResMut<ContextCandidates>) {
    let Ok((tf, k)) = player.single() else { return };
    let root = tf.translation;
    for (d, rt) in &q {
        let at = handle(d, rt, root);
        if !hand_reaches(root, at) {
            continue;
        }
        let shut = d.open01 < BLOCKS_01;
        let quiet = k.gait == Gait::Sneak || k.stance != Stance::Stand;
        let (word, act) = match (shut, d.locked) {
            (true, true) => ("LOCKED", HandAct::Push),
            (true, false) => (if quiet { "PUSH" } else { "OPEN" }, HandAct::Push),
            _ => ("CLOSE", HandAct::Pull),
        };
        hj.offer(rt.id, act, 0.6);
        out.0.push(Candidate { hand: Hand::Open, target: Target::Interactive(rt.id), pos: at, range: REACH_M, dist: (at - root).with_y(0.0).length(), clear: clear_line(&solids, root + Vec3::Y * EYE_M, at), any_angle: false, word });
    }
}

/// `nav_sync` reads the solids only when they have changed: on such a frame every leaf steps aside until the guards are done.
/// The flag goes back in `move_doors`, both without waking anybody who watches for changes.
fn hide_from_nav(mut solids: ResMut<WorldSolids>, mut nav: ResMut<DoorNav>, q: Query<&DoorRt>) {
    if !solids.is_changed() {
        return;
    }
    nav.hidden = true;
    let s = solids.bypass_change_detection();
    for i in q.iter().filter_map(|rt| rt.solid) {
        s.solids[i].alive = false;
    }
}

/// Would a man at `p` with velocity `v` walk through this doorway? (metres to it when yes)
fn heads_for(d: &DoorC, rt: &DoorRt, p: Vec3, v: Vec3) -> Option<f32> {
    let (s, n) = local(d, p);
    let w = rt.width();
    if (p.y - rt.floor()).abs() > 1.0 || n.abs() > GUARD_REACH_M || !(-0.5..=w + 0.5).contains(&s) {
        return None;
    }
    if n.abs() < 0.4 {
        return Some(n.abs()); // already in it
    }
    let (vs, vn) = (v.dot(d.along), v.dot(normal(d.along)));
    if vn * n >= -0.05 * n.abs() {
        return None;
    }
    let cross = s + vs * (n / -vn);
    (-0.15..=w + 0.15).contains(&cross).then_some(n.abs())
}

#[allow(clippy::type_complexity)]
fn guards_at_doors(
    mut q: Query<(&DoorC, &mut DoorRt)>,
    guards: Query<(&Actor, &Transform, &Kinematics, &Health, &Awareness), With<Bot>>,
    everybody: Query<(&Actor, &Transform, &Health)>,
    mut push: EventWriter<DoorPush>,
) {
    for (d, mut rt) in &mut q {
        let opening = rt.hinge.hand.is_some_and(|h| h.0 > 0.0) || rt.hinge.vel > 0.0;
        for (a, t, k, hp, aw) in &guards {
            if !hp.alive || t.translation.distance_squared(d.hinge) > 16.0 {
                continue;
            }
            let (_, n) = local(d, t.translation);
            if heads_for(d, &rt, t.translation, k.velocity).is_none() {
                continue;
            }
            if d.open01 < 0.5 && !opening {
                let hurry = matches!(k.gait, Gait::Run | Gait::Sprint) || aw.state == AlertState::Combat;
                push.write(DoorPush { id: rt.id, by: a.id, from: t.translation, force: if hurry { 0.45 } else { 0.1 } });
                break;
            }
            if n.abs() < 0.4 && aw.state == AlertState::Unaware && !rt.stays_open {
                rt.passer = Some(a.id);
            }
        }
        // A calm man pulls it shut behind him.
        let Some(id) = rt.passer else { continue };
        let him = guards.iter().find(|g| g.0.id == id).filter(|g| g.3.alive && g.4.state == AlertState::Unaware);
        let far = him.map(|g| local(d, g.1.translation).1.abs());
        match far {
            Some(n) if n < 0.8 => {}
            Some(n) if n < 2.0 && d.open01 >= BLOCKS_01 => {
                let in_the_way = everybody.iter().any(|(a, t, hp)| hp.alive && a.id != id && {
                    let (s, n) = local(d, t.translation);
                    n.abs() < 1.3 && (-0.6..rt.width() + 0.6).contains(&s) && (t.translation.y - rt.floor()).abs() < 1.5
                });
                // Nobody shuts a door in the face of a friend who is on his way through it.
                let mid = d.hinge + d.along * (rt.width() * 0.5);
                let coming = guards.iter().any(|(a, t, k, hp, _)| {
                    let to = (mid - t.translation).with_y(0.0);
                    hp.alive && a.id != id && to.length() < 6.0 && k.velocity.length() > 0.3 && to.normalize_or_zero().dot(k.velocity.normalize_or_zero()) > 0.7
                });
                if !in_the_way && !coming && rt.kicked_s <= 0.0 {
                    rt.passer = None;
                    push.write(DoorPush { id: rt.id, by: id, from: him.unwrap().1.translation, force: 0.1 });
                }
            }
            _ => rt.passer = None,
        }
    }
}

/// One push on one leaf. Returns the loudness it starts with (None = nothing moved).
fn apply(d: &mut DoorC, rt: &mut DoorRt, p: &DoorPush, agent: bool) -> Option<f32> {
    let shut = rt.hinge.rad < BLOCKS_01 * FULL_RAD;
    if p.force >= KICK {
        d.locked = false;
    } else if d.locked && shut && agent {
        return None;
    }
    let opening = rt.hinge.hand.map_or(!shut, |h| h.0 > 0.0);
    if !agent && p.force < KICK && !rt.hinge.resting() {
        return None; // somebody is at it already
    }
    if rt.hinge.rad < 0.02 && d.swing != 0.0 {
        let s = swing_away(d.hinge, d.along, p.from);
        // Away from him, unless a wall stands there and the other side is free.
        d.swing = if rt.free[side(s)] < 1.0 && rt.free[side(-s)] > rt.free[side(s)] { -s } else { s };
        rt.law.max_rad = rt.free[side(d.swing)].max(0.5);
    }
    let open = if p.force >= KICK && !shut && d.swing != 0.0 {
        // A blow moves it away from the boot, whatever that means for the door.
        let dir = leaf_dir(d);
        let mid = d.hinge + dir * (rt.width() * 0.5);
        (normal(dir) * d.swing).dot((mid - p.from).with_y(0.0)) >= 0.0
    } else {
        !opening
    };
    rt.hinge.push(open, p.force, &rt.law);
    rt.by = p.by;
    if p.force >= KICK {
        rt.kicked_s = 10.0;
    }
    if !agent {
        d.guards_left01 = if open { rt.law.max_rad / FULL_RAD } else { 0.0 };
    }
    Some(rt.law.noise(if p.force >= KICK { rt.hinge.vel } else { rt.law.hand_speed(p.force) }))
}

/// Feet inside the doorway: the leaf may not become a wall there.
/// He who pulls it stands close to it (GAIT steps him to the handle): the leaf passes him unless he is on the threshold.
fn body_in(d: &DoorC, rt: &DoorRt, p: Vec3, his_hand: bool) -> bool {
    let (s, n) = local(d, p);
    n.abs() < if his_hand { 0.2 } else { 0.42 } && (-0.4..rt.width() + 0.4).contains(&s) && (p.y - rt.floor()).abs() < 1.7
}

type Knocks<'w, 's> = (EventReader<'w, 's, DoorPush>, EventReader<'w, 's, KickHit>, EventReader<'w, 's, Explosion>, EventReader<'w, 's, EntranceTrigger>);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn move_doors(
    time: Res<Time>,
    level: Option<Res<CurrentLevel>>,
    mut q: Query<(&mut DoorC, &mut DoorRt, &mut Transform), Without<Actor>>,
    bodies: Query<(&Actor, &Transform, &Health)>,
    player: Query<&Actor, With<Player>>,
    mut nav: ResMut<DoorNav>,
    mut solids: ResMut<WorldSolids>,
    (mut pushes, mut kicks, mut blasts, mut squads): Knocks,
    mut bus: SimBus,
    mut cues: EventWriter<SoundCue>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs();
    let me = player.single().map_or(EntityId(u32::MAX), |a| a.id);
    let mut todo: Vec<DoorPush> = pushes.read().copied().collect();
    todo.extend(kicks.read().filter_map(|k| match k.target {
        KickTarget::Door(id) => Some(DoorPush { id, by: k.by, from: k.pos - k.dir, force: 1.0 }),
        _ => None,
    }));
    let blasts: Vec<_> = blasts.read().map(|b| (b.pos, b.radius, b.by)).collect();
    let squads: Vec<_> = squads.read().filter(|s| s.kind == EntranceKind::DoorBreach).map(|s| (s.id, s.pos, s.bots.first().copied())).collect();
    let rounds: Vec<Vec3> = bus
        .read_new()
        .into_iter()
        .filter_map(|e| match e {
            GameEvent::Impact { pos, .. } => Some(pos),
            GameEvent::Penetration { entry, .. } => Some(entry),
            _ => None,
        })
        .collect();
    let mut shut_n = 0;
    for (mut d, mut rt, mut tf) in &mut q {
        let rt = &mut *rt;
        if rt.solid.is_none() {
            rt.free = [free_turn(&solids, &d, rt, -1.0), free_turn(&solids, &d, rt, 1.0)];
            if d.swing != 0.0 {
                d.swing = if rt.free[1] >= rt.free[0] { 1.0 } else { -1.0 };
                rt.law.max_rad = rt.free[side(d.swing)].max(0.5);
                rt.hinge.rad = rt.hinge.rad.min(rt.law.max_rad);
                if rt.stays_open {
                    d.guards_left01 = rt.hinge.rad / FULL_RAD;
                }
            }
            rt.solid = Some(solids.solids.len());
            // No entity: the boot takes it for a prop otherwise.
            solids.solids.push(Solid { aabb: Aabb::from_center_half(rt.shut_at, rt.size * 0.5), material: rt.material, chunk: LEAF_CHUNK, alive: false, entity: None, surface: Surface::of(rt.material, "door") });
        }
        rt.kicked_s = (rt.kicked_s - dt).max(0.0);
        // ---- who touched it
        let mut mine: Vec<DoorPush> = todo.iter().filter(|p| p.id == rt.id).copied().collect();
        for (pos, radius, by) in &blasts {
            if pos.distance(rt.shut_at) < radius * 0.7 {
                mine.push(DoorPush { id: rt.id, by: *by, from: *pos, force: 1.0 });
                tel.add("doors_blast", 1.0);
            }
        }
        for (id, pos, bot) in &squads {
            if pos.distance(d.hinge + d.along * (rt.width() * 0.5)) < 1.5 {
                let yaw = level.as_ref().and_then(|l| co_world::missions::entrances_for(&l.0).into_iter().find(|e| e.id == *id)).map_or(0.0, |e| e.yaw);
                rt.breach = Some((BREACH_S, *pos - co_ai::senses::yaw_forward(yaw)));
                rt.by = bot.unwrap_or(rt.by);
            }
        }
        if let Some((left, from)) = &mut rt.breach {
            *left -= dt;
            if *left <= 0.0 {
                let from = *from;
                rt.breach = None;
                if rt.hinge.rad < BLOCKS_01 * FULL_RAD {
                    mine.push(DoorPush { id: rt.id, by: rt.by, from, force: 1.0 });
                }
            }
        }
        if d.locked && rt.blocks {
            let lock = handle(&d, rt, d.hinge + normal(d.along)) - normal(d.along) * 0.1;
            if rounds.iter().any(|r| r.distance(lock) < LOCK_M) {
                d.locked = false;
                tel.add("doors_locks_broken", 1.0);
                cues.write(SoundCue { cue: CueId::Metal, pos: lock, normal: None, vel: Vec3::ZERO, loud: 0.3, dur_s: 0.0, surface: Surface::Metal, source: EntityId(u32::MAX), hold: None });
            }
        }
        let mut loud = 0.0f32;
        for p in &mine {
            let (agent, was_locked) = (p.by == me, d.locked);
            let l = apply(&mut d, rt, p, agent);
            let key = match (l, p.force >= KICK, agent) {
                (None, _, true) => "doors_locked_tries",
                (None, _, false) => continue,
                (_, true, _) => "doors_kicked",
                (_, _, true) => "doors_hand",
                _ if rt.hinge.hand.is_some_and(|h| h.0 <= 0.0) => "doors_guard_shut",
                _ => "doors_guard",
            };
            tel.add(key, 1.0);
            tel.add("doors_locks_broken", (was_locked && !d.locked) as u32 as f64);
            loud = loud.max(l.unwrap_or(0.08));
        }
        // ---- the leaf moves
        let before = *d;
        if !rt.hinge.resting() {
            let was = rt.hinge;
            let step = rt.hinge.step(dt, &rt.law);
            if rt.hinge.rad < BLOCKS_01 * FULL_RAD && was.rad > rt.hinge.rad && bodies.iter().any(|(a, t, hp)| hp.alive && body_in(&d, rt, t.translation, a.id == rt.by)) {
                // Somebody stands in it: it stops on him and goes back.
                rt.hinge = Hinge { rad: was.rad.max(BLOCKS_01 * FULL_RAD + 0.01).min(rt.law.max_rad), ..default() };
                rt.hinge.push(true, 0.0, &rt.law);
                tel.add("doors_met_a_body", 1.0);
            } else if step.hit_rad_s > rt.law.brisk_rad_s * 1.1 {
                loud = loud.max(rt.law.noise(step.hit_rad_s));
            }
            d.open01 = (rt.hinge.rad / FULL_RAD).clamp(0.0, 1.0);
            d.speed = rt.hinge.vel / FULL_RAD;
            tel.set("door_last_open01", d.open01 as f64);
        } else if d.speed != 0.0 {
            d.speed = 0.0;
        } else if d.bypass_change_detection().open01 != rt.hinge.rad / FULL_RAD {
            d.open01 = rt.hinge.rad / FULL_RAD;
        }
        if before != *d || tf.is_added() || rt.solid == Some(solids.solids.len() - 1) || !rt.hinge.resting() {
            tf.set_if_neq(leaf_transform(&d, rt));
        }
        if loud > 0.0 {
            tel.set("door_last_loud", loud as f64);
            let pos = handle(&d, rt, d.hinge);
            // Their own doors do not alarm them; the agent sees the word of both.
            if rt.by == me || loud > 0.3 {
                bus.emit(GameEvent::Noise { pos, loudness: loud, kind: NoiseKind::Door, source: rt.by });
            }
            cues.write(SoundCue { cue: CueId::Door, pos, normal: None, vel: Vec3::ZERO, loud, dur_s: 0.0, surface: Surface::of(rt.material, "door"), source: rt.by, hold: None });
        }
        // ---- the wall it is, or is not
        let want = d.open01 < BLOCKS_01;
        let i = rt.solid.unwrap();
        if want != rt.blocks {
            rt.blocks = want;
            solids.solids[i].alive = want;
        } else if nav.hidden {
            solids.bypass_change_detection().solids[i].alive = want;
        }
        shut_n += want as u32;
    }
    nav.hidden = false;
    tel.set("doors_shut", shut_n as f64);
    tel.set("doors_us", t0.elapsed().as_secs_f64() * 1e6);
}

#[cfg(test)]
mod tests;
