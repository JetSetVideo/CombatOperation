//! CAMERA lane (cinematographer). Over-the-shoulder third-person rig: direct
//! (unsmoothed) look for zero added input lag, smoothed position follow,
//! collision pull-in, ADS dolly + FOV, trauma shake, hit FOV punch.
use crate::state::*;
use bevy::core_pipeline::bloom::Bloom;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use co_core::Ray;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera).add_systems(Update, follow.in_set(CoSet::Camera));
    }
}

#[derive(Component, Default)]
pub struct CamRig {
    pub pivot: Vec3,
    pub dist: f32,
    pub t: f32,
    pub crouch: f32,
}

fn spawn_camera(mut commands: Commands, level: Res<LevelInfo>, args: Res<crate::cli::Args>) {
    let night = level.is_night || args.night;
    commands.spawn((
        Name::new("MainCamera"),
        MainCamera,
        Camera3d::default(),
        Camera { hdr: true, ..default() },
        Projection::Perspective(PerspectiveProjection { fov: 68f32.to_radians(), near: 0.05, far: 600.0, ..default() }),
        Tonemapping::TonyMcMapface,
        Bloom { intensity: if night { 0.25 } else { 0.08 }, ..Bloom::NATURAL },
        DistanceFog {
            color: if night { Color::srgb(0.05, 0.07, 0.12) } else { Color::srgb(0.93, 0.90, 0.82) },
            falloff: FogFalloff::Linear { start: if night { 15.0 } else { 60.0 }, end: if night { 90.0 } else { 220.0 } },
            ..default()
        },
        Transform::from_xyz(0.0, 2.0, 26.0).looking_at(Vec3::new(0.0, 1.5, 0.0), Vec3::Y),
        CamRig { dist: 2.8, ..default() },
    ));
}

fn hash(n: f32) -> f32 {
    ((n * 12.9898).sin() * 43758.547).fract() * 2.0 - 1.0
}

fn follow(
    time: Res<Time>,
    solids: Res<WorldSolids>,
    fx: Res<CameraFx>,
    over: Res<CameraOverride>,
    player: Query<(&Transform, &AimState, &Kinematics), (With<Player>, Without<MainCamera>)>,
    mut cam: Query<(&mut Transform, &mut Projection, &mut CamRig), With<MainCamera>>,
) {
    let dt = time.delta_secs();
    if let (Some(shot), Ok((mut ctf, mut proj, _))) = (&over.0, cam.single_mut()) {
        *ctf = Transform::from_translation(shot.pos).looking_at(shot.look_at, Vec3::Y);
        if let Projection::Perspective(p) = proj.as_mut() {
            p.fov = shot.fov_deg.to_radians();
        }
        return;
    }
    let (Ok((ptf, aim, k)), Ok((mut ctf, mut proj, mut rig))) = (player.single(), cam.single_mut()) else { return };
    rig.t += dt;
    let crouch_t = if k.stance == Stance::Crouch { 1.0 } else { 0.0 };
    rig.crouch += (crouch_t - rig.crouch) * (dt * 8.0).min(1.0);
    let target_pivot = ptf.translation + Vec3::Y * (1.55 - rig.crouch * 0.45);
    // Fast critically-damped-ish follow: keeps motion smooth without lagging the aim.
    let f = (dt * 18.0).min(1.0);
    rig.pivot = if rig.pivot == Vec3::ZERO { target_pivot } else { rig.pivot + (target_pivot - rig.pivot) * f };
    let rot = Quat::from_euler(EulerRot::YXZ, aim.yaw, aim.pitch, 0.0);
    let hip = Vec3::new(0.55 * aim.shoulder, 0.18, 2.9);
    let ads = Vec3::new(0.42 * aim.shoulder, 0.08, 1.25);
    let local = hip.lerp(ads, aim.ads);
    let want = rig.pivot + rot * local;
    // Collision: pull the camera in front of any solid between pivot and eye.
    let d = want - rig.pivot;
    let len = d.length();
    let ray = Ray::new(rig.pivot, d);
    let allowed = solids.raycast(&ray, len).map(|(_, h)| (h.t_enter - 0.25).max(0.3)).unwrap_or(len);
    rig.dist = if allowed < rig.dist { allowed } else { rig.dist + (allowed - rig.dist) * (dt * 5.0).min(1.0) };
    let mut pos = rig.pivot + d.normalize_or_zero() * rig.dist;
    // Trauma shake (squared for a punchy falloff) + landing dip.
    let tr = fx.trauma * fx.trauma;
    let s = rig.t * 23.0;
    let shake = Vec3::new(hash(s), hash(s + 17.0), hash(s + 41.0)) * tr * 0.12;
    pos += rot * shake;
    if k.gait == Gait::Landing {
        pos.y -= (k.landing_speed / 12.0).min(0.25) * (1.0 - k.since_landed / 0.25).max(0.0);
    }
    ctf.translation = pos;
    ctf.rotation = rot * Quat::from_euler(EulerRot::YXZ, hash(s + 3.0) * tr * 0.03, hash(s + 9.0) * tr * 0.03, hash(s + 5.0) * tr * 0.05);
    if let Projection::Perspective(p) = proj.as_mut() {
        let sprint = if k.gait == Gait::Sprint { 6.0 } else { 0.0 };
        let target = (68.0 - aim.ads * 26.0 + sprint + fx.fov_kick).to_radians();
        p.fov += (target - p.fov) * (dt * 10.0).min(1.0);
    }
}
