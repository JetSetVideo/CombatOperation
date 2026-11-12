//! MOTION lane (client side). Procedural pose per actor -> `PoseC` (`CoSet::Animation`):
//! gait cycles with world-locked feet, foot IK on `WorldSolids::ground_height`, landing
//! tension, loadout weight, hit reactions from `BodyHit`, and the ragdoll hand-off on death
//! (`PoseC.ragdoll = true`, world-space joints, impulse from the last `BodyHit`).
//! Also writes `Kinematics.foot_contact` / `Kinematics.balance` for EVERY actor (player and
//! bots) from `co_motion` — COMBAT turns those into reticle stability.
use crate::state::*;
use bevy::prelude::*;
use co_core::GameEvent;
use co_motion::{Gait as MGait, MotionInput, MotionState, Ragdoll, Stance as MStance};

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
            co_body::Archetype::derive(h, b, actor.map(|a| a.id.0).unwrap_or(0), is_player).2
        });
        let mut ec = commands.entity(e);
        ec.insert(MotionC { state: MotionState::new(props), ragdoll: None, last_hit: None, windup: 0.0 });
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

#[allow(clippy::type_complexity)]
fn animate(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    solids: Res<WorldSolids>,
    mut events: EventReader<SimEvent>,
    mut tele: ResMut<Telemetry>,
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
        Has<Player>,
    )>,
) {
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs().clamp(1e-4, 0.05);
    // Body hits this frame (rare): route to the victim's springs and remember the last one.
    let hits: Vec<(co_core::EntityId, co_core::BodyPart, Vec3, Vec3, f32)> = events
        .read()
        .filter_map(|e| match &e.0 {
            GameEvent::BodyHit { victim, part, pos, dir, energy_j, .. } => Some((*victim, *part, *pos, *dir, *energy_j)),
            _ => None,
        })
        .collect();
    let (mut n, mut n_rag, mut n_rest) = (0u32, 0u32, 0u32);
    for (tf, mut k, mut mc, mut pc, aim, lo, hp, actor, props, is_player) in &mut q {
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
        let (aim_yaw, aim_pitch, ads) = aim.map_or((k.body_yaw, 0.0, 0.0), |a| (a.yaw, a.pitch, a.ads));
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
        };
        let pose = co_motion::step(&mut mc.state, &input, dt);
        pc.pose = pose;
        pc.ragdoll = false;
        k.foot_contact = mc.state.foot_contact;
        k.balance = mc.state.balance;
        if is_player {
            let st = &mc.state;
            tele.set("motion.foot_contact", st.foot_contact as f64);
            tele.set("motion.balance", st.balance as f64);
            tele.set("motion.pelvis_comp_cm", (-(st.pel_x + st.dip) * 100.0) as f64);
            tele.set("motion.foot_clear_min_cm", (st.ground_clearance_min * 100.0) as f64);
            tele.set("motion.mode", st.mode as u8 as f64);
            tele.set("motion.planted", st.feet.iter().filter(|f| f.planted).count() as f64);
            tele.set("motion.load", st.params.load as f64);
            tele.set("motion.jump_charge", charge as f64);
        }
    }
    tele.set("motion.actors", n as f64);
    tele.set("motion.ragdolls", n_rag as f64);
    tele.set("motion.ragdolls_resting", n_rest as f64);
    tele.set("motion.anim_ms", t0.elapsed().as_secs_f64() * 1000.0);
}
