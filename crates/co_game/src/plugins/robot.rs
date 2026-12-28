//! CHAR5 lane (wave 5b, D7): GOLIATH, the mission-11 war robot — model, armour plates that fall off, arms / legs
//! severed at the shoulder / hip, crawl after a leg loss, debris that falls and stays.
//!
//! * Pure model + damage rules: `co_body::robot` (pose, pieces, hit capsules, `apply_hit`, `Debris`; tested there).
//! * PostStartup `spawn_goliath`: on level 11 (or anywhere with `CO_CHAR5_ROBOT=1`) spawns ONE entity unless an
//!   entity with `RobotState` already exists: `Name("GOLIATH")`, `Actor {id 900, team 1}`, `Transform`, `Kinematics`,
//!   `AimState`, `Health` (1e6: COMBAT never kills it, the core does), `HitboxSet`, `RobotState`, `WeaponGrip`.
//!   Spot = a level prop/solid whose tag contains `goliath` / `robot_spot` / `boss` (SETS5), else `CO_CHAR5_ROBOT_AT=x,z`,
//!   else halfway from the player spawn to the end zone (QA spawn: 9 m in front of the player).
//!   TACTICS4 drives it: writes `Transform` (position / yaw), `Kinematics.velocity` (walk speed -> stomp cycle) and
//!   `AimState.pitch` (weapon arms); reads `RobotState` (phases, arm lost = weapon gone, leg lost = crawl).
//! * `CoSet::Damage` `robot_damage`: `GameEvent::BodyHit` on the robot -> `co_body::robot::apply_hit` -> `RobotState`
//!   (hp, attached); every loss emits `Explosion {source: Robot, by: GOLIATH_ID}` at the joint (small for plates /
//!   limbs, big for the core) and turns the lost meshes into debris. BodyHits credited to GOLIATH_ID (its own blasts /
//!   fragments) are ignored so a plate popping off never chains into the core.
//! * `CoSet::Rig` `robot_rig`: procedural pose (stomp / crawl / slump), mesh groups placed per bone, hit capsules,
//!   `WeaponGrip.muzzle_world` (right gun, else left pod), debris stepping (lands and stays).
//! * FX6 hooks (sparks / oil): telemetry `robot_stump<k>_x/y/z` (k = 0..5, world point of each lost part's joint,
//!   `robot_stumps` = count), `robot_last_loss` (RobotPart index) + `robot_last_loss_age`; plus the `Explosion` events.
//! * QA: `CO_CHAR5_ROBOT=1` (spawn anywhere), `CO_CHAR5_ROBOT_TEST=<s>` (every s seconds a scripted BodyHit strips the
//!   next part: chest plate, back plate, right shoulder plate, right arm, left thigh plate, left leg -> crawl, head plate,
//!   head; `CO_CHAR5_ROBOT_TEST_KILL=1` ends with the core), `CO_CHAR5_ROBOT_WALK=<m/s>` (walks back and forth on x
//!   when nobody else drives it), `CO_CHAR5_ROBOT_YAW=<rad>`.
//! * Telemetry: `robot_n`, `robot_us`, `robot_health01`, `robot_attached_mask`, `robot_plates_left`, `robot_limbs_left`,
//!   `robot_crawl`, `robot_dead`, `robot_top_y` (silhouette top above its feet), `robot_len` (silhouette length along its
//!   facing), `robot_pieces_drawn`, `robot_debris`, `robot_debris_resting`, `robot_losses`, `robot_x/y/z`, `robot_hitboxes`.
//! Kill switch for every runtime behaviour added here: `CO_CHAR5_OFF=1`.
use crate::state::*;
use bevy::prelude::*;
use co_body::robot::{self as rb, Debris, RobotBone, RobotLoss, RobotMat, RobotPiece, RobotPoseIn, Shape};
use co_core::{BodyPart, EntityId, GameEvent, RobotPart};

pub struct RobotPlugin;

