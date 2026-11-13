//! MOTION lane (client side). Player character controller: look, stance (stand / crouch /
//! prone toggles), lean, gait, gravity + jump with a takeoff wind-up, landing, collision
//! against `WorldSolids`, stealth signature. Speeds, acceleration and jump height come from
//! `co_motion::MotionParams` (proportions + `LoadoutView.total_mass/bulk`): heavier kit =
//! slower, shorter strides, lower jumps. `Kinematics.foot_contact/balance` are written by
//! the animation system (co_motion's foot IK) right after this one, same frame.
use crate::state::*;
use bevy::prelude::*;
use co_core::EntityId;
use co_motion::{Gait as MGait, MotionParams, Stance as MStance};

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_player).add_systems(Update, (sync_cast, apply_look, move_player).chain().in_set(CoSet::Movement));
    }
}

pub const RADIUS: f32 = 0.35;
pub const PLAYER_ID: EntityId = EntityId(1);
pub const HEIGHT: f32 = 1.8;

/// Player-only controller memory (MOTION-owned).
#[derive(Component, Default)]
pub struct Controller {
    /// Seconds left before the jump launches (takeoff crouch), 0 = none pending.
    pub windup: f32,
    /// Where this controller left the player last frame (detects other writers of the Transform).
    pub last_set: Option<Vec3>,
}

fn spawn_player(mut commands: Commands, spawns: Res<SpawnPoints>) {
    let rig = NeedsRig { outfit: Color::srgb(0.18, 0.26, 0.42), ..default() };
    // Same rule BODY's rig uses, published so BODY + MOTION share one silhouette.
    let props = co_body::Archetype::derive_cast(rig.height, rig.build, rig.archetype, 1, true).2;
    commands.spawn((
        Name::new("Player"),
        Player,
        Actor { id: EntityId(1), team: 0 },
        Transform::from_translation(spawns.player).with_rotation(Quat::from_rotation_y(spawns.player_yaw)),
        Visibility::default(),
        Kinematics { body_yaw: spawns.player_yaw, grounded: true, foot_contact: 1.0, balance: 1.0, ..default() },
        AimState { yaw: spawns.player_yaw, ..default() },
        Health::default(),
        Stress::default(),
        LoadoutView::default(),
        StealthSignature::default(),
        ProportionsC(props),
        Controller::default(),
        rig,
    ));
}

/// Casting (CAMPAIGN sets `NeedsRig.archetype` for the mission agent in PostStartup): keep the
/// player's `ProportionsC` = `co_body::Archetype::derive_cast(..)`, the same rule as the rig, so
/// BODY and MOTION share one silhouette (animation.rs re-syncs its skeleton on change).
fn sync_cast(mut q: Query<(&NeedsRig, &mut ProportionsC), (With<Player>, Changed<NeedsRig>)>) {
    for (nr, mut pc) in &mut q {
        let p = co_body::Archetype::derive_cast(nr.height, nr.build, nr.archetype, 1, true).2;
        if pc.0 != p {
            pc.0 = p;
        }
    }
}

fn apply_look(intent: Res<PlayerIntent>, mut q: Query<&mut AimState, With<Player>>) {
    let Ok(mut aim) = q.single_mut() else { return };
    aim.yaw -= intent.look_delta.x;
    aim.pitch = (aim.pitch + intent.look_delta.y).clamp(-1.35, 1.25);
    if intent.shoulder_swap_pressed {
        aim.shoulder = -aim.shoulder;
    }
}

/// Push a vertical cylinder (feet at `p.y`) out of every solid it overlaps on XZ.
pub fn collide(solids: &WorldSolids, mut p: Vec3, radius: f32, height: f32) -> Vec3 {
    for s in solids.solids.iter().filter(|s| s.alive) {
        let b = &s.aabb;
        if b.max.y <= p.y + 0.55 || b.min.y >= p.y + height {
            continue; // step-able or overhead
        }
        let cx = p.x.clamp(b.min.x, b.max.x);
        let cz = p.z.clamp(b.min.z, b.max.z);
        let d = Vec2::new(p.x - cx, p.z - cz);
        let dist = d.length();
        if dist < radius {
            if dist > 1e-5 {
                let push = d / dist * (radius - dist);
                p.x += push.x;
                p.z += push.y;
            } else {
                // Centre inside the box: leave by the nearest face.
                let opts = [(b.min.x - radius - p.x, 0.0), (b.max.x + radius - p.x, 0.0), (0.0, b.min.z - radius - p.z), (0.0, b.max.z + radius - p.z)];
                let best = opts.iter().min_by(|a, c| (a.0.abs() + a.1.abs()).partial_cmp(&(c.0.abs() + c.1.abs())).unwrap()).unwrap();
                p.x += best.0;
                p.z += best.1;
            }
        }
    }
    p
}

