//! FX6 (wave 5b) — E3 condition-linked effects and the wave-5 world events, all through the pooled particles of
//! `FxState`:
//!   * weather / temperature: rain splash crowns round the camera (Rain/Storm levels), breath puffs from every face
//!     near the camera on cold levels (ambient <= 6 C), drifting dust motes on hot ones (>= 28 C), footstep puffs by
//!     condition (splash / snow / dust);
//!   * barrel smoke from ARMS' `WeaponHeat.heat01` (wisp rate ~ heat^1.6, darker + an era HISS on over-heat);
//!   * `Explosion` (fireball, smoke column, debris, ground dust ring, era word, impact frame), `Ignite` (pool fire or
//!     fuel jet emitters with flame tongues, embers, dark smoke), `GlassBreak` (shards by pane size, crack, crunch),
//!     `KickHit` (impact star, motion streaks, era word, impact frame), `EntranceTrigger` (comic cut-in + focus lines),
//!     `RobotState` part loss (spark burst, oil, impact frame) and sparks/oil from the stumps while it fights;
//!   * E2 decisions: headshots / big hits / explosions / kicks / robot parts -> `ImpactFrame` + hit-stop.
//! QA hooks (FX-side only, no gameplay event is sent): `CO_FX6_TEST=explosion@2,kick@3,...` (kinds: explosion, kick,
//! glass, crack, crunch, ignite, jet, robot, entrance, headshot) fire the FX handler on the aim point at app time t;
//! `CO_FX6_TEST_HEAT=<0..1>` = player barrel heat when ARMS has not attached `WeaponHeat` yet (display only).
use super::comic::{self, begin_impact, era_word, ComicFx, Sfx};
use super::letters;
use super::{emit_outlined, ink_star, rand_dir, spawn_impact, FxInk, FxRng, FxShape, FxState, ImpactKind as PKind, Particle, Word};
use crate::state::*;
use bevy::prelude::*;
use co_core::events::NoiseKind;
use co_core::{CueId, GameEvent, RobotPart, Rng};
use co_world::{EntranceKind, Weather};
use std::time::Instant;

/// Weather of the running level (CANON by mission id; range / proving ground = Clear).
pub fn level_weather(mission_id: u32) -> Weather {
    co_world::CANON.iter().find(|c| c.0 == mission_id).map(|c| c.7).unwrap_or(Weather::Clear)
}

/// R1: what falls from the sky at (x, z) lands on the topmost thing there. None = the camera would not see it: that is a roof
/// over its head. Row off: the wave 6 ground under the camera.
fn sky_floor(solids: &WorldSolids, x: f32, z: f32, eye: Vec3) -> Option<f32> {
    if w8_off("R1") {
        return Some(solids.ground_height(x, z, eye.y + 3.0));
    }
    let g = solids.ground_height(x, z, 1.0e4);
    (g < eye.y + 0.4).then_some(g)
}

/// R1: breath shows out of doors, and in a building only under bare sheet metal: a shed, a wagon, nothing with a stove.
fn breath_shows(solids: &WorldSolids, mouth: Vec3) -> bool {
    if w8_off("R1") {
        return true;
    }
    let law = co_core::enclosure::EnclosureLaw::default();
    let mut p = co_core::enclosure::Probe::default();
    let level = p.step(&law, mouth, co_core::enclosure::RAYS, 0.0, |o, d, m| solids.raycast(&co_core::Ray { origin: o, dir: d }, m).map(|h| h.1.t_enter));
    level < 0.6 || solids.raycast(&co_core::Ray { origin: mouth, dir: Vec3::Y }, 25.0).is_some_and(|(i, _)| solids.solids[i].material == co_core::MaterialId::SheetMetal)
}

pub fn is_wet(w: Weather) -> bool {
    matches!(w, Weather::Rain | Weather::Storm)
}

/// Breath shows at or below this ambient (deg C).
pub const BREATH_MAX_C: f32 = 6.0;
/// Heat dust / shimmer from this ambient (deg C).
pub const HOT_MIN_C: f32 = 28.0;

/// Rain splash crowns per second round the camera.
pub fn rain_rate(w: Weather) -> f32 {
    match w {
        Weather::Rain => 45.0,
        Weather::Storm => 80.0,
        _ => 0.0,
    }
}

/// Breath period (s) by gait: a sprinting agent pants.
pub fn breath_period(sprinting: bool, ambient_c: f32) -> f32 {
    let base = if sprinting { 1.3 } else { 3.2 };
    // colder = bigger, more frequent clouds
    base * (1.0 - ((BREATH_MAX_C - ambient_c) / 30.0).clamp(0.0, 0.3))
}

/// Barrel smoke wisps per second at heat 0..1 (none below 0.15).
pub fn wisp_rate(heat01: f32, overheated: bool) -> f32 {
    if overheated {
        return 18.0;
    }
    if heat01 < 0.15 {
        return 0.0;
    }
    12.0 * ((heat01 - 0.15) / 0.85).clamp(0.0, 1.0).powf(1.6)
}

/// Shards thrown by a pane of `size` (m) — crack-only panes throw a few.
pub fn glass_shards(size: Vec2, crack_only: bool) -> usize {
    if crack_only {
        return 3;
    }
    ((8.0 + size.x * size.y * 10.0) as usize).clamp(8, 26)
}

/// Impact-frame strength of a blast seen from `dist` m (0 = too far for one).
pub fn blast_strength(dist: f32, radius: f32) -> f32 {
    let reach = 30.0 + radius * 4.0;
    if dist > reach { 0.0 } else { (1.15 - dist / reach).clamp(0.25, 1.0) }
}