impl Plugin for RobotPlugin {
    fn build(&self, app: &mut App) {
        if env_on("CO_CHAR5_OFF") {
            return;
        }
        app.add_systems(PostStartup, spawn_goliath)
            .add_systems(Update, robot_test_hits.in_set(CoSet::Combat))
            .add_systems(Update, robot_damage.in_set(CoSet::Damage))
            .add_systems(Update, robot_rig.in_set(CoSet::Rig));
    }
}

/// GOLIATH's actor id (bots are 100+, the range dummy 9001).
pub const GOLIATH_ID: EntityId = EntityId(900);

fn env_on(k: &str) -> bool {
    std::env::var(k).is_ok_and(|v| v == "1")
}

fn env_f(k: &str) -> Option<f32> {
    std::env::var(k).ok().and_then(|v| v.parse().ok())
}

/// One merged mesh entity: all pieces of one (bone, part, material).
struct Group {
    part: RobotPart,
    bone: RobotBone,
    entity: Entity,
    /// Debris set index once the group fell off.
    debris: Option<usize>,
}

struct DebrisSet {
    body: Debris,
    /// (group index, offset from the body centre, rotation relative to the body).
    members: Vec<(usize, Vec3, Quat)>,
}

#[derive(Component)]
struct GoliathRig {
    groups: Vec<Group>,
    debris: Vec<DebrisSet>,
    phase: f32,
    dead_t: f32,
    pose: co_body::Pose,
    hb: Vec<(BodyPart, co_core::Capsule)>,
    losses: u32,
    /// (part, robot-local anchor) of every lost part (FX6 stumps).
    stumps: Vec<(RobotPart, Vec3)>,
    last_loss: Option<(RobotPart, f32)>,
    walk_dir: f32,
    test_step: usize,
    test_t: f32,
}

fn piece_mesh(p: &RobotPiece) -> Mesh {
    match p.shape {
        Shape::Box => Mesh::from(Cuboid::new(1.0, 1.0, 1.0)).transformed_by(Transform { translation: p.center, rotation: p.rot, scale: p.size }),
        Shape::Cyl => Mesh::from(Cylinder::new(0.5, 1.0).mesh().resolution(14)).transformed_by(Transform {
            translation: p.center,
            rotation: p.rot * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            scale: Vec3::new(p.size.x, p.size.z, p.size.y),
        }),
        Shape::Ball => Sphere::new(0.5).mesh().uv(14, 9).transformed_by(Transform { translation: p.center, rotation: p.rot, scale: p.size }),
    }
}

/// Robot spot from the level data (SETS5 tags), env override, or the route midpoint.
fn goliath_spot(mission: u32, spawns: Option<&SpawnPoints>, level: Option<&LevelInfo>, qa: bool) -> Vec3 {
    if let Some((x, z)) = std::env::var("CO_CHAR5_ROBOT_AT").ok().and_then(|v| {
        let mut it = v.split(',').filter_map(|s| s.trim().parse::<f32>().ok());
        Some((it.next()?, it.next()?))
    }) {
        return Vec3::new(x, 0.0, z);
    }
    let tagged = |t: &str| {
        let t = t.to_ascii_lowercase();
        t.contains("goliath") || t.contains("robot_spot") || t.contains("boss")
    };
    if let Some(def) = co_world::maps::level(mission) {
        if let Some(p) = def.props.iter().find(|p| tagged(&p.tag)) {
            return Vec3::new(p.center.x, 0.0, p.center.z);
        }
        if let Some(s) = def.solids.iter().find(|s| tagged(&s.tag)) {
            // Stands ON the tagged solid (an arena plinth / gantry deck).
            return Vec3::new(s.center.x, s.center.y + s.size.y * 0.5, s.center.z);
        }
    }
    let (sp, yaw) = spawns.map(|s| (s.player, s.player_yaw)).unwrap_or((Vec3::ZERO, 0.0));
    if qa || level.is_none() {
        return sp + Quat::from_rotation_y(yaw) * Vec3::new(0.0, 0.0, -9.0);
    }
    let l = level.unwrap();
    let end = (l.end_zone.min + l.end_zone.max) * 0.5;
    let mid = sp.lerp(end, 0.5);
    Vec3::new(mid.x, 0.0, mid.z)
}

