//! AI lane (client side). Spawns bots and drives them with `co_ai`:
//! perception (sight with light + multi-ray LOS through `WorldSolids::raycast`,
//! hearing of `SimEvent::Noise` with acoustic occlusion, corpse discovery),
//! suspicion -> `Awareness` (Unaware..Combat, hysteresis), behaviours (patrol,
//! stare, investigate, search, alarm, cover, peek+fire, hide, flee, engage),
//! fair fire (reaction >= 0.35 s, LOS-gated, spread from distance/speed/stress),
//! and `StealthSignature.light_level` for every actor from `WorldLights`.
use crate::state::*;
use bevy::prelude::*;
use co_ai::behaviour::{self as beh, Activity, BotWeapon, Cover};
use co_ai::senses::{self as sn, VisionParams};
use co_ai::{Alert, Mind, MindParams, Occluder, Stimuli};
use co_core::events::NoiseKind;
use co_core::{Aabb, EntityId, GameEvent, MaterialId, Ray, RayHit, Rng};

/// Marksmanship of rank-and-file guards for `co_combat::bot_spread` (0..1).
pub const BOT_SKILL: f32 = 0.35;

pub struct BotsPlugin;

impl Plugin for BotsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AiWorld>()
            .add_systems(Startup, spawn_bots)
            .add_systems(Update, (light_levels, brain, death_topple, ai_telemetry).chain().in_set(CoSet::Ai));
    }
}

/// `WorldSolids` seen through the `co_ai::Occluder` lens.
struct Occ<'a>(&'a WorldSolids);

impl Occluder for Occ<'_> {
    fn first_hit(&self, ray: &Ray, max_t: f32) -> Option<(MaterialId, RayHit)> {
        self.0.raycast(ray, max_t).map(|(i, h)| (self.0.solids[i].material, h))
    }
}

/// Per-bot mind + behaviour memory.
#[derive(Component)]
pub struct Brain {
    pub mind: Mind,
    pub activity: Activity,
    pub patrol: Vec<Vec3>,
    pub patrol_idx: usize,
    pub wait: f32,
    pub home: Vec3,
    pub home_yaw: f32,
    pub gaze_yaw: f32,
    pub cover: Option<Cover>,
    pub cover_threat: Vec3,
    pub cover_age: f32,
    pub search: Vec<Vec3>,
    pub search_idx: usize,
    pub reached_last_known: bool,
    pub flee_to: Option<Vec3>,
    pub reaction: f32,
    pub phase: f32,
    pub weapon: BotWeapon,
    pub mag: u32,
    pub burst_left: u8,
    pub cooldown: f32,
    pub reload_left: f32,
    pub rng: Rng,
    pub corpses_seen: Vec<u32>,
    pub shouted: bool,
    pub index: usize,
}

#[derive(Component, Default)]
pub struct Fallen {
    pub t: f32,
    pub dir: f32,
}

#[derive(Clone, Copy, Debug)]
struct Snap {
    id: u32,
    pos: Vec3,
    alive: bool,
    light: f32,
    last_known: Option<Vec3>,
}

/// Shared AI scratch (re-used buffers, no per-frame allocation once warm).
#[derive(Resource, Default)]
pub struct AiWorld {
    pub alarm_raised: bool,
    pub alarm_raised_at: Option<f32>,
    pub shots_fired: u32,
    pub frame: u64,
    lights: Vec<co_ai::LightSrc>,
    sky: f32,
    solids: Vec<Aabb>,
    snaps: Vec<Snap>,
    noises: Vec<(Vec3, f32, NoiseKind, EntityId)>,
    hits: Vec<(EntityId, Vec3)>,
    near: Vec<EntityId>,
    pub perception_us: f64,
    pub light_us: f64,
    pub activity_counts: [u32; 10],
}

