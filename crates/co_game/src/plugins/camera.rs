//! CAMERA lane (wave 1b, Cinematographer). Intelligent over-the-shoulder rig.
//!
//! Frame budget: ONE broadphase pass over `WorldSolids` (solids near the pivot go
//! into a reused Vec), then ~20 short rays against that small list.
//! * Look: rotation = THIS frame's `AimState` yaw/pitch (CoSet::Camera runs after
//!   Movement/Combat) -> 0 frames of added look latency (probe in CoSet::Hud).
//! * Position: smoothed pivot follow; the lag grows a little while sprinting.
//! * Collision: 5-ray whisker fan + "never inside a solid" push-out.
//! * Auto shoulder swap when the near shoulder is blocked; a manual Tab swap wins 4 s.
//! * Stance height, lean offset + roll, cover framing (lift + widen), look-at assist.
//! * ADS dolly + weapon FOV (sniper scope), sprint FOV, landing dip spring, recoil kick.
//! * Fire FX: trauma^2 smooth-noise shake, suppression squeeze/roll/breathing, all
//!   scaled by a gain that grows with time spent under fire.
//! * Death orbit cam, headshot kill-cam slow-motion (Time<Virtual> 0.35 for 1.2 s real).
//! * Mission-intro fly-over (3 shots, ~6 s, skippable; `CO_CAMERA_INTRO=1` forces it).
use crate::state::*;
use bevy::core_pipeline::bloom::Bloom;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use co_core::{Aabb, EntityId, GameEvent, Ray};
use std::f32::consts::{PI, TAU};
use std::time::Instant;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CamDirector>()
            .add_systems(Startup, spawn_camera)
            .add_systems(Update, (follow, intro_ui).chain().in_set(CoSet::Camera))
            .add_systems(Update, camera_probe.in_set(CoSet::Hud));
    }
}

pub const HIP_FOV: f32 = 68.0;
/// Clearance kept between the camera centre and any wall (> near plane 0.05).
pub const CLEAR_R: f32 = 0.16;
pub const NEAR_PLANE: f32 = 0.05;
pub const MIN_DIST: f32 = 0.12;
/// Whisker fan half-width (m) at the camera end.
pub const WHISKER: f32 = 0.24;
pub const FLOOR_Y: f32 = 0.0;
/// Broadphase radius around the pivot.
pub const BROAD_R: f32 = 7.5;
pub const KILLCAM_REAL_S: f32 = 1.2;
pub const KILLCAM_SPEED: f32 = 0.35;
pub const INTRO_SHOT_S: f32 = 2.0;
pub const INTRO_BLEND_S: f32 = 0.6;
pub const MANUAL_HOLD_S: f32 = 4.0;

#[derive(Component)]
pub struct CamRig {
    pub pivot: Vec3,
    pub dist: f32,
    pub t: f32,
    pub height: f32,
    pub side: f32,
    pub lean: f32,
    pub sprint: f32,
    pub cover: f32,
    /// Look-at assist offset (world) that keeps the aim line visible past tall cover.
    pub assist: Vec3,
    pub dip: f32,
    pub dip_v: f32,
    pub fov: f32,
    /// Rotation built from this frame's AimState (before shake) — the latency probe reads it.
    pub base_rot: Quat,
    /// True when the gameplay rig (not override/intro/death) placed the camera this frame.
    pub gameplay: bool,
    pub init: bool,
}

