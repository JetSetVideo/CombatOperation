//! Autoplay harness: scripted scenarios, timed screenshots, per-shot metrics.
//!
//! Scenarios are JSON files in `crates/co_game/scenarios/<name>.json`:
//! ```json
//! { "duration": 12, "shot_every": 2, "mission": 0, "night": false,
//!   "camera": "tps",
//!   "keys": [ {"t":0,  "move":[0,1], "sprint":true},
//!             {"t":3,  "aim_at":"nearest_bot_head", "aim":true},
//!             {"t":4,  "fire":true, "aim_at":"nearest_bot_head", "aim":true},
//!             {"t":5,  "look":[1.2,0.0]} ] }
//! ```
//! Each key holds until the next key's `t`. Weapon: `"weapon_key": 1..` (1-based, as the HUD) or `"slot": 0..`
//! (0-based loadout index). `look` is radians/second (x = yaw right,
//! y = pitch up). `aim_at` steers the view toward a target every frame.
//! Output: `<shots>/NNN_TTT.Ts.png`, `<shots>/metrics.jsonl` (one line per shot),
//! `<shots>/summary.json` (whole-run frame time stats).
//!
//! PERF additions (wave 1b, all additive):
//! - `summary.json` gains `pacing` (update mode / App Nap / focus request), `window` (focused / unfocused /
//!   occluded frame counts), `main_update_us` (CPU time First→Last of the main schedule), `gap_us` (time from
//!   Last to the next First: extract + pipelined-render wait + winit wait), `render_cpu_us` (render world:
//!   extract → cleanup), `counters_us` (mean/p50/p95/p99/max of EVERY telemetry counter ending in `_us`, one sample
//!   per frame), `input_to_present_*` and `fire_to_present_ms`.
//! - Input-to-photon proxy: `script_intent` stamps every frame (sim_frame, sample time); the render world tags the
//!   frame it extracted and stamps the moment `present()` was handed to the surface (`RenderSet::Cleanup` runs after
//!   `render_system` presents). latency = present stamp − sample stamp of the SAME sim frame; `frames` = how many
//!   main-world frames had started meanwhile. Photon adds GPU completion + scan-out (≤ 1 refresh) on top.
use crate::cli::Args;
use crate::state::*;
use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot, ScreenshotCaptured};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSet};
use bevy::window::{PrimaryWindow, WindowOccluded};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, VecDeque};
use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static EPOCH: OnceLock<Instant> = OnceLock::new();
/// Microseconds since the first call (shared clock for main and render worlds).
pub fn now_us() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_micros() as u64
}
/// Render world → main world, one per rendered frame.
#[derive(Clone, Copy, Debug, Default)]
struct PresentStamp {
    frame: u64,
    /// µs on the `now_us` clock when `present()` had been called.
    at: u64,
    /// render world CPU+wait, extract start → cleanup (µs).
    total_us: u64,
    /// extract start → end of `RenderSet::ManageViews` (contains `get_current_texture` = drawable wait).
    acquire_us: u64,
    /// ManageViews end → Render start (queue, sort, prepare buffers/bind groups).
    prepare_us: u64,
    /// `RenderSet::Render` (graph encode, submit, present).
    render_us: u64,
}
static PRESENTED: Mutex<VecDeque<PresentStamp>> = Mutex::new(VecDeque::new());
/// Screenshots written to disk (the save runs synchronously inside the capture observer).
static SHOTS_SAVED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Key {
    pub t: f32,
    #[serde(default)]
    pub r#move: Option<[f32; 2]>,
    #[serde(default)]
    pub look: Option<[f32; 2]>,
    #[serde(default)]
    pub fire: bool,
    #[serde(default)]
    pub aim: bool,
    #[serde(default)]
    pub sprint: bool,
    #[serde(default)]
    pub sneak: bool,
    #[serde(default)]
    pub jump: bool,
    #[serde(default)]
    pub crouch: bool,
    #[serde(default)]
    pub prone: bool,
    #[serde(default)]
    pub interact: bool,
    /// Closed-loop walk: steer toward this world point every frame, stop within 0.5 m.
    /// `move`/`sneak`/`sprint` still apply; `goto` overrides move_axis and yaw.
    #[serde(default)]
    pub goto: Option<[f32; 3]>,
    /// With `goto`: freeze the key timeline (all later keys shift) until the point is reached (≤ 0.5 m),
    /// at most `wait_max` seconds (default 20) per key. Shots (`shot_every`, `shots_at`) stay on absolute time.
    #[serde(default)]
    pub wait: bool,
    #[serde(default)]
    pub wait_max: Option<f32>,
    #[serde(default)]
    pub reload: bool,
    /// Edges, like `jump`: shoulder swap / map sheet / kick on the key's first frame.
    #[serde(default)]
    pub swap: bool,
    #[serde(default)]
    pub map: bool,
    #[serde(default)]
    pub kick: bool,
    /// 0-BASED loadout index (`PlayerIntent.weapon_slot`): `"slot": 0` = first weapon = keyboard key 1.
    /// An index >= loadout size is ignored by combat. Prefer `weapon_key` (1-based, like the HUD) — QA BUG-002.
    #[serde(default)]
    pub slot: Option<u8>,
    /// 1-BASED weapon key as on the keyboard / HUD (`"weapon_key": 2` = slot 1). Wins over `slot`.
    #[serde(default)]
    pub weapon_key: Option<u8>,
    #[serde(default)]
    pub lean: f32,
    #[serde(default)]
    pub thermal: bool,
    #[serde(default)]
    pub aim_at: Option<String>,
    /// Return fire: aim at the chest of the nearest live bot the camera can see within this range (m),
    /// hold aim, fire while the aim error is under 1.5 degrees. Ignored while `aim_at` is set.
    #[serde(default)]
    pub engage: Option<f32>,
    /// Scripted camera: {"pos":[x,y,z], "look_at":[x,y,z], "fov": 60}. Holds until a key without it.
    #[serde(default)]
    pub cam: Option<CamKey>,
    /// Free text label written into metrics (what this segment exercises).
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct CamKey {
    pub pos: [f32; 3],
    pub look_at: [f32; 3],
    #[serde(default)]
    pub fov: Option<f32>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Scenario {
    #[serde(default)]
    pub duration: Option<f32>,
    #[serde(default)]
    pub shot_every: Option<f32>,
    #[serde(default)]
    pub mission: Option<u32>,
    #[serde(default)]
    pub night: Option<bool>,
    #[serde(default)]
    pub stress: Option<u32>,
    #[serde(default)]
    pub keys: Vec<Key>,
    /// Extra one-off shot times (seconds) besides the periodic ones.
    #[serde(default)]
    pub shots_at: Vec<f32>,
    /// QA: keep the player alive (refill below 50 % before damage, revive with 1 hp after damage).
    /// Caveat: a lethal frame still emits `Killed` for the player (combat.rs) before the revive.
    #[serde(default)]
    pub god: bool,
}

#[derive(Resource)]
pub struct HarnessState {
    pub scenario: Scenario,
    pub dir: Option<std::path::PathBuf>,
    pub t: f32,
    pub next_shot: f32,
    pub shot_idx: u32,
    pub frame: u64,
    pub frame_ms: Vec<f32>,
    pub window_ms: Vec<f32>,
    pub exit_at: Option<f32>,
    pub prev_held: Key,
    pub extra_shots: Vec<f32>,
    pub fired_at: Option<f64>,
    pub shot_events_seen: u32,
    /// PERF: frame counter stamped by `script_intent` (the input sample of the frame).
    pub sim_frame: u64,
    /// PERF: (sim_frame, sample µs) waiting for their present stamp.
    pub samples: VecDeque<(u64, u64)>,
    pub lat_ms: Vec<f32>,
    pub lat_frames: Vec<f32>,
    pub fire_frame: Option<(u64, u64)>,
    pub fire_to_present_ms: Vec<f32>,
    pub main_us: Vec<f32>,
    pub gap_us: Vec<f32>,
    pub render_us: Vec<f32>,
    pub acquire_us: Vec<f32>,
    pub prepare_us: Vec<f32>,
    pub encode_us: Vec<f32>,
    pub us: BTreeMap<String, Vec<f32>>,
    pub focused_frames: u32,
    pub unfocused_frames: u32,
    pub occluded: bool,
    pub occluded_frames: u32,
    pub focus_requests: u32,
    pub last_frame_end: Option<Instant>,
    pub frame_begin: Option<Instant>,
    /// Key timeline offset accumulated by `wait` keys (key time = t - key_offset).
    pub key_offset: f32,
    pub wait_key: Option<usize>,
    pub wait_spent: f32,
    pub god_saves: u32,
    pub waiting_now: bool,
    /// `engage` key: fire was pressed last frame (re-press edge for semi-auto).
    pub engage_fired: bool,
    /// PERF: other game instances + GPU utilisation when the harness started (see `contention_probe`).
    pub contention_start: serde_json::Value,
    /// PERF: wall time spent in each CoSet (stamps between the chained sets), µs per frame.
    pub set_last: Option<Instant>,
    pub set_us: BTreeMap<&'static str, Vec<f32>>,
}

pub fn load_scenario(name: &str) -> Scenario {
    let path = format!("{}/scenarios/{name}.json", env!("CARGO_MANIFEST_DIR"));
    match std::fs::read_to_string(&path) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| panic!("bad scenario {path}: {e}")),
        Err(e) => panic!("cannot read scenario {path}: {e}"),
    }
}