fn spawn_bots(mut commands: Commands, spawns: Res<SpawnPoints>) {
    for (i, (pos, yaw, pts)) in spawns.bots.iter().enumerate() {
        let tint = [Color::srgb(0.45, 0.38, 0.25), Color::srgb(0.35, 0.36, 0.33), Color::srgb(0.5, 0.18, 0.15)][i % 3];
        let weapon = beh::bot_weapon(i);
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
            StealthSignature { visibility: 1.0, ..default() },
            Awareness::default(),
            Brain {
                mind: Mind::default(),
                activity: Activity::Patrol,
                patrol: pts.clone(),
                patrol_idx: 0,
                wait: 0.0,
                home: *pos,
                home_yaw: *yaw,
                gaze_yaw: *yaw,
                cover: None,
                cover_threat: Vec3::ZERO,
                cover_age: 99.0,
                search: Vec::new(),
                search_idx: 0,
                reached_last_known: false,
                flee_to: None,
                reaction: beh::reaction_time(1000 + i as u64),
                phase: (i as f32 * 1.37) % 3.2,
                weapon,
                mag: weapon.mag,
                burst_left: weapon.burst,
                cooldown: 0.0,
                reload_left: 0.0,
                rng: Rng::new(0xB07 + i as u64),
                corpses_seen: Vec::new(),
                shouted: false,
                index: i,
            },
            NeedsRig { outfit: tint, height: 1.72 + (i % 4) as f32 * 0.05, build: (i % 5) as f32 * 0.25, ..default() },
        ));
    }
}

fn map_gait(g: Gait) -> sn::Gait {
    match g {
        Gait::Idle | Gait::Landing | Gait::Airborne => sn::Gait::Idle,
        Gait::Sneak => sn::Gait::Sneak,
        Gait::Walk => sn::Gait::Walk,
        Gait::Run => sn::Gait::Run,
        Gait::Sprint => sn::Gait::Sprint,
    }
}

fn map_stance(s: Stance) -> sn::Stance {
    match s {
        Stance::Stand => sn::Stance::Stand,
        Stance::Crouch => sn::Stance::Crouch,
        Stance::Prone => sn::Stance::Prone,
    }
}

fn map_alert(a: Alert) -> AlertState {
    match a {
        Alert::Unaware => AlertState::Unaware,
        Alert::Suspicious => AlertState::Suspicious,
        Alert::Searching => AlertState::Searching,
        Alert::Alerted => AlertState::Alerted,
        Alert::Combat => AlertState::Combat,
    }
}

/// Light sources (WorldLights, or the spawned PointLights when WORLD left it
/// empty) -> `StealthSignature.light_level` for the player every frame and for
/// bots staggered (1 in 8 frames each).
#[allow(clippy::type_complexity)]
fn light_levels(
    solids: Res<WorldSolids>,
    wl: Res<WorldLights>,
    level: Option<Res<LevelInfo>>,
    points: Query<(&GlobalTransform, &PointLight)>,
    mut ai: ResMut<AiWorld>,
    mut actors: Query<(&Transform, &mut StealthSignature, Has<Player>)>,
) {
    let t0 = std::time::Instant::now();
    ai.frame += 1;
    let night = level.as_ref().is_some_and(|l| l.is_night);
    ai.lights.clear();
    if !wl.lights.is_empty() || wl.sky > 0.0 {
        ai.sky = wl.sky;
        for (pos, intensity, range, on, _) in &wl.lights {
            ai.lights.push(co_ai::LightSrc { pos: *pos, intensity: *intensity, range: *range, on: *on });
        }
    } else {
        ai.sky = if night { 0.06 } else { 1.0 };
        for (g, pl) in &points {
            ai.lights.push(co_ai::LightSrc { pos: g.translation(), intensity: (pl.intensity / 120_000.0).min(1.0), range: pl.range, on: pl.intensity > 0.0 });
        }
    }
    let occ = Occ(&solids);
    let frame = ai.frame;
    for (n, (tf, mut sig, is_player)) in actors.iter_mut().enumerate() {
        if !is_player && (frame + n as u64) % 8 != 0 {
            continue;
        }
        sig.light_level = co_ai::light_level_at(tf.translation + Vec3::Y * 1.1, &ai.lights, ai.sky, &occ);
    }
    ai.light_us = t0.elapsed().as_secs_f64() * 1e6;
}