impl Default for CamRig {
    fn default() -> Self {
        Self {
            pivot: Vec3::ZERO,
            dist: 2.8,
            t: 0.0,
            height: 1.6,
            side: 1.0,
            lean: 0.0,
            sprint: 0.0,
            cover: 0.0,
            assist: Vec3::ZERO,
            dip: 0.0,
            dip_v: 0.0,
            fov: HIP_FOV,
            base_rot: Quat::IDENTITY,
            gameplay: false,
            init: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdsProfile {
    pub fov: f32,
    /// (shoulder offset, height, distance) at full ADS.
    pub dolly: Vec3,
    /// Scope: the zoom happens late in the ADS blend (eye to the glass).
    pub scope: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub from: Vec3,
    pub to: Vec3,
    pub look_from: Vec3,
    pub look_to: Vec3,
    pub fov: f32,
}

#[derive(Clone, Debug)]
pub struct Intro {
    pub t: f32,
    pub shots: [Shot; 3],
    pub captions: [String; 3],
}

#[derive(Resource)]
pub struct CamDirector {
    near: Vec<Aabb>,
    side: f32,
    last_aim_shoulder: f32,
    manual_hold: f32,
    swap_timer: f32,
    back_timer: f32,
    auto_swapped: bool,
    fire_heat: f32,
    hit_heat: f32,
    exposure: f32,
    punch: Vec3,
    kick: f32,
    kick_roll: f32,
    prev_grounded: bool,
    weapon: String,
    profile: AdsProfile,
    killer: Option<EntityId>,
    death_t: f32,
    death_a0: f32,
    killcam_left: f32,
    killcam_target: Option<Vec3>,
    slowmo_owned: bool,
    killcams: u32,
    pub intro: Option<Intro>,
    intro_done: bool,
    intro_wait: f32,
    seen_briefing: bool,
    intro_env: bool,
    blend_left: f32,
    blend_from: Option<(Vec3, Quat, f32)>,
    inside_frames: u32,
    lag_max: u32,
    prev_aim: (f32, f32),
    init: bool,
}

impl Default for CamDirector {
    fn default() -> Self {
        Self {
            near: Vec::with_capacity(256),
            side: 1.0,
            last_aim_shoulder: 1.0,
            manual_hold: 0.0,
            swap_timer: 0.0,
            back_timer: 0.0,
            auto_swapped: false,
            fire_heat: 0.0,
            hit_heat: 0.0,
            exposure: 0.0,
            punch: Vec3::ZERO,
            kick: 0.0,
            kick_roll: 0.0,
            prev_grounded: true,
            weapon: String::new(),
            profile: ads_profile("", 0.0),
            killer: None,
            death_t: 0.0,
            death_a0: 0.0,
            killcam_left: 0.0,
            killcam_target: None,
            slowmo_owned: false,
            killcams: 0,
            intro: None,
            intro_done: false,
            intro_wait: 0.0,
            seen_briefing: false,
            intro_env: std::env::var("CO_CAMERA_INTRO").map(|v| v == "1").unwrap_or(false),
            blend_left: 0.0,
            blend_from: None,
            inside_frames: 0,
            lag_max: 0,
            prev_aim: (0.0, 0.0),
            init: false,
        }
    }
}

fn spawn_camera(mut commands: Commands, level: Res<LevelInfo>, args: Res<crate::cli::Args>) {
    let night = level.is_night || args.night;
    commands.spawn((
        Name::new("MainCamera"),
        MainCamera,
        Camera3d::default(),
        Camera { hdr: true, ..default() },
        Projection::Perspective(PerspectiveProjection { fov: HIP_FOV.to_radians(), near: NEAR_PLANE, far: 600.0, ..default() }),
        Tonemapping::TonyMcMapface,
        Bloom { intensity: if night { 0.25 } else { 0.08 }, ..Bloom::NATURAL },
        DistanceFog {
            color: if night { Color::srgb(0.05, 0.07, 0.12) } else { Color::srgb(0.93, 0.90, 0.82) },
            falloff: FogFalloff::Linear { start: if night { 15.0 } else { 60.0 }, end: if night { 90.0 } else { 220.0 } },
            ..default()
        },
        Transform::from_xyz(0.0, 2.0, 26.0).looking_at(Vec3::new(0.0, 1.5, 0.0), Vec3::Y),
        CamRig::default(),
    ));
}

// ---------------------------------------------------------------- pure math

fn lattice(i: f32, seed: f32) -> f32 {
    ((i * 127.1 + seed * 311.7).sin() * 43758.547).rem_euclid(1.0) * 2.0 - 1.0
}

/// Smooth 1-D value noise in [-1, 1] with a quintic fade (C2 continuous, "perlin-style"):
/// shake built from it drifts instead of jittering frame to frame.
pub fn noise1(x: f32, seed: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = lattice(i, seed);
    let b = lattice(i + 1.0, seed);
    a + (b - a) * u
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Fraction (0..1) of the segment `origin -> to` that is clear of the boxes and the floor.
pub fn ray_clear_frac(near: &[Aabb], origin: Vec3, to: Vec3) -> f32 {
    let d = to - origin;
    let len = d.length();
    if len < 1e-4 {
        return 1.0;
    }
    let r = Ray::new(origin, d);
    let mut t = len;
    if r.dir.y < -1e-4 {
        let tf = (FLOOR_Y - origin.y) / r.dir.y;
        if tf >= 0.0 && tf < t {
            t = tf;
        }
    }
    for b in near {
        if let Some(h) = b.ray(&r, t) {
            if h.t_exit >= 0.0 && h.t_enter < t {
                t = h.t_enter.max(0.0);
            }
        }
    }
    t / len
}

/// Whisker fan: 5 rays from the pivot to the wanted camera point and to 4 points
/// around it (+-right, +-up). Returns the allowed distance along pivot->want so the
/// camera keeps `CLEAR_R` from every surface any whisker found.
pub fn whisker_allowed(near: &[Aabb], pivot: Vec3, want: Vec3, right: Vec3, up: Vec3) -> f32 {
    let len = (want - pivot).length();
    if len < 1e-3 {
        return len;
    }
    let offs = [Vec3::ZERO, right * WHISKER, -right * WHISKER, up * WHISKER, -up * WHISKER];
    let mut frac: f32 = 1.0;
    for o in offs {
        frac = frac.min(ray_clear_frac(near, pivot, want + o));
    }
    if frac >= 1.0 {
        return len;
    }
    (frac * len - CLEAR_R).clamp(MIN_DIST.min(len), len)
}

fn inside_any(near: &[Aabb], p: Vec3, r: f32) -> bool {
    if p.y < FLOOR_Y + r {
        return true;
    }
    near.iter().any(|b| p.cmpge(b.min - Vec3::splat(r)).all() && p.cmple(b.max + Vec3::splat(r)).all())
}

/// Last line of defence: walk the camera back toward the (clear) pivot until its
/// near-plane sphere is outside every box. Returns the pivot if nothing else works.
pub fn push_out(near: &[Aabb], pivot: Vec3, pos: Vec3) -> Vec3 {
    let r = NEAR_PLANE + 0.03;
    if !inside_any(near, pos, r) {
        return pos;
    }
    for i in 1..=10 {
        let p = pos.lerp(pivot, i as f32 / 10.0);
        if !inside_any(near, p, r) {
            return p;
        }
    }
    pivot
}

pub fn should_swap(allowed_cur: f32, allowed_other: f32, want_len: f32) -> bool {
    allowed_cur < 0.55 * want_len && allowed_other > allowed_cur + 0.45
}

/// ADS framing by weapon class (COMBAT catalogue), falling back to the grip length.
pub fn ads_profile(name: &str, grip_len: f32) -> AdsProfile {
    use co_combat::WeaponClass as C;
    let class = co_combat::weapons::by_name(name).map(|d| d.class).or(if grip_len <= 0.0 {
        None
    } else if grip_len < 0.35 {
        Some(C::Pistol)
    } else if grip_len < 0.75 {
        Some(C::Smg)
    } else if grip_len < 1.1 {
        Some(C::AssaultRifle)
    } else {
        Some(C::Sniper)
    });
    let p = |fov: f32, x: f32, y: f32, z: f32, scope: bool| AdsProfile { fov, dolly: Vec3::new(x, y, z), scope };
    match class {
        Some(C::Pistol | C::Revolver) => p(56.0, 0.46, 0.10, 1.65, false),
        Some(C::Smg) => p(52.0, 0.42, 0.08, 1.40, false),
        Some(C::AssaultRifle | C::BattleRifle) => p(46.0, 0.40, 0.07, 1.20, false),
        Some(C::Shotgun) => p(54.0, 0.44, 0.08, 1.45, false),
        Some(C::Sniper) => p(16.0, 0.26, 0.05, 0.70, true),
        Some(C::Crossbow) => p(36.0, 0.32, 0.06, 0.95, false),
        Some(C::Throwable) => p(62.0, 0.50, 0.14, 2.20, false),
        None => p(48.0, 0.42, 0.08, 1.25, false),
    }
}

/// FOV at ADS blend `a` (0 hip .. 1 aimed). Scopes zoom late (eye reaches the glass).
pub fn ads_fov(p: &AdsProfile, a: f32) -> f32 {
    let w = if p.scope { smoothstep(0.45, 1.0, a) } else { a.clamp(0.0, 1.0) };
    HIP_FOV + (p.fov - HIP_FOV) * w
}

pub fn stance_height(s: Stance) -> f32 {
    match s {
        Stance::Stand => 1.60,
        Stance::Crouch => 1.12,
        Stance::Prone => 0.50,
    }
}

/// Hip framing (shoulder offset, height, distance) per stance.
pub fn hip_offset(s: Stance) -> Vec3 {
    match s {
        Stance::Stand => Vec3::new(0.55, 0.18, 2.9),
        Stance::Crouch => Vec3::new(0.52, 0.20, 2.6),
        Stance::Prone => Vec3::new(0.45, 0.30, 2.3),
    }
}

pub fn aim_dir(yaw: f32, pitch: f32) -> Vec3 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    Vec3::new(-sy * cp, sp, -cy * cp)
}

/// Gain on every fire FX: 1 at first contact, up to 1.9 after ~6 s under fire.
pub fn fire_gain(exposure_s: f32) -> f32 {
    1.0 + 0.9 * smoothstep(0.0, 6.0, exposure_s)
}

fn ease(t: f32) -> f32 {
    smoothstep(0.0, 1.0, t)
}

fn gather(near: &mut Vec<Aabb>, solids: &WorldSolids, c: Vec3, r: f32) {
    near.clear();
    let r2 = r * r;
    for s in &solids.solids {
        if !s.alive {
            continue;
        }
        let b = &s.aabb;
        if c.clamp(b.min, b.max).distance_squared(c) <= r2 {
            near.push(*b);
        }
    }
}

/// Door leaves are interactives (not `WorldSolids`) but they hide the player: the lens
/// treats them as occluders (world AABB from the mesh bounds).
fn gather_doors(near: &mut Vec<Aabb>, doors: &Query<(&InteractiveC, &GlobalTransform, &bevy::render::primitives::Aabb)>, c: Vec3, r: f32) {
    for (ic, gt, bb) in doors {
        if ic.kind != co_world::InteractiveKind::Door || ic.hp <= 0.0 {
            continue;
        }
        let (cc, h) = (Vec3::from(bb.center), Vec3::from(bb.half_extents));
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for i in 0..8 {
            let corner = cc + h * Vec3::new(if i & 1 == 0 { -1.0 } else { 1.0 }, if i & 2 == 0 { -1.0 } else { 1.0 }, if i & 4 == 0 { -1.0 } else { 1.0 });
            let w = gt.transform_point(corner);
            lo = lo.min(w);
            hi = hi.max(w);
        }
        if c.clamp(lo, hi).distance_squared(c) <= r * r {
            near.push(Aabb::new(lo, hi));
        }
    }
}

/// Telemetry + local values a frame of `follow` produced.
#[derive(Default)]
struct FrameOut {
    mode: f64,
    pull_in: f32,
    gain: f32,
    intro_shot: f64,
    roll: f32,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn follow(
    clocks: (Res<Time>, Res<Time<Real>>),
    mut vtime: ResMut<Time<Virtual>>,
    solids: Res<WorldSolids>,
    fx: Res<CameraFx>,
    over: Res<CameraOverride>,
    intent: Res<PlayerIntent>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    ctx: (Res<MissionStatus>, Res<LevelInfo>, Res<crate::cli::Args>),
    mut events: EventReader<SimEvent>,
    mut tel: ResMut<Telemetry>,
    mut director: ResMut<CamDirector>,
    player: Query<(&Transform, &AimState, &Kinematics, Option<&Health>, Option<&Actor>, Option<&LoadoutView>, Option<&WeaponGrip>), (With<Player>, Without<MainCamera>)>,
    actors: Query<(&Actor, &Transform), Without<MainCamera>>,
    mut cam: Query<(&mut Transform, &mut Projection, &mut CamRig), With<MainCamera>>,
    doors: Query<(&InteractiveC, &GlobalTransform, &bevy::render::primitives::Aabb)>,
) {
    let t0 = Instant::now();
    let (time, real) = clocks;
    let (status, level, args) = ctx;
    let dt = time.delta_secs().min(0.1);
    let rdt = real.delta_secs().min(0.1);
    let dir = &mut *director;
    let Ok((mut ctf, mut proj, mut rig)) = cam.single_mut() else { return };
    let rig = &mut *rig;
    rig.gameplay = false;
    rig.t += dt;
    let pl = player.single().ok();
    let my_id = pl.and_then(|p| p.4).map(|a| a.id);

    // --- events: own recoil, incoming fire, hits, own death, headshot kills
    for e in events.read() {
        match &e.0 {
            GameEvent::ShotFired { shooter, caliber, .. } if Some(*shooter) == my_id => {
                let en = caliber.props().muzzle_energy();
                let k = (0.025 + en / 22000.0).min(0.14);
                dir.kick = (dir.kick + k).min(0.2);
                dir.kick_roll += if noise1(rig.t * 3.0, 11.0) > 0.0 { k * 0.12 } else { -k * 0.12 };
            }
            GameEvent::NearMiss { victim, distance, .. } if Some(*victim) == my_id => {
                dir.fire_heat = (dir.fire_heat + 0.12 + 0.2 * (1.0 - distance / 2.0).max(0.0)).min(1.0);
            }
            GameEvent::BodyHit { victim, dir: hd, damage, .. } if Some(*victim) == my_id => {
                dir.hit_heat = (dir.hit_heat + 0.25 + damage / 60.0).min(1.0);
                dir.fire_heat = (dir.fire_heat + 0.35).min(1.0);
                dir.punch += hd.normalize_or_zero() * (0.04 + damage / 800.0).min(0.12);
            }
            GameEvent::Killed { victim, killer, part } => {
                if Some(*victim) == my_id {
                    dir.killer = Some(*killer);
                } else if Some(*killer) == my_id && part.is_headshot() {
                    dir.killcam_left = KILLCAM_REAL_S;
                    dir.killcams += 1;
                    dir.killcam_target = actors.iter().find(|(a, _)| a.id == *victim).map(|(_, t)| t.translation + Vec3::Y * 1.5);
                }
            }
            _ => {}
        }
    }

    // --- kill-cam slow motion (counted in REAL time so it always ends)
    if dir.killcam_left > 0.0 {
        dir.killcam_left -= rdt;
        // Networked sessions keep real speed (NET-6: slowing the host desyncs every client); framing stays.
        let networked = args.host.is_some() || args.join.is_some();
        if dir.killcam_left > 0.0 && !networked {
            if (vtime.relative_speed() - KILLCAM_SPEED).abs() > 1e-4 {
                vtime.set_relative_speed(KILLCAM_SPEED);
            }
            dir.slowmo_owned = true;
        }
    }
    if dir.killcam_left <= 0.0 && dir.slowmo_owned {
        vtime.set_relative_speed(1.0);
        dir.slowmo_owned = false;
        dir.killcam_target = None;
    }
    let killcam_env = if dir.killcam_left > 0.0 { (PI * (1.0 - dir.killcam_left / KILLCAM_REAL_S)).sin() } else { 0.0 };

    // --- fire FX accumulators (intensity AND duration)
    dir.fire_heat *= (-dt * 0.9).exp();
    dir.hit_heat *= (-dt * 2.2).exp();
    dir.punch *= (-dt * 9.0).exp();
    dir.kick *= (-dt * 16.0).exp();
    dir.kick_roll *= (-dt * 10.0).exp();
    let incoming = fx.suppression.max(dir.fire_heat).max(dir.hit_heat);
    if incoming > 0.15 {
        dir.exposure = (dir.exposure + dt).min(10.0);
    } else {
        dir.exposure = (dir.exposure - dt * 0.6).max(0.0);
    }
    let gain = fire_gain(dir.exposure);

    let mut near = std::mem::take(&mut dir.near);
    let mut out = FrameOut { gain, ..default() };
    'frame: {
        // --- scripted harness camera wins over everything
        if let Some(shot) = &over.0 {
            *ctf = Transform::from_translation(shot.pos).looking_at(shot.look_at, Vec3::Y);
            rig.fov = shot.fov_deg;
            out.mode = 1.0;
            break 'frame;
        }

        // --- mission intro fly-over
        if status.briefing_open {
            dir.seen_briefing = true;
        }
        let wants_intro = !dir.intro_done && (dir.intro_env || args.scenario.is_none());
        if wants_intro && dir.intro.is_none() {
            dir.intro_wait += rdt;
            if !status.briefing_open && (dir.seen_briefing || dir.intro_wait > 1.0) {
                if let Some((ptf, aim, ..)) = pl {
                    dir.intro = Some(build_intro(&solids, &level, ptf.translation, aim.yaw));
                }
            }
        }
        if let Some(intro) = dir.intro.as_mut() {
            intro.t += rdt;
            let skip = intro.t > 0.4
                && (intent.fire_pressed
                    || intent.jump_pressed
                    || intent.interact_pressed
                    || intent.pause_pressed
                    || intent.move_axis.length() > 0.5
                    || keys.as_ref().is_some_and(|k| k.any_just_pressed([KeyCode::Space, KeyCode::Escape, KeyCode::Enter])));
            if skip || intro.t >= INTRO_SHOT_S * 3.0 {
                dir.blend_from = Some((ctf.translation, ctf.rotation, rig.fov));
                dir.blend_left = if skip { 0.25 } else { INTRO_BLEND_S };
                dir.intro = None;
                dir.intro_done = true;
                tel.set("camera_intro_skipped", if skip { 1.0 } else { 0.0 });
            } else {
                let idx = ((intro.t / INTRO_SHOT_S) as usize).min(2);
                let s = intro.shots[idx];
                let u = ease((intro.t - idx as f32 * INTRO_SHOT_S) / INTRO_SHOT_S);
                let pos = s.from.lerp(s.to, u);
                let look = s.look_from.lerp(s.look_to, u);
                *ctf = Transform::from_translation(pos).looking_at(look, Vec3::Y);
                rig.fov = s.fov;
                rig.init = false;
                out.mode = 2.0;
                out.intro_shot = idx as f64 + 1.0;
                break 'frame;
            }
        }

        let Some((ptf, aim, k, hp, _, lo, grip)) = pl else { break 'frame };
        if !dir.init {
            dir.init = true;
            dir.side = if aim.shoulder < 0.0 { -1.0 } else { 1.0 };
            dir.last_aim_shoulder = aim.shoulder;
            rig.side = dir.side;
        }

        // --- death camera: orbit + slow push toward the killer
        if !hp.map_or(true, |h| h.alive) {
            let center = ptf.translation + Vec3::Y * 0.6;
            if dir.death_t == 0.0 {
                let d = ctf.translation - center;
                dir.death_a0 = d.x.atan2(d.z);
            }
            // REAL time: the mission debrief pauses virtual time once the agent is down.
            dir.death_t += rdt.max(1e-4);
            let kp = dir
                .killer
                .and_then(|id| actors.iter().find(|(a, _)| a.id == id).map(|(_, t)| t.translation + Vec3::Y * 1.4))
                .unwrap_or(center + aim_dir(aim.yaw, 0.0) * 6.0);
            let mut to_k = kp - center;
            to_k.y = 0.0;
            let to_k = to_k.normalize_or(Vec3::NEG_Z);
            let tt = dir.death_t;
            let ang = dir.death_a0 + 0.22 * tt;
            let radius = (4.2 - 0.15 * tt).max(2.8);
            let want = center + Vec3::new(ang.sin(), 0.0, ang.cos()) * radius + Vec3::Y * (1.6 + 0.12 * tt).min(2.6) + to_k * (0.3 * tt).min(2.2);
            gather(&mut near, &solids, center, BROAD_R + 3.0);
            let look = center.lerp(kp, 0.3);
            let fwd = (look - want).normalize_or(Vec3::NEG_Z);
            let right = fwd.cross(Vec3::Y).normalize_or(Vec3::X);
            let up = right.cross(fwd);
            let allowed = whisker_allowed(&near, center, want, right, up);
            let pos = push_out(&near, center, center + (want - center).normalize_or_zero() * allowed);
            *ctf = Transform::from_translation(pos).looking_at(look, Vec3::Y);
            rig.fov += (55.0 - rig.fov) * (rdt * 3.0).min(1.0);
            out.mode = 3.0;
            break 'frame;
        }
        dir.death_t = 0.0;

        // --- manual Tab swap wins for MANUAL_HOLD_S
        if (aim.shoulder - dir.last_aim_shoulder).abs() > 0.5 {
            dir.side = if aim.shoulder < 0.0 { -1.0 } else { 1.0 };
            dir.manual_hold = MANUAL_HOLD_S;
            dir.auto_swapped = false;
        }
        dir.last_aim_shoulder = aim.shoulder;
        dir.manual_hold = (dir.manual_hold - dt).max(0.0);
        let pref = if aim.shoulder < 0.0 { -1.0 } else { 1.0 };

        // --- weapon ADS profile (cached per weapon name: no per-frame allocation)
        if let Some(lo) = lo {
            if lo.weapon_name != dir.weapon {
                dir.weapon.clone_from(&lo.weapon_name);
                dir.profile = ads_profile(&lo.weapon_name, grip.map_or(0.0, |g| g.length_m));
            }
        }

        // --- stance height, lean, sprint lag
        rig.height += (stance_height(k.stance) - rig.height) * (dt * 7.0).min(1.0);
        rig.lean += (intent.lean.clamp(-1.0, 1.0) - rig.lean) * (dt * 9.0).min(1.0);
        let sprint_t = if k.gait == Gait::Sprint { 1.0 } else { 0.0 };
        rig.sprint += (sprint_t - rig.sprint) * (dt * 4.0).min(1.0);
        let target_pivot = ptf.translation + Vec3::Y * rig.height;
        if !rig.init {
            rig.pivot = target_pivot;
            rig.init = true;
        } else {
            rig.pivot += (target_pivot - rig.pivot) * (dt * (20.0 - 11.0 * rig.sprint)).min(1.0);
        }
        gather(&mut near, &solids, ptf.translation + Vec3::Y, BROAD_R);
        gather_doors(&mut near, &doors, ptf.translation + Vec3::Y, BROAD_R);
        if inside_any(&near, rig.pivot, 0.03) {
            rig.pivot = target_pivot;
        }
        // never collide with a box the head itself is in (door leaf the player walks through)
        let hp0 = rig.pivot;
        near.retain(|b| !(hp0.cmpge(b.min - Vec3::splat(0.05)).all() && hp0.cmple(b.max + Vec3::splat(0.05)).all()));
        let rot = Quat::from_euler(EulerRot::YXZ, aim.yaw, aim.pitch, 0.0);
        rig.base_rot = rot;
        let right = rot * Vec3::X;
        let up = rot * Vec3::Y;
        let fwd = rot * Vec3::NEG_Z;
        let yaw_rot = Quat::from_rotation_y(aim.yaw);
        let flat_r = yaw_rot * Vec3::X;
        let flat_f = yaw_rot * Vec3::NEG_Z;
        let lean_off = flat_r * rig.lean * 0.38;
        let lean_frac = ray_clear_frac(&near, rig.pivot, rig.pivot + lean_off * 1.6);
        let pivot = rig.pivot + lean_off * (lean_frac * 1.6 - 0.6).clamp(0.0, 1.0);

        // --- cover: a solid within 1 m of the chest (front / left / right)
        let chest = ptf.translation + Vec3::Y * (rig.height * 0.72).max(0.3);
        let c = ray_clear_frac(&near, chest, chest + flat_f)
            .min(ray_clear_frac(&near, chest, chest + flat_r))
            .min(ray_clear_frac(&near, chest, chest - flat_r));
        let cover_t = if c < 1.0 { 1.0 } else { 0.0 };
        rig.cover += (cover_t - rig.cover) * (dt * 3.0).min(1.0);

        // --- framing: hip/ADS dolly + cover lift/widen + sprint pull-back
        let prof = dir.profile;
        let a = aim.ads.clamp(0.0, 1.0);
        let mut off = hip_offset(k.stance).lerp(prof.dolly, a);
        let open = rig.cover * (1.0 - a);
        // cover top in front (one ray down 0.8 m ahead): lift the lens over it when it is reachable
        let probe = ptf.translation + flat_f * 0.8 + Vec3::Y * 3.2;
        let top = probe.y - ray_clear_frac(&near, probe, probe - Vec3::Y * 3.2) * 3.2;
        let cover_h = top - ptf.translation.y;
        let over = if cover_h > 0.4 && cover_h < 2.6 { (top + 0.35 - (pivot.y + off.y)).clamp(0.28, 1.0) } else { 0.28 };
        off.x += 0.18 * open;
        off.y += over * open;
        off.z += 0.30 * open + 0.25 * rig.sprint;
        let want_len = off.length();

        // --- automatic shoulder swap (whiskers on both sides)
        let cand = |s: f32| pivot + rot * Vec3::new(off.x * s, off.y, off.z);
        let a_cur = whisker_allowed(&near, pivot, cand(dir.side), right, up);
        let a_oth = whisker_allowed(&near, pivot, cand(-dir.side), right, up);
        // lateral: is the shoulder itself against a wall/cover? (ray from the head sideways)
        let lat = |s: f32| ray_clear_frac(&near, pivot, pivot + flat_r * s * (off.x + WHISKER + CLEAR_R)) >= 1.0;
        let lat_cur = lat(dir.side);
        let lat_oth = lat(-dir.side);
        let blocked = should_swap(a_cur, a_oth, want_len) || (!lat_cur && lat_oth && a_oth >= a_cur - 0.05);
        if dir.manual_hold <= 0.0 && blocked {
            dir.back_timer = 0.0;
            dir.swap_timer += dt;
            if dir.swap_timer > 0.12 {
                dir.side = -dir.side;
                dir.swap_timer = 0.0;
                dir.auto_swapped = dir.side != pref;
                tel.add("camera_auto_swaps", 1.0);
            }
        } else {
            dir.swap_timer = 0.0;
            if dir.auto_swapped && dir.manual_hold <= 0.0 && dir.side != pref && a_oth >= 0.92 * want_len && lat_oth {
                dir.back_timer += dt;
                if dir.back_timer > 0.6 {
                    dir.side = pref;
                    dir.auto_swapped = false;
                    dir.back_timer = 0.0;
                }
            } else {
                dir.back_timer = 0.0;
            }
        }
        rig.side += (dir.side - rig.side) * (dt * 8.0).min(1.0);

        // --- whisker collision: pull in at once, ease back out
        let want = pivot + rot * Vec3::new(off.x * rig.side, off.y, off.z);
        let allowed = whisker_allowed(&near, pivot, want, right, up);
        rig.dist = if allowed < rig.dist { allowed } else { rig.dist + (allowed - rig.dist) * (dt * 4.0).min(1.0) };
        let dvec = (want - pivot).normalize_or(-fwd);
        let mut pos = pivot + dvec * rig.dist.min(allowed);
        out.pull_in = (want_len - rig.dist.min(allowed)).max(0.0);
        // pulled in close to the head: rise over the shoulder so the body does not fill the frame
        let tight = ((1.2 - rig.dist.min(allowed)) * 0.7).clamp(0.0, 0.6);
        if tight > 0.0 {
            let fr = ray_clear_frac(&near, pos, pos + Vec3::Y * (tight + CLEAR_R));
            pos.y += (fr * (tight + CLEAR_R) - CLEAR_R).max(0.0);
        }

        // --- look-at assist: keep the aim line visible past tall cover
        let depth = (pivot - pos).dot(fwd).max(0.0) + 1.2;
        let mut assist_t = Vec3::ZERO;
        if ray_clear_frac(&near, pivot, pivot + fwd * 1.5) >= 1.0 && ray_clear_frac(&near, pos, pos + fwd * depth) < 1.0 {
            let inward = -right * rig.side;
            let cands = [Vec3::Y * 0.25, inward * 0.25, Vec3::Y * 0.5, inward * 0.5, (Vec3::Y + inward) * 0.35, Vec3::Y * 0.8];
            assist_t = cands[5];
            for c in cands {
                let p2 = pos + c;
                if ray_clear_frac(&near, pivot, p2) >= 1.0 && ray_clear_frac(&near, p2, p2 + fwd * depth) >= 1.0 {
                    assist_t = c;
                    break;
                }
            }
        }
        rig.assist += (assist_t - rig.assist) * (dt * 6.0).min(1.0);
        pos += rig.assist;

        // --- kill-cam beat: if the victim is hidden from the lens, rise until it is in sight (blend with the beat)
        if let (Some(tgt), true) = (dir.killcam_target, killcam_env > 0.0) {
            let sees = |p: Vec3| {
                let d = tgt - p;
                solids.raycast(&Ray::new(p, d), (d.length() - 0.4).max(0.0)).is_none()
            };
            if !sees(pos) {
                for l in [0.4, 0.8, 1.2] {
                    let p2 = pos + Vec3::Y * l;
                    if ray_clear_frac(&near, pivot, p2) >= 1.0 && sees(p2) {
                        pos.y += l * killcam_env;
                        break;
                    }
                }
            }
        }

        // --- landing dip (damped spring kicked by the landing speed)
        if k.grounded && !dir.prev_grounded {
            rig.dip_v -= (k.landing_speed * 0.11).min(1.8);
        }
        dir.prev_grounded = k.grounded;
        let acc = -140.0 * rig.dip - 13.0 * rig.dip_v;
        rig.dip_v += acc * dt;
        rig.dip = (rig.dip + rig.dip_v * dt).clamp(-0.45, 0.2);
        pos.y += rig.dip;

        // --- recoil kick + incoming-fire FX
        pos += -fwd * dir.kick * 0.6 + up * dir.kick * 0.25;
        let tr = fx.trauma.max(dir.hit_heat).min(1.0);
        let amp = tr * tr * gain;
        let nt = rig.t * 14.0;
        pos += rot * (Vec3::new(noise1(nt, 1.0), noise1(nt, 2.0), noise1(nt, 3.0)) * 0.12 * amp);
        let sg = fx.suppression.max(dir.fire_heat).min(1.0) * gain;
        let bt = rig.t;
        pos += Vec3::Y * (TAU * 0.28 * bt).sin() * 0.04 * sg + right * (TAU * 0.17 * bt).sin() * 0.025 * sg;
        pos += dir.punch;

        // --- final safety: the lens never ends inside a solid
        let f = ray_clear_frac(&near, pivot, pos);
        if f < 1.0 {
            let d = pos - pivot;
            pos = pivot + d.normalize_or_zero() * (f * d.length() - CLEAR_R).max(0.0);
        }
        pos = push_out(&near, pivot, pos);

        let roll = noise1(nt, 6.0) * 0.08 * amp + noise1(bt * 0.35, 7.0) * 0.05 * sg - rig.lean * 0.07 + dir.kick_roll;
        out.roll = roll;
        let shake = Quat::from_euler(EulerRot::YXZ, noise1(nt, 5.0) * 0.03 * amp, noise1(nt, 4.0) * 0.03 * amp, roll);
        ctf.translation = pos;
        ctf.rotation = rot * shake;
        rig.gameplay = true;

        let fov_t = ads_fov(&prof, a) + 7.0 * rig.sprint + fx.fov_kick - 5.0 * sg.min(1.5) - dir.kick * 10.0 - 8.0 * killcam_env;
        rig.fov += (fov_t.clamp(8.0, 100.0) - rig.fov) * (dt * 12.0).min(1.0);
        out.mode = if killcam_env > 0.0 { 4.0 } else { 0.0 };
    }

    // --- intro -> gameplay blend
    let mut fov_show = rig.fov;
    if let Some((bp, br, bf)) = dir.blend_from {
        dir.blend_left -= rdt;
        if dir.blend_left <= 0.0 || out.mode != 0.0 {
            dir.blend_from = None;
        } else {
            let u = ease(1.0 - dir.blend_left / INTRO_BLEND_S);
            let p = bp.lerp(ctf.translation, u);
            ctf.translation = push_out(&near, rig.pivot, p);
            ctf.rotation = br.slerp(ctf.rotation, u);
            fov_show = bf + (rig.fov - bf) * u;
            rig.gameplay = false;
        }
    }
    if let Projection::Perspective(p) = proj.as_mut() {
        p.fov = fov_show.to_radians();
    }
    dir.near = near;

    tel.set("camera_us", t0.elapsed().as_secs_f64() * 1e6);
    tel.set("camera_mode", out.mode);
    tel.set("camera_fov_deg", fov_show as f64);
    tel.set("camera_shoulder", dir.side as f64);
    tel.set("camera_pull_in_m", out.pull_in as f64);
    tel.set("camera_cover", rig.cover as f64);
    tel.set("camera_assist_m", rig.assist.length() as f64);
    tel.set("camera_dist_m", (ctf.translation - rig.pivot).length() as f64);
    tel.set("camera_fire_gain", out.gain as f64);
    tel.set("camera_roll_deg", out.roll.to_degrees() as f64);
    tel.set("camera_exposure_s", dir.exposure as f64);
    tel.set("camera_killcam", if dir.killcam_left > 0.0 { 1.0 } else { 0.0 });
    tel.set("camera_killcams", dir.killcams as f64);
    tel.set("camera_time_speed", vtime.relative_speed() as f64);
    tel.set("camera_intro", out.intro_shot);
}

/// CoSet::Hud: after every writer of AimState ran. Counts frames with the lens
/// inside a solid, and measures look latency (0 = this frame's aim is on screen).
fn camera_probe(
    mut dir: ResMut<CamDirector>,
    solids: Res<WorldSolids>,
    over: Res<CameraOverride>,
    mut tel: ResMut<Telemetry>,
    player: Query<&AimState, With<Player>>,
    cam: Query<(&Transform, &CamRig), With<MainCamera>>,
) {
    let t0 = Instant::now();
    let Ok((ctf, rig)) = cam.single() else { return };
    if over.0.is_none() {
        let p = ctf.translation;
        let r = Vec3::splat(NEAR_PLANE);
        let inside = p.y < FLOOR_Y + NEAR_PLANE * 0.5 || solids.solids.iter().any(|s| s.alive && p.cmpgt(s.aabb.min - r).all() && p.cmplt(s.aabb.max + r).all());
        if inside {
            dir.inside_frames += 1;
        }
    }
    tel.set("camera_inside_solid", dir.inside_frames as f64);
    if let Ok(aim) = player.single() {
        if rig.gameplay {
            let f = rig.base_rot * Vec3::NEG_Z;
            let now = aim_dir(aim.yaw, aim.pitch);
            let lag = if f.angle_between(now) < 1e-3 {
                0
            } else if f.angle_between(aim_dir(dir.prev_aim.0, dir.prev_aim.1)) < 1e-3 {
                1
            } else {
                2
            };
            dir.lag_max = dir.lag_max.max(lag);
            tel.set("camera_look_latency_frames", lag as f64);
            tel.set("camera_look_latency_max", dir.lag_max as f64);
            tel.set("camera_aim_dev_deg", ((ctf.rotation * Vec3::NEG_Z).angle_between(now).to_degrees()) as f64);
        }
        dir.prev_aim = (aim.yaw, aim.pitch);
    }
    tel.add("camera_us", t0.elapsed().as_secs_f64() * 1e6);
}

// ---------------------------------------------------------------- mission intro

/// (SPLASH, TIER, WORM captions, splash lens deg) per mission, from MISSIONS-NOTES §4.
const INTRO_SHOTS: [(&str, &str, &str, f32); 10] = [
    ("SPLASH - the valley, the castle above", "TIER - along the cable line", "WORM - boots in the snow", 35.0),
    ("SPLASH - the villa on the cape at dusk", "TIER - the roof ridge", "WORM - the cat burglar", 50.0),
    ("SPLASH - Kingfisher Cay, the volcano behind", "TIER - the mangrove edge", "WORM - through the roots", 28.0),
    ("SPLASH - Port Hercule at night", "TIER - the pontoon", "WORM - low over the water", 40.0),
    ("SPLASH - fog over the rail yard", "TIER - the wall of wagons", "WORM - under the sodium lamps", 40.0),
    ("SPLASH - cranes over the docks", "TIER - between the containers", "WORM - bumper height", 40.0),
    ("SPLASH - dawn rain over the river", "TIER - the treeline", "WORM - in the wet grass", 42.0),
    ("SPLASH - the tower, half lit", "TIER - the office floor", "WORM - up the stairwell", 40.0),
    ("SPLASH - neon over the atrium", "TIER - the teahouse", "WORM - the mezzanine", 40.0),
    ("SPLASH - the medina at noon", "TIER - the rooftops", "WORM - the alley squeeze", 38.0),
];

fn clear_view(solids: &WorldSolids, cam: Vec3, subject: Vec3) -> bool {
    if cam.y < 0.2 {
        return false;
    }
    let r = Vec3::splat(0.3);
    if solids.solids.iter().any(|s| s.alive && cam.cmpge(s.aabb.min - r).all() && cam.cmple(s.aabb.max + r).all()) {
        return false;
    }
    let d = subject - cam;
    solids.raycast(&Ray::new(cam, d), (d.length() - 0.8).max(0.0)).is_none()
}

/// Rotate a shot around the player until both ends see the subject; else lift it.
fn place_shot(solids: &WorldSolids, s: Shot, p: Vec3, subject: Vec3) -> Shot {
    for a in [0.0, 0.7, -0.7, 1.4, -1.4, 2.1, -2.1, PI] {
        let q = Quat::from_rotation_y(a);
        let r = |v: Vec3| p + q * (v - p);
        let c = Shot { from: r(s.from), to: r(s.to), look_from: r(s.look_from), look_to: r(s.look_to), fov: s.fov };
        if clear_view(solids, c.from, subject) && clear_view(solids, c.to, subject) {
            return c;
        }
    }
    Shot { from: s.from + Vec3::Y * 10.0, to: s.to + Vec3::Y * 10.0, ..s }
}

pub fn build_intro(solids: &WorldSolids, level: &LevelInfo, p: Vec3, yaw: f32) -> Intro {
    let facing = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    let has_end = level.end_zone.half().length() > 0.01;
    let mut to_end = level.end_zone.center() - p;
    to_end.y = 0.0;
    let t = if has_end && to_end.length() > 3.0 { to_end.normalize() } else { facing };
    let n = Vec3::new(-t.z, 0.0, t.x);
    let subj = p + Vec3::Y * 1.4;
    let ahead = p + t * if has_end { to_end.length().clamp(10.0, 40.0) } else { 20.0 };
    let (c1, c2, c3, lens) = level
        .mission_id
        .checked_sub(1)
        .and_then(|i| INTRO_SHOTS.get(i as usize))
        .copied()
        .unwrap_or(("SPLASH - the ground", "TIER - the approach", "WORM - the agent", 40.0));
    let s1 = Shot { from: p - t * 20.0 + Vec3::Y * 16.0, to: p - t * 13.0 + Vec3::Y * 12.0, look_from: ahead, look_to: subj.lerp(ahead, 0.5), fov: lens };
    let s2 = Shot { from: p + n * 8.0 - t * 4.0 + Vec3::Y * 1.7, to: p + n * 8.0 + t * 2.0 + Vec3::Y * 1.7, look_from: subj, look_to: subj, fov: 38.0 };
    let s3 = Shot {
        from: p + t * 3.4 + n * 0.6 + Vec3::Y * 0.3,
        to: p + t * 2.3 + n * 0.4 + Vec3::Y * 0.35,
        look_from: p + Vec3::Y * 1.7,
        look_to: p + Vec3::Y * 1.6,
        fov: 55.0,
    };
    let head = format!("{} | {}", level.era_year, level.name);
    Intro {
        t: 0.0,
        shots: [place_shot(solids, s1, p, subj), place_shot(solids, s2, p, subj), place_shot(solids, s3, p, subj)],
        captions: [format!("{head}   {c1}"), format!("{head}   {c2}"), format!("{head}   {c3}")],
    }
}

#[derive(Component)]
struct IntroUi;

#[derive(Component)]
struct IntroCaption;

/// Letterbox bars + caption while the intro plays (camera-owned UI).
fn intro_ui(
    mut commands: Commands,
    dir: Res<CamDirector>,
    assets: Res<AssetServer>,
    ui: Query<Entity, With<IntroUi>>,
    mut cap: Query<&mut Text, With<IntroCaption>>,
) {
    let Some(intro) = &dir.intro else {
        for e in &ui {
            commands.entity(e).despawn();
        }
        return;
    };
    let idx = ((intro.t / INTRO_SHOT_S) as usize).min(2);
    if ui.is_empty() {
        let bar = |top: bool| Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(11.0),
            top: if top { Val::Px(0.0) } else { Val::Auto },
            bottom: if top { Val::Auto } else { Val::Px(0.0) },
            ..default()
        };
        commands.spawn((IntroUi, bar(true), BackgroundColor(Color::BLACK), GlobalZIndex(40)));
        commands.spawn((IntroUi, bar(false), BackgroundColor(Color::BLACK), GlobalZIndex(40)));
        commands.spawn((
            IntroUi,
            IntroCaption,
            Text::new(intro.captions[idx].clone()),
            TextFont { font: assets.load("fonts/Bangers-Regular.ttf"), font_size: 30.0, ..default() },
            TextColor(Color::srgb(0.98, 0.92, 0.75)),
            Node { position_type: PositionType::Absolute, left: Val::Percent(4.0), bottom: Val::Percent(3.0), ..default() },
            GlobalZIndex(41),
        ));
        return;
    }
    for mut t in &mut cap {
        if t.0 != intro.captions[idx] {
            t.0 = intro.captions[idx].clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(min: [f32; 3], max: [f32; 3]) -> Aabb {
        Aabb::new(Vec3::from(min), Vec3::from(max))
    }

    #[test]
    fn noise_is_smooth_and_bounded() {
        let mut prev = noise1(0.0, 1.0);
        for i in 1..4000 {
            let x = i as f32 * 0.01;
            let v = noise1(x, 1.0);
            assert!((-1.0..=1.0).contains(&v), "noise out of range {v}");
            // C1: tiny step -> tiny change (white noise would jump up to 2.0)
            assert!((v - prev).abs() < 0.05, "noise jump {} at {x}", (v - prev).abs());
            prev = v;
        }
    }

    #[test]
    fn whiskers_pull_in_before_a_wall_behind() {
        // wall 1.5 m behind the pivot (camera wants 2.9 m back along +Z)
        let near = [wall([-5.0, 0.0, 1.5], [5.0, 4.0, 1.8])];
        let pivot = Vec3::new(0.0, 1.6, 0.0);
        let want = pivot + Vec3::new(0.0, 0.18, 2.9);
        let a = whisker_allowed(&near, pivot, want, Vec3::X, Vec3::Y);
        assert!(a < 1.5 - CLEAR_R + 0.01 && a > 1.0, "allowed {a}");
    }

    #[test]
    fn side_whisker_catches_a_corner_the_centre_ray_misses() {
        // thin post right next to the centre ray: one ray misses, the fan does not
        let near = [wall([0.12, 0.0, 1.9], [0.4, 4.0, 2.1])];
        let pivot = Vec3::new(0.0, 1.6, 0.0);
        let want = pivot + Vec3::new(0.0, 0.0, 2.9);
        assert_eq!(ray_clear_frac(&near, pivot, want), 1.0);
        let a = whisker_allowed(&near, pivot, want, Vec3::X, Vec3::Y);
        assert!(a < 2.0, "fan should pull in, got {a}");
    }

    #[test]
    fn floor_counts_as_solid() {
        let pivot = Vec3::new(0.0, 0.5, 0.0);
        let want = Vec3::new(0.0, -1.0, 2.0);
        let a = whisker_allowed(&[], pivot, want, Vec3::X, Vec3::Y);
        let len = (want - pivot).length();
        assert!(a < len * 0.5, "floor ignored: {a} of {len}");
    }

    #[test]
    fn camera_never_ends_inside_a_solid_fuzz() {
        let mut seed = 12345u32;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
        };
        let mut inside = 0;
        for _ in 0..3000 {
            let mut near = Vec::new();
            for _ in 0..6 {
                let c = Vec3::new(rnd() * 4.0, 1.0 + rnd() * 1.5, rnd() * 4.0);
                let h = Vec3::new(0.1 + rnd().abs() * 1.5, 0.1 + rnd().abs() * 1.5, 0.1 + rnd().abs() * 1.5);
                let b = Aabb::from_center_half(c, h);
                near.push(b);
            }
            let pivot = Vec3::new(rnd() * 3.0, 0.5 + rnd().abs() * 1.4, rnd() * 3.0);
            if inside_any(&near, pivot, 0.1) {
                continue; // the player's head is never inside a wall
            }
            let rot = Quat::from_euler(EulerRot::YXZ, rnd() * PI, rnd() * 1.2, 0.0);
            let want = pivot + rot * Vec3::new(0.55, 0.18, 2.9);
            let a = whisker_allowed(&near, pivot, want, rot * Vec3::X, rot * Vec3::Y);
            let pos = push_out(&near, pivot, pivot + (want - pivot).normalize() * a);
            if inside_any(&near, pos, NEAR_PLANE) {
                inside += 1;
            }
        }
        assert_eq!(inside, 0);
    }

    #[test]
    fn shoulder_swaps_only_when_blocked_and_other_side_is_better() {
        assert!(should_swap(0.6, 2.9, 2.96));
        assert!(!should_swap(2.9, 2.9, 2.96));
        assert!(!should_swap(0.6, 0.8, 2.96)); // both blocked: stay
    }

    #[test]
    fn sniper_gets_a_scope_and_zooms_late() {
        let sn = ads_profile("7.62 bolt sniper rifle", 0.0);
        let ar = ads_profile("", 0.9);
        let pi = ads_profile("", 0.25);
        assert!(sn.scope && sn.fov < 20.0);
        assert!(ar.fov < pi.fov && ar.fov > sn.fov);
        assert!(ads_fov(&sn, 0.4) > 60.0, "scope must not zoom early");
        assert!((ads_fov(&sn, 1.0) - sn.fov).abs() < 1e-3);
        assert!(ads_profile("", 1.3).scope, "long grip fallback = scope");
    }

    #[test]
    fn stance_lowers_the_pivot() {
        assert!(stance_height(Stance::Stand) > stance_height(Stance::Crouch));
        assert!(stance_height(Stance::Crouch) > stance_height(Stance::Prone));
    }

    #[test]
    fn fire_gain_grows_with_duration() {
        assert!((fire_gain(0.0) - 1.0).abs() < 1e-6);
        assert!(fire_gain(3.0) > 1.3 && fire_gain(3.0) < fire_gain(6.0));
        assert!((fire_gain(20.0) - 1.9).abs() < 1e-4);
    }

    #[test]
    fn aim_dir_matches_camera_rotation() {
        for (y, p) in [(0.3, 0.1), (-2.0, -0.6), (3.0, 1.0)] {
            let q = Quat::from_euler(EulerRot::YXZ, y, p, 0.0);
            assert!((q * Vec3::NEG_Z).angle_between(aim_dir(y, p)) < 1e-4);
        }
    }

    #[test]
    fn intro_shots_avoid_solids() {
        let mut solids = WorldSolids::default();
        // a tall block right where the TIER shot would stand (+X side of a player facing -Z)
        solids.solids.push(Solid { aabb: wall([4.0, 0.0, -8.0], [12.0, 10.0, 8.0]), material: co_core::MaterialId::Concrete, chunk: u32::MAX, alive: true, entity: None });
        let level = LevelInfo::default();
        let it = build_intro(&solids, &level, Vec3::ZERO, 0.0);
        let subj = Vec3::Y * 1.4;
        for s in it.shots {
            assert!(clear_view(&solids, s.from, subj) || s.from.y > 9.0, "shot start blocked: {:?}", s.from);
        }
        assert!(it.captions.iter().all(|c| !c.is_empty()));
    }
}
