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

/// Hip VERTICAL field of view (Bevy's `fov` is vertical): 52 deg = 84 deg horizontal at 16:9.
/// (Wave 1b used 68 deg vertical = 101 deg horizontal: the agent read small, with 2-3 heads of sky.)
pub const HIP_FOV: f32 = 52.0;
/// Screen row (fraction from the top) where the aim direction / level horizon lands: the upper third.
pub const RETICLE_ROW: f32 = 1.0 / 3.0;
/// Screen column (fraction from the near edge) of the agent's spine: the outer third.
pub const THIRD_COL: f32 = 1.0 / 3.0;
/// Sprint: + FOV (deg), closer, lower, bob.
pub const SPRINT_FOV: f32 = 8.0;
/// Intro shot lengths (s, REAL time): establishing, threat, hand-off to the shoulder.
pub const INTRO_DUR: [f32; 3] = [3.4, 2.4, 2.6];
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
    /// `base_rot` x framing tilt (pitch down): the composed lens rotation before shake.
    pub frame_rot: Quat,
    /// 0..1 how much of the framing tilt is applied (gated on the HUD reticle following it).
    pub tilt_on: f32,
    pub bob_phase: f32,
    /// Extra FOV (deg) opened while firing so the nearest visible threat stays in frame.
    pub fov_bias: f32,
    /// Smoothed top of the agent's head above the feet (m) the framing solver uses.
    pub head_h: f32,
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
            frame_rot: Quat::IDENTITY,
            tilt_on: 0.0,
            bob_phase: 0.0,
            fov_bias: 0.0,
            head_h: 0.0,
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
    /// Some(centre): move along an arc around `centre` (cylindrical lerp) instead of a straight line.
    pub arc: Option<Vec3>,
}

#[derive(Clone, Debug)]
pub struct Intro {
    pub t: f32,
    pub shots: [Shot; 3],
    /// BD recitatif per shot: (place/date line, sentence).
    pub captions: [(String, String); 3],
    /// Landmark box the establishing shot frames (None = fell back to the end zone).
    pub landmark: Option<Aabb>,
    /// Guard the threat shot frames (position at build time; the shot tracks the live bot nearest to it).
    pub threat: Option<Vec3>,
}

/// Framing goal of one camera mode (blended across stance / ADS / sprint).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameGoal {
    /// Preferred distance behind the pivot (m, level aim).
    pub back: f32,
    /// Screen row (fraction from the top) of the top of the head: ~1 head of headroom.
    pub head_row: f32,
    /// Minimum lateral offset (m): keeps the shoulder + weapon out of the reticle column.
    pub min_x: f32,
}

