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
        app.add_systems(Startup, spawn_player).add_systems(Update, (apply_look, move_player).chain().in_set(CoSet::Movement));
    }
}

pub const RADIUS: f32 = 0.35;
pub const HEIGHT: f32 = 1.8;

/// Player-only controller memory (MOTION-owned).
#[derive(Component, Default)]
pub struct Controller {
    /// Seconds left before the jump launches (takeoff crouch), 0 = none pending.
    pub windup: f32,
}

fn spawn_player(mut commands: Commands, spawns: Res<SpawnPoints>) {
    let rig = NeedsRig { outfit: Color::srgb(0.18, 0.26, 0.42), ..default() };
    // Same rule BODY's rig uses, published so BODY + MOTION share one silhouette.
    let props = co_body::Archetype::derive(rig.height, rig.build, 1, true).2;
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
    mut events: EventWriter<SimEvent>,
    mut tele: ResMut<Telemetry>,
) {
    let dt = time.delta_secs().clamp(1e-4, 0.05);
    let Ok((mut tf, mut k, aim, lo, mut sig, hp, props, mut ctl)) = q.single_mut() else { return };
    if !hp.alive {
        k.velocity = Vec3::ZERO;
        return;
    }
    let prm = MotionParams::new(&props.0, lo.total_mass, lo.bulk);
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
    let mv = intent.move_axis;
    let moving = mv.length() > 0.05;
    let gait = if !k.grounded {
        Gait::Airborne
    } else if !moving {
        Gait::Idle
    } else if intent.sneak_held || k.stance != Stance::Stand {
        Gait::Sneak
    } else if intent.sprint_held && mv.y > 0.5 && aim.ads < 0.5 {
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
    let top = prm.top_speed(if moving { mgait } else { MGait::Walk }, mstance) * dir_mult * limp * if aim.ads > 0.5 { 0.6 } else { 1.0 };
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
    k.velocity.y += co_core::GRAVITY.y * dt;
    let height = match k.stance {
        Stance::Stand => HEIGHT,
        Stance::Crouch => 1.2,
        Stance::Prone => 0.5,
    };
    let mut p = tf.translation + k.velocity * dt;
    p = collide(&solids, p, RADIUS, height);
    let ground = solids.ground_height(p.x, p.z, tf.translation.y.max(p.y));
    let was_grounded = k.grounded;
    if p.y <= ground {
        if !was_grounded {
            k.landing_speed = -k.velocity.y;
            k.since_landed = 0.0;
            let loud = (k.landing_speed / 8.0 * (1.0 + 0.6 * prm.load)).min(1.0);
            events.write(SimEvent(co_core::GameEvent::Noise { pos: p, loudness: loud, kind: co_core::events::NoiseKind::Landing, source: EntityId(1) }));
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
    sig.noise = base_noise * stance_noise * (1.0 + 0.5 * prm.load);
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
