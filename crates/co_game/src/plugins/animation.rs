//! MOTION lane (client side; MOTION2 in wave 1b). Procedural pose per actor -> `PoseC`
//! (`CoSet::Animation`): gait cycles with world-locked feet, foot IK on
//! `WorldSolids::ground_height`, landing tension, loadout weight (COMBAT's
//! `LoadoutView.*_mult` when filled), limp, hit reactions + body push from `BodyHit`, two-hand
//! weapon IK from `WeaponGrip` (GEAR), and the ragdoll hand-off on death (`PoseC.ragdoll = true`,
//! world-space joints, impulse from the last `BodyHit`).
//! Also writes `Kinematics.foot_contact` / `Kinematics.balance` for EVERY actor (player and
//! bots) and emits `GameEvent::Noise { Footstep | Landing }` at every foot plant (player AND
//! bots), loudness from gait x load x the material under the foot (co_motion::footstep).
use crate::state::*;
use bevy::prelude::*;
use co_core::events::NoiseKind;
use co_core::{Aabb, GameEvent, MaterialId};
use co_motion::{FootfallKind, Gait as MGait, GripInput, LoadMults, MotionExtra, MotionInput, MotionState, Ragdoll, Stance as MStance};

pub struct AnimationPlugin;

impl Plugin for AnimationPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (attach_motion, animate).chain().in_set(CoSet::Animation));
    }
}

/// Per-actor procedural motion state (MOTION-owned).
#[derive(Component)]
pub struct MotionC {
    pub state: MotionState,
    pub ragdoll: Option<Ragdoll>,
    /// Last body hit: (world point, direction, energy J).
    pub last_hit: Option<(Vec3, Vec3, f32)>,
    /// Remaining jump wind-up seconds (player only, mirrors the controller).
    pub windup: f32,
    /// Footfalls gathered over this frame's substeps (reused, no per-frame allocation).
    pub footfall_buf: Vec<co_motion::Footfall>,
}

/// Level surface info the footstep sounds need (cached per mission id).
#[derive(Default)]
pub struct SurfaceCache {
    mission: Option<u32>,
    base: Option<MaterialId>,
    water: Vec<Aabb>,
}

impl SurfaceCache {
    fn refresh(&mut self, mission: u32) {
        if self.mission == Some(mission) {
            return;
        }
        self.mission = Some(mission);
        self.water.clear();
        self.base = None;
        if let Some(def) = co_world::maps::level(mission) {
            self.base = Some(def.ground);
            for i in def.interactives.iter().filter(|i| i.kind == co_world::InteractiveKind::Water) {
                self.water.push(Aabb::new(i.center - i.size * 0.5, i.center + i.size * 0.5));
            }
        }
    }

    /// Material under a foot at world `p` (sole height): the solid whose top is the ground
    /// there, else a water volume the foot is in, else the level's base ground.
    fn material_at(&self, solids: &WorldSolids, p: Vec3) -> MaterialId {
        let mut best: Option<(f32, MaterialId)> = None;
        for s in &solids.solids {
            if !s.alive {
                continue;
            }
            let b = &s.aabb;
            if p.x >= b.min.x && p.x <= b.max.x && p.z >= b.min.z && p.z <= b.max.z && b.max.y <= p.y + 0.12 && b.max.y >= p.y - 0.6 && best.map_or(true, |(y, _)| b.max.y > y) {
                best = Some((b.max.y, s.material));
            }
        }
        if let Some((_, m)) = best {
            return m;
        }
        for w in &self.water {
            if p.x >= w.min.x && p.x <= w.max.x && p.z >= w.min.z && p.z <= w.max.z && p.y <= w.max.y + 0.05 && p.y >= w.min.y - 0.1 {
                return MaterialId::Water;
            }
        }
        self.base.unwrap_or(MaterialId::Dirt)
    }
}