impl FrameGoal {
    pub fn lerp(self, o: FrameGoal, t: f32) -> FrameGoal {
        FrameGoal { back: self.back + (o.back - self.back) * t, head_row: self.head_row + (o.head_row - self.head_row) * t, min_x: self.min_x + (o.min_x - self.min_x) * t }
    }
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
    tilt_env: bool,
    blend_left: f32,
    blend_from: Option<(Vec3, Quat, f32)>,
    inside_frames: u32,
    lag_max: u32,
    prev_aim: (f32, f32),
    init: bool,
    since_shot: f32,
    bias_hold: f32,
    threat_frames: u32,
    threat_onscreen_frames: u32,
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
            tilt_env: std::env::var("CO_CAMERA_TILT").map(|v| v == "1").unwrap_or(false),
            blend_left: 0.0,
            blend_from: None,
            inside_frames: 0,
            lag_max: 0,
            prev_aim: (0.0, 0.0),
            init: false,
            since_shot: 99.0,
            bias_hold: 0.0,
            threat_frames: 0,
            threat_onscreen_frames: 0,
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
    // dolly = (min lateral offset = reticle-column clearance, unused, preferred back distance); the
    // framing solver then puts the spine on the third column (`solve_offset`). Scope keeps an eye-to-glass dolly.
    match class {
        Some(C::Pistol | C::Revolver) => p(44.0, 0.44, 0.0, 1.9, false),
        Some(C::Smg) => p(41.0, 0.44, 0.0, 1.8, false),
        Some(C::AssaultRifle | C::BattleRifle) => p(37.0, 0.46, 0.0, 1.7, false),
        Some(C::Shotgun) => p(43.0, 0.46, 0.0, 1.8, false),
        Some(C::Sniper) => p(16.0, 0.26, 0.05, 0.70, true),
        Some(C::Crossbow) => p(30.0, 0.44, 0.0, 1.7, false),
        Some(C::Throwable) => p(50.0, 0.48, 0.0, 2.2, false),
        None => p(38.0, 0.45, 0.0, 1.8, false),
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

/// Hip framing goal per stance, blended by the smoothed pivot height (stand 1.60 / crouch 1.12 / prone 0.50).
/// Crouch keeps the head lower in frame so the bent knees and the planted feet stay in shot.
pub fn hip_goal(pivot_h: f32) -> FrameGoal {
    let stand = FrameGoal { back: 2.3, head_row: 0.12, min_x: 0.45 };
    let crouch = FrameGoal { back: 2.35, head_row: 0.20, min_x: 0.45 };
    let prone = FrameGoal { back: 2.2, head_row: 0.40, min_x: 0.40 };
    if pivot_h >= 1.12 {
        crouch.lerp(stand, ((pivot_h - 1.12) / 0.48).clamp(0.0, 1.0))
    } else {
        prone.lerp(crouch, ((pivot_h - 0.50) / 0.62).clamp(0.0, 1.0))
    }
}

/// ADS framing goal: the weapon profile's lateral clearance + dolly; crouched, the lens stays back (2.9 m) with the
/// hip headroom so the bent knees and feet stay in shot while aiming (jury J8: "crouch + fire frames crop the legs").
pub fn ads_goal(prof: &AdsProfile, pivot_h: f32) -> FrameGoal {
    let hip = hip_goal(pivot_h);
    let cw = ((1.6 - pivot_h) / 0.48).clamp(0.0, 1.0);
    FrameGoal { back: prof.dolly.z.max(prof.dolly.z + (2.9 - prof.dolly.z) * cw), head_row: hip.head_row + 0.04 * (1.0 - cw), min_x: prof.dolly.x }
}

/// Top of the head above the feet for a pivot height (stand 1.80, crouch 1.32, prone 0.55).
pub fn head_top(pivot_h: f32) -> f32 {
    if pivot_h >= 1.12 {
        pivot_h + 0.2
    } else {
        0.55 + (pivot_h - 0.5) / 0.62 * 0.77
    }
}

/// Framing tilt (rad, pitch DOWN) that puts the aim direction on screen row `row` for a vertical FOV.
pub fn frame_tilt(v_fov_deg: f32, row: f32) -> f32 {
    ((1.0 - 2.0 * row) * (v_fov_deg.to_radians() * 0.5).tan()).atan()
}

/// Screen row (fraction from the top) where the aim direction lands for a given tilt.
pub fn reticle_row(v_fov_deg: f32, tilt: f32) -> f32 {
    0.5 - 0.5 * tilt.tan() / (v_fov_deg.to_radians() * 0.5).tan()
}

/// Camera offset (right, up relative to the pivot, back) at level aim for a lens pitched down by `tilt`:
/// the top of the head lands on `g.head_row` (headroom), the spine (55 % of the head height) on column `col`
/// (the third), and the lateral offset never drops below `g.min_x` (dolly back instead, so the shoulder and the
/// weapon stay out of the reticle column). Closed form, no iteration.
pub fn solve_offset(v_fov_deg: f32, aspect: f32, tilt: f32, pivot_h: f32, head_h: f32, g: FrameGoal, col: f32) -> Vec3 {
    let t = (v_fov_deg.to_radians() * 0.5).tan();
    let k = (1.0 - 2.0 * g.head_row) * t;
    let (s, c) = tilt.sin_cos();
    // camera height h(z) = head_h - z m: the head-top ray is atan(k) above the lens axis
    let m = (k.atan() - tilt).tan();
    let body_h = head_h * 0.55;
    let lat = (1.0 - 2.0 * col) * t * aspect.max(0.3);
    // depth of the spine point: d(z) = z (c - m s) - (body_h - head_h) s
    let depth = |z: f32| z * (c - m * s) - (body_h - head_h) * s;
    let mut z = g.back;
    let mut x = lat * depth(z);
    if x < g.min_x {
        let d_need = g.min_x / lat;
        z = (d_need + (body_h - head_h) * s) / (c - m * s).max(0.2);
        x = g.min_x;
    }
    let h = (head_h - z * m).max(0.35);
    Vec3::new(x, h - pivot_h, z)
}

/// Extra vertical FOV (deg, 0..10) that brings a threat at lens-local `l` inside 86 % of the half-width.
pub fn threat_fov_bias(l: Vec3, base_fov: f32, aspect: f32) -> f32 {
    if l.z > -0.5 {
        return 0.0;
    }
    let sx = (l.x / -l.z).abs();
    let need = 2.0 * (sx / (0.86 * aspect)).atan().to_degrees();
    (need - base_fov).clamp(0.0, 10.0)
}

/// Project a world point through a pinhole camera: (x, y) as fractions of the viewport from the top-left,
/// None behind the lens.
pub fn project(cam: Vec3, rot: Quat, v_fov_deg: f32, aspect: f32, p: Vec3) -> Option<Vec2> {
    let l = rot.inverse() * (p - cam);
    if l.z > -1e-3 {
        return None;
    }
    let t = (v_fov_deg.to_radians() * 0.5).tan();
    let d = -l.z;
    Some(Vec2::new(0.5 + 0.5 * l.x / (d * t * aspect), 0.5 - 0.5 * l.y / (d * t)))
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
    threat: Option<Vec3>,
    threat_on: f64,
    reticle_y: f32,
    horizon_y: f32,
    head_row: f32,
    body_col: f32,
    feet_row: f32,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn follow(
    clocks: (Res<Time>, Res<Time<Real>>),
    mut vtime: ResMut<Time<Virtual>>,
    solids: Res<WorldSolids>,
    mut fx: ResMut<CameraFx>,
    over: Res<CameraOverride>,
    intent: Res<PlayerIntent>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    ctx: (Res<MissionStatus>, Res<LevelInfo>, Res<crate::cli::Args>, Res<SettingsView>),
    mut events: EventReader<SimEvent>,
    mut tel: ResMut<Telemetry>,
    mut director: ResMut<CamDirector>,
    player: Query<(&Transform, &AimState, &Kinematics, Option<&Health>, Option<&Actor>, Option<&LoadoutView>, Option<&WeaponGrip>, Option<&ProportionsC>, Option<&HitboxSet>), (With<Player>, Without<MainCamera>)>,
    actors: Query<(&Actor, &Transform), Without<MainCamera>>,
    mut cam: Query<(&mut Transform, &mut Projection, &mut CamRig), With<MainCamera>>,
    doors: Query<(&InteractiveC, &GlobalTransform, &bevy::render::primitives::Aabb)>,
    scene: (Query<&Window, With<bevy::window::PrimaryWindow>>, Query<(&Transform, &Health), (With<Bot>, Without<MainCamera>)>),
) {
    let t0 = Instant::now();
    let (time, real) = clocks;
    let (status, level, args, settings) = ctx;
    let aspect = scene.0.single().map(|w| w.width() / w.height().max(1.0)).unwrap_or(16.0 / 9.0);
    // the settings FOV slider (default 70) shifts the hip lens around HIP_FOV
    let settings_dfov = (settings.fov_deg - 70.0).clamp(-15.0, 20.0);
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
                dir.since_shot = 0.0;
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
                    let bots: Vec<Vec3> = scene.1.iter().filter(|(_, h)| h.alive).map(|(t, _)| t.translation).collect();
                    let def = co_world::maps::level(level.mission_id);
                    let it = build_intro(&solids, &level, def.as_ref(), ptf.translation, aim.yaw, &bots, aspect);
                    if let Some(lm) = it.landmark {
                        let c = lm.center();
                        tel.set("camera_intro_landmark", 1.0);
                        tel.set("camera_intro_landmark_x", c.x as f64);
                        tel.set("camera_intro_landmark_y", lm.max.y as f64);
                        tel.set("camera_intro_landmark_z", c.z as f64);
                    } else {
                        tel.set("camera_intro_landmark", 0.0);
                    }
                    dir.intro = Some(it);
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
            if skip || intro.t >= INTRO_DUR.iter().sum::<f32>() {
                dir.blend_from = Some((ctf.translation, ctf.rotation, rig.fov));
                dir.blend_left = if skip { 0.25 } else { INTRO_BLEND_S };
                dir.intro = None;
                dir.intro_done = true;
                tel.set("camera_intro_skipped", if skip { 1.0 } else { 0.0 });
            } else {
                let (idx, u) = intro_phase(intro.t);
                let s = intro.shots[idx];
                // establishing shot: slow constant push (no ease-in stall); the others ease
                let (mut pos, mut look) = s.at(if idx == 0 { 0.15 * u + 0.85 * ease(u) } else { ease(u) });
                // threat shot: the guard patrols — track the live bot nearest to where it stood
                if let (1, Some(t0)) = (idx, intro.threat) {
                    let live = scene.1.iter().filter(|(_, h)| h.alive).map(|(t, _)| t.translation).min_by(|a, b| a.distance(t0).total_cmp(&b.distance(t0)));
                    if let Some(lv) = live.filter(|lv| lv.distance(t0) < 12.0) {
                        let d = lv - t0;
                        pos += d;
                        look += d;
                    }
                }
                *ctf = Transform::from_translation(pos).looking_at(look, Vec3::Y);
                rig.fov = s.fov;
                rig.init = false;
                out.mode = 2.0;
                out.intro_shot = idx as f64 + 1.0;
                break 'frame;
            }
        }

        let Some((ptf, aim, k, hp, _, lo, grip, props, hbox)) = pl else { break 'frame };
        // the agent's real height (female agents are shorter): headroom is measured on THIS head
        let hscale = props.map_or(1.0, |p| (p.0.height / 1.8).clamp(0.85, 1.15));
        // measured top of the head (BODY's Head hit capsule) when the rig exists: true headroom, any pose
        let head_meas = hbox
            .and_then(|h| h.parts.iter().find(|(bp, _)| *bp == co_core::BodyPart::Head))
            .map(|(_, c)| c.a.y.max(c.b.y) + c.radius - ptf.translation.y)
            .filter(|v| *v > 0.2 && *v < 2.4);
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
        // ease into the sprint lens, drop out of it fast (a crouched sneak right after a sprint is not a sprint)
        let sprint_rate = if sprint_t > rig.sprint { 4.0 } else { 10.0 };
        rig.sprint += (sprint_t - rig.sprint) * (dt * sprint_rate).min(1.0);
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

        // --- framing tilt: the lens pitches down so the aim / level horizon sits on the upper third.
        // Gated on the HUD drawing the reticle on `camera_reticle_y` (else the reticle would leave the aim).
        let gate = dir.tilt_env || tel.counters.get("hud_reticle_follows_cam").is_some_and(|v| *v > 0.5);
        rig.tilt_on += (if gate { 1.0 } else { 0.0 } - rig.tilt_on) * (dt * 3.0).min(1.0);
        if gate && rig.t < 1.0 {
            rig.tilt_on = 1.0; // first second of the level: frame it right away, no visible tilt-in
        }
        let tilt_full = frame_tilt(rig.fov, RETICLE_ROW);
        let tilt = tilt_full * rig.tilt_on;
        let frame_rot = rot * Quat::from_rotation_x(-tilt);
        rig.frame_rot = frame_rot;

        // --- cover: a solid within 1 m of the chest (front / left / right)
        let chest = ptf.translation + Vec3::Y * (rig.height * 0.72).max(0.3);
        let c = ray_clear_frac(&near, chest, chest + flat_f)
            .min(ray_clear_frac(&near, chest, chest + flat_r))
            .min(ray_clear_frac(&near, chest, chest - flat_r));
        let cover_t = if c < 1.0 { 1.0 } else { 0.0 };
        rig.cover += (cover_t - rig.cover) * (dt * 3.0).min(1.0);

        // --- framing: hip / ADS / sprint goals -> offset that keeps the agent on the third with ~1 head of headroom
        let prof = dir.profile;
        let a = aim.ads.clamp(0.0, 1.0);
        let hip_g = hip_goal(rig.height);
        let ads_g = ads_goal(&prof, rig.height);
        let mut g = hip_g.lerp(ads_g, a);
        g.back -= 0.40 * rig.sprint * (1.0 - a);
        g.head_row -= 0.035 * rig.sprint * (1.0 - a);
        let head_t = head_meas.unwrap_or(head_top(rig.height) * hscale);
        rig.head_h = if rig.head_h <= 0.0 { head_t } else { rig.head_h + (head_t - rig.head_h) * (dt * 6.0).min(1.0) };
        let mut off = solve_offset(rig.fov, aspect, tilt_full, rig.height, rig.head_h, g, THIRD_COL);
        if prof.scope {
            off = off.lerp(prof.dolly, smoothstep(0.45, 1.0, a));
        }
        let open = rig.cover * (1.0 - a);
        // cover top in front (one ray down 0.8 m ahead): lift the lens over it when it is reachable
        let probe = ptf.translation + flat_f * 0.8 + Vec3::Y * 3.2;
        let top = probe.y - ray_clear_frac(&near, probe, probe - Vec3::Y * 3.2) * 3.2;
        let cover_h = top - ptf.translation.y;
        let over = if cover_h > 0.4 && cover_h < 2.6 { (top + 0.35 - (pivot.y + off.y)).clamp(0.12, 1.0) } else { 0.12 };
        off.x += 0.18 * open;
        off.y += over * open;
        off.z += 0.30 * open;
        let want_len = off.length();

        // --- firing bias: keep the nearest visible threat in frame (wider lens; swap off the agent's column)
        dir.since_shot += dt;
        dir.bias_hold = (dir.bias_hold - dt).max(0.0);
        let firing = intent.fire_held || dir.since_shot < 1.2;
        let mut fov_bias_t = 0.0;
        out.threat = None;
        if firing {
            let eye = ctf.translation;
            let mut cands: [(f32, Vec3); 4] = [(f32::MAX, Vec3::ZERO); 4];
            for (bt, bh) in scene.1.iter() {
                if !bh.alive {
                    continue;
                }
                let cpt = bt.translation + Vec3::Y * 1.2;
                let d = cpt.distance(eye);
                if d > 45.0 || d < 1.0 {
                    continue;
                }
                if let Some(i) = cands.iter().position(|c| d < c.0) {
                    cands[i..].rotate_right(1);
                    cands[i] = (d, cpt);
                }
            }
            for (d, cpt) in cands {
                if d == f32::MAX {
                    break;
                }
                if solids.raycast(&Ray::new(eye, cpt - eye), (d - 0.5).max(0.0)).is_none() {
                    out.threat = Some(cpt);
                    break;
                }
            }
            if let Some(th) = out.threat {
                let l = frame_rot.inverse() * (th - eye);
                if l.z < -0.5 {
                    fov_bias_t = threat_fov_bias(l, ads_fov(&prof, a) + SPRINT_FOV * rig.sprint, aspect);
                    // hidden behind the agent's own column: swap the shoulder (held 1.5 s)
                    let t = (rig.fov.to_radians() * 0.5).tan();
                    let xs = 0.5 + 0.5 * (l.x / -l.z) / (t * aspect);
                    let agent_x = 0.5 - rig.side * (0.5 - THIRD_COL);
                    if (xs - agent_x).abs() < 0.09 && dir.manual_hold <= 0.0 && dir.bias_hold <= 0.0 && !prof.scope {
                        dir.side = -dir.side;
                        dir.bias_hold = 1.5;
                        dir.auto_swapped = dir.side != pref;
                        tel.add("camera_bias_swaps", 1.0);
                    }
                }
            }
        }
        rig.fov_bias += (fov_bias_t - rig.fov_bias) * (dt * 4.0).min(1.0);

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
            if dir.auto_swapped && dir.manual_hold <= 0.0 && dir.bias_hold <= 0.0 && dir.side != pref && a_oth >= 0.92 * want_len && lat_oth {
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

        // --- sprint bob: light handheld bounce at the stride rate (two steps per cycle)
        let speed = Vec2::new(k.velocity.x, k.velocity.z).length();
        rig.bob_phase = (rig.bob_phase + dt * speed * 1.6) % (TAU * 64.0);
        let bp = rig.bob_phase;
        pos += (Vec3::Y * 0.032 * (2.0 * bp).sin() + flat_r * 0.02 * bp.sin()) * rig.sprint;

        // --- recoil kick + incoming-fire FX (camera_shake setting scales the shake)
        let shake_k = settings.camera_shake.clamp(0.0, 1.5);
        pos += -fwd * dir.kick * 0.6 + up * dir.kick * 0.25;
        let tr = fx.trauma.max(dir.hit_heat).min(1.0);
        let amp = tr * tr * gain * shake_k;
        let nt = rig.t * 14.0;
        pos += rot * (Vec3::new(noise1(nt, 1.0), noise1(nt, 2.0), noise1(nt, 3.0)) * 0.12 * amp);
        let sg = fx.suppression.max(dir.fire_heat).min(1.0) * gain;
        let bt = rig.t;
        pos += (Vec3::Y * (TAU * 0.28 * bt).sin() * 0.04 * sg + right * (TAU * 0.17 * bt).sin() * 0.025 * sg) * shake_k;
        pos += dir.punch;

        // --- final safety: the lens never ends inside a solid
        let f = ray_clear_frac(&near, pivot, pos);
        if f < 1.0 {
            let d = pos - pivot;
            pos = pivot + d.normalize_or_zero() * (f * d.length() - CLEAR_R).max(0.0);
        }
        pos = push_out(&near, pivot, pos);

        let roll = (noise1(nt, 6.0) * 0.08 * amp + noise1(bt * 0.35, 7.0) * 0.05 * sg * shake_k) - rig.lean * 0.07 + dir.kick_roll + 0.010 * rig.sprint * bp.sin();
        out.roll = roll;
        let shake = Quat::from_euler(EulerRot::YXZ, noise1(nt, 5.0) * 0.03 * amp, noise1(nt, 4.0) * 0.03 * amp, roll);
        ctf.translation = pos;
        ctf.rotation = frame_rot * shake;
        rig.gameplay = true;

        let fov_t = ads_fov(&prof, a) + settings_dfov * (1.0 - a) + SPRINT_FOV * rig.sprint + rig.fov_bias + fx.fov_kick - 5.0 * sg.min(1.5) - dir.kick * 10.0 - 8.0 * killcam_env;
        rig.fov += (fov_t.clamp(8.0, 100.0) - rig.fov) * (dt * 12.0).min(1.0);

        // --- framing telemetry (what the frame really shows)
        let feet = ptf.translation;
        out.reticle_y = reticle_row(rig.fov, tilt);
        out.horizon_y = project(pos, frame_rot, rig.fov, aspect, pos + flat_f * 1000.0).map_or(-1.0, |p| p.y);
        out.head_row = project(pos, frame_rot, rig.fov, aspect, feet + Vec3::Y * rig.head_h).map_or(-1.0, |p| p.y);
        out.body_col = project(pos, frame_rot, rig.fov, aspect, feet + Vec3::Y * rig.head_h * 0.55).map_or(-1.0, |p| p.x);
        out.feet_row = project(pos, frame_rot, rig.fov, aspect, feet).map_or(-1.0, |p| p.y);
        if let Some(th) = out.threat {
            dir.threat_frames += 1;
            let sp = project(pos, frame_rot, rig.fov, aspect, th);
            tel.set("camera_threat_x", sp.map_or(-1.0, |s| s.x as f64));
            tel.set("camera_threat_y", sp.map_or(-1.0, |s| s.y as f64));
            tel.set("camera_threat_dist_m", th.distance(pos) as f64);
            let on = sp.is_some_and(|s| {
                let agent_x = 0.5 - rig.side * (0.5 - THIRD_COL);
                s.x > 0.02 && s.x < 0.98 && s.y > 0.02 && s.y < 0.98 && (s.x - agent_x).abs() >= 0.06
            });
            if on {
                dir.threat_onscreen_frames += 1;
            }
            out.threat_on = if on { 1.0 } else { 0.0 };
        }
        out.mode = if killcam_env > 0.0 { 4.0 } else { 0.0 };
    }

    // --- intro -> gameplay blend
    let mut fov_show = rig.fov;
    // CameraFx.cinematic: 1 during the intro / death orbit / kill-cam beat (FXHUD hides the HUD), fades out
    // over the intro -> shoulder blend.
    let mut cine: f32 = if matches!(out.mode as i32, 2..=4) { 1.0 } else { 0.0 };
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
            cine = cine.max(1.0 - u);
        }
    }
    fx.cinematic = cine;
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
    tel.set("camera_cinematic", cine as f64);
    tel.set("camera_pos_x", ctf.translation.x as f64);
    tel.set("camera_pos_y", ctf.translation.y as f64);
    tel.set("camera_pos_z", ctf.translation.z as f64);
    tel.set("camera_sprint", rig.sprint as f64);
    tel.set("camera_tilt_deg", if out.mode == 0.0 { (rig.base_rot.inverse() * rig.frame_rot).to_euler(EulerRot::YXZ).1.to_degrees().abs() as f64 } else { 0.0 });
    tel.set("camera_reticle_y", if out.mode == 0.0 || out.mode == 4.0 { out.reticle_y as f64 } else { 0.5 });
    if out.mode == 0.0 || out.mode == 4.0 {
        tel.set("camera_horizon_y", out.horizon_y as f64);
        tel.set("camera_head_row", out.head_row as f64);
        tel.set("camera_body_col", out.body_col as f64);
        tel.set("camera_feet_row", out.feet_row as f64);
        tel.set("camera_fov_bias", rig.fov_bias as f64);
        tel.set("camera_tilt_on", rig.tilt_on as f64);
        tel.set("camera_head_h", rig.head_h as f64);
    }
    tel.set("camera_threat", if out.threat.is_some() { 1.0 } else { 0.0 });
    tel.set("camera_threat_on", out.threat_on);
    tel.set("camera_threat_frames", dir.threat_frames as f64);
    tel.set("camera_threat_onscreen_pct", if dir.threat_frames > 0 { 100.0 * dir.threat_onscreen_frames as f64 / dir.threat_frames as f64 } else { -1.0 });
}

/// CoSet::Hud: after every writer of AimState ran. Counts frames with the lens
/// inside a solid, and measures look latency (0 = this frame's aim is on screen).
fn camera_probe(
    mut dir: ResMut<CamDirector>,
    solids: Res<WorldSolids>,
    over: Res<CameraOverride>,
    mut tel: ResMut<Telemetry>,
    mut player: Query<&mut AimState, With<Player>>,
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
    if let Ok(mut aim) = player.single_mut() {
        // AimState.cam_shoulder: the camera's EFFECTIVE (auto-swapped, smoothed) shoulder. Writer: CAMERA.
        let cs = rig.side.clamp(-1.0, 1.0);
        if (aim.cam_shoulder - cs).abs() > 1e-4 {
            aim.cam_shoulder = cs;
        }
        tel.set("camera_cam_shoulder", cs as f64);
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
            // shake deviation of the final lens from the framed (tilted) lens
            tel.set("camera_aim_dev_deg", ((ctf.rotation * Vec3::NEG_Z).angle_between(rig.frame_rot * Vec3::NEG_Z).to_degrees()) as f64);
        }
        dir.prev_aim = (aim.yaw, aim.pitch);
    }
    tel.add("camera_us", t0.elapsed().as_secs_f64() * 1e6);
}

