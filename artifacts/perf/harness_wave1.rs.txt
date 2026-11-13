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
//! Each key holds until the next key's `t`. `look` is radians/second (x = yaw right,
//! y = pitch up). `aim_at` steers the view toward a target every frame.
//! Output: `<shots>/NNN_TTT.Ts.png`, `<shots>/metrics.jsonl` (one line per shot),
//! `<shots>/summary.json` (whole-run frame time stats).
use crate::cli::Args;
use crate::state::*;
use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use serde::Deserialize;
use serde_json::json;
use std::io::Write;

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
    #[serde(default)]
    pub reload: bool,
    #[serde(default)]
    pub slot: Option<u8>,
    #[serde(default)]
    pub lean: f32,
    #[serde(default)]
    pub thermal: bool,
    #[serde(default)]
    pub aim_at: Option<String>,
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
        })
        .add_systems(Update, script_intent.in_set(CoSet::Script))
        .add_systems(Update, (record_and_capture, latency_probe).in_set(CoSet::Harness));
    }
}

fn active_key(sc: &Scenario, t: f32) -> Key {
    let mut k = Key::default();
    for key in &sc.keys {
        if key.t <= t {
            k = key.clone();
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
) {
    let dt = time.delta_secs();
    let t = h.t;
    let k = active_key(&h.scenario, t);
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
    it.thermal_toggle = k.thermal && !prev.thermal;
    it.lean = k.lean;
    if k.slot != prev.slot {
        it.weapon_slot = k.slot;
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
    if let (Some(g), Ok((aim, ptf))) = (k.goto, player.single()) {
        let to = Vec3::from(g) - ptf.translation();
        let flat = Vec2::new(to.x, to.z);
        if flat.length() > 0.5 {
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
    player: Query<(&Transform, Option<&Kinematics>, Option<&AimState>, Option<&Health>, Option<&Stress>, Option<&LoadoutView>), With<Player>>,
    bots: Query<&Health, With<Bot>>,
    all: Query<Entity>,
    fx: Res<CameraFx>,
    tel: Res<Telemetry>,
    level: Option<Res<LevelInfo>>,
    mut exit: EventWriter<AppExit>,
) {
    let dt_ms = time.delta_secs() * 1000.0;
    h.frame += 1;
    // Boot frames (shader compile, pipeline warmup) are excluded from the stats
    // and the scenario clock does not start until they are over.
    if h.frame <= 30 {
        return;
    }
    h.frame_ms.push(dt_ms);
    h.window_ms.push(dt_ms);
    h.t += time.delta_secs();
    let duration = args.duration_override.or(h.scenario.duration).unwrap_or(args.duration);
    let every = h.scenario.shot_every.unwrap_or(args.shot_every);

    if let Some(at) = h.exit_at {
        if h.t >= at {
            write_summary(&h);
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
        let key = active_key(&h.scenario, tnow);
        let mut line = json!({
            "shot": idx, "t": tnow, "frame": h.frame,
            "label": key.label,
            "window": stats,
            "entities": all.iter().count(),
            "bots_alive": bots.iter().filter(|b| b.alive).count(),
            "fx": {"trauma": fx.trauma, "suppression": fx.suppression, "flash": fx.flash,
                    "eye_adaptation": fx.eye_adaptation, "thermal": fx.thermal},
            "counters": tel.counters,
            "level": level.as_ref().map(|l| json!({"mission": l.mission_id, "name": l.name, "year": l.era_year, "night": l.is_night})),
        });
        if let Ok((tf, kin, aim, hp, st, lo)) = player.single() {
            line["player"] = json!({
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
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(png));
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
    for e in ev.read() {
        if let co_core::GameEvent::ShotFired { .. } = e.0 {
            h.shot_events_seen += 1;
            if let Some(t0) = h.fired_at.take() {
                tel.set("input_to_shot_ms", (real.elapsed_secs_f64() - t0) * 1000.0);
            }
        }
    }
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

fn write_summary(h: &HarnessState) {
    let s = json!({ "frames_total": h.frame, "shots": h.shot_idx, "duration": h.t,
                    "frame_time": frame_stats(&h.frame_ms), "shot_events": h.shot_events_seen });
    println!("[harness] SUMMARY {s}");
    if let Some(dir) = &h.dir {
        let _ = std::fs::write(dir.join("summary.json"), serde_json::to_string_pretty(&s).unwrap());
    }
}
