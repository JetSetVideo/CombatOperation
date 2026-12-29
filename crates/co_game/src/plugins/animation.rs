//! MOTION lane (client side; MOTION2 in wave 1b). Procedural pose per actor -> `PoseC`
//! (`CoSet::Animation`): gait cycles with world-locked feet, foot IK on
//! `WorldSolids::ground_height`, landing tension, loadout weight (COMBAT's
//! `LoadoutView.*_mult` when filled), limp, hit reactions + body push from `BodyHit`, two-hand
//! weapon IK from `WeaponGrip` (GEAR), and the ragdoll hand-off on death (`PoseC.ragdoll = true`,
//! world-space joints, impulse from the last `BodyHit`).
//! Also writes `Kinematics.foot_contact` / `Kinematics.balance` for EVERY actor (player and
//! bots) and emits `GameEvent::Noise { Footstep | Landing }` at every foot plant (player AND
//! bots), loudness from gait x load x the material under the foot (co_motion::footstep).
//! MOTION6 (wave 5b): poses the player's action clocks (`player.rs` `Controller.driver`: reloads per weapon
//! class, weapon swap, pickup, kick) through co_motion's hands and publishes their cues as telemetry
//! (`motion6.*`): `motion6.mag_drops` (count) + `motion6.mag_drop_{x,y,z,t}` (world point / sim time where a
//! magazine or speed-loader leaves the gun and falls: CHAR5's dropped-mag prop, FX6's clatter),
//! `motion6.cue_<name>` counters + `motion6.last_cue{,_x,_y,_z}` for every cue (mag out / in, shell in, rack,
//! break open / close, cases out, cylinder, bolt, kick contact, pickup grab), `motion6.mag_in`,
//! `motion6.open01`, `motion6.rack01`, `motion6.mag_in_hand` (prop state of the weapon in the hands).
use crate::state::*;
use bevy::prelude::*;

mod falls;
pub mod hands8;
use co_core::events::NoiseKind;
use co_core::{Aabb, GameEvent, MaterialId};
use co_motion::{FootfallKind, Gait as MGait, GripInput, LoadMults, MotionExtra, MotionInput, MotionState, Ragdoll, Stance as MStance};

pub struct AnimationPlugin;

impl Plugin for AnimationPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<DogGrip>().add_systems(Update, (attach_motion, falls::falls, falls::dog_grips, animate).chain().in_set(CoSet::Animation));
        if !w8_off("A1") {
            app.add_systems(Update, hands8::turn_palms.after(super::rig::update_rigs).in_set(CoSet::Rig));
            if hands8::wanted_test() {
                app.add_systems(Update, hands8::play_test.after(CoSet::Script).before(CoSet::Movement));
            }
        }
    }
}

/// Per-actor procedural motion state (MOTION-owned).
#[derive(Component)]
pub struct MotionC {
    pub state: MotionState,
    pub ragdoll: Option<Ragdoll>,
    /// Last body hit: (world point, direction, energy J).
    pub last_hit: Option<(Vec3, Vec3, f32)>,
    /// Remaining jump wind-up seconds (player only, mirrors the controller).
    pub windup: f32,
    /// Footfalls gathered over this frame's substeps (reused, no per-frame allocation).
    pub footfall_buf: Vec<co_motion::Footfall>,
    /// MOTION3: seconds this ragdoll's pelvis has stayed < 0.4 m above the ground under it.
    pub rag_ground_t: f32,
    /// MOTION3: seconds since this actor became a ragdoll (`Ragdoll::time` stops at rest).
    pub rag_age: f32,
    /// MOTION3: (seconds since the BodyHit reached this actor, chest flinch peak so far m, done).
    pub hit_clock: Option<(f32, f32, bool)>,
    /// MOTION7: the aim yaw the body draws (rate-limited) and last frame's `AimState.yaw`.
    pub drawn_aim: Option<f32>,
    pub last_aim: Option<f32>,
    /// MOTION7 (B3, E6): a living man off his feet (`falls.rs`), and a throw that waits for a corpse.
    pub fall: Option<co_motion::thrown::Fall>,
    pub launch: Option<(Vec3, Vec3)>,
    /// Gate 8.2: seconds since his last shot, by the clock of the drawn gun (`co_body::guns8::clock`).
    pub since_shot: f32,
}

impl MotionC {
    /// PUBLIC (JOIN, PAGE): Fly, Lie or Rise while a living man is off his feet; a sleeper is Lie.
    pub fn fall_phase(&self) -> Option<co_motion::thrown::Phase> {
        self.fall.as_ref().map(|f| f.phase)
    }
}

/// PUBLIC (row E7), written by `dogs.rs` every frame while it is so: what the dog does to its handler or to the bitten agent, and
/// where it pulls (collar ring or, for a bite, the dog's chest; world). It fades by itself when nobody writes it.
#[derive(Event, Clone, Copy, Debug)]
pub struct DogGrip {
    pub man: co_core::EntityId,
    pub hold: co_motion::dogfolk::Hold,
    pub at: Vec3,
}

/// The last [`DogGrip`] on this man.
#[derive(Component, Clone, Copy, Debug)]
pub struct DogHold {
    pub hold: co_motion::dogfolk::Hold,
    pub at: Vec3,
    /// 0..1, kept by `animate`.
    pub w: f32,
    /// Seconds since the last write.
    pub age: f32,
}

/// Level surface info the footstep sounds need (cached per mission id).
#[derive(Default)]
pub struct SurfaceCache {
    mission: Option<u32>,
    base: Option<MaterialId>,
    water: Vec<Aabb>,
}

impl SurfaceCache {
    fn refresh(&mut self, mission: u32) {
        if self.mission == Some(mission) {
            return;
        }
        self.mission = Some(mission);
        self.water.clear();
        self.base = None;
        if let Some(def) = co_world::maps::level(mission) {
            self.base = Some(def.ground);
            for i in def.interactives.iter().filter(|i| i.kind == co_world::InteractiveKind::Water) {
                self.water.push(Aabb::new(i.center - i.size * 0.5, i.center + i.size * 0.5));
            }
        }
    }

    /// Material under a foot at world `p` (sole height): the solid whose top is the ground
    /// there, else a water volume the foot is in, else the level's base ground.
    fn material_at(&self, solids: &WorldSolids, p: Vec3) -> MaterialId {
        let mut best: Option<(f32, MaterialId)> = None;
        for s in &solids.solids {
            if !s.alive {
                continue;
            }
            let b = &s.aabb;
            if p.x >= b.min.x && p.x <= b.max.x && p.z >= b.min.z && p.z <= b.max.z && b.max.y <= p.y + 0.12 && b.max.y >= p.y - 0.6 && best.map_or(true, |(y, _)| b.max.y > y) {
                best = Some((b.max.y, s.material));
            }
        }
        if let Some((_, m)) = best {
            return m;
        }
        for w in &self.water {
            if p.x >= w.min.x && p.x <= w.max.x && p.z >= w.min.z && p.z <= w.max.z && p.y <= w.max.y + 0.05 && p.y >= w.min.y - 0.1 {
                return MaterialId::Water;
            }
        }
        self.base.unwrap_or(MaterialId::Dirt)
    }
}

