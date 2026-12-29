//! Wave 6, lane BRAIN, rows after gate 6.1: what reaches a man besides eyes and ears (dart, disarm), what he hands to other
//! systems (wake a sleeper, give up, pick up a gun), and the idle scenes (H1). `brain` decides; this file is its post office.
use super::*;
use co_motion::idle as im;
use co_world::{HandAt, SceneAct, SceneDef};

/// A man without his gun (E4).
#[derive(Clone, Debug)]
pub struct Dis {
    pub t: f32,
    pub roll: f32,
    pub replan: f32,
    pub plan: Option<co_ai::disarm::Plan>,
    /// Seconds spent on the present plan's own work (look at the gun, pick it up, draw).
    pub work: f32,
    pub gun: Option<Entity>,
    /// Surrendered: seconds nobody watched him.
    pub unwatched: f32,
    /// He was on his knees once (whoever frees him, he does not give up again).
    pub sat: bool,
    pub freed: bool,
    /// The agent let him go: seconds since then.
    pub released: Option<f32>,
    /// Bare hands (`Plan::Melee`).
    pub blow: co_ai::disarm::Blow,
}

/// Free guns on the floor, refreshed by `snapshot_bots`' neighbour `floor_guns`.
#[derive(Clone, Copy, Debug)]
pub struct FloorGun {
    pub e: Entity,
    pub pos: Vec3,
    pub claimed: Option<EntityId>,
}

/// Orders `brain` leaves for `deliver`.
#[derive(Clone, Copy, Debug)]
pub enum Order {
    Cond(EntityId, CondKind, f32),
    Claim(EntityId, Entity),
    /// The hat goes back on its owner's head.
    Wear(Entity),
    /// Armed again: with the gun on the floor, or (None) with the pistol he carried hidden.
    Arm(EntityId, Option<Entity>),
}

/// Stings and lost guns -> the brains.
pub fn incoming(mut stings: EventReader<Sedated>, mut lost: EventReader<Disarmed>, mut asks: EventReader<ConditionRequest>, mut ai: ResMut<AiWorld>, player: Query<(&Actor, &Transform), With<Player>>, mut q: Query<(&Actor, &Transform, &mut Brain), (With<Bot>, Without<Player>)>) {
    let from = |by: EntityId| player.iter().find(|p| p.0.id == by).map(|p| p.1.translation);
    for e in stings.read() {
        if let Some((_, t, mut b)) = q.iter_mut().find(|x| x.0.id == e.victim) {
            // A direction, no position: a point 6 m along the way the dart came.
            let d = from(e.by).map_or(Vec3::NEG_Z, |p| (p - t.translation).with_y(0.0).normalize_or(Vec3::NEG_Z));
            b.w6.sting = Some(t.translation + d * 6.0);
        }
    }
    for r in asks.read().filter(|r| r.kind == CondKind::Fine && r.by.is_some_and(|b| player.iter().any(|p| p.0.id == b))) {
        // Only one who had given up; `sat` stays with him, so a second grab ends the same way.
        if let Some((_, _, mut b)) = q.iter_mut().find(|x| x.0.id == r.victim) {
            if let Some(d) = b.w6.dis.as_mut().filter(|d| d.sat) {
                d.released = Some(0.0);
            }
        }
    }
    for e in lost.read() {
        if let Some((_, _, mut b)) = q.iter_mut().find(|x| x.0.id == e.victim).filter(|x| ai.rows.e4 && x.2.w6.dis.is_none()) {
            let roll = b.rng.f32();
            b.class = ArmClass::Unarmed;
            b.w6.dis = Some(Dis { t: 0.0, roll, replan: 0.0, plan: None, work: 0.0, gun: None, unwatched: 0.0, sat: false, freed: false, released: None, blow: default() });
            b.w6.know = from(e.by);
            ai.disarms += 1;
        }
    }
}

pub fn floor_guns(mut ai: ResMut<AiWorld>, guns: Query<(Entity, &GroundWeapon, &Transform)>, hats: Query<(Entity, &super::super::hats::LooseHat, &Transform)>, men: Query<&Actor, With<Bot>>) {
    ai.hats.clear();
    if ai.rows.h2 {
        ai.hats.extend(hats.iter().filter(|h| h.1.at_rest).filter_map(|(e, h, t)| Some((men.get(h.owner).ok()?.id, e, t.translation))));
    }
    ai.guns.clear();
    ai.guns.extend(guns.iter().filter(|g| g.1.at_rest && !g.1.broken).map(|(e, g, t)| FloorGun { e, pos: t.translation, claimed: g.claimed_by }));
}