#[allow(clippy::too_many_arguments)]
fn spawn_goliath(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    level: Option<Res<LevelInfo>>,
    spawns: Option<Res<SpawnPoints>>,
    solids: Res<WorldSolids>,
    existing: Query<(), With<RobotState>>,
    mut tel: ResMut<Telemetry>,
) {
    let mission = level.as_ref().map_or(0, |l| l.mission_id);
    let qa = env_on("CO_CHAR5_ROBOT");
    tel.set("robot_n", 0.0);
    if !(mission == 11 || qa) || !existing.is_empty() {
        return;
    }
    let mut pos = goliath_spot(mission, spawns.as_deref(), level.as_deref(), qa);
    // Ground level (not a roof above the spot): SETS5 can raise it with a tagged solid (its top) instead.
    pos.y = if pos.y > 0.0 { pos.y } else { solids.ground_height(pos.x, pos.z, 1.0) };
    // Face the player spawn (TACTICS4 turns it afterwards).
    let sp = spawns.as_ref().map_or(pos + Vec3::Z, |s| s.player);
    let to = sp - pos;
    let yaw = env_f("CO_CHAR5_ROBOT_YAW").unwrap_or_else(|| (-to.x).atan2(-to.z));
    let tf = Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw));

    let mat_handles: Vec<Handle<StandardMaterial>> = RobotMat::ALL
        .iter()
        .map(|m| {
            let c = m.rgb();
            let base = Color::srgb(c[0], c[1], c[2]);
            mats.add(if m.unlit() {
                StandardMaterial { base_color: base, emissive: base.to_linear() * 3.0, unlit: true, ..default() }
            } else {
                // A low emissive keeps the ivory plates / hazard orange readable under the night grade (SETS' `k.glow`
                // rule: emissive = a share of the unlit base colour); frame and dark masses stay dark for the silhouette.
                let glow = match m {
                    RobotMat::Plate => 0.22,
                    RobotMat::Accent => 0.35,
                    _ => 0.0,
                };
                StandardMaterial { base_color: base, emissive: base.to_linear() * glow, perceptual_roughness: if *m == RobotMat::Plate { 0.6 } else { 0.5 }, reflectance: 0.35, ..default() }
            })
        })
        .collect();
    // Merge pieces per (bone, part, material).
    let pieces = rb::robot_pieces();
    let mut keys: Vec<(RobotBone, RobotPart, RobotMat)> = Vec::new();
    for p in &pieces {
        let k = (p.bone, p.part, p.mat);
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    let mut groups = Vec::with_capacity(keys.len());
    let mut tris = 0usize;
    for (bone, part, mat) in keys {
        let mut it = pieces.iter().filter(|p| p.bone == bone && p.part == part && p.mat == mat).map(piece_mesh);
        let Some(mut m) = it.next() else { continue };
        for x in it {
            let _ = m.merge(&x);
        }
        tris += m.indices().map_or(0, |i| i.len() / 3);
        let mi = RobotMat::ALL.iter().position(|x| *x == mat).unwrap_or(0);
        let e = commands
            .spawn((Name::new(format!("GoliathPart {part:?} {bone:?} {mat:?}")), Mesh3d(meshes.add(m)), MeshMaterial3d(mat_handles[mi].clone()), tf, Visibility::Inherited))
            .id();
        groups.push(Group { part, bone, entity: e, debris: None });
    }
    let pose = rb::robot_pose(&RobotPoseIn::default());
    commands.spawn((
        Name::new("GOLIATH"),
        Actor { id: GOLIATH_ID, team: 1 },
        tf,
        Visibility::Inherited,
        Kinematics { grounded: true, body_yaw: yaw, balance: 1.0, foot_contact: 1.0, ..default() },
        AimState { yaw, ..default() },
        Health { hp: 1.0e6, max: 1.0e6, regen_cap: 1.0e6, ..default() },
        HitboxSet::default(),
        RobotState::default(),
        WeaponGrip { held: true, two_handed: true, length_m: 1.05, name: "GOLIATH rotary gun".into(), ..default() },
        GoliathRig {
            groups,
            debris: Vec::new(),
            phase: 0.0,
            dead_t: 0.0,
            pose,
            hb: Vec::new(),
            losses: 0,
            stumps: Vec::new(),
            last_loss: None,
            walk_dir: 1.0,
            test_step: 0,
            test_t: 0.0,
        },
    ));
    tel.set("robot_n", 1.0);
    tel.set("robot_mesh_tris", tris as f64);
    tel.set("robot_groups", pieces.len() as f64);
    eprintln!("[char5] GOLIATH spawned at ({:.1}, {:.1}, {:.1}) yaw {:.2} (mission {mission}, qa {qa})", pos.x, pos.y, pos.z, yaw);
}