// ---------------------------------------------------------------- mission intro

/// Per mission (index = mission id 0..=10): BD recitatif place/date line, the three shot sentences
/// (establishing, threat, agent), landmark keywords (fallback when no tag contains "landmark"), establishing lens.
type Recit = (&'static str, &'static str, &'static str, &'static str, &'static [&'static str], f32);
const RECITATIF: [Recit; 11] = [
    ("PROVING GROUND, 1965.", "The range. The targets. The tower.", "The instructors do not miss.", "Qualify, agent.", &["tower", "range", "target"], 40.0),
    ("WERFEN, AUSTRIA. WINTER 1954.", "The castle holds the crag above the valley.", "The guards walk the walls all night.", "One agent. One cable line in.", &["keep", "castle", "cable", "crag", "station"], 38.0),
    ("CAP FERRAT. SUMMER 1959.", "Villa Les Mouettes, above the sea.", "Every guest is a suspect.", "The roofs are the way in.", &["villa", "terrace", "roof"], 42.0),
    ("KINGFISHER CAY, JAMAICA. 1963.", "The dish listens to the sky.", "The base is awake.", "Through the mangroves, quietly.", &["dish", "radar", "volcano"], 36.0),
    ("MONACO. SUMMER 1968.", "The Calypso Nera rides at anchor in Port Hercule.", "The quay is guarded.", "Low over the water.", &["yacht", "calypso", "hull", "casino"], 38.0),
    ("EAST BERLIN. AUTUMN 1972.", "Fog over the rail yard.", "Sodium lamps. Patrols between the wagons.", "Under the gantries.", &["gantry", "signal", "watchtower", "loco", "wagon"], 40.0),
    ("MARSEILLE. AUTUMN 1977.", "Notre-Dame-de-la-Garde watches over the docks.", "The containers hide the men.", "Bumper height.", &["crane", "gantry", "container"], 40.0),
    ("COSTA SOMBRA. DAWN, 1985.", "Rain on the canopy.", "The compound never sleeps.", "Into the wet grass.", &["watchtower", "hut", "canopy", "helipad"], 40.0),
    ("LOS ANGELES. WINTER 1988.", "Halcyon Tower, half lit.", "Thirty floors of trouble.", "Up the stairwell.", &["tower", "helipad", "skyline", "atrium"], 40.0),
    ("HONG KONG. SUMMER 1997.", "Golden Harbour Plaza. Neon in the rain.", "The handover flags are up.", "The mezzanine.", &["atrium", "neon", "teahouse", "sign"], 40.0),
    ("TANGIER. APRIL 2010.", "The medina rooftops, white and blue.", "Every roof is a road.", "The alley squeeze.", &["rooftop", "roof", "arch", "minaret", "dish"], 38.0),
];

