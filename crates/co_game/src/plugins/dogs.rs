//! Wave 6, lane DOG (row E7): a shepherd on a leash, its handler, and what happens when he opens the clip.
//!
//! The dog is an `Actor` with a `HitboxSet` and WITHOUT `Health` or `Bot`: no code path can kill it (CRITIC-17). Its will is
//! `co_ai::dog`, its body `co_motion::quad`, its skin `co_body::dog`; this file lends them the level, moves the vertices
//! (on the CPU, with the function the tests use) and draws the line. The handler is an ordinary guard of the level.
//! Runs after `CoSet::Ai`, when hands, arms and guards stand where they will be drawn.
//!
//! Telemetry `dog_*`. QA: `CO_DOG6_PAIR=<bot index>` (a pair on any level), `CO_DOG6_ALERT=<s>` (from second s the handler counts
//! as in combat and sees the agent), `CO_DOG6_YEAR=<year>`, `CO_DOG6_HURT=<s>` / `CO_DOG6_SHAKE=<s after the bite>`, `CO_DOGS=calm|off`.
use crate::state::*;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::view::NoFrustumCulling;
use co_ai::dog::{self as will, Dog, DogEvent, DogIn, DogMode, Handler, Hurt, Target};
use co_ai::nav::{changed_region, NavAgent, NavGrid, NavParams, NavScratch};
use co_body::dog::mesh::{dog_mesh, DogLod};
use co_body::dog::{collar_ring, hitboxes, rest_pose, skin_matrices, Leg, LEASH_M};
use co_body::Joint;
use co_core::events::NoiseKind;
use co_core::{Aabb, BodyPart, CueId, EntityId, GameEvent, Ray, Surface};
use co_input::context::{Candidate, Hand, Strike, Target as Tag};
use co_motion::quad::leash::{leash, length, paid_out, sag, POINTS, RADIUS};
use co_motion::quad::{step, Act, QuadInput, QuadState};

pub struct DogsPlugin;

/// Actor ids 950+ (bots 100+, GOLIATH 900, range dummy 9001).
pub const DOG_ID: u32 = 950;
/// Mission and index of the guard who holds the leash (MIL): the rail yard; the castle court behind the gate, where only the alarm
/// opens the clip and nobody can call the dog back (1954); the jungle camp's middle post.
const PAIRS: &[(u32, usize)] = &[(5, 1), (1, 1), (7, 1)];
/// Sides of the drawn line.
const SIDES: usize = 5;
/// The bite and the hold reach COMBAT in portions of this many seconds, so that one bite is not sixty words.
const HOLD_BEAT_S: f32 = 0.5;
/// An explosion this near, with nothing between, sends the dog home.
const BLAST_M: f32 = 7.0;

impl Plugin for DogsPlugin {
    fn build(&self, app: &mut App) {
        if w6_off("E7") || std::env::var("CO_DOGS").is_ok_and(|v| v == "off") {
            return;
        }
        app.add_systems(PostStartup, spawn_dogs)
            .add_systems(Update, offer_shake_off.in_set(ContextSet::Submit))
            .add_systems(Update, (dogs, tell_the_guards).chain().after(CoSet::Ai).before(CoSet::Combat));
    }
}

/// One level of detail, ready to bend.
struct Skin {
    pos: Vec<Vec3>,
    nrm: Vec<Vec3>,
    on: Vec<[(u16, f32); 4]>,
    mesh: Handle<Mesh>,
}

#[derive(Component)]
struct DogC {
    will: Dog,
    body: QuadState,
    handler: EntityId,
    nav: NavAgent,
    skins: [Skin; 3],
    shown: usize,
    skin_e: Entity,
    line_e: Entity,
    line: Handle<Mesh>,
    /// Seconds since the clip opened, and the free end of the line.
    free: Option<(f32, Vec3, Vec3)>,
    bark: f32,
    owed: f32,
    beat: f32,
    gather_at: f32,
    sore: Leg,
    bites: u32,
    hurt_done: bool,
}

#[derive(Resource, Default)]
struct DogGrid {
    grid: Option<NavGrid>,
    scratch: NavScratch,
    prev: Vec<(Aabb, bool)>,
    alarm: bool,
    build_ms: f64,
}

struct Qa {
    alert: Option<f32>,
    hurt: Option<f32>,
    shake: Option<f32>,
    calm: bool,
}

fn env_f(k: &str) -> Option<f32> {
    std::env::var(k).ok().and_then(|v| v.parse().ok())
}

fn tube_indices() -> Vec<u32> {
    let mut idx = Vec::with_capacity((POINTS - 1) * SIDES * 6);
    for i in 0..POINTS as u32 - 1 {
        for s in 0..SIDES as u32 {
            let (a, b, n) = (i * SIDES as u32 + s, i * SIDES as u32 + (s + 1) % SIDES as u32, SIDES as u32);
            idx.extend([a, b, a + n, b, b + n, a + n]);
        }
    }
    idx
}

