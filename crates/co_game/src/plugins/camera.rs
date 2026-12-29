//! CAMERA lane (wave 1b, Cinematographer). Intelligent over-the-shoulder rig.
//!
//! Frame budget: ONE broadphase pass over `WorldSolids` (solids near the pivot go
//! into a reused Vec), then ~20 short rays against that small list.
//! * Look: rotation = THIS frame's `AimState` yaw/pitch (CoSet::Camera runs after
//!   Movement/Combat) -> 0 frames of added look latency (probe in CoSet::Hud).
//! * Position: smoothed pivot follow; the lag grows a little while sprinting.
//! * Collision: 5-ray whisker fan + "never inside a solid" push-out.
//! * Auto shoulder swap when the near shoulder is blocked; a manual swap (middle mouse / B) wins 4 s.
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

mod arm;
mod judge;
mod sight;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CamDirector>()
            .add_plugins(MaterialPlugin::<arm::LineMat>::default())
            .add_systems(Startup, (spawn_camera, arm::warm))
            .add_systems(Last, arm::cool)
            .add_systems(Update, (follow, arm::outline, fade_player, intro_ui, test_cam).chain().in_set(CoSet::Camera))
            .init_resource::<judge::Drawns>()
            .add_systems(Update, (camera_probe, judge::collect, judge::judge).chain().in_set(CoSet::Hud));
    }
}

/// MOTION7 QA hook `CO_MOTION7_CAM=<player|bot|down>:<deg>[:<dist m>[:<height m>]]`: a camera that travels with one body, for the
/// side (90) and front (180) captures of moving poses. `deg` is measured from straight behind his aim, + = toward his right;
/// `bot` = the bot nearest the agent when the hook starts; `down` = the same until a guard loses his feet, then him. It frames the pelvis, also of a ragdoll.
#[allow(clippy::type_complexity)]
fn test_cam(
    mut cfg: Local<Option<Option<(bool, f32, f32, f32)>>>,
    mut who: Local<Option<(Entity, f32)>>,
    mut smooth: Local<Option<Vec3>>,
    actors: Query<(Entity, &Transform, &AimState, &PoseC, Has<Player>), Without<MainCamera>>,
    falls: Query<(Entity, &super::animation::MotionC), With<Bot>>,
    mut cam: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
    mut found: Local<bool>,
) {
    let cfg = cfg.get_or_insert_with(|| {
        let v = std::env::var("CO_MOTION7_CAM").ok()?;
        let mut it = v.split(':');
        let word = it.next()?;
        let bot = word != "player";
        *found = word != "down";
        let mut n = it.map(|x| x.parse::<f32>().ok());
        Some((bot, n.next()??, n.next().flatten().unwrap_or(3.4), n.next().flatten().unwrap_or(1.0)))
    });
    let Some((bot, deg, dist, h)) = *cfg else { return };
    if who.is_none() {
        let me = actors.iter().find(|a| a.4).map(|a| a.1.translation);
        *who = if bot {
            me.and_then(|m| actors.iter().filter(|a| !a.4).min_by(|a, b| a.1.translation.distance(m).total_cmp(&b.1.translation.distance(m))))
        } else {
            actors.iter().find(|a| a.4)
        }
        .map(|a| (a.0, a.2.yaw));
    }
    if let (false, Some(e)) = (*found, falls.iter().find(|f| f.1.fall.is_some()).map(|f| f.0)) {
        *found = true;
        *who = actors.get(e).ok().map(|a| (a.0, a.2.yaw));
    }
    let Some((e, yaw0)) = *who else { return };
    let (Ok((_, tf, aim, pose, _)), Ok((mut ct, mut pr))) = (actors.get(e), cam.single_mut()) else { return };
    // A loose body keeps the view it had on his feet.
    let yaw = if pose.ragdoll || bot { yaw0 } else { aim.yaw };
    let at = if pose.ragdoll { pose.pose.get(co_body::Joint::Pelvis).with_y(tf.translation.y) } else { tf.translation } + Vec3::Y * h;
    let at = smooth.map_or(at, |s| if s.distance(at) > 3.0 { at } else { s.lerp(at, 0.35) });
    *smooth = Some(at);
    let a = yaw + deg.to_radians();
    ct.translation = at + Vec3::new(a.sin(), 0.08, a.cos()) * dist;
    ct.look_at(at, Vec3::Y);
    if let Projection::Perspective(p) = pr.as_mut() {
        p.fov = 42f32.to_radians();
    }
}

/// Hip VERTICAL field of view (Bevy's `fov` is vertical): 52 deg = 84 deg horizontal at 16:9.
/// (Wave 1b used 68 deg vertical = 101 deg horizontal: the agent read small, with 2-3 heads of sky.)
pub const HIP_FOV: f32 = 52.0;
/// Screen row (fraction from the top) where the aim direction / level horizon lands: the upper third.
pub const RETICLE_ROW: f32 = 1.0 / 3.0;
/// Screen column (fraction from the near edge) of the agent's spine: the outer third.
pub const THIRD_COL: f32 = 1.0 / 3.0;
/// Sprint: + FOV (deg), closer, lower, bob. H4: the kick is the ONLY FOV change while sprinting (no threat bias), 6-8 deg.
pub const SPRINT_FOV: f32 = 7.0;
/// H4 look-up recomposition: past `LOOKUP_PITCH` (rad, aim pitch up) the down-tilt of the framing turns into this
/// up-tilt (rad): the lens pitches past the aim, the agent drops to the bottom of the frame and the sky opens.
pub const LOOKUP_PITCH: (f32, f32) = (0.05, 0.30);
pub const LOOKUP_TILT: f32 = -0.07;
/// Share of the aim pitch the lens orbit follows at a full look-up (the rest keeps the lens off the floor).
pub const LOOKUP_ORBIT: f32 = 0.8;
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
/// M11 robot (CHAR5 model, feet at its transform): framed centre and top heights (m).
pub const BOSS_TOP_H: f32 = co_body::robot::ROBOT_HEIGHT + 0.15;
pub const BOSS_CENTRE_H: f32 = co_body::robot::ROBOT_HEIGHT * 0.55;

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
    /// Extra lateral offset (m) the reticle keep-out adds while the agent's own sleeve/weapon nears the reticle box.
    pub keepout: f32,
    /// 0..1 fade of the agent when the lens is pushed in against the body (`camera_player_fade`).
    pub fade: f32,
    /// Extra lens height (m) when a wall pushes the lens in against the agent (crane over the shoulder).
    pub crane: f32,
    /// Extra FOV (deg) while a wall pulls the lens in: keeps the agent's framed size.
    pub fov_pull: f32,
    /// H4: lens offset (m, world) that reveals a threat the agent sees but cover hides from the lens.
    pub reveal: Vec3,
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
            keepout: 0.0,
            fade: 0.0,
            crane: 0.0,
            fov_pull: 0.0,
            reveal: Vec3::ZERO,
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
    /// H4 (CAMERA4): screen row of the FEET. With `head_row` it fixes the agent's share of the frame height
    /// (jury V3 J26: 45-55 %, was 60-83 %); the solver picks the lens distance that gives it.
    pub feet_row: f32,
    /// 0..1 weight of the feet-row (height share) solve vs the fixed `back` distance (prone keeps `back`).
    pub span_w: f32,
}

impl FrameGoal {
    pub fn lerp(self, o: FrameGoal, t: f32) -> FrameGoal {
        let l = |a: f32, b: f32| a + (b - a) * t;
        FrameGoal { back: l(self.back, o.back), head_row: l(self.head_row, o.head_row), min_x: l(self.min_x, o.min_x), feet_row: l(self.feet_row, o.feet_row), span_w: l(self.span_w, o.span_w) }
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
    /// The agent's hit capsules (+ the held weapon) this frame, reused buffer.
    caps: Vec<co_core::Capsule>,
    /// Gameplay frames measured / with any agent pixel in the reticle box / worst box share (G7 closure).
    ret_frames: u32,
    ret_hit_frames: u32,
    ret_max: f32,
    /// Widest the agent got on screen (share of the width) and the closest the lens got to the body (m).
    width_max: f32,
    near_min: f32,
    trace_env: bool,
    /// H4: shoulder swaps by reason (manual / blocked / return once clear) and the last effective side.
    swaps: [u32; 3],
    /// H4: own BodyHits this frame / running hits taken and hits taken with no enemy in the shot.
    hit_now: bool,
    hits: u32,
    hits_offscreen: u32,
    /// H4: gameplay frames, frames with an enemy in the shot, agent height share histogram (< 0.45 / in / > 0.55).
    shot_frames: u32,
    shot_threat_frames: u32,
    engage_frames: u32,
    engage_in_shot_frames: u32,
    height_bins: [u32; 3],
    /// H4: chest of the nearest threat the agent's eye sees (in front of the aim) that the lens did NOT see last frame.
    hidden_threat: Option<Vec3>,
    /// C2 (CAMERA5): shoulder decision state, eased crossing (from, to, seconds in; >= SWAP_S = idle), swap clock
    /// stamps (sim s) for the per-second rate, swaps per `SwapWhy`, kill switch `CO_CAMERA5_OFF=1`.
    brain: ShoulderBrain,
    swap_from: f32,
    swap_to: f32,
    swap_t: f32,
    clock: f32,
    swap_times: Vec<f32>,
    swaps_by: [u32; 6],
    c5_off: bool,
    /// QA hooks: `CO_CAMERA5_TEST_SWAP=t1,t2,..` (sim s: injected manual presses), `CO_CAMERA5_TEST_KICK=<period s>`,
    /// `CO_CAMERA5_TEST_IMPACT=<period s>` (camera beats without MOTION6/FX6 events).
    test_swaps: Vec<f32>,
    /// QA: `CO_CAMERA5_RULES=cover,corner,target` keeps only the listed soft rules (wall + home always run).
    rule_cover: bool,
    rule_corner: bool,
    rule_target: bool,
    test_kick: f32,
    test_impact: f32,
    /// C1 kick punch (s since, push dir, strength) and E2 impact pulse (s since, strength, length) on REAL time.
    kick_t: f32,
    kick_dir: Vec3,
    kick_str: f32,
    kicks: u32,
    impact_t: f32,
    impact_str: f32,
    impacts: u32,
    /// Lens translation frozen at the impact moment (the hit-stop freeze).
    impact_hold: Option<Vec3>,
    /// M11 boss framing: gameplay frames with a live robot in front within 60 m / with its centre + top in frame.
    boss_frames: u32,
    boss_in_frame: u32,
    /// Swap transitions: frames measured, frames with the lens inside a solid, closest lens-to-solid gap (m).
    swap_frames: u32,
    swap_inside: u32,
    swap_gap_min: f32,
    /// C2 target rule: the threat point (chest/head; M11: the robot) the agent's eye sees, from last frame.
    eye_threat: Option<Vec3>,
    /// M11: 0..1 share of the look-up recomposition the robot's height asks for (smoothed).
    boss_up: f32,
    /// Wave 8 C1.
    arm8: arm::Arm8,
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
            caps: Vec::with_capacity(48),
            ret_frames: 0,
            ret_hit_frames: 0,
            ret_max: 0.0,
            width_max: 0.0,
            near_min: f32::MAX,
            trace_env: std::env::var("CO_CAMERA_TRACE").map(|v| v == "1").unwrap_or(false),
            swaps: [0; 3],
            hit_now: false,
            hits: 0,
            hits_offscreen: 0,
            shot_frames: 0,
            shot_threat_frames: 0,
            engage_frames: 0,
            engage_in_shot_frames: 0,
            height_bins: [0; 3],
            hidden_threat: None,
            brain: ShoulderBrain::new(1.0),
            swap_from: 1.0,
            swap_to: 1.0,
            swap_t: SWAP_S,
            clock: 0.0,
            swap_times: Vec::new(),
            swaps_by: [0; 6],
            c5_off: std::env::var("CO_CAMERA5_OFF").map(|v| v == "1").unwrap_or(false),
            test_swaps: std::env::var("CO_CAMERA5_TEST_SWAP").map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect()).unwrap_or_default(),
            rule_cover: std::env::var("CO_CAMERA5_RULES").map_or(true, |v| v.contains("cover")),
            rule_corner: std::env::var("CO_CAMERA5_RULES").map_or(true, |v| v.contains("corner")),
            rule_target: std::env::var("CO_CAMERA5_RULES").map_or(true, |v| v.contains("target")),
            test_kick: std::env::var("CO_CAMERA5_TEST_KICK").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            test_impact: std::env::var("CO_CAMERA5_TEST_IMPACT").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            kick_t: 99.0,
            kick_dir: Vec3::ZERO,
            kick_str: 0.0,
            kicks: 0,
            impact_t: 99.0,
            impact_str: 0.0,
            impacts: 0,
            impact_hold: None,
            boss_frames: 0,
            boss_in_frame: 0,
            swap_frames: 0,
            swap_inside: 0,
            swap_gap_min: f32::MAX,
            eye_threat: None,
            boss_up: 0.0,
            arm8: arm::Arm8::new(),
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

// ---------------------------------------------------------------- C2 shoulder swap (CAMERA5, wave 5)

/// C2: eased shoulder crossing time (s).
pub const SWAP_S: f32 = 0.25;

/// Why the camera chose its shoulder (finer than the contract's `ShoulderReason`; telemetry `camera_shoulder_reason`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SwapWhy {
    /// Home side / returned home once clear.
    #[default]
    Home = 0,
    Manual = 1,
    /// A wall / solid close on the aim side blocks the lens.
    Wall = 2,
    /// Hugging cover: the edge (peek side) is on the other shoulder.
    CoverEdge = 3,
    /// A corner / opening ahead on the other side.
    Corner = 4,
    /// The threat is only visible from the other shoulder.
    Target = 5,
}

impl SwapWhy {
    pub fn contract(self) -> ShoulderReason {
        match self {
            SwapWhy::Home => ShoulderReason::Default,
            SwapWhy::Manual => ShoulderReason::Manual,
            SwapWhy::Wall | SwapWhy::Target => ShoulderReason::Wall,
            SwapWhy::CoverEdge | SwapWhy::Corner => ShoulderReason::CoverEdge,
        }
    }
    /// (dwell s the wish must hold, minimum s since the previous swap): the hysteresis that stops flicker.
    pub fn timing(self) -> (f32, f32) {
        match self {
            SwapWhy::Manual => (0.0, 0.0),
            // every automatic swap waits > 1 s after the previous one: at most ONE auto swap per second (a wall
            // meanwhile only pulls the lens in + widens it, never a cut)
            SwapWhy::Wall => (0.10, 1.05),
            SwapWhy::CoverEdge => (0.25, 1.05),
            SwapWhy::Target => (0.30, 1.05),
            SwapWhy::Corner => (0.35, 1.05),
            SwapWhy::Home => (0.60, 1.50),
        }
    }
}