#[derive(Clone, Copy, Debug)]
pub struct Fire {
    pub pos: Vec3,
    pub radius: f32,
    pub left: f32,
    pub jet: Option<Vec3>,
    pub acc_flame: f32,
    pub acc_smoke: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestKind {
    Explosion,
    Kick,
    Glass,
    Crack,
    Crunch,
    Ignite,
    Jet,
    Robot,
    Entrance,
    Headshot,
}

pub fn parse_tests(s: &str) -> Vec<(TestKind, f32)> {
    s.split(',')
        .filter_map(|it| {
            let (k, t) = it.trim().split_once('@')?;
            let kind = match k {
                "explosion" => TestKind::Explosion,
                "kick" => TestKind::Kick,
                "glass" => TestKind::Glass,
                "crack" => TestKind::Crack,
                "crunch" => TestKind::Crunch,
                "ignite" => TestKind::Ignite,
                "jet" => TestKind::Jet,
                "robot" => TestKind::Robot,
                "entrance" => TestKind::Entrance,
                "headshot" => TestKind::Headshot,
                _ => return None,
            };
            Some((kind, t.parse().ok()?))
        })
        .collect()
}

#[derive(Resource, Default)]
pub struct FxWorld5 {
    pub init: bool,
    pub weather: Option<Weather>,
    pub ambient_c: f32,
    pub night: bool,
    pub fires: Vec<Fire>,
    pub robots: Vec<(Entity, [bool; RobotPart::COUNT])>,
    pub menaced: Vec<Entity>,
    pub robot_acc: f32,
    pub rain_acc: f32,
    pub dust_acc: f32,
    pub breath_next: Vec<(u32, f32)>,
    pub wisp_acc: Vec<(u32, f32, bool)>,
    pub tests: Vec<(TestKind, f32)>,
    pub test_heat: Option<f32>,
    // ---- counters
    pub explosions: u64,
    pub fireball_particles: u64,
    pub fires_started: u64,
    pub fire_particles: u64,
    pub glass_breaks: u64,
    pub glass_cracks: u64,
    pub glass_crunch: u64,
    pub kicks: u64,
    pub robot_bursts: u64,
    pub robot_sparks: u64,
    pub oil_drops: u64,
    pub entrances: u64,
    pub rain_splashes: u64,
    pub breath_puffs: u64,
    pub dust_motes: u64,
    pub step_puffs: u64,
    pub barrel_wisps: u64,
    pub overheat_hiss: u64,
    pub heat_seen: f32,
    pub mag_drops_seen: u64,
    pub mag_words: u64,
    pub windup_prev: f32,
    pub windups: u64,
    pub glow_t: f32,
    pub glow_sparks: u64,
    pub us: f32,
}

fn era_say(st: &mut FxState, cx: &mut ComicFx, ev: Sfx, seed: u32, w: Word) {
    let text = era_word(cx.era, ev, seed);
    cx.era_words += 1;
    let (cue, text) = letters::cue_of_sfx(st, ev, text, seed);
    st.say(Word { text, cue: Some(cue), ..w });
}

pub fn fireball(st: &mut FxState, rng: &mut Rng, pos: Vec3, radius: f32, floor: f32) -> u64 {
    let before = st.spawned_total;
    let k = (radius / 3.0).clamp(0.5, 2.5);
    ink_star(st, pos + Vec3::Y * 0.6 * k, 2.2 * k, 0.3, FxInk::Flash);
    for i in 0..12 {
        let d = rand_dir(rng);
        let d = Vec3::new(d.x, d.y.abs() * 0.8 + 0.2, d.z).normalize();
        let ink = [FxInk::Fire, FxInk::Flash, FxInk::Spark][i % 3];
        emit_outlined(
            st,
            Particle {
                shape: FxShape::Disc, ink, pos: pos + Vec3::Y * 0.4 * k, vel: d * rng.range(3.0, 6.0) * k, drag: 3.0, life: rng.range(0.45, 0.8),
                size: rng.range(0.5, 0.9) * k, grow: 1.7, max_ang: 100.0, ..default()
            },
            1.12,
        );
    }
    // smoke column: dark rolling puffs that rise and stay (cloud = never stolen by the pool)
    for i in 0..8 {
        let d = rand_dir(rng);
        st.emit(Particle {
            shape: FxShape::Disc, ink: if i % 2 == 0 { FxInk::SmokeDark } else { FxInk::SmokeShade },
            pos: pos + Vec3::new(d.x * 0.6, 0.8 + i as f32 * 0.35, d.z * 0.6) * k, vel: Vec3::new(d.x * 0.4, rng.range(1.2, 2.4), d.z * 0.4) * k.sqrt(),
            drag: 0.8, life: rng.range(3.0, 4.5), size: rng.range(0.7, 1.1) * k, grow: 2.4, roll: rng.range(0.0, 6.3), max_ang: 100.0, cloud: true, ..default()
        });
    }
    // debris and a ground dust ring
    for _ in 0..8 {
        let d = rand_dir(rng);
        st.emit(Particle {
            shape: FxShape::Quad, ink: FxInk::Chip, pos: pos + Vec3::Y * 0.3, vel: Vec3::new(d.x, d.y.abs() + 0.6, d.z) * rng.range(5.0, 9.0) * k.sqrt(),
            grav: 1.0, drag: 0.3, life: rng.range(0.9, 1.4), size: rng.range(0.05, 0.1), roll: rng.range(0.0, 6.3), spin: rng.range(-14.0, 14.0), floor, bounce: 0.3, ..default()
        });
    }
    let g = if floor.is_finite() { floor } else { pos.y };
    for i in 0..10 {
        let a = i as f32 / 10.0 * std::f32::consts::TAU + rng.range(-0.2, 0.2);
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        emit_outlined(
            st,
            Particle { shape: FxShape::Disc, ink: FxInk::Dust, pos: Vec3::new(pos.x, g + 0.2, pos.z) + out * 0.5, vel: out * rng.range(4.0, 6.5) * k.sqrt() + Vec3::Y * 0.3, drag: 3.0, life: 0.9, size: 0.35 * k, grow: 2.2, ..default() },
            1.15,
        );
    }
    st.spawned_total - before
}

/// Fuel-tank jet length (PROPS: a long sideways tongue, 3.2 m).
pub const JET_LEN_M: f32 = 3.2;

fn flame(st: &mut FxState, rng: &mut Rng, f: &Fire, cam_rot: Quat) {
    if let Some(j) = f.jet {
        // a stretched tongue laid along the jet, thick at the nozzle, thinning out to 3.2 m
        let j = j.normalize_or(Vec3::X);
        let s = rng.f32().powf(0.7) * JET_LEN_M;
        let k = 1.0 - s / JET_LEN_M;
        let ink = if rng.f32() < 0.5 { FxInk::Fire } else { FxInk::Flash };
        emit_outlined(
            st,
            Particle {
                shape: FxShape::Quad, ink, pos: f.pos + j * s + rand_dir(rng) * 0.05, vel: j * rng.range(2.0, 3.5) + Vec3::Y * 0.4, drag: 2.0, life: rng.range(0.12, 0.22),
                size: 0.2 + 0.25 * k, stretch: 3.4, roll: super::roll_along(j, cam_rot), grow: 0.7, ..default()
            },
            1.3,
        );
        return;
    }
    let (base, vel) = {
        let a = rng.range(0.0, std::f32::consts::TAU);
        let r = f.radius * rng.f32().sqrt();
        (f.pos + Vec3::new(a.cos() * r, 0.05, a.sin() * r), Vec3::Y * rng.range(1.4, 2.8) + rand_dir(rng) * 0.3)
    };
    let ink = match (rng.f32() * 3.0) as u32 % 3 {
        0 => FxInk::Fire,
        1 => FxInk::Flash,
        _ => FxInk::Spark,
    };
    let size = rng.range(0.35, 0.65) * f.radius.max(0.5).sqrt();
    emit_outlined(
        st,
        Particle { shape: FxShape::Tri, ink, pos: base, vel, drag: 1.5, life: rng.range(0.3, 0.55), size, grow: 0.35, stretch: 1.7, roll: rng.range(-0.4, 0.4), spin: rng.range(-2.0, 2.0), ..default() },
        1.25,
    );
}

fn breath(st: &mut FxState, rng: &mut Rng, mouth: Vec3, fwd: Vec3, big: f32) {
    for k in 0..3 {
        emit_outlined(
            st,
            Particle {
                shape: FxShape::Disc, ink: FxInk::Smoke, pos: mouth + fwd * (0.05 + 0.04 * k as f32), vel: fwd * rng.range(0.45, 0.8) + Vec3::Y * 0.12 + rand_dir(rng) * 0.05,
                drag: 2.2, life: rng.range(0.9, 1.3), size: 0.045 * big, grow: 3.6, ..default()
            },
            1.15,
        );
    }
}

fn wisp(st: &mut FxState, rng: &mut Rng, muzzle: Vec3, heat: f32, overheated: bool) {
    let ink = if overheated { FxInk::SmokeShade } else { FxInk::Smoke };
    emit_outlined(
        st,
        Particle {
            shape: FxShape::Disc, ink, pos: muzzle + Vec3::Y * 0.02, vel: Vec3::Y * rng.range(0.45, 0.9) + rand_dir(rng) * 0.08, drag: 1.4,
            life: rng.range(1.0, 1.6), size: 0.022 * (1.0 + heat), grow: 3.8, roll: rng.range(0.0, 6.3), spin: rng.range(-1.5, 1.5), ..default()
        },
        1.15,
    );
}

fn glass(st: &mut FxState, rng: &mut Rng, pos: Vec3, normal: Vec3, size: Vec2, crack_only: bool, floor: f32) {
    let n = normal.normalize_or(Vec3::Z);
    let count = glass_shards(size, crack_only);
    for _ in 0..count {
        let r = rand_dir(rng);
        let spread = Vec3::new(r.x * size.x * 0.5, r.y * size.y * 0.5, r.z * 0.1);
        emit_outlined(
            st,
            Particle {
                shape: FxShape::Tri, ink: FxInk::Glass, pos: pos + spread * if crack_only { 0.2 } else { 1.0 }, vel: n * rng.range(1.0, 3.5) + r * 1.2, grav: 1.0, drag: 0.2,
                life: rng.range(0.5, 0.9), size: rng.range(0.05, 0.12), roll: rng.range(0.0, 6.3), spin: rng.range(-22.0, 22.0), floor, bounce: 0.12, ..default()
            },
            1.2,
        );
    }
    // glint star on the break point
    ink_star(st, pos + n * 0.05, if crack_only { 0.18 } else { 0.32 }, 0.18, FxInk::Core);
}

fn oil(st: &mut FxState, rng: &mut Rng, pos: Vec3, floor: f32, n: usize) {
    for _ in 0..n {
        let r = rand_dir(rng);
        st.emit(Particle {
            shape: FxShape::Disc, ink: FxInk::Oil, pos, vel: Vec3::new(r.x, r.y.abs(), r.z) * rng.range(1.0, 2.5), grav: 1.0, drag: 0.4, life: rng.range(0.7, 1.1),
            size: rng.range(0.04, 0.07), grow: 1.4, floor, ..default()
        });
    }
}

/// Wave-5 world events, impact-frame decisions, QA hooks.
#[allow(clippy::too_many_arguments)]
pub fn fx_w5_events(
    real: Res<Time<Real>>,
    time: Res<Time>,
    mut sim: EventReader<SimEvent>,
    mut ev: (EventReader<Explosion>, EventReader<Ignite>, EventReader<GlassBreak>, EventReader<KickHit>, EventReader<EntranceTrigger>),
    mut out: EventWriter<ImpactFrame>,
    mut st: ResMut<FxState>,
    mut rng: ResMut<FxRng>,
    mut cx: ResMut<ComicFx>,
    mut w: ResMut<FxWorld5>,
    mut budget: ResMut<FlashBudget>,
    res: (Res<WorldSolids>, Res<Palette>, Res<SettingsView>, Res<LevelInfo>),
    cam: Query<&GlobalTransform, With<MainCamera>>,
    player: Query<(&Actor, &AimState, &GlobalTransform), With<Player>>,
    robots: Query<(Entity, &RobotState, &GlobalTransform, Option<&HitboxSet>)>,
) {
    let t0 = Instant::now();
    let (solids, palette, settings, level) = res;
    let (st, rng, cx, w) = (&mut *st, &mut rng.0, &mut *cx, &mut *w);
    if !w.init {
        w.init = true;
        w.weather = Some(level_weather(level.mission_id));
        // the level's own ambient (SETS5 may override the climate seed, e.g. M10 38 C), else the climate table
        w.ambient_c = co_world::maps::level(level.mission_id).map(|l| l.ambient_c).unwrap_or(co_world::maps::climate(level.mission_id).0);
        w.night = level.is_night;
        w.tests = std::env::var("CO_FX6_TEST").ok().map(|s| parse_tests(&s)).unwrap_or_default();
        w.test_heat = std::env::var("CO_FX6_TEST_HEAT").ok().and_then(|v| v.parse().ok());
    }
    if cx.off {
        sim.clear();
        for _ in ev.0.read() {}
        for _ in ev.1.read() {}
        for _ in ev.2.read() {}
        for _ in ev.3.read() {}
        for _ in ev.4.read() {}
        return;
    }
    let now = real.elapsed_secs();
    let panels = settings.comic_panels;
    let cam_pos = cam.single().map(|g| g.translation()).unwrap_or(Vec3::ZERO);
    let pl = player.single().ok();
    let pid = pl.map(|p| p.0.id);
    let (ink, paper, red, yellow) = (palette.ink, palette.paper, palette.accents[0], palette.accents[1]);
    let seed = (now * 1000.0) as u32;
    let mut emit = |e: Option<ImpactFrame>| {
        if let Some(e) = e {
            out.write(e);
        }
    };
    // ---- QA hooks: FX handlers on the aim point
    let mut fake_expl: Vec<(Vec3, f32)> = Vec::new();
    let mut fake_ignite: Vec<(Vec3, f32, Option<Vec3>)> = Vec::new();
    let mut fake_glass: Vec<(Vec3, Vec3, bool, bool)> = Vec::new();
    let mut fake_kick: Vec<Vec3> = Vec::new();
    let mut fake_robot: Vec<Vec3> = Vec::new();
    let mut fake_entrance: Vec<Vec3> = Vec::new();
    if let Some((_, aim, gt)) = pl {
        let eye = gt.translation() + Vec3::Y * 1.5;
        let to = aim.target_point - eye;
        let dir = to.normalize_or(Vec3::NEG_Z);
        let at = |d: f32| eye + dir * to.length().clamp(d.min(2.0), d);
        let app = time.elapsed_secs();
        let due: Vec<TestKind> = w.tests.iter().filter(|(_, t)| app >= *t).map(|(k, _)| *k).collect();
        w.tests.retain(|(_, t)| app < *t);
        for k in due {
            let p = at(12.0);
            let g = solids.ground_height(p.x, p.z, p.y + 0.5);
            match k {
                TestKind::Explosion => fake_expl.push((Vec3::new(p.x, g, p.z), 4.0)),
                TestKind::Kick => fake_kick.push(at(1.2)),
                TestKind::Glass => fake_glass.push((at(5.0), -dir, false, false)),
                TestKind::Crack => fake_glass.push((at(5.0), -dir, true, false)),
                TestKind::Crunch => fake_glass.push((gt.translation() + Vec3::Y * 0.05, Vec3::Y, false, true)),
                TestKind::Ignite => fake_ignite.push((Vec3::new(p.x, g, p.z), 1.0, None)),
                TestKind::Jet => fake_ignite.push((at(6.0), 0.4, Some(Vec3::new(dir.z, 0.3, -dir.x)))),
                TestKind::Robot => fake_robot.push(at(6.0)),
                TestKind::Entrance => fake_entrance.push(Vec3::new(p.x, g, p.z)),
                TestKind::Headshot => emit(begin_impact(cx, &mut budget, now, ImpactKind::Headshot, 1.0, Some(at(8.0)), panels)),
            }
        }
    }
    // ---- E2 decisions from the sim bus (BodyHit / explosion noise) + condition footsteps
    let mut had_blast = !fake_expl.is_empty();
    let wx = w.weather.unwrap_or(Weather::Clear);
    let mut blasts: Vec<(Vec3, f32)> = Vec::new();
    for e in sim.read() {
        match &e.0 {
            GameEvent::BodyHit { pos, part, shooter, victim, damage, energy_j, .. } => {
                if Some(*shooter) == pid && part.is_headshot() {
                    emit(begin_impact(cx, &mut budget, now, ImpactKind::Headshot, 1.0, Some(*pos), panels));
                } else if Some(*shooter) == pid && (*damage >= 60.0 || *energy_j >= 3000.0) {
                    emit(begin_impact(cx, &mut budget, now, ImpactKind::BigHit, 0.6, Some(*pos), panels));
                } else if Some(*victim) == pid && *damage >= 35.0 {
                    emit(begin_impact(cx, &mut budget, now, ImpactKind::BigHit, 0.45, None, panels));
                }
            }
            GameEvent::Noise { pos, kind: NoiseKind::Explosion, loudness, .. } => blasts.push((*pos, 2.0 + loudness * 2.0)),
            GameEvent::Noise { pos, kind: NoiseKind::Footstep, loudness, .. } if pos.distance(cam_pos) < 22.0 && *loudness > 0.15 => {
                // R1: a dry floor under a roof throws neither water nor snow nor street dust
                if !w8_off("R1") && solids.raycast(&co_core::Ray { origin: *pos + Vec3::Y * 0.3, dir: Vec3::Y }, 25.0).is_some() {
                    continue;
                }
                let hot_dry = w.ambient_c >= HOT_MIN_C && !is_wet(wx);
                let (ink_k, n) = if is_wet(wx) {
                    (FxInk::Rain, 3)
                } else if wx == Weather::Snow {
                    (FxInk::Smoke, 3)
                } else if hot_dry {
                    (FxInk::Dust, 2)
                } else {
                    continue;
                };
                w.step_puffs += 1;
                for _ in 0..n {
                    let r = rand_dir(rng);
                    let p = Particle {
                        shape: FxShape::Disc, ink: ink_k, pos: *pos + Vec3::Y * 0.04, vel: Vec3::new(r.x, 0.6 + r.y.abs(), r.z) * if ink_k == FxInk::Rain { 1.3 } else { 0.7 },
                        grav: if ink_k == FxInk::Rain { 1.0 } else { 0.0 }, drag: 2.5, life: 0.45, size: 0.05, grow: if ink_k == FxInk::Rain { 0.8 } else { 2.6 }, ..default()
                    };
                    if ink_k == FxInk::Rain { st.emit(p) } else { emit_outlined(st, p, 1.15) }
                }
            }
            GameEvent::Ignited { pos, .. } => fake_ignite.push((*pos, 0.4, None)),
            _ => {}
        }
    }
    // ---- Explosion (ARMS grenades / PROPS barrels, tanks, crates / CHAR5 robot)
    let real_expl: Vec<(Vec3, f32)> = ev.0.read().map(|e| (e.pos, e.radius)).collect();
    had_blast |= !real_expl.is_empty();
    for (pos, radius) in real_expl.into_iter().chain(fake_expl) {
        w.explosions += 1;
        // PROPS: the prop blew up before its burn ended -> its fire emitter ends with the blast
        w.fires.retain(|f| f.pos.distance(pos) > 1.5);
        let floor = solids.ground_height(pos.x, pos.z, pos.y + 0.5);
        w.fireball_particles += fireball(st, rng, pos, radius, floor);
        let k = (radius / 3.0).clamp(0.6, 2.0);
        era_say(st, cx, Sfx::Explosion, seed, Word { loud: (0.5 * radius).clamp(1.0, 3.0), dur: 0.5 + 0.12 * radius, pos: pos + Vec3::Y * 1.4 * k, life: 1.3, base: 84.0 * k.sqrt(), color: red, shadow: ink, tilt: rng.range(-0.15, 0.15), shooter: u32::MAX, ..default() });
        let s = blast_strength(pos.distance(cam_pos), radius);
        if s > 0.0 {
            emit(begin_impact(cx, &mut budget, now, ImpactKind::Explosion, s, Some(pos), panels));
        }
    }
    // old-style blasts (noise only, e.g. COMBAT grenades) still get an impact frame when no Explosion event came
    if !had_blast {
        for (pos, radius) in blasts {
            let s = blast_strength(pos.distance(cam_pos), radius);
            if s > 0.0 {
                emit(begin_impact(cx, &mut budget, now, ImpactKind::Explosion, s, Some(pos), panels));
            }
        }
    }
    // ---- Ignite: fire emitters
    let ign: Vec<(Vec3, f32, f32, Option<Vec3>)> = ev.1.read().map(|e| (e.pos, e.radius, e.seconds, e.jet_dir)).collect();
    for (pos, radius, seconds, jet) in ign.into_iter().chain(fake_ignite.into_iter().map(|(p, r, j)| (p, r, 6.0, j))) {
        w.fires_started += 1;
        if w.fires.len() >= 12 {
            w.fires.remove(0);
        }
        w.fires.push(Fire { pos, radius: radius.max(0.2), left: seconds.max(0.5), jet, acc_flame: 0.0, acc_smoke: 0.0 });
        if !st.recent_word_near(era_word(cx.era, Sfx::Fire, 0), pos, 3.0, 1.0) {
            era_say(st, cx, Sfx::Fire, 0, Word { pos: pos + Vec3::Y * 1.2, life: 1.0, base: 46.0, color: yellow, shadow: ink, tilt: rng.range(-0.2, 0.2), shooter: u32::MAX, ..default() });
        }
    }
    // ---- GlassBreak
    let gl: Vec<(Vec3, Vec3, Vec2, bool, bool)> = ev.2.read().map(|e| (e.pos, e.normal, e.size, e.crack_only, e.crunch)).collect();
    for (pos, normal, size, crack_only, crunch) in gl.into_iter().chain(fake_glass.into_iter().map(|(p, n, c, k)| (p, n, Vec2::new(1.2, 1.0), c, k))) {
        let floor = solids.ground_height(pos.x, pos.z, pos.y + 0.1);
        if crunch {
            if pos.distance(cam_pos) < 14.0 {
                w.glass_crunch += 1;
                for _ in 0..3 {
                    let r = rand_dir(rng);
                    st.emit(Particle { shape: FxShape::Tri, ink: FxInk::Glass, pos: pos + Vec3::Y * 0.03, vel: Vec3::new(r.x, 0.8, r.z), grav: 1.0, life: 0.4, size: 0.03, roll: r.x * 6.0, floor, bounce: 0.1, ..default() });
                }
                if !st.recent_word_near(era_word(cx.era, Sfx::GlassCrunch, 0), pos, 2.0, 0.5) {
                    era_say(st, cx, Sfx::GlassCrunch, seed, Word { pos: pos + Vec3::Y * 0.25, life: 0.5, base: 18.0, color: paper, shadow: ink, tilt: 0.1, shooter: u32::MAX, ..default() });
                }
            }
            continue;
        }
        glass(st, rng, pos, normal, size, crack_only, floor);
        if crack_only {
            w.glass_cracks += 1;
        } else {
            w.glass_breaks += 1;
            era_say(st, cx, Sfx::GlassBreak, seed, Word { loud: if size.x * size.y > 1.5 { 0.9 } else { 0.0 }, normal: Some(normal), pos: pos + normal * 0.3, life: 0.8, base: 44.0, color: paper, shadow: ink, tilt: rng.range(-0.25, 0.25), shooter: u32::MAX, ..default() });
        }
    }
    // ---- KickHit
    let kk: Vec<(Vec3, Vec3, bool, bool)> = ev.3.read().map(|e| (e.pos, e.dir, Some(e.by) == pid, !matches!(e.target, KickTarget::Nothing))).collect();
    for (pos, dir, mine, landed) in kk.into_iter().chain(fake_kick.into_iter().map(|p| (p, pl.map(|x| (x.1.target_point - p).normalize_or(Vec3::Z)).unwrap_or(Vec3::Z), true, true))) {
        if !landed {
            continue;
        }
        w.kicks += 1;
        let d = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::Z);
        ink_star(st, pos, 0.5, 0.2, FxInk::Core);
        // motion streaks along the push (comic impact lines)
        for i in 0..6 {
            let off = Vec3::new(-d.z, 0.0, d.x) * ((i as f32 - 2.5) * 0.09) + Vec3::Y * ((i % 3) as f32 - 1.0) * 0.08;
            st.emit(Particle { shape: FxShape::Quad, ink: FxInk::Ink, pos: pos + off, vel: d * 6.0, drag: 6.0, life: 0.18, size: 0.025, stretch: 7.0, roll: 1.5708, ..default() });
        }
        spawn_impact(st, rng, pos, -d, PKind::Dust, 3, f32::NAN);
        era_say(st, cx, Sfx::Kick, seed, Word { pos: pos + Vec3::Y * 0.4, life: 0.7, base: 52.0, color: yellow, shadow: ink, tilt: rng.range(-0.3, 0.3), shooter: u32::MAX, ..default() });
        if mine {
            emit(begin_impact(cx, &mut budget, now, ImpactKind::Kick, 0.75, Some(pos), panels));
        }
    }
    // ---- EntranceTrigger: comic cut-in + focus lines
    let en: Vec<(Vec3, EntranceKind)> = ev.4.read().map(|e| (e.pos, e.kind)).collect();
    for (pos, kind) in en.into_iter().chain(fake_entrance.into_iter().map(|p| (p, EntranceKind::Rappel))) {
        w.entrances += 1;
        cx.cutins += 1;
        cx.cutin = Some((era_word(cx.era, Sfx::Entrance(kind), 0), pos, 0.0));
        cx.cutin_caption = comic::entrance_caption(kind);
        if kind == EntranceKind::DoorBreach {
            spawn_impact(st, rng, pos + Vec3::Y, Vec3::Y, PKind::Splinters, 8, solids.ground_height(pos.x, pos.z, pos.y + 1.0));
        }
    }
    // ---- RobotState: part loss bursts
    let mut bursts: Vec<Vec3> = fake_robot;
    for (e, rs, gt, hb) in &robots {
        let prev = match w.robots.iter_mut().find(|(x, _)| *x == e) {
            Some(r) => r,
            None => {
                w.robots.push((e, rs.attached));
                continue;
            }
        };
        for part in RobotPart::ALL {
            let i = part.index();
            if prev.1[i] && !rs.attached[i] {
                let at = hb
                    .and_then(|h| h.parts.iter().find(|(b, _)| RobotPart::from_body_part(*b) == part || RobotPart::from_body_part(*b).plate() == Some(part)).map(|(_, c)| (c.a + c.b) * 0.5))
                    .unwrap_or(gt.translation() + Vec3::Y * 1.6);
                bursts.push(at);
            }
        }
        prev.1 = rs.attached;
        // first time the boss is close (< 35 m): a menace word over him (manga GOGOGO), once per robot
        if !w.menaced.contains(&e) && gt.translation().distance(cam_pos) < 35.0 {
            w.menaced.push(e);
            let p = gt.translation() + Vec3::Y * 3.6;
            era_say(st, cx, Sfx::Menace, 0, Word { pos: p, life: 2.0, base: 50.0, color: paper, shadow: ink, tilt: -0.1, shooter: u32::MAX, ..default() });
        }
    }
    for at in bursts {
        w.robot_bursts += 1;
        let floor = solids.ground_height(at.x, at.z, at.y);
        ink_star(st, at, 0.7, 0.22, FxInk::Flash);
        spawn_impact(st, rng, at, Vec3::Y, PKind::Sparks, 12, floor);
        oil(st, rng, at, floor, 6);
        w.oil_drops += 6;
        era_say(st, cx, Sfx::RobotPart, seed, Word { pos: at + Vec3::Y * 0.5, life: 0.9, base: 56.0, color: yellow, shadow: ink, tilt: rng.range(-0.25, 0.25), shooter: u32::MAX, ..default() });
        if at.distance(cam_pos) < 45.0 {
            emit(begin_impact(cx, &mut budget, now, ImpactKind::RobotPart, 0.9, Some(at), panels));
        }
    }
    w.us = t0.elapsed().as_secs_f32() * 1e6;
}