fn tube(points: &[Vec3; POINTS]) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let (mut pos, mut nrm) = (Vec::with_capacity(POINTS * SIDES), Vec::with_capacity(POINTS * SIDES));
    for i in 0..POINTS {
        let d = (points[(i + 1).min(POINTS - 1)] - points[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        let a = d.any_orthonormal_vector();
        let b = d.cross(a);
        for s in 0..SIDES {
            let (sn, cs) = (s as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            let n = a * cs + b * sn;
            pos.push((points[i] + n * RADIUS).to_array());
            nrm.push(n.to_array());
        }
    }
    (pos, nrm)
}

#[allow(clippy::too_many_arguments)]
fn spawn_dogs(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    level: Option<Res<LevelInfo>>,
    solids: Res<WorldSolids>,
    bots: Query<(&Actor, &Transform), With<Bot>>,
    mut tel: ResMut<Telemetry>,
) {
    let (mission, year) = level.as_ref().map_or((0, 1965), |l| (l.mission_id, l.era_year));
    let year = env_f("CO_DOG6_YEAR").map_or(year, |y| y as u32);
    let asked = std::env::var("CO_DOG6_PAIR").ok().and_then(|v| v.parse::<usize>().ok());
    let mut n = 0;
    for index in asked.into_iter().chain(PAIRS.iter().filter(|p| asked.is_none() && p.0 == mission).map(|p| p.1)) {
        let handler = EntityId(100 + index as u32);
        let Some((_, htf)) = bots.iter().find(|b| b.0.id == handler) else { continue };
        let yaw = htf.rotation.to_euler(EulerRot::YXZ).0;
        let man = Handler { pos: htf.translation, yaw, speed: 0.0, ok: true, alert: 0 };
        let mut at = will::heel_spot(&man);
        at.y = solids.ground_height(at.x, at.z, at.y);
        let fur = mats.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, reflectance: 0.2, ..default() });
        let leather = mats.add(StandardMaterial { base_color: Color::srgb(0.30, 0.17, 0.09), perceptual_roughness: 0.7, ..default() });
        let skins = [DogLod::Near, DogLod::Mid, DogLod::Far].map(|lod| {
            let b = dog_mesh(lod).bake();
            let mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, b.pos.clone())
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, b.nrm.clone())
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.uv.clone())
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, b.rgba.clone())
                .with_inserted_indices(Indices::U32(b.idx.clone()));
            Skin {
                pos: b.pos.iter().map(|p| Vec3::from(*p)).collect(),
                nrm: b.nrm.iter().map(|p| Vec3::from(*p)).collect(),
                on: b.joints.iter().zip(&b.weights).map(|(j, w)| std::array::from_fn(|k| (j[k], w[k]))).collect(),
                mesh: meshes.add(mesh),
            }
        });
        let (p, nn) = tube(&[Vec3::ZERO; POINTS]);
        let line = meshes.add(
            Mesh::new(PrimitiveTopology::TriangleList, default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nn)
                .with_inserted_indices(Indices::U32(tube_indices())),
        );
        let line_e = commands.spawn((Name::new("Leash"), Mesh3d(line.clone()), MeshMaterial3d(leather), Transform::default(), Visibility::default(), NoFrustumCulling)).id();
        let skin_e = commands.spawn((Name::new("DogSkin"), Mesh3d(skins[0].mesh.clone()), MeshMaterial3d(fur), Transform::default(), Visibility::default(), NoFrustumCulling)).id();
        let dog = DogC {
            will: Dog::new(at, yaw, year),
            body: QuadState::new(),
            handler,
            nav: NavAgent::default(),
            skins,
            shown: 0,
            skin_e,
            line_e,
            line,
            free: None,
            bark: 9.0,
            owed: 0.0,
            beat: 0.0,
            gather_at: 0.0,
            sore: Leg::LF,
            bites: 0,
            hurt_done: false,
        };
        // The empty grip tells GEAR "unarmed"; without one it hands every actor a rifle.
        commands
            .spawn((Name::new("Dog"), Actor { id: EntityId(DOG_ID + n), team: 1 }, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), Visibility::default(), HitboxSet::default(), WeaponGrip::default(), dog))
            .add_child(skin_e);
        n += 1;
        eprintln!("[dog6] dog {} with guard {} at {at:.1} (mission {mission}, {year})", DOG_ID + n - 1, handler.0);
    }
    commands.insert_resource(DogGrid::default());
    tel.set("dog_n", n as f64);
}

/// HAND or STRIKE, one press, whatever the view (CRITIC-1, CRITIC-9).
fn offer_shake_off(dogs: Query<(&DogC, &Actor)>, me: Query<&Transform, With<Player>>, mut out: ResMut<ContextCandidates>) {
    let Ok(me) = me.single() else { return };
    for (d, a) in &dogs {
        if d.will.mode == DogMode::Latched && d.will.t >= will::SHAKE_AFTER_S {
            let pos = me.translation + Vec3::Y * 1.2;
            out.0.push(Candidate { hand: Hand::ShakeOff, target: Tag::Actor(a.id.0), pos, range: 3.0, dist: 0.0, clear: true, any_angle: true, word: Hand::ShakeOff.word() });
        }
    }
}

/// Headroom of a walking dog, and of the ways it plans: a rail or a kerb between two free places lifts it by up to 0.25 m, and
/// under a wagon's coupling that is the difference between passing and standing there for ever.
const DOG_HIGH: f32 = 1.0;
const PLAN_HIGH: f32 = 1.25;

fn dog_grid(min: Vec3, max: Vec3, live: &[Aabb], terrain: co_core::Terrain, max_plan_us: f32) -> NavGrid {
    let mut g = NavGrid::build_on(min, max, live, terrain, NavParams { height: PLAN_HIGH, max_plan_us, ..default() });
    g.p.height = DOG_HIGH;
    g
}