impl Shot {
    /// Camera position + look point at shot progress `u` (0..1).
    pub fn at(&self, u: f32) -> (Vec3, Vec3) {
        // arc shots keep the subject in frame and only turn to the final look in the last 40 %
        let lu = if self.arc.is_some() { smoothstep(0.6, 1.0, u) } else { u };
        let look = self.look_from.lerp(self.look_to, lu);
        let Some(c) = self.arc else { return (self.from.lerp(self.to, u), look) };
        let (a, b) = (self.from - c, self.to - c);
        let a0 = a.z.atan2(a.x);
        let mut da = b.z.atan2(b.x) - a0;
        while da > PI {
            da -= TAU;
        }
        while da < -PI {
            da += TAU;
        }
        let ang = a0 + da * u;
        let r = Vec2::new(a.x, a.z).length() + (Vec2::new(b.x, b.z).length() - Vec2::new(a.x, a.z).length()) * u;
        (c + Vec3::new(ang.cos() * r, a.y + (b.y - a.y) * u, ang.sin() * r), look)
    }
}

/// Which intro shot plays at time `t` and its progress 0..1.
pub fn intro_phase(t: f32) -> (usize, f32) {
    let mut acc = 0.0;
    for (i, d) in INTRO_DUR.iter().enumerate() {
        if t < acc + d || i == 2 {
            return (i, ((t - acc) / d).clamp(0.0, 1.0));
        }
        acc += d;
    }
    (2, 1.0)
}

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