fn body_blocked(solids: &[Aabb], p: Vec3) -> bool {
    solids.iter().any(|b| p.x > b.min.x - 0.3 && p.x < b.max.x + 0.3 && p.z > b.min.z - 0.3 && p.z < b.max.z + 0.3 && p.y + 0.55 < b.max.y && p.y + 1.7 > b.min.y)
}

fn turn(from: f32, to: f32, max: f32) -> f32 {
    let mut d = (to - from) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    } else if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    from + d.clamp(-max, max)
}

fn stop(k: &mut Kinematics) {
    k.velocity = Vec3::ZERO;
    k.gait = Gait::Idle;
}

/// Walk toward `target` with wall sliding and no ledge drops. Returns true when arrived.
#[allow(clippy::too_many_arguments)]
fn step_to(tf: &mut Transform, k: &mut Kinematics, target: Vec3, speed: f32, gait: Gait, dt: f32, cache: &[Aabb], solids: &WorldSolids) -> bool {
    let cur = tf.translation;
    let mut d = target - cur;
    d.y = 0.0;
    let dist = d.length();
    if dist < 0.3 {
        stop(k);
        return true;
    }
    let dir = d / dist;
    k.body_yaw = turn(k.body_yaw, sn::yaw_toward(dir), 7.0 * dt);
    let align = sn::yaw_forward(k.body_yaw).dot(dir).max(0.0);
    let step = dir * (speed * (0.25 + 0.75 * align) * dt).min(dist);
    let mut moved = cur;
    for cand in [step, Vec3::new(step.x, 0.0, 0.0), Vec3::new(0.0, 0.0, step.z)] {
        if cand.length_squared() < 1e-10 {
            continue;
        }
        let mut p = cur + cand;
        let g = solids.ground_height(p.x, p.z, cur.y);
        if (g - cur.y).abs() > 0.6 {
            continue;
        }
        p.y = g;
        if !body_blocked(cache, p) {
            moved = p;
            break;
        }
    }
    k.velocity = if dt > 0.0 { (moved - cur) / dt } else { Vec3::ZERO };
    k.gait = if k.velocity.length() < 0.05 { Gait::Idle } else { gait };
    k.grounded = true;
    tf.translation = moved;
    false
}