/// Carries out `brain`'s orders (it cannot: its queries and these overlap).
pub fn deliver(mut commands: Commands, mut ai: ResMut<AiWorld>, mut cond: EventWriter<ConditionRequest>, mut guns: Query<&mut GroundWeapon>, mut q: Query<(Entity, &Actor, &mut Brain, &mut WeaponGrip), With<Bot>>) {
    for o in std::mem::take(&mut ai.orders) {
        match o {
            Order::Cond(victim, kind, seconds) => {
                cond.write(ConditionRequest { victim, kind, seconds, by: None });
            }
            Order::Wear(h) => {
                commands.entity(h).insert(super::super::hats::WearHat);
                ai.hats_fetched += 1;
            }
            Order::Claim(id, e) => {
                if let Ok(mut g) = guns.get_mut(e) {
                    g.claimed_by = Some(id);
                }
            }
            Order::Arm(id, e) => {
                let wid = match e {
                    Some(e) => match guns.get(e) {
                        Ok(g) => g.weapon.clone(),
                        Err(_) => continue,
                    },
                    None => "p9".to_string(),
                };
                let Some((ent, _, mut b, mut grip)) = q.iter_mut().find(|x| x.1.id == id) else { continue };
                let (mut w, name) = weapon_from_catalogue(&wid, b.index);
                w.burst = skill::burst_len(w.burst, &b.skill);
                (b.mag, b.burst_left, b.cooldown, b.reload_left) = (w.mag, w.burst, 0.3, 0.0);
                (b.weapon, b.class) = (w, arm_class(&wid));
                b.w6.dis = None;
                (grip.name, grip.held) = (name.to_string(), true);
                if let Some(d) = co_combat::by_id(&wid) {
                    commands.entity(ent).insert(BotArms { id: d.id, name });
                }
                if let Some(e) = e {
                    commands.entity(e).despawn();
                }
                ai.rearms += 1;
            }
        }
    }
}

// ------------------------------------------------------------------ H1: idle scenes

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Everybody walks to his spot.
    Gather,
    Play(f32),
    Gap(f32),
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub def: SceneDef,
    pub phase: Phase,
    /// Who stands on his spot; who cannot come (dead, busy, suspicious).
    pub ready: Vec<bool>,
    pub out: Vec<bool>,
}

/// What one man does in his scene right now.
#[derive(Clone, Copy, Debug)]
pub struct Role6 {
    pub at: Vec3,
    pub yaw: f32,
    pub walk: bool,
}

/// The act on his body: (act, clock, length, hand point in the world).
#[derive(Clone, Copy, Debug)]
pub struct ActNow {
    pub act: im::Act,
    pub t: f32,
    pub dur: f32,
    pub hand: Option<HandAt>,
}

fn act_of(a: SceneAct) -> im::Act {
    match a.fallback() {
        SceneAct::Smoke => im::Act::Smoke,
        SceneAct::LightUp => im::Act::LightUp,
        SceneAct::WarmHands => im::Act::WarmHands,
        SceneAct::Lean => im::Act::Lean,
        SceneAct::Stretch => im::Act::Stretch,
        SceneAct::HandTo => im::Act::HandTo,
        _ => im::Act::Talk,
    }
}

impl Scene {
    pub fn new(def: SceneDef) -> Self {
        let n = def.actors.len();
        Scene { def, phase: Phase::Gather, ready: vec![false; n], out: vec![false; n] }
    }

    /// Clock of the whole scene; `ready` / `out` were written by the men this frame.
    pub fn tick(&mut self, dt: f32) {
        let all_out = self.out.iter().all(|o| *o);
        self.phase = match self.phase {
            Phase::Gather if !all_out && self.ready.iter().zip(&self.out).all(|(r, o)| *r || *o) => Phase::Play(0.0),
            Phase::Play(_) if all_out => Phase::Gap(self.def.gap_s),
            Phase::Play(t) if t + dt >= self.def.loop_s => Phase::Gap(self.def.gap_s),
            Phase::Play(t) => Phase::Play(t + dt),
            Phase::Gap(t) if t <= dt => {
                self.ready.fill(false);
                Phase::Gather
            }
            Phase::Gap(t) => Phase::Gap(t - dt),
            p => p,
        };
    }

    /// Where actor `i` should be, None = normal patrol.
    pub fn role(&self, i: usize) -> Option<Role6> {
        let a = &self.def.actors[i];
        (!matches!(self.phase, Phase::Gap(_))).then_some(Role6 { at: a.at, yaw: a.yaw, walk: self.phase == Phase::Gather })
    }

    /// (what he leans on or stands in, what his hands do).
    pub fn acts(&self, i: usize) -> [Option<ActNow>; 2] {
        let Phase::Play(t) = self.phase else { return [None; 2] };
        let mut out = [None; 2];
        for b in self.def.beats.iter().filter(|b| b.actor == i && (b.t..b.t + b.dur).contains(&t)) {
            let a = act_of(b.act);
            out[usize::from(a != im::Act::Lean)] = Some(ActNow { act: a, t: t - b.t, dur: b.dur, hand: b.hand });
        }
        if out[1].is_none() {
            // Somebody speaks to him: he nods.
            if let Some(b) = self.def.beats.iter().find(|b| b.actor != i && act_of(b.act) == im::Act::Talk && (b.t..b.t + b.dur).contains(&t)) {
                out[1] = Some(ActNow { act: im::Act::Listen, t: t - b.t, dur: b.dur, hand: None });
            }
        }
        out
    }
}