pub struct HarnessPlugin;

impl Plugin for HarnessPlugin {
    fn build(&self, app: &mut App) {
        let args = app.world().resource::<Args>().clone();
        let Some(name) = args.scenario.clone() else { return };
        let sc = load_scenario(&name);
        let dir = args.shots.clone().map(std::path::PathBuf::from);
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).expect("create shots dir");
            let _ = std::fs::remove_file(d.join("metrics.jsonl"));
        }
        let mut extra = sc.shots_at.clone();
        extra.sort_by(|a, b| a.partial_cmp(b).unwrap());
        app.insert_resource(HarnessState {
            next_shot: sc.shot_every.unwrap_or(args.shot_every),
            scenario: sc,
            dir,
            t: 0.0,
            shot_idx: 0,
            frame: 0,
            frame_ms: Vec::with_capacity(4096),
            window_ms: Vec::new(),
            exit_at: None,
            prev_held: Key::default(),
            extra_shots: extra,
            fired_at: None,
            shot_events_seen: 0,
            sim_frame: 0,
            samples: VecDeque::with_capacity(64),
            lat_ms: Vec::with_capacity(4096),
            lat_frames: Vec::with_capacity(4096),
            fire_frame: None,
            fire_to_present_ms: Vec::new(),
            main_us: Vec::with_capacity(4096),
            gap_us: Vec::with_capacity(4096),
            render_us: Vec::with_capacity(4096),
            acquire_us: Vec::with_capacity(4096),
            prepare_us: Vec::with_capacity(4096),
            encode_us: Vec::with_capacity(4096),
            us: BTreeMap::new(),
            focused_frames: 0,
            unfocused_frames: 0,
            occluded: false,
            occluded_frames: 0,
            focus_requests: 0,
            last_frame_end: None,
            frame_begin: None,
            key_offset: 0.0,
            wait_key: None,
            wait_spent: 0.0,
            god_saves: 0,
            waiting_now: false,
            engage_fired: false,
            contention_start: contention_probe(),
            set_last: None,
            set_us: BTreeMap::new(),
        })
        .add_systems(First, frame_begin)
        .add_systems(Last, frame_end)
        .add_systems(Update, script_intent.in_set(CoSet::Script).before(ContextSet::Submit))
        .add_systems(Update, god_refill.in_set(CoSet::Script))
        .add_systems(Update, god_revive.after(CoSet::Damage).before(CoSet::Destruction))
        .add_systems(Update, (record_and_capture, latency_probe, request_focus).in_set(CoSet::Harness));
        // Per-CoSet wall time: a stamp between each pair of chained sets. Stamp k closes span `SPANS[k]`.
        let sets = [CoSet::Input, CoSet::Script, CoSet::Movement, CoSet::Animation, CoSet::Rig, CoSet::Ai, CoSet::Combat,
                    CoSet::Ballistics, CoSet::Damage, CoSet::Destruction, CoSet::Camera, CoSet::Hud, CoSet::Harness];
        const SPANS: [&str; 15] = ["update_head", "set_input", "set_script", "set_movement", "set_animation", "set_rig",
                                   "set_ai", "set_combat", "set_ballistics", "set_damage", "set_destruction", "set_camera",
                                   "set_hud", "set_harness", "post_update_to_last"];
        // Head of the frame: First + PreUpdate + StateTransition | FixedMain loop | Update before CoSet::Input.
        app.add_systems(RunFixedMainLoop, (|mut h: ResMut<HarnessState>| set_stamp(&mut h, "first_preupdate"))
            .in_set(bevy::app::RunFixedMainLoopSystem::BeforeFixedMainLoop));
        app.add_systems(RunFixedMainLoop, (|mut h: ResMut<HarnessState>| set_stamp(&mut h, "fixed_main_loop"))
            .in_set(bevy::app::RunFixedMainLoopSystem::AfterFixedMainLoop));
        for k in 0..=sets.len() {
            let span = SPANS[k];
            let sys = move |mut h: ResMut<HarnessState>| set_stamp(&mut h, span);
            if k == 0 {
                app.add_systems(Update, sys.before(sets[0]));
            } else if k == sets.len() {
                app.add_systems(Update, sys.after(sets[k - 1]));
            } else {
                app.add_systems(Update, sys.after(sets[k - 1]).before(sets[k]));
            }
        }
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .init_resource::<RenderFrameMark>()
                .add_systems(ExtractSchedule, extract_frame_mark)
                .add_systems(Render, stamp_views.after(RenderSet::ManageViews).before(RenderSet::Queue))
                .add_systems(Render, stamp_prepared.after(RenderSet::Prepare).before(RenderSet::Render))
                .add_systems(Render, stamp_present.in_set(RenderSet::Cleanup));
        }
    }
}