/// What the camera senses this frame, per shoulder (`cur` = the side it is on, `oth` = the other one).
#[derive(Clone, Copy, Debug, Default)]
pub struct SwapSense {
    /// Whisker-allowed lens distance (m) on the current / other shoulder, and the wanted distance.
    pub a_cur: f32,
    pub a_oth: f32,
    pub want_len: f32,
    /// Sideways ray from the head clears the shoulder offset (no wall right against that shoulder).
    pub lat_cur: bool,
    pub lat_oth: bool,
    /// Side (+1 right / -1 left) of a cover edge the agent hugs, of a corner opening ahead, of the only shoulder the
    /// threat is visible from.
    pub cover_edge: Option<f32>,
    pub corner: Option<f32>,
    pub target: Option<f32>,
    pub manual: bool,
}

/// C2 decision state (pure: unit-tested without Bevy).
#[derive(Clone, Debug)]
pub struct ShoulderBrain {
    /// Target side (+1 right / -1 left) and the home side (set by the manual key).
    pub side: f32,
    pub home: f32,
    pub why: SwapWhy,
    pub manual_hold: f32,
    pub since_swap: f32,
    wish: Option<(f32, SwapWhy)>,
    wish_t: f32,
    /// Seconds since a rule (cover edge / corner / target) last held the current side: home waits for HOLD_MEMORY_S.
    free_t: f32,
}

/// A side a rule chose stays chosen this long after the rule's sense drops out (edge/target probes flicker at the
/// threshold: without it the camera ping-ponged CoverEdge <-> Home at ~1 Hz while crouched at a wall end).
pub const HOLD_MEMORY_S: f32 = 1.5;

impl ShoulderBrain {
    pub fn new(side: f32) -> Self {
        let s = if side < 0.0 { -1.0 } else { 1.0 };
        Self { side: s, home: s, why: SwapWhy::Home, manual_hold: 0.0, since_swap: 99.0, wish: None, wish_t: 0.0, free_t: 99.0 }
    }

    /// One frame. Returns the reason when the target side flipped this frame.
    pub fn step(&mut self, s: &SwapSense, dt: f32) -> Option<SwapWhy> {
        self.since_swap += dt;
        self.manual_hold = (self.manual_hold - dt).max(0.0);
        if s.manual {
            self.side = -self.side;
            self.home = self.side;
            self.manual_hold = MANUAL_HOLD_S;
            return Some(self.flip_to(self.side, SwapWhy::Manual));
        }
        if self.manual_hold > 0.0 {
            self.wish = None;
            return None;
        }
        let (side, oth) = (self.side, -self.side);
        // the other lens fits (no wall pulls it in, no wall right against that shoulder)
        let fits_oth = s.a_oth >= 0.8 * s.want_len && s.lat_oth;
        let wall = should_swap(s.a_cur, s.a_oth, s.want_len) || (!s.lat_cur && s.lat_oth && s.a_oth >= s.a_cur - 0.05);
        // a rule still holding the current side keeps it (no return-home tug of war)
        let holds_cur = s.cover_edge == Some(side) || s.target == Some(side) || s.corner == Some(side);
        self.free_t = if holds_cur { 0.0 } else { self.free_t + dt };
        let wish = if wall {
            Some((oth, SwapWhy::Wall))
        } else if s.target == Some(oth) && fits_oth {
            Some((oth, SwapWhy::Target))
        } else if s.cover_edge == Some(oth) && fits_oth && s.target != Some(side) {
            Some((oth, SwapWhy::CoverEdge))
        } else if s.corner == Some(oth) && fits_oth && s.target != Some(side) && s.cover_edge != Some(side) {
            Some((oth, SwapWhy::Corner))
        } else if side != self.home && self.free_t >= HOLD_MEMORY_S && s.a_oth >= 0.92 * s.want_len && s.lat_oth {
            Some((oth, SwapWhy::Home))
        } else {
            None
        };
        match wish {
            Some(w) if self.wish == Some(w) => self.wish_t += dt,
            Some(w) => {
                self.wish = Some(w);
                self.wish_t = dt;
            }
            None => {
                self.wish = None;
                self.wish_t = 0.0;
            }
        }
        let (to, why) = self.wish?;
        let (dwell, lock) = why.timing();
        if self.wish_t >= dwell && self.since_swap >= lock {
            return Some(self.flip_to(to, why));
        }
        None
    }

    fn flip_to(&mut self, to: f32, why: SwapWhy) -> SwapWhy {
        self.side = to;
        self.why = why;
        self.since_swap = 0.0;
        self.wish = None;
        self.wish_t = 0.0;
        // the rule that chose this side holds it (memory) right away
        self.free_t = if matches!(why, SwapWhy::CoverEdge | SwapWhy::Corner | SwapWhy::Target) { 0.0 } else { 99.0 };
        why
    }
}

/// Eased 0.25 s crossing between shoulders: value at `t` s into a swap that started at `from` toward `to`.
pub fn swap_ease(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * smoothstep(0.0, 1.0, t / SWAP_S)
}

/// Swaps inside any sliding 1 s window (times in s, ascending).
pub fn max_per_second(times: &[f32]) -> u32 {
    let mut best = 0;
    let mut j = 0;
    for i in 0..times.len() {
        while times[i] - times[j] > 1.0 {
            j += 1;
        }
        best = best.max((i - j + 1) as u32);
    }
    best
}

/// M11 boss framing: extra vertical FOV (deg, 0..14) that brings the robot's centre and top (lens-local) inside the
/// frame (86 % of the half width, 80 % of the half height).
pub fn boss_fov_bias(centre_l: Vec3, top_l: Vec3, base_fov: f32, aspect: f32) -> f32 {
    let mut need: f32 = 0.0;
    for l in [centre_l, top_l] {
        if l.z > -0.5 {
            continue;
        }
        let d = -l.z;
        let hx = 2.0 * ((l.x.abs() / d) / (0.86 * aspect)).atan().to_degrees();
        let vy = 2.0 * ((l.y.abs() / d) / 0.80).atan().to_degrees();
        need = need.max(hx).max(vy);
    }
    (need - base_fov).clamp(0.0, 14.0)
}