#[allow(clippy::type_complexity)]
fn attach_motion(
    mut commands: Commands,
    q: Query<(Entity, Option<&ProportionsC>, Option<&NeedsRig>, Option<&Actor>, Has<Player>, Has<PoseC>), (With<Kinematics>, Without<MotionC>)>,
) {
    for (e, pc, nr, actor, is_player, has_pose) in &q {
        // Same proportions rule as BODY's rig (co_body::Archetype::derive) so bone lengths match.
        let props = pc.map(|p| p.0).unwrap_or_else(|| {
            let (h, b) = nr.map(|n| (n.height, n.build)).unwrap_or((1.8, 0.5));
            let cast = nr.and_then(|n| n.archetype);
            co_body::Archetype::derive_cast(h, b, cast, actor.map(|a| a.id.0).unwrap_or(0), is_player).2
        });
        let mut ec = commands.entity(e);
        ec.insert(MotionC { state: MotionState::new(props), ragdoll: None, last_hit: None, windup: 0.0, footfall_buf: Vec::with_capacity(8) });
        if !has_pose {
            ec.insert(PoseC::default());
        }
    }
}

fn map_gait(k: &Kinematics) -> MGait {
    match k.gait {
        Gait::Idle => MGait::Idle,
        Gait::Sneak => MGait::Sneak,
        Gait::Walk => MGait::Walk,
        Gait::Run => MGait::Run,
        Gait::Sprint => MGait::Sprint,
        Gait::Airborne | Gait::Landing => {
            if Vec2::new(k.velocity.x, k.velocity.z).length() > 3.5 {
                MGait::Run
            } else {
                MGait::Walk
            }
        }
    }
}

fn map_stance(s: Stance) -> MStance {
    match s {
        Stance::Stand => MStance::Stand,
        Stance::Crouch => MStance::Crouch,
        Stance::Prone => MStance::Prone,
    }
}

/// `LoadoutView` -> co_motion multipliers (0 = unset, co_motion keeps its own law).
pub fn load_mults(lo: Option<&LoadoutView>) -> (LoadMults, f32) {
    lo.map_or((LoadMults::default(), 0.0), |l| (LoadMults { speed: l.speed_mult, accel: l.accel_mult, jump: l.jump_mult, stride: l.stride_mult }, l.limp))
}

/// Test hook (`CO_MOTION2_GRIP=rifle|pistol|sniper|holster`): a synthetic `WeaponGrip` for
/// actors that have none, so the grip IK can be screenshot before/without GEAR.
fn fake_grip() -> Option<GripInput> {
    let v = std::env::var("CO_MOTION2_GRIP").ok()?;
    Some(match v.as_str() {
        "pistol" => GripInput { held: true, two_handed: false, length_m: 0.21, grip_from_butt: 0.05, foregrip_from_butt: 0.0 },
        "sniper" => GripInput { held: true, two_handed: true, length_m: 1.15, grip_from_butt: 0.30, foregrip_from_butt: 0.62 },
        "holster" => GripInput { held: false, two_handed: true, length_m: 0.95, grip_from_butt: 0.27, foregrip_from_butt: 0.55 },
        "unarmed" => GripInput { held: false, two_handed: false, length_m: 0.0, grip_from_butt: 0.0, foregrip_from_butt: 0.0 },
        _ => GripInput { held: true, two_handed: true, length_m: 0.95, grip_from_butt: 0.27, foregrip_from_butt: 0.55 },
    })
}