fn active_key(sc: &Scenario, t: f32) -> Key {
    active_key_idx(sc, t).1
}

fn active_key_idx(sc: &Scenario, t: f32) -> (Option<usize>, Key) {
    let mut k = (None, Key::default());
    for (i, key) in sc.keys.iter().enumerate() {
        if key.t <= t {
            k = (Some(i), key.clone());
        }
    }
    k
}

fn wrap_pi(a: f32) -> f32 {
    let mut a = a;
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

#[allow(clippy::too_many_arguments)]
fn script_intent(
    mut h: ResMut<HarnessState>,
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut intent: ResMut<PlayerIntent>,
    mut cam_override: ResMut<CameraOverride>,
    player: Query<(&AimState, &GlobalTransform), With<Player>>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    bots: Query<(&HitboxSet, &Health, &GlobalTransform), With<Bot>>,
    solids: Res<WorldSolids>,
) {
    let dt = time.delta_secs();
    let real_dt = real.delta_secs();
    // QA BUG-006: `h.t` (shots, exit) runs on REAL time; keys run on SIM (virtual) time: whenever virtual time is
    // paused / slowed / clamped (briefing, pause menu, kill-cam 0.35, max-delta clamp under load) the key clock
    // holds back by the difference. A `wait` key below adds the rest of the real dt (full freeze).
    if h.frame >= 30 {
        h.key_offset += (real_dt - dt).max(0.0);
    }
    h.waiting_now = false;
    h.sim_frame += 1;
    let (sf, now) = (h.sim_frame, now_us());
    if h.samples.len() >= 64 {
        h.samples.pop_front();
    }
    h.samples.push_back((sf, now));
    let t = h.t - h.key_offset;
    let (ki, k) = active_key_idx(&h.scenario, t);
    let prev = h.prev_held.clone();
    let mut it = PlayerIntent { sampled_at: real.elapsed_secs_f64(), ..default() };
    if let Some(m) = k.r#move {
        it.move_axis = Vec2::new(m[0], m[1]);
    }
    if let Some(l) = k.look {
        it.look_delta = Vec2::new(l[0], l[1]) * dt;
    }
    it.fire_held = k.fire;
    it.fire_pressed = k.fire && !prev.fire;
    it.aim_held = k.aim;
    it.sprint_held = k.sprint;
    it.sneak_held = k.sneak;
    it.jump_pressed = k.jump && !prev.jump;
    it.crouch_toggle = k.crouch && !prev.crouch;
    it.prone_toggle = k.prone && !prev.prone;
    it.interact_pressed = k.interact && !prev.interact;
    it.reload_pressed = k.reload && !prev.reload;
    it.shoulder_swap_pressed = k.swap && !prev.swap;
    it.map_pressed = k.map && !prev.map;
    it.kick_pressed = k.kick && !prev.kick;
    it.thermal_toggle = k.thermal && !prev.thermal;
    it.lean = k.lean;
    let slot_of = |key: &Key| key.weapon_key.filter(|&w| w >= 1).map(|w| w - 1).or(key.slot);
    if slot_of(&k) != slot_of(&prev) {
        it.weapon_slot = slot_of(&k);
    }
    if let Some(target) = &k.aim_at {
        if let (Ok((aim, ptf)), Ok(ctf)) = (player.single(), cam.single()) {
            let me = ptf.translation();
            let mut best: Option<(f32, Vec3)> = None;
            for (hb, hp, btf) in &bots {
                if !hp.alive {
                    continue;
                }
                let want = match target.as_str() {
                    "nearest_bot_chest" => co_core::BodyPart::Chest,
                    "nearest_bot_leg" => co_core::BodyPart::UpperLegFrontL,
                    "nearest_bot_hand" => co_core::BodyPart::HandR,
                    _ => co_core::BodyPart::Head,
                };
                let p = hb
                    .parts
                    .iter()
                    .find(|(bp, _)| *bp == want)
                    .map(|(_, c)| (c.a + c.b) * 0.5)
                    .unwrap_or(btf.translation() + Vec3::Y * 1.6);
                let d = p.distance(me);
                if best.map_or(true, |(bd, _)| d < bd) {
                    best = Some((d, p));
                }
            }
            if let Some(rest) = target.strip_prefix("point:") {
                let v: Vec<f32> = rest.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                if v.len() == 3 {
                    best = Some((0.0, Vec3::new(v[0], v[1], v[2])));
                }
            }
            if let Some((_, p)) = best {
                let dir = (p - ctf.translation()).normalize_or_zero();
                let want_yaw = (-dir.x).atan2(-dir.z);
                let want_pitch = dir.y.clamp(-1.0, 1.0).asin();
                let rate = (12.0 * dt).min(1.0);
                it.look_delta.x = -wrap_pi(want_yaw - aim.yaw) * rate;
                it.look_delta.y = (want_pitch - aim.pitch) * rate;
            }
        }
    }
    if let (Some(range), None) = (k.engage, &k.aim_at) {
        if let (Ok((aim, _)), Ok(ctf)) = (player.single(), cam.single()) {
            let eye = ctf.translation();
            let mut best: Option<(f32, Vec3)> = None;
            for (hb, hp, _) in &bots {
                if !hp.alive {
                    continue;
                }
                // Centre of mass (Chest): head shots at 30-45 m with pistols gave 0-hit runs (jury V2).
                let Some((_, c)) = hb.parts.iter().find(|(bp, _)| *bp == co_core::BodyPart::Chest) else { continue };
                let head = (c.a + c.b) * 0.5;
                let d = head.distance(eye);
                if d > range || best.is_some_and(|(bd, _)| d >= bd) {
                    continue;
                }
                let ray = co_core::Ray::new(eye, head - eye);
                let blocked = solids.raycast(&ray, d - 0.2).is_some_and(|(i, _)| solids.solids[i].material.props().transparency < 0.5);
                if !blocked {
                    best = Some((d, head));
                }
            }
            if let Some((_, p)) = best {
                let dir = (p - eye).normalize_or_zero();
                let want_yaw = (-dir.x).atan2(-dir.z);
                let want_pitch = dir.y.clamp(-1.0, 1.0).asin();
                let (ey, ep) = (wrap_pi(want_yaw - aim.yaw), want_pitch - aim.pitch);
                let rate = (12.0 * dt).min(1.0);
                it.look_delta.x = -ey * rate;
                it.look_delta.y = ep * rate;
                it.aim_held = true;
                let on_target = ey.hypot(ep).to_degrees() < 1.5;
                it.fire_pressed = on_target && !h.engage_fired;
                it.fire_held = on_target;
                // Re-press every other frame so semi-auto weapons keep firing (cooldown limits the rate).
                h.engage_fired = it.fire_pressed;
            } else {
                h.engage_fired = false;
            }
        }
    }
    if let (Some(g), Ok((aim, ptf))) = (k.goto, player.single()) {
        let to = Vec3::from(g) - ptf.translation();
        let flat = Vec2::new(to.x, to.z);
        // C5: arrival also needs the right floor (stacked stair flights share xz).
        let reached = flat.length() <= 0.5 && to.y.abs() <= 1.2;
        if !reached {
            if k.wait && h.frame > 30 {
                if h.wait_key != ki {
                    h.wait_key = ki;
                    h.wait_spent = 0.0;
                }
                if h.wait_spent < k.wait_max.unwrap_or(20.0) {
                    // Frozen key clock: offset grows by the same REAL dt as `h.t` (QA BUG-006).
                    h.waiting_now = true;
                    h.key_offset += real_dt - (real_dt - dt).max(0.0);
                    h.wait_spent += real_dt;
                }
            }
            let want_yaw = (-to.x).atan2(-to.z);
            let err = wrap_pi(want_yaw - aim.yaw);
            it.look_delta.x = -err * (10.0 * dt).min(1.0);
            it.move_axis = Vec2::new(0.0, if err.abs() < 0.6 { 1.0 } else { 0.25 });
        } else {
            it.move_axis = Vec2::ZERO;
        }
    }
    *intent = it;
    cam_override.0 = k.cam.as_ref().map(|c| CameraShot { pos: Vec3::from(c.pos), look_at: Vec3::from(c.look_at), fov_deg: c.fov.unwrap_or(60.0) });
    h.prev_held = k;
}