/// C1/E2 camera beats: kick punch envelope (0..1, 0.22 s: fast in, eased out) and impact pulse (0..1).
pub fn punch_env(t: f32, len: f32) -> f32 {
    if t < 0.0 || t >= len {
        return 0.0;
    }
    let u = t / len;
    if u < 0.2 { u / 0.2 } else { 1.0 - smoothstep(0.2, 1.0, u) }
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
/// H4 (CAMERA4): stand/crouch frame the agent at ~50 % of the frame height, head near the upper-third line
/// (jury V3 J26 #1: 60-83 % hid the alley and the threat); prone keeps a fixed 2.2 m.
pub fn hip_goal(pivot_h: f32) -> FrameGoal {
    let stand = FrameGoal { back: 2.3, head_row: 0.28, min_x: 0.45, feet_row: 0.78, span_w: 1.0 };
    // crouch: the trailing foot/knee sits ~0.4 m nearer the lens than the pivot and draws ~0.05 lower than the feet row
    // (capsule measure on qa_w4_reel J5/J6: 0.55-0.61 with feet_row 0.79) -> aim the feet row higher
    let crouch = FrameGoal { back: 2.35, head_row: 0.31, min_x: 0.45, feet_row: 0.76, span_w: 1.0 };
    let prone = FrameGoal { back: 2.2, head_row: 0.40, min_x: 0.40, feet_row: 0.0, span_w: 0.0 };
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
    // H4: aiming grows the agent a little (~54 % of the height, hip ~50 %) while the narrower lens tightens on the target
    FrameGoal {
        back: prof.dolly.z.max(prof.dolly.z + (2.9 - prof.dolly.z) * cw),
        head_row: hip.head_row - 0.015,
        min_x: prof.dolly.x,
        feet_row: hip.feet_row + 0.01,
        span_w: hip.span_w,
    }
}

/// Lens distance range (m) the height-share solve may pick.
pub const SPAN_Z: (f32, f32) = (1.6, 5.2);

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
    if g.span_w > 0.0 && g.feet_row > g.head_row {
        // feet ray atan(q) below the axis -> atan(q) + tilt below the horizontal: (head_h - z m) / z = n
        let q = (2.0 * g.feet_row - 1.0) * t;
        let n = (q.atan() + tilt).tan();
        let zs = if n + m > 1e-3 { (head_h / (n + m)).clamp(SPAN_Z.0, SPAN_Z.1) } else { SPAN_Z.1 };
        z += (zs - z) * g.span_w.clamp(0.0, 1.0);
    }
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

/// G7 reticle keep-out box: a SQUARE (in pixels) centred on the reticle, side = this fraction of the viewport width.
/// Closure: no ray through it may hit the agent's own hit capsules (sleeve, shoulder, weapon).
pub const RETICLE_BOX: f32 = 0.06;
/// Lens-to-body distance (m, to the nearest capsule surface) where the agent starts to fade / is fully faded
/// (`camera_player_fade`, read by the rig owner to dither or hide the agent's meshes).
pub const FADE_START: f32 = 0.85;
pub const FADE_FULL: f32 = 0.40;

/// World direction of the lens ray through screen point `s` (fractions from the top-left).
pub fn screen_ray(rot: Quat, v_fov_deg: f32, aspect: f32, s: Vec2) -> Vec3 {
    let t = (v_fov_deg.to_radians() * 0.5).tan();
    (rot * Vec3::new((s.x - 0.5) * 2.0 * t * aspect, (0.5 - s.y) * 2.0 * t, -1.0)).normalize()
}

/// Screen bounds (min, max as fractions) of a capsule, None when an end is behind the lens (caller tests it anyway).
fn capsule_bounds(cam: Vec3, rot: Quat, v_fov_deg: f32, aspect: f32, c: &co_core::Capsule) -> Option<(Vec2, Vec2)> {
    let t = (v_fov_deg.to_radians() * 0.5).tan();
    let inv = rot.inverse();
    let mut lo = Vec2::splat(f32::MAX);
    let mut hi = Vec2::splat(f32::MIN);
    for p in [c.a, c.b] {
        let l = inv * (p - cam);
        let d = -l.z;
        if d < c.radius + 0.02 {
            return None;
        }
        let s = Vec2::new(0.5 + 0.5 * l.x / (d * t * aspect), 0.5 - 0.5 * l.y / (d * t));
        let r = Vec2::new(0.5 * c.radius / (d * t * aspect), 0.5 * c.radius / (d * t)) * 1.15;
        lo = lo.min(s - r);
        hi = hi.max(s + r);
    }
    Some((lo, hi))
}

/// Share (0..1) of a square screen box (side = `side` x viewport width, centred on `c`) covered by the capsules:
/// an n x n grid of lens rays, each tested against every capsule whose projected bounds touch the box.
pub fn box_cover(cam: Vec3, rot: Quat, v_fov_deg: f32, aspect: f32, c: Vec2, side: f32, caps: &[co_core::Capsule], n: usize) -> f32 {
    let half = Vec2::new(side * 0.5, side * 0.5 * aspect);
    let (blo, bhi) = (c - half, c + half);
    let mut live: [usize; 48] = [0; 48];
    let mut k = 0;
    for (i, cp) in caps.iter().enumerate() {
        let touch = match capsule_bounds(cam, rot, v_fov_deg, aspect, cp) {
            Some((lo, hi)) => hi.x >= blo.x && lo.x <= bhi.x && hi.y >= blo.y && lo.y <= bhi.y,
            None => cp.closest_on_segment(cam).distance(cam) < 3.0,
        };
        if touch && k < live.len() {
            live[k] = i;
            k += 1;
        }
    }
    if k == 0 || n == 0 {
        return 0.0;
    }
    let mut hits = 0;
    for j in 0..n {
        for i in 0..n {
            let s = blo + (bhi - blo) * Vec2::new((i as f32 + 0.5) / n as f32, (j as f32 + 0.5) / n as f32);
            let ray = Ray::new(cam, screen_ray(rot, v_fov_deg, aspect, s));
            if live[..k].iter().any(|&ci| caps[ci].ray(&ray, 50.0).is_some_and(|h| h.t_exit > 0.0)) {
                hits += 1;
            }
        }
    }
    hits as f32 / (n * n) as f32
}

/// Body on screen: (left edge, right edge, width as a share of the viewport width, nearest capsule surface in m).
/// Only what is really in the frame counts: capsules are clipped to the lens' near side and to the frame rows.
pub fn body_extent(cam: Vec3, rot: Quat, v_fov_deg: f32, aspect: f32, caps: &[co_core::Capsule]) -> (f32, f32, f32, f32) {
    let (lo, hi, near) = body_box(cam, rot, v_fov_deg, aspect, caps);
    if lo.x > hi.x {
        return (0.0, 0.0, 0.0, near);
    }
    let (l, h) = (lo.x.clamp(0.0, 1.0), hi.x.clamp(0.0, 1.0));
    (l, h, (h - l).max(0.0), near)
}

/// H4: the agent's share of the frame HEIGHT (rows the body really covers, clipped to the frame) + its top and
/// bottom rows (unclipped: > 1 = feet below the frame). (0, -1, -1) when nothing is in the frame.
pub fn body_height(cam: Vec3, rot: Quat, v_fov_deg: f32, aspect: f32, caps: &[co_core::Capsule]) -> (f32, f32, f32) {
    let (lo, hi, _) = body_box(cam, rot, v_fov_deg, aspect, caps);
    if lo.y > hi.y {
        return (0.0, -1.0, -1.0);
    }
    ((hi.y.min(1.0) - lo.y.max(0.0)).max(0.0), lo.y, hi.y)
}

/// Screen box of the capsules really in the frame: (min, max as fractions from the top-left, nearest surface m).
/// min > max when no capsule reaches the frame.
pub fn body_box(cam: Vec3, rot: Quat, v_fov_deg: f32, aspect: f32, caps: &[co_core::Capsule]) -> (Vec2, Vec2, f32) {
    let t = (v_fov_deg.to_radians() * 0.5).tan();
    let inv = rot.inverse();
    let mut lo = Vec2::splat(f32::MAX);
    let mut hi = Vec2::splat(f32::MIN);
    let mut near = f32::MAX;
    for c in caps {
        near = near.min(c.closest_on_segment(cam).distance(cam) - c.radius);
        let (mut la, mut lb) = (inv * (c.a - cam), inv * (c.b - cam));
        // clip the core segment to depth >= 0.05 m in front of the lens
        let dmin = 0.05;
        let (da, db) = (-la.z, -lb.z);
        if da < dmin && db < dmin {
            continue;
        }
        if da < dmin {
            la = la + (lb - la) * ((dmin - da) / (db - da));
        } else if db < dmin {
            lb = lb + (la - lb) * ((dmin - db) / (da - db));
        }
        let mut slo = Vec2::splat(f32::MAX);
        let mut shi = Vec2::splat(f32::MIN);
        for l in [la, lb] {
            let d = -l.z;
            let s = Vec2::new(0.5 + 0.5 * l.x / (d * t * aspect), 0.5 - 0.5 * l.y / (d * t));
            let r = Vec2::new(0.5 * c.radius / (d * t * aspect), 0.5 * c.radius / (d * t));
            slo = slo.min(s - r);
            shi = shi.max(s + r);
        }
        if shi.x < 0.0 || slo.x > 1.0 || shi.y < 0.0 || slo.y > 1.0 {
            continue; // entirely outside the frame (below the bottom edge, beside it...)
        }
        lo = lo.min(slo);
        hi = hi.max(shi);
    }
    (lo, hi, near.max(0.0))
}

/// Fade of the agent for a lens-to-body distance (0 = opaque, 1 = gone).
pub fn player_fade(near_m: f32) -> f32 {
    smoothstep(FADE_START, FADE_FULL, near_m)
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
fn gather_doors(near: &mut Vec<Aabb>, doors: &arm::DoorQ, c: Vec3, r: f32, old: bool) {
    for (_, ic, gt, bb, leaf) in doors {
        if ic.kind != co_world::InteractiveKind::Door || ic.hp <= 0.0 || !(old || arm::shut(ic, leaf)) {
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
    /// Framing tilt (rad) of the gameplay lens (CAMERA5: the beat zoom re-derives the reticle row from it).
    tilt: f32,
    horizon_y: f32,
    head_row: f32,
    body_col: f32,
    feet_row: f32,
    measured: bool,
    ret_cover: f32,
    width: f32,
    width_raw: f32,
    near_m: f32,
    /// HUD reticle point (fractions) + visibility: the aim point through whatever lens is live.
    reticle: Option<Vec2>,
    /// H4: agent height share of the frame + top/bottom rows (capsules), enemies in the shot.
    height: f32,
    top_row: f32,
    bot_row: f32,
    bots_in_shot: u32,
    threat_in_shot: bool,
    threat_in_shot_m: f32,
    /// A live bot within 45 m has line of sight to the agent's eye (any direction): "there is a threat to frame".
    engageable: bool,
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
    ctx: (Res<MissionStatus>, Res<LevelInfo>, Res<crate::cli::Args>, Res<SettingsView>, ResMut<ShoulderSide>, Res<Enclosure>, Res<judge::Drawns>, Option<Res<super::bots::AiWorld>>),
    mut events: (EventReader<SimEvent>, EventReader<KickHit>, EventReader<ImpactFrame>, EventReader<Explosion>),
    mut tel: ResMut<Telemetry>,
    mut director: ResMut<CamDirector>,
    player: Query<(&Transform, &AimState, &Kinematics, Option<&Health>, Option<&Actor>, Option<&LoadoutView>, Option<&WeaponGrip>, Option<&ProportionsC>, Option<&HitboxSet>), (With<Player>, Without<MainCamera>)>,
    actors: Query<(&Actor, &Transform), Without<MainCamera>>,
    mut cam: Query<(&mut Transform, &mut Projection, &mut CamRig), With<MainCamera>>,
    doors: arm::DoorQ,
    scene: (Query<&Window, With<bevy::window::PrimaryWindow>>, Query<(&Transform, &Health, Option<&HitboxSet>), (With<Bot>, Without<MainCamera>)>, Query<(&GlobalTransform, &RobotState)>, Query<(&Transform, &Health, &Awareness), (With<Bot>, Without<MainCamera>)>),
) {
    let t0 = Instant::now();
    let (time, real) = clocks;
    let (status, level, args, settings, mut shoulder, room, drawn, ai) = ctx;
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
    for e in events.0.read() {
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
                dir.hit_now = true;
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

    // --- C1 kick punch / E2 impact pulse / explosion trauma (CAMERA5; REAL time so they play through FX6's hit-stop)
    dir.clock += dt;
    dir.kick_t += rdt;
    dir.impact_t += rdt;
    {
        let ppos = pl.map(|p| p.0.translation);
        let (kicks, impacts, blasts) = (&mut events.1, &mut events.2, &mut events.3);
        let c5 = !dir.c5_off;
        for k in kicks.read() {
            if c5 && Some(k.by) == my_id {
                dir.kick_t = 0.0;
                dir.kick_dir = Vec3::new(k.dir.x, 0.0, k.dir.z).normalize_or_zero();
                dir.kick_str = if matches!(k.target, KickTarget::Nothing) { 0.35 } else { (k.impulse / 250.0).clamp(0.5, 1.0) };
                dir.kicks += 1;
            }
        }
        for im in impacts.read() {
            if c5 {
                dir.impact_t = 0.0;
                dir.impact_str = im.strength.clamp(0.0, 1.0);
                dir.impact_hold = None;
                dir.impacts += 1;
            }
        }
        for b in blasts.read() {
            if let (true, Some(pp)) = (c5, ppos) {
                let reach = (b.radius * 4.0).max(6.0);
                let d = (pp + Vec3::Y).distance(b.pos);
                if d < reach {
                    let w = 1.0 - d / reach;
                    dir.hit_heat = dir.hit_heat.max(0.9 * w);
                    dir.punch += (pp + Vec3::Y - b.pos).normalize_or_zero() * 0.12 * w;
                }
            }
        }
        // QA hooks: periodic synthetic beats (same code path as the events)
        let tick = |p: f32, c: f32, d: f32| p > 0.0 && (c / p).floor() > ((c - d) / p).floor();
        if c5 && tick(dir.test_kick, dir.clock, dt) {
            dir.kick_t = 0.0;
            dir.kick_dir = Vec3::ZERO;
            dir.kick_str = 1.0;
            dir.kicks += 1;
        }
        if c5 && tick(dir.test_impact, dir.clock, dt) {
            dir.impact_t = 0.0;
            dir.impact_str = 1.0;
            dir.impact_hold = None;
            dir.impacts += 1;
        }
    }
    let kick_env = punch_env(dir.kick_t, 0.22) * dir.kick_str;
    let impact_len = 0.16 + 0.10 * dir.impact_str;
    let impact_env = punch_env(dir.impact_t, impact_len) * dir.impact_str;
    let impact_freeze = dir.impact_t < 0.05 + 0.05 * dir.impact_str;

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

    let look = sight::Look { solids: &solids, ai: ai.as_deref(), now: time.elapsed_secs(), off: w8_off("C2") };
    let mut near = std::mem::take(&mut dir.near);
    dir.arm8.before_him.clear();
    let mut out = FrameOut { gain, ..default() };
    'frame: {
        // --- scripted harness camera wins over everything
        if let Some(shot) = &over.0 {
            *ctf = Transform::from_translation(shot.pos).looking_at(shot.look_at, Vec3::Y);
            rig.fov = shot.fov_deg;
            out.mode = 1.0;
            // G7: a scripted lens (front beauty shot, cut-in) does not look down the agent's aim: the HUD reticle must
            // sit where the agent's aim really lands, or vanish (it was drawn on the agent's own sleeve, J16 grip_front_2)
            if let Some((ptf, aim, ..)) = pl {
                let tgt = ptf.translation + Vec3::Y * 1.55 + aim_dir(aim.yaw, aim.pitch) * 40.0;
                out.reticle = project(ctf.translation, ctf.rotation, rig.fov, aspect, tgt).filter(|p| p.x > 0.03 && p.x < 0.97 && p.y > 0.03 && p.y < 0.97);
            }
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
                    let bots: Vec<Vec3> = scene.1.iter().filter(|(_, h, _)| h.alive).map(|(t, _, _)| t.translation).collect();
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
                    // panel-to-panel change of the lens (deg between end look directions, m between end positions)
                    for (k, (x, y)) in [(&it.shots[0], &it.shots[1]), (&it.shots[1], &it.shots[2])].into_iter().enumerate() {
                        let (dx, dy) = ((x.look_to - x.to).normalize_or(Vec3::NEG_Z), (y.look_to - y.to).normalize_or(Vec3::NEG_Z));
                        tel.set(if k == 0 { "camera_intro_turn_12_deg" } else { "camera_intro_turn_23_deg" }, dx.angle_between(dy).to_degrees() as f64);
                        tel.set(if k == 0 { "camera_intro_move_12_m" } else { "camera_intro_move_23_m" }, x.to.distance(y.to) as f64);
                    }
                    tel.set("camera_intro_set_piece", if !SHOT2_KEYS[(level.mission_id as usize).min(10)].is_empty() && it.threat.is_none() { 1.0 } else { 0.0 });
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
                    let live = scene.1.iter().filter(|(_, h, _)| h.alive).map(|(t, _, _)| t.translation).min_by(|a, b| a.distance(t0).total_cmp(&b.distance(t0)));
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
            dir.brain = ShoulderBrain::new(dir.side);
            dir.swap_from = dir.side;
            dir.swap_to = dir.side;
            dir.swap_t = SWAP_S;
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

        // --- manual swap: PlayerIntent.shoulder_swap_pressed (INPUT, middle mouse / B / right stick) or MOTION's
        // AimState.shoulder flip (player.rs flips it on the same press: counted once), + the QA hook presses
        let aim_flip = (aim.shoulder - dir.last_aim_shoulder).abs() > 0.5;
        let mut manual = intent.shoulder_swap_pressed || aim_flip;
        if dir.test_swaps.first().is_some_and(|t| dir.clock >= *t) {
            dir.test_swaps.remove(0);
            manual = true;
        }
        if dir.c5_off && aim_flip {
            let ns = if aim.shoulder < 0.0 { -1.0 } else { 1.0 };
            if ns != dir.side {
                dir.swaps[0] += 1;
            }
            dir.side = ns;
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
        // H4: the kick starts with the sprint INPUT on a standing, moving agent (the gait reaches Sprint ~0.3 s later:
        // V3 sprint frames M0/M7/M8 caught 0.07-0.45 of the kick)
        let sprint_in = intent.sprint_held && intent.move_axis.length() > 0.5 && k.stance == Stance::Stand && Vec2::new(k.velocity.x, k.velocity.z).length() > 1.5;
        let sprint_t = if k.gait == Gait::Sprint || sprint_in { 1.0 } else { 0.0 };
        // ease into the sprint lens, drop out of it fast (a crouched sneak right after a sprint is not a sprint)
        let sprint_rate = if sprint_t > rig.sprint { 8.0 } else { 10.0 };
        rig.sprint += (sprint_t - rig.sprint) * (dt * sprint_rate).min(1.0);
        let target_pivot = ptf.translation + Vec3::Y * rig.height;
        if !rig.init {
            rig.pivot = target_pivot;
            rig.init = true;
        } else {
            rig.pivot += (target_pivot - rig.pivot) * (dt * (20.0 - 11.0 * rig.sprint)).min(1.0);
        }
        gather(&mut near, &solids, ptf.translation + Vec3::Y, BROAD_R);
        let c8 = !dir.arm8.off;
        gather_doors(&mut near, &doors, ptf.translation + Vec3::Y, BROAD_R, !c8);
        if c8 {
            dir.arm8.gather(&solids, &doors, &drawn, ptf.translation + Vec3::Y, BROAD_R);
        }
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
        // H4 look-up (J26 M8_J9 "stays level"): the down-tilt turns into an up-tilt past the aim -> the lens really
        // pitches up (>= 20 deg at a 0.3 rad look-up) and the agent drops low in the frame under the sky
        // M11 boss framing (CAMERA5): a robot towering over the frame top lifts the lens like a look-up (dir.boss_up)
        let lookup = smoothstep(LOOKUP_PITCH.0, LOOKUP_PITCH.1, aim.pitch).max(dir.boss_up);
        let tilt = (tilt_full * (1.0 - lookup) + LOOKUP_TILT * lookup) * rig.tilt_on;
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
        // sprint: lower lens (head higher in frame) and a touch smaller; the solver brings the lens closer for the
        // wider sprint lens, so the kick reads as speed in the world, not as a shrinking agent
        g.back -= 0.40 * rig.sprint * (1.0 - a);
        g.head_row -= 0.03 * rig.sprint * (1.0 - a);
        g.feet_row -= 0.05 * rig.sprint * (1.0 - a);
        let head_t = head_meas.unwrap_or(head_top(rig.height) * hscale);
        // H4: rate 10 (was 6): a sprint -> crouch drop left the lens framed for a standing head for ~0.3 s (share 0.60-0.67)
        // MOTION7: head over heels (roll, thrown) the frame stays the one of a crouched man; followed down to 0.4 m the lens
        // would dive into the body and fade it out.
        let tumbling = tel.counters.get("motion7.rolling").is_some_and(|v| *v > 0.5) || tel.counters.get("motion7.player_flight_t").is_some_and(|v| *v >= 0.0);
        let head_t = if tumbling { head_t.max(head_top(stance_height(Stance::Crouch))) } else { head_t };
        rig.head_h = if rig.head_h <= 0.0 { head_t } else { rig.head_h + (head_t - rig.head_h) * (dt * 10.0).min(1.0) };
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
        // reticle keep-out (G7): the lens slides further out while the agent's own sleeve/weapon nears the reticle box
        off.x += rig.keepout;
        // C1 (wave 8): a room shortens the arm, two men close by open it; the lens widens a little with both
        if c8 {
            let me = ptf.translation;
            let hunt = |m: f32| scene.3.iter().filter(|(t, h, w)| h.alive && matches!(w.state, AlertState::Alerted | AlertState::Combat) && t.translation.distance(me) < m).count();
            let a8 = &mut dir.arm8;
            a8.fight = a8.room.fight_step(a8.fight, hunt, dt);
            let (k, fov) = a8.room.frame(room.agent, ease(a8.fight), a);
            // the solver has already come closer for the wider lens: only the rest is taken here
            let wide = |f: f32| (f.to_radians() * 0.5).tan();
            off *= (k * wide(rig.fov) / wide((rig.fov - a8.fov).max(10.0))).clamp(0.5, 1.5);
            a8.fov = fov;
        }
        let want_len = off.length();

        // --- firing bias: keep the nearest visible threat in frame (wider lens; swap off the agent's column)
        dir.since_shot += dt;
        dir.bias_hold = (dir.bias_hold - dt).max(0.0);
        let firing = intent.fire_held || dir.since_shot < 1.2;
        // G7: aiming or an alarm also stages "me vs him": the lens keeps the nearest visible threat in the frame
        let aiming = firing || a > 0.3;
        let engaged = aiming || status.alarm_raised || (c8 && dir.arm8.fight > 0.0);
        let mut fov_bias_t = 0.0;
        out.threat = None;
        if engaged {
            let eye = ctf.translation;
            let mut cands: [(f32, Vec3); 4] = [(f32::MAX, Vec3::ZERO); 4];
            for (bt, bh, _) in scene.1.iter() {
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
                if look.sees(eye, cpt, 0.5) {
                    out.threat = Some(cpt);
                    break;
                }
            }
            if let Some(th) = out.threat {
                let l = frame_rot.inverse() * (th - eye);
                if l.z < -0.5 {
                    // H4: no FOV bias while sprinting (the sprint kick is the only FOV cue); and NO shoulder swap for a
                    // threat any more (J26 #7: the agent hopped between thirds with no motivation). At ~50 % of the frame
                    // height the agent's column is ~0.08 wide: the threat stays readable beside it.
                    fov_bias_t = threat_fov_bias(l, ads_fov(&prof, a) + SPRINT_FOV * rig.sprint, aspect) * (1.0 - rig.sprint);
                }
            }
        }
        // --- M11 boss framing (CAMERA5): keep the robot's centre + top in the frame (wider lens, eased like the threat bias)
        let mut boss_pt: Option<Vec3> = None;
        let mut boss_top: Option<Vec3> = None;
        let mut boss_up_t = 0.0;
        if !dir.c5_off {
            let me = ptf.translation;
            let robot = scene.2.iter().filter(|(_, r)| r.health01() > 0.0).map(|(g, _)| g.translation()).min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)));
            if let Some(rp) = robot {
                let to = Vec2::new(rp.x - me.x, rp.z - me.z);
                let front = to.normalize_or_zero().dot(Vec2::new(flat_f.x, flat_f.z)) >= 70f32.to_radians().cos();
                if to.length() < 60.0 && front {
                    let (c, t) = (rp + Vec3::Y * BOSS_CENTRE_H, rp + Vec3::Y * BOSS_TOP_H);
                    let eye = ctf.translation;
                    let b = boss_fov_bias(frame_rot.inverse() * (c - eye), frame_rot.inverse() * (t - eye), ads_fov(&prof, a) + SPRINT_FOV * rig.sprint, aspect);
                    fov_bias_t = fov_bias_t.max(b);
                    // vertical: the top must sit inside 80 % of the upper half; solve the framing tilt that does it
                    // from the AIM frame (independent of the current tilt -> no feedback oscillation)
                    let la = rot.inverse() * (t - eye);
                    if la.z < -0.5 {
                        let elev = (la.y / -la.z).atan();
                        let half = ((ads_fov(&prof, a) + b).to_radians() * 0.5).tan();
                        let tau_need = (0.8 * half).atan() - elev;
                        boss_up_t = ((tilt_full - tau_need) / (tilt_full - LOOKUP_TILT)).clamp(0.0, 1.0);
                    }
                    boss_pt = Some(c);
                    boss_top = Some(t);
                    tel.set("camera_boss_bias_deg", b as f64);
                }
            }
        }
        dir.boss_up += (boss_up_t - dir.boss_up) * (dt * 3.0).min(1.0);
        tel.set("camera_boss_up", dir.boss_up as f64);
        rig.fov_bias += (fov_bias_t - rig.fov_bias) * (dt * 4.0).min(1.0);

        // --- automatic shoulder swap (whiskers on both sides)
        // look-up: the lens orbit follows only LOOKUP_ORBIT of the pitch (stays off the floor, agent lower in frame)
        let orbit_rot = Quat::from_euler(EulerRot::YXZ, aim.yaw, aim.pitch * (1.0 - (1.0 - LOOKUP_ORBIT) * lookup), 0.0);
        let cand = |s: f32| pivot + orbit_rot * Vec3::new(off.x * s, off.y, off.z);
        if dir.c5_off {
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
                    dir.swaps[1] += 1;
                    tel.add("camera_auto_swaps", 1.0);
                }
            } else {
                dir.swap_timer = 0.0;
                if dir.auto_swapped && dir.manual_hold <= 0.0 && dir.bias_hold <= 0.0 && dir.side != pref && a_oth >= 0.92 * want_len && lat_oth {
                    dir.back_timer += dt;
                    if dir.back_timer > 0.6 {
                        dir.swaps[2] += 1;
                        dir.side = pref;
                        dir.auto_swapped = false;
                        dir.back_timer = 0.0;
                    }
                } else {
                    dir.back_timer = 0.0;
                }
            }
            // shoulder swap: a quick crossing (~0.2 s) instead of a slow slide behind the agent (jury V2 J16: every frame of
            // a slow swap put the agent's back on the reticle; CAMERA3 trace: 19-32 such frames per reel)
            let ds = dir.side - rig.side;
            rig.side += ds.signum() * (ds.abs() * (dt * 10.0).min(1.0)).max((dt * 7.0).min(ds.abs()));
        } else {
            // C2 (CAMERA5): sense both shoulders, let the brain decide with hysteresis, cross in SWAP_S eased
            let side = dir.brain.side;
            // C1: a post or a crate is no reason to change the shoulder
            let way = |p: Vec3| if c8 { dir.arm8.free(pivot, p) } else { whisker_allowed(&near, pivot, p, right, up) };
            let a_cur = way(cand(side));
            let a_oth = way(cand(-side));
            let lat = |s: f32| ray_clear_frac(&near, pivot, pivot + flat_r * s * (off.x + WHISKER + CLEAR_R)) >= 1.0;
            let one = |e: [bool; 2]| match e {
                [true, false] => Some(1.0),
                [false, true] => Some(-1.0),
                _ => None,
            };
            // cover edge: a solid within 1 m in front of the chest, and only one side has a clear lane past it
            let mut edges = [false; 2];
            if ray_clear_frac(&near, chest, chest + flat_f) < 1.0 {
                for (i, sd) in [1.0f32, -1.0].into_iter().enumerate() {
                    edges[i] = [0.7f32, 1.05].into_iter().any(|lo| {
                        let o = chest + flat_r * sd * lo;
                        ray_clear_frac(&near, chest, o) >= 1.0 && ray_clear_frac(&near, o, o + flat_f * 1.6) >= 1.0
                    });
                }
            }
            // corner ahead: walking, a wall beside on one side that ends 2.5 m ahead (opening on that side)
            let mut corners = [false; 2];
            let ahead = pivot + flat_f * 2.5;
            if Vec2::new(k.velocity.x, k.velocity.z).length() > 0.6 && ray_clear_frac(&near, pivot, ahead) >= 1.0 {
                for (i, sd) in [1.0f32, -1.0].into_iter().enumerate() {
                    corners[i] = ray_clear_frac(&near, pivot, pivot + flat_r * sd * 2.5) < 1.0 && ray_clear_frac(&near, ahead, ahead + flat_r * sd * 2.5) >= 1.0;
                }
            }
            // target only visible from one shoulder (the threat the agent's eye sees)
            let target = dir.eye_threat.and_then(|tp| {
                let sees = |p: Vec3| look.sees(p, tp, 0.3);
                match (sees(cand(side)), sees(cand(-side))) {
                    (true, false) => Some(side),
                    (false, true) => Some(-side),
                    _ => None,
                }
            });
            let sense = SwapSense {
                a_cur,
                a_oth,
                want_len,
                lat_cur: lat(side),
                lat_oth: lat(-side),
                cover_edge: one(edges).filter(|_| dir.rule_cover),
                corner: one(corners).filter(|_| dir.rule_corner),
                target: target.filter(|_| dir.rule_target),
                manual,
            };
            if let Some(why) = dir.brain.step(&sense, dt) {
                dir.swaps_by[why as usize] += 1;
                dir.swap_times.push(dir.clock);
                match why {
                    SwapWhy::Manual => dir.swaps[0] += 1,
                    SwapWhy::Home => dir.swaps[2] += 1,
                    _ => {
                        dir.swaps[1] += 1;
                        tel.add("camera_auto_swaps", 1.0);
                    }
                }
                dir.swap_from = rig.side;
                dir.swap_to = dir.brain.side;
                dir.swap_t = 0.0;
            }
            dir.side = dir.brain.side;
            dir.manual_hold = dir.brain.manual_hold;
            dir.swap_t += dt;
            rig.side = if dir.swap_t >= SWAP_S { dir.swap_to } else { swap_ease(dir.swap_from, dir.swap_to, dir.swap_t) };
            tel.set("camera_sense_cover_edge", sense.cover_edge.map_or(0.0, |v| v as f64));
            tel.set("camera_sense_corner", sense.corner.map_or(0.0, |v| v as f64));
            tel.set("camera_sense_target", sense.target.map_or(0.0, |v| v as f64));
            tel.set("camera_sense_a_cur", a_cur as f64);
            tel.set("camera_sense_a_oth", a_oth as f64);
        }
        // --- whisker collision: pull in at once, ease back out
        let want = pivot + orbit_rot * Vec3::new(off.x * rig.side, off.y, off.z);
        let (want, allowed) = if c8 {
            let to = orbit_rot * Vec3::new(off.x * dir.side, off.y, off.z);
            let (v, len) = dir.arm8.step(pivot, want - pivot, to, aim.yaw, k.velocity.with_y(0.0), &solids.terrain, dt);
            (pivot + v, len)
        } else {
            (want, whisker_allowed(&near, pivot, want, right, up))
        };
        rig.dist = if c8 || allowed < rig.dist { allowed } else { rig.dist + (allowed - rig.dist) * (dt * 4.0).min(1.0) };
        let dvec = (want - pivot).normalize_or(-fwd);
        let mut pos = pivot + dvec * rig.dist.min(allowed);
        let stand = pos;
        out.pull_in = (want_len - rig.dist.min(allowed)).max(0.0);
        // pulled in by a wall: widen the lens by the same ratio so the agent keeps its framed size (<= +24 deg)
        let pull_ratio = (want_len / rig.dist.min(allowed).max(0.3)).clamp(1.0, 1.65);
        let base_fov = ads_fov(&prof, a);
        let fov_pull_t = if pull_ratio > 1.04 { (2.0 * ((base_fov.to_radians() * 0.5).tan() * pull_ratio).atan()).to_degrees() - base_fov } else { 0.0 };
        rig.fov_pull += (fov_pull_t.min(24.0) - rig.fov_pull) * (dt * 8.0).min(1.0);
        // mid-swap the lens passes behind the agent: crane it over the head so the head stays under the reticle box
        let crossing = smoothstep(0.04, 0.3, 1.0 - rig.side.abs().min(1.0));
        if crossing > 0.0 {
            let need = (ptf.translation.y + rig.head_h + 0.32 - pos.y).max(0.0) * crossing;
            let fr = ray_clear_frac(&near, pos, pos + Vec3::Y * (need + CLEAR_R));
            pos.y += (fr * (need + CLEAR_R) - CLEAR_R).max(0.0);
        }
        // pulled in close to the head: crane up over the shoulder so the body does not fill the frame (G7: a wall
        // behind the agent never puts the lens INTO the body; the rest is the agent's fade, `camera_player_fade`)
        let tight = ((1.5 - rig.dist.min(allowed)) * 0.9).clamp(0.0, 0.95);
        rig.crane += (tight - rig.crane) * (dt * if tight > rig.crane { 14.0 } else { 3.0 }).min(1.0);
        if rig.crane > 1e-3 {
            let fr = ray_clear_frac(&near, pos, pos + Vec3::Y * (rig.crane + CLEAR_R));
            pos.y += (fr * (rig.crane + CLEAR_R) - CLEAR_R).max(0.0);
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

        // --- H4 reveal: a threat the agent sees (in front of the aim) but cover hides from the lens (the lens sits 3.6 m
        // back + 1 m out): crane up / slide in toward the spine until the lens sees it (eased; never a shoulder swap)
        let mut reveal_t = Vec3::ZERO;
        if let Some(tp) = dir.hidden_threat {
            let sees_tp = |p: Vec3| look.sees(p, tp, 0.3);
            let inward = -flat_r * rig.side;
            for c in [Vec3::Y * 0.4, inward * 0.5, Vec3::Y * 0.8, Vec3::Y * 0.4 + inward * 0.5, Vec3::Y * 1.2] {
                let p2 = pos + c;
                if ray_clear_frac(&near, pivot, p2) >= 1.0 && sees_tp(p2) {
                    reveal_t = c;
                    break;
                }
            }
        }
        rig.reveal += (reveal_t - rig.reveal) * (dt * 4.0).min(1.0);
        pos += rig.reveal;

        // --- kill-cam beat: if the victim is hidden from the lens, rise until it is in sight (blend with the beat)
        if let (Some(tgt), true) = (dir.killcam_target, killcam_env > 0.0) {
            let sees = |p: Vec3| look.sees(p, tgt, 0.4);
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
        // C1 kick punch: a short shove along the kick (and in toward the action), E2 impact: zoom pulse + frozen lens
        if kick_env > 0.0 {
            let kd = if dir.kick_dir == Vec3::ZERO { flat_f } else { dir.kick_dir };
            pos += (kd * 0.10 + fwd * 0.08 - up * 0.03) * kick_env;
        }
        if impact_freeze && dir.impact_str > 0.0 && dir.impact_t < 1.0 {
            pos = *dir.impact_hold.get_or_insert(pos);
        } else {
            dir.impact_hold = None;
        }

        // --- final safety: the lens never ends inside a solid
        if c8 {
            pos = dir.arm8.settle(pivot, pos, stand, &solids.terrain);
            let part = |want: co_core::BodyPart, h: f32| hbox.and_then(|b| b.parts.iter().find(|(bp, _)| *bp == want)).map_or(ptf.translation + Vec3::Y * h * rig.height, |(_, c)| (c.a + c.b) * 0.5);
            dir.arm8.look(pos, [part(co_core::BodyPart::Head, 1.0), part(co_core::BodyPart::Chest, 0.75), part(co_core::BodyPart::Abdomen, 0.6)]);
        } else {
            let f = ray_clear_frac(&near, pivot, pos);
            if f < 1.0 {
                let d = pos - pivot;
                pos = pivot + d.normalize_or_zero() * (f * d.length() - CLEAR_R).max(0.0);
            }
            pos = push_out(&near, pivot, pos);
        }

        let roll = 0.035 * kick_env * if dir.kicks % 2 == 0 { 1.0 } else { -1.0 } + (noise1(nt, 6.0) * 0.08 * amp + noise1(bt * 0.35, 7.0) * 0.05 * sg * shake_k) - rig.lean * 0.07 + dir.kick_roll + 0.010 * rig.sprint * bp.sin();
        out.roll = roll;
        let shake = Quat::from_euler(EulerRot::YXZ, noise1(nt, 5.0) * 0.03 * amp, noise1(nt, 4.0) * 0.03 * amp, roll);
        ctf.translation = pos;
        ctf.rotation = frame_rot * shake;
        rig.gameplay = true;

        let fov_t = ads_fov(&prof, a) + settings_dfov * (1.0 - a) + SPRINT_FOV * rig.sprint + rig.fov_bias + rig.fov_pull + dir.arm8.fov + fx.fov_kick - 5.0 * sg.min(1.5) - dir.kick * 10.0 - 8.0 * killcam_env;
        rig.fov += (fov_t.clamp(8.0, 100.0) - rig.fov) * (dt * 12.0).min(1.0);

        // --- G7 body-in-frame measures on the agent's real hit capsules (+ the held weapon, hand -> muzzle):
        // reticle keep-out box cover, on-screen width, lens-to-body distance -> fade
        dir.caps.clear();
        if let Some(h) = hbox {
            dir.caps.extend(h.parts.iter().map(|(_, c)| *c));
            if let (Some(g), Some((_, hand))) = (grip.filter(|g| g.held), h.parts.iter().find(|(bp, _)| *bp == co_core::BodyPart::HandR)) {
                let hc = (hand.a + hand.b) * 0.5;
                if g.muzzle_world.distance(hc) < 1.6 {
                    dir.caps.push(co_core::Capsule::new(hc, g.muzzle_world, 0.035));
                }
            }
        }
        if !dir.caps.is_empty() {
            let ret = Vec2::new(0.5, reticle_row(rig.fov, tilt));
            let cover = box_cover(pos, ctf.rotation, rig.fov, aspect, ret, RETICLE_BOX, &dir.caps, 12);
            // controller: slide out while anything is inside a 1.7x box, relax once a 2.4x box is clear (hysteresis)
            let warn = cover > 0.0 || box_cover(pos, ctf.rotation, rig.fov, aspect, ret, RETICLE_BOX * 1.7, &dir.caps, 9) > 0.0;
            if warn && rig.side.abs() > 0.9 {
                rig.keepout = (rig.keepout + dt * 1.4).min(0.5);
            } else if box_cover(pos, ctf.rotation, rig.fov, aspect, ret, RETICLE_BOX * 2.4, &dir.caps, 7) <= 0.0 {
                rig.keepout = (rig.keepout - dt * 0.25).max(0.0);
            }
            let (_, _, width, near_m) = body_extent(pos, ctf.rotation, rig.fov, aspect, &dir.caps);
            let (hfrac, top_r, bot_r) = body_height(pos, ctf.rotation, rig.fov, aspect, &dir.caps);
            out.height = hfrac;
            out.top_row = top_r;
            out.bot_row = bot_r;
            // fade when the lens is near the body OR the body would fill > ~1/4 of the frame width (J16: "never let the
            // body fill more than ~15 % of the frame during a pan"; the framed agent is 0.13-0.17)
            // C1: the shorter arm of a room draws him 1.3 x wider: to see him big is better than not at all
            let fade_t = if c8 { smoothstep(0.62, 0.30, near_m).max(smoothstep(0.30, 0.46, width)) } else { player_fade(near_m).max(smoothstep(0.22, 0.32, width)) };
            // attack at once (a wall can push the lens in within a frame), release smoothly
            rig.fade = if fade_t > rig.fade { fade_t } else { rig.fade + (fade_t - rig.fade) * (dt * 8.0).min(1.0) };
            dir.ret_frames += 1;
            if cover > 0.0 {
                dir.ret_hit_frames += 1;
            }
            dir.ret_max = dir.ret_max.max(cover);
            // what the frame shows: a hidden agent (fade > 0.45, `fade_player`) occupies no width
            let shown_w = if rig.fade > 0.45 { 0.0 } else { width };
            dir.width_max = dir.width_max.max(shown_w);
            dir.near_min = dir.near_min.min(near_m);
            if (cover > 0.0 || width > 0.19) && dir.trace_env {
                eprintln!("[cam3] t {:.2} cover {:.3} width {:.3} side {:.2} ads {:.2} dist {:.2} keepout {:.2} fov {:.1} pull {:.1} off ({:.2},{:.2},{:.2}) near {:.2} pitch {:.2} stance_h {:.2}", rig.t, cover, width, rig.side, a, rig.dist, rig.keepout, rig.fov, rig.fov_pull, off.x, off.y, off.z, near_m, aim.pitch, rig.height);
            }
            out.ret_cover = cover;
            out.width = if rig.fade > 0.45 { 0.0 } else { width };
            out.width_raw = width;
            out.near_m = near_m;
            out.measured = true;
        }

        // --- framing telemetry (what the frame really shows)
        let feet = ptf.translation;
        out.reticle_y = reticle_row(rig.fov, tilt);
        out.tilt = tilt;
        out.horizon_y = project(pos, frame_rot, rig.fov, aspect, pos + flat_f * 1000.0).map_or(-1.0, |p| p.y);
        out.head_row = project(pos, frame_rot, rig.fov, aspect, feet + Vec3::Y * rig.head_h).map_or(-1.0, |p| p.y);
        out.body_col = project(pos, frame_rot, rig.fov, aspect, feet + Vec3::Y * rig.head_h * 0.55).map_or(-1.0, |p| p.x);
        out.feet_row = project(pos, frame_rot, rig.fov, aspect, feet).map_or(-1.0, |p| p.y);
        out.reticle = Some(Vec2::new(0.5, out.reticle_y));
        if let (Some(bc), Some(bt)) = (boss_pt, boss_top) {
            dir.boss_frames += 1;
            let inside = |p: Vec3| project(pos, ctf.rotation, rig.fov, aspect, p).is_some_and(|s| s.x > 0.0 && s.x < 1.0 && s.y > 0.0 && s.y < 1.0);
            let shown = inside(bc) && inside(bt);
            if shown {
                dir.boss_in_frame += 1;
            }
            tel.set("camera_boss_in_frame", if shown { 1.0 } else { 0.0 });
        }
        if let Some(th) = out.threat.filter(|_| aiming) {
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
        // --- H4 per-frame shot measures: is an enemy IN THE SHOT (live bot <= 60 m, head or chest inside the frame,
        // not hidden by the agent's own body, line of sight from the lens)? And is one ENGAGEABLE at all (<= 45 m, line of
        // sight from the agent's eye, in front of the aim)? Hit-box points: a bot crouched behind a crate shows only its head.
        {
            let (blo, bhi, _) = if dir.caps.is_empty() { (Vec2::ONE, Vec2::ZERO, 0.0) } else { body_box(pos, ctf.rotation, rig.fov, aspect, &dir.caps) };
            let agent_d = pos.distance(ptf.translation + Vec3::Y * rig.height * 0.6);
            let eye = ptf.translation + Vec3::Y * (rig.head_h - 0.12).max(0.4);
            let sees = |from: Vec3, to: Vec3| look.sees(from, to, 0.3);
            let mut hidden: Option<Vec3> = None;
            let mut eye_seen: Option<Vec3> = None;
            // 4 nearest live bots within 60 m: (distance, head point, chest point)
            let mut near4: [(f32, Vec3, Vec3); 4] = [(f32::MAX, Vec3::ZERO, Vec3::ZERO); 4];
            for (bt, bh, hb) in scene.1.iter() {
                if !bh.alive {
                    continue;
                }
                let part = |want: co_core::BodyPart| hb.and_then(|h| h.parts.iter().find(|(bp, _)| *bp == want)).map(|(_, c)| (c.a + c.b) * 0.5);
                let head = part(co_core::BodyPart::Head).unwrap_or(bt.translation + Vec3::Y * 1.6);
                let chest = part(co_core::BodyPart::Chest).unwrap_or(bt.translation + Vec3::Y * 1.2);
                let d = chest.distance(ptf.translation);
                if d > 60.0 {
                    continue;
                }
                if let Some(i) = near4.iter().position(|c| d < c.0) {
                    near4[i..].rotate_right(1);
                    near4[i] = (d, head, chest);
                }
            }
            for (d, head, chest) in near4 {
                if d == f32::MAX {
                    break;
                }
                // engageable = in front of the aim (<= 55 deg off the aim yaw: a lens can bias that far, not behind)
                let to_b = Vec2::new(chest.x - eye.x, chest.z - eye.z).normalize_or_zero();
                let front = to_b.dot(Vec2::new(flat_f.x, flat_f.z)) >= 55f32.to_radians().cos();
                if d <= 45.0 && front && !out.engageable && (sees(eye, chest) || sees(eye, head)) {
                    out.engageable = true;
                    eye_seen = Some(if sees(eye, chest) { chest } else { head });
                    // the reveal target: the eye sees it, the lens does not (checked from the un-revealed lens too, so the
                    // reveal holds while it is needed instead of toggling)
                    let base = pos - rig.reveal;
                    if !(sees(base, chest) || sees(base, head)) {
                        hidden = Some(if sees(eye, chest) { chest } else { head });
                    }
                }
                let in_frame = |p: Vec3| {
                    project(pos, ctf.rotation, rig.fov, aspect, p).is_some_and(|sp| {
                        let behind_agent = p.distance(pos) > agent_d && sp.x > blo.x && sp.x < bhi.x && sp.y > blo.y && sp.y < bhi.y;
                        sp.x > 0.02 && sp.x < 0.98 && sp.y > 0.02 && sp.y < 0.98 && !behind_agent
                    })
                };
                if [chest, head].into_iter().any(|p| in_frame(p) && sees(pos, p)) {
                    out.bots_in_shot += 1;
                    if !out.threat_in_shot {
                        out.threat_in_shot = true;
                        out.threat_in_shot_m = chest.distance(pos);
                    }
                }
            }
            dir.hidden_threat = hidden;
            // M11: the robot counts as the threat when no bot is engageable and the eye sees it
            if eye_seen.is_none() {
                if let Some(bp) = boss_pt.filter(|bp| sees(eye, *bp)) {
                    eye_seen = Some(bp);
                }
            }
            dir.eye_threat = eye_seen;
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
    // C1/E2 beats zoom the DISPLAYED lens only (the framing solver keeps rig.fov, so it does not dolly the pulse away);
    // the reticle row follows the zoomed lens (HUD reads camera_reticle_y)
    let beat_zoom = 4.0 * kick_env + 7.0 * impact_env;
    if beat_zoom > 0.0 && (out.mode == 0.0 || out.mode == 4.0) && dir.blend_from.is_none() {
        fov_show = (fov_show - beat_zoom).max(8.0);
        out.reticle_y = reticle_row(fov_show, out.tilt);
        out.reticle = Some(Vec2::new(0.5, out.reticle_y));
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
    // G7 telemetry: HUD reticle point (x, y, visible) for every lens; agent-in-frame measures on gameplay frames
    let rv = out.reticle.filter(|_| matches!(out.mode as i32, 0 | 1 | 4));
    tel.set("camera_reticle_x", rv.map_or(0.5, |r| r.x as f64));
    if out.mode == 1.0 {
        tel.set("camera_reticle_y", rv.map_or(0.5, |r| r.y as f64));
    }
    tel.set("camera_reticle_vis", if rv.is_some() { 1.0 } else { 0.0 });
    if !out.measured {
        rig.fade = 0.0;
        rig.keepout = (rig.keepout - rdt).max(0.0);
    }
    let win_w = scene.0.single().map(|w| w.physical_width() as f64).unwrap_or(1920.0);
    let box_px = (RETICLE_BOX as f64 * win_w).powi(2);
    tel.set("camera_reticle_box_px", RETICLE_BOX as f64 * win_w);
    tel.set("camera_reticle_player_pct", if out.measured { 100.0 * out.ret_cover as f64 } else { -1.0 });
    tel.set("camera_reticle_player_px", if out.measured { out.ret_cover as f64 * box_px } else { -1.0 });
    tel.set("camera_reticle_player_frames", dir.ret_hit_frames as f64);
    tel.set("camera_reticle_measured_frames", dir.ret_frames as f64);
    tel.set("camera_reticle_player_max_pct", 100.0 * dir.ret_max as f64);
    tel.set("camera_keepout_m", rig.keepout as f64);
    tel.set("camera_crane_m", rig.crane as f64);
    tel.set("camera_reveal_m", rig.reveal.length() as f64);
    tel.set("camera_threat_hidden", if dir.hidden_threat.is_some() { 1.0 } else { 0.0 });
    tel.set("camera_fov_pull_deg", rig.fov_pull as f64);
    tel.set("camera_player_fade", rig.fade as f64);
    if out.measured {
        tel.set("camera_player_width_frac", out.width as f64);
        tel.set("camera_player_width_raw", out.width_raw as f64);
        tel.set("camera_player_near_m", out.near_m as f64);
    }
    tel.set("camera_player_width_frac_max", dir.width_max as f64);
    tel.set("camera_player_near_min_m", if dir.near_min < f32::MAX { dir.near_min as f64 } else { -1.0 });
    // --- H4 telemetry (CAMERA4). Lens pitch (+ up) / yaw (aim convention: forward = (-sin yaw, 0, -cos yaw)) for every
    // lens incl. intro/override, so probes can project world points (VERIFY2 H9 M7 tower vs the radar box).
    {
        let f = ctf.rotation * Vec3::NEG_Z;
        tel.set("camera_pitch_deg", f.y.clamp(-1.0, 1.0).asin().to_degrees() as f64);
        tel.set("camera_yaw_deg", (-f.x).atan2(-f.z).to_degrees() as f64);
        tel.set("camera_roll_lens_deg", ctf.rotation.to_euler(EulerRot::YXZ).2.to_degrees() as f64);
    }
    if out.mode == 0.0 {
        let shown_h = if rig.fade > 0.45 { 0.0 } else { out.height };
        if out.measured {
            tel.set("camera_player_height_frac", shown_h as f64);
            tel.set("camera_player_top_row", out.top_row as f64);
            tel.set("camera_player_bot_row", out.bot_row as f64);
            if shown_h > 0.0 {
                dir.height_bins[if shown_h < 0.45 { 0 } else if shown_h <= 0.55 { 1 } else { 2 }] += 1;
            }
        }
        dir.shot_frames += 1;
        if out.threat_in_shot {
            dir.shot_threat_frames += 1;
        }
        if out.engageable {
            dir.engage_frames += 1;
            if out.threat_in_shot {
                dir.engage_in_shot_frames += 1;
            }
        }
        tel.set("camera_threat_engageable", if out.engageable { 1.0 } else { 0.0 });
        tel.set("camera_threat_in_shot", if out.threat_in_shot { 1.0 } else { 0.0 });
        tel.set("camera_threat_in_shot_m", if out.threat_in_shot { out.threat_in_shot_m as f64 } else { -1.0 });
        tel.set("camera_bots_in_shot", out.bots_in_shot as f64);
        if let Some((_, aim, ..)) = pl {
            tel.set("camera_aim_pitch_deg", aim.pitch.to_degrees() as f64);
        }
        if dir.hit_now {
            dir.hits += 1;
            if !out.threat_in_shot {
                dir.hits_offscreen += 1;
            }
        }
    }
    dir.hit_now = false;
    tel.set("camera_height_frames_lo", dir.height_bins[0] as f64);
    tel.set("camera_height_frames_in", dir.height_bins[1] as f64);
    tel.set("camera_height_frames_hi", dir.height_bins[2] as f64);
    tel.set("camera_intro_bars", dir.intro.as_ref().map_or(0.0, |i| intro_bars(i.t) as f64));
    let hb = dir.height_bins.iter().sum::<u32>().max(1) as f64;
    tel.set("camera_height_in_band_pct", 100.0 * dir.height_bins[1] as f64 / hb);
    tel.set("camera_threat_in_shot_pct", if dir.shot_frames > 0 { 100.0 * dir.shot_threat_frames as f64 / dir.shot_frames as f64 } else { -1.0 });
    tel.set("camera_engageable_in_shot_pct", if dir.engage_frames > 0 { 100.0 * dir.engage_in_shot_frames as f64 / dir.engage_frames as f64 } else { -1.0 });
    tel.set("camera_hits_taken", dir.hits as f64);
    tel.set("camera_hits_offscreen", dir.hits_offscreen as f64);
    tel.set("camera_shoulder_swaps", (dir.swaps[0] + dir.swaps[1] + dir.swaps[2]) as f64);
    // --- C2 contract + telemetry (CAMERA5): ShoulderSide (sole writer), reason, per-rule swaps, swap rate, beats
    {
        let cur = rig.side.clamp(-1.0, 1.0);
        let reason = if dir.c5_off {
            if dir.manual_hold > 0.0 { ShoulderReason::Manual } else if dir.auto_swapped { ShoulderReason::Wall } else { ShoulderReason::Default }
        } else {
            dir.brain.why.contract()
        };
        if shoulder.target != dir.side || (shoulder.current - cur).abs() > 1e-4 || shoulder.reason != reason {
            *shoulder = ShoulderSide { target: dir.side, current: cur, reason };
        }
        // keep only the last 2 s of swap stamps; the max rate is a running maximum
        let maxps = max_per_second(&dir.swap_times) as f64;
        let prev = tel.counters.get("camera_swaps_per_s_max").copied().unwrap_or(0.0);
        tel.set("camera_swaps_per_s_max", prev.max(maxps));
        let clock = dir.clock;
        dir.swap_times.retain(|t| clock - *t < 2.0);
        tel.set("camera_shoulder_current", cur as f64);
        tel.set("camera_shoulder_target", dir.side as f64);
        tel.set("camera_shoulder_home", dir.brain.home as f64);
        tel.set("camera_shoulder_reason", if dir.c5_off { -1.0 } else { dir.brain.why as u8 as f64 });
        tel.set("camera_swap_active", if dir.swap_t < SWAP_S { 1.0 } else { 0.0 });
        for (i, n) in ["camera_swaps_home", "camera_swaps_manual_c5", "camera_swaps_wall", "camera_swaps_cover", "camera_swaps_corner", "camera_swaps_target"].iter().enumerate() {
            tel.set(n, dir.swaps_by[i] as f64);
        }
        tel.set("camera_kicks", dir.kicks as f64);
        tel.set("camera_kick_env", kick_env as f64);
        tel.set("camera_impacts", dir.impacts as f64);
        tel.set("camera_impact_env", impact_env as f64);
        tel.set("camera_impact_freeze", if impact_freeze && dir.impact_str > 0.0 && dir.impacts > 0 { 1.0 } else { 0.0 });
        tel.set("camera_boss_frames", dir.boss_frames as f64);
        tel.set("camera_boss_in_frame_pct", if dir.boss_frames > 0 { 100.0 * dir.boss_in_frame as f64 / dir.boss_frames as f64 } else { -1.0 });
        tel.set("camera5_off", if dir.c5_off { 1.0 } else { 0.0 });
    }
    tel.set("camera_swaps_manual", dir.swaps[0] as f64);
    tel.set("camera_swaps_blocked", dir.swaps[1] as f64);
    tel.set("camera_swaps_return", dir.swaps[2] as f64);
    tel.set("camera_threat", if out.threat.is_some() { 1.0 } else { 0.0 });
    tel.set("camera_threat_on", out.threat_on);
    tel.set("camera_threat_frames", dir.threat_frames as f64);
    tel.set("camera_threat_onscreen_pct", if dir.threat_frames > 0 { 100.0 * dir.threat_onscreen_frames as f64 / dir.threat_frames as f64 } else { -1.0 });
}

/// G7: when a wall pushes the lens into the agent (`CamRig.fade` > 0.45) the agent's rig is hidden (Visibility on the
/// Player root; its rig pieces inherit it) instead of filling the frame with a cut-open back. Writes only on change.
/// The held/slung weapons are GEAR items (not children): gear.rs hides them on `camera_player_fade` (CHAR3 request).
fn fade_player(cam: Query<&CamRig, With<MainCamera>>, mut pl: Query<&mut Visibility, (With<Player>, Without<MainCamera>)>, mut tel: ResMut<Telemetry>) {
    let Ok(rig) = cam.single() else { return };
    let hide = rig.fade > 0.45;
    for mut v in &mut pl {
        let want = if hide { Visibility::Hidden } else { Visibility::Inherited };
        if *v != want {
            *v = want;
        }
    }
    tel.set("camera_player_hidden", if hide { 1.0 } else { 0.0 });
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
        // C2: during a shoulder crossing, also the closest gap to any nearby solid (m) and inside frames
        if dir.swap_t < SWAP_S && rig.gameplay {
            dir.swap_frames += 1;
            if inside {
                dir.swap_inside += 1;
            }
            let gap = dir.near.iter().map(|b| p.clamp(b.min, b.max).distance(p)).fold(p.y - FLOOR_Y, f32::min);
            dir.swap_gap_min = dir.swap_gap_min.min(gap);
        }
    }
    tel.set("camera_swap_frames", dir.swap_frames as f64);
    tel.set("camera_swap_inside", dir.swap_inside as f64);
    tel.set("camera_swap_gap_min_m", if dir.swap_gap_min < f32::MAX { dir.swap_gap_min as f64 } else { -1.0 });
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
    ("WERFEN, AUSTRIA. WINTER 1954.", "Schloss Kraehenfels holds the crag.", "One cable line crosses the valley.", "Valcourt goes up alone, by night.", &["keep", "castle", "cable", "crag", "station"], 38.0),
    ("CAP FERRAT. SUMMER 1959.", "Villa Les Mouettes, above the sea.", "Every guest is a suspect.", "The roofs are the way in.", &["villa", "terrace", "roof"], 42.0),
    ("KINGFISHER CAY, JAMAICA. 1963.", "The dish listens to the sky.", "The base is awake.", "Through the mangroves, quietly.", &["dish", "radar", "volcano"], 36.0),
    ("MONACO. SUMMER 1968.", "The Calypso Nera, at anchor.", "The quay is guarded.", "Low over the water.", &["yacht", "calypso", "hull", "casino"], 38.0),
    ("EAST BERLIN. AUTUMN 1972.", "Fog over the rail yard.", "Patrols between the wagons.", "Under the gantries.", &["gantry", "signal", "watchtower", "loco", "wagon"], 40.0),
    ("MARSEILLE. AUTUMN 1977.", "Notre-Dame watches over the docks.", "The containers hide the men.", "Bumper height.", &["crane", "gantry", "container"], 40.0),
    ("COSTA SOMBRA. DAWN, 1985.", "Rain on the canopy.", "The compound never sleeps.", "Into the wet grass.", &["watchtower", "hut", "canopy", "helipad"], 40.0),
    ("LOS ANGELES. WINTER 1988.", "Halcyon Tower, half lit.", "Christmas Eve. Party upstairs.", "Thirty floors of trouble.", &["tower", "helipad", "skyline", "atrium"], 40.0),
    ("HONG KONG. SUMMER 1997.", "Golden Harbour Plaza. Neon rain.", "The handover flags are up.", "The mezzanine.", &["atrium", "neon", "teahouse", "sign"], 40.0),
    ("TANGIER. APRIL 2010.", "The medina rooftops, white and blue.", "Every roof is a road.", "The stair, or the alley squeeze.", &["rooftop", "roof", "arch", "minaret", "dish"], 38.0),
];

/// Per mission: the set piece shot 2 frames INSTEAD of the nearest guard (tag keywords; empty = threat shot).
/// M1: the cable car crossing the valley (jury V2 J16: "make shot 2 the cable car", the Where Eagles Dare icon).
/// M8: the plaza Christmas tree (Christmas Eve, Die Hard); M10: the start stair up to the roof line (Bourne rooftops).
const SHOT2_KEYS: [&[&str]; 11] = [
    &[],
    &["cablecar cabin", "cable car", "cabin", "carriage"],
    &[],
    &[],
    &[],
    &[],
    &[],
    &[],
    &["xmas tree", "xmas star", "bauble"],
    &[],
    &["stair balustrade", "stair riser"],
];

/// Two shots read as different panels: their end lenses look >= 35 deg apart, or stand >= 30 m apart (a set piece
/// in front of the landmark, M8's tree before the tower). V2 M5: 22 deg / similar sepia masses = a weak cut.
pub fn shots_distinct(a: &Shot, b: &Shot) -> bool {
    let da = (a.look_to - a.to).normalize_or(Vec3::NEG_Z);
    let db = (b.look_to - b.to).normalize_or(Vec3::NEG_Z);
    da.angle_between(db) >= 35f32.to_radians() || a.to.distance(b.to) >= 30.0
}

/// The set piece of `keys` nearest to `near` (cabin + roof + carriage clustered within 5 m of it).
pub fn find_subject(def: &co_world::LevelDef, keys: &[&str], near: Vec3) -> Option<Aabb> {
    if keys.is_empty() {
        return None;
    }
    let items: Vec<Aabb> = def
        .props
        .iter()
        .filter(|p| {
            let t = p.tag.to_lowercase();
            // rods (cables, hangers, braces) are long rotated props: their loose box would swallow the valley
            let rod = p.rot.length() > 1e-3 && p.size.max_element() > 4.0 * p.size.min_element().max(0.01);
            !rod && keys.iter().any(|k| t.contains(k))
        })
        .map(|p| Aabb::from_center_half(p.center, if p.rot.length() > 1e-3 { Vec3::splat(p.size.max_element() * 0.5) } else { p.size * 0.5 }))
        .chain(def.solids.iter().filter(|so| {
            let t = so.tag.to_lowercase();
            keys.iter().any(|k| t.contains(k))
        }).map(|so| Aabb::from_center_half(so.center, so.size * 0.5)))
        .collect();
    let first = items.iter().min_by(|a, b| a.center().distance(near).total_cmp(&b.center().distance(near)))?;
    let c = first.center();
    let (mut lo, mut hi) = (first.min, first.max);
    for b in &items {
        if b.center().distance(c) < 5.0 {
            lo = lo.min(b.min);
            hi = hi.max(b.max);
        }
    }
    Some(Aabb::new(lo, hi))
}

/// Shot 2 on a set piece: a slow lateral track past it with the level's landmark BEHIND it (the lens stands on the
/// far side of the subject from the landmark), slightly below it so it hangs against the sky / valley.
pub fn set_piece_shot(solids: &WorldSolids, sb: &Aabb, landmark: Option<&Aabb>, p: Vec3) -> Shot {
    let c = sb.center();
    let mut to_lm = landmark.map_or(c - p, |l| l.center() - c);
    to_lm.y = 0.0;
    let fwd = to_lm.normalize_or(Vec3::NEG_Z);
    let side = Vec3::new(-fwd.z, 0.0, fwd.x);
    let size = sb.half().max_element().max(1.5);
    // far enough that the cabin hangs in open air with sky around it (VERIFY: at 11 m it filled the frame and read as a
    // building at play scale), lens a little below so it hangs against the sky / the far valley side
    let d = (size * 8.0).clamp(15.0, 28.0);
    let base = c - fwd * d - Vec3::Y * 2.4;
    let s = Shot { from: base - side * 2.6, to: base + side * 2.6, look_from: c - side * 0.9, look_to: c + side * 0.9, fov: 40.0, arc: None };
    place_shot(solids, s, c, c)
}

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

/// H4 (J26 #3): letterbox bars (1 = the full 11 % bar, 0 = gone) open during the hand-off shot, so the crane down to
/// the shoulder reads as the film handing over to play (2.28:1 -> 16:9).
pub fn intro_bars(t: f32) -> f32 {
    let (idx, u) = intro_phase(t);
    if idx < 2 {
        1.0
    } else {
        1.0 - smoothstep(0.35, 0.95, u)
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

fn in_solid(solids: &WorldSolids, p: Vec3) -> bool {
    let r = Vec3::splat(0.25);
    solids.solids.iter().any(|s| s.alive && p.cmpgt(s.aabb.min - r).all() && p.cmplt(s.aabb.max + r).all())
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
    // shot 2: the level's second set piece when it has one (M1 cable car); else the nearest guard within 50 m
    // (medium side shot, slow lateral track); else a side-on of the agent
    let piece = def.and_then(|d| find_subject(d, SHOT2_KEYS[(level.mission_id as usize).min(10)], p));
    let threat = if piece.is_some() { None } else { bots.iter().filter(|b| b.distance(p) < 50.0).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).copied() };
    let s2 = match (piece.as_ref(), threat.as_ref()) {
        (Some(sb), _) => set_piece_shot(solids, sb, landmark.as_ref(), p),
        (None, t) => match t {
            Some(&b) => {
            let subj = b + Vec3::Y * 1.5;
            let mut tw = p - b;
            tw.y = 0.0;
            let tw = tw.normalize_or(Vec3::Z);
            let side = Vec3::new(-tw.z, 0.0, tw.x);
            // high-angle medium on the guard (lens 3.6 m up, looking down on him and his lamp pool / rails / deck), so
            // the cut from the level establishing shot and into the low hand-off changes the whole page, not just the
            // subject (V2: M5 shots differed by 41 %)
            let base = b + side * 3.0 + tw * 2.4 + Vec3::Y * 3.6;
            place_shot(solids, Shot { from: base - tw * 0.6, to: base + tw * 0.6, look_from: subj - Vec3::Y * 0.2, look_to: subj - Vec3::Y * 0.15, fov: 36.0, arc: None }, b, subj)
        }
        None => {
            let f = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
            let n = Vec3::new(-f.z, 0.0, f.x);
            place_shot(solids, Shot { from: p + n * 7.0 - f * 3.0 + Vec3::Y * 1.7, to: p + n * 7.0 + f * 2.0 + Vec3::Y * 1.7, look_from: head, look_to: head, fov: 36.0, arc: None }, p, head)
        }
        },
    };

    // hand-off: worm's-eye in front of the agent -> arc round to the stand hip rig pose (tilted lens)
    let yq = Quat::from_rotation_y(yaw);
    let tilt = frame_tilt(HIP_FOV, RETICLE_ROW);
    let off = solve_offset(HIP_FOV, aspect, tilt, 1.6, 1.8, hip_goal(1.6), THIRD_COL);
    let end = p + Vec3::Y * 1.6 + yq * off;
    let end_look = end + (yq * Quat::from_rotation_x(-tilt)) * Vec3::NEG_Z * 12.0;
    // H4 (J26 #3): the hand-off is a visible in-engine CRANE from high behind the agent (the agent's back + the way
    // ahead / the landmark) down onto the shoulder pose, while the bars open (`intro_bars`). V3's worm's-eye front arc
    // read as "a guard in profile, no player" in its middle frame.
    let f = yq * Vec3::NEG_Z;
    let mut to_lm = lm.center() - p;
    to_lm.y = 0.0;
    let ahead = if to_lm.length() > 8.0 && to_lm.normalize().dot(f) > 0.26 {
        p + to_lm.normalize() * to_lm.length().min(40.0) + Vec3::Y * (lm.max.y - p.y).clamp(1.5, 12.0) * 0.6
    } else {
        p + f * 22.0 + Vec3::Y * 2.0
    };
    let crane = [Vec3::new(1.4, 3.4, 6.0), Vec3::new(-1.4, 3.4, 6.0), Vec3::new(0.9, 2.5, 4.4), Vec3::new(0.6, 1.9, 3.2)]
        .into_iter()
        .map(|o| {
            // opening look: toward the way ahead / landmark, pitched so the agent's back sits below the centre (row ~0.60,
            // feet above the bottom bar) with the horizon high (M1 test frame: a look at the castle left a 30 px agent in the bar)
            let from = p + yq * o;
            let to_agent = p + Vec3::Y - from;
            let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z).normalize_or(f);
            let toward = (flat(to_agent) + flat(ahead - from)).normalize_or(f);
            // 5.5 deg above the agent's hips -> hips on row ~0.60 at the start; the feet stay above the opening bars mid-shot
            let below = (-to_agent.y).atan2(Vec2::new(to_agent.x, to_agent.z).length()) - 5.5f32.to_radians();
            let look_from = from + (toward * below.cos() - Vec3::Y * below.sin()) * 20.0;
            Shot { from, to: end, look_from, look_to: end_look, fov: HIP_FOV, arc: None }
        })
        .find(|c| clear_view(solids, c.from, head) && clear_view(solids, c.at(0.5).0, head) && !in_solid(solids, c.from));
    let start = p + yq * Vec3::new(0.9, 0.45, -3.0);
    let mid = Shot { from: start, to: end, look_from: head, look_to: end_look, fov: 46.0, arc: Some(p) }.at(0.5).0;
    let s3 = if let Some(c) = crane {
        c
    } else if clear_view(solids, start, head) && clear_view(solids, mid, head) {
        Shot { from: start, to: end, look_from: head, look_to: end_look, fov: 46.0, arc: Some(p) }
    } else {
        Shot { from: end + yq * Vec3::new(0.2, 0.5, 1.6), to: end, look_from: head, look_to: end_look, fov: 46.0, arc: None }
    };
    // never two near-identical panels in a row (jury V2: M6 shots 1/2 differed by 18 % of the pixels): if shot 2
    // repeats the establishing lens, swing it round its subject until it reads as a new panel
    let s2 = if shots_distinct(&s1, &s2) && shots_distinct(&s2, &s3) {
        s2
    } else {
        let subj = s2.look_to;
        let pivot = Vec3::new(subj.x, s2.to.y, subj.z);
        // swing round the subject; in dense sets (M10 medina) also crane up 4 m (a steeper look reads as a new panel)
        [0.0f32, 4.0]
            .iter()
            .flat_map(|lift| [1.2f32, -1.2, 2.0, -2.0, PI, 0.7, -0.7, 1.6, -1.6, 2.6, -2.6].map(|a| (a, *lift)))
            .filter(|(a, lift)| *lift > 0.0 || a.abs() > 0.1)
            .map(|(a, lift)| {
                let q = Quat::from_rotation_y(a);
                let r = |v: Vec3| pivot + q * (v - pivot) + Vec3::Y * lift;
                Shot { from: r(s2.from), to: r(s2.to), look_from: r(s2.look_from) - Vec3::Y * lift, look_to: r(s2.look_to) - Vec3::Y * lift, ..s2 }
            })
            .find(|c| shots_distinct(&s1, c) && shots_distinct(c, &s3) && clear_view(solids, c.from, subj) && clear_view(solids, c.to, subj))
            .unwrap_or(s2)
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

/// The two letterbox bars (height animated by `intro_bars`).
#[derive(Component)]
struct IntroBar;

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
    mut bars: Query<&mut Node, With<IntroBar>>,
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
        commands.spawn((IntroUi, IntroBar, bar(true), BackgroundColor(Color::BLACK), GlobalZIndex(40)));
        commands.spawn((IntroUi, IntroBar, bar(false), BackgroundColor(Color::BLACK), GlobalZIndex(40)));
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
                    // one line per caption at 960 px wide: a wrapped 2nd line fell out of the yellow box (CAMERA3)
                    max_width: Val::Percent(60.0),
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
    let bh = Val::Percent(11.0 * intro_bars(intro.t));
    for mut n in &mut bars {
        if n.height != bh {
            n.height = bh;
        }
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
        solids.solids.push(Solid { aabb: wall([4.0, 0.0, -8.0], [12.0, 10.0, 8.0]), material: co_core::MaterialId::Concrete, chunk: u32::MAX, alive: true, entity: None, surface: co_core::Surface::of(co_core::MaterialId::Concrete, "") });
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
    fn stand_frames_the_agent_at_half_the_frame_height_head_on_the_upper_third() {
        // H4 (jury V3 J26 #1): 45-55 % of the frame height (V3: 60-83 %), head near the upper-third line
        let c = lens(HIP_FOV, 1.6, hip_goal(1.6));
        let top = row(c, HIP_FOV, Vec3::Y * 1.80);
        let spine = row(c, HIP_FOV, Vec3::Y * 1.0);
        let feet = row(c, HIP_FOV, Vec3::new(0.0, 0.0, 0.0));
        let share = feet.y - top.y;
        assert!(share >= 0.47 && share <= 0.53, "stand height share {share:.3} (top {:.3} feet {:.3})", top.y, feet.y);
        assert!(top.y > 0.22 && top.y < 0.34, "head row {:.3}", top.y);
        assert!((spine.x - THIRD_COL).abs() < 0.02, "spine column {:.3}", spine.x);
        assert!(feet.y < 0.85, "feet in frame with ground below: {:.3}", feet.y);
        // the agent's right shoulder stays left of the reticle column
        assert!(row(c, HIP_FOV, Vec3::new(0.22, 1.45, 0.0)).x < 0.45);
        assert!(c.0.y < 1.8 && c.0.y > 1.2 && c.0.z > 3.0 && c.0.z < 4.2, "lens {:?}", c.0);
        // the capsule measure the telemetry publishes agrees with the analytic rows (mannequin incl. weapon)
        let (h, t, b) = body_height(c.0, c.1, HIP_FOV, ASPECT, &mannequin(1.6, 0.6));
        assert!(h > 0.44 && h < 0.56 && t < top.y + 0.01 && b > feet.y - 0.03, "capsule share {h:.3} rows {t:.3}-{b:.3}");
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
        // analytic head-to-feet share; the drawn silhouette adds the trailing foot (~+0.05, see hip_goal)
        let share = row(c, HIP_FOV, Vec3::ZERO).y - top.y;
        assert!(share >= 0.42 && share <= 0.50, "crouch height share {share:.3}");
        let (h, _, _) = body_height(c.0, c.1, HIP_FOV, ASPECT, &mannequin(1.12, 0.6));
        assert!(h >= 0.45 && h <= 0.55, "crouch silhouette share {h:.3}");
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
                    // H4: aiming keeps the agent at <= 55 % of the frame height (V3 aim frames: 59-75 %)
                    let share = row(c, prof.fov, Vec3::ZERO).y - row(c, prof.fov, Vec3::Y * head_top(stance_h)).y;
                    assert!(share > 0.43 && share <= 0.55, "ADS height share {share:.3} ({name}/{grip}, h {stance_h})");
                    assert!(c.0.z <= SPAN_Z.1 + 1e-3, "ADS lens distance {:.2}", c.0.z);
                }
            }
        }
    }

    #[test]
    fn sprint_is_wider_lower_and_closer() {
        let walk = lens(HIP_FOV, 1.6, hip_goal(1.6));
        let mut g = hip_goal(1.6);
        g.back -= 0.40;
        g.head_row -= 0.03;
        g.feet_row -= 0.05;
        let fov = HIP_FOV + SPRINT_FOV;
        let sprint = lens(fov, 1.6, g);
        // H4: J26 #5 asks +6-8 deg on every sprint
        assert!(SPRINT_FOV >= 6.0 && SPRINT_FOV <= 8.0);
        let share = row(sprint, fov, Vec3::ZERO).y - row(sprint, fov, Vec3::Y * 1.8).y;
        assert!(share > 0.42 && share < 0.52, "sprint height share {share:.3}");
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
                solids.solids.push(Solid { aabb: Aabb::from_center_half(s.center, s.size * 0.5), material: s.material, chunk: u32::MAX, alive: true, entity: None, surface: co_core::Surface::of(s.material, "") });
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

    /// Shouldered-weapon mannequin (feet at the origin, facing -Z, right-handed): head, torso, right arm folded to the
    /// grip, support arm out to the handguard, weapon from the shoulder pocket to the muzzle (`len` m).
    fn mannequin(stance_h: f32, len: f32) -> Vec<co_core::Capsule> {
        let c = co_core::Capsule::new;
        let h = head_top(stance_h);
        let sh = h - 0.33; // shoulder line
        let crouch = stance_h < 1.3;
        let hip = if crouch { 0.55 } else { 0.95 };
        let v = vec![
            c(Vec3::new(0.03, h - 0.20, -0.02), Vec3::new(0.03, h - 0.09, -0.02), 0.11), // head
            c(Vec3::new(0.0, hip + 0.1, 0.0), Vec3::new(0.0, sh - 0.05, -0.02), 0.17),  // torso
            c(Vec3::new(0.2, sh, 0.0), Vec3::new(0.27, sh - 0.22, -0.12), 0.055),       // right upper arm
            c(Vec3::new(0.27, sh - 0.22, -0.12), Vec3::new(0.16, sh - 0.07, -0.28), 0.045), // right forearm -> grip
            c(Vec3::new(-0.2, sh, 0.0), Vec3::new(-0.14, sh - 0.2, -0.25), 0.055),      // left upper arm
            c(Vec3::new(-0.14, sh - 0.2, -0.25), Vec3::new(0.10, sh - 0.08, -0.52), 0.045), // left forearm -> handguard
            c(Vec3::new(0.15, sh - 0.04, 0.05), Vec3::new(0.12, sh - 0.06, 0.05 - len), 0.035), // weapon
            c(Vec3::new(0.1, hip, 0.0), Vec3::new(0.12, 0.08, if crouch { -0.45 } else { 0.0 }), 0.08), // right leg
            c(Vec3::new(-0.1, hip, 0.0), Vec3::new(-0.12, 0.08, if crouch { 0.3 } else { 0.0 }), 0.08), // left leg
        ];
        v
    }

    #[test]
    fn reticle_box_never_holds_the_agents_sleeve_or_weapon() {
        // every non-scope weapon class, stand + crouch, hip + full ADS: zero rays of the 6 % box hit the agent
        for (name, len) in [("", 0.25), ("", 0.5), ("", 0.9), ("9mm compact SMG", 0.6), ("", 1.05)] {
            let prof = ads_profile(name, len);
            if prof.scope {
                continue;
            }
            for stance_h in [1.6, 1.12] {
                let caps = mannequin(stance_h, len.max(0.3));
                for (fov, g) in [(HIP_FOV, hip_goal(stance_h)), (prof.fov, ads_goal(&prof, stance_h))] {
                    let c = lens(fov, stance_h, g);
                    let ret = Vec2::new(0.5, reticle_row(fov, frame_tilt(fov, RETICLE_ROW)));
                    let cover = box_cover(c.0, c.1, fov, ASPECT, ret, RETICLE_BOX, &caps, 16);
                    assert_eq!(cover, 0.0, "agent inside the reticle box: {name}/{len} h {stance_h} fov {fov}");
                    // and the measure is live: a box on the agent's spine IS covered
                    let spine = project(c.0, c.1, fov, ASPECT, Vec3::Y * (stance_h * 0.75)).unwrap();
                    assert!(box_cover(c.0, c.1, fov, ASPECT, spine, RETICLE_BOX, &caps, 8) > 0.5, "probe blind at {spine:?}");
                }
            }
        }
    }

    #[test]
    fn a_lens_pushed_into_the_agent_fades_it_and_reports_the_width() {
        let caps = mannequin(1.6, 0.9);
        let c = lens(HIP_FOV, 1.6, hip_goal(1.6));
        let (_, _, w, near) = body_extent(c.0, c.1, HIP_FOV, ASPECT, &caps);
        assert!(w > 0.05 && w < 0.2, "framed agent width {w:.3}");
        assert!(near > 1.0 && player_fade(near) == 0.0, "framed lens {near:.2} m from the body");
        // a wall 0.6 m behind the head: the lens ends ~0.35 m off the shoulder -> wide + faded
        let close = Vec3::new(0.25, 1.75, 0.45);
        let (_, _, w2, near2) = body_extent(close, c.1, HIP_FOV, ASPECT, &caps);
        assert!(w2 > w * 2.0, "pushed-in width {w2:.3} vs {w:.3}");
        assert!(player_fade(near2) > 0.5, "pushed-in fade {:.2} at {near2:.2} m", player_fade(near2));
    }

    #[test]
    fn every_level_intro_has_three_distinct_panels_and_m1_shows_the_cable_car() {
        for id in 0..=10u32 {
            let Some(def) = co_world::maps::level(id) else { continue };
            let mut solids = WorldSolids::default();
            for s in &def.solids {
                solids.solids.push(Solid { aabb: Aabb::from_center_half(s.center, s.size * 0.5), material: s.material, chunk: u32::MAX, alive: true, entity: None, surface: co_core::Surface::of(s.material, "") });
            }
            let level = LevelInfo { mission_id: id, end_zone: def.end_zone, ..LevelInfo::default() };
            let bots: Vec<Vec3> = def.bots.iter().map(|b| b.pos).collect();
            let it = build_intro(&solids, &level, Some(&def), def.player_spawn, def.player_yaw, &bots, ASPECT);
            let [a, b, c] = it.shots;
            assert!(shots_distinct(&a, &b), "M{id}: shots 1/2 repeat: {:?} -> {:?} / {:?} -> {:?}", a.to, a.look_to, b.to, b.look_to);
            assert!(shots_distinct(&b, &c), "M{id}: shots 2/3 repeat: {:?} / {:?}", b.to, c.to);
            assert!(it.captions[0].1 != it.captions[1].1 && it.captions[1].1 != it.captions[2].1, "M{id}: caption repeats");
            if id == 1 {
                let car = find_subject(&def, SHOT2_KEYS[1], def.player_spawn).expect("M1 cable car props");
                let q = Transform::from_translation(b.to).looking_at(b.look_to, Vec3::Y).rotation;
                let sc = project(b.to, q, b.fov, ASPECT, car.center()).expect("cable car in front of shot 2");
                assert!(sc.x > 0.25 && sc.x < 0.75 && sc.y > 0.2 && sc.y < 0.8, "M1 shot 2 cable car on screen {sc:?}");
                assert!(clear_view(&solids, b.to, car.center()), "M1 shot 2 sees the cabin");
            }
        }
    }


    #[test]
    fn intro_captions_fit_one_line_of_the_caption_box() {
        // BUG-012: at a 960 px window the box (60 % wide) holds ~40 characters of the 18 px line; a wrapped 2nd line fell
        // out of the yellow box. Budget 36 characters per line, upper-cased as drawn.
        for (i, r) in RECITATIF.iter().enumerate() {
            for t in [r.0, r.1, r.2, r.3] {
                assert!(t.chars().count() <= 36, "M{i}: caption too long for one line ({} chars): {t}", t.chars().count());
            }
        }
    }

    #[test]
    fn looking_up_tilts_the_lens_past_20_deg_and_drops_the_agent_low() {
        // H4 (J26 #6, V3 M8_J9 "stays level"): the follow() composition for an aim pitch, rebuilt from the same pieces
        let fov = HIP_FOV;
        let tilt_full = frame_tilt(fov, RETICLE_ROW);
        let g = hip_goal(1.6);
        let off = solve_offset(fov, ASPECT, tilt_full, 1.6, 1.8, g, THIRD_COL);
        let compose = |pitch: f32| {
            let lookup = smoothstep(LOOKUP_PITCH.0, LOOKUP_PITCH.1, pitch);
            let tilt = tilt_full * (1.0 - lookup) + LOOKUP_TILT * lookup;
            let orbit = Quat::from_euler(EulerRot::YXZ, 0.0, pitch * (1.0 - (1.0 - LOOKUP_ORBIT) * lookup), 0.0);
            let cam = Vec3::Y * 1.6 + orbit * off;
            let rot = Quat::from_euler(EulerRot::YXZ, 0.0, pitch, 0.0) * Quat::from_rotation_x(-tilt);
            let lens_pitch = (rot * Vec3::NEG_Z).y.asin().to_degrees();
            (lens_pitch, row((cam, rot), fov, Vec3::Y * 1.8).y, reticle_row(fov, tilt), cam.y)
        };
        let (p0, h0, r0, _) = compose(0.0);
        assert!(p0 < -8.0 && (r0 - RETICLE_ROW).abs() < 1e-3, "level aim: lens {p0:.1} reticle {r0:.3}");
        let (p1, h1, r1, y1) = compose(0.33);
        assert!(p1 >= 20.0, "look-up lens pitch {p1:.1} deg");
        assert!(h1 > h0 + 0.15, "agent drops in frame: head row {h0:.2} -> {h1:.2}");
        assert!(r1 > 0.45 && r1 < 0.8, "reticle row stays drawable (HUD clamps 0.2-0.8): {r1:.2}");
        assert!(y1 > 0.3, "lens stays off the floor: {y1:.2} m");
        // looking DOWN keeps the old framing (no recomposition)
        assert!((compose(-0.3).2 - RETICLE_ROW).abs() < 1e-3);
    }

    #[test]
    fn intro_hands_off_with_a_crane_to_the_shoulder_while_the_bars_open() {
        assert_eq!(intro_bars(0.5), 1.0);
        assert_eq!(intro_bars(INTRO_DUR[0] + 1.0), 1.0);
        let t3 = INTRO_DUR[0] + INTRO_DUR[1];
        let mid = intro_bars(t3 + 0.5 * INTRO_DUR[2]);
        assert!(mid > 0.2 && mid < 0.9, "bars half open mid hand-off: {mid:.2}");
        assert!(intro_bars(t3 + INTRO_DUR[2]) < 0.01);
        // open field: shot 3 starts HIGH BEHIND the agent (facing -Z => behind = +Z) and ends on the hip rig pose
        let solids = WorldSolids::default();
        let it = build_intro(&solids, &LevelInfo::default(), None, Vec3::ZERO, 0.0, &[], ASPECT);
        let s3 = it.shots[2];
        assert!(s3.from.z > 3.0 && s3.from.y > 2.5, "hand-off starts behind + above: {:?}", s3.from);
        let off = solve_offset(HIP_FOV, ASPECT, frame_tilt(HIP_FOV, RETICLE_ROW), 1.6, 1.8, hip_goal(1.6), THIRD_COL);
        assert!(s3.to.distance(Vec3::Y * 1.6 + off) < 1e-3 && s3.fov == HIP_FOV, "ends on the rig pose");
        // the agent is in the middle frame of the hand-off (the jury picks the middle frame per shot)
        let (pm, lm) = s3.at(0.5);
        let q = Transform::from_translation(pm).looking_at(lm, Vec3::Y).rotation;
        let sc = project(pm, q, s3.fov, ASPECT, Vec3::Y * 1.0).expect("agent in front of the mid hand-off lens");
        assert!(sc.x > 0.1 && sc.x < 0.9 && sc.y > 0.2 && sc.y < 0.89, "agent on screen mid hand-off (above the bar): {sc:?}");
        let q0 = Transform::from_translation(s3.from).looking_at(s3.look_from, Vec3::Y).rotation;
        let s0 = project(s3.from, q0, s3.fov, ASPECT, Vec3::Y * 1.0).expect("agent in front of the opening hand-off lens");
        assert!(s0.y > 0.5 && s0.y < 0.8 && s0.x > 0.2 && s0.x < 0.8, "agent on the lower third at the crane start: {s0:?}");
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

    // ------------------------------------------------------------ C2 shoulder swap (CAMERA5)

    /// Sense for a world where each shoulder is blocked or clear (`blocked[0]` = right, `[1]` = left).
    fn sense_for(side: f32, blocked: [bool; 2]) -> SwapSense {
        let b = |s: f32| blocked[if s > 0.0 { 0 } else { 1 }];
        let al = |s: f32| if b(s) { 0.6 } else { 2.9 };
        SwapSense { a_cur: al(side), a_oth: al(-side), want_len: 2.96, lat_cur: !b(side), lat_oth: !b(-side), ..Default::default() }
    }

    fn run(br: &mut ShoulderBrain, secs: f32, mut f: impl FnMut(f32, f32) -> SwapSense) -> Vec<(f32, SwapWhy)> {
        let dt = 1.0 / 60.0;
        let mut t = 0.0;
        let mut out = Vec::new();
        while t < secs {
            let s = f(t, br.side);
            if let Some(w) = br.step(&s, dt) {
                out.push((t, w));
            }
            t += dt;
        }
        out
    }

    #[test]
    fn c2_wall_on_the_aim_side_swaps_once_and_returns_home_once_clear() {
        let mut br = ShoulderBrain::new(1.0);
        // right wall for 3 s, then open ground for 3 s
        let ev = run(&mut br, 6.0, |t, side| sense_for(side, [t < 3.0, false]));
        assert_eq!(ev.len(), 2, "{ev:?}");
        assert_eq!(ev[0].1, SwapWhy::Wall);
        assert!(ev[0].0 >= 0.08 && ev[0].0 < 0.2, "wall swap after the 0.1 s dwell: {ev:?}");
        assert_eq!(ev[1].1, SwapWhy::Home);
        assert!(ev[1].0 > 3.55 && ev[1].0 < 3.75, "home after 0.6 s clear: {ev:?}");
        assert_eq!(br.side, 1.0);
    }

    #[test]
    fn c2_a_wall_gap_shorter_than_the_dwell_never_flickers() {
        let mut br = ShoulderBrain::new(1.0);
        // walking along a right wall with 0.4 s gaps (doorways) every 1.5 s
        let ev = run(&mut br, 12.0, |t, side| sense_for(side, [t % 1.5 < 1.1, false]));
        assert_eq!(ev.len(), 1, "one swap to the left, held through the gaps: {ev:?}");
    }

    #[test]
    fn c2_hysteresis_fuzz_never_exceeds_one_auto_swap_per_second() {
        // random walls toggling on each shoulder (physically consistent: the sense follows the brain's side)
        let mut rng = co_core::Rng::new(7);
        for period in [1usize, 3, 7, 15, 30] {
            let mut br = ShoulderBrain::new(1.0);
            let mut blocked = [false; 2];
            let mut frame = 0usize;
            let ev = run(&mut br, 60.0, |_, side| {
                frame += 1;
                if frame % period == 0 {
                    blocked = [rng.f32() < 0.5, rng.f32() < 0.5];
                }
                let mut s = sense_for(side, blocked);
                // rules jitter too
                s.cover_edge = if rng.f32() < 0.3 { Some(if rng.f32() < 0.5 { 1.0 } else { -1.0 }) } else { None };
                s
            });
            let times: Vec<f32> = ev.iter().map(|e| e.0).collect();
            assert!(max_per_second(&times) <= 1, "period {period}: {} swaps/s max, {} swaps", max_per_second(&times), ev.len());
        }
    }

    #[test]
    fn c2_manual_key_flips_at_once_becomes_home_and_beats_auto_for_the_hold() {
        let mut br = ShoulderBrain::new(1.0);
        let mut pressed = false;
        // press at 0.5 s with a LEFT wall: manual still goes left, no auto swap for 4 s, then the wall wins
        let ev = run(&mut br, 6.0, |t, side| {
            let mut s = sense_for(side, [false, true]);
            s.manual = t >= 0.5 && !pressed;
            pressed |= s.manual;
            s
        });
        assert_eq!(ev[0].1, SwapWhy::Manual);
        assert_eq!(br.home, -1.0, "home stays where the key put it: {ev:?}");
        assert!(ev.len() == 2 && ev[1].1 == SwapWhy::Wall && ev[1].0 > 4.5, "{ev:?}");
    }

    #[test]
    fn c2_cover_edge_corner_and_target_pick_the_open_side_and_hold_it() {
        for (rule, why) in [(0, SwapWhy::CoverEdge), (1, SwapWhy::Corner), (2, SwapWhy::Target)] {
            let mut br = ShoulderBrain::new(1.0);
            let ev = run(&mut br, 5.0, |_, side| {
                let mut s = sense_for(side, [false, false]);
                let v = Some(-1.0);
                match rule {
                    0 => s.cover_edge = v,
                    1 => s.corner = v,
                    _ => s.target = v,
                }
                s
            });
            assert_eq!(ev.len(), 1, "{why:?}: {ev:?}");
            assert_eq!((ev[0].1, br.side), (why, -1.0));
        }
        // the target only visible from the current shoulder beats a corner on the other side
        let mut br = ShoulderBrain::new(1.0);
        let ev = run(&mut br, 3.0, |_, side| {
            let mut s = sense_for(side, [false, false]);
            s.corner = Some(-1.0);
            s.target = Some(1.0);
            s
        });
        assert!(ev.is_empty(), "{ev:?}");
    }

    #[test]
    fn c2_a_flickering_cover_edge_sense_never_ping_pongs_with_home() {
        // home LEFT, crouched at a wall end with the edge on the RIGHT; the edge probe drops out 0.7 s of every 1.6 s
        let mut br = ShoulderBrain::new(-1.0);
        let ev = run(&mut br, 15.0, |t, side| {
            let mut s = sense_for(side, [false, false]);
            s.cover_edge = if t % 1.6 < 0.9 { Some(1.0) } else { None };
            s
        });
        assert_eq!(ev.len(), 1, "one CoverEdge swap, held: {ev:?}");
        // and once the agent leaves the cover for good the camera goes home once
        let ev2 = run(&mut br, 4.0, |_, side| sense_for(side, [false, false]));
        assert_eq!(ev2.len(), 1, "{ev2:?}");
        assert_eq!((ev2[0].1, br.side), (SwapWhy::Home, -1.0));
    }

    #[test]
    fn c2_eased_crossing_takes_a_quarter_second() {
        assert_eq!(swap_ease(1.0, -1.0, 0.0), 1.0);
        assert!((swap_ease(1.0, -1.0, SWAP_S / 2.0)).abs() < 1e-5);
        assert_eq!(swap_ease(1.0, -1.0, SWAP_S), -1.0);
        let mut prev = 1.0;
        for i in 1..=25 {
            let v = swap_ease(1.0, -1.0, i as f32 * 0.01);
            assert!(v <= prev);
            prev = v;
        }
        assert_eq!(max_per_second(&[0.0, 0.5, 0.9, 2.5, 3.6]), 3);
    }

    #[test]
    fn c2_the_lens_never_enters_a_solid_during_a_crossing_next_to_walls() {
        // agent at the origin facing -Z, wall 0.75 m on the right (and variants), crossing right -> left eased
        let pivot = Vec3::new(0.0, 1.6, 0.0);
        let off = Vec3::new(1.0, 0.3, 3.4);
        let (right, up) = (Vec3::X, Vec3::Y);
        let walls = [wall([0.6, 0.0, -6.0], [0.9, 2.2, 6.0]), wall([-0.95, 0.0, -6.0], [-0.65, 3.0, 6.0]), wall([-3.0, 0.0, 1.8], [3.0, 3.0, 2.1])];
        for n in 1..=walls.len() {
            let near = &walls[..n];
            for i in 0..=25 {
                let side = swap_ease(1.0, -1.0, i as f32 * 0.01);
                let want = pivot + Vec3::new(off.x * side, off.y, off.z);
                let allowed = whisker_allowed(near, pivot, want, right, up);
                let pos = push_out(near, pivot, pivot + (want - pivot).normalize() * allowed);
                assert!(!inside_any(near, pos, NEAR_PLANE), "walls {n} side {side:.2}: lens {pos:?} inside");
            }
        }
    }

    #[test]
    fn c2_boss_framing_widens_for_a_tall_robot_up_close_only() {
        // lens-local: robot 25 m ahead, centred -> no bias; 6 m ahead, top 1.9 m above the lens -> bias, and it fits
        assert_eq!(boss_fov_bias(Vec3::new(0.5, 0.0, -25.0), Vec3::new(0.5, 1.7, -25.0), HIP_FOV, ASPECT), 0.0);
        let (c, t) = (Vec3::new(1.5, 0.0, -6.0), Vec3::new(1.5, 3.4, -6.0));
        let b = boss_fov_bias(c, t, HIP_FOV, ASPECT);
        assert!(b > 0.0 && b <= 14.0, "{b}");
        let half = ((HIP_FOV + b).to_radians() * 0.5).tan();
        assert!(t.y / 6.0 <= half * 0.81 || b == 14.0);
        assert!(punch_env(0.044, 0.22) > 0.99 && punch_env(0.22, 0.22) == 0.0 && punch_env(0.15, 0.22) < 0.6);
    }
}