/// The whole bot brain: read the bus, perceive, think, act, fire.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn brain(
    time: Res<Time>,
    solids: Res<WorldSolids>,
    mut bus: SimBus,
    mut ai: ResMut<AiWorld>,
    player_q: Query<(&Actor, &Transform, &Kinematics, &StealthSignature, &Health, Option<&HitboxSet>), (With<Player>, Without<Bot>)>,
    mut bots: Query<(&Actor, &mut Transform, &mut Kinematics, &mut AimState, &mut Awareness, &mut Brain, &Health, &Stress, &StealthSignature), (With<Bot>, Without<Player>)>,
    alarms: Query<(&InteractiveC, &GlobalTransform)>,
) {
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    let ai = &mut *ai;
    if solids.is_changed() || ai.solids.is_empty() {
        ai.solids.clear();
        ai.solids.extend(solids.solids.iter().filter(|s| s.alive).map(|s| s.aabb));
    }
    let occ = Occ(&solids);
    let vp = VisionParams::default();
    let mp = MindParams::default();

    // --- Bus: noises, hits, near misses.
    ai.noises.clear();
    ai.hits.clear();
    ai.near.clear();
    for e in bus.read_new() {
        match e {
            GameEvent::Noise { pos, loudness, kind, source } => ai.noises.push((pos, loudness, kind, source)),
            GameEvent::BodyHit { victim, pos, dir, .. } => ai.hits.push((victim, pos - dir * 8.0)),
            GameEvent::NearMiss { victim, .. } => ai.near.push(victim),
            _ => {}
        }
    }

    // --- Player snapshot.
    let player = player_q.single().ok();
    let (ppos, pspeed, palive) = player.map_or((Vec3::ZERO, 0.0, false), |(_, tf, k, _, h, _)| (tf.translation, Vec3::new(k.velocity.x, 0.0, k.velocity.z).length(), h.alive));
    let mut pts = [Vec3::ZERO; 5];
    let mut tv_vis = 0.0;
    let mut tv_light = 0.0;
    let mut foot_loud = 0.0;
    if let Some((_, tf, k, sig, _, hb)) = player {
        let st = map_stance(k.stance);
        let b = sn::body_points(tf.translation, st);
        pts = [b[0], b[1], b[2], b[3], tf.translation + Vec3::Y * 0.1];
        if let Some(hb) = hb {
            use co_core::BodyPart as P;
            for (part, cap) in &hb.parts {
                let c = (cap.a + cap.b) * 0.5;
                match part {
                    P::Head => pts[0] = c,
                    P::Chest => pts[1] = c,
                    P::Hips => pts[2] = c,
                    P::KneeL => pts[3] = c,
                    P::FootR => pts[4] = c,
                    _ => {}
                }
            }
        }
        tv_vis = if sig.visibility > 0.0 { sig.visibility } else { sn::default_visibility(st, pspeed) };
        tv_light = sig.light_level;
        foot_loud = if k.grounded { sn::footstep_loudness(map_gait(k.gait), st) } else { 0.0 };
    }
    let pchest = pts[1];

    // --- Bot snapshot (corpses, callouts).
    ai.snaps.clear();
    for (a, tf, _, _, _, br, h, _, sig) in bots.iter() {
        ai.snaps.push(Snap { id: a.id.0, pos: tf.translation, alive: h.alive, light: sig.light_level, last_known: br.mind.last_known });
    }
    let alarm_pos = alarms.iter().find(|(ic, _)| ic.kind == co_world::InteractiveKind::Alarm).map(|(_, g)| g.translation());
    let alarm_fresh = ai.alarm_raised_at.is_some_and(|t| now - t < 0.5);
    ai.activity_counts = [0; 10];

    for (actor, mut tf, mut k, mut aim, mut aw, mut br, hp, stress, _) in bots.iter_mut() {
        if !hp.alive {
            stop(&mut k);
            continue;
        }
        let br = &mut *br;
        let me = actor.id;
        let stance = map_stance(k.stance);
        let eye = tf.translation + Vec3::Y * stance.eye_height();
        let mut s = Stimuli::default();

        // Sight of the player.
        if palive {
            let tv = sn::TargetView { points: &pts, center: pchest, visibility: tv_vis, light: tv_light, speed: pspeed };
            let sight = sn::see(eye, br.gaze_yaw, &vp, &tv, &occ);
            s.sight = sight.score;
            s.sight_pos = Some(ppos);
            // Footsteps (continuous).
            if foot_loud > 0.0 && eye.distance(ppos) < sn::audible_radius(foot_loud) {
                s.hear_cont = sn::hear(eye, ppos + Vec3::Y * 0.1, foot_loud, &occ);
                s.hear_pos = Some(ppos);
            }
        }
        // Bus noises.
        for &(pos, loud, kind, src) in &ai.noises {
            if src == me {
                continue;
            }
            let h = sn::hear(eye, pos, loud, &occ);
            if h <= 0.0 {
                continue;
            }
            if let Some(sn_) = ai.snaps.iter().find(|x| x.id == src.0) {
                // A team-mate shouting or shooting: come and help.
                if matches!(kind, NoiseKind::Voice | NoiseKind::Gunshot) {
                    s.ally = Some((0.7, sn_.last_known.unwrap_or(sn_.pos)));
                }
            } else if kind == NoiseKind::Footstep {
                s.hear_cont = s.hear_cont.max(h);
                s.hear_pos = Some(pos);
            } else {
                s.hear_impulse = s.hear_impulse.max(h);
                s.hear_pos = Some(pos);
            }
        }
        for &(victim, from) in &ai.hits {
            if victim == me {
                s.hit = Some(if palive { ppos } else { from });
            }
        }
        if ai.near.contains(&me) {
            s.hear_impulse = 1.0;
            s.hear_pos = Some(ppos);
        }
        // Corpses.
        for sn_ in ai.snaps.iter() {
            if sn_.alive || sn_.id == me.0 || br.corpses_seen.contains(&sn_.id) || sn_.pos.distance(tf.translation) > 30.0 {
                continue;
            }
            let cp = [sn_.pos + Vec3::Y * 0.25, sn_.pos + Vec3::Y * 0.5];
            let tv = sn::TargetView { points: &cp, center: cp[0], visibility: 0.8, light: sn_.light, speed: 0.0 };
            if sn::see(eye, br.gaze_yaw, &vp, &tv, &occ).score > 0.05 {
                br.corpses_seen.push(sn_.id);
                s.corpse = Some(sn_.pos);
            }
        }
        if alarm_fresh {
            s.alarm = alarm_pos;
        }

        let prev_state = br.mind.state;
        br.mind.step(dt, &s, &mp);
        let m = br.mind;
        if m.state < Alert::Searching {
            br.reached_last_known = false;
        }
        if m.state == Alert::Unaware {
            br.cover = None;
            br.flee_to = None;
            br.search.clear();
            br.shouted = false;
        }

        // Behaviour.
        let threat = m.last_known.unwrap_or(ppos);
        br.cover_age += dt;
        if m.state >= Alert::Alerted && (br.cover.is_none() || br.cover_threat.distance(threat) > 4.0) && br.cover_age > 1.0 {
            br.cover_age = 0.0;
            br.cover_threat = threat;
            br.cover = beh::find_cover(tf.translation, threat + Vec3::Y * 1.5, &ai.solids, &occ);
        }
        let at_cover = br.cover.is_some_and(|c| c.pos.distance(tf.translation) < 0.6 || c.peek.distance(tf.translation) < 0.6);
        let supp = stress.suppression;
        let bi = beh::BrainIn {
            state: m.state,
            state_time: m.state_time,
            seeing: m.seeing,
            health_frac: hp.hp / hp.max.max(1.0),
            suppression: supp,
            has_cover: br.cover.is_some(),
            at_cover,
            alarm_available: alarm_pos.is_some() && !ai.alarm_raised,
            reached_last_known: br.reached_last_known,
        };
        let act = beh::choose(&bi);
        br.activity = act;
        ai.activity_counts[act as usize] += 1;
        let face = |from: Vec3, to: Vec3| sn::yaw_toward((to - from).with_y(0.0).normalize_or_zero());
        let mut want_stance = Stance::Stand;
        let mut exposed = true;
        match act {
            Activity::Patrol => {
                if br.patrol.len() >= 2 {
                    if br.wait > 0.0 {
                        br.wait -= dt;
                        stop(&mut k);
                    } else if step_to(&mut tf, &mut k, br.patrol[br.patrol_idx], 1.6, Gait::Walk, dt, &ai.solids, &solids) {
                        br.patrol_idx = (br.patrol_idx + 1) % br.patrol.len();
                        br.wait = 1.5;
                    }
                    br.gaze_yaw = k.body_yaw;
                } else if tf.translation.distance(br.home) > 0.6 {
                    step_to(&mut tf, &mut k, br.home, 1.6, Gait::Walk, dt, &ai.solids, &solids);
                    br.gaze_yaw = k.body_yaw;
                } else {
                    stop(&mut k);
                    k.body_yaw = turn(k.body_yaw, br.home_yaw, 2.0 * dt);
                    br.gaze_yaw = k.body_yaw + 0.6 * (now * 0.4 + br.phase).sin();
                }
            }
            Activity::Stare => {
                stop(&mut k);
                k.body_yaw = turn(k.body_yaw, face(tf.translation, threat), 3.0 * dt);
                br.gaze_yaw = k.body_yaw;
            }
            Activity::Investigate => {
                if step_to(&mut tf, &mut k, threat, 2.2, Gait::Walk, dt, &ai.solids, &solids) || tf.translation.distance(threat.with_y(tf.translation.y)) < 1.2 {
                    br.reached_last_known = true;
                    br.search = beh::search_points(threat, 77 + br.index as u64 + (now as u64), 4);
                    br.search_idx = 0;
                }
                br.gaze_yaw = k.body_yaw;
            }
            Activity::Search => {
                if br.search.is_empty() {
                    br.search = beh::search_points(threat, 91 + br.index as u64, 4);
                }
                let tgt = br.search[br.search_idx % br.search.len()];
                if br.wait > 0.0 {
                    br.wait -= dt;
                    stop(&mut k);
                } else if step_to(&mut tf, &mut k, tgt, 2.0, Gait::Walk, dt, &ai.solids, &solids) {
                    br.search_idx += 1;
                    br.wait = 1.2;
                }
                br.gaze_yaw = k.body_yaw + 0.9 * (now * 1.3 + br.phase).sin();
            }
            Activity::RaiseAlarm => {
                if let Some(ap) = alarm_pos {
                    if step_to(&mut tf, &mut k, ap, 4.2, Gait::Run, dt, &ai.solids, &solids) || tf.translation.distance(ap.with_y(tf.translation.y)) < 1.2 {
                        ai.alarm_raised = true;
                        ai.alarm_raised_at = Some(now);
                        bus.emit(GameEvent::Noise { pos: ap, loudness: 1.3, kind: NoiseKind::Voice, source: me });
                    }
                }
                br.gaze_yaw = k.body_yaw;
            }
            Activity::TakeCover => {
                if let Some(c) = br.cover {
                    step_to(&mut tf, &mut k, c.pos, 4.2, Gait::Run, dt, &ai.solids, &solids);
                }
                br.gaze_yaw = face(tf.translation, threat);
            }
            Activity::Peek => {
                let c = br.cover.expect("peek implies cover");
                exposed = beh::peek_exposed(now, br.phase) && !(supp > beh::HIDE_SUPPRESSION);
                let spot = if exposed { c.peek } else { c.pos };
                if spot.distance(tf.translation) > 0.3 {
                    step_to(&mut tf, &mut k, spot, 2.4, Gait::Walk, dt, &ai.solids, &solids);
                } else {
                    stop(&mut k);
                }
                want_stance = if exposed { Stance::Stand } else { Stance::Crouch };
                k.body_yaw = turn(k.body_yaw, face(tf.translation, threat), 6.0 * dt);
                br.gaze_yaw = k.body_yaw;
            }
            Activity::Hide => {
                if let Some(c) = br.cover {
                    if c.pos.distance(tf.translation) > 0.3 {
                        step_to(&mut tf, &mut k, c.pos, 4.2, Gait::Run, dt, &ai.solids, &solids);
                    } else {
                        stop(&mut k);
                    }
                } else {
                    stop(&mut k);
                }
                want_stance = Stance::Crouch;
                exposed = false;
                br.gaze_yaw = face(tf.translation, threat);
            }
            Activity::Flee => {
                let away = (tf.translation - threat).with_y(0.0).normalize_or_zero();
                let tgt = *br.flee_to.get_or_insert(tf.translation + away * 18.0);
                if step_to(&mut tf, &mut k, tgt, 5.5, Gait::Sprint, dt, &ai.solids, &solids) || k.velocity.length() < 0.05 {
                    br.flee_to = Some(tf.translation + away * 18.0);
                }
                br.gaze_yaw = k.body_yaw;
                exposed = false;
            }
            Activity::Engage => {
                if !m.seeing && tf.translation.distance(threat) > 12.0 {
                    step_to(&mut tf, &mut k, threat, 2.4, Gait::Walk, dt, &ai.solids, &solids);
                } else {
                    stop(&mut k);
                    k.body_yaw = turn(k.body_yaw, face(tf.translation, threat), 6.0 * dt);
                }
                br.gaze_yaw = face(tf.translation, threat);
            }
        }
        if k.stance != want_stance {
            k.stance = want_stance;
        }
        if k.stance == Stance::Crouch && k.gait != Gait::Idle {
            k.gait = Gait::Sneak;
        }
        tf.rotation = Quat::from_rotation_y(k.body_yaw);
        aim.yaw = br.gaze_yaw;

        // Callout once on entering Combat.
        if m.state == Alert::Combat && prev_state != Alert::Combat && !br.shouted {
            br.shouted = true;
            bus.emit(GameEvent::Noise { pos: eye, loudness: 0.55, kind: NoiseKind::Voice, source: me });
        }

        // Fire: Combat, seeing for >= reaction time, exposed, clear line from the muzzle.
        br.cooldown -= dt;
        if br.reload_left > 0.0 {
            br.reload_left -= dt;
            if br.reload_left <= 0.0 {
                br.mag = br.weapon.mag;
            }
        }
        let can_fire = palive && m.state == Alert::Combat && m.seeing && m.seen_time >= br.reaction.max(beh::MIN_REACTION) && exposed && br.cooldown <= 0.0 && br.reload_left <= 0.0;
        if can_fire {
            let fwd = sn::yaw_forward(k.body_yaw);
            let right = Vec3::new(-fwd.z, 0.0, fwd.x);
            let muzzle = tf.translation + Vec3::Y * (stance.eye_height() - 0.2) + fwd * 0.55 + right * 0.2;
            if co_ai::visual_transmission(&occ, muzzle, pchest) >= 0.5 && co_ai::visual_transmission(&occ, eye, pchest) >= 0.5 {
                let dist = muzzle.distance(pchest);
                let settle = 1.0 - (-1.5 * m.seen_time).exp();
                // Darkness makes the sight picture worse: x1 in full light .. x2.2 in the dark.
                let dark = 1.0 + 1.2 * (1.0 - tv_light.clamp(0.0, 1.0));
                let spread = (co_combat::bot_spread(BOT_SKILL, settle, dist, pspeed) + 6.0 * supp.clamp(0.0, 1.0)) * dark;
                let dir = beh::aim_dir(muzzle, pchest, spread, &mut br.rng);
                aim.pitch = dir.y.asin();
                bus.emit(GameEvent::ShotFired { shooter: me, origin: muzzle, dir, caliber: br.weapon.caliber, suppressed: false });
                bus.emit(GameEvent::Noise { pos: muzzle, loudness: br.weapon.caliber.props().loudness, kind: NoiseKind::Gunshot, source: me });
                ai.shots_fired += 1;
                br.mag = br.mag.saturating_sub(1);
                br.burst_left = br.burst_left.saturating_sub(1);
                br.cooldown = 60.0 / br.weapon.rpm;
                if br.burst_left == 0 {
                    br.burst_left = br.weapon.burst;
                    br.cooldown += br.weapon.burst_pause;
                }
                if br.mag == 0 {
                    br.reload_left = br.weapon.reload;
                }
            }
        }

        // Publish awareness (no allocation unless the cause changed).
        aw.level = m.level;
        aw.state = map_alert(m.state);
        aw.last_known = m.last_known;
        let cause = m.cause.as_str();
        if aw.cause != cause {
            aw.cause = cause.to_string();
        }
    }
    ai.perception_us = t0.elapsed().as_secs_f64() * 1e6;
}