/// QA: scripted hits that strip GOLIATH part by part through the real damage path (BodyHit on the bus).
fn robot_test_hits(time: Res<Time>, mut q: Query<(&mut GoliathRig, &GlobalTransform)>, mut out: EventWriter<SimEvent>, mut every: Local<Option<Option<f32>>>) {
    let Some(step_s) = *every.get_or_insert_with(|| env_f("CO_CHAR5_ROBOT_TEST")) else { return };
    let kill = env_on("CO_CHAR5_ROBOT_TEST_KILL");
    // (body part struck, damage): each line takes exactly one plate / limb / head off.
    const SEQ: [(BodyPart, f32); 9] = [
        (BodyPart::Chest, 230.0),
        (BodyPart::UpperBack, 230.0),
        (BodyPart::UpperArmR, 140.0),
        (BodyPart::LowerArmR, 400.0),
        (BodyPart::UpperLegFrontL, 140.0),
        (BodyPart::LowerLegFrontL, 400.0),
        (BodyPart::Head, 90.0),
        (BodyPart::Head, 200.0),
        (BodyPart::Chest, 600.0),
    ];
    for (mut rig, gt) in &mut q {
        rig.test_t += time.delta_secs();
        let n = if kill { SEQ.len() } else { SEQ.len() - 1 };
        if rig.test_step < n && rig.test_t >= step_s * (rig.test_step + 1) as f32 {
            let (part, damage) = SEQ[rig.test_step];
            rig.test_step += 1;
            let pos = gt.translation() + Vec3::Y * 2.0;
            out.write(SimEvent(GameEvent::BodyHit { victim: GOLIATH_ID, shooter: EntityId(1), part, pos, dir: Vec3::NEG_Z, damage, energy_j: 3000.0, projectile: None }));
        }
    }
}