#[allow(clippy::too_many_arguments)]
fn record_and_capture(
    mut commands: Commands,
    mut h: ResMut<HarnessState>,
    time: Res<Time<Real>>,
    args: Res<Args>,
    player: Query<(&Transform, Option<&Kinematics>, Option<&AimState>, Option<&Health>, Option<&Stress>, Option<&LoadoutView>, Option<&Actor>), With<Player>>,
    bots: Query<&Health, With<Bot>>,
    all: Query<Entity>,
    fx: Res<CameraFx>,
    tel: Res<Telemetry>,
    level: Option<Res<LevelInfo>>,
    mut exit: EventWriter<AppExit>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut occl: EventReader<WindowOccluded>,
    pacing: Option<Res<crate::PacingConfig>>,
) {
    let dt_ms = time.delta_secs() * 1000.0;
    h.frame += 1;
    for e in occl.read() {
        h.occluded = e.occluded;
    }
    // Input-to-present proxy: match render-world present stamps with the sample stamps.
    let presented: Vec<PresentStamp> = PRESENTED.lock().map(|mut q| q.drain(..).collect()).unwrap_or_default();
    let warm = h.frame > 30;
    for ps in presented {
        let (pf, at) = (ps.frame, ps.at);
        while h.samples.front().is_some_and(|&(f, _)| f < pf) {
            h.samples.pop_front();
        }
        if let Some(&(f, t0)) = h.samples.front() {
            if f == pf && warm {
                let ms = at.saturating_sub(t0) as f32 / 1000.0;
                let frames = (h.sim_frame - pf) as f32;
                h.lat_ms.push(ms);
                h.lat_frames.push(frames);
            }
        }
        if warm {
            h.render_us.push(ps.total_us as f32);
            h.acquire_us.push(ps.acquire_us as f32);
            h.prepare_us.push(ps.prepare_us as f32);
            h.encode_us.push(ps.render_us as f32);
        }
        if let Some((ff, ft)) = h.fire_frame {
            if pf >= ff {
                let ms = at.saturating_sub(ft) as f32 / 1000.0;
                h.fire_to_present_ms.push(ms);
                h.fire_frame = None;
            }
        }
    }
    // Boot frames (shader compile, pipeline warmup) are excluded from the stats
    // and the scenario clock does not start until they are over.
    if !warm {
        return;
    }
    match windows.single() {
        Ok(w) if w.focused => h.focused_frames += 1,
        _ => h.unfocused_frames += 1,
    }
    if h.occluded {
        h.occluded_frames += 1;
    }
    for (k, v) in tel.counters.iter() {
        if k.ends_with("_us") {
            match h.us.get_mut(k) {
                Some(vs) => vs.push(*v as f32),
                None => {
                    h.us.insert(k.clone(), vec![*v as f32]);
                }
            }
        }
    }
    h.frame_ms.push(dt_ms);
    h.window_ms.push(dt_ms);
    h.t += time.delta_secs();
    let duration = args.duration_override.or(h.scenario.duration).unwrap_or(args.duration);
    let every = h.scenario.shot_every.unwrap_or(args.shot_every);

    if let Some(at) = h.exit_at {
        // Exit once every requested PNG reached the disk (readback takes several frames under GPU load), max 6 s.
        let saved = SHOTS_SAVED.load(std::sync::atomic::Ordering::Relaxed);
        let pngs_done = h.dir.is_none() || saved >= h.shot_idx;
        if (h.t >= at && pngs_done) || h.t >= at + 6.0 {
            if !pngs_done {
                println!("[harness] WARNING: exiting with {saved}/{} screenshots saved", h.shot_idx);
            }
            write_summary(&h, &args, pacing.as_deref(), &tel, level.as_deref());
            exit.write(AppExit::Success);
        }
        return;
    }

    let periodic = every > 0.0 && h.t >= h.next_shot;
    let extra = h.extra_shots.first().is_some_and(|&s| h.t >= s);
    if periodic || extra {
        if periodic {
            h.next_shot += every;
        }
        if extra {
            h.extra_shots.remove(0);
        }
        h.shot_idx += 1;
        let idx = h.shot_idx;
        let tnow = h.t;
        let win = std::mem::take(&mut h.window_ms);
        let stats = frame_stats(&win);
        let key = active_key(&h.scenario, tnow - h.key_offset);
        let mut line = json!({
            "shot": idx, "t": tnow, "frame": h.frame, "key_t": tnow - h.key_offset, "key_waiting": h.waiting_now,
            "label": key.label,
            "window": stats,
            "entities": all.iter().count(),
            "bots_alive": bots.iter().filter(|b| b.alive).count(),
            "fx": {"trauma": fx.trauma, "suppression": fx.suppression, "flash": fx.flash,
                    "eye_adaptation": fx.eye_adaptation, "thermal": fx.thermal},
            "counters": tel.counters,
            "focused": windows.single().map(|w| w.focused).ok(),
            "occluded": h.occluded,
            "input_to_present_ms": h.lat_ms.last(),
            "level": level.as_ref().map(|l| json!({"mission": l.mission_id, "name": l.name, "year": l.era_year, "night": l.is_night})),
        });
        if let Ok((tf, kin, aim, hp, st, lo, actor)) = player.single() {
            line["player"] = json!({
                "id": actor.map(|a| a.id.0),
                "pos": [tf.translation.x, tf.translation.y, tf.translation.z],
                "speed": kin.map(|k| k.velocity.length()),
                "gait": kin.map(|k| format!("{:?}", k.gait)),
                "stance": kin.map(|k| format!("{:?}", k.stance)),
                "grounded": kin.map(|k| k.grounded),
                "foot_contact": kin.map(|k| k.foot_contact),
                "balance": kin.map(|k| k.balance),
                "spread_deg": aim.map(|a| a.spread_deg),
                "sway_deg": aim.map(|a| [a.sway_deg.x, a.sway_deg.y]),
                "ads": aim.map(|a| a.ads),
                "hp": hp.map(|x| x.hp), "regen_cap": hp.map(|x| x.regen_cap),
                "stress": st.map(|s| [s.suppression, s.pain, s.adrenaline, s.fatigue]),
                "weapon": lo.map(|l| l.weapon_name.clone()),
                "switching": lo.map(|l| l.switching),
            });
        }
        if let Some(dir) = &h.dir {
            let png = dir.join(format!("{idx:03}_{tnow:05.1}s.png"));
            line["png"] = json!(png.file_name().unwrap().to_string_lossy());
            let mut save = save_to_disk(png);
            commands.spawn(Screenshot::primary_window()).observe(move |t: Trigger<ScreenshotCaptured>| {
                save(t);
                SHOTS_SAVED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            });
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("metrics.jsonl")) {
                let _ = writeln!(f, "{line}");
            }
        }
        println!("[harness] {line}");
    }
    if h.t >= duration {
        // Give the last screenshot a few frames to reach the disk.
        h.exit_at = Some(h.t + 0.5);
    }
}