/// What an act costs his senses (STEALTH's table): sight range, half field in degrees, hearing.
pub fn cost(a: &ActNow, light: f32, veteran: bool) -> (f32, f32, f32) {
    use im::Act::*;
    let (s, f, h): (f32, f32, f32) = match a.act {
        LightUp if im::flame(a.act, a.t) && light < 0.5 => (0.3, 55.0, 1.0),
        Smoke => (0.85, 90.0, 1.0),
        WarmHands => (0.5, 55.0, 0.7),
        Lean => (1.0, 60.0, 1.0),
        Talk | Listen => (0.8, 90.0, 0.5),
        Stretch if (0.7..1.2).contains(&a.t) => (0.0, 90.0, 1.0),
        _ => (1.0, 90.0, 1.0),
    };
    if veteran {
        (s.max(0.85), f, h.max(0.85))
    } else {
        (s, f, h)
    }
}

pub const NIGHT_BLIND_S: f32 = 3.0;
pub const NIGHT_BLIND_MULT: f32 = 0.6;

pub fn load_scenes(mut ai: ResMut<AiWorld>, level: Option<Res<LevelInfo>>, mut done: Local<Option<u32>>) {
    let id = level.map(|l| l.mission_id);
    if ai.rows.h1 && *done != id {
        *done = id;
        ai.scenes = id.and_then(co_world::maps::level).map(|l| l.scenes.into_iter().map(Scene::new).collect()).unwrap_or_default();
    }
}

/// Lays the acts over MOTION's pose (after Animation, before Rig).
pub fn idle_pose(time: Res<Time>, mut q: Query<(&mut Brain, &Transform, &Kinematics, &ProportionsC, &mut PoseC, &Health, &WeaponGrip)>, mut tel: ResMut<Telemetry>, mut worst: Local<f32>, mut played: Local<f64>) {
    let dt = time.delta_secs();
    let (mut n, t0) = (0, std::time::Instant::now());
    for (mut b, tf, k, pr, mut pose, hp, _) in &mut q {
        let b = &mut *b;
        if pose.ragdoll || !hp.alive || !co_body::pose_is_valid(&pose.pose) {
            b.w6.fade = None;
            continue;
        }
        let acts = b.w6.acts;
        if let Some((back, out)) = b.w6.dis.as_ref().and_then(|d| d.blow.arms()) {
            pose.pose = co_motion::pair::shove(&pose.pose, &pr.0, back, out);
            b.w6.fade = Some((pose.pose.clone(), 0.0));
            continue;
        }
        if acts.iter().all(|a| a.is_none()) {
            // Suspicion or the end of the beat: out of it within `OUT_S`.
            if let Some((p, t)) = &mut b.w6.fade {
                *t += dt;
                let u = *t / im::OUT_S;
                if u < 1.0 {
                    pose.pose = co_motion::pair::blend(p, &pose.pose, u, &pr.0);
                } else {
                    b.w6.fade = None;
                }
            }
            continue;
        }
        n += 1;
        for a in acts.into_iter().flatten() {
            let j = |j: co_body::Joint| pose.pose.get(j);
            let s = pr.0.height / 1.8;
            let hand = match a.hand {
                Some(HandAt::Belt) => j(co_body::Joint::Pelvis) + Vec3::new(-0.15, 0.06, -0.12) * s,
                Some(HandAt::Mouth) => j(co_body::Joint::Head) + Vec3::new(-0.02, 0.03, -0.17) * s,
                Some(HandAt::Crown) => j(co_body::Joint::HeadTop) + Vec3::new(-0.05, -0.02, -0.08) * s,
                Some(HandAt::At(p)) => Quat::from_rotation_y(-k.body_yaw) * (p - tf.translation),
                _ => j(co_body::Joint::Chest) + Vec3::new(-0.04, 0.0, -0.18) * s,
            };
            let (p, miss) = im::pose(&pose.pose, &pr.0, &im::Idle { act: a.act, t: a.t, dur: a.dur, free: false, upright: b.w6.rank == Rank::Elite, hand });
            *worst = worst.max(miss);
            pose.pose = p;
        }
        b.w6.fade = Some((pose.pose.clone(), 0.0));
    }
    *played += n as f64 * dt as f64;
    tset(&mut tel, "ai_idle_n", n as f64);
    tset(&mut tel, "ai_scene_act_s", *played);
    tset(&mut tel, "ai_idle_miss_cm", (*worst * 100.0) as f64);
    tset(&mut tel, "ai_idle_us", t0.elapsed().as_secs_f64() * 1e6);
}