/// Standing room needed to leave a low stance (no solid between y+0.3 and y+h over the feet).
fn headroom(solids: &WorldSolids, p: Vec3, h: f32) -> bool {
    !solids.solids.iter().filter(|s| s.alive).any(|s| {
        let b = &s.aabb;
        p.x + 0.25 > b.min.x && p.x - 0.25 < b.max.x && p.z + 0.25 > b.min.z && p.z - 0.25 < b.max.z && b.min.y < p.y + h && b.max.y > p.y + 0.6
    })
}

#[allow(clippy::type_complexity)]
fn move_player(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    solids: Res<WorldSolids>,
    mut q: Query<(&mut Transform, &mut Kinematics, &AimState, &LoadoutView, &mut StealthSignature, &Health, &ProportionsC, &mut Controller), With<Player>>,
    mut bus: SimBus,
    mut tele: ResMut<Telemetry>,
    level: Option<Res<LevelInfo>>,
    mut water: Local<(Option<u32>, Vec<co_core::Aabb>)>,
) {
    if time.delta_secs() <= 0.0 {
        return; // sim paused (briefing / pause menu): no drift
    }
    // Real frame time (<= 0.25 s hitch): under heavy load the frame can take 0.1-0.2 s and a 0.05 s
    // clamp made the player cover only 25-50 % of its reported speed (BUG-011). Translation +
    // collision run in <= 0.05 s substeps so thin walls are never tunnelled.
    let dt = time.delta_secs().clamp(1e-4, 0.25);
    let hits: Vec<(Vec3, f32)> = bus
        .read_new()
        .into_iter()
        .filter_map(|e| match e {
            co_core::GameEvent::BodyHit { victim, dir, energy_j, .. } if victim == PLAYER_ID => Some((dir, energy_j)),
            _ => None,
        })
        .collect();
    let Ok((mut tf, mut k, aim, lo, mut sig, hp, props, mut ctl)) = q.single_mut() else { return };
    if !hp.alive {
        k.velocity = Vec3::ZERO;
        return;
    }
    // Loadout: COMBAT's published multipliers replace co_motion's private factors when filled
    // (LoadoutView.*_mult, 0 = unset); load (spring/absorb/noise) still from mass + bulk.
    let mults = co_motion::LoadMults { speed: lo.speed_mult, accel: lo.accel_mult, jump: lo.jump_mult, stride: lo.stride_mult };
    let prm = MotionParams::new(&props.0, lo.total_mass, lo.bulk).with_mults(mults);
    // Hit push: a small horizontal root impulse along the shot (game-tuned, <= 1.2 m/s).
    for (dir, e) in hits {
        let h = Vec3::new(dir.x, 0.0, dir.z).normalize_or_zero();
        let dv = (e.max(0.0).sqrt() * 0.02).min(1.2);
        k.velocity += h * dv;
        tele.add("motion2.player_pushes", 1.0);
        tele.set("motion2.last_push_mps", dv as f64);
    }
    // ---- stance toggles (crouch <-> stand, prone <-> stand; crouch from prone = crouch) ----
    if intent.crouch_toggle {
        k.stance = match k.stance {
            Stance::Crouch if headroom(&solids, tf.translation, HEIGHT) => Stance::Stand,
            Stance::Crouch => Stance::Crouch,
            _ => Stance::Crouch,
        };
    }
    if intent.prone_toggle {
        k.stance = match k.stance {
            Stance::Prone if headroom(&solids, tf.translation, HEIGHT) => Stance::Stand,
            Stance::Prone => Stance::Crouch,
            _ => Stance::Prone,
        };
    }
    // Water volumes of the level (InteractiveKind::Water), cached per mission (BUG-007).
    let mission = level.as_ref().map_or(0, |l| l.mission_id);
    if water.0 != Some(mission) {
        water.0 = Some(mission);
        water.1.clear();
        if let Some(def) = co_world::maps::level(mission) {
            for i in def.interactives.iter().filter(|i| i.kind == co_world::InteractiveKind::Water) {
                water.1.push(co_core::Aabb::new(i.center - i.size * 0.5, i.center + i.size * 0.5));
            }
        }
    }
    let here = tf.translation;
    let depth = water
        .1
        .iter()
        .filter(|w| here.x >= w.min.x && here.x <= w.max.x && here.z >= w.min.z && here.z <= w.max.z && here.y < w.max.y && here.y > w.min.y - 0.3)
        .map(|w| w.max.y - here.y)
        .fold(0.0f32, f32::max);
    // Wading: speed x (1 - 0.55 min(depth / 0.9 m, 1)), no sprint above knee depth (0.45 m), louder (splashes).
    let wade = 1.0 - 0.55 * (depth / 0.9).min(1.0);
    let mv = intent.move_axis;
    let moving = mv.length() > 0.05;
    let gait = if !k.grounded {
        Gait::Airborne
    } else if !moving {
        Gait::Idle
    } else if intent.sneak_held || k.stance != Stance::Stand {
        Gait::Sneak
    } else if intent.sprint_held && mv.y > 0.5 && aim.ads < 0.5 && depth < 0.45 {
        Gait::Sprint
    } else if mv.length() > 0.6 {
        Gait::Run
    } else {
        Gait::Walk
    };
    let mgait = match gait {
        Gait::Sneak if k.stance == Stance::Stand || intent.sneak_held => MGait::Sneak,
        Gait::Sneak => MGait::Walk,
        Gait::Sprint => MGait::Sprint,
        Gait::Walk => MGait::Walk,
        Gait::Idle => MGait::Idle,
        _ => MGait::Run,
    };
    let mstance = match k.stance {
        Stance::Stand => MStance::Stand,
        Stance::Crouch => MStance::Crouch,
        Stance::Prone => MStance::Prone,
    };
    // Sideways / backward movement is slower than forward (shorter, quicker steps).
    let dir_mult = if mv.length() > 1e-3 {
        let n = mv.normalize();
        1.0 - 0.15 * n.x.abs() - 0.3 * (-n.y).max(0.0)
    } else {
        1.0
    };
    // Leg injury limp from COMBAT (0 = not filled yet = healthy).
    let limp = if lo.limp > 0.0 { lo.limp } else { 1.0 };
    let top = prm.top_speed(if moving { mgait } else { MGait::Walk }, mstance) * dir_mult * limp * wade * if aim.ads > 0.5 { 0.6 } else { 1.0 };
    let (sy, cy) = aim.yaw.sin_cos();
    let fwd = Vec3::new(-sy, 0.0, -cy);
    let right = Vec3::new(cy, 0.0, -sy);
    let wish = (fwd * mv.y + right * mv.x).normalize_or_zero() * top * mv.length().min(1.0);
    let accel = if k.grounded { prm.accel } else { prm.air_accel };
    let horiz = Vec3::new(k.velocity.x, 0.0, k.velocity.z);
    let new_h = horiz + (wish - horiz) * (accel * dt).min(1.0);
    k.velocity.x = new_h.x;
    k.velocity.z = new_h.z;
    // ---- jump: takeoff wind-up (co_motion::JUMP_WINDUP), then launch ------------------------
    if k.grounded && intent.jump_pressed && ctl.windup <= 0.0 {
        if k.stance == Stance::Stand {
            ctl.windup = co_motion::JUMP_WINDUP;
        } else if headroom(&solids, tf.translation, HEIGHT) {
            k.stance = Stance::Stand; // jump from a low stance = stand up
        }
    }
    if ctl.windup > 0.0 {
        ctl.windup -= dt;
        if ctl.windup <= 0.0 && k.grounded {
            k.velocity.y = prm.jump_speed;
            k.grounded = false;
        }
    }
    // C7: no gravity while standing on the ground. On slow frames (0.1-0.3 s) gravity
    // dipped the feet 0.1-0.9 m below the step top before `collide`, so 0.5 m steps and
    // 1.2 m platforms turned into walls. Walking off a ledge clears `grounded` below.
    if !k.grounded {
        k.velocity.y += co_core::GRAVITY.y * dt;
    }
    let height = match k.stance {
        Stance::Stand => HEIGHT,
        Stance::Crouch => 1.2,
        Stance::Prone => 0.5,
    };
    if let Some(last) = ctl.last_set {
        let ext = (tf.translation - last).length();
        tele.set("motion2.external_move_cm", (ext * 100.0) as f64);
        if ext > 1e-4 {
            tele.add("motion2.external_moves", 1.0);
        }
    }
    let n_sub = (dt / 0.05).ceil().max(1.0) as usize;
    let mut p = tf.translation;
    let mut push = 0.0;
    for _ in 0..n_sub {
        p += k.velocity * (dt / n_sub as f32);
        let before = p;
        p = collide(&solids, p, RADIUS, height);
        push += Vec2::new(p.x - before.x, p.z - before.z).length();
    }
    tele.set("motion2.collide_push_cm", (push * 100.0) as f64);
    let ground = solids.ground_height(p.x, p.z, tf.translation.y.max(p.y));
    let was_grounded = k.grounded;
    if p.y <= ground {
        if !was_grounded {
            k.landing_speed = -k.velocity.y;
            k.since_landed = 0.0;
            // Landing noise: emitted by animation.rs (co_motion footfall + ground material).
        }
        p.y = ground;
        k.velocity.y = 0.0;
        k.grounded = true;
    } else if p.y > ground + 0.05 {
        k.grounded = false;
    } else if k.grounded {
        // Walking down a small step / slope: stay glued to the ground.
        p.y = ground;
        k.velocity.y = 0.0;
    }
    k.since_landed += dt;
    k.gait = if k.grounded && k.since_landed < 0.25 && k.landing_speed > 3.0 { Gait::Landing } else { gait };
    tf.translation = p;
    ctl.last_set = Some(p);
    // Body turns toward movement, snaps to aim when aiming/firing/strafing slowly.
    let target_yaw = if aim.ads > 0.1 || intent.fire_held || !moving || mv.y < -0.2 || k.stance == Stance::Prone { aim.yaw } else { (-wish.x).atan2(-wish.z) };
    let dy = co_motion::ang_diff(target_yaw, k.body_yaw);
    let turn_rate = if k.stance == Stance::Prone { 3.0 } else { 12.0 };
    k.body_yaw += dy * (dt * turn_rate).min(1.0);
    tf.rotation = Quat::from_rotation_y(k.body_yaw);
    // Stealth: noise from gait (louder with load), visibility from stance and speed.
    let base_noise = match k.gait {
        Gait::Sneak => 0.05,
        Gait::Walk => 0.2,
        Gait::Run => 0.45,
        Gait::Sprint => 0.7,
        Gait::Landing => 0.6,
        _ => 0.0,
    };
    let stance_noise = match k.stance {
        Stance::Stand => 1.0,
        Stance::Crouch => 0.7,
        Stance::Prone => 0.5,
    };
    sig.noise = base_noise * stance_noise * (1.0 + 0.5 * prm.load) * if depth > 0.05 { 1.8 } else { 1.0 };
    tele.set("motion2.water_depth", depth as f64);
    let stance_vis = match k.stance {
        Stance::Stand => 1.0,
        Stance::Crouch => 0.55,
        Stance::Prone => 0.25,
    };
    sig.visibility = stance_vis * (0.6 + 0.4 * (k.velocity.length() / prm.top_sprint.max(1.0)).min(1.0)) * (1.0 + 0.15 * lo.bulk.clamp(0.0, 1.0));
    tele.set("motion.speed", Vec2::new(k.velocity.x, k.velocity.z).length() as f64);
    tele.set("motion.top_speed", top as f64);
    tele.set("motion.stance", k.stance as u8 as f64);
}