/// Input-to-simulation latency: frames between the scripted trigger pull and the
/// `ShotFired` event. 0 = same frame (the target).
fn latency_probe(mut h: ResMut<HarnessState>, intent: Res<PlayerIntent>, mut ev: EventReader<SimEvent>, mut tel: ResMut<Telemetry>, real: Res<Time<Real>>) {
    if intent.fire_pressed && h.fired_at.is_none() {
        h.fired_at = Some(intent.sampled_at);
    }
    if intent.fire_pressed && h.fire_frame.is_none() {
        let f = h.sim_frame;
        let t0 = h.samples.back().map_or(now_us(), |s| s.1);
        h.fire_frame = Some((f, t0));
    }
    for e in ev.read() {
        if let co_core::GameEvent::ShotFired { .. } = e.0 {
            h.shot_events_seen += 1;
            if let Some(t0) = h.fired_at.take() {
                tel.set("input_to_shot_ms", (real.elapsed_secs_f64() - t0) * 1000.0);
            }
        }
    }
}

/// PERF: concurrent game instances share the GPU and the WindowServer; with N siblings rendering uncapped the
/// frame time of every instance balloons (measured 18 → 450 ms). Count them (executable name, not shell wrappers)
/// and read the Apple GPU "Device Utilization %" (IOAccelerator, no sudo). Called twice per run, never per frame.
fn contention_probe() -> serde_json::Value {
    if !cfg!(target_os = "macos") {
        return json!(null);
    }
    let me = std::process::id();
    let others = std::process::Command::new("ps")
        .args(["-Ao", "pid=,comm="])
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|l| {
                    let mut it = l.trim().splitn(2, char::is_whitespace);
                    let pid: u32 = it.next()?.parse().ok()?;
                    let comm = it.next()?.trim();
                    let base = comm.rsplit('/').next().unwrap_or(comm);
                    let game = base == "combat_operation" || (base.starts_with("co_") && comm.contains("/artifacts/perf/bin/"));
                    (game && pid != me).then_some(pid)
                })
                .count()
        })
        .unwrap_or(0);
    let gpu = std::process::Command::new("ioreg")
        .args(["-r", "-d", "1", "-w", "0", "-c", "IOAccelerator"])
        .output()
        .ok()
        .and_then(|o| {
            let txt = String::from_utf8_lossy(&o.stdout).into_owned();
            let key = "\"Device Utilization %\"=";
            let at = txt.find(key)? + key.len();
            txt[at..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().ok()
        });
    json!({"other_instances": others, "gpu_util_pct": gpu})
}