/// The landmark sees the lens: the first solid hit on the way to `look` is inside the landmark box itself.
fn sees_landmark(solids: &WorldSolids, cam: Vec3, look: Vec3, lm: &Aabb) -> bool {
    let r = Vec3::splat(0.5);
    if cam.y < 0.5 || solids.solids.iter().any(|s| s.alive && cam.cmpge(s.aabb.min - r).all() && cam.cmple(s.aabb.max + r).all()) {
        return false;
    }
    let d = look - cam;
    let ray = Ray::new(cam, d);
    let len = d.length();
    let entry = lm.ray(&ray, len).map_or(len, |h| h.t_enter.max(0.0));
    match solids.raycast(&ray, len) {
        None => true,
        Some((_, h)) => h.t_enter >= entry - 0.5,
    }
}

/// Rotate a shot around `p` until both ends see the subject; else lift it.
fn place_shot(solids: &WorldSolids, s: Shot, p: Vec3, subject: Vec3) -> Shot {
    for a in [0.0, 0.7, -0.7, 1.4, -1.4, 2.1, -2.1, PI] {
        let q = Quat::from_rotation_y(a);
        let r = |v: Vec3| p + q * (v - p);
        let c = Shot { from: r(s.from), to: r(s.to), look_from: r(s.look_from), look_to: r(s.look_to), fov: s.fov, arc: s.arc };
        if clear_view(solids, c.from, subject) && clear_view(solids, c.to, subject) {
            return c;
        }
    }
    Shot { from: s.from + Vec3::Y * 10.0, to: s.to + Vec3::Y * 10.0, ..s }
}