#[allow(clippy::type_complexity)]
fn robot_damage(
    mut ev: EventReader<SimEvent>,
    mut q: Query<(&Actor, &Transform, &mut RobotState, &mut GoliathRig)>,
    mut boom: EventWriter<Explosion>,
    mut tel: ResMut<Telemetry>,
) {
    let hits: Vec<(BodyPart, f32, Vec3, EntityId, EntityId)> = ev
        .read()
        .filter_map(|e| match &e.0 {
            GameEvent::BodyHit { victim, shooter, part, damage, dir, .. } => Some((*part, *damage, *dir, *victim, *shooter)),
            _ => None,
        })
        .collect();
    if hits.is_empty() {
        return;
    }
    for (actor, tf, mut st, mut rig) in &mut q {
        for &(part, damage, dir, victim, shooter) in &hits {
            // Its own part detonations (ARMS turns every Explosion into blast BodyHits + fragments credited to `by`)
            // never damage it: a plate popping off must not chain into the core.
            if victim != actor.id || shooter == GOLIATH_ID {
                continue;
            }
            let st = &mut *st;
            let losses = rb::apply_hit(&mut st.hp, &mut st.attached, part, damage);
            for loss in losses {
                let (lost, radius, energy) = match loss {
                    RobotLoss::PlateOff(p) => (p, 1.2, 1.5e4),
                    RobotLoss::LimbOff(p) => (p, 2.0, 4.0e4),
                    RobotLoss::HeadOff => (RobotPart::Head, 1.5, 2.5e4),
                    RobotLoss::CoreDestroyed => (RobotPart::Core, 7.0, 1.2e6),
                };
                let local = rb::loss_anchor(&rig.pose, lost);
                let world = tf.transform_point(local);
                // Credited to the robot itself (see above); `shooter` keeps the kill credit via the BodyHit that did it.
                let _ = shooter;
                boom.write(Explosion { pos: world, radius, energy_j: energy, source: ExplosionSource::Robot, by: GOLIATH_ID });
                rig.losses += 1;
                rig.stumps.push((lost, local));
                rig.last_loss = Some((lost, 0.0));
                detach(&mut rig, lost, tf, dir);
                tel.set("robot_last_loss", lost.index() as f64);
                eprintln!("[char5] GOLIATH lost {loss:?} at ({:.1}, {:.1}, {:.1})", world.x, world.y, world.z);
            }
        }
    }
}

/// Turn the meshes of a lost part into one rigid debris body (limbs take their plates with them; the core vanishes).
fn detach(rig: &mut GoliathRig, lost: RobotPart, tf: &Transform, dir: Vec3) {
    let belongs = |g: &Group| match lost {
        RobotPart::ArmL | RobotPart::ArmR | RobotPart::LegL | RobotPart::LegR => g.bone.limb() == Some(lost),
        RobotPart::Head => g.bone == RobotBone::Head,
        RobotPart::Core => false,
        p => g.part == p,
    };
    let robot_m = tf.compute_matrix();
    let idx: Vec<usize> = (0..rig.groups.len()).filter(|&i| rig.groups[i].debris.is_none() && belongs(&rig.groups[i])).collect();
    if idx.is_empty() {
        return;
    }
    // Current world transform of each member (from the last pose), centre = mean.
    let mut wts = Vec::with_capacity(idx.len());
    for &i in &idx {
        let f = rb::bone_frame(&rig.pose, rig.groups[i].bone, Vec3::X);
        let pw = robot_m.transform_point3(f.0);
        let rw = tf.rotation * f.1;
        wts.push((pw, rw));
    }
    // Body centre = centroid of the pieces' real geometry (a group's transform origin is its bone joint, which can sit
    // a metre away from the mesh: the chest plate rides 1 m above the pelvis joint and would hover once landed).
    let pieces = rb::robot_pieces();
    let (mut sum, mut n) = (Vec3::ZERO, 0.0f32);
    for (&i, &(pw, rw)) in idx.iter().zip(wts.iter()) {
        let g = &rig.groups[i];
        for p in pieces.iter().filter(|p| p.bone == g.bone && p.part == g.part) {
            sum += pw + rw * p.center;
            n += 1.0;
        }
    }
    let centre = if n > 0.0 { sum / n } else { wts.iter().map(|w| w.0).sum::<Vec3>() / wts.len() as f32 };
    let body_rot = tf.rotation;
    let out = (centre - tf.translation).with_y(0.0).normalize_or(tf.rotation * Vec3::X);
    let push = dir.with_y(0.0).normalize_or(Vec3::ZERO);
    let k = rig.losses as f32;
    let vel = out * 2.2 + push * 1.5 + Vec3::Y * if lost.is_plate() { 2.5 } else { 1.6 };
    let spin = Vec3::new(2.5 + (k * 1.7).sin(), 1.0 + (k * 2.3).cos(), 2.0 * (k * 0.9).sin());
    let half = if lost.is_limb() { 0.17 } else { 0.07 };
    let set = rig.debris.len();
    let members = idx
        .iter()
        .zip(wts.iter())
        .map(|(&i, &(pw, rw))| (i, body_rot.inverse() * (pw - centre), (body_rot.inverse() * rw).normalize()))
        .collect();
    for &i in &idx {
        rig.groups[i].debris = Some(set);
    }
    rig.debris.push(DebrisSet { body: Debris::new(centre, body_rot, vel, spin, half), members });
}