/// QA `god`: refill the player before damage is applied (CoSet::Script).
fn god_refill(h: Res<HarnessState>, mut q: Query<&mut Health, With<Player>>) {
    if !h.scenario.god {
        return;
    }
    for mut hp in &mut q {
        if hp.alive && hp.hp < hp.max * 0.5 {
            hp.hp = hp.max;
            hp.regen_cap = hp.max;
        }
    }
}

/// QA `god`: revive after damage (between CoSet::Damage and CoSet::Destruction).
fn god_revive(mut h: ResMut<HarnessState>, mut q: Query<&mut Health, With<Player>>, mut tel: ResMut<Telemetry>) {
    if !h.scenario.god {
        return;
    }
    for mut hp in &mut q {
        if !hp.alive || hp.hp < 1.0 {
            hp.alive = true;
            hp.hp = hp.hp.max(1.0);
            h.god_saves += 1;
            tel.set("harness_god_saves", h.god_saves as f64);
        }
    }
}

fn set_stamp(h: &mut HarnessState, span: &'static str) {
    let now = Instant::now();
    if let Some(last) = h.set_last {
        if h.frame > 30 {
            let us = now.duration_since(last).as_micros() as f32;
            h.set_us.entry(span).or_insert_with(|| Vec::with_capacity(4096)).push(us);
        }
    }
    h.set_last = Some(now);
}