/// Landmark box of a level: every prop/solid tagged `landmark`, else the first keyword with matches, clustered within
/// 30 m of the tallest match (so one stray "roof" far away does not stretch the box).
pub fn find_landmark(def: &co_world::LevelDef, keys: &[&str]) -> Option<Aabb> {
    let mut items: Vec<(Aabb, String)> = Vec::with_capacity(def.props.len() + def.solids.len());
    for pr in &def.props {
        let rotated = pr.rot.length() > 1e-3;
        let h = if rotated { Vec3::splat(pr.size.max_element() * 0.5) } else { pr.size * 0.5 };
        items.push((Aabb::from_center_half(pr.center, h), pr.tag.to_lowercase()));
    }
    for so in &def.solids {
        items.push((Aabb::from_center_half(so.center, so.size * 0.5), so.tag.to_lowercase()));
    }
    let tagged: Vec<&Aabb> = items.iter().filter(|(_, t)| t.contains("landmark")).map(|(b, _)| b).collect();
    let matched: Vec<&Aabb> = if !tagged.is_empty() {
        tagged
    } else {
        // keywords in priority order: the first keyword that matches anything wins (M4: the yacht before the casino)
        keys.iter()
            .map(|k| items.iter().filter(|(_, t)| t.contains(k)).map(|(b, _)| b).collect::<Vec<_>>())
            .find(|v| !v.is_empty())
            .unwrap_or_default()
    };
    let top = matched.iter().max_by(|a, b| a.max.y.total_cmp(&b.max.y))?;
    let tc = top.center();
    let mut lo = top.min;
    let mut hi = top.max;
    for b in &matched {
        let c = b.center();
        if Vec2::new(c.x - tc.x, c.z - tc.z).length() < 30.0 {
            lo = lo.min(b.min);
            hi = hi.max(b.max);
        }
    }
    Some(Aabb::new(lo, hi))
}

/// Establishing shot of the landmark: lens fitted to its size, seen from the agent's side first, rotated
/// around the landmark until the landmark is the first thing the lens sees; slow push-in + crane up.
pub fn establishing_shot(solids: &WorldSolids, lm: &Aabb, p: Vec3, lens: f32, max_d: f32) -> Shot {
    let c = lm.center();
    let h = lm.half();
    let size = h.x.max(h.z).max(h.y).max(3.0);
    let tanh = (lens.to_radians() * 0.5).tan();
    let d = (size * 1.35 / tanh).clamp(14.0, max_d.max(16.0));
    // set pieces sit ON their crag / hill / hull: aim at the upper part of the box
    let look = c + Vec3::Y * h.y * 0.35;
    let mut d0 = p - c;
    d0.y = 0.0;
    let d0 = d0.normalize_or(Vec3::Z);
    for dist in [d, d * 0.75] {
        for a in [0.0, 0.35, -0.35, 0.7, -0.7, 1.05, -1.05, 1.4, -1.4, 2.1, -2.1, PI] {
            let dv = Quat::from_rotation_y(a) * d0;
            let cam = c + dv * dist + Vec3::Y * (lm.min.y.max(0.0) + 1.8 + dist * 0.09 - c.y);
            let from = cam + dv * dist * 0.10 - Vec3::Y * 0.6;
            let to = cam - dv * dist * 0.06 + Vec3::Y * 0.9;
            if sees_landmark(solids, from, look, lm) && sees_landmark(solids, to, look, lm) {
                // widen the lens until the top of the set piece (keep, mast, basilica) clears the frame edge at the
                // closest point of the push-in
                let horiz = Vec2::new(look.x - to.x, look.z - to.z).length().max(1.0);
                let pitch = ((look.y - to.y) / horiz).atan();
                let top_ang = ((lm.max.y - to.y) / horiz).atan() - pitch;
                let fov = lens.max((2.0 * top_ang / 0.85).to_degrees()).min(75.0);
                return Shot { from, to, look_from: look - Vec3::Y * h.y * 0.1, look_to: look, fov, arc: None };
            }
        }
    }
    let cam = c + d0 * d + Vec3::Y * (h.y + d * 0.35);
    Shot { from: cam, to: cam - d0 * d * 0.06, look_from: look, look_to: look, fov: lens, arc: None }
}

/// The intro: (1) establishing shot of the level's landmark, (2) the threat (nearest guard), (3) an arc from in
/// front of the agent round to the over-the-shoulder rig pose (the blend into gameplay has nothing left to do).
#[allow(clippy::too_many_arguments)]
pub fn build_intro(solids: &WorldSolids, level: &LevelInfo, def: Option<&co_world::LevelDef>, p: Vec3, yaw: f32, bots: &[Vec3], aspect: f32) -> Intro {
    let rec = RECITATIF[(level.mission_id as usize).min(RECITATIF.len() - 1)];
    let (place, s1t, s2t, s3t, keys, lens) = rec;
    let landmark = def.and_then(|d| find_landmark(d, keys));
    let fog_end = def.map_or(220.0, |d| d.fog_end.max(30.0));
    let max_d = (fog_end * 0.55).min(110.0);
    let has_end = level.end_zone.half().length() > 0.01;
    let lm = landmark.unwrap_or(if has_end { level.end_zone } else { Aabb::from_center_half(p + Vec3::new(-yaw.sin(), 0.0, -yaw.cos()) * 25.0, Vec3::splat(4.0)) });
    let s1 = establishing_shot(solids, &lm, p, lens, max_d);

    let head = p + Vec3::Y * 1.6;
    // threat: the nearest guard within 50 m (medium side shot, slow lateral track); else a side-on of the agent
    let threat = bots.iter().filter(|b| b.distance(p) < 50.0).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).copied();
    let s2 = match threat.as_ref() {
        Some(&b) => {
            let subj = b + Vec3::Y * 1.5;
            let mut tw = p - b;
            tw.y = 0.0;
            let tw = tw.normalize_or(Vec3::Z);
            let side = Vec3::new(-tw.z, 0.0, tw.x);
            let base = b + side * 3.6 + tw * 2.2 + Vec3::Y * 1.45;
            place_shot(solids, Shot { from: base - tw * 0.6, to: base + tw * 0.6, look_from: subj, look_to: subj + Vec3::Y * 0.05, fov: 34.0, arc: None }, b, subj)
        }
        None => {
            let f = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
            let n = Vec3::new(-f.z, 0.0, f.x);
            place_shot(solids, Shot { from: p + n * 7.0 - f * 3.0 + Vec3::Y * 1.7, to: p + n * 7.0 + f * 2.0 + Vec3::Y * 1.7, look_from: head, look_to: head, fov: 36.0, arc: None }, p, head)
        }
    };

    // hand-off: worm's-eye in front of the agent -> arc round to the stand hip rig pose (tilted lens)
    let yq = Quat::from_rotation_y(yaw);
    let tilt = frame_tilt(HIP_FOV, RETICLE_ROW);
    let off = solve_offset(HIP_FOV, aspect, tilt, 1.6, 1.8, hip_goal(1.6), THIRD_COL);
    let end = p + Vec3::Y * 1.6 + yq * off;
    let end_look = end + (yq * Quat::from_rotation_x(-tilt)) * Vec3::NEG_Z * 12.0;
    let start = p + yq * Vec3::new(0.9, 0.45, -3.0);
    let mid = Shot { from: start, to: end, look_from: head, look_to: end_look, fov: 46.0, arc: Some(p) }.at(0.5).0;
    let s3 = if clear_view(solids, start, head) && clear_view(solids, mid, head) {
        Shot { from: start, to: end, look_from: head, look_to: end_look, fov: 46.0, arc: Some(p) }
    } else {
        Shot { from: end + yq * Vec3::new(0.2, 0.5, 1.6), to: end, look_from: head, look_to: end_look, fov: 46.0, arc: None }
    };
    let pl = place.to_string();
    let (s1t, s2t, s3t) = (s1t.to_uppercase(), s2t.to_uppercase(), s3t.to_uppercase());
    Intro {
        t: 0.0,
        shots: [s1, s2, s3],
        captions: [(pl.clone(), s1t), (pl.clone(), s2t), (pl, s3t)],
        landmark,
        threat,
    }
}