#[allow(clippy::type_complexity)]
fn robot_rig(
    time: Res<Time>,
    solids: Res<WorldSolids>,
    mut q: Query<(&mut Transform, &mut Kinematics, &AimState, &RobotState, &mut GoliathRig, &mut HitboxSet, &mut WeaponGrip)>,
    mut parts: Query<(&mut Transform, &mut Visibility), Without<GoliathRig>>,
    mut tel: ResMut<Telemetry>,
    mut walk: Local<Option<Option<f32>>>,
) {
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs().min(0.25);
    let walk_v = *walk.get_or_insert_with(|| env_f("CO_CHAR5_ROBOT_WALK"));
    for (mut tf, mut kin, aim, st, mut rig, mut hb, mut grip) in &mut q {
        let rig = &mut *rig;
        let base = RobotPoseIn::default().with_attached(&st.attached);
        // QA walk (only when nobody else moves it): back and forth along the robot's own x axis.
        if let Some(v) = walk_v.filter(|_| !base.dead) {
            let v = if base.crawling() { v * 0.35 } else { v };
            if rig.phase.rem_euclid(std::f32::consts::TAU * 3.0) < 0.05 && rig.phase > 1.0 {
                rig.walk_dir = -rig.walk_dir;
            }
            let side = tf.rotation * Vec3::X;
            kin.velocity = side * v * rig.walk_dir;
            tf.translation += kin.velocity * dt;
            tf.translation.y = solids.ground_height(tf.translation.x, tf.translation.z, tf.translation.y + 0.6);
        }
        let speed = kin.velocity.with_y(0.0).length();
        let speed01 = (speed / 2.5).clamp(0.0, 1.0);
        if base.dead {
            rig.dead_t += dt;
        }
        // Stomp cadence ~0.9 Hz at full speed; crawl pulls slower; idle keeps a slow servo breathing.
        let rate = if base.crawling() { 1.6 + 2.0 * speed01 } else { 0.4 + 5.2 * speed01 };
        if !base.dead {
            rig.phase += rate * dt;
        }
        let inp = RobotPoseIn { phase: rig.phase, speed01: if base.crawling() { speed01.max(0.4) } else { speed01 }, aim_pitch: aim.pitch, dead_t: rig.dead_t, ..base };
        rig.pose = rb::robot_pose(&inp);
        let m = tf.compute_matrix();

        // Hit capsules (world).
        rb::robot_hitboxes(&rig.pose, &st.attached, &mut rig.hb);
        hb.parts.clear();
        for (bp, c) in rig.hb.iter() {
            hb.parts.push((*bp, co_core::Capsule::new(m.transform_point3(c.a), m.transform_point3(c.b), c.radius)));
        }
        // Weapon muzzle (right gun first).
        let mz = rb::muzzles(&rig.pose, &st.attached);
        grip.held = !base.dead && (mz[0].is_some() || mz[1].is_some());
        if let Some(p) = mz[1].or(mz[0]) {
            grip.muzzle_world = m.transform_point3(p);
        }

        // Mesh groups on the robot.
        let mut drawn = 0u32;
        let (mut lo_y, mut hi_y, mut lo_f, mut hi_f) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for g in &rig.groups {
            if g.debris.is_some() {
                continue;
            }
            let Ok((mut t, mut vis)) = parts.get_mut(g.entity) else { continue };
            let shown = st.attached[g.part.index()]
                && g.bone.limb().is_none_or(|l| st.attached[l.index()])
                && (g.bone != RobotBone::Head || st.attached[RobotPart::Head.index()]);
            if !shown {
                *vis = Visibility::Hidden;
                continue;
            }
            let f = rb::bone_frame(&rig.pose, g.bone, Vec3::X);
            t.translation = m.transform_point3(f.0);
            t.rotation = tf.rotation * f.1;
            *vis = Visibility::Inherited;
            drawn += 1;
            let (a, b) = g.bone.joints();
            for j in [a, b] {
                let p = rig.pose.get(j);
                lo_y = lo_y.min(p.y);
                hi_y = hi_y.max(p.y);
                lo_f = lo_f.min(p.z);
                hi_f = hi_f.max(p.z);
            }
        }
        // Debris: fall, bounce, stay.
        let mut resting = 0u32;
        let mut air_max = 0.0f32;
        let mut debris_y_max = 0.0f32;
        for set in rig.debris.iter_mut() {
            let ground = solids.ground_height(set.body.pos.x, set.body.pos.z, set.body.pos.y + 0.3);
            set.body.step(dt, ground);
            resting += set.body.resting as u32;
            if set.body.resting {
                air_max = air_max.max(set.body.pos.y - set.body.half - ground);
                debris_y_max = debris_y_max.max(set.body.pos.y - tf.translation.y);
            }
            for &(gi, off, rel) in &set.members {
                let Some(g) = rig.groups.get(gi) else { continue };
                if let Ok((mut t, mut vis)) = parts.get_mut(g.entity) {
                    t.rotation = (set.body.rot * rel).normalize();
                    t.translation = set.body.pos + set.body.rot * off;
                    *vis = Visibility::Inherited;
                }
            }
        }
        if let Some((_, age)) = rig.last_loss.as_mut() {
            *age += dt;
            tel.set("robot_last_loss_age", *age as f64);
        }
        // Telemetry.
        let mask: u32 = st.attached.iter().enumerate().map(|(i, a)| (*a as u32) << i).sum();
        let plates = RobotPart::ALL.iter().filter(|p| p.is_plate() && st.attached[p.index()]).count();
        let limbs = RobotPart::ALL.iter().filter(|p| p.is_limb() && st.attached[p.index()]).count();
        tel.set("robot_health01", st.health01() as f64);
        tel.set("robot_attached_mask", mask as f64);
        tel.set("robot_plates_left", plates as f64);
        tel.set("robot_limbs_left", limbs as f64);
        tel.set("robot_crawl", inp.crawling() as u8 as f64);
        tel.set("robot_dead", base.dead as u8 as f64);
        tel.set("robot_top_y", if hi_y > lo_y { (hi_y - lo_y.min(0.0).max(-1.0)) as f64 } else { 0.0 });
        tel.set("robot_len", if hi_f > lo_f { (hi_f - lo_f) as f64 } else { 0.0 });
        tel.set("robot_pieces_drawn", drawn as f64);
        tel.set("robot_debris", rig.debris.len() as f64);
        tel.set("robot_debris_resting", resting as f64);
        // Resting debris height over the ground it landed on (0 = lying on it) and highest resting piece above the robot's feet.
        tel.set("robot_debris_air_max", air_max as f64);
        tel.set("robot_debris_y_max", debris_y_max as f64);
        tel.set("robot_losses", rig.losses as f64);
        tel.set("robot_hitboxes", hb.parts.len() as f64);
        tel.set("robot_phase", rig.phase as f64);
        for (k, v) in [("robot_x", tf.translation.x), ("robot_y", tf.translation.y), ("robot_z", tf.translation.z), ("robot_yaw", kin.body_yaw)] {
            tel.set(k, v as f64);
        }
        tel.set("robot_stumps", rig.stumps.len().min(6) as f64);
        for (k, (part, _)) in rig.stumps.iter().rev().take(6).enumerate() {
            let w = m.transform_point3(rb::loss_anchor(&rig.pose, *part));
            tel.set(&format!("robot_stump{k}_x"), w.x as f64);
            tel.set(&format!("robot_stump{k}_y"), w.y as f64);
            tel.set(&format!("robot_stump{k}_z"), w.z as f64);
        }
    }
    tel.set("robot_us", t0.elapsed().as_secs_f64() * 1e6);
}