/// PERF: start of the main schedule (`First`).
fn frame_begin(mut h: ResMut<HarnessState>) {
    let now = Instant::now();
    h.set_last = Some(now);
    if let Some(end) = h.last_frame_end {
        if h.frame > 30 {
            let g = now.duration_since(end).as_micros() as f32;
            h.gap_us.push(g);
        }
    }
    h.frame_begin = Some(now);
}

/// PERF: end of the main schedule (`Last`): main-world CPU time of this frame.
fn frame_end(mut h: ResMut<HarnessState>) {
    let now = Instant::now();
    if let Some(b) = h.frame_begin {
        if h.frame > 30 {
            let us = now.duration_since(b).as_micros() as f32;
            h.main_us.push(us);
        }
    }
    h.last_frame_end = Some(now);
    set_stamp(&mut h, "post_update_to_last");
}

/// PERF: the harness window often opens behind the terminal (unfocused). Ask the OS to focus it
/// (winit `focus_window` = activate app + make key) a few times early in the run. `CO_FOCUS=0` disables.
fn request_focus(mut h: ResMut<HarnessState>, pacing: Option<Res<crate::PacingConfig>>, mut win: Query<&mut Window, With<PrimaryWindow>>) {
    if !pacing.is_none_or(|p| p.force_focus) || h.focus_requests >= 3 {
        return;
    }
    let Ok(mut w) = win.single_mut() else { return };
    // Frames 3, 63, 123: only when the window reports unfocused (reading does not mark it changed).
    if h.frame >= 3 && (h.frame - 3) % 60 == 0 && !w.focused {
        w.focused = true;
        h.focus_requests += 1;
    }
}

/// Render world: which sim frame this extraction carries, and when extraction began.
#[derive(Resource, Default)]
struct RenderFrameMark {
    frame: u64,
    extract_at: Option<Instant>,
    views_at: Option<Instant>,
    prepared_at: Option<Instant>,
}

fn extract_frame_mark(h: Extract<Option<Res<HarnessState>>>, mut m: ResMut<RenderFrameMark>) {
    m.frame = h.as_ref().map_or(0, |h| h.sim_frame);
    m.extract_at = Some(Instant::now());
}