/// Simple topple until MOTION's ragdoll drives the dead body (`PoseC.ragdoll`).
fn death_topple(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Transform, &Health, &Kinematics, Option<&mut Fallen>, Option<&PoseC>), With<Bot>>) {
    for (e, mut tf, hp, k, fallen, pose) in &mut q {
        if hp.alive || pose.is_some_and(|p| p.ragdoll) {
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

const ACT_KEYS: [&str; 10] = ["ai_act_patrol", "ai_act_stare", "ai_act_investigate", "ai_act_search", "ai_act_alarm", "ai_act_cover", "ai_act_peek", "ai_act_hide", "ai_act_flee", "ai_act_engage"];
const STATE_KEYS: [&str; 5] = ["ai_states_unaware", "ai_states_suspicious", "ai_states_searching", "ai_states_alerted", "ai_states_combat"];
const BOT_KEYS: [[&str; 6]; 6] = [
    ["ai_bot0_awareness", "ai_bot0_light", "ai_bot0_state", "ai_bot0_act", "ai_bot0_x", "ai_bot0_yaw"],
    ["ai_bot1_awareness", "ai_bot1_light", "ai_bot1_state", "ai_bot1_act", "ai_bot1_x", "ai_bot1_yaw"],
    ["ai_bot2_awareness", "ai_bot2_light", "ai_bot2_state", "ai_bot2_act", "ai_bot2_x", "ai_bot2_yaw"],
    ["ai_bot3_awareness", "ai_bot3_light", "ai_bot3_state", "ai_bot3_act", "ai_bot3_x", "ai_bot3_yaw"],
    ["ai_bot4_awareness", "ai_bot4_light", "ai_bot4_state", "ai_bot4_act", "ai_bot4_x", "ai_bot4_yaw"],
    ["ai_bot5_awareness", "ai_bot5_light", "ai_bot5_state", "ai_bot5_act", "ai_bot5_x", "ai_bot5_yaw"],
];

/// Per-bot keys (first 6 bots): awareness, light, state (0 unaware..4 combat, -1 dead),
/// activity index (ACT_KEYS order), x position, body yaw.
#[allow(clippy::type_complexity)]
/// Set a counter without allocating when the key already exists.
fn tset(tel: &mut Telemetry, k: &str, v: f64) {
    if let Some(x) = tel.counters.get_mut(k) {
        *x = v;
    } else {
        tel.set(k, v);
    }
}

fn ai_telemetry(ai: Res<AiWorld>, mut tel: ResMut<Telemetry>, bots: Query<(&Awareness, &Brain, &Health, &StealthSignature, &Transform, &Kinematics)>, player: Query<&StealthSignature, With<Player>>) {
    let mut counts = [0u32; 5];
    let mut max_aw: f32 = 0.0;
    for (aw, br, hp, sig, tf, k) in &bots {
        if br.index < BOT_KEYS.len() {
            let key = &BOT_KEYS[br.index];
            tset(&mut tel, key[0], aw.level as f64);
            tset(&mut tel, key[1], sig.light_level as f64);
            tset(&mut tel, key[2], if hp.alive { br.mind.state.idx() as f64 } else { -1.0 });
            tset(&mut tel, key[3], br.activity as usize as f64);
            tset(&mut tel, key[4], tf.translation.x as f64);
            tset(&mut tel, key[5], k.body_yaw as f64);
        }
        if !hp.alive {
            continue;
        }
        counts[br.mind.state.idx()] += 1;
        max_aw = max_aw.max(aw.level);
    }
    tset(&mut tel, "ai_max_awareness", max_aw as f64);
    for a in Alert::ALL {
        tset(&mut tel, STATE_KEYS[a.idx()], counts[a.idx()] as f64);
    }
    for (i, n) in ACT_KEYS.iter().enumerate() {
        tset(&mut tel, n, ai.activity_counts[i] as f64);
    }
    tset(&mut tel, "ai_shots_fired", ai.shots_fired as f64);
    tset(&mut tel, "ai_alarm_raised", if ai.alarm_raised { 1.0 } else { 0.0 });
    tset(&mut tel, "ai_perception_us", ai.perception_us);
    tset(&mut tel, "ai_light_us", ai.light_us);
    if let Ok(sig) = player.single() {
        tset(&mut tel, "ai_player_light", sig.light_level as f64);
        tset(&mut tel, "ai_player_visibility", sig.visibility as f64);
    }
}