fn sync_grid(g: &mut DogGrid, solids: &WorldSolids, changed: bool, mission: u32) {
    if g.grid.is_some() && !changed {
        return;
    }
    let live = || solids.solids.iter().filter(|s| s.alive).map(|s| s.aabb).collect::<Vec<_>>();
    let now: Vec<(Aabb, bool)> = solids.solids.iter().map(|s| (s.aabb, s.alive)).collect();
    match &mut g.grid {
        None => {
            let t0 = std::time::Instant::now();
            let b = co_world::maps::level(mission).map(|d| (d.bounds.min, d.bounds.max)).unwrap_or((Vec3::splat(-60.0), Vec3::splat(60.0)));
            g.grid = Some(dog_grid(b.0, b.1, &live(), solids.terrain.clone(), 500.0));
            g.build_ms = t0.elapsed().as_secs_f64() * 1e3;
        }
        Some(grid) => {
            if let Some(r) = changed_region(&g.prev, &now) {
                grid.p.height = PLAN_HIGH;
                grid.rebuild_region(&live(), r);
                grid.p.height = DOG_HIGH;
            }
        }
    }
    g.prev = now;
}

fn sees(solids: &WorldSolids, from: Vec3, to: Vec3) -> bool {
    let d = to - from;
    let l = d.length();
    l < 0.1 || solids.raycast(&Ray { origin: from, dir: d / l }, l - 0.05).is_none()
}

/// Next corner of the dog's way to its goal; None = straight on.
fn next_corner(d: &Dog, agent: &mut NavAgent, nav: &NavGrid, scratch: &mut NavScratch, dt: f32) -> Option<Vec3> {
    use DogMode as M;
    let walks = !matches!(d.mode, M::Gather | M::Leap | M::Latched) && (d.mode.loose() || matches!(d.mode, M::Return | M::Guard | M::LimpHome));
    if !walks {
        agent.clear();
        return None;
    }
    if agent.needs_plan(d.pos, d.goal, nav.version) {
        agent.plan(nav, scratch, d.pos, d.goal);
    }
    agent.waypoint(d.pos, dt)
}

/// What the body plays for a will.
fn act_of(d: &Dog, bark: f32) -> (Act, f32) {
    use DogMode as M;
    let still = d.vel.with_y(0.0).length() < 0.3;
    match d.mode {
        M::Sit => (Act::Sit, d.t),
        M::Rest | M::Out => (Act::LieDown, d.t),
        M::Alert => (Act::Alert, d.t),
        M::Strain => (if still { Act::Strain } else { Act::Move }, d.t),
        M::Unclip => (Act::Unclip, d.t),
        M::Gather => (Act::Gather, d.t),
        M::Leap => (Act::Leap, d.t),
        M::Latched => (Act::Latched, d.t),
        M::Miss => (Act::Miss, d.t),
        M::Shaken if d.t >= 0.8 => (Act::ShakeCoat, d.t - 0.8),
        M::Shaken => (Act::Shaken, d.t),
        M::Yelp => (Act::Yelp, d.t),
        M::LimpHome => (Act::Limp, d.t),
        M::Asleep => (Act::Sleep, d.t),
        M::Bay | M::Search | M::Guard if still && bark < 0.42 => (Act::Bark, bark),
        M::Search | M::Guard if still => (Act::Alert, d.t),
        M::Heel | M::Chase | M::Return | M::Bay | M::Search | M::Guard => (Act::Move, d.t),
    }
}