fn stamp_views(mut m: ResMut<RenderFrameMark>) {
    m.views_at = Some(Instant::now());
}

fn stamp_prepared(mut m: ResMut<RenderFrameMark>) {
    m.prepared_at = Some(Instant::now());
}

/// Runs in `RenderSet::Cleanup`, i.e. after `render_system` submitted and called `present()`.
fn stamp_present(m: Res<RenderFrameMark>) {
    let now = Instant::now();
    let span = |a: Option<Instant>, b: Option<Instant>| match (a, b) {
        (Some(a), Some(b)) if b >= a => b.duration_since(a).as_micros() as u64,
        _ => 0,
    };
    let st = PresentStamp {
        frame: m.frame,
        at: now_us(),
        total_us: span(m.extract_at, Some(now)),
        acquire_us: span(m.extract_at, m.views_at),
        prepare_us: span(m.views_at, m.prepared_at),
        render_us: span(m.prepared_at, Some(now)),
    };
    if let Ok(mut q) = PRESENTED.lock() {
        if q.len() < 256 {
            q.push_back(st);
        }
    }
}

fn stats(v: &[f32]) -> serde_json::Value {
    if v.is_empty() {
        return json!(null);
    }
    let mut v = v.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pct = |p: f32| v[((v.len() - 1) as f32 * p).round() as usize];
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    json!({"n": v.len(), "mean": mean, "p50": pct(0.5), "p95": pct(0.95), "p99": pct(0.99), "max": v[v.len() - 1]})
}

fn frame_stats(ms: &[f32]) -> serde_json::Value {
    if ms.is_empty() {
        return json!(null);
    }
    let mut v = ms.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pct = |p: f32| v[((v.len() - 1) as f32 * p).round() as usize];
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    json!({
        "frames": v.len(),
        "fps_mean": 1000.0 / mean,
        "ms_mean": mean, "ms_p50": pct(0.5), "ms_p95": pct(0.95), "ms_p99": pct(0.99), "ms_max": v[v.len()-1],
        "over_16_8ms": v.iter().filter(|&&x| x > 16.8).count(),
        "over_33ms": v.iter().filter(|&&x| x > 33.0).count(),
    })
}

fn write_summary(h: &HarnessState, args: &Args, pacing: Option<&crate::PacingConfig>, tel: &Telemetry, level: Option<&LevelInfo>) {
    let end = contention_probe();
    let others = |v: &serde_json::Value| v["other_instances"].as_u64().unwrap_or(0);
    let valid = others(&h.contention_start) == 0 && others(&end) == 0 && h.contention_start["gpu_util_pct"].as_u64().unwrap_or(0) < 30;
    if !valid {
        println!("[harness] WARNING: {} / {} other game instances at start / end, GPU {}% busy before start: frame times are \
                  NOT valid perf evidence (report your *_us counters instead)", others(&h.contention_start), others(&end),
                 h.contention_start["gpu_util_pct"]);
    }
    let counters_us: serde_json::Map<String, serde_json::Value> = h.us.iter().map(|(k, v)| (k.clone(), stats(v))).collect();
    let s = json!({ "frames_total": h.frame, "shots": h.shot_idx, "duration": h.t,
                    "frame_time": frame_stats(&h.frame_ms), "shot_events": h.shot_events_seen,
                    "args": {"scenario": args.scenario, "mission": args.mission, "night": args.night, "stress": args.stress,
                             "no_hud": args.no_hud, "width": args.width, "height": args.height, "vsync": args.vsync},
                    "pacing": pacing.map(|p| json!({"update_mode": p.update_mode, "app_nap_disabled": p.app_nap_disabled,
                                                   "force_focus": p.force_focus, "pipelined": p.pipelined,
                                                   "frame_latency": p.frame_latency})),
                    "window": {"focused_frames": h.focused_frames, "unfocused_frames": h.unfocused_frames,
                               "occluded_frames": h.occluded_frames, "focus_requests": h.focus_requests},
                    "main_update_us": stats(&h.main_us), "gap_us": stats(&h.gap_us), "render_cpu_us": stats(&h.render_us),
                    "render_acquire_us": stats(&h.acquire_us), "render_prepare_us": stats(&h.prepare_us),
                    "render_encode_present_us": stats(&h.encode_us),
                    "input_to_present_ms": stats(&h.lat_ms), "input_to_present_frames": stats(&h.lat_frames),
                    "fire_to_present_ms": stats(&h.fire_to_present_ms),
                    "counters_us": counters_us, "counters_final": tel.counters,
                    "sets_us": h.set_us.iter().map(|(k, v)| (k.to_string(), stats(v))).collect::<serde_json::Map<_, _>>(),
                    "contention": {"start": h.contention_start, "end": end, "valid_perf": valid},
                    "level": level.map(|l| json!({"mission": l.mission_id, "name": l.name, "year": l.era_year, "night": l.is_night})) });
    println!("[harness] SUMMARY {s}");
    if let Some(dir) = &h.dir {
        let _ = std::fs::write(dir.join("summary.json"), serde_json::to_string_pretty(&s).unwrap());
    }
}