#[allow(clippy::type_complexity)]
fn attach_motion(
    mut commands: Commands,
    q: Query<(Entity, Option<&ProportionsC>, Option<&NeedsRig>, Option<&Actor>, Has<Player>, Has<PoseC>), (With<Kinematics>, Without<MotionC>)>,
) {
    for (e, pc, nr, actor, is_player, has_pose) in &q {
        // Same proportions rule as BODY's rig (co_body::Archetype::derive) so bone lengths match.
        let props = pc.map(|p| p.0).unwrap_or_else(|| {
            let (h, b) = nr.map(|n| (n.height, n.build)).unwrap_or((1.8, 0.5));
            let cast = nr.and_then(|n| n.archetype);
            co_body::Archetype::derive_cast(h, b, cast, actor.map(|a| a.id.0).unwrap_or(0), is_player).2
        });
        let mut ec = commands.entity(e);
        let mut state = MotionState::new(props);
        // MOTION3: de-synchronised idles (golden-ratio hash of the actor id).
        state.idle_seed = (actor.map_or(0, |a| a.id.0) as f32 * 0.618_034).fract();
        ec.insert(MotionC { state, ragdoll: None, last_hit: None, windup: 0.0, footfall_buf: Vec::with_capacity(8), rag_ground_t: 0.0, rag_age: 0.0, hit_clock: None, drawn_aim: None, last_aim: None, fall: None, launch: None, since_shot: 99.0 });
        if !has_pose {
            ec.insert(PoseC::default());
        }
        if !w6_off("B1") {
            ec.insert(PoseTwistC::default());
        }
    }
}

fn map_gait(k: &Kinematics) -> MGait {
    match k.gait {
        Gait::Idle => MGait::Idle,
        Gait::Sneak => MGait::Sneak,
        Gait::Walk => MGait::Walk,
        Gait::Run => MGait::Run,
        Gait::Sprint => MGait::Sprint,
        Gait::Airborne | Gait::Landing => {
            if Vec2::new(k.velocity.x, k.velocity.z).length() > 3.5 {
                MGait::Run
            } else {
                MGait::Walk
            }
        }
    }
}

fn map_stance(s: Stance) -> MStance {
    match s {
        Stance::Stand => MStance::Stand,
        Stance::Crouch => MStance::Crouch,
        Stance::Prone => MStance::Prone,
    }
}

/// `LoadoutView` -> co_motion multipliers (0 = unset, co_motion keeps its own law).
pub fn load_mults(lo: Option<&LoadoutView>) -> (LoadMults, f32) {
    lo.map_or((LoadMults::default(), 0.0), |l| (LoadMults { speed: l.speed_mult, accel: l.accel_mult, jump: l.jump_mult, stride: l.stride_mult }, l.limp))
}

/// MOTION4: GEAR's weapon models by catalogue display name AND id (same rule as `plugins/gear.rs`:
/// family from the id, a can when `suppressed` except the crossbow). Grenades / unknown = None.
#[derive(Default)]
pub struct GunModels(std::collections::HashMap<String, (co_body::gear::GunSpec, f32)>);

impl GunModels {
    /// The model, and seconds from shot to shot.
    fn get(&mut self, name: &str) -> Option<&(co_body::gear::GunSpec, f32)> {
        if self.0.is_empty() {
            for d in co_combat::catalogue() {
                let Some(fam) = co_body::gear::GunFamily::from_id(d.id) else { continue };
                if fam.is_grenade() {
                    continue;
                }
                let can = d.suppressed && fam != co_body::gear::GunFamily::Crossbow;
                let spec = (co_body::gear::gun_spec(fam, d.length_m, can, d.era_from), d.cycle_s());
                self.0.insert(d.name.to_string(), spec.clone());
                self.0.insert(d.id.to_string(), spec);
            }
        }
        self.0.get(name)
    }
}

/// Test hook (`CO_MOTION2_GRIP=rifle|pistol|sniper|holster`): a synthetic `WeaponGrip` for
/// actors that have none, so the grip IK can be screenshot before/without GEAR.
fn fake_grip() -> Option<GripInput> {
    let v = std::env::var("CO_MOTION2_GRIP").ok()?;
    Some(match v.as_str() {
        "pistol" => GripInput { held: true, two_handed: false, length_m: 0.21, grip_from_butt: 0.05, foregrip_from_butt: 0.0 },
        "sniper" => GripInput { held: true, two_handed: true, length_m: 1.15, grip_from_butt: 0.30, foregrip_from_butt: 0.62 },
        "holster" => GripInput { held: false, two_handed: true, length_m: 0.95, grip_from_butt: 0.27, foregrip_from_butt: 0.55 },
        "unarmed" => GripInput { held: false, two_handed: false, length_m: 0.0, grip_from_butt: 0.0, foregrip_from_butt: 0.0 },
        _ => GripInput { held: true, two_handed: true, length_m: 0.95, grip_from_butt: 0.27, foregrip_from_butt: 0.55 },
    })
}

/// Floors this near the root answer for his feet, m.
const REACH_M: f32 = 1.8;