type ManQ<'w, 's> = Query<'w, 's, (&'static Actor, &'static Transform, &'static Kinematics, &'static Health, Option<&'static ConditionC>, &'static Awareness, Option<&'static PoseC>), (With<Bot>, Without<DogC>, Without<Player>)>;
/// BRAIN's guards hold their fire while one of these stands in the way (`AiWorld.dogs`).
fn tell_the_guards(ai: Option<ResMut<super::bots::AiWorld>>, q: Query<&DogC>) {
    if let Some(mut ai) = ai.filter(|_| !q.is_empty()) {
        ai.dogs.clear();
        // One that lies there asleep or hurt is no shield.
        ai.dogs.extend(q.iter().filter(|d| !matches!(d.will.mode, DogMode::Out | DogMode::Asleep)).map(|d| d.will.pos));
    }
}

type MeQ<'w, 's> = Query<'w, 's, (&'static Actor, &'static Transform, &'static Kinematics, &'static Health, Option<&'static PoseC>, Option<&'static super::player::Controller>), (With<Player>, Without<DogC>, Without<Bot>)>;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn dogs(
    mut commands: Commands,
    time: Res<Time>,
    level: Option<Res<LevelInfo>>,
    solids: Res<WorldSolids>,
    action: Res<ContextAction>,
    mut grid: ResMut<DogGrid>,
    mut bus: SimBus,
    (mut kicks, mut darts, mut cues, mut grips): (EventReader<KickHit>, EventReader<Sedated>, EventWriter<SoundCue>, EventWriter<super::animation::DogGrip>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut tel: ResMut<Telemetry>,
    mut q: Query<(&Actor, &mut Transform, &mut HitboxSet, &mut DogC), (Without<Bot>, Without<Player>)>,
    men: ManQ,
    me: MeQ,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    mut clock: Local<f32>,
    mut qa: Local<Option<Qa>>,
) {
    let news = bus.read_new();
    if q.is_empty() {
        return;
    }
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    *clock += dt;
    let now = *clock;
    let qa = qa.get_or_insert_with(|| Qa { alert: env_f("CO_DOG6_ALERT"), hurt: env_f("CO_DOG6_HURT"), shake: env_f("CO_DOG6_SHAKE"), calm: std::env::var("CO_DOGS").is_ok_and(|v| v == "calm") });
    let mission = level.as_ref().map_or(0, |l| l.mission_id);
    let g = &mut *grid;
    sync_grid(g, &solids, solids.is_changed(), mission);
    g.alarm |= news.iter().any(|e| matches!(e, GameEvent::AlarmRaised { .. }));
    let DogGrid { grid: Some(nav), scratch, alarm, build_ms, .. } = g else { return };
    let kicks: Vec<(EntityId, Vec3)> = kicks.read().filter_map(|k| if let KickTarget::Actor(a) = k.target { Some((a, k.dir)) } else { None }).collect();
    let darts: Vec<EntityId> = darts.read().map(|s| s.victim).collect();
    let eye = cam.single().map_or(Vec3::ZERO, |c| c.translation());
    let forced = qa.alert.is_some_and(|s| now >= s);
    let mine = me.single().ok();

    for (id, mut tf, mut hb, mut d) in &mut q {
        let d = &mut *d;
        // --- the world as the dog gets it
        let man = men.iter().find(|m| m.0.id == d.handler);
        let handler = man.map(|(_, htf, k, hp, cond, aw, _)| Handler {
            pos: htf.translation,
            yaw: k.body_yaw,
            speed: k.velocity.with_y(0.0).length(),
            ok: hp.alive && cond.is_none_or(|c| c.kind < CondKind::Down),
            alert: if forced { 4 } else { aw.state as u8 },
        });
        let head = d.will.pos + Vec3::Y * 0.6;
        let target = mine.map(|(_, ptf, k, hp, _, ctl)| {
            let near = head.distance(ptf.translation) < 40.0;
            let line = near && (sees(&solids, head, ptf.translation + Vec3::Y * 1.0) || sees(&solids, head, ptf.translation + Vec3::Y * 0.4));
            let told = man.is_some_and(|m| m.5.state == AlertState::Combat && m.5.last_known.is_some_and(|p| p.distance(ptf.translation) < 2.0));
            Target { pos: ptf.translation, vel: k.velocity, alive: hp.alive, seen: line && (forced || told || d.will.mode.loose()), rolling: ctl.is_some_and(|c| c.rolling()), hp: hp.hp }
        });
        let scent = man.and_then(|m| if m.5.state == AlertState::Unaware { None } else { m.5.last_known });
        // The player's left forearm, between elbow and wrist.
        let arm = mine.map(|(_, ptf, _, _, pose, _)| match pose {
            Some(p) if !p.ragdoll => ptf.transform_point(p.pose.get(Joint::ElbowL).lerp(p.pose.get(Joint::WristL), 0.55)),
            _ => ptf.translation + Vec3::Y * 1.1,
        });
        let hurt = if darts.contains(&id.id) {
            Some(Hurt::Dart)
        } else if news.iter().any(|e| match e {
            GameEvent::BodyHit { victim, .. } => *victim == id.id,
            // Blast damage goes to actors with `Health` only.
            GameEvent::Noise { pos, kind: NoiseKind::Explosion, .. } => pos.distance(d.will.pos) < BLAST_M && sees(&solids, *pos + Vec3::Y * 0.3, head),
            _ => false,
        }) || (!d.hurt_done && qa.hurt.is_some_and(|s| now >= s)) {
            d.hurt_done = true;
            Some(Hurt::Wound)
        } else {
            kicks.iter().find(|k| k.0 == id.id).map(|k| Hurt::Kick { dir: k.1 })
        };
        let pressed = action.hand_on(Tag::Actor(id.id.0)) || (action.strike_pressed && action.tag.is_some_and(|t| t.strike == Strike::ShakeOff && t.target == Tag::Actor(id.id.0)));
        // Route: straight where the way is free, else the next corner.
        let corner = next_corner(&d.will, &mut d.nav, nav, scratch, dt);
        let clear = target.is_some_and(|t| {
            let (a, b) = (d.will.pos, t.pos);
            (b.y - a.y).abs() < 0.8 && sees(&solids, a + Vec3::Y * 0.5, b + Vec3::Y * 0.7) && sees(&solids, a + Vec3::Y * 1.3, b + Vec3::Y * 1.3)
        });
        let walk = |p: Vec3, s: Vec3| nav.move_body(p, s);
        let shake_off = pressed || (d.will.mode == DogMode::Latched && qa.shake.is_some_and(|s| d.will.t >= s));
        // MIL: in 1954 nobody can call it back, so on the first lesson only the alarm lets it go.
        let may_release = forced || mission != 1 || *alarm;
        d.will.step(&DogIn { handler, target, scent, corner, may_release, clear, shake_off, hurt, calm: qa.calm, arm, walk: &walk }, dt);

        // --- what the others hear and feel of it
        d.bark += dt;
        let mouth = d.will.pos + Vec3::Y * 0.7 + will::fwd(d.will.yaw) * 0.45;
        let mut say = |cue: CueId, loud: f32, dur_s: f32| {
            cues.write(SoundCue { cue, pos: mouth, normal: None, vel: Vec3::ZERO, loud, dur_s, surface: Surface::Stone, source: id.id, hold: None });
        };
        let bite = |bus: &mut SimBus, damage: f32| {
            if let (Some(m), Some(a)) = (mine, arm) {
                bus.emit(GameEvent::BodyHit { victim: m.0.id, shooter: id.id, part: BodyPart::LowerArmL, pos: a, dir: will::fwd(d.will.yaw), damage, energy_j: 40.0, projectile: None });
            }
        };
        for e in &d.will.events {
            match *e {
                DogEvent::Bark => {
                    d.bark = 0.0;
                    say(CueId::Bark, 0.35, 0.0);
                }
                DogEvent::Growl => say(CueId::Growl, 0.2, 0.5),
                DogEvent::Clip => {
                    let ring = tf.transform_point(collar_ring(&rest_pose()));
                    d.free = Some((0.0, ring, Vec3::ZERO));
                    tel.add("dog_releases", 1.0);
                }
                DogEvent::Gather => {
                    d.gather_at = now;
                    tel.add("dog_gathers", 1.0);
                    tel.set("dog_leap_range_m", d.will.leap_from as f64);
                }
                DogEvent::Leap => tel.add("dog_leaps", 1.0),
                DogEvent::Bite(x) => {
                    d.bites += 1;
                    (d.owed, d.beat) = (0.0, 0.0);
                    bite(&mut bus, x);
                    say(CueId::Bite, 0.25, 0.0);
                    tel.set("dog_warn_s", (now - d.gather_at) as f64);
                    tel.set("dog_bites", d.bites as f64);
                }
                DogEvent::Hold(x) => d.owed += x,
                DogEvent::LetGo { thrown } => tel.add(if thrown { "dog_shaken_off" } else { "dog_let_go" }, 1.0),
                DogEvent::Missed => {
                    tel.add("dog_misses", 1.0);
                    tel.set("dog_bite_miss_cm", d.will.miss_m as f64 * 100.0);
                }
                DogEvent::Yelp => {
                    say(CueId::Hurt, 0.3, 0.0);
                    tel.add("dog_yelps", 1.0);
                }
                DogEvent::Recalled => tel.add("dog_recalls", 1.0),
                DogEvent::Shake => tel.add("dog_shakes", 1.0),
            }
        }
        d.beat += dt;
        if d.owed > 0.0 && (d.beat >= HOLD_BEAT_S || d.will.mode != DogMode::Latched) {
            bite(&mut bus, d.owed);
            (d.owed, d.beat) = (0.0, 0.0);
        }

        // --- body
        let (act, t) = act_of(&d.will, d.bark);
        let sore = (d.will.mode == DogMode::LimpHome).then_some(d.sore);
        let ground = |x: f32, z: f32| nav.ground_at(x, z, d.will.pos.y);
        let bite_at = if d.will.mode == DogMode::Latched { arm } else { None };
        let pose = step(&mut d.body, &QuadInput { pos: d.will.pos, yaw: d.will.yaw, vel: d.will.vel, act, t, look: d.will.look, bite: bite_at, sore, ground: &ground }, dt);
        *tf = Transform::from_translation(d.will.pos).with_rotation(Quat::from_rotation_y(d.will.yaw));
        let place = tf.compute_affine();
        hb.parts.clear();
        hb.parts.extend(hitboxes(&pose).map(|(p, c)| (p, co_core::Capsule { a: place.transform_point3(c.a), b: place.transform_point3(c.b), radius: c.radius })));

        // --- skin
        let far = eye.distance(d.will.pos);
        let lod = if far < 14.0 { 0 } else if far < 32.0 { 1 } else { 2 };
        if lod != d.shown {
            d.shown = lod;
            commands.entity(d.skin_e).insert(Mesh3d(d.skins[lod].mesh.clone()));
        }
        let k = skin_matrices(&pose);
        let s = &d.skins[lod];
        if let Some(m) = meshes.get_mut(&s.mesh) {
            let (mut pos, mut nrm) = (Vec::with_capacity(s.pos.len()), Vec::with_capacity(s.pos.len()));
            for i in 0..s.pos.len() {
                let (mut p, mut n) = (Vec3::ZERO, Vec3::ZERO);
                for &(b, w) in s.on[i].iter().filter(|x| x.1 > 0.0) {
                    p += k[b as usize].transform_point3(s.pos[i]) * w;
                    n += k[b as usize].transform_vector3(s.nrm[i]) * w;
                }
                pos.push(p.to_array());
                nrm.push(n.normalize_or(Vec3::Y).to_array());
            }
            m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
            m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
        }

        // --- the line: hand to ring while it is clipped; after the clip the end falls, and 1 s later it hangs from the fist
        let ring = place.transform_point3(collar_ring(&pose));
        let hand = man.and_then(|m| m.6.filter(|p| !p.ragdoll).map(|p| m.1.transform_point(p.pose.get(Joint::WristL).lerp(p.pose.get(Joint::FingerTipL), 0.45))));
        if d.will.mode.on_leash() && d.will.mode != DogMode::Unclip {
            d.free = None;
        } else if d.free.is_none() && d.will.mode != DogMode::Unclip {
            // Hurt while it was still clipped: he lets go, or 10 m of line would follow it home.
            d.free = Some((0.0, ring, Vec3::ZERO));
        }
        // --- what it does to the men: MOTION poses the handler's hand and the bitten arm
        {
            use co_motion::dogfolk::{Hold, RELEASE_S, SHAKE_S};
            let (t, jaws) = (d.will.t, d.will.pos + Vec3::Y * 0.8);
            let grip = match d.will.mode {
                DogMode::Unclip => Some((d.handler, Hold::Release { t }, ring)),
                m if m.on_leash() => Some((d.handler, Hold::Line { strain: if m == DogMode::Strain { t / 0.3 } else { 0.0 } }, ring)),
                DogMode::Latched => mine.map(|m| (m.0.id, Hold::Bitten { t, shake: None }, jaws)),
                DogMode::Shaken if t < SHAKE_S => mine.map(|m| (m.0.id, Hold::Bitten { t: 9.0, shake: Some(t) }, jaws)),
                // The clip opened a moment ago: his arm still points after it.
                DogMode::Chase => d.free.map(|f| will::UNCLIP_S + f.0).filter(|t| *t < RELEASE_S).map(|t| (d.handler, Hold::Release { t }, ring)),
                _ => None,
            };
            if let Some((man, hold, at)) = grip {
                grips.write(super::animation::DogGrip { man, hold, at });
            }
        }
        let floor_y = d.will.pos.y;
        let drawn = hand.map(|h| {
            let hy = man.map_or(floor_y, |m| m.1.translation.y);
            let (end, len) = match &mut d.free {
                None => (ring, paid_out(h.distance(ring), LEASH_M)),
                Some((t, end, v)) => {
                    *t += dt;
                    v.y -= 9.81 * dt;
                    *end += *v * dt;
                    // The hand keeps the other end; later it takes the line up.
                    let len = LEASH_M + (0.6 - LEASH_M) * ((*t - 1.0) / 0.6).clamp(0.0, 1.0);
                    let off = *end - h;
                    if off.length() > len {
                        *end = h + off * (len / off.length());
                        *v *= 0.9;
                    }
                    if end.y < hy + RADIUS {
                        end.y = hy + RADIUS;
                        *v *= 0.8;
                        v.y = 0.0;
                    }
                    (*end, len)
                }
            };
            let line = leash(h, end, len, &|_, _| hy.min(floor_y));
            (line, len, h, end)
        });
        commands.entity(d.line_e).insert(if drawn.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((line, len, h, end)) = drawn {
            if let Some(m) = meshes.get_mut(&d.line) {
                let (p, n) = tube(&line);
                m.insert_attribute(Mesh::ATTRIBUTE_POSITION, p);
                m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, n);
            }
            tel.set("dog_leash_m", length(&line) as f64);
            tel.set("dog_leash_sag_m", sag(&line) as f64);
            if d.free.is_none() {
                // Only a line that is too short for its ends can be off: 0 while the man keeps his dog in reach.
                let over = (h.distance(end) - LEASH_M).max(0.0);
                let worst = tel.counters.get("dog_leash_over_cm").copied().unwrap_or(0.0).max(over as f64 * 100.0);
                tel.set("dog_leash_over_cm", worst);
                tel.set("dog_leash_paid_m", len as f64);
            }
        }
        if let Some(a) = bite_at {
            let off = place.transform_point3(pose.bite_point()).distance(a) as f64 * 100.0;
            let worst = tel.counters.get("dog_jaw_off_cm").copied().unwrap_or(0.0).max(off);
            tel.set("dog_jaw_off_cm", worst);
        }
        tel.set("dog_act", d.will.mode as u8 as f64);
        tel.set("dog_mode_s", d.will.t as f64);
        tel.set("dog_speed", d.will.vel.with_y(0.0).length() as f64);
        tel.set("dog_gait", d.body.gait as u8 as f64);
        tel.set("dog_x", d.will.pos.x as f64);
        tel.set("dog_y", d.will.pos.y as f64);
        tel.set("dog_z", d.will.pos.z as f64);
        tel.set("dog_yaw", d.will.yaw as f64);
        tel.set("dog_lod", lod as f64);
        tel.set("dog_loose", d.will.mode.loose() as u8 as f64);
    }
    tel.set("dog_grid_ms", *build_ms);
    tel.set("dog_us", t0.elapsed().as_secs_f64() * 1e6);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tube_has_all_its_faces() {
        let line: [Vec3; POINTS] = std::array::from_fn(|i| Vec3::new(i as f32 * 0.05, 0.0, 0.0));
        let (p, n) = tube(&line);
        let idx = tube_indices();
        assert_eq!((p.len(), n.len(), idx.len()), (POINTS * SIDES, POINTS * SIDES, (POINTS - 1) * SIDES * 6));
        // Every face looks away from the axis.
        for t in idx.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(p[t[k] as usize]));
            let mid = (a + b + c) / 3.0;
            assert!((b - a).cross(c - a).dot(mid.with_x(0.0)) > 0.0);
        }
    }

    /// CRITIC-17: nothing that kills looks at a dog, because it has neither `Health` nor `Bot`.
    #[test]
    fn a_dog_has_no_life_to_lose() {
        let src = include_str!("dogs.rs");
        let spawn = &src[src.find("Name::new(\"Dog\")").unwrap()..];
        let spawn = &spawn[..spawn.find(".add_child").unwrap()];
        assert!(!spawn.contains("Health") && !spawn.contains("Bot"), "{spawn}");
        let g = WeaponGrip::default();
        assert!(spawn.contains("WeaponGrip::default()") && g.name.is_empty() && !g.held, "GEAR would give it a rifle");
    }

    #[test]
    fn every_pair_names_a_guard_on_the_ground() {
        for (mission, bot) in PAIRS {
            let def = co_world::maps::level(*mission).expect("level");
            let b = &def.bots[*bot];
            assert_eq!(b.role, "guard", "M{mission} bot {bot}");
            assert!(b.patrol.len() > 1, "a handler walks his round");
        }
    }

    /// On the real geometry of its levels the loose dog reaches the agent from its handler's whole round.
    #[test]
    fn a_loose_dog_gets_there_on_its_levels() {
        let dt = 1.0 / 60.0;
        for (mission, bot) in PAIRS {
            let def = co_world::maps::level(*mission).expect("level");
            let solids: Vec<Aabb> = def.solids.iter().map(|s| Aabb::new(s.center - s.size * 0.5, s.center + s.size * 0.5)).collect();
            let grid = dog_grid(def.bounds.min, def.bounds.max, &solids, def.terrain(), f32::INFINITY);
            let mut scratch = NavScratch::default();
            let mut from = def.bots[*bot].patrol.clone();
            let mut to: Vec<Vec3> = def.bots.iter().filter(|b| b.pos.y < 0.4).map(|b| b.pos).collect();
            if *mission == 5 {
                // The place where it stood still on 28 December.
                from.push(Vec3::new(14.8, 0.0, 51.2));
                to.insert(0, Vec3::new(7.89, 0.0, 50.12));
            }
            let (mut n, mut stood) = (0, vec![]);
            for a in &from {
                for b in to.iter().filter(|b| b.distance(*a) < 45.0 && b.distance(*a) > 5.0) {
                    let Some(node) = grid.snap(*a, 1.5) else { continue };
                    let mut d = Dog::new(grid.node_pos(node), 0.0, 1972);
                    d.mode = DogMode::Chase;
                    let mut agent = NavAgent::default();
                    let see = |p: Vec3, q: Vec3| {
                        let v = q - p;
                        !solids.iter().any(|s| s.ray(&Ray { origin: p, dir: v.normalize() }, v.length() - 0.05).is_some())
                    };
                    let mut t = 0.0;
                    while t < 25.0 && d.mode != DogMode::Latched {
                        let corner = next_corner(&d, &mut agent, &grid, &mut scratch, dt);
                        let clear = see(d.pos + Vec3::Y * 0.5, *b + Vec3::Y * 0.7) && see(d.pos + Vec3::Y * 1.3, *b + Vec3::Y * 1.3);
                        let target = Some(Target { pos: *b, vel: Vec3::ZERO, alive: true, seen: true, rolling: false, hp: 100.0 });
                        let handler = Some(Handler { pos: *a, yaw: 0.0, speed: 0.0, ok: true, alert: 4 });
                        d.step(&DogIn { handler, target, scent: None, corner, may_release: true, clear, shake_off: false, hurt: None, calm: false, arm: None, walk: &|p, s| grid.move_body(p, s) }, dt);
                        t += dt;
                    }
                    n += 1;
                    if d.mode != DogMode::Latched {
                        stood.push(format!("{a:.1} -> {b:.1}: {:?} at {:.1}, corner {:?}, path {:?}", d.mode, d.pos, agent.remaining().first(), agent.status));
                    }
                }
            }
            println!("M{mission}: {} of {n} chases end in a bite", n - stood.len());
            stood.iter().for_each(|s| println!("  {s}"));
            assert!(n > 0 && stood.is_empty());
        }
    }

    /// The real `dogs` system without a window: a guard of the level, his dog, the agent `at`.
    struct Yard {
        w: World,
        frame: Schedule,
        me: Entity,
        man: Entity,
        dog: Entity,
        t: f32,
    }

    impl Yard {
        fn new(at: Vec3) -> Self {
            let mut w = World::new();
            w.init_resource::<Time>();
            w.init_resource::<WorldSolids>();
            w.init_resource::<ContextAction>();
            w.init_resource::<DogGrid>();
            w.init_resource::<Telemetry>();
            w.init_resource::<Assets<Mesh>>();
            w.init_resource::<Events<SimEvent>>();
            w.init_resource::<Events<KickHit>>();
            w.init_resource::<Events<Sedated>>();
            w.init_resource::<Events<SoundCue>>();
            w.init_resource::<Events<super::super::animation::DogGrip>>();
            let me = w.spawn((Player, Actor { id: EntityId(1), team: 0 }, Transform::from_translation(at), Kinematics::default(), Health::default(), super::super::player::Controller::default())).id();
            let man = w.spawn((Bot, Actor { id: EntityId(100), team: 1 }, Transform::default(), Kinematics::default(), Health::default(), Awareness::default())).id();
            w.spawn((MainCamera, GlobalTransform::default()));
            let (skin_e, line_e) = (w.spawn_empty().id(), w.spawn_empty().id());
            let skins = [0; 3].map(|_| Skin { pos: vec![], nrm: vec![], on: vec![], mesh: default() });
            let heel = will::heel_spot(&Handler { pos: Vec3::ZERO, yaw: 0.0, speed: 0.0, ok: true, alert: 0 });
            let c = DogC { will: Dog::new(heel, 0.0, 1972), body: QuadState::new(), handler: EntityId(100), nav: default(), skins, shown: 0, skin_e, line_e, line: default(), free: None, bark: 9.0, owed: 0.0, beat: 0.0, gather_at: 0.0, sore: Leg::LF, bites: 0, hurt_done: false };
            let dog = w.spawn((Actor { id: EntityId(DOG_ID), team: 1 }, Transform::from_translation(heel), HitboxSet::default(), c)).id();
            let mut frame = Schedule::default();
            frame.add_systems(dogs);
            Self { w, frame, me, man, dog, t: 0.0 }
        }
        fn mode(&self) -> DogMode {
            self.w.get::<DogC>(self.dog).unwrap().will.mode
        }
        fn tick(&mut self) {
            self.t += 1.0 / 60.0;
            self.w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
            self.frame.run(&mut self.w);
            self.w.flush();
        }
        fn until(&mut self, s: f32, m: DogMode) -> bool {
            let end = self.t + s;
            while self.t < end && self.mode() != m {
                self.tick();
            }
            self.mode() == m
        }
        /// He has the agent before his eyes, as BRAIN writes it.
        fn combat(&mut self) {
            let at = self.w.get::<Transform>(self.me).unwrap().translation;
            let mut a = self.w.get_mut::<Awareness>(self.man).unwrap();
            (a.state, a.last_known) = (AlertState::Combat, Some(at));
        }
        fn count(&self, k: &str) -> f64 {
            self.w.resource::<Telemetry>().counters.get(k).copied().unwrap_or(0.0)
        }
    }

    /// No hook: a guard who fights opens the clip, the dog bites, and the agent gets rid of it with the key or with a roll.
    #[test]
    fn let_go_by_a_guard_and_shaken_off_by_key_or_roll() {
        for by_roll in [false, true] {
            let mut y = Yard::new(Vec3::new(3.0, 0.0, -14.0));
            (0..120).for_each(|_| y.tick());
            assert!(y.mode().on_leash() && y.count("dog_releases") == 0.0, "a quiet guard keeps his dog");
            let held = |y: &mut Yard, id: u32| y.w.resource_mut::<Events<super::super::animation::DogGrip>>().drain().filter(|g| g.man == EntityId(id)).count();
            assert!(held(&mut y, 100) > 0, "the handler's hand has the line");
            y.combat();
            assert!(y.until(12.0, DogMode::Latched), "{:?}", y.mode());
            y.tick();
            assert!(held(&mut y, 1) > 0, "MOTION is told of the bitten arm");
            println!("DOG released, bites {:.1} s after the guard's alarm", y.t - 2.0);
            assert_eq!((y.count("dog_releases"), y.count("dog_bites")), (1.0, 1.0));
            // Too early to shake it off, then the key.
            (0..45).for_each(|_| y.tick());
            assert_eq!(y.mode(), DogMode::Latched);
            if by_roll {
                y.w.get_mut::<super::super::player::Controller>(y.me).unwrap().roll = Some(super::super::player::Rolling { t: 0.0, dir: Vec3::X, entry: 3.0, stand: false, done_m: 0.0 });
            } else {
                let tag = co_input::context::Tag { hand: Hand::ShakeOff, strike: Strike::ShakeOff, target: Tag::Actor(DOG_ID), pos: Vec3::ZERO, word: "" };
                *y.w.resource_mut::<ContextAction>() = ContextAction { tag: Some(tag), hand_pressed: true, strike_pressed: false };
            }
            y.tick();
            assert_eq!((y.mode(), y.count("dog_shaken_off")), (DogMode::Shaken, 1.0), "roll {by_roll}");
        }
    }

    /// Nobody is bitten in the middle of a roll, and a dart puts a loose dog to sleep.
    #[test]
    fn a_roll_cannot_be_bitten_and_a_dart_ends_it() {
        let mut y = Yard::new(Vec3::new(3.0, 0.0, -14.0));
        y.combat();
        assert!(y.until(12.0, DogMode::Leap));
        y.w.get_mut::<super::super::player::Controller>(y.me).unwrap().roll = Some(super::super::player::Rolling { t: 0.0, dir: Vec3::X, entry: 3.0, stand: false, done_m: 0.0 });
        (0..45).for_each(|_| y.tick());
        assert_eq!((y.count("dog_bites"), y.count("dog_misses")), (0.0, 1.0));
        y.w.send_event(Sedated { victim: EntityId(DOG_ID), by: EntityId(1), part: BodyPart::Chest, seconds_to_sleep: 3.0 });
        (0..600).for_each(|_| y.tick());
        assert_eq!(y.mode(), DogMode::Asleep);
        let told = |y: &mut Yard| {
            y.w.init_resource::<super::super::bots::AiWorld>();
            bevy::ecs::system::RunSystemOnce::run_system_once(&mut y.w, tell_the_guards).unwrap();
            y.w.resource::<super::super::bots::AiWorld>().dogs.len()
        };
        assert_eq!(told(&mut y), 0, "nobody holds his fire for a sleeping dog");
        y.w.get_mut::<DogC>(y.dog).unwrap().will.mode = DogMode::Chase;
        assert_eq!(told(&mut y), 1);
    }

    /// Seen on M5: hit while its handler was opening the clip, it limped off and the line followed it, 9.6 m too long.
    #[test]
    fn a_dog_hurt_on_the_leash_takes_no_line_with_it() {
        let mut y = Yard::new(Vec3::new(3.0, 0.0, -14.0));
        (0..60).for_each(|_| y.tick());
        y.w.send_event(SimEvent(GameEvent::BodyHit { victim: EntityId(DOG_ID), shooter: EntityId(1), part: BodyPart::Chest, pos: Vec3::Y, dir: Vec3::Z, damage: 20.0, energy_j: 300.0, projectile: None }));
        (0..30).for_each(|_| y.tick());
        let d = y.w.get::<DogC>(y.dog).unwrap();
        assert!(!d.will.mode.on_leash() && d.free.is_some(), "{:?}", d.will.mode);
    }
}
