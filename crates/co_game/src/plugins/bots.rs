//! AI lane (client side). Spawns bots and drives them. Wave 0: patrol between
//! waypoints, topple on death. Wave 1 wires `co_ai` senses (sight with light,
//! hearing via `SimEvent::Noise`), suspicion, cover and stealth reactions.
use crate::state::*;
use bevy::prelude::*;
use co_core::EntityId;

pub struct BotsPlugin;

impl Plugin for BotsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_bots).add_systems(Update, (patrol, death_topple).in_set(CoSet::Ai));
    }
}

#[derive(Component, Default)]
pub struct Patrol {
    pub points: Vec<Vec3>,
    pub idx: usize,
    pub wait: f32,
}

#[derive(Component, Default)]
pub struct Fallen {
    pub t: f32,
    pub dir: f32,
}

fn spawn_bots(mut commands: Commands, spawns: Res<SpawnPoints>) {
    for (i, (pos, yaw, pts)) in spawns.bots.iter().enumerate() {
        let tint = [Color::srgb(0.45, 0.38, 0.25), Color::srgb(0.35, 0.36, 0.33), Color::srgb(0.5, 0.18, 0.15)][i % 3];
        commands.spawn((
            Name::new(format!("Bot{i}")),
            Bot,
            Actor { id: EntityId(100 + i as u32), team: 1 },
            Transform::from_translation(*pos).with_rotation(Quat::from_rotation_y(*yaw)),
            Visibility::default(),
            Kinematics { body_yaw: *yaw, grounded: true, foot_contact: 1.0, balance: 1.0, ..default() },
            AimState { yaw: *yaw, ..default() },
            Health::default(),
            Stress::default(),
            StealthSignature::default(),
            Patrol { points: pts.clone(), ..default() },
            NeedsRig { outfit: tint, height: 1.72 + (i % 4) as f32 * 0.05, build: (i % 5) as f32 * 0.25, ..default() },
        ));
    }
}

fn patrol(time: Res<Time>, mut q: Query<(&mut Transform, &mut Kinematics, &mut Patrol, &Health), With<Bot>>) {
    let dt = time.delta_secs();
    for (mut tf, mut k, mut p, hp) in &mut q {
        if !hp.alive || p.points.len() < 2 {
            k.velocity = Vec3::ZERO;
            k.gait = Gait::Idle;
            continue;
        }
        if p.wait > 0.0 {
            p.wait -= dt;
            k.velocity = Vec3::ZERO;
            k.gait = Gait::Idle;
            continue;
        }
        let target = p.points[p.idx];
        let mut d = target - tf.translation;
        d.y = 0.0;
        if d.length() < 0.2 {
            p.idx = (p.idx + 1) % p.points.len();
            p.wait = 1.5;
            continue;
        }
        let v = d.normalize() * 1.6;
        k.velocity = v;
        k.gait = Gait::Walk;
        k.body_yaw = (-v.x).atan2(-v.z);
        tf.translation += v * dt;
        tf.rotation = Quat::from_rotation_y(k.body_yaw);
    }
}

fn death_topple(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Transform, &Health, &Kinematics, Option<&mut Fallen>), With<Bot>>) {
    for (e, mut tf, hp, k, fallen) in &mut q {
        if hp.alive {
            continue;
        }
        match fallen {
            None => {
                commands.entity(e).insert(Fallen { t: 0.0, dir: 1.0 });
            }
            Some(mut f) => {
                if f.t < 1.0 {
                    f.t = (f.t + time.delta_secs() * 1.6).min(1.0);
                    let ease = f.t * f.t;
                    tf.rotation = Quat::from_rotation_y(k.body_yaw) * Quat::from_rotation_x(ease * std::f32::consts::FRAC_PI_2 * f.dir);
                }
            }
        }
    }
}