#[derive(Component)]
struct IntroUi;

/// 0 = place/date line, 1 = sentence.
#[derive(Component)]
struct IntroCaption(usize);

/// Letterbox bars + BD recitatif box (yellow, inked border, upper left) while the intro plays (camera-owned UI).
fn intro_ui(
    mut commands: Commands,
    dir: Res<CamDirector>,
    assets: Res<AssetServer>,
    ui: Query<Entity, With<IntroUi>>,
    mut cap: Query<(&mut Text, &IntroCaption)>,
) {
    let Some(intro) = &dir.intro else {
        for e in &ui {
            commands.entity(e).despawn();
        }
        return;
    };
    let (idx, _) = intro_phase(intro.t);
    let (l1, l2) = &intro.captions[idx];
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
        let ink = Color::srgb(0.08, 0.07, 0.10);
        let bold: Handle<Font> = assets.load("fonts/ShantellSans-InformalExtraBold.ttf");
        let reg: Handle<Font> = assets.load("fonts/ShantellSans-InformalBold.ttf");
        commands
            .spawn((
                IntroUi,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(3.0),
                    top: Val::Percent(13.5),
                    max_width: Val::Percent(46.0),
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                    border: UiRect::all(Val::Px(3.0)),
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                BackgroundColor(Color::srgb(0.98, 0.89, 0.45)),
                BorderColor(ink),
                BoxShadow::new(ink.with_alpha(0.9), Val::Px(5.0), Val::Px(5.0), Val::Px(0.0), Val::Px(0.0)),
                Transform::from_rotation(Quat::from_rotation_z(-0.01)),
                GlobalZIndex(41),
            ))
            .with_children(|b| {
                b.spawn((IntroCaption(0), Text::new(l1.clone()), TextFont { font: bold, font_size: 22.0, ..default() }, TextColor(ink)));
                b.spawn((IntroCaption(1), Text::new(l2.clone()), TextFont { font: reg, font_size: 18.0, ..default() }, TextColor(ink)));
            });
        return;
    }
    for (mut t, c) in &mut cap {
        let want = if c.0 == 0 { l1 } else { l2 };
        if &t.0 != want {
            t.0 = want.clone();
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
        assert!(ads_fov(&sn, 0.4) > HIP_FOV - 0.5, "scope must not zoom early");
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
        // a tall block right beside the agent (+X side of a player facing -Z)
        solids.solids.push(Solid { aabb: wall([4.0, 0.0, -8.0], [12.0, 10.0, 8.0]), material: co_core::MaterialId::Concrete, chunk: u32::MAX, alive: true, entity: None });
        let level = LevelInfo::default();
        let it = build_intro(&solids, &level, None, Vec3::ZERO, 0.0, &[], 16.0 / 9.0);
        let subj = Vec3::Y * 1.6;
        for s in &it.shots[1..] {
            assert!(clear_view(&solids, s.from, subj) || s.from.y > 9.0, "shot start blocked: {:?}", s.from);
        }
        assert!(it.captions.iter().all(|c| !c.0.is_empty() && !c.1.is_empty()));
        assert!((intro_phase(0.0).0, intro_phase(3.5).0, intro_phase(99.0)) == (0, 1, (2, 1.0)));
    }

    const ASPECT: f32 = 16.0 / 9.0;

    /// Gameplay lens for a level aim (yaw 0, facing -Z) with the agent's feet at the origin, right shoulder.
    fn lens(fov: f32, pivot_h: f32, g: FrameGoal) -> (Vec3, Quat) {
        let tilt = frame_tilt(fov, RETICLE_ROW);
        let off = solve_offset(fov, ASPECT, tilt, pivot_h, head_top(pivot_h), g, THIRD_COL);
        (Vec3::new(off.x, pivot_h + off.y, off.z), Quat::from_rotation_x(-tilt))
    }

    fn row(c: (Vec3, Quat), fov: f32, p: Vec3) -> Vec2 {
        project(c.0, c.1, fov, ASPECT, p).expect("in front of the lens")
    }

    #[test]
    fn horizon_and_reticle_sit_on_the_upper_third() {
        for fov in [HIP_FOV, HIP_FOV + SPRINT_FOV, 37.0, 44.0, 16.0] {
            let tilt = frame_tilt(fov, RETICLE_ROW);
            assert!((reticle_row(fov, tilt) - RETICLE_ROW).abs() < 1e-4, "fov {fov}");
            let c = lens(fov, 1.6, hip_goal(1.6));
            let hz = row(c, fov, c.0 + Vec3::NEG_Z * 5000.0);
            assert!((hz.y - RETICLE_ROW).abs() < 0.002 && (hz.x - 0.5).abs() < 1e-3, "horizon {hz:?} at fov {fov}");
        }
        assert!(frame_tilt(HIP_FOV, RETICLE_ROW).to_degrees() > 8.0, "the lens really tilts down");
    }

    #[test]
    fn stand_puts_the_agent_on_a_third_with_one_head_of_headroom() {
        let c = lens(HIP_FOV, 1.6, hip_goal(1.6));
        let top = row(c, HIP_FOV, Vec3::Y * 1.80);
        let chin = row(c, HIP_FOV, Vec3::Y * 1.56);
        let spine = row(c, HIP_FOV, Vec3::Y * 1.0);
        let feet = row(c, HIP_FOV, Vec3::new(0.0, 0.0, 0.1));
        let head_rows = chin.y - top.y;
        let headroom_heads = top.y / head_rows;
        assert!(headroom_heads > 0.6 && headroom_heads < 1.6, "headroom {headroom_heads:.2} heads (top {:.3})", top.y);
        assert!((spine.x - THIRD_COL).abs() < 0.02, "spine column {:.3}", spine.x);
        assert!(feet.y < 1.0, "feet in frame: {:.3}", feet.y);
        // the agent's right shoulder stays left of the reticle column
        assert!(row(c, HIP_FOV, Vec3::new(0.22, 1.45, 0.0)).x < 0.45);
        // wave 1b lens (68 deg, level, 1.78 m) had ~3+ heads of sky: we are bigger in frame now
        assert!(c.0.y < 1.6 && c.0.y > 1.1, "lens height {:.2}", c.0.y);
    }

    #[test]
    fn crouch_framing_shows_the_bent_legs_and_feet() {
        let c = lens(HIP_FOV, 1.12, hip_goal(1.12));
        let feet = row(c, HIP_FOV, Vec3::new(0.0, 0.0, 0.15));
        let knee = row(c, HIP_FOV, Vec3::new(0.0, 0.5, -0.25));
        let top = row(c, HIP_FOV, Vec3::Y * head_top(1.12));
        assert!(feet.y < 0.9, "crouch feet row {:.3}", feet.y);
        assert!(knee.y < 0.8, "crouch knee row {:.3}", knee.y);
        assert!(top.y > 0.1, "crouch head not cut: {:.3}", top.y);
        assert!((row(c, HIP_FOV, Vec3::Y * 0.7).x - THIRD_COL).abs() < 0.03);
    }

    #[test]
    fn ads_locks_the_agent_on_a_third_and_never_crosses_the_reticle_column() {
        for name in ["", "9mm compact SMG"] {
            for grip in [0.25, 0.5, 0.9] {
                let prof = ads_profile(name, grip);
                if prof.scope {
                    continue;
                }
                for stance_h in [1.6, 1.12] {
                    let g = ads_goal(&prof, stance_h);
                    let c = lens(prof.fov, stance_h, g);
                    let sh = stance_h - 0.15;
                    let spine = row(c, prof.fov, Vec3::Y * head_top(stance_h) * 0.55);
                    // right shoulder, cheek, muzzle 0.75 m forward, support hand
                    let pts = [Vec3::new(0.22, sh, 0.0), Vec3::new(0.1, sh + 0.12, 0.0), Vec3::new(0.2, sh, -0.75), Vec3::new(0.12, sh - 0.05, -0.45)];
                    let max_x = pts.iter().map(|p| row(c, prof.fov, *p).x).fold(0.0, f32::max);
                    assert!((spine.x - THIRD_COL).abs() < 0.03, "ADS spine {:.3} ({name}/{grip})", spine.x);
                    assert!(max_x < 0.47, "ADS weapon side reaches x {max_x:.3} ({name}/{grip}, h {stance_h})");
                    assert!(c.0.x >= prof.dolly.x - 1e-3);
                    if stance_h < 1.2 {
                        let feet = row(c, prof.fov, Vec3::new(0.0, 0.0, 0.15)).y;
                        assert!(feet < 0.97, "crouch ADS feet row {feet:.3} ({name}/{grip})");
                    }
                }
            }
        }
    }

    #[test]
    fn sprint_is_wider_lower_and_closer() {
        let walk = lens(HIP_FOV, 1.6, hip_goal(1.6));
        let mut g = hip_goal(1.6);
        g.back -= 0.40;
        g.head_row -= 0.035;
        let fov = HIP_FOV + SPRINT_FOV;
        let sprint = lens(fov, 1.6, g);
        assert!(SPRINT_FOV >= 6.0 && SPRINT_FOV <= 10.0);
        assert!(sprint.0.y < walk.0.y, "sprint lens {:.2} vs walk {:.2}", sprint.0.y, walk.0.y);
        assert!(sprint.0.z < walk.0.z, "sprint closer {:.2} vs {:.2}", sprint.0.z, walk.0.z);
        assert!((row(sprint, fov, Vec3::Y).x - THIRD_COL).abs() < 0.03);
    }

    #[test]
    fn every_level_has_a_landmark_the_establishing_shot_sees() {
        for id in 0..=10u32 {
            let Some(def) = co_world::maps::level(id) else { continue };
            let rec = RECITATIF[id as usize];
            let lm = find_landmark(&def, rec.4).unwrap_or(def.end_zone);
            let mut solids = WorldSolids::default();
            for s in &def.solids {
                solids.solids.push(Solid { aabb: Aabb::from_center_half(s.center, s.size * 0.5), material: s.material, chunk: u32::MAX, alive: true, entity: None });
            }
            let sh = establishing_shot(&solids, &lm, def.player_spawn, rec.5, (def.fog_end * 0.55).min(110.0));
            let look = lm.center() + Vec3::Y * lm.half().y * 0.35;
            assert!(sees_landmark(&solids, sh.to, look, &lm), "M{id}: establishing shot end does not see the landmark {lm:?} from {:?}", sh.to);
            let q = Transform::from_translation(sh.to).looking_at(sh.look_to, Vec3::Y).rotation;
            // the aimed upper part is centred and the top of the set piece (keep, mast, basilica) is not cropped
            let c = project(sh.to, q, sh.fov, ASPECT, look).expect("landmark in front");
            assert!(c.x > 0.3 && c.x < 0.7 && c.y > 0.25 && c.y < 0.75, "M{id}: landmark on screen {c:?}");
            let top = project(sh.to, q, sh.fov, ASPECT, Vec3::new(lm.center().x, lm.max.y, lm.center().z)).expect("top in front");
            assert!(top.y > 0.0 && top.y < 0.6, "M{id}: landmark top row {:.3}", top.y);
        }
    }

    #[test]
    fn firing_bias_widens_the_lens_to_keep_the_threat_in_frame() {
        // threat 20 m ahead, 18 m to the right: outside an 52 deg (84 deg horizontal) lens
        let l = Vec3::new(18.0, 0.0, -20.0);
        let b = threat_fov_bias(l, HIP_FOV, ASPECT);
        assert!(b > 0.0 && b <= 10.0, "bias {b}");
        let c = (Vec3::ZERO, Quat::IDENTITY);
        assert!(project(c.0, c.1, HIP_FOV, ASPECT, l).unwrap().x > 0.93);
        assert!(project(c.0, c.1, HIP_FOV + b, ASPECT, l).unwrap().x < project(c.0, c.1, HIP_FOV, ASPECT, l).unwrap().x);
        assert_eq!(threat_fov_bias(Vec3::new(1.0, 0.0, -20.0), HIP_FOV, ASPECT), 0.0, "centred threat: no bias");
        assert_eq!(threat_fov_bias(Vec3::new(1.0, 0.0, 5.0), HIP_FOV, ASPECT), 0.0, "behind: no bias");
    }
}
