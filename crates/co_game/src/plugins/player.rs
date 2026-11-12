//! MOTION lane (client side). Player character controller: look, stance, gait,
//! gravity/jump/landing, collision against `WorldSolids`, stealth signature.
//! Wave 1 swaps the movement maths for `co_motion` (loadout-aware gait,
//! foot contact, balance, landing tension).
use crate::state::*;
use bevy::prelude::*;
use co_core::EntityId;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_player).add_systems(Update, (apply_look, move_player).chain().in_set(CoSet::Movement));
    }
}

pub const RADIUS: f32 = 0.35;
pub const HEIGHT: f32 = 1.8;

fn spawn_player(mut commands: Commands, spawns: Res<SpawnPoints>) {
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
        NeedsRig { outfit: Color::srgb(0.18, 0.26, 0.42), ..default() },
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

fn move_player(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    solids: Res<WorldSolids>,
    mut q: Query<(&mut Transform, &mut Kinematics, &AimState, &LoadoutView, &mut StealthSignature, &Health), With<Player>>,
    mut events: EventWriter<SimEvent>,
) {
    let dt = time.delta_secs().min(0.05);
    let Ok((mut tf, mut k, aim, lo, mut sig, hp)) = q.single_mut() else { return };
    if !hp.alive {
        return;
    }
    if intent.crouch_toggle {
        k.stance = if k.stance == Stance::Crouch { Stance::Stand } else { Stance::Crouch };
    }
    let carry = 1.0 - (lo.total_mass / 60.0).clamp(0.0, 0.45);
    let mv = intent.move_axis;
    let moving = mv.length() > 0.05;
    let gait = if !k.grounded {
        Gait::Airborne
    } else if !moving {
        Gait::Idle
    } else if intent.sneak_held || k.stance == Stance::Crouch {
        Gait::Sneak
    } else if intent.sprint_held && mv.y > 0.5 && aim.ads < 0.5 {
        Gait::Sprint
    } else if mv.length() > 0.6 {
        Gait::Run
    } else {
        Gait::Walk
    };
    let top = match gait {
        Gait::Sneak => 1.5,
        Gait::Walk => 2.6,
        Gait::Run => 4.6,
        Gait::Sprint => 6.8,
        _ => 4.6,
    } * carry * if aim.ads > 0.5 { 0.6 } else { 1.0 };
    let (sy, cy) = aim.yaw.sin_cos();
    let fwd = Vec3::new(-sy, 0.0, -cy);
    let right = Vec3::new(cy, 0.0, -sy);
    let wish = (fwd * mv.y + right * mv.x).normalize_or_zero() * top * mv.length().min(1.0);
    let accel = if k.grounded { 14.0 } else { 2.5 };
    let horiz = Vec3::new(k.velocity.x, 0.0, k.velocity.z);
    let new_h = horiz + (wish - horiz) * (accel * dt).min(1.0);
    k.velocity.x = new_h.x;
    k.velocity.z = new_h.z;
    if k.grounded && intent.jump_pressed {
        k.velocity.y = 4.6 * carry.sqrt();
        k.grounded = false;
    }
    k.velocity.y += co_core::GRAVITY.y * dt;
    let mut p = tf.translation + k.velocity * dt;
    p = collide(&solids, p, RADIUS, HEIGHT);
    let ground = solids.ground_height(p.x, p.z, tf.translation.y.max(p.y));
    let was_grounded = k.grounded;
    if p.y <= ground {
        if !was_grounded {
            k.landing_speed = -k.velocity.y;
            k.since_landed = 0.0;
            events.write(SimEvent(co_core::GameEvent::Noise { pos: p, loudness: (k.landing_speed / 8.0).min(1.0), kind: co_core::events::NoiseKind::Landing, source: EntityId(1) }));
        }
        p.y = ground;
        k.velocity.y = 0.0;
        k.grounded = true;
    } else if p.y > ground + 0.05 {
        k.grounded = false;
    }
    k.since_landed += dt;
    k.gait = if k.grounded && k.since_landed < 0.25 && k.landing_speed > 3.0 { Gait::Landing } else { gait };
    tf.translation = p;
    // Body turns toward movement, snaps to aim when aiming/firing.
    let target_yaw = if aim.ads > 0.1 || intent.fire_held || !moving { aim.yaw } else { (-wish.x).atan2(-wish.z) };
    let mut dy = target_yaw - k.body_yaw;
    while dy > std::f32::consts::PI { dy -= std::f32::consts::TAU; }
    while dy < -std::f32::consts::PI { dy += std::f32::consts::TAU; }
    k.body_yaw += dy * (dt * 12.0).min(1.0);
    tf.rotation = Quat::from_rotation_y(k.body_yaw);
    // Balance/foot contact placeholders; co_motion computes the real ones.
    k.foot_contact = if k.grounded { 1.0 - (k.velocity.length() / 10.0).min(0.6) } else { 0.0 };
    k.balance = (k.foot_contact * if k.gait == Gait::Landing { 0.4 } else { 1.0 }).clamp(0.0, 1.0);
    // Stealth: noise from gait, visibility from stance and speed.
    sig.noise = match k.gait { Gait::Sneak => 0.05, Gait::Walk => 0.2, Gait::Run => 0.45, Gait::Sprint => 0.7, Gait::Landing => 0.6, _ => 0.0 };
    sig.visibility = (if k.stance == Stance::Crouch { 0.55 } else { 1.0 }) * (0.6 + 0.4 * (k.velocity.length() / 6.8).min(1.0));
}