#[allow(clippy::type_complexity)]
fn animate(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    solids: Res<WorldSolids>,
    level: Option<Res<LevelInfo>>,
    mut bus: SimBus,
    mut tele: ResMut<Telemetry>,
    mut surf: Local<SurfaceCache>,
    mut fake: Local<Option<Option<GripInput>>>,
    mut test_limp: Local<Option<Option<f32>>>,
    mut q: Query<(
        &Transform,
        &mut Kinematics,
        &mut MotionC,
        &mut PoseC,
        Option<&AimState>,
        Option<&LoadoutView>,
        Option<&Health>,
        Option<&Actor>,
        Option<&ProportionsC>,
        Option<&WeaponGrip>,
        Has<Player>,
    )>,
) {
    let t0 = std::time::Instant::now();
    if time.delta_secs() <= 0.0 {
        return; // sim paused (briefing / pause menu): hold every pose
    }
    let dt = time.delta_secs().clamp(1e-4, 0.25);
    surf.refresh(level.map_or(0, |l| l.mission_id));
    let fake = *fake.get_or_insert_with(fake_grip);
    // Body hits this frame (rare): route to the victim's springs and remember the last one.
    let hits: Vec<(co_core::EntityId, co_core::BodyPart, Vec3, Vec3, f32)> = bus
        .read_new()
        .into_iter()
        .filter_map(|e| match e {
            GameEvent::BodyHit { victim, part, pos, dir, energy_j, .. } => Some((victim, part, pos, dir, energy_j)),
            _ => None,
        })
        .collect();
    let (mut n, mut n_rag, mut n_rest, mut n_steps) = (0u32, 0u32, 0u32, 0u32);
    for (tf, mut k, mut mc, mut pc, aim, lo, hp, actor, props, grip, is_player) in &mut q {
        n += 1;
        let mc = &mut *mc;
        if let Some(p) = props {
            if p.0 != mc.state.props {
                let keep = mc.state.clone();
                mc.state = MotionState::new(p.0);
                mc.state.hits = keep.hits;
            }
        }
        if let Some(a) = actor {
            for (v, part, pos, dir, e) in hits.iter() {
                if *v == a.id {
                    mc.state.apply_hit(*part, *dir, *e);
                    mc.last_hit = Some((*pos, *dir, *e));
                    if let Some(r) = mc.ragdoll.as_mut() {
                        r.impulse(*pos, co_motion::ragdoll_dv(*dir, *e) * 0.5);
                    }
                }
            }
        }
        let root = tf.translation;
        let ground = |x: f32, z: f32| solids.ground_height(x, z, root.y - 0.05);
        let alive = hp.map_or(true, |h| h.alive);
        if !alive {
            // Ragdoll hand-off: world-space particles seeded from the last live pose.
            if mc.ragdoll.is_none() {
                let world = co_motion::to_world(&pc.pose, root, k.body_yaw);
                let world = if co_body::pose_is_valid(&pc.pose) { world } else { co_motion::to_world(&mc.state.skel.rest_pose(), root, k.body_yaw) };
                let mut r = Ragdoll::from_world(&world, k.velocity);
                // Nearby solids become colliders (cached once; O(solids) at death only).
                for s in solids.solids.iter().filter(|s| s.alive) {
                    let c = s.aabb.center();
                    let h = s.aabb.half();
                    let dx = (c.x - root.x).abs() - h.x;
                    let dz = (c.z - root.z).abs() - h.z;
                    if dx < 2.5 && dz < 2.5 && s.aabb.max.y > root.y + 0.05 && r.colliders.len() < 16 {
                        r.colliders.push(s.aabb);
                    }
                }
                let (at, dv) = match mc.last_hit {
                    Some((p, d, e)) => (p, co_motion::ragdoll_dv(d, e)),
                    None => (world[co_body::Joint::Chest.index()], co_motion::basis(k.body_yaw).0 * -0.8),
                };
                r.impulse(at, dv);
                co_motion::ragdoll::go_limp(&mut r, k.body_yaw);
                mc.ragdoll = Some(r);
            }
            let r = mc.ragdoll.as_mut().unwrap();
            let rest_y = root.y;
            r.step(dt, &|x, z| solids.ground_height(x, z, rest_y + 0.3));
            n_rag += 1;
            if r.at_rest {
                n_rest += 1;
            }
            // Latest ragdoll's numbers (pair with screenshots).
            let pel = r.pos[co_body::Joint::Pelvis.index()];
            tele.set("motion.rag_x", pel.x as f64);
            tele.set("motion.rag_z", pel.z as f64);
            tele.set("motion.rag_pelvis_y", pel.y as f64);
            tele.set("motion.rag_head_y", r.pos[co_body::Joint::Head.index()].y as f64);
            tele.set("motion.rag_bone_err_pct", (r.max_bone_error() * 100.0) as f64);
            tele.set("motion.rag_speed", r.max_speed() as f64);
            tele.set("motion.rag_time", r.time as f64);
            pc.pose.joints = r.joints();
            pc.pose.root_offset = Vec3::ZERO;
            pc.ragdoll = true;
            k.foot_contact = 0.0;
            k.balance = 0.0;
            continue;
        }
        if mc.ragdoll.is_some() {
            mc.ragdoll = None; // revived
        }
        // Jump wind-up mirrors the player controller (same constant, same frame).
        let mut charge = 0.0;
        if is_player {
            if intent.jump_pressed && k.grounded && mc.windup <= 0.0 {
                mc.windup = co_motion::JUMP_WINDUP;
            }
            if mc.windup > 0.0 {
                mc.windup -= dt;
                charge = (1.0 - mc.windup / co_motion::JUMP_WINDUP).clamp(0.0, 1.0);
            }
        }
        let (mut aim_yaw, mut aim_pitch, ads) = aim.map_or((k.body_yaw, 0.0, 0.0), |a| (a.yaw, a.pitch, a.ads));
        // Same convergence as GEAR's held placement (player): the bore bends onto the reticle's
        // world point when it is > 2.5 m away and within ~20 deg, so hands and weapon agree.
        if let (true, Some(a)) = (is_player, aim) {
            let eye = root + Vec3::Y * 1.45;
            let to_t = a.target_point - eye;
            let dir = Quat::from_euler(EulerRot::YXZ, a.yaw, a.pitch, 0.0) * Vec3::NEG_Z;
            if a.target_point != Vec3::ZERO && to_t.length() > 2.5 && to_t.normalize().dot(dir) > 0.94 {
                let n = to_t.normalize();
                aim_yaw = (-n.x).atan2(-n.z);
                aim_pitch = n.y.clamp(-1.0, 1.0).asin();
            }
        }
        let (mults, mut limp) = load_mults(lo);
        if is_player {
            if let Some(l) = *test_limp.get_or_insert_with(|| std::env::var("CO_MOTION2_LIMP").ok().and_then(|v| v.parse::<f32>().ok())) {
                limp = l; // test hook: visible limp without a leg wound
            }
        }
        let grip_in = match grip {
            Some(g) => Some(GripInput { held: g.held, two_handed: g.two_handed, length_m: g.length_m, grip_from_butt: g.grip_from_butt, foregrip_from_butt: g.foregrip_from_butt }),
            None => fake,
        };
        let input = MotionInput {
            position: root,
            velocity: k.velocity,
            grounded: k.grounded,
            stance: map_stance(k.stance),
            gait: map_gait(&k),
            body_yaw: k.body_yaw,
            aim_yaw,
            aim_pitch,
            ads,
            lean: if is_player { intent.lean } else { 0.0 },
            jump_charge: charge,
            loadout_mass: lo.map_or(0.0, |l| l.total_mass),
            loadout_bulk: lo.map_or(0.0, |l| l.bulk),
            landing_speed: k.landing_speed,
            ground: &ground,
            extra: MotionExtra { mults, limp, grip: grip_in },
        };
        // Long frames (load): substeps of <= 0.05 s with the root interpolated along the frame's
        // motion, so the gait clock keeps pace with the controller (BUG-011) and every foot plant
        // of every substep is reported.
        let n_sub = (dt / 0.05).ceil().max(1.0) as usize;
        let from = if mc.state.initialized { mc.state.last_root } else { root };
        let mut pose = co_body::Pose::default();
        let mut falls = std::mem::take(&mut mc.footfall_buf);
        falls.clear();
        for i in 0..n_sub {
            let mut sub = MotionInput { ..input };
            sub.position = from.lerp(root, (i + 1) as f32 / n_sub as f32);
            if (sub.position - root).length() > 2.0 {
                sub.position = root; // teleport: no interpolation
            }
            pose = co_motion::step(&mut mc.state, &sub, dt / n_sub as f32);
            falls.extend(mc.state.footfalls.iter().copied());
        }
        pc.pose = pose;
        pc.ragdoll = false;
        k.foot_contact = mc.state.foot_contact;
        k.balance = mc.state.balance;
        // ---- footfalls -> Noise (AI hearing, FXHUD TAP TAP) -------------------------------
        let src = actor.map_or(co_core::EntityId(0), |a| a.id);
        let st = &mc.state;
        for ff in falls.iter() {
            let mat = surf.material_at(&solids, ff.pos);
            let (kind, loud) = match ff.kind {
                FootfallKind::Landing if ff.speed > 1.2 => (NoiseKind::Landing, co_motion::landing_loudness(ff.speed, st.params.load, mat)),
                FootfallKind::Landing => (NoiseKind::Footstep, co_motion::step_loudness(&st.params, 1.5, false, st.crouch, st.prone, mat, FootfallKind::Step)),
                kd => (NoiseKind::Footstep, co_motion::step_loudness(&st.params, ff.speed, st.sneak > 0.5, st.crouch, st.prone, mat, kd)),
            };
            if loud <= 0.0 {
                continue;
            }
            bus.emit(GameEvent::Noise { pos: ff.pos, loudness: loud, kind, source: src });
            n_steps += 1;
            tele.add("footsteps_emitted", 1.0);
            tele.add(&format!("footsteps.{}", co_motion::material_name(mat)), 1.0);
            if is_player {
                tele.add("footsteps_player", 1.0);
                tele.add(&format!("footsteps_player.{}", co_motion::material_name(mat)), 1.0);
                tele.set("motion2.last_step_loudness", loud as f64);
                tele.set("motion2.last_step_material", mat as u8 as f64);
                if kind == NoiseKind::Landing {
                    tele.add("landings_player", 1.0);
                    tele.set("motion2.last_landing_loudness", loud as f64);
                }
            }
        }
        mc.footfall_buf = falls;
        let st = &mc.state;
        if is_player {
            tele.set("motion.foot_contact", st.foot_contact as f64);
            tele.set("motion.balance", st.balance as f64);
            tele.set("motion.pelvis_comp_cm", (-(st.pel_x + st.dip) * 100.0) as f64);
            tele.set("motion.foot_clear_min_cm", (st.ground_clearance_min * 100.0) as f64);
            tele.set("motion.mode", st.mode as u8 as f64);
            tele.set("motion.planted", st.feet.iter().filter(|f| f.planted).count() as f64);
            tele.set("motion.load", st.params.load as f64);
            tele.set("motion.jump_charge", charge as f64);
            tele.set("motion2.limp_sev", st.limp_sev as f64);
            tele.set("motion2.hold", st.hold as f64);
            tele.set("motion2.grip", match grip_in {
                None => 0.0,
                Some(g) if !g.held => 3.0,
                Some(g) if g.two_handed => 1.0,
                Some(_) => 2.0,
            });
            tele.set("motion2.push_cm", (st.hits.push.length() * 100.0) as f64);
            tele.set("motion2.top_speed_anim", st.params.top_run as f64);
        }
    }
    tele.set("motion.actors", n as f64);
    tele.set("motion.ragdolls", n_rag as f64);
    tele.set("motion.ragdolls_resting", n_rest as f64);
    tele.set("motion2.steps_this_frame", n_steps as f64);
    let el = t0.elapsed().as_secs_f64();
    tele.set("motion.anim_ms", el * 1000.0);
    tele.set("motion2_anim_us", el * 1.0e6);
}