#[allow(clippy::type_complexity)]
fn animate(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    solids: Res<WorldSolids>,
    level: Option<Res<LevelInfo>>,
    mut bus: SimBus,
    mut tele: ResMut<Telemetry>,
    mut surf: Local<SurfaceCache>,
    mut fake: Local<Option<Option<GripInput>>>,
    mut test_limp: Local<Option<Option<f32>>>,
    mut test_hit: Local<(Option<bool>, f32, u32)>,
    mut models: Local<GunModels>,
    mut frame_no: Local<u64>,
    mut test_bothit: Local<(Option<Option<f32>>, f32, u32)>,
    mut q: Query<(
        &Transform,
        &mut Kinematics,
        &mut MotionC,
        &mut PoseC,
        Option<&AimState>,
        Option<&LoadoutView>,
        Option<&Health>,
        Option<&Actor>,
        Option<&ProportionsC>,
        Option<&WeaponGrip>,
        Has<Player>,
        Option<&super::player::Controller>,
        Option<&RankC>,
        Has<Bot>,
        (Option<&mut PoseTwistC>, Option<&mut DogHold>),
    )>,
    mut m6_clock: Local<f32>,
    (mut test_raise, mut joints, mut floors, hand_work, mut weights, mut touched, mut g82_off): (Local<Option<Option<[f32; 3]>>>, Local<Option<bool>>, Local<Vec<Aabb>>, Res<HandWork>, Local<hands8::Weights>, Local<bool>, Local<Option<bool>>),
) {
    let t0 = std::time::Instant::now();
    *frame_no += 1;
    let n_frame = *frame_no;
    if time.delta_secs() <= 0.0 {
        return; // sim paused (briefing / pause menu): hold every pose
    }
    let dt = time.delta_secs().clamp(1e-4, 0.25);
    *m6_clock += dt;
    let m6_t = *m6_clock;
    surf.refresh(level.map_or(0, |l| l.mission_id));
    let fake = *fake.get_or_insert_with(fake_grip);
    // Body hits this frame (rare): route to the victim's springs and remember the last one.
    let mut hits: Vec<(co_core::EntityId, co_core::BodyPart, Vec3, Vec3, f32)> = Vec::new();
    // QA hook `CO_MOTION3_TEST_HIT=1` (visual test only): from 3 s, every 2 s of sim time a real
    // `BodyHit` on the player goes through the SimBus (chest 1700 J from the front, head 450 J,
    // right arm 800 J, left thigh 900 J from the right), so event-synced flinch frames are repeatable.
    let th = &mut *test_hit;
    if *th.0.get_or_insert_with(|| std::env::var("CO_MOTION3_TEST_HIT").is_ok_and(|v| v == "1")) {
        th.1 += time.delta_secs();
        if th.1 >= 3.0 + 2.0 * th.2 as f32 {
            if let Some((tf, ..)) = q.iter().find(|x| x.10) {
                const SEQ: [(co_core::BodyPart, f32, [f32; 3]); 4] = [
                    (co_core::BodyPart::Chest, 1700.0, [0.0, 0.0, 1.0]),
                    (co_core::BodyPart::Head, 450.0, [0.3, -0.1, 1.0]),
                    (co_core::BodyPart::UpperArmR, 800.0, [0.0, 0.0, 1.0]),
                    (co_core::BodyPart::UpperLegFrontL, 900.0, [-1.0, 0.0, 0.2]),
                ];
                let (part, e, d) = SEQ[th.2 as usize % SEQ.len()];
                let pos = tf.translation + Vec3::Y * 1.3;
                bus.emit(GameEvent::BodyHit { victim: co_core::EntityId(1), shooter: co_core::EntityId(0), part, pos, dir: Vec3::from(d).normalize(), damage: 1.0, energy_j: e, projectile: None });
                tele.set("motion3.test_hit_part", part as u8 as f64);
            }
            th.2 += 1;
        }
    }
    // QA hook `CO_MOTION4_TEST_BOTHIT=<period s>` (visual test only): from 3 s, every period of sim
    // time a real 9 mm-class `BodyHit` (chest, 350 J, along the player -> bot line) on the living bot
    // nearest to the player, so main-view hit-reaction frames are repeatable (pick frames by
    // `motion3.last_hit_age_ms`; the bot's position is `motion4.test_bot_x/z`).
    let bh = &mut *test_bothit;
    if let Some(period) = *bh.0.get_or_insert_with(|| std::env::var("CO_MOTION4_TEST_BOTHIT").ok().and_then(|v| v.parse::<f32>().ok()).filter(|p| *p > 0.1)) {
        bh.1 += time.delta_secs();
        if bh.1 >= 3.0 + period * bh.2 as f32 {
            bh.2 += 1;
            let me = q.iter().find(|x| x.10).map(|x| x.0.translation);
            if let Some(me) = me {
                let target = q
                    .iter()
                    .filter(|x| !x.10 && x.6.map_or(true, |h| h.alive) && x.7.is_some())
                    .min_by(|a, b| a.0.translation.distance(me).total_cmp(&b.0.translation.distance(me)))
                    .map(|x| (x.7.unwrap().id, x.0.translation));
                if let Some((id, at)) = target {
                    let dir = (at - me).with_y(0.0).normalize_or(Vec3::Z);
                    bus.emit(GameEvent::BodyHit { victim: id, shooter: co_core::EntityId(1), part: co_core::BodyPart::Chest, pos: at + Vec3::Y * 1.35, dir, damage: 0.0, energy_j: 350.0, projectile: None });
                    tele.set("motion4.test_bot_x", at.x as f64);
                    tele.set("motion4.test_bot_z", at.z as f64);
                    tele.add("motion4.test_bothit_n", 1.0);
                }
            }
        }
    }
    // MOTION3: shots fired this frame -> per-shot body recoil of the shooter (momentum by caliber).
    let mut shots: Vec<(co_core::EntityId, f32)> = Vec::new();
    for e in bus.read_new() {
        match e {
            GameEvent::BodyHit { victim, part, pos, dir, energy_j, .. } => hits.push((victim, part, pos, dir, energy_j)),
            GameEvent::ShotFired { shooter, caliber, .. } => shots.push((shooter, co_motion::shot_momentum(caliber))),
            _ => {}
        }
    }
    let (mut n, mut n_rag, mut n_rest, mut n_steps) = (0u32, 0u32, 0u32, 0u32);
    // MOTION3 closure numbers (F10): ragdoll pelvis height over the ground (max over ragdolls older
    // than 1.5 s), shortest continuous grounded time among ragdolls older than 6 s, bot idle shift.
    let (mut rag_h_max, mut rag_ground_min, mut n_old) = (0.0f32, f32::MAX, 0u32);
    let (mut idle_cm_max, mut n_idle_shift) = (0.0f32, 0u32);
    let (mut bot_flinch_max, mut n_bot_react) = (0.0f32, 0u32);
    let (mut m7_bot_girdle, mut m7_bot_rate, mut m7_raising, mut m7_holding) = (0.0f32, 0.0f32, 0u32, 0u32);
    for (tf, mut k, mut mc, mut pc, aim, lo, hp, actor, props, grip, is_player, ctl, rank, is_bot, (mut twist, dog)) in &mut q {
        n += 1;
        let mc = &mut *mc;
        // Row B1: the rolls of the limbs beside the pose. Off his feet he has none.
        if let Some(t) = twist.as_mut() {
            t.set_if_neq(PoseTwistC::default());
        }
        if let Some(p) = props {
            if p.0 != mc.state.props {
                let keep = mc.state.clone();
                mc.state = MotionState::new(p.0);
                mc.state.hits = keep.hits;
            }
        }
        if let Some(a) = actor {
            for (v, part, pos, dir, e) in hits.iter() {
                if *v == a.id {
                    mc.state.apply_hit(*part, *dir, *e);
                    mc.last_hit = Some((*pos, *dir, *e));
                    mc.hit_clock = Some((0.0, 0.0, false));
                    tele.add("motion3.hits_routed", 1.0);
                    if *part == co_core::BodyPart::Head {
                        tele.add("motion3.headshots_routed", 1.0);
                    }
                    if let Some(r) = mc.ragdoll.as_mut() {
                        r.impulse(*pos, co_motion::ragdoll_dv(*dir, *e) * 0.5);
                    }
                }
            }
        }
        mc.since_shot = co_body::guns8::clock(mc.since_shot, actor.is_some_and(|a| shots.iter().any(|s| s.0 == a.id)), dt);
        if let Some(a) = actor {
            for (sh, m) in shots.iter() {
                if *sh == a.id {
                    mc.state.apply_shot(*m);
                    if is_player {
                        tele.set("motion3.last_recoil_amp", mc.state.recoil.last as f64);
                    }
                    tele.add("motion3.shots_recoiled", 1.0);
                }
            }
        }
        let root = tf.translation;
        // Same rule as `WorldSolids::ground_height`, over the floors his feet can reach: the legs ask 30 times a frame.
        floors.clear();
        floors.extend(solids.solids.iter().filter(|s| s.alive && s.aabb.max.y <= root.y + 0.5 && s.aabb.min.x < root.x + REACH_M && s.aabb.max.x > root.x - REACH_M && s.aabb.min.z < root.z + REACH_M && s.aabb.max.z > root.z - REACH_M).map(|s| s.aabb));
        let ground = |x: f32, z: f32| {
            if (x - root.x).abs() > REACH_M || (z - root.z).abs() > REACH_M {
                return solids.ground_height(x, z, root.y - 0.05);
            }
            floors.iter().filter(|b| x >= b.min.x && x <= b.max.x && z >= b.min.z && z <= b.max.z).fold(solids.terrain.base(x, z), |g, b| g.max(b.max.y))
        };
        let alive = hp.map_or(true, |h| h.alive);
        if !alive {
            // Ragdoll hand-off: world-space particles seeded from the last live pose.
            if mc.ragdoll.is_none() {
                let world = co_motion::to_world(&pc.pose, root, k.body_yaw);
                let world = if pc.ragdoll { pc.pose.joints } else if co_body::pose_is_valid(&pc.pose) { world } else { co_motion::to_world(&mc.state.skel.rest_pose(), root, k.body_yaw) };
                let mut r = Ragdoll::from_world(&world, k.velocity);
                r.set_girth(&mc.state.props);
                mc.fall = None;
                // Nearby solids become colliders (cached once; O(solids) at death only).
                for s in solids.solids.iter().filter(|s| s.alive) {
                    let c = s.aabb.center();
                    let h = s.aabb.half();
                    let dx = (c.x - root.x).abs() - h.x;
                    let dz = (c.z - root.z).abs() - h.z;
                    if dx < 2.5 && dz < 2.5 && s.aabb.max.y > root.y + 0.05 && r.colliders.len() < 16 {
                        r.colliders.push(s.aabb);
                    }
                }
                let (at, dv) = match mc.last_hit {
                    Some((p, d, e)) => (p, co_motion::ragdoll_dv(d, e)),
                    None => (world[co_body::Joint::Chest.index()], co_motion::basis(k.body_yaw).0 * -0.8),
                };
                r.impulse(at, dv);
                co_motion::ragdoll::go_limp(&mut r, k.body_yaw);
                mc.ragdoll = Some(r);
                mc.rag_age = 0.0;
                mc.rag_ground_t = 0.0;
            }
            mc.rag_age += dt;
            let r = mc.ragdoll.as_mut().unwrap();
            // B3: a blast throws the dead as well.
            if let Some((v, spin)) = mc.launch.take() {
                r.launch(v, spin);
                tele.add("motion7.corpses_thrown", 1.0);
            }
            if r.flying && n_frame % 6 == 0 {
                r.colliders = falls::near_walls(&solids, r.pos[co_body::Joint::Pelvis.index()], 2.0);
            }
            let rest_y = root.y;
            r.step(dt, &|x, z| solids.ground_height(x, z, rest_y + 0.3));
            let pel = r.pos[co_body::Joint::Pelvis.index()];
            // Support under the pelvis: the floor, or the top of a collider box it lies on (crate, trough).
            let mut support = solids.ground_height(pel.x, pel.z, pel.y + 0.3);
            for c in &r.colliders {
                if pel.x >= c.min.x && pel.x <= c.max.x && pel.z >= c.min.z && pel.z <= c.max.z && c.max.y <= pel.y + 0.05 {
                    support = support.max(c.max.y);
                }
            }
            let h = pel.y - support;
            if h < 0.4 {
                mc.rag_ground_t += dt;
            } else {
                mc.rag_ground_t = 0.0;
            }
            if mc.rag_age > 2.0 {
                rag_h_max = rag_h_max.max(h);
            }
            if mc.rag_age > 6.0 {
                rag_ground_min = rag_ground_min.min(mc.rag_ground_t);
                n_old += 1;
            }
            n_rag += 1;
            if r.at_rest {
                n_rest += 1;
            }
            // Latest ragdoll's numbers (pair with screenshots).
            let pel = r.pos[co_body::Joint::Pelvis.index()];
            tele.set("motion.rag_x", pel.x as f64);
            tele.set("motion.rag_z", pel.z as f64);
            tele.set("motion.rag_pelvis_y", pel.y as f64);
            tele.set("motion.rag_head_y", r.pos[co_body::Joint::Head.index()].y as f64);
            tele.set("motion.rag_bone_err_pct", (r.max_bone_error() * 100.0) as f64);
            tele.set("motion.rag_speed", r.max_speed() as f64);
            tele.set("motion.rag_time", r.time as f64);
            pc.pose.joints = r.joints();
            pc.pose.root_offset = Vec3::ZERO;
            pc.ragdoll = true;
            k.foot_contact = 0.0;
            k.balance = 0.0;
            continue;
        }
        if mc.ragdoll.is_some() {
            mc.ragdoll = None; // revived
        }
        mc.launch = None;
        // MOTION7: off his feet: the body is drawn by its own clock. Getting up, the ordinary pose runs along underneath.
        if let Some(f) = mc.fall.as_ref().filter(|f| f.phase != co_motion::thrown::Phase::Rise) {
            if f.loose() {
                pc.pose = co_body::Pose { joints: f.rag.joints(), root_offset: Vec3::ZERO };
            } else {
                pc.pose = f.pose(&mc.state.skel, None, &|x, z| solids.ground_height(x, z, root.y + 0.3));
            }
            pc.ragdoll = f.loose();
            k.foot_contact = 0.0;
            k.balance = 0.0;
            continue;
        }
        // Jump wind-up mirrors the player controller (same constant, same frame).
        let mut charge = 0.0;
        if is_player {
            if intent.jump_pressed && k.grounded && mc.windup <= 0.0 {
                mc.windup = co_motion::JUMP_WINDUP;
            }
            if mc.windup > 0.0 {
                mc.windup -= dt;
                charge = (1.0 - mc.windup / co_motion::JUMP_WINDUP).clamp(0.0, 1.0);
            }
        }
        let (mut aim_yaw, mut aim_pitch, mut ads) = aim.map_or((k.body_yaw, 0.0, 0.0), |a| (a.yaw, a.pitch, a.ads));
        // Same convergence as GEAR's held placement (player): the bore bends onto the reticle's
        // world point when it is > 2.5 m away and within ~20 deg, so hands and weapon agree.
        if let (true, Some(a)) = (is_player, aim) {
            let eye = root + Vec3::Y * 1.45;
            let to_t = a.target_point - eye;
            let dir = Quat::from_euler(EulerRot::YXZ, a.yaw, a.pitch, 0.0) * Vec3::NEG_Z;
            if a.target_point != Vec3::ZERO && to_t.length() > 2.5 && to_t.normalize().dot(dir) > 0.94 {
                let n = to_t.normalize();
                aim_yaw = (-n.x).atan2(-n.z);
                aim_pitch = n.y.clamp(-1.0, 1.0).asin();
            }
        }
        // QA hook `CO_MOTION7_TEST_RAISE=<t0>,<hold s>[,<rank 0..2>]`: every bot raises and holds (drawn pose only).
        let mut rank = rank.map(|r| r.0).unwrap_or_default();
        if let (true, Some([t0, hold, r])) = (is_bot, *test_raise.get_or_insert_with(|| {
            let v = std::env::var("CO_MOTION7_TEST_RAISE").ok()?;
            let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            Some([*n.first()?, *n.get(1)?, n.get(2).copied().unwrap_or(1.0)])
        })) {
            rank = [co_core::Rank::Recruit, co_core::Rank::Regular, co_core::Rank::Elite][(r as usize).min(2)];
            let up = co_motion::raise::raise_s(rank);
            ads = ((m6_t - t0) / up).min((t0 + up + hold + co_motion::raise::LOWER_S - m6_t) / co_motion::raise::LOWER_S).clamp(0.0, 1.0);
        }
        // MOTION7: the body follows the aim at a human rate, never in one frame. Aiming or firing is fast enough to stay on
        // the reticle; bots are limited again here in case their driver still jumps.
        let raw_yaw = aim_yaw;
        if !super::player::old_strafe() {
            if let (true, Some(a), Some(y)) = (is_player, aim, ctl.and_then(|c| c.drawn_aim)) {
                aim_yaw += co_motion::ang_diff(y, a.yaw); // the controller has limited it, hips included
            } else if !is_player {
                let rate = if is_bot { co_motion::turn::GIRDLE_DEG_S } else { co_motion::turn::AIMING_DEG_S };
                aim_yaw = mc.drawn_aim.map_or(aim_yaw, |y| co_motion::track(y, aim_yaw, rate, dt));
                mc.drawn_aim = Some(aim_yaw);
            }
        }
        if let (true, Some(a)) = (is_bot, aim) {
            if let Some(last) = mc.last_aim.replace(a.yaw) {
                m7_bot_rate = m7_bot_rate.max(co_motion::ang_diff(a.yaw, last).abs().to_degrees() / dt);
            }
        }
        let (mults, mut limp) = load_mults(lo);
        if is_player {
            if let Some(l) = *test_limp.get_or_insert_with(|| std::env::var("CO_MOTION2_LIMP").ok().and_then(|v| v.parse::<f32>().ok())) {
                limp = l; // test hook: visible limp without a leg wound
            }
        }
        // MOTION4: GEAR's model of the weapon in the hands -> co_motion's capsule clearance.
        let gun_key = match (is_player, lo, grip) {
            (true, Some(l), _) if !l.weapon_name.is_empty() => Some(l.weapon_name.as_str()),
            (_, _, Some(g)) if !g.name.is_empty() => Some(g.name.as_str()),
            _ => None,
        };
        let model = gun_key.and_then(|k| models.get(k));
        let was = mc.state.worked;
        mc.state.set_gun(model.map(|m| &m.0));
        if mc.state.worked != was {
            mc.since_shot = 99.0; // another gun: GEAR starts its clock afresh, too
        }
        let cycle = model.filter(|_| mc.state.worked.is_some() && !*g82_off.get_or_insert_with(|| w8_off("G82"))).map(|m| co_motion::cycle::CycleIn { since: mc.since_shot, cycle_s: m.1 });
        let grip_in = match grip {
            Some(g) => Some(super::player::grip_input(g)),
            None => fake,
        };
        // Wave 8: A2 the arms of a run by the weapon, A1 the agent's working hand.
        let gun_kg = gun_key.map_or(0.0, |k| weights.kg(k));
        let knife = is_player && (hands8::forced_free() || tele.counters.get("arms6_knife01").is_some_and(|v| *v > 0.5));
        let work = if is_player { hands8::work_in(&hand_work, grip_in.is_some_and(|g| g.held && g.length_m > 0.0) && !knife) } else { None };
        let input = MotionInput {
            position: root,
            velocity: k.velocity,
            grounded: k.grounded,
            stance: map_stance(k.stance),
            gait: map_gait(&k),
            body_yaw: k.body_yaw,
            aim_yaw,
            aim_pitch,
            ads,
            lean: if is_player { intent.lean } else { 0.0 },
            jump_charge: charge,
            loadout_mass: lo.map_or(0.0, |l| l.total_mass),
            loadout_bulk: lo.map_or(0.0, |l| l.bulk),
            landing_speed: k.landing_speed,
            ground: &ground,
            extra: MotionExtra { mults, limp, grip: grip_in, npc: !is_player, rank, old_twist: super::player::old_strafe(), joints: *joints.get_or_insert_with(|| !w6_off("B1")), carry8: !w8_off("A2"), gun_kg, free_hands: knife, work, cycle, ..Default::default() },
        };
        // Long frames (load): substeps of <= 0.05 s with the root interpolated along the frame's
        // motion, so the gait clock keeps pace with the controller (BUG-011) and every foot plant
        // of every substep is reported.
        let n_sub = (dt / 0.05).ceil().max(1.0) as usize;
        let from = if mc.state.initialized { mc.state.last_root } else { root };
        let mut pose = co_body::Pose::default();
        let mut falls = std::mem::take(&mut mc.footfall_buf);
        falls.clear();
        // MOTION6: the controller's action clocks (already advanced by this frame in CoSet::Movement),
        // wound back by the frame and re-advanced in the substeps so cues land on their substep.
        if let Some(c) = ctl {
            mc.state.action = c.driver.clone();
            mc.state.action.rewind(dt);
        }
        let mut m6_cues: Vec<(co_motion::Cue, Vec3)> = Vec::new();
        for i in 0..n_sub {
            let mut sub = MotionInput { ..input };
            sub.position = from.lerp(root, (i + 1) as f32 / n_sub as f32);
            if (sub.position - root).length() > 2.0 {
                sub.position = root; // teleport: no interpolation
            }
            // MOTION7: the controller's roll clock is at the end of this frame.
            sub.extra.roll = ctl.and_then(|c| c.roll).map(|r| (r.t - dt * (1.0 - (i + 1) as f32 / n_sub as f32)).max(0.0));
            sub.extra.cycle = cycle.map(|c| co_motion::cycle::CycleIn { since: c.since - dt * (1.0 - (i + 1) as f32 / n_sub as f32), ..c });
            pose = co_motion::step(&mut mc.state, &sub, dt / n_sub as f32);
            falls.extend(mc.state.footfalls.iter().copied());
            if ctl.is_some() {
                let q = Quat::from_rotation_y(k.body_yaw);
                m6_cues.extend(mc.state.action_cues.iter().map(|(c, p)| (*c, sub.position + q * *p)));
            }
        }
        if let Some(f) = mc.fall.as_ref() {
            pose = f.pose(&mc.state.skel, Some(&pose), &|x, z| solids.ground_height(x, z, root.y + 0.3));
        }
        if let Some(f) = ctl.and_then(|c| c.flight) {
            let fly = co_motion::thrown::player_flight(&mc.state.skel, f.t, f.left);
            pose = co_motion::thrown::blend(&mc.state.skel, &pose, &fly, (f.t / 0.10).clamp(0.0, 1.0));
        }
        if let Some(mut d) = dog {
            // In within 0.15 s, out within 0.3 when the dog has let go.
            d.age += dt;
            d.w = (d.w + if d.age < 0.12 { dt / 0.15 } else { -dt / 0.3 }).clamp(0.0, 1.0);
            let free = mc.fall.is_none() && ctl.is_none_or(|c| c.flight.is_none() && c.roll.is_none()) && k.stance != Stance::Prone;
            if free && d.w > 0.0 {
                let at = Quat::from_rotation_y(-k.body_yaw) * (d.at - root);
                co_motion::dogfolk::apply(&mc.state.skel, &mut pose, d.hold, at, d.w);
                tele.set("motion7.dog_hold_w", d.w as f64);
            }
        }
        if let Some(t) = twist.as_mut().filter(|_| mc.fall.is_none() && ctl.is_none_or(|c| c.flight.is_none() && c.roll.is_none())) {
            t.0 = mc.state.twist;
        }
        pc.pose = pose;
        pc.ragdoll = false;
        // MOTION3 flinch onset: sim time from the BodyHit reaching this actor to a visible flinch
        // (envelope >= 0.3 ~ 4-5 cm of torso travel) and the head-snap peak.
        if let Some((t, peak, done)) = mc.hit_clock.as_mut() {
            *t += dt;
            *peak = peak.max(mc.state.hits.snap.to_degrees());
            // Latest victim's reaction at this frame (pair with event-synced screenshots).
            tele.set("motion3.last_hit_age_ms", (*t * 1000.0) as f64);
            tele.set("motion3.last_victim_flinch", mc.state.hits.flinch as f64);
            tele.set("motion3.last_victim_snap_deg", mc.state.hits.snap.to_degrees() as f64);
            tele.set("motion3.last_victim_player", is_player as u8 as f64);
            if !*done && mc.state.hits.flinch >= 0.3 {
                *done = true;
                tele.set("motion3.flinch_onset_ms", (*t * 1000.0) as f64);
                tele.add(if *t <= 0.1 { "motion3.flinch_fast" } else { "motion3.flinch_slow" }, 1.0);
            }
            if *t > 0.5 {
                tele.set("motion3.headsnap_peak_deg", *peak as f64);
                mc.hit_clock = None;
            }
        }
        if !is_player {
            // MOTION4: bots visibly reacting to a hit this frame (flinch envelope >= 0.25).
            bot_flinch_max = bot_flinch_max.max(mc.state.react_hold);
            if mc.state.react_hold >= 0.25 {
                n_bot_react += 1;
            }
            m7_bot_girdle = m7_bot_girdle.max(mc.state.girdle.abs().to_degrees());
            m7_raising += (mc.state.raise.port > 0.05) as u32;
            m7_holding += (ads > 0.99) as u32;
            let cm = (mc.state.idle_side * 4.5 * mc.state.idle_w).abs();
            idle_cm_max = idle_cm_max.max(cm);
            if cm > 2.0 {
                n_idle_shift += 1;
            }
        }
        k.foot_contact = mc.state.foot_contact;
        k.balance = mc.state.balance;
        if let Some(c) = ctl {
            // The aim cone stays wide until 0.95 s after the roll began (0.3 s after its end).
            let since_end = co_motion::roll::NEXT_S - c.roll_wait;
            if c.roll.is_some() || c.roll_wait > 0.0 && since_end < co_motion::roll::SPREAD_UNTIL_S - co_motion::roll::TOTAL_S {
                k.balance = k.balance.min(0.2);
            }
        }
        // ---- footfalls -> Noise (AI hearing, FXHUD TAP TAP) -------------------------------
        let src = actor.map_or(co_core::EntityId(0), |a| a.id);
        let st = &mc.state;
        for ff in falls.iter() {
            let mat = surf.material_at(&solids, ff.pos);
            let (kind, loud) = match ff.kind {
                FootfallKind::Landing if ff.speed > 1.2 => (NoiseKind::Landing, co_motion::landing_loudness(ff.speed, st.params.load, mat)),
                FootfallKind::Landing => (NoiseKind::Footstep, co_motion::step_loudness(&st.params, 1.5, false, st.crouch, st.prone, mat, FootfallKind::Step)),
                kd => (NoiseKind::Footstep, co_motion::step_loudness(&st.params, ff.speed, st.sneak > 0.5, st.crouch, st.prone, mat, kd)),
            };
            if loud <= 0.0 {
                continue;
            }
            bus.emit(GameEvent::Noise { pos: ff.pos, loudness: loud, kind, source: src });
            n_steps += 1;
            tele.add("footsteps_emitted", 1.0);
            tele.add(&format!("footsteps.{}", co_motion::material_name(mat)), 1.0);
            if is_player {
                tele.add("footsteps_player", 1.0);
                tele.add(&format!("footsteps_player.{}", co_motion::material_name(mat)), 1.0);
                tele.set("motion2.last_step_loudness", loud as f64);
                tele.set("motion2.last_step_material", mat as u8 as f64);
                if kind == NoiseKind::Landing {
                    tele.add("landings_player", 1.0);
                    tele.set("motion2.last_landing_loudness", loud as f64);
                }
            }
        }
        mc.footfall_buf = falls;
        let st = &mc.state;
        if is_player {
            tele.set("motion.foot_contact", st.foot_contact as f64);
            tele.set("motion.balance", st.balance as f64);
            tele.set("motion.pelvis_comp_cm", (-(st.pel_x + st.dip) * 100.0) as f64);
            tele.set("motion.foot_clear_min_cm", (st.ground_clearance_min * 100.0) as f64);
            tele.set("motion.mode", st.mode as u8 as f64);
            tele.set("motion.planted", st.feet.iter().filter(|f| f.planted).count() as f64);
            tele.set("motion.load", st.params.load as f64);
            tele.set("motion.jump_charge", charge as f64);
            tele.set("motion2.limp_sev", st.limp_sev as f64);
            tele.set("motion2.hold", st.hold as f64);
            tele.set("motion2.grip", match grip_in {
                None => 0.0,
                Some(g) if !g.held => 3.0,
                Some(g) if g.two_handed => 1.0,
                Some(_) => 2.0,
            });
            tele.set("motion2.push_cm", (st.hits.push.length() * 100.0) as f64);
            // MOTION3 pose numbers (pair with screenshots).
            let p = &pc.pose;
            let tr = p.get(co_body::Joint::Neck) - p.get(co_body::Joint::Pelvis);
            tele.set("motion3.trunk_lean_deg", (-tr.z).atan2(tr.y).to_degrees() as f64);
            let thigh = |h: co_body::Joint, k: co_body::Joint| {
                let v = p.get(k) - p.get(h);
                (-v.z).atan2(-v.y).to_degrees()
            };
            tele.set("motion3.thigh_max_deg", thigh(co_body::Joint::HipL, co_body::Joint::KneeL).max(thigh(co_body::Joint::HipR, co_body::Joint::KneeR)) as f64);
            tele.set("motion3.bore_pitch_deg", st.bore.y.clamp(-1.0, 1.0).asin().to_degrees() as f64);
            tele.set("motion3.pose_ads", st.pose_ads as f64);
            let palm_r = p.get(co_body::Joint::WristR) + (p.get(co_body::Joint::FingerTipR) - p.get(co_body::Joint::WristR)) * 0.42;
            tele.set("motion3.palm_eye_dy_cm", ((palm_r.y - st.eye.y) * 100.0) as f64);
            tele.set("motion3.palm_eye_dx_cm", ((palm_r.x - st.eye.x) * 100.0) as f64);
            let sk_ext = |s: co_body::Joint, w: co_body::Joint| (p.get(w) - p.get(s)).length() / (st.skel.upper_arm + st.skel.forearm);
            tele.set("motion3.arm_ext_r", sk_ext(co_body::Joint::ShoulderR, co_body::Joint::WristR) as f64);
            tele.set("motion3.arm_ext_l", sk_ext(co_body::Joint::ShoulderL, co_body::Joint::WristL) as f64);
            tele.set("motion3.shoulder", st.shoulder as f64);
            if let Some(r) = ctl.and_then(|c| c.roll) {
                let (_, top) = co_motion::fold::extent(p, &st.props);
                tele.set("motion7.roll_t", r.t as f64);
                if (co_motion::roll::LOW_S[0]..=co_motion::roll::LOW_S[1]).contains(&r.t) {
                    let m = tele.counters.get("motion7.roll_top_m").copied().unwrap_or(0.0);
                    tele.set("motion7.roll_top_m", m.max(top as f64));
                }
            } else {
                tele.set("motion7.roll_t", -1.0);
            }
            // MOTION7 (ANIM-1) joint angles of the drawn pose, degrees.
            let an = co_motion::limits::measure(p);
            tele.set("motion7.girdle_pelvis_deg", an.girdle as f64);
            tele.set("motion7.lumbar_deg", (st.girdle.to_degrees() * co_motion::turn::TWIST_SHARE[0]) as f64);
            tele.set("motion7.pelvis_feet_deg", st.pel_yaw.to_degrees() as f64);
            tele.set("motion7.aim_lag_deg", co_motion::ang_diff(raw_yaw, aim_yaw).to_degrees() as f64);
            tele.set("motion7.body_aim_deg", co_motion::ang_diff(k.body_yaw, raw_yaw).to_degrees() as f64);
            let gm = tele.counters.get("motion7.girdle_max_deg").copied().unwrap_or(0.0);
            tele.set("motion7.girdle_max_deg", gm.max(st.girdle.abs().to_degrees() as f64));
            if st.girdle.abs().to_degrees() > co_motion::turn::GIRDLE_MAX_DEG + 1.0 {
                tele.add("motion7.limit_hits", 1.0);
            }
            for (key, v) in [("motion7.knee_l_deg", an.knee[0]), ("motion7.knee_r_deg", an.knee[1]), ("motion7.ankle_l_deg", an.ankle[0]), ("motion7.ankle_r_deg", an.ankle[1])] {
                tele.set(key, v as f64);
            }
            tele.set("motion3.recoil", st.recoil.x as f64);
            tele.set("motion3.flinch", st.hits.flinch as f64);
            tele.set("motion3.sprint", st.sprint as f64);
            hands8::publish(&mut tele, st, &hand_work, &mut touched);
            // MOTION5 (H1) sprint carry: 0 not sprinting, 1 port arms (rifles: muzzle up across the chest),
            // 2 two-hand low ready (SMGs / carbines / handguns), 3 weapon away (switching).
            tele.set("motion5.sprint_carry", match grip_in {
                _ if st.sprint < 0.5 => 0.0,
                Some(g) if !g.held => 3.0,
                Some(g) if g.long_gun() && !g.short_long_gun() => 1.0,
                Some(_) => 2.0,
                None => 3.0,
            });
            // MOTION4 (G2) closure numbers on GEAR's real model as placed in this pose.
            tele.set("motion4.gun_push_cm", (st.gun_push.length() * 100.0) as f64);
            // (every 2nd frame: ~25 us on the dense model; the counters hold the last value)
            if let (Some(sp), Some(g), true) = (st.gun.as_ref(), grip_in, n_frame % 2 == 0) {
                if g.held && (sp.length - g.length_m).abs() < 0.01 && !pc.ragdoll {
                    let f = co_motion::fit::gun_fit_pts(&pc.pose, &st.props, sp, &st.gun_pts);
                    tele.set("motion4.stock_pen_cm", (f.pen * 100.0) as f64);
                    tele.set("motion4.stock_clip_cm", (f.clip * 100.0) as f64);
                    tele.set("motion4.clip_part", f.pen_part as u8 as f64);
                    tele.set("motion4.hg_gap_cm", (f.hg_gap * 100.0) as f64);
                    tele.set("motion4.fore_gap_cm", (f.fore_gap * 100.0) as f64);
                    tele.set("motion4.butt_contact_cm", (f.butt_contact * 100.0) as f64);
                    tele.set("motion4.long_gun", g.long_gun() as u8 as f64);
                    let mx = tele.counters.get("motion4.stock_clip_max_cm").copied().unwrap_or(0.0);
                    tele.set("motion4.stock_clip_max_cm", mx.max((f.clip * 100.0) as f64));
                    // MOTION5 (H1): what the LIVE camera sees (last frame's `camera_pos_*`, character-local):
                    // support hand / firing hand sight-line clearance (> 0 = visible), share of the
                    // weapon visible, butt in the shoulder pocket (share of shoulder half-width), eye
                    // beside the bore. Every 8th frame (~0.1-0.2 ms per call on the dense model).
                    if n_frame % 8 == 0 {
                        let c = &tele.counters;
                        if let (Some(cx), Some(cy), Some(cz)) = (c.get("camera_pos_x"), c.get("camera_pos_y"), c.get("camera_pos_z")) {
                            let cam = Quat::from_rotation_y(-k.body_yaw) * (Vec3::new(*cx as f32, *cy as f32, *cz as f32) - root);
                            let v = co_motion::view::view(&pc.pose, &st.props, Some(sp), cam);
                            tele.set("motion5.support_vis_cm", (v.support * 100.0) as f64);
                            tele.set("motion5.firing_vis_cm", (v.firing * 100.0) as f64);
                            tele.set("motion5.gun_vis_pct", (v.gun_vis * 100.0) as f64);
                        }
                        if g.long_gun() {
                            let (lat, drop) = co_motion::view::butt_pocket(&pc.pose, sp);
                            tele.set("motion5.butt_pocket", lat as f64);
                            tele.set("motion5.butt_drop_cm", (drop * 100.0) as f64);
                        }
                        let (ex, _) = co_motion::view::eye_over_bore(&pc.pose, st.eye);
                        tele.set("motion5.eye_bore_cm", (ex * 100.0) as f64);
                    }
                }
            }
            tele.set("motion2.top_speed_anim", st.params.top_run as f64);
            // ---- MOTION6 action telemetry (pair with screenshots; cues for CHAR5 / FX6) ----------------
            let t6 = std::time::Instant::now();
            let a = &st.action;
            let o = &st.action_out;
            let qy = Quat::from_rotation_y(k.body_yaw);
            for (c, w) in m6_cues.iter() {
                tele.add(&format!("motion6.cue_{c:?}"), 1.0);
                tele.set("motion6.last_cue", c.code() as f64);
                tele.set("motion6.last_cue_t", m6_t as f64);
                tele.set("motion6.last_cue_x", w.x as f64);
                tele.set("motion6.last_cue_y", w.y as f64);
                tele.set("motion6.last_cue_z", w.z as f64);
                if *c == co_motion::Cue::MagDrop {
                    tele.add("motion6.mag_drops", 1.0);
                    tele.set("motion6.mag_drop_x", w.x as f64);
                    tele.set("motion6.mag_drop_y", w.y as f64);
                    tele.set("motion6.mag_drop_z", w.z as f64);
                    tele.set("motion6.mag_drop_t", m6_t as f64);
                    tele.set("motion6.mag_drop_class", a.reload.map_or(0.0, |r| r.plan.class.code() as f64));
                }
                if *c == co_motion::Cue::KickContact {
                    tele.set("motion6.kick_foot_fwd_m", (-o.kick_ball.z) as f64);
                    tele.set("motion6.kick_foot_h_m", o.kick_ball.y as f64);
                }
            }
            tele.set("motion6.reloading", a.reload.is_some() as u8 as f64);
            if let Some(r) = a.reload {
                tele.set("motion6.reload_class", r.plan.class.code() as f64);
                tele.set("motion6.reload_t", r.t as f64);
                tele.set("motion6.reload_prog", (r.t / r.end().max(1e-3)) as f64);
                tele.set("motion6.reload_strokes", r.strokes_done(r.t) as f64);
            }
            tele.set("motion6.kick_t", a.kick.map_or(-1.0, |t| t as f64));
            tele.set("motion6.pickup_t", a.pickup.map_or(-1.0, |p| p.0 as f64));
            tele.set("motion6.swap_phase", a.swap.map_or(0.0, |s| s.0 as f64));
            tele.set("motion6.hold_w", st.hold as f64);
            tele.set("motion6.reloads", a.reloads as f64);
            tele.set("motion6.kicks", a.kicks as f64);
            tele.set("motion6.pickups", a.pickups as f64);
            tele.set("motion6.mag_in", o.props.mag_in as u8 as f64);
            tele.set("motion6.mag_in_hand", o.props.mag_in_hand as u8 as f64);
            tele.set("motion6.open01", o.props.open01 as f64);
            tele.set("motion6.rack01", o.props.rack01 as f64);
            if o.left_active {
                // Support palm vs the palm asked for (IK reach) and vs the work point itself.
                tele.set("motion6.left_reach_cm", ((o.left_palm - o.left_target).length() * 100.0) as f64);
                tele.set("motion6.left_work_cm", ((o.left_palm - o.left_key).length() * 100.0) as f64);
                let lw = root + qy * o.left_palm;
                tele.set("motion6.left_palm_x", lw.x as f64);
                tele.set("motion6.left_palm_y", lw.y as f64);
                tele.set("motion6.left_palm_z", lw.z as f64);
            }
            if a.kick.is_some() {
                let kb = root + qy * o.kick_ball;
                tele.set("motion6.kick_ball_x", kb.x as f64);
                tele.set("motion6.kick_ball_y", kb.y as f64);
                tele.set("motion6.kick_ball_z", kb.z as f64);
            }
            tele.set("motion6_us", t6.elapsed().as_secs_f64() * 1.0e6);
        }
    }
    tele.set("motion.actors", n as f64);
    tele.set("motion7.bot_girdle_deg", m7_bot_girdle as f64);
    tele.set("motion7.bot_aim_deg_s", m7_bot_rate as f64);
    let m = tele.counters.get("motion7.bot_aim_max_deg_s").copied().unwrap_or(0.0);
    tele.set("motion7.bot_aim_max_deg_s", m.max(m7_bot_rate as f64));
    tele.set("motion7.bots_port_arms", m7_raising as f64);
    tele.set("motion7.bots_holding", m7_holding as f64);
    tele.set("motion.ragdolls", n_rag as f64);
    tele.set("motion.ragdolls_resting", n_rest as f64);
    tele.set("motion2.steps_this_frame", n_steps as f64);
    if n_rag > 0 {
        tele.set("motion3.rag_pelvis_h_max", rag_h_max as f64);
    }
    if n_old > 0 {
        tele.set("motion3.rag_grounded_min_s", rag_ground_min as f64);
        tele.set("motion3.ragdolls_old", n_old as f64);
    }
    tele.set("motion3.bot_idle_shift_cm", idle_cm_max as f64);
    tele.set("motion4.bot_flinch_max", bot_flinch_max as f64);
    tele.set("motion4.bots_reacting", n_bot_react as f64);
    tele.set("motion3.bots_idle_shifting", n_idle_shift as f64);
    let el = t0.elapsed().as_secs_f64();
    tele.set("motion.anim_ms", el * 1000.0);
    tele.set("motion2_anim_us", el * 1.0e6);
    // Mean of the whole run: one frame says little on a shared machine.
    let (n, sum) = (tele.counters.get("motion7.anim_n").copied().unwrap_or(0.0) + 1.0, tele.counters.get("motion7.anim_sum_us").copied().unwrap_or(0.0) + el * 1.0e6);
    tele.set("motion7.anim_n", n);
    tele.set("motion7.anim_sum_us", sum);
    tele.set("motion7.anim_mean_us", sum / n);
}