/// Per-frame emitters: fires, robot stumps, weather, breath, dust, barrel smoke.
#[allow(clippy::too_many_arguments)]
pub fn fx_conditions(
    time: Res<Time>,
    mut st: ResMut<FxState>,
    mut rng: ResMut<FxRng>,
    mut cx: ResMut<ComicFx>,
    mut w: ResMut<FxWorld5>,
    res: (Res<WorldSolids>, Res<Palette>, Res<Time<Virtual>>, Res<crate::plugins::water::Wet>),
    cam: Query<&GlobalTransform, With<MainCamera>>,
    actors: Query<(&Actor, &GlobalTransform, Option<&Kinematics>, Option<&Health>, Option<&HitboxSet>, Option<&Player>)>,
    guns: Query<(&Actor, &WeaponGrip, Option<&WeaponHeat>, Option<&Player>)>,
    robots: Query<(&RobotState, &GlobalTransform, Option<&HitboxSet>)>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = Instant::now();
    let (solids, palette, virt, water) = res;
    let (st, rng, cx, w) = (&mut *st, &mut rng.0, &mut *cx, &mut *w);
    if cx.off || !w.init || virt.is_paused() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let clock = st.clock;
    let Ok(cg) = cam.single() else { return };
    let cam_pos = cg.translation();
    let fwd = cg.forward().as_vec3();
    let cam_rot = cg.compute_transform().rotation;
    let yaw = fwd.x.atan2(fwd.z);
    let wx = w.weather.unwrap_or(Weather::Clear);
    // ---- fires
    let mut fires = std::mem::take(&mut w.fires);
    for f in fires.iter_mut() {
        f.left -= dt;
        let fade = (f.left / 1.5).clamp(0.2, 1.0);
        f.acc_flame += dt * (14.0 + 22.0 * f.radius) * fade * if f.jet.is_some() { 3.0 } else { 1.0 };
        while f.acc_flame >= 1.0 {
            f.acc_flame -= 1.0;
            flame(st, rng, f, cam_rot);
            w.fire_particles += 2;
        }
        f.acc_smoke += dt * 3.0 * fade;
        while f.acc_smoke >= 1.0 {
            f.acc_smoke -= 1.0;
            let top = f.pos + Vec3::Y * (0.8 + f.radius);
            st.emit(Particle {
                shape: FxShape::Disc, ink: FxInk::SmokeDark, pos: top + rand_dir(rng) * 0.2, vel: Vec3::Y * rng.range(0.8, 1.5) + rand_dir(rng) * 0.2, drag: 0.8,
                life: rng.range(2.0, 3.0), size: 0.3 + 0.3 * f.radius, grow: 3.0, roll: rng.range(0.0, 6.3), max_ang: 100.0, ..default()
            });
            if rng.f32() < 0.6 {
                st.emit(Particle { shape: FxShape::Quad, ink: FxInk::Spark, pos: f.pos + Vec3::Y * 0.3, vel: Vec3::Y * rng.range(2.0, 3.5) + rand_dir(rng) * 0.6, drag: 1.0, life: 0.8, size: 0.02, stretch: 2.0, grow: 0.4, ..default() });
            }
            w.fire_particles += 1;
        }
    }
    fires.retain(|f| f.left > 0.0);
    w.fires = fires;
    // ---- robot stumps: sparks from torn limbs, a spark now and then from bare plate mounts, oil drips
    w.robot_acc += dt;
    if w.robot_acc >= 0.12 {
        w.robot_acc = 0.0;
        for (rs, gt, hb) in &robots {
            if gt.translation().distance(cam_pos) > 60.0 {
                continue;
            }
            let Some(hb) = hb else { continue };
            for (b, c) in &hb.parts {
                let part = RobotPart::from_body_part(*b);
                let lost_plate = part.plate().is_some_and(|p| !rs.attached[p.index()]);
                let torn = !rs.attached[part.index()];
                if torn || (lost_plate && rng.f32() < 0.25) {
                    let at = if torn { c.a } else { (c.a + c.b) * 0.5 };
                    let floor = solids.ground_height(at.x, at.z, at.y);
                    let dir = rand_dir(rng);
                    spawn_impact(st, rng, at, dir, PKind::Sparks, if torn { 3 } else { 2 }, floor);
                    w.robot_sparks += 1;
                    if torn && rng.f32() < 0.35 {
                        oil(st, rng, at, floor, 1);
                        w.oil_drops += 1;
                    }
                }
            }
        }
    }
    // ---- rain crowns round the camera (forward half, 2-16 m)
    w.rain_acc += dt * rain_rate(wx);
    let mut budget = 6;
    while w.rain_acc >= 1.0 && budget > 0 {
        w.rain_acc -= 1.0;
        budget -= 1;
        let a = yaw + rng.range(-0.9, 0.9);
        let d = rng.range(2.0, 16.0);
        let (x, z) = (cam_pos.x + a.sin() * d, cam_pos.z + a.cos() * d);
        let Some(g) = sky_floor(&solids, x, z, cam_pos) else { continue };
        let p = Vec3::new(x, g + 0.02, z);
        if water.on_sheet(p) {
            continue; // a river answers with a ring (R3)
        }
        for k in 0..3 {
            let roll = (k as f32 - 1.0) * 0.55 + rng.range(-0.15, 0.15);
            st.emit(Particle { shape: FxShape::Quad, ink: FxInk::Rain, pos: p, vel: Vec3::new(-roll.sin(), 1.0, 0.0) * 0.6, grav: 0.6, life: 0.22, size: 0.018 + d * 0.0012, stretch: 3.5, roll, grow: 0.6, ..default() });
        }
        w.rain_splashes += 1;
    }
    w.rain_acc = w.rain_acc.min(4.0);
    // ---- heat shimmer strength for the ink pass (hot dry day levels; render host R1)
    cx.post_shimmer = if w.ambient_c >= HOT_MIN_C && !is_wet(wx) && !w.night { ((w.ambient_c - 26.0) / 10.0).clamp(0.0, 1.0) } else { 0.0 };
    // ---- hot levels: dust motes drifting low round the camera
    if w.ambient_c >= HOT_MIN_C && !is_wet(wx) {
        w.dust_acc += dt * 7.0;
        while w.dust_acc >= 1.0 {
            w.dust_acc -= 1.0;
            let a = yaw + rng.range(-1.0, 1.0);
            let d = rng.range(3.0, 14.0);
            let (x, z) = (cam_pos.x + a.sin() * d, cam_pos.z + a.cos() * d);
            let Some(g) = sky_floor(&solids, x, z, cam_pos) else { continue };
            st.emit(Particle { shape: FxShape::Disc, ink: FxInk::Dust, pos: Vec3::new(x, g + rng.range(0.1, 1.4), z), vel: Vec3::new(0.6, 0.05, 0.25) + rand_dir(rng) * 0.15, drag: 0.3, life: rng.range(1.8, 2.6), size: rng.range(0.025, 0.045), ..default() });
            w.dust_motes += 1;
        }
    }
    // ---- breath on cold levels: every face within 18 m
    if w.ambient_c <= BREATH_MAX_C {
        let big = 1.0 + ((BREATH_MAX_C - w.ambient_c) / 15.0).clamp(0.0, 0.8);
        for (a, gt, kin, hp, hb, is_pl) in &actors {
            if hp.is_some_and(|h| !h.alive) {
                continue;
            }
            let pos = gt.translation();
            if pos.distance(cam_pos) > 18.0 {
                continue;
            }
            let sprint = kin.is_some_and(|k| k.gait == Gait::Sprint);
            let period = breath_period(sprint, w.ambient_c);
            let next = match w.breath_next.iter_mut().find(|(id, _)| *id == a.id.0) {
                Some(n) => n,
                None => {
                    // stagger first breaths by id
                    w.breath_next.push((a.id.0, clock + (a.id.0 % 7) as f32 * 0.37));
                    continue;
                }
            };
            if clock < next.1 {
                continue;
            }
            next.1 = clock + period * rng.range(0.85, 1.15);
            let head = hb.and_then(|h| h.parts.iter().find(|(b, _)| *b == co_core::BodyPart::Head).map(|(_, c)| (c.a + c.b) * 0.5)).unwrap_or(pos + Vec3::Y * if is_pl.is_some() { 1.6 } else { 1.62 });
            let f = kin.map(|k| Vec3::new(-k.body_yaw.sin(), 0.0, -k.body_yaw.cos())).unwrap_or(Vec3::NEG_Z);
            if breath_shows(&solids, head) {
                breath(st, rng, head - Vec3::Y * 0.06 + f * 0.12, f, big);
                w.breath_puffs += 1;
            }
        }
    }
    // ---- barrel smoke from WeaponHeat (ARMS), + era HISS on over-heat
    let mut heat_seen: f32 = 0.0;
    for (a, grip, heat, is_pl) in &guns {
        // QA override wins for the player (display only); else ARMS' WeaponHeat
        let (h, over) = match (heat, is_pl.is_some(), w.test_heat) {
            (_, true, Some(t)) => (t, t >= 1.0),
            (Some(hh), _, _) => (hh.heat01, hh.overheated),
            _ => continue,
        };
        if is_pl.is_some() {
            heat_seen = h;
        }
        if !grip.held || grip.muzzle_world == Vec3::ZERO || grip.muzzle_world.distance(cam_pos) > 30.0 {
            continue;
        }
        let rate = wisp_rate(h, over);
        let slot = match w.wisp_acc.iter_mut().position(|x| x.0 == a.id.0) {
            Some(i) => i,
            None => {
                w.wisp_acc.push((a.id.0, 0.0, false));
                w.wisp_acc.len() - 1
            }
        };
        w.wisp_acc[slot].1 += dt * rate;
        while w.wisp_acc[slot].1 >= 1.0 {
            w.wisp_acc[slot].1 -= 1.0;
            wisp(st, rng, grip.muzzle_world, h, over);
            w.barrel_wisps += 1;
        }
        if over && !w.wisp_acc[slot].2 {
            w.overheat_hiss += 1;
            let text = era_word(cx.era, Sfx::Hiss, 0);
            cx.era_words += 1;
            let (cue, text) = letters::cue_of_sfx(st, Sfx::Hiss, text, a.id.0);
            st.say(Word { text, cue: Some(cue), src: Some(a.id.0), pos: grip.muzzle_world + Vec3::Y * 0.25, life: 0.9, base: 26.0, color: palette.paper, shadow: palette.ink, tilt: 0.15, shooter: u32::MAX, ..default() });
        }
        w.wisp_acc[slot].2 = over;
    }
    w.heat_seen = heat_seen;
    // ---- MOTION6 magazine drops (telemetry until ReloadCue exists): a small clack word where it lands
    let drops = tel.counters.get("motion6.mag_drops").copied().unwrap_or(0.0) as u64;
    if drops > w.mag_drops_seen {
        let c = |k: &str| tel.counters.get(k).copied().unwrap_or(0.0) as f32;
        let p = Vec3::new(c("motion6.mag_drop_x"), c("motion6.mag_drop_y"), c("motion6.mag_drop_z"));
        if p != Vec3::ZERO && p.distance(cam_pos) < 15.0 {
            let text = era_word(cx.era, Sfx::MagDrop, drops as u32);
            cx.era_words += 1;
            st.say(Word { text, cue: Some(CueId::Small), src: actors.iter().find(|a| a.5.is_some()).map(|a| a.0.id.0), pos: p + Vec3::Y * 0.2, life: 0.5, base: 18.0, color: palette.paper, shadow: palette.ink, tilt: 0.2, shooter: u32::MAX, ..default() });
            w.mag_words += 1;
        }
    }
    w.mag_drops_seen = drops;
    // ---- TACTICS4 boss wind-up telegraph (telemetry `boss_windup01` until RobotIntent exists): glow star + word
    let windup = tel.counters.get("boss_windup01").copied().unwrap_or(0.0) as f32;
    if windup >= 0.5 && w.windup_prev < 0.5 {
        if let Some((_, gt, _)) = robots.iter().next() {
            let p = gt.translation() + Vec3::Y * 3.0;
            ink_star(st, p, 0.6, 0.35, FxInk::Spark);
            let text = era_word(cx.era, Sfx::Windup, 0);
            cx.era_words += 1;
            st.say(Word { text, cue: Some(CueId::Menace), pos: p + Vec3::Y * 0.5, life: 0.9, base: 44.0, color: palette.accents[0], shadow: palette.ink, tilt: -0.15, shooter: u32::MAX, ..default() });
            w.windups += 1;
        }
    }
    w.windup_prev = windup;
    // arm glow during the wind-up stage (boss_stage 1): sparks on the attacking side (1 cannon L, 2 cannon R, else both)
    let stage = tel.counters.get("boss_stage").copied().unwrap_or(0.0) as i32;
    let attack = tel.counters.get("boss_attack").copied().unwrap_or(0.0) as i32;
    if stage == 1 && clock - w.glow_t > 0.08 {
        w.glow_t = clock;
        for (rs, gt, hb) in &robots {
            let _ = rs;
            let want = |p: RobotPart| match attack {
                1 => p == RobotPart::ArmL,
                2 => p == RobotPart::ArmR,
                _ => p.is_limb(),
            };
            let at = hb.and_then(|h| h.parts.iter().find(|(b, _)| want(RobotPart::from_body_part(*b))).map(|(_, c)| c.b)).unwrap_or(gt.translation() + Vec3::Y * 2.2);
            st.emit(Particle { shape: FxShape::Star, ink: FxInk::Spark, pos: at, life: 0.12, size: 0.25 + 0.35 * windup, roll: rng.range(0.0, 6.3), frames: 3, ..default() });
            w.glow_sparks += 1;
        }
    }
    w.us += t0.elapsed().as_secs_f32() * 1e6;
    // ---- telemetry
    tel.set("fx_w5_us", w.us as f64);
    tel.set("fx_weather", wx as u8 as f64);
    tel.set("fx_ambient_c", w.ambient_c as f64);
    tel.set("fx_explosions", w.explosions as f64);
    tel.set("fx_fireball_particles", w.fireball_particles as f64);
    tel.set("fx_fires_started", w.fires_started as f64);
    tel.set("fx_fires_active", w.fires.len() as f64);
    tel.set("fx_fire_particles", w.fire_particles as f64);
    tel.set("fx_glass_breaks", w.glass_breaks as f64);
    tel.set("fx_glass_cracks", w.glass_cracks as f64);
    tel.set("fx_glass_crunch", w.glass_crunch as f64);
    tel.set("fx_kicks", w.kicks as f64);
    tel.set("fx_robot_bursts", w.robot_bursts as f64);
    tel.set("fx_robot_sparks", w.robot_sparks as f64);
    tel.set("fx_oil_drops", w.oil_drops as f64);
    tel.set("fx_entrances", w.entrances as f64);
    tel.set("fx_rain_splashes", w.rain_splashes as f64);
    tel.set("fx_breath_puffs", w.breath_puffs as f64);
    tel.set("fx_dust_motes", w.dust_motes as f64);
    tel.set("fx_step_puffs", w.step_puffs as f64);
    tel.set("fx_barrel_wisps", w.barrel_wisps as f64);
    tel.set("fx_overheat_hiss", w.overheat_hiss as f64);
    tel.set("fx_heat01", w.heat_seen as f64);
    tel.set("fx_mag_words", w.mag_words as f64);
    tel.set("fx_boss_windups", w.windups as f64);
    tel.set("fx_boss_glow", w.glow_sparks as f64);
    let _ = comic::fx6_off;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_and_breath_know_a_roof() {
        let slab = |a: [f32; 3], b: [f32; 3], m| Solid { aabb: co_core::Aabb::new(a.into(), b.into()), material: m, chunk: 0, alive: true, entity: None, surface: co_core::Surface::Stone };
        use co_core::MaterialId as M;
        let house = |m| {
            let mut w = WorldSolids::default();
            w.solids.push(slab([-4.0, 3.0, -4.0], [4.0, 3.2, 4.0], m));
            for (a, b) in [([-4.0, 0.0, -4.0], [4.0, 3.0, -3.8]), ([-4.0, 0.0, 3.8], [4.0, 3.0, 4.0]), ([-4.0, 0.0, -4.0], [-3.8, 3.0, 4.0]), ([3.8, 0.0, -4.0], [4.0, 3.0, 4.0])] {
                w.solids.push(slab(a, b, M::Brick));
            }
            w
        };
        let (eye, w) = (Vec3::new(0.0, 1.6, 0.0), house(M::Concrete));
        // the camera stands in the room: no crown on its floor, one in the yard outside
        assert_eq!(sky_floor(&w, 1.0, 1.0, eye), None);
        assert_eq!(sky_floor(&w, 9.0, 1.0, eye), Some(0.0));
        // from a tower the same roof is what the rain falls on
        assert_eq!(sky_floor(&w, 1.0, 1.0, eye + Vec3::Y * 9.0), Some(3.2));
        assert!(!breath_shows(&w, eye) && breath_shows(&w, Vec3::new(9.0, 1.6, 0.0)));
        assert!(breath_shows(&house(M::SheetMetal), eye), "a tin shed has no stove");
    }

    #[test]
    fn weather_and_climate_drive_the_conditions() {
        assert!(is_wet(level_weather(7)) && is_wet(level_weather(9)) && is_wet(level_weather(11)));
        assert_eq!(level_weather(1), Weather::Snow);
        assert_eq!(level_weather(12), Weather::Clear);
        assert!(rain_rate(Weather::Storm) > rain_rate(Weather::Rain) && rain_rate(Weather::Clear) == 0.0);
        // breath on the cold levels only, dust on the hot ones only
        let cold: Vec<u32> = (0..=12).filter(|m| co_world::maps::climate(*m).0 <= BREATH_MAX_C).collect();
        let hot: Vec<u32> = (0..=12).filter(|m| co_world::maps::climate(*m).0 >= HOT_MIN_C).collect();
        assert!(cold.contains(&1) && cold.contains(&5), "{cold:?}");
        assert!(hot.contains(&10), "{hot:?}");
        assert!(cold.iter().all(|m| !hot.contains(m)));
        assert!(breath_period(true, -9.0) < breath_period(false, -9.0));
        assert!(breath_period(false, -9.0) < breath_period(false, 5.0));
    }

    #[test]
    fn barrel_smoke_grows_with_heat() {
        assert_eq!(wisp_rate(0.1, false), 0.0);
        let r: Vec<f32> = [0.2, 0.4, 0.6, 0.8, 1.0].iter().map(|h| wisp_rate(*h, false)).collect();
        assert!(r.windows(2).all(|p| p[1] > p[0]), "{r:?}");
        assert!(wisp_rate(0.5, true) > wisp_rate(1.0, false));
    }

    #[test]
    fn glass_and_blast_rules() {
        assert!(glass_shards(Vec2::new(2.0, 1.5), false) > glass_shards(Vec2::new(0.5, 0.5), false));
        assert_eq!(glass_shards(Vec2::new(2.0, 2.0), true), 3);
        assert!(glass_shards(Vec2::new(10.0, 10.0), false) <= 26);
        assert!(blast_strength(5.0, 4.0) > blast_strength(30.0, 4.0));
        assert_eq!(blast_strength(200.0, 4.0), 0.0);
    }

    #[test]
    fn test_hook_parses() {
        let t = parse_tests("explosion@2, kick@3.5,bogus@1,robot@x,jet@4");
        assert_eq!(t, vec![(TestKind::Explosion, 2.0), (TestKind::Kick, 3.5), (TestKind::Jet, 4.0)]);
    }

    #[test]
    fn fireball_stays_in_the_pool() {
        let mut st = FxState { particles: vec![Particle::default(); super::super::MAX_PARTICLES], ..default() };
        let mut rng = Rng::new(3);
        let n = fireball(&mut st, &mut rng, Vec3::ZERO, 4.0, 0.0);
        assert!(n >= 40, "{n}");
        assert!(st.particles.len() == super::super::MAX_PARTICLES);
        let clouds = st.particles.iter().filter(|p| p.active && p.cloud).count();
        assert_eq!(clouds, 8);
    }
}
