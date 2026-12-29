//! AI lane (client side). Spawns bots and drives them with `co_ai`:
//! perception (sight with light + multi-ray LOS through `WorldSolids::raycast`,
//! hearing of `SimEvent::Noise` incl. MOTION2 footsteps and bullet cracks, corpse
//! discovery), suspicion -> `Awareness` (Unaware..Combat, hysteresis), behaviours
//! (patrol, stare, investigate, search, alarm, cover, peek+fire, hide, flee,
//! engage) moving along `co_ai::nav` paths (nav grid + A* + string pulling, local
//! rebuild when DESTRUCTION changes `WorldSolids`, local avoidance between bots),
//! per-role skill + first-contact warning burst, `GameEvent::AlarmRaised`, and
//! `StealthSignature.light_level` for every actor from `WorldLights`.
//! Debug: `CO_AI_DEBUG=1` draws every bot's remaining path with gizmos.
use crate::state::*;
use bevy::ecs::event::EventCursor;
use bevy::prelude::*;
use co_ai::behaviour::{self as beh, Activity, BotWeapon, Cover};
use co_ai::nav::{self, NavAgent, NavGrid, NavParams, NavScratch};
use co_ai::senses::{self as sn, VisionParams};
use co_ai::skill::{self, Role, Skill};
use co_ai::smoke::SmokeField;
use co_ai::tactics::{self as tac, ArmClass, EngageBand};
use co_ai::view::{self as fair, ScreenView, ViewClock};
use co_ai::{challenge as chal, rank, shadow as shd, threat};
use co_ai::{Alert, Mind, MindParams, Occluder, Stimuli};
use co_core::events::NoiseKind;
use co_core::{Aabb, CueId, EntityId, GameEvent, MaterialId, Rank, Ray, RayHit, Rng, Surface};

/// Path plans allowed per frame (all bots together); the rest keep their old path.
const PLAN_BUDGET: u32 = 4;
/// Planner time budget per frame (µs): once spent, the remaining bots keep their old path this frame.
const PLAN_US_BUDGET: f64 = 600.0;
/// Cover searches (O(solids) ray tests each) allowed per frame, all bots together.
const COVER_BUDGET: u32 = 2;
/// Bullet crack closer than this to a bot's head = "shot at me".
const CRACK_RADIUS: f32 = 5.0;
/// Cover-post assignments (O(solids) ray tests each) allowed per frame, all bots together.
const POST_BUDGET: u32 = 1;
/// Seconds a hit bot cannot fire (flinch); head hits x1.7. MOTION3 animates the flinch from the same BodyHit.
const FLINCH_S: f32 = 0.35;
/// Below this `Kinematics.balance` (MOTION3 writes it, drops with hit stagger) a bot holds fire.
const FIRE_BALANCE: f32 = 0.6;
/// H8: longest cover run (s, target in sight, not firing) before the bot fights from where it is.
const COVER_RUN_MAX_S: f32 = 4.0;
/// H8: seconds exposed at a cover without seeing the target before the bot gives that cover up.
const BLIND_PEEK_S: f32 = 3.0;

pub struct BotsPlugin;

impl Plugin for BotsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AiWorld>()
            .init_resource::<NavRes>()
            .init_resource::<BossRt>()
            .init_resource::<ShadowRt>()
            .init_gizmo_group::<AiGizmos>()
            .add_systems(Startup, (spawn_bots, setup_ai_gizmos))
            .add_systems(Update, (nav_sync, light_levels, entrance_squads, entering_move, test_kicks, kick_reactions, (six::load_scenes, six::incoming, six::floor_guns, snapshot_bots, hunt::think, cast_shadows, brain, six::deliver).chain(), boss_brain, death_topple, ai_telemetry, (nav_debug_draw, hunt::debug_draw).chain()).chain().in_set(CoSet::Ai))
            .add_systems(Update, six::idle_pose.after(CoSet::Animation).before(CoSet::Rig));
        alert::build(app);
    }
}

mod alert;
mod hunt;
mod six;

/// Debug paths (`CO_AI_DEBUG=1`): own gizmo group, drawn on top of walls/roofs, thick lines.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct AiGizmos;

fn setup_ai_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (cfg, _) = store.config_mut::<AiGizmos>();
    cfg.depth_bias = -1.0;
    cfg.line.width = 5.0;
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
    pub role: Role,
    pub skill: Skill,
    pub nav: NavAgent,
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
    /// Bursts completed since this contact began (0 = next burst is the warning burst).
    pub contact_bursts: u32,
    /// Local "shot at" pressure from nearby bullet cracks, 0..1 (decays 0.25/s).
    pub crack_supp: f32,
    /// Last footstep strength heard and how long it still counts (s).
    pub foot_heard: f32,
    pub foot_hold: f32,
    /// Hearing strength that reached the mind this frame (continuous + impulse), telemetry.
    pub heard: f32,
    pub rng: Rng,
    pub corpses_seen: Vec<u32>,
    pub shouted: bool,
    pub index: usize,
    /// Weapon family + fight distances (pistols close, rifles far).
    pub class: ArmClass,
    pub band: EngageBand,
    /// Cover posts assigned (lazily, once the nav grid exists).
    pub posted: bool,
    /// Facing yaw at each patrol stop / at home; whether each stop is a cover post.
    pub stop_yaw: Vec<f32>,
    pub stop_cover: Vec<bool>,
    /// Seconds left of the hit flinch (no firing) and the root shove from the last hit (m/s).
    pub flinch: f32,
    pub shove: Vec3,
    /// Idle bookkeeping: last probed position and whether it was within 1.5 m of cover.
    pub idle_probe: Vec3,
    pub idle_near: bool,
    /// Seconds peeking at a threat beyond the band max (then the bot leaves that cover to close in).
    pub out_band: f32,
    /// Authored (V1) spawn spot + patrol: a post the bot cannot walk back to falls back to these.
    pub spawn_pos: Vec3,
    pub spawn_yaw: f32,
    pub spawn_patrol: Vec<Vec3>,
    /// Wave 4 (H8): seconds this bot has been visible on the player's screen (fair-fire rule).
    pub view: ViewClock,
    /// Visible on the player's screen this frame.
    pub onscreen: bool,
    /// Seconds exposed over LOW cover without seeing the target (crouched eye too low): then stand to peek.
    pub low_blind: f32,
    /// Seconds spent running to the current cover while the target is in sight (H8: capped at COVER_RUN_MAX_S).
    pub cover_run: f32,
    /// Seconds exposed at the current cover without seeing the target; a cover found blind is avoided until `.1`.
    pub blind_peek: f32,
    pub avoid: Option<(Vec3, f32)>,
    /// Seconds the bot was ready to fire but its muzzle / eye line to the target was blocked (fires over nothing).
    pub shot_blocked: f32,
    /// Wave 5 (TACTICS4, C1): seconds left lying on the ground after a kick knockdown (incl. the get-up).
    pub down: f32,
    /// Wave 5 (TACTICS4, D5): an entrance squad's first thought once it is in: (where to look, alarm is up).
    pub boot: Option<(Vec3, bool)>,
    /// Wave 6 (BRAIN): rank, challenge, gun, shadow.
    pub w6: Six,
}

/// Wave-6 memory of one bot.
#[derive(Clone, Debug)]
pub struct Six {
    pub rank: Rank,
    pub chal: chal::Challenge,
    /// Where the gun points (`gaze_yaw` = where the eyes look).
    pub muzzle_yaw: f32,
    /// The player has been warned: no reaction time, no warning burst.
    pub paid: bool,
    /// His next round is the one that ends a recruit's hesitation (M5: every rank's, into the air).
    pub wild: bool,
    /// Seconds since he heard a shot / since he was in Combat himself / since his shout (until the first aimed round).
    pub shot_age: f32,
    /// Where the last shot he HEARD was fired, and how long ago: its strikes do not draw him away from there.
    pub shot_at: Option<(Vec3, f32)>,
    pub fought_age: f32,
    pub halt_age: Option<f32>,
    /// D1: last test of the agent's shadow (score, clue), seconds to the next one, seconds he keeps his gun on the corner.
    pub shadow: (f32, Option<Vec3>),
    pub shadow_due: f32,
    pub corner_s: f32,
    /// He may ask for the alarm ticket again after this many seconds.
    pub alarm_wait: f32,
    pub was_hit: bool,
    pub cover_bursts: u32,
    /// This search stop: he turns round.
    pub look_back: bool,
    // ---- rows after gate 6.1
    /// Next frame's certainty (Alerted, with a place) / a dart's direction / something to look at (Searching).
    pub know: Option<Vec3>,
    pub sting: Option<Vec3>,
    pub look: Option<Vec3>,
    pub noticing: co_ai::body::Noticing,
    pub check: Option<co_ai::body::Check>,
    /// Comrades he saw held or stunned, until they are free again.
    pub in_trouble: Vec<u32>,
    /// Just woken: seconds he sits there / a comrade told him.
    pub groggy: f32,
    pub told: bool,
    pub dis: Option<six::Dis>,
    pub acts: [Option<six::ActNow>; 2],
    pub night_blind: f32,
    /// Seconds he has been bending for his hat.
    pub hat_t: f32,
    pub fade: Option<(co_body::Pose, f32)>,
}

impl Six {
    fn new(rank: Rank, yaw: f32) -> Self {
        Six { rank, chal: default(), muzzle_yaw: yaw, paid: false, wild: false, shot_age: 99.0, shot_at: None, fought_age: 99.0, halt_age: None, shadow: (0.0, None), shadow_due: 0.0, corner_s: 0.0, alarm_wait: 0.0, was_hit: false, cover_bursts: 0, look_back: false, know: None, sting: None, look: None, noticing: default(), check: None, in_trouble: vec![], groggy: 0.0, told: false, dis: None, acts: [None; 2], night_blind: 0.0, hat_t: 0.0, fade: None }
    }
}

/// Which wave-6 rows of this lane are on (read once; tests set them by hand).
#[derive(Clone, Copy, Debug)]
pub struct Rows {
    pub d1: bool,
    pub d2: bool,
    pub d3: bool,
    pub e1: bool,
    pub e4: bool,
    pub e5: bool,
    pub e6: bool,
    pub h1: bool,
    pub h2: bool,
    /// Leaves hide both ways.
    pub s3: bool,
}

impl Default for Rows {
    fn default() -> Self {
        Rows { d1: !w6_off("D1"), d2: !w6_off("D2"), d3: !w6_off("D3"), e1: !w6_off("E1"), e4: !w6_off("E4"), e5: !w6_off("E5"), e6: !w6_off("E6"), h1: !w6_off("H1"), h2: !w6_off("H2"), s3: !w6_off("S3") }
    }
}

/// D1: the agent's shadows of this moment (10 Hz) as the guards test them.
#[derive(Resource, Default)]
pub struct ShadowRt {
    casts: Vec<shd::Cast>,
    due: f32,
    age: f32,
    /// Next guard whose own shadow is drawn (STEALTH-8).
    turn: usize,
    pub us: f64,
}

/// The bot's firearm (catalogue id + display name). GEAR reads `WeaponGrip.name`.
#[derive(Component, Clone, Copy, Debug)]
#[allow(dead_code)] // inspection / future readers (NET, HUD)
pub struct BotArms {
    pub id: &'static str,
    pub name: &'static str,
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
    cond: CondKind,
    state: Alert,
    seeing: bool,
    armed: bool,
    role: Role,
    rank: Rank,
}

/// Shared AI scratch (re-used buffers, no per-frame allocation once warm).
#[derive(Resource, Default)]
pub struct AiWorld {
    /// Wave 8 (N1 N2): last known positions, searches, things that are odd (`bots/hunt.rs`).
    pub hunt: hunt::HuntRt,
    /// Dogs on their feet (`dogs.rs`): nobody shoots through his own dog.
    pub dogs: Vec<Vec3>,
    pub dog_holds: u32,
    pub alarm_raised: bool,
    pub alarm_raised_at: Option<f32>,
    /// Where the alarm that rang hangs (guards go there, not to the first alarm of the level).
    pub alarm_at: Option<Vec3>,
    /// The one fighting guard who runs for the alarm (`beh::alarm_ticket_ok`), and when the ticket is free again.
    pub alarm_runner: Option<u32>,
    alarm_ticket_at: f32,
    pub alarm_runs: u32,
    /// Sleeping men another guard found (telemetry `ai_sleepers_found`).
    pub sleepers_found: u32,
    pub alarm_events: u32,
    pub shots_fired: u32,
    pub warning_shots: u32,
    pub cracks_near: u32,
    pub footsteps_heard: u32,
    /// Player footstep loudness used by the fallback (gait x stance x floor material), 0 when MOTION2 events drive it.
    pub player_step_loud: f32,
    pub frame: u64,
    lights: Vec<co_ai::LightSrc>,
    sky: f32,
    solids: Vec<Aabb>,
    snaps: Vec<Snap>,
    positions: Vec<Vec3>,
    alarms: Vec<(Vec3, u32)>,
    noises: Vec<(Vec3, f32, NoiseKind, EntityId)>,
    /// (victim, shooter side point, shot dir, energy J, head hit)
    hits: Vec<(EntityId, Vec3, Vec3, f32, bool)>,
    /// N1, beside `hits`: a round did it (else a blast or a blow: felt from close by).
    hit_by_round: Vec<bool>,
    /// N1, beside `near`: who shot, and where it passed.
    near_by: Vec<(EntityId, Vec3)>,
    /// `CO_AI_TEST_SMOKE=<s>[,x,z]`: sim time at which a cloud is dropped at (x, z), or 40 % of the way from the
    /// player to the nearest bot (QA).
    test_smoke_at: Option<f32>,
    test_smoke_xz: Option<(f32, f32)>,
    test_smoke_done: bool,
    no_posts: bool,
    /// Authored mission-run route (`scenarios/mission_<id>_run.json` gotos): posts keep 1.2 m off it.
    route: Vec<Vec3>,
    near: Vec<EntityId>,
    player_steps_at: Option<f32>,
    pub perception_us: f64,
    pub light_us: f64,
    pub activity_counts: [u32; Activity::COUNT],
    /// Live smoke clouds (`GameEvent::SmokeDeployed`): opaque to bot sight.
    pub smoke: SmokeField,
    pub smoke_events: u32,
    /// Bot-frames where smoke turned a detecting sight score into 0 (denied detections).
    pub smoke_denied: u32,
    /// Bot-frames where the sight score passed the noise floor while the chest ray crossed >= 1 m of a full cloud (must stay 0).
    pub smoke_seen_through: u32,
    /// Idle seconds (alive, standing still) of all bots / of those within 1.5 m of cover; same for Unaware bots.
    pub idle_s: f64,
    pub idle_cover_s: f64,
    pub idle_unaware_s: f64,
    pub idle_unaware_cover_s: f64,
    pub posts_assigned: u32,
    pub posts_cover: u32,
    pub posts_protected: u32,
    pub flinches: u32,
    /// Shots withheld because the target was beyond the weapon's band max.
    pub out_of_band_holds: u32,
    /// Frames a ready bot held fire because of a hit flinch or low `Kinematics.balance` (MOTION3 stagger).
    pub flinch_holds: u32,
    /// Posts given up because the bot could not walk back to them (Partial path to another floor).
    pub posts_reverted: u32,
    /// Seconds armed bots spent in Combat / of those within 1.5 m of cover.
    pub combat_s: f64,
    pub combat_cover_s: f64,
    pub posts_us: f64,
    /// Highest sight score any bot had of the player this frame.
    pub sight_max: f32,
    /// Best sight score of the whole run, and its value when a shadow first made a guard Suspicious (99 = never).
    pub sight_peak: f32,
    pub shadow_first: Option<(f32, f32)>,
    /// Shots fired: (sum of distances, count) per `ArmClass` (pistol, smg, shotgun, rifle, mg, sniper, unarmed).
    pub fire_dist: [(f64, u32); 7],
    /// Wave 4 (H8). `CO_AI_H8=0` = V3 rules (no fair-fire, desk-height cover ignored, fire while running to cover).
    h8_off: bool,
    /// QA `CO_AI_LOG=1`: print every change of a guard's state with its cause.
    log: bool,
    /// Bot-frames in Combat, seeing the player, running to cover (fire held by the H8 rule).
    pub hold_running: u32,
    /// Cover re-checks that kept the old spot (still hidden from the moved threat) / cover runs given up after 4 s.
    pub cover_kept: u32,
    pub cover_runs_dropped: u32,
    /// Covers left after BLIND_PEEK_S exposed without seeing the target.
    pub blind_covers: u32,
    /// QA `CO_AI_TEST_ALARM=<s>`: at sim time s the alarm goes up AT THE PLAYER (every bot Alerted toward the
    /// player's spot, as after a raised alarm) -> repeatable firefights for the H8 metrics.
    test_alarm_at: Option<f32>,
    test_alarm_done: bool,
    /// Bots that hit the player this frame (BodyHit shooter ids).
    player_hits: Vec<EntityId>,
    /// Aimed (non-warning) shots / fair-rule suppressive misses fired; aimed shots fired while NOT on the player's
    /// screen (fair rule: 0). First-contact warning bursts are in `warning_shots`.
    pub fire_aimed: u32,
    pub fire_supp: u32,
    pub fire_offscreen: u32,
    /// Shots (any) fired with a cover solid within 2 m between the shooter and the player.
    pub fire_cover: u32,
    /// Bot rounds that hit the player; of those, from a shooter not on screen / not on screen for FAIR_VIEW_S.
    pub player_hit_n: u32,
    pub dmg_offscreen: u32,
    pub dmg_unfair: u32,
    /// Bots on the player's screen now (alerted+ bots only) and the nearest one's distance (0 = none).
    pub onscreen_n: u32,
    pub onscreen_near_m: f32,
    pub view_us: f64,
    /// Wave 5 (TACTICS4): spawn facts kept for entrance squads (set by `spawn_bots`).
    pub spawn_ctx: Option<SpawnCtx>,
    /// Kick reactions applied (stagger, knockdown) and entrance squad bots spawned / finished.
    pub kicks_stagger: u32,
    pub kicks_down: u32,
    pub entrance_bots: u32,
    pub entrance_done: u32,
    // ---- wave 6 (BRAIN)
    pub rows: Rows,
    pub budget: threat::Budget,
    cands: Vec<threat::Cand>,
    /// Guards in Raise or Hold last frame.
    pub chal_n: usize,
    pub challenges: u32,
    pub chal_escaped: u32,
    /// Seconds from HALT to the first aimed round: last, sum, count.
    pub chal_to_fire: (f32, f64, u32),
    /// Contacts that began with a skipped challenge.
    pub chal_skipped: u32,
    pub align_holds: u32,
    pub hostage_holds: u32,
    /// Guards who came because of a shadow; seconds since one last noticed it.
    pub shadow_causes: u32,
    pub shadow_seen_age: f32,
    pub shadow_us: f64,
    /// QA: nobody thinks before this time.
    wake_at: f32,
    alarm_ticket_t: f32,
    /// Fastest turn of any living bot's eyes / raised gun, deg/s (must stay under 400 / the rank's rate).
    pub gaze_rate_max: f32,
    pub muzzle_rate_max: f32,
    path_buf: Vec<Vec3>,
    // ---- rows after gate 6.1
    pub orders: Vec<six::Order>,
    pub guns: Vec<six::FloorGun>,
    /// (owner, hat, where it lies).
    pub hats: Vec<(EntityId, Entity, Vec3)>,
    pub hats_fetched: u32,
    /// (body, who looks after it).
    pub claims: Vec<(u32, u32)>,
    /// A guard found a dead man: heard next frame / this frame.
    shout_next: Option<Vec3>,
    shout_now: Option<Vec3>,
    /// Asleep in this snapshot or an earlier one and not yet back on his feet; woken by a comrade.
    slept: Vec<u32>,
    pub woken: Vec<u32>,
    pub scenes: Vec<six::Scene>,
    pub disarms: u32,
    pub rearms: u32,
    pub surrenders: u32,
    /// Prisoners the agent let go.
    pub released: u32,
    /// Bare-handed shoves, and those that found the agent.
    pub blows: u32,
    pub blows_hit: u32,
    pub bodies_checked: u32,
    pub trouble_seen: u32,
    pub scene_rounds: u32,
    /// S3: the plants of this level that can hide a man, and bot-frames in which only they did.
    pub foliage: sn::foliage::Foliage,
    pub leaf_denied: u32,
}

/// Navigation grid of the running level + planner scratch.
#[derive(Resource, Default)]
pub struct NavRes {
    pub grid: Option<NavGrid>,
    scratch: NavScratch,
    prev: Vec<(Aabb, bool)>,
    cur: Vec<(Aabb, bool)>,
    live: Vec<Aabb>,
    /// Level bounds (from `co_world::maps::level`).
    pub bounds: Option<(Vec3, Vec3)>,
    /// Base ground material of the level (footstep loudness fallback).
    pub ground: Option<MaterialId>,
    pub build_ms: f64,
    pub rebuilds: u32,
    /// The boxes of the last rebuild, one by one: two far apart are two small jobs for the search, not the level between them.
    pub changed: Vec<Aabb>,
    pub rebuild_us: f64,
    pub plans: u32,
    pub plans_frame: u32,
    pub plan_us: f64,
    pub debug: bool,
}

/// Turn a catalogue weapon into the bot's firing parameters.
fn weapon_from_catalogue(id: &str, i: usize) -> (BotWeapon, &'static str) {
    use co_combat::WeaponClass as C;
    match co_combat::by_id(id) {
        Some(d) => {
            let (burst, pause, reload) = match d.class {
                C::Sniper | C::Shotgun | C::Crossbow => (1, 1.6, 3.0),
                C::Pistol | C::Revolver => (2, 0.5, 1.8),
                C::Smg => (4, 0.6, 2.2),
                _ => (3, 0.7, 2.5),
            };
            let caliber = d.caliber.unwrap_or(co_core::Caliber::Para9);
            (BotWeapon { caliber, rpm: d.rpm.max(30.0), burst, burst_pause: pause, mag: d.mag.max(1), reload }, d.name)
        }
        None => (beh::bot_weapon(i), ""),
    }
}

/// Casting by role (CAMPAIGN-8): role -> body archetype; women in armed roles from 1980 on, civilians any era
/// (seed rule `i % 5 == 3`, same as `Archetype::pick`). Dogs: None (derive from height/build).
fn cast(role: Role, year: u32, i: usize) -> Option<(co_body::Archetype, co_body::Sex)> {
    use co_body::{Archetype as A, Sex};
    let a = match role {
        Role::Guard | Role::Sentry => A::Guard,
        Role::Officer => A::Officer,
        Role::Sniper => A::Sniper,
        Role::Heavy => A::Heavy,
        Role::Civilian => A::Civilian,
        Role::Dog => return None,
    };
    let female = i % 5 == 3 && (role == Role::Civilian || year >= 1980);
    Some((a, if female { Sex::Female } else { Sex::Male }))
}

/// Weapon family of a catalogue id (engagement band).
fn arm_class(id: &str) -> ArmClass {
    use co_combat::WeaponClass as C;
    match co_combat::by_id(id).map(|d| d.class) {
        Some(C::Pistol | C::Revolver) => ArmClass::Pistol,
        Some(C::Smg) => ArmClass::Smg,
        Some(C::Shotgun) => ArmClass::Shotgun,
        Some(C::Sniper | C::Crossbow) => ArmClass::Sniper,
        Some(C::BattleRifle | C::AssaultRifle) => ArmClass::Rifle,
        Some(C::Throwable) => ArmClass::Unarmed,
        None => {
            if id.is_empty() {
                ArmClass::Unarmed
            } else {
                ArmClass::Rifle
            }
        }
    }
}

fn spawn_bots(mut commands: Commands, spawns: Res<SpawnPoints>, level: Option<Res<LevelInfo>>, mut nav: ResMut<NavRes>, mut ai: ResMut<AiWorld>) {
    let (mission, year) = level.as_ref().map_or((0, 1965), |l| (l.mission_id, l.era_year));
    let def = co_world::maps::level(mission);
    if let Some(d) = &def {
        nav.bounds = Some((d.bounds.min, d.bounds.max));
        nav.ground = Some(d.ground);
        if ai.rows.s3 {
            ai.foliage.0 = co_world::grown::foliage::foliage(d).into_iter().map(|(center, half, rot)| sn::foliage::Clump { center, half, rot }).collect();
        }
    }
    nav.debug = std::env::var("CO_AI_DEBUG").is_ok_and(|v| v == "1");
    ai.route = std::fs::read_to_string(format!("crates/co_game/scenarios/mission_{mission}_run.json")).map(|t| tac::route_from_scenario(&t)).unwrap_or_default();
    // QA: `CO_AI_PASSIVE=1` = bots perceive and move but never fire.
    let passive = std::env::var("CO_AI_PASSIVE").is_ok_and(|v| v == "1");
    // Pistol level (the player's loadout has nothing longer than an SMG): every bot fights at pistol range.
    let pistol_level = co_world::missions::mission(mission).is_some_and(|m| {
        let classes: Vec<ArmClass> = m.loadout.iter().map(|w| arm_class(w)).filter(|c| *c != ArmClass::Unarmed).collect();
        tac::is_pistol_level(&classes)
    });
    // QA: `CO_BRAIN6_GUARD=x,z,yaw_deg[,wake_s]` = one guard, standing there, and nobody else; he notices nothing before `wake_s`
    // (so that the agent can walk to his mark).
    if let Some(g) = std::env::var("CO_BRAIN6_GUARD").ok().map(|v| v.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect::<Vec<_>>()).filter(|g| g.len() >= 3) {
        let ctx = SpawnCtx { mission, year, passive, pistol_level };
        ai.spawn_ctx = Some(ctx);
        spawn_bot(&mut commands, &ctx, 0, 100, Vec3::new(g[0], 0.0, g[1]), g[2].to_radians(), &[], Role::Guard, 1, test_rank(0).unwrap_or_default());
        ai.no_posts = true;
        ai.wake_at = g.get(3).copied().unwrap_or(0.0);
        return;
    }
    for (i, (pos, yaw, pts)) in spawns.bots.iter().enumerate() {
        let (role, slot, rk) = def.as_ref().and_then(|d| d.bots.get(i)).map_or((Role::Guard, 1, Rank::Regular), |b| (Role::parse(&b.role), b.weapon_slot, b.rank));
        let rk = test_rank(i).unwrap_or(rk);
        let ctx = SpawnCtx { mission, year, passive, pistol_level };
        ai.spawn_ctx = Some(ctx);
        spawn_bot(&mut commands, &ctx, i, 100 + i as u32, *pos, *yaw, pts, role, slot, rk);
    }
}

/// Era / level facts every spawned bot needs (level bots at Startup, entrance squads later).
#[derive(Clone, Copy, Debug)]
pub struct SpawnCtx {
    pub mission: u32,
    pub year: u32,
    pub passive: bool,
    pub pistol_level: bool,
}

/// QA `CO_BRAIN6_RANK=0|1|2|mix`: every bot this rank, or 0 1 2 0 1 2...
fn test_rank(i: usize) -> Option<Rank> {
    let v = std::env::var("CO_BRAIN6_RANK").ok()?;
    let n = if v.trim() == "mix" { i % 3 } else { v.trim().parse().ok()? };
    [Rank::Recruit, Rank::Regular, Rank::Elite].get(n).copied()
}

/// Spawn one bot (index `i` seeds tint/body/rng; `id` = actor id). Returns the entity for extra components.
#[allow(clippy::too_many_arguments)]
fn spawn_bot(commands: &mut Commands, ctx: &SpawnCtx, i: usize, id: u32, pos: Vec3, yaw: f32, pts: &[Vec3], role: Role, slot: u8, rk: Rank) -> Entity {
    let rk = if w6_off("D3") || !role.armed() { Rank::Regular } else { rk };
    let (year, passive, pistol_level) = (ctx.year, ctx.passive, ctx.pistol_level);
    let (pos, yaw) = (&pos, &yaw);
    let pts = pts.to_vec();
    let pts = &pts;
    let tint = [Color::srgb(0.45, 0.38, 0.25), Color::srgb(0.35, 0.36, 0.33), Color::srgb(0.5, 0.18, 0.15)][i % 3];
    let mut sk = rank::ranked(skill::skill(role), rk);
    let armed_role = sk.fires;
    if passive {
        sk.fires = false;
    }
    let wid = skill::bot_weapon_id(ctx.mission, role, year, slot);
    let (mut weapon, wname) = weapon_from_catalogue(wid, i);
    let class = if armed_role { if role == Role::Heavy { ArmClass::Mg } else { arm_class(wid) } } else { ArmClass::Unarmed };
    weapon.burst = skill::burst_len(weapon.burst, &sk);
    let outfit = if role == Role::Civilian { Color::srgb(0.62, 0.55, 0.42) } else { tint };
    let mut e = commands.spawn((
        (
            Name::new(format!("Bot{i}")),
            Bot,
            Actor { id: EntityId(id), team: 1 },
            Transform::from_translation(*pos).with_rotation(Quat::from_rotation_y(*yaw)),
            Visibility::default(),
            Kinematics { body_yaw: *yaw, grounded: true, foot_contact: 1.0, balance: 1.0, ..default() },
            AimState { yaw: *yaw, ..default() },
            Health::default(),
            Stress::default(),
            StealthSignature { visibility: 1.0, ..default() },
            Awareness::default(),
        ),
        (
            BotArms { id: wid, name: wname },
            WeaponGrip { held: armed_role && !wname.is_empty(), name: wname.to_string(), ..default() },
            NeedsRig { outfit, height: 1.72 + (i % 4) as f32 * 0.05, build: (i % 5) as f32 * 0.25, archetype: cast(role, year, i), ..default() },
            Brain {
                mind: Mind::default(),
                activity: Activity::Patrol,
                role,
                skill: sk,
                nav: NavAgent::default(),
                patrol: pts.clone(),
                patrol_idx: 0,
                wait: 0.0,
                home: *pos,
                home_yaw: *yaw,
                gaze_yaw: *yaw,
                cover: None,
                cover_threat: Vec3::ZERO,
                cover_age: 99.0,
                search: Vec::with_capacity(4),
                search_idx: 0,
                reached_last_known: false,
                flee_to: None,
                reaction: beh::reaction_time(1000 + i as u64) * sk.reaction_mult,
                phase: (i as f32 * 1.37) % 3.2,
                weapon,
                mag: weapon.mag,
                burst_left: weapon.burst,
                cooldown: 0.0,
                reload_left: 0.0,
                contact_bursts: 0,
                crack_supp: 0.0,
                foot_heard: 0.0,
                foot_hold: 0.0,
                heard: 0.0,
                rng: Rng::new(0xB07 + i as u64),
                corpses_seen: Vec::new(),
                shouted: false,
                index: i,
                class,
                band: tac::band_on_level(class, pistol_level),
                posted: false,
                stop_yaw: Vec::new(),
                stop_cover: Vec::new(),
                flinch: 0.0,
                shove: Vec3::ZERO,
                idle_probe: Vec3::splat(f32::MAX),
                idle_near: false,
                out_band: 0.0,
                spawn_pos: *pos,
                spawn_yaw: *yaw,
                spawn_patrol: pts.clone(),
                view: ViewClock::default(),
                onscreen: false,
                low_blind: 0.0,
                cover_run: 0.0,
                blind_peek: 0.0,
                avoid: None,
                shot_blocked: 0.0,
                down: 0.0,
                boot: None,
                w6: Six::new(rk, *yaw),
            },
        ),
    ));
    if role.armed() {
        // Civilians carry no rank and no arm blocks.
        e.insert(RankC(rk));
    }
    e.id()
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

/// In the way of feet for good. A door leaf is not: guards plan through it and `doors.rs` opens it before them. Eyes and rounds
/// read `WorldSolids` itself, where a shut leaf is a wall.
fn walled(s: &Solid) -> bool {
    s.alive && s.chunk != super::doors::LEAF_CHUNK
}

/// Build the nav grid once the level's solids exist; afterwards rebuild only the
/// columns under solids whose box or `alive` flag changed (destruction).
pub(super) fn nav_sync(solids: Res<WorldSolids>, mut nav: ResMut<NavRes>) {
    let nav = &mut *nav;
    nav.plans_frame = 0;
    nav.plan_us = 0.0;
    nav.rebuild_us = 0.0; // per-frame cost (0 on frames without a rebuild)
    if nav.grid.is_none() {
        if solids.solids.is_empty() && nav.bounds.is_none() {
            return;
        }
        let t0 = std::time::Instant::now();
        let (min, max) = nav.bounds.unwrap_or_else(|| {
            let mut lo = Vec3::splat(-20.0);
            let mut hi = Vec3::splat(20.0);
            for s in &solids.solids {
                lo = lo.min(s.aabb.min);
                hi = hi.max(s.aabb.max);
            }
            (lo - Vec3::splat(5.0), hi + Vec3::splat(5.0))
        });
        nav.live.clear();
        nav.live.extend(solids.solids.iter().filter(|s| walled(s)).map(|s| s.aabb));
        nav.grid = Some(NavGrid::build_on(min, max, &nav.live, solids.terrain.clone(), NavParams { max_plan_us: 1000.0, ..NavParams::default() }));
        nav.prev.clear();
        nav.prev.extend(solids.solids.iter().map(|s| (s.aabb, walled(s))));
        nav.build_ms = t0.elapsed().as_secs_f64() * 1e3;
        return;
    }
    if !solids.is_changed() {
        return;
    }
    let t0 = std::time::Instant::now();
    nav.cur.clear();
    nav.cur.extend(solids.solids.iter().map(|s| (s.aabb, walled(s))));
    nav.changed.clear();
    nav::changes(&nav.prev, &nav.cur, &mut nav.changed);
    if let Some(region) = nav.changed.iter().copied().reduce(|a, b| Aabb::new(a.min.min(b.min), a.max.max(b.max))) {
        nav.live.clear();
        nav.live.extend(solids.solids.iter().filter(|s| walled(s)).map(|s| s.aabb));
        if let Some(g) = nav.grid.as_mut() {
            g.rebuild_region(&nav.live, region);
        }
        nav.rebuilds += 1;
        nav.rebuild_us = t0.elapsed().as_secs_f64() * 1e6;
    }
    std::mem::swap(&mut nav.prev, &mut nav.cur);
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
    suns: Query<&GlobalTransform, With<DirectionalLight>>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    if let Some(g) = suns.iter().next() {
        // One light truth: the sun the guards shade with against the one on the page (must stay 0).
        tset(&mut tel, "ai_sun_err_deg", g.forward().angle_between(wl.sun_dir).to_degrees() as f64);
    }
    ai.frame += 1;
    let night = level.as_ref().is_some_and(|l| l.is_night);
    ai.lights.clear();
    if !wl.lights.is_empty() || wl.sky > 0.0 {
        ai.sky = wl.sky;
        ai.lights.extend(wl.lights.iter().map(|l| l.src()));
    } else {
        ai.sky = if night { 0.06 } else { 1.0 };
        for (g, pl) in &points {
            ai.lights.push(co_ai::LightSrc { pos: g.translation(), intensity: (pl.intensity / 120_000.0).min(1.0), range: pl.range, on: pl.intensity > 0.0, cone: None });
        }
    }
    let occ = Occ(&solids);
    let frame = ai.frame;
    for (n, (tf, mut sig, is_player)) in actors.iter_mut().enumerate() {
        if !is_player && (frame + n as u64) % 8 != 0 {
            continue;
        }
        sig.light_level = co_ai::light_level_at(tf.translation + Vec3::Y * 1.1, &ai.lights, ai.sky, -wl.sun_dir, &occ);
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
fn step_to(tf: &mut Transform, k: &mut Kinematics, target: Vec3, speed: f32, gait: Gait, dt: f32, cache: &[Aabb], solids: &WorldSolids, grid: Option<&NavGrid>) -> bool {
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
    if let Some(g) = grid {
        // Same mover as co_ai's path tests (floor rule, foot span, body radius, wall sliding).
        moved = g.move_body(cur, step);
    } else {
    for cand in [step, Vec3::new(step.x, 0.0, 0.0), Vec3::new(0.0, 0.0, step.z)] {
        if cand.length_squared() < 1e-10 {
            continue;
        }
        let mut p = cur + cand;
        let mut g = solids.ground_height(p.x, p.z, cur.y);
        if g < cur.y - 0.6 {
            // Foot span (same rule as co_ai::nav::FOOT_SPAN): cracks < 0.3 m are not drops.
            let f = nav::FOOT_SPAN;
            for (dx, dz) in [(f, 0.0), (-f, 0.0), (0.0, f), (0.0, -f)] {
                g = g.max(solids.ground_height(p.x + dx, p.z + dz, cur.y));
            }
        }
        if (g - cur.y).abs() > 0.6 {
            continue;
        }
        p.y = g;
        if !body_blocked(cache, p) {
            moved = p;
            break;
        }
    }
    }
    k.velocity = if dt > 0.0 { (moved - cur) / dt } else { Vec3::ZERO };
    k.gait = if k.velocity.length() < 0.05 { Gait::Idle } else { gait };
    k.grounded = true;
    tf.translation = moved;
    false
}

/// D3: seconds a man may be on his way to the alarm before another may try.
const ALARM_RUN_MAX_S: f32 = 25.0;
/// Stop at each search point.
const SEARCH_STOP_S: f32 = 1.2;
/// A recruit keeps this far behind the man he follows.
const FOLLOW_GAP_M: f32 = 2.5;
/// RANK_COVER says "a recruit takes cover only once hit". Alone that made him the deadliest rank: at 4 m he stood and fired
/// until the agent was dead (M5, 5.2 s after HALT). Now also after this many bursts of one contact: the wild shot and one aimed burst.
const RECRUIT_BURSTS: u32 = 2;
/// Longest wait for the first burst after a challenge before he goes to cover anyway.
const FIRST_BURST_S: f32 = 2.5;
/// The agent's gun holds a surrendered man this far away.
const WATCHED_M: f32 = 25.0;
/// H2: farther than this he lets the hat go; bending for it takes this long.
const HAT_FETCH_M: f32 = 25.0;
const HAT_PICK_S: f32 = 1.0;
/// Gun back to low ready.
const LOWER_S: f32 = 0.4;
/// A held man this close to the agent is his shield.
const HOSTAGE_M: f32 = 1.0;

fn shout(eye: Vec3, me: EntityId) -> SoundCue {
    SoundCue { cue: CueId::Shout, pos: eye - Vec3::Y * 0.12, normal: None, vel: Vec3::ZERO, loud: chal::HALT_LOUD, dur_s: 0.0, surface: Surface::Stone, source: me, hold: None }
}

/// Longest step of the guards' clock. Frames over 50 ms used to take time away from them and not from the player: guard 108 of M7 was
/// half a lap late (WORLD2). Row I3 (plants) brings such frames, so it brings the longer step; without it missions keep their timing.
fn guard_dt(raw: f32, i3_off: bool) -> f32 {
    raw.min(if i3_off { 0.05 } else { 0.1 })
}

/// What hangs in the air between two points: smoke, and leaves where they count.
fn veil(ai: &AiWorld, leaves: bool, a: Vec3, b: Vec3, now: f32) -> f32 {
    ai.smoke.transmission(a, b, now) * if leaves { ai.foliage.transmission(a, b) } else { 1.0 }
}

/// A strike this soon after a shot he heard belongs to that shot.
const STRIKE_AFTER_SHOT_S: f32 = 1.0;
/// Seconds a prisoner runs after the agent let him go, whatever he sees.
const RELEASED_RUN_S: f32 = 8.0;

/// Does a standing man at `feet` cover the line from `eye` to `chest`?
fn on_the_line(eye: Vec3, chest: Vec3, feet: Vec3) -> bool {
    let d = chest - eye;
    let t = ((feet - eye).with_y(0.0).dot(d.with_y(0.0)) / d.with_y(0.0).length_squared().max(1e-4)).clamp(0.0, 1.0);
    t > 0.02 && (eye + d * t).with_y(0.0).distance(feet.with_y(0.0)) < 0.45
}

/// Is one of their dogs where this round, or the low one that is meant to miss, would pass? One a step before the muzzle is under it.
fn dog_on_the_line(eye: Vec3, chest: Vec3, dog: Vec3) -> bool {
    let d = chest - eye;
    let t = ((dog - eye).with_y(0.0).dot(d.with_y(0.0)) / d.with_y(0.0).length_squared().max(1e-4)).clamp(0.0, 1.0);
    let p = eye + d * t;
    t > 0.02 && p.with_y(0.0).distance(dog.with_y(0.0)) < 0.7 && (dog.y - 0.3..dog.y + 1.45).contains(&p.y)
}

/// Path-following mover shared by every activity of one frame.
struct Mover<'a> {
    grid: Option<&'a NavGrid>,
    sc: &'a mut NavScratch,
    budget: u32,
    plans: u32,
    plan_us: f64,
    others: &'a [Vec3],
    cache: &'a [Aabb],
    solids: &'a WorldSolids,
    dt: f32,
}

impl Mover<'_> {
    /// Metres on foot from `a` to `b`, None = no way there.
    fn path_m(&mut self, a: Vec3, b: Vec3, buf: &mut Vec<Vec3>) -> Option<f32> {
        let grid = self.grid?;
        let t0 = std::time::Instant::now();
        let st = grid.find_path(self.sc, a, b, buf);
        self.plan_us += t0.elapsed().as_secs_f64() * 1e6;
        // A button hangs on a wall: the way may end one arm's length before it.
        let end = buf.last()?.with_y(0.0).distance(b.with_y(0.0));
        (st == nav::PathStatus::Found || end < 1.6).then(|| std::iter::once(a).chain(buf.iter().copied()).zip(buf.iter()).map(|(p, q)| p.distance(*q)).sum())
    }

    /// Walk to `goal` along the nav path (replanning when the goal moves, the grid
    /// changes or the bot is stuck), bending around other bots. True on arrival
    /// (or when the closest reachable point of an unreachable goal is reached).
    fn go(&mut self, tf: &mut Transform, k: &mut Kinematics, agent: &mut NavAgent, goal: Vec3, speed: f32, gait: Gait) -> bool {
        let pos = tf.translation;
        let flat = Vec3::new(goal.x - pos.x, 0.0, goal.z - pos.z).length();
        if flat < 0.3 && (goal.y - pos.y).abs() < 1.2 {
            stop(k);
            agent.clear();
            return true;
        }
        let mut target = goal;
        if let Some(grid) = self.grid {
            if agent.needs_plan(pos, goal, grid.version) && self.budget > 0 && self.plan_us < PLAN_US_BUDGET {
                self.budget -= 1;
                self.plans += 1;
                let t0 = std::time::Instant::now();
                agent.plan(grid, self.sc, pos, goal);
                self.plan_us += t0.elapsed().as_secs_f64() * 1e6;
            }
            if agent.has_path {
                match agent.waypoint(pos, self.dt) {
                    Some(w) => target = w,
                    None => {
                        stop(k);
                        return true;
                    }
                }
            }
        }
        let to = Vec3::new(target.x - pos.x, 0.0, target.z - pos.z);
        let d = to.length();
        if d < 1e-4 {
            return step_to(tf, k, goal, speed, gait, self.dt, self.cache, self.solids, self.grid);
        }
        // Local avoidance, dropped while stuck (it can pin a bot against a corner).
        let dir = if agent.stuck > 0.6 { to / d } else { nav::avoid(pos, to / d, self.others, 1.1) };
        let aim = pos + dir * d.max(0.35);
        step_to(tf, k, Vec3::new(aim.x, target.y, aim.z), speed, gait, self.dt, self.cache, self.solids, self.grid);
        false
    }
}

/// Material of the floor under `p` (the solid whose top is the ground there).
fn floor_material(solids: &WorldSolids, p: Vec3, base: MaterialId) -> MaterialId {
    let mut best: Option<(f32, MaterialId)> = None;
    for s in &solids.solids {
        let b = &s.aabb;
        if s.alive && p.x >= b.min.x && p.x <= b.max.x && p.z >= b.min.z && p.z <= b.max.z && b.max.y <= p.y + 0.1 && b.max.y > p.y - 0.25 && best.is_none_or(|(y, _)| b.max.y > y) {
            best = Some((b.max.y, s.material));
        }
    }
    best.map_or(base, |(_, m)| m)
}

/// Every bot of the level as the others see it (bodies to find, callouts, avoidance): also those `brain` does not drive
/// (`Puppet`, `Entering`), so a sleeper or a hostage can still be found. Its own system: a second bot query inside
/// `brain` would overlap its `&mut Transform`.
fn snapshot_bots(time: Res<Time>, mut ai: ResMut<AiWorld>, bots: Query<(&Actor, &Transform, &Brain, &Health, &StealthSignature, Option<&ConditionC>), (With<Bot>, Without<Player>)>, mut tel: ResMut<Telemetry>) {
    ai.snaps.clear();
    ai.positions.clear();
    for (a, tf, br, h, sig, cond) in &bots {
        ai.snaps.push(Snap { id: a.id.0, pos: tf.translation, alive: h.alive, light: sig.light_level, last_known: br.mind.last_known, cond: cond.map_or(CondKind::Fine, |c| c.kind), state: br.mind.state, seeing: br.mind.seeing, armed: br.class != ArmClass::Unarmed, role: br.role, rank: br.w6.rank });
        if h.alive {
            ai.positions.push(tf.translation);
        }
    }
    let ai = &mut *ai;
    for s in ai.snaps.iter().filter(|s| s.alive && s.cond == CondKind::Asleep) {
        if !ai.slept.contains(&s.id) {
            ai.slept.push(s.id);
        }
    }
    let snaps = &ai.snaps;
    ai.claims.retain(|c| snaps.iter().any(|s| s.id == c.1 && s.alive && s.cond == CondKind::Fine));
    (ai.shout_now, ai.shout_next) = (ai.shout_next, None);
    let dt = guard_dt(time.delta_secs(), w6_off("I3"));
    for sc in &mut ai.scenes {
        let was = sc.phase;
        sc.tick(dt);
        ai.scene_rounds += u32::from(was == six::Phase::Gather && sc.phase != was);
        for (i, a) in sc.def.actors.iter().enumerate() {
            // Whoever does not report below this frame is not in it.
            let there = snaps.iter().any(|s| s.id == 100 + a.bot as u32 && s.alive && s.cond == CondKind::Fine && s.state == Alert::Unaware);
            sc.out[i] = !there;
        }
    }
    tset(&mut tel, "ai_snaps", ai.snaps.len() as f64);
}

/// Does this man lie there like a body? (dead, or asleep: a guard who finds him reacts the same way)
fn looks_dead(alive: bool, cond: CondKind) -> bool {
    !alive || cond == CondKind::Asleep
}

/// The whole bot brain: read the bus, perceive, think, act, fire.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn brain(
    time: Res<Time>,
    solids: Res<WorldSolids>,
    mut events: ResMut<Events<SimEvent>>,
    mut cursor: Local<EventCursor<SimEvent>>,
    mut ai: ResMut<AiWorld>,
    mut navr: ResMut<NavRes>,
    (player_q, player_aim, shadows, mut cues): (Query<(&Actor, &Transform, &Kinematics, &StealthSignature, &Health, Option<&HitboxSet>), (With<Player>, Without<Bot>)>, Query<&AimState, (With<Player>, Without<Bot>)>, Res<ShadowRt>, EventWriter<SoundCue>),
    mut bots: Query<(&Actor, &mut Transform, &mut Kinematics, &mut AimState, &mut Awareness, &mut Brain, &Health, &Stress, &StealthSignature), (With<Bot>, Without<Player>, Without<Entering>, Without<Puppet>)>,
    alarms: Query<(&InteractiveC, &GlobalTransform)>,
    spawns: Res<SpawnPoints>,
    cam_q: Query<(&GlobalTransform, &Projection), With<MainCamera>>,
) {
    let t0 = std::time::Instant::now();
    let dt = guard_dt(time.delta_secs(), w6_off("I3"));
    let now = time.elapsed_secs();
    let ai = &mut *ai;
    if ai.frame <= 2 && ai.test_smoke_at.is_none() {
        if let Ok(v) = std::env::var("CO_AI_TEST_SMOKE") {
            let f: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            ai.test_smoke_at = f.first().copied();
            ai.test_smoke_xz = (f.len() >= 3).then(|| (f[1], f[2]));
        }
    }
    ai.smoke.prune(now);
    ai.sight_max = 0.0;
    if solids.is_changed() || ai.solids.is_empty() {
        ai.solids.clear();
        ai.solids.extend(solids.solids.iter().filter(|s| walled(s)).map(|s| s.aabb));
    }
    let occ = Occ(&solids);
    let base_mp = MindParams::default();
    let rows = ai.rows;

    // --- Player snapshot (first `Player`; NET's remote actors must not carry `Player`).
    let player = player_q.iter().next();
    let pid = player.map(|p| p.0.id);

    // --- Bus: noises, hits, near misses (read without collecting into a new Vec).
    ai.noises.clear();
    ai.hits.clear();
    ai.near.clear();
    ai.hit_by_round.clear();
    ai.near_by.clear();
    ai.player_hits.clear();
    if ai.frame <= 2 {
        ai.h8_off = std::env::var("CO_AI_H8").is_ok_and(|v| v == "0");
        ai.log = std::env::var("CO_AI_LOG").is_ok_and(|v| v == "1");
        ai.test_alarm_at = std::env::var("CO_AI_TEST_ALARM").ok().and_then(|v| v.trim().parse().ok());
    }
    // The player's screen (main camera, last frame's pose): who is in shot (H8 fair-fire rule).
    let view = cam_q.iter().next().map(|(g, proj)| {
        let (fov, aspect) = match proj {
            Projection::Perspective(p) => (p.fov, p.aspect_ratio),
            _ => (52f32.to_radians(), 16.0 / 9.0),
        };
        ScreenView::new(g.translation(), g.forward().as_vec3(), g.up().as_vec3(), fov, aspect)
    });
    ai.onscreen_n = 0;
    ai.onscreen_near_m = 0.0;
    ai.view_us = 0.0;
    for SimEvent(e) in cursor.read(&events) {
        match *e {
            GameEvent::Noise { pos, loudness, kind, source } => {
                if Some(source) == pid && matches!(kind, NoiseKind::Footstep | NoiseKind::Landing) {
                    ai.player_steps_at = Some(now);
                }
                ai.noises.push((pos, loudness, kind, source));
            }
            GameEvent::BodyHit { victim, shooter, pos, dir, part, energy_j, projectile, .. } => {
                ai.hit_by_round.push(projectile.is_some());
                ai.hits.push((victim, pos - dir * 8.0, dir, energy_j, part.region() == co_core::BodyRegion::Head));
                if Some(victim) == pid && shooter != victim {
                    ai.player_hits.push(shooter);
                }
            }
            GameEvent::SmokeDeployed { pos, radius, seconds } => {
                ai.smoke.add(pos, radius, seconds, now);
                ai.smoke_events += 1;
            }
            GameEvent::NearMiss { shooter, .. } if ai.hunt.n1 && ai.hunt.robot == Some(shooter) => {}
            GameEvent::NearMiss { victim, shooter, pos, .. } => {
                ai.near.push(victim);
                ai.near_by.push((shooter, pos));
            }
            GameEvent::ShotFired { shooter, dir, .. } => ai.hunt.flies(shooter, dir, now),
            _ => {}
        }
    }
    let robot = ai.hunt.robot.filter(|_| ai.hunt.n1);
    let real_steps = ai.player_steps_at.is_some_and(|t| now - t < 1.5);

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
        // Fallback footsteps (until MOTION2's per-plant Noise events arrive): gait x stance x floor material.
        if k.grounded && !real_steps {
            let base = navr.ground.unwrap_or(MaterialId::Concrete);
            let m = if pspeed > 0.1 { floor_material(&solids, tf.translation, base) } else { base };
            foot_loud = sn::footstep_loudness(map_gait(k.gait), st) * co_motion::material_factor(m);
        }
    }
    let (phead, pchest) = (pts[0], pts[1]);
    ai.player_step_loud = foot_loud;

    ai.alarms.clear();
    for (ic, g) in &alarms {
        if ic.kind == co_world::InteractiveKind::Alarm && ic.hp > 0.0 && (ic.on || w8_off("S1")) {
            ai.alarms.push((g.translation(), ic.id));
        }
    }
    let mut alarm_fresh = ai.alarm_raised_at.is_some_and(|t| now - t < 0.5);
    let mut alarm_any = ai.alarm_raised_at.and_then(|_| if ai.hunt.n1 { ai.alarm_at } else { Some(ai.alarm_at.unwrap_or(ppos)) });
    if let (Some(at), false) = (ai.test_alarm_at, ai.test_alarm_done) {
        if now >= at && palive {
            ai.test_alarm_done = true;
            alarm_fresh = true;
            alarm_any = Some(ppos);
        }
    }
    // A runner who died, was caught, or whose alarm rings by now, gives the ticket back; so does one who never arrives.
    ai.alarm_ticket_t += dt;
    if let Some(r) = ai.alarm_runner {
        let up = |s: &Snap| s.id == r && s.alive && (!rows.d3 || s.cond == CondKind::Fine);
        if ai.alarm_raised || !ai.snaps.iter().any(up) || (rows.d3 && ai.alarm_ticket_t > ALARM_RUN_MAX_S) {
            ai.alarm_runner = None;
            ai.alarm_ticket_at = now + beh::ALARM_TICKET_GAP_S;
        }
    }
    ai.activity_counts = [0; Activity::COUNT];

    // QA hook: drop a real `SmokeDeployed` 40 % of the way from the player to the nearest live bot.
    if let (Some(at), false) = (ai.test_smoke_at, ai.test_smoke_done) {
        if now >= at && palive {
            let near = ai.snaps.iter().filter(|b| b.alive).min_by(|a, b| a.pos.distance_squared(ppos).total_cmp(&b.pos.distance_squared(ppos)));
            let at = match (ai.test_smoke_xz, near) {
                (Some((x, z)), _) => Some(Vec3::new(x, ppos.y, z)),
                (None, Some(b)) => Some(ppos.lerp(b.pos, 0.4)),
                _ => None,
            };
            if let Some(c) = at {
                let g = solids.ground_height(c.x, c.z, c.y + 1.0);
                events.send(SimEvent(GameEvent::SmokeDeployed { pos: Vec3::new(c.x, g, c.z), radius: 3.0, seconds: 8.0 }));
                ai.test_smoke_done = true;
            }
        }
    }

    // Cover posts (once per bot, when the nav grid exists): spawn + patrol stops -> cover lines facing the player's entry.
    // `CO_AI_NO_POSTS=1` keeps the authored V1 spots (A/B baseline for the idle-near-cover metric).
    if ai.frame <= 2 {
        ai.no_posts |= std::env::var("CO_AI_NO_POSTS").is_ok_and(|v| v == "1") || co_world::maps::bench::wanted();
    }
    let NavRes { grid: post_grid, scratch: post_sc, .. } = &mut *navr;
    if let (Some(grid), false) = (post_grid.as_ref(), ai.no_posts) {
        // Posts must be reachable on foot from their anchor (A*, time-boxed by the grid's max_plan_us).
        let rsc = std::cell::RefCell::new((post_sc, Vec::<Vec3>::new()));
        let reach = |a: Vec3, b: Vec3| {
            let mut r = rsc.borrow_mut();
            let (sc, path) = &mut *r;
            grid.find_path(sc, a, b, path) == nav::PathStatus::Found
        };
        let tp = std::time::Instant::now();
        let mut budget = POST_BUDGET;
        for (_, _, _, _, _, mut br, hp, _, _) in bots.iter_mut() {
            if budget == 0 {
                break;
            }
            if br.posted || !hp.alive {
                continue;
            }
            budget -= 1;
            let br = &mut *br;
            br.posted = true;
            let route = &ai.route;
            let stand = |p: Vec3| tac::grid_stand(grid, p).filter(|q| tac::route_dist(*q, route) >= tac::ROUTE_CLEAR);
            let (home, stops) = tac::assign_posts(br.home, &br.patrol, spawns.player, tac::HOME_R, tac::STOP_R, &ai.solids, &occ, &stand, &reach);
            if std::env::var("CO_AI_POST_LOG").is_ok_and(|v| v == "1") {
                eprintln!("[tactics] bot{} spawn {:?} patrol {:?} -> home {:?} stops {:?}", br.index, br.home, br.patrol, (home.pos, home.cover_dist, home.protected), stops.iter().map(|s| (s.pos, s.cover_dist, s.protected)).collect::<Vec<_>>());
            }
            if br.patrol.len() < 2 {
                ai.posts_assigned += 1;
                if home.cover_dist <= tac::COVER_NEAR {
                    ai.posts_cover += 1;
                    br.home = home.pos;
                    br.home_yaw = home.face_yaw;
                }
                ai.posts_protected += home.protected as u32;
            } else {
                br.stop_yaw.clear();
                br.stop_cover.clear();
                for (i, st) in stops.iter().enumerate() {
                    ai.posts_assigned += 1;
                    let cov = st.cover_dist <= tac::COVER_NEAR;
                    ai.posts_cover += cov as u32;
                    ai.posts_protected += st.protected as u32;
                    br.patrol[i] = st.pos;
                    br.stop_yaw.push(st.face_yaw);
                    br.stop_cover.push(cov);
                }
            }
        }
        ai.posts_us = tp.elapsed().as_secs_f64() * 1e6;
    }

    let navr = &mut *navr;
    let mut cover_budget = COVER_BUDGET;
    let mut mover = Mover { grid: navr.grid.as_ref(), sc: &mut navr.scratch, budget: PLAN_BUDGET, plans: 0, plan_us: 0.0, others: &ai.positions, cache: &ai.solids, solids: &solids, dt };

    // D3: the threat budget. Two men may hit, one goes round, the others keep his head down.
    if rows.d3 {
        ai.cands.clear();
        let runner = ai.alarm_runner;
        ai.cands.extend(ai.snaps.iter().filter(|s| s.alive && s.armed && s.seeing && s.state == Alert::Combat && s.cond == CondKind::Fine).map(|s| threat::Cand {
            id: s.id,
            distance: s.pos.distance(ppos),
            mobile: matches!(s.role, Role::Guard | Role::Sentry) && s.rank != Rank::Recruit && runner != Some(s.id),
        }));
        let snaps = &ai.snaps;
        ai.budget.step(&ai.cands, |id| snaps.iter().any(|s| s.id == id && s.alive && s.state == Alert::Combat && s.cond == CondKind::Fine), dt);
    }
    let mut chal_prev = ai.chal_n;
    ai.chal_n = 0;
    ai.shadow_seen_age += dt;
    ai.shadow_us = 0.0;
    let mut shadow_budget = shd::SHADOW_BOTS_PER_FRAME;
    let mut path_budget = 1u32;
    let halt_m = sn::audible_radius(chal::HALT_LOUD);
    // The agent's line of aim (camera through the reticle) while his gun is up.
    let gun_line = match (view.as_ref(), player_aim.iter().next()) {
        (Some(v), Some(a)) if a.ads > 0.5 && a.target_point != Vec3::ZERO => Some((v.pos, (a.target_point - v.pos).normalize_or_zero())),
        _ => None,
    };

    for (actor, mut tf, mut k, mut aim, mut aw, mut br, hp, stress, sig) in bots.iter_mut() {
        if !hp.alive {
            stop(&mut k);
            continue;
        }
        if now < ai.wake_at {
            stop(&mut k);
            continue;
        }
        let (gaze0, muzzle0) = (br.gaze_yaw, br.w6.muzzle_yaw);
        let rr = rank::rules(br.w6.rank);
        let br = &mut *br;
        let me = actor.id;
        // --- Stunned, held, given up, just woken: the mind stands still (what he knew he still knows afterwards).
        let cond = ai.snaps.iter().find(|x| x.id == me.0).map_or(CondKind::Fine, |x| x.cond);
        if let (Some(k), true) = (ai.slept.iter().position(|i| *i == me.0), cond == CondKind::Fine) {
            ai.slept.swap_remove(k);
            br.w6.groggy = co_ai::body::WAKE_GROGGY_S;
            br.w6.told = ai.woken.contains(&me.0);
            ai.woken.retain(|i| *i != me.0);
        }
        let groggy = br.w6.groggy > 0.0;
        if groggy {
            br.w6.groggy -= dt;
            if br.w6.groggy <= 0.0 {
                // His comrade told him; one who wakes alone only wonders.
                *(if br.w6.told { &mut br.w6.look } else { &mut br.w6.sting }) = Some(tf.translation + sn::yaw_forward(k.body_yaw) * 2.0);
            }
        }
        if cond == CondKind::Thrown {
            // The blast has him.
            br.w6.acts = [None; 2];
            br.w6.chal = default();
            continue;
        }
        if groggy || (br.down <= 0.0 && matches!(cond, CondKind::Stunned | CondKind::Down | CondKind::Surrendered)) {
            stop(&mut k);
            aim.ads = (aim.ads - dt / LOWER_S).max(0.0);
            aim.pitch = chal::turn(aim.pitch, 0.0, 2.0 * dt);
            br.w6.acts = [None; 2];
            br.w6.chal = default();
            k.stance = if cond == CondKind::Surrendered || groggy { Stance::Crouch } else { Stance::Stand };
            if let (CondKind::Surrendered, Some(d)) = (cond, br.w6.dis.as_mut()) {
                let watched = palive && ppos.distance(tf.translation) < WATCHED_M && gun_line.is_some_and(|(o, d)| d.dot((tf.translation + Vec3::Y - o).normalize_or_zero()) > 0.85) || ppos.distance(tf.translation) < 4.0;
                d.sat = true;
                d.unwatched = if watched { 0.0 } else { d.unwatched + dt };
                if d.unwatched > co_ai::disarm::SURRENDER_HOLD_S {
                    (d.freed, d.plan, d.replan) = (true, None, 0.0);
                    ai.orders.push(six::Order::Cond(me, CondKind::Fine, 0.0));
                }
            }
            continue;
        }
        let stance = map_stance(k.stance);
        let eye = tf.translation + Vec3::Y * stance.eye_height();
        let sk = br.skill;
        // H1: a man busy with a cigarette sees and hears less, for as long as the act is drawn.
        let night = sig.light_level < 0.5;
        let (mut see_mult, mut half, mut hear_mult) = (1.0f32, VisionParams::default().peripheral_half_deg, 1.0f32);
        br.w6.night_blind -= dt;
        for a in br.w6.acts.iter().flatten() {
            let c = six::cost(a, if night { 0.0 } else { 1.0 }, br.w6.rank == Rank::Elite);
            (see_mult, half, hear_mult) = (see_mult * c.0, half.min(c.1), hear_mult * c.2);
            if night && co_motion::idle::flame(a.act, a.t) {
                br.w6.night_blind = six::NIGHT_BLIND_S;
            }
        }
        if br.w6.night_blind > 0.0 {
            see_mult = see_mult.min(six::NIGHT_BLIND_MULT);
        }
        let vp = VisionParams { max_range: VisionParams::default().max_range * sk.sight_mult * see_mult, peripheral_half_deg: half, ..VisionParams::default() };
        let mut s = Stimuli::default();

        // Sight of the player.
        if palive {
            let tv = sn::TargetView { points: &pts, center: pchest, visibility: tv_vis, light: tv_light, speed: pspeed };
            let leaves = ai.foliage.hides(eye.distance(pchest), br.mind.state == Alert::Combat);
            let sight = sn::see_with(eye, br.gaze_yaw, &vp, &tv, &occ, &|a, b| veil(ai, leaves, a, b, now));
            if leaves && sight.score <= base_mp.sight_floor && ai.foliage.depth(eye, pchest) > 0.0 && sn::see_smoked(eye, br.gaze_yaw, &vp, &tv, &occ, &ai.smoke, now).score > base_mp.sight_floor {
                ai.leaf_denied += 1;
            }
            if ai.smoke.active(now) > 0 {
                // Smoke accounting: detections the clouds denied, and (must stay 0) detections through >= 1 m of full smoke on every ray.
                if sight.score <= base_mp.sight_floor && sn::see(eye, br.gaze_yaw, &vp, &tv, &occ).score > base_mp.sight_floor {
                    ai.smoke_denied += 1;
                }
                if sight.score > base_mp.sight_floor && pts.iter().all(|q| ai.smoke.depth(eye, *q, now) >= 1.0) {
                    ai.smoke_seen_through += 1;
                }
            }
            s.sight = sight.score;
            ai.sight_max = ai.sight_max.max(sight.score);
            ai.sight_peak = ai.sight_peak.max(sight.score);
            s.sight_pos = Some(ppos);
            if foot_loud > 0.0 && eye.distance(ppos) < sn::audible_radius(foot_loud) {
                s.hear_cont = sn::hear(eye, ppos + Vec3::Y * 0.1, foot_loud, &occ) * sk.hearing_mult;
                // N1: only if he does hear them.
                s.hear_pos = Some(ppos).filter(|_| !ai.hunt.n1 || s.hear_cont > 0.0);
            }
        }
        // Bus noises.
        br.foot_hold -= dt;
        br.w6.shot_at = br.w6.shot_at.map(|(p, t)| (p, t + dt)).filter(|x| x.1 < STRIKE_AFTER_SHOT_S);
        // Shot and strike often come in one frame, in either order: the shots first.
        for &(pos, loud, kind, src) in &ai.noises {
            let shot = matches!(kind, NoiseKind::Gunshot | NoiseKind::SuppressedShot);
            if shot && src != me && Some(src) != robot && !ai.snaps.iter().any(|x| x.id == src.0) && sn::hear(eye, pos, loud, &occ) * sk.hearing_mult * hear_mult > 0.0 {
                br.w6.shot_at = Some((pos, 0.0));
            }
        }
        for &(pos, loud, kind, src) in &ai.noises {
            if src == me {
                continue;
            }
            if Some(src) == robot {
                // The machine fights over there: come, but it tells nobody more than that.
                if kind == NoiseKind::Gunshot && sn::hear(eye, pos, loud, &occ) * sk.hearing_mult * hear_mult > 0.0 {
                    s.ally = Some((0.7, pos));
                }
                continue;
            }
            let ally = ai.snaps.iter().find(|x| x.id == src.0);
            if kind == NoiseKind::Crack && ally.is_none() {
                // A round passed near my head: "shot at me" -> suppression, look for cover.
                let d = eye.distance(pos);
                if d < CRACK_RADIUS {
                    br.crack_supp = (br.crack_supp + 0.45 * (1.0 - d / CRACK_RADIUS)).min(1.0);
                    br.cover_age = 99.0;
                    s.hear_impulse = 1.0;
                    br.w6.shot_age = 0.0;
                    if ai.hunt.n1 {
                        let dir = ai.hunt.flight(src, now);
                        let (p, sure) = ai.hunt.shooter(me.0, tf.translation, dir, br.w6.shot_at.map(|x| x.0), &br.mind, &solids, now);
                        (s.hear_pos, s.guess) = (Some(p), sure.map(|c| (p, c)));
                    } else {
                        s.hear_pos = Some(if Some(src) == pid { ppos } else { pos });
                        br.w6.shot_at = s.hear_pos.map(|p| (p, 0.0));
                    }
                    ai.cracks_near += 1;
                    continue;
                }
            }
            let h = sn::hear(eye, pos, loud, &occ) * sk.hearing_mult * hear_mult;
            if h <= 0.0 {
                continue;
            }
            if kind == NoiseKind::Gunshot {
                br.w6.shot_age = 0.0;
            }
            if let Some(sn_) = ally {
                // A team-mate shouting or shooting: come and help.
                if matches!(kind, NoiseKind::Voice | NoiseKind::Gunshot) {
                    // N1: beyond his voice (or the radio) that is all there is to know: over there.
                    let told = !ai.hunt.n1 || hunt::can_talk(&ai.hunt.law, (sn_.pos, hunt::has_radio(sn_.role, sn_.rank)), (tf.translation, hunt::has_radio(br.role, br.w6.rank)));
                    s.ally = Some((0.7, sn_.last_known.filter(|_| told).unwrap_or(sn_.pos)));
                }
            } else if matches!(kind, NoiseKind::Footstep | NoiseKind::Landing) {
                // Per-plant footsteps (MOTION2): each one counts as continuous hearing for 0.5 s.
                if h >= br.foot_heard || br.foot_hold <= 0.0 {
                    br.foot_heard = h;
                }
                br.foot_hold = 0.5;
                s.hear_pos = Some(pos);
                br.mind.step_at = Some(pos);
                ai.footsteps_heard += 1;
            } else {
                s.hear_impulse = s.hear_impulse.max(h);
                // Bullet hole or shooter? If he heard the shot he turns to the shot.
                let strike = matches!(kind, NoiseKind::Impact | NoiseKind::Glass);
                s.hear_pos = Some(br.w6.shot_at.filter(|_| strike).map_or(pos, |x| x.0));
                if let (true, None, Some(g)) = (strike && ai.hunt.n1, br.w6.shot_at, ai.hunt.shot_from(me.0, now)) {
                    (s.hear_pos, s.guess) = (Some(g.0), Some(g));
                }
            }
        }
        if br.foot_hold > 0.0 {
            s.hear_cont = s.hear_cont.max(br.foot_heard);
            if s.hear_pos.is_none() {
                // N1: where the step fell, not where the agent has got to since.
                s.hear_pos = if ai.hunt.n1 { br.mind.step_at } else { Some(ppos) };
            }
        } else {
            br.foot_heard = 0.0;
        }
        br.crack_supp = (br.crack_supp - 0.25 * dt).max(0.0);
        br.flinch = (br.flinch - dt).max(0.0);
        let sees_him = palive && s.sight > base_mp.sight_floor;
        for (n, &(victim, from, dir, energy, head)) in ai.hits.iter().enumerate() {
            if victim == me {
                s.hit = Some(if !ai.hunt.n1 || sees_him {
                    if palive { ppos } else { from }
                } else if ai.hit_by_round[n] {
                    let (p, sure) = ai.hunt.shooter(me.0, tf.translation, Some(dir), br.w6.shot_at.map(|x| x.0), &br.mind, &solids, now);
                    s.guess = sure.map(|c| (p, c));
                    p
                } else {
                    // A blast or a blow: right there.
                    tf.translation - dir.with_y(0.0).normalize_or_zero()
                });
                // Hit reaction (behaviour side; MOTION3 animates flinch/stagger/head snap from the same BodyHit):
                // hold fire, break the burst, take a small root shove along the shot, look for cover.
                let f = FLINCH_S * if head { 1.7 } else { 1.0 };
                br.flinch = br.flinch.max(f);
                br.cooldown = br.cooldown.max(f);
                br.burst_left = br.weapon.burst;
                br.shove += dir.with_y(0.0).normalize_or_zero() * co_motion::hit::impulse_speed(energy);
                br.cover_age = 99.0;
                br.w6.was_hit = true;
                ai.flinches += 1;
            }
        }
        if ai.near.contains(&me) {
            s.hear_impulse = 1.0;
            s.hear_pos = Some(ppos);
            if ai.hunt.n1 {
                let (by, at) = ai.near.iter().position(|v| *v == me).map_or((me, eye), |n| ai.near_by[n]);
                // A round passed, or something went off over there.
                let (p, sure) = match ai.hunt.flight(by, now) {
                    Some(d) => ai.hunt.shooter(me.0, tf.translation, Some(d), br.w6.shot_at.map(|x| x.0), &br.mind, &solids, now),
                    None => (at, None),
                };
                s.hear_pos = Some(p);
                s.guess = sure.map(|c| (p, c)).or(s.guess);
            }
        }
        // Men on the ground, men in trouble.
        (s.corpse, s.sting, s.body) = (br.w6.know.take(), br.w6.sting.take(), br.w6.look.take());
        if ai.hunt.n1 {
            // `six::incoming` took the way to the agent; he only felt the way it flew.
            let gun = ai.hunt.lost_gun(me.0);
            if s.corpse.is_some() && gun.is_some() {
                let (p, sure) = ai.hunt.shooter(me.0, tf.translation, gun, br.w6.shot_at.map(|x| x.0), &br.mind, &solids, now);
                (s.corpse, s.guess) = (Some(p), sure.map(|c| (p, c)));
            }
            if s.sting.is_some() {
                let dir = pid.and_then(|p| ai.hunt.flight(p, now));
                let (p, sure) = ai.hunt.shooter(me.0, tf.translation, dir, br.w6.shot_at.map(|x| x.0), &br.mind, &solids, now);
                (s.sting, s.guess) = (Some(p), sure.map(|c| (p, c)));
            }
        }
        if let Some(p) = ai.shout_now {
            if sn::hear(eye, p + Vec3::Y * 1.6, chal::HALT_LOUD, &occ) > 0.0 {
                s.corpse = s.corpse.or(Some(p));
            }
        }
        let mut found = None;
        for sn_ in ai.snaps.iter() {
            let trouble = sn_.alive && (rows.e1 && sn_.cond == CondKind::Held || rows.e5 && sn_.cond == CondKind::Stunned);
            if !trouble {
                br.w6.in_trouble.retain(|i| *i != sn_.id);
            }
            let known = br.corpses_seen.contains(&sn_.id) || br.w6.in_trouble.contains(&sn_.id);
            if !(trouble || looks_dead(sn_.alive, sn_.cond)) || sn_.id == me.0 || known || sn_.pos.distance(tf.translation) > 30.0 {
                continue;
            }
            // One man looks after a body; the others hear about it from him.
            if rows.e6 && !trouble && ai.claims.iter().any(|c| c.0 == sn_.id && c.1 != me.0) {
                continue;
            }
            let up = if trouble { 0.8 } else { 0.0 };
            let cp = [sn_.pos + Vec3::Y * (0.25 + up), sn_.pos + Vec3::Y * (0.5 + up)];
            let tv = sn::TargetView { points: &cp, center: cp[0], visibility: 0.8, light: sn_.light, speed: 0.0 };
            let leaves = ai.foliage.hides(eye.distance(sn_.pos), br.mind.state == Alert::Combat);
            let score = sn::see_with(eye, br.gaze_yaw, &vp, &tv, &occ, &|a, b| veil(ai, leaves, a, b, now)).score;
            if trouble {
                if br.w6.noticing.see(sn_.id, score, dt) {
                    br.w6.in_trouble.push(sn_.id);
                    // An arm round his friend's neck is no riddle; a man who staggers is.
                    *(if sn_.cond == CondKind::Held { &mut s.corpse } else { &mut s.body }) = Some(sn_.pos);
                    ai.trouble_seen += 1;
                }
            } else if rows.e6 {
                if br.w6.noticing.see(sn_.id, score, dt) {
                    found = Some((sn_.id, sn_.pos, sn_.alive));
                }
            } else if score > 0.05 {
                br.corpses_seen.push(sn_.id);
                ai.sleepers_found += sn_.alive as u32;
                s.corpse = Some(sn_.pos);
            }
        }
        let released = br.w6.dis.as_ref().is_some_and(|d| d.released.is_some());
        if let Some((id, pos, alive)) = found.filter(|_| br.w6.check.is_none() && !released) {
            br.corpses_seen.push(id);
            ai.claims.push((id, me.0));
            ai.sleepers_found += alive as u32;
            br.w6.check = Some(co_ai::body::Check::new(id, pos));
        }
        if let Some(c) = br.w6.check {
            // As long as he is on his way or on his knees he keeps wondering.
            s.body = Some(c.pos);
        }
        if alarm_fresh {
            s.alarm = alarm_any;
        }
        // Wave 5 (TACTICS4): an entrance squad just landed / a kick connected -> first thought.
        if let Some((p, alarm)) = br.boot.take() {
            if released {
                // The shove that sent him off: he knows who that was.
            } else if alarm {
                s.alarm = Some(p);
            } else {
                // "Something is up over there": a heard cue -> investigate / search (not combat until they SEE the agent).
                s.hear_impulse = s.hear_impulse.max(0.6);
                s.hear_pos = Some(p);
            }
        }

        (s.odd, s.word) = ai.hunt.news(me.0);

        br.heard = s.hear_cont.max(s.hear_impulse);
        let prev_state = br.mind.state;
        // --- Wave 6: what this guard owes the agent before he may fight, and what a shadow tells him.
        let armed = br.role.armed() && br.w6.dis.is_none();
        let sees = palive && s.sight > base_mp.sight_floor;
        let gun_on_me = gun_line.is_some_and(|(o, d)| skill::ray_miss(o, d, tf.translation + Vec3::Y * 1.2) < 0.5);
        let w = &mut br.w6;
        w.shot_age += dt;
        w.fought_age = if prev_state == Alert::Combat { 0.0 } else { w.fought_age + dt };
        w.halt_age = w.halt_age.map(|t| t + dt);
        w.alarm_wait -= dt;
        w.corner_s = (w.corner_s - dt).max(0.0);
        let skip = !rows.d2
            || !armed
            || chal::skip(&chal::SkipIn {
                sniper: br.role == Role::Sniper,
                alarm_up: ai.alarm_raised,
                shot_age: w.shot_age,
                ally_fights: ai.snaps.iter().any(|o| o.id != me.0 && o.alive && o.state == Alert::Combat && o.pos.distance(tf.translation) < halt_m),
                fought_age: w.fought_age,
                provoked: br.mind.provoked || s.hit.is_some() || s.corpse.is_some() || s.alarm.is_some(),
            });
        let owes = !skip && (w.chal.active() || (sees && !gun_on_me));
        let mp = MindParams { sight_gain: base_mp.sight_gain * rr.sight_mult, level_hold: owes.then_some(chal::CHAL_LEVEL_HOLD), search_hold_s: if rows.d3 && armed { rr.search_s } else { 0.0 }, ..base_mp };
        if rows.d1 && armed && palive && !sees {
            w.shadow_due -= dt;
            if w.shadow_due <= 0.0 && shadow_budget > 0 {
                shadow_budget -= 1;
                w.shadow_due = 1.0 / shd::SHADOW_SENSE_HZ;
                let ts = std::time::Instant::now();
                w.shadow = (0.0, None);
                for c in &shadows.casts {
                    let n = shd::notice(eye, br.gaze_yaw, &vp, c, &occ, &|a, b| veil(ai, ai.foliage.hides(a.distance(b), false), a, b, now));
                    if n.score > w.shadow.0 {
                        w.shadow = (n.score, shd::clue(c, &n, rr.shadow));
                    }
                }
                ai.shadow_us += ts.elapsed().as_secs_f64() * 1e6;
            }
            (s.shadow, s.shadow_pos) = w.shadow;
            if s.shadow > base_mp.sight_floor {
                ai.shadow_seen_age = 0.0;
            }
        } else {
            w.shadow = (0.0, None);
        }
        let level0 = br.mind.level;
        br.mind.step(dt, &s, &mp);
        if br.w6.dis.is_some() && prev_state != Alert::Combat {
            // STEALTH-4: a man without a gun is Alerted, never in Combat; one who was let go only wants to get away.
            br.mind.at_most(if released { Alert::Searching } else { Alert::Alerted }, &mp);
        }
        if ai.log && (br.mind.state != prev_state || (level0 < 0.02 && br.mind.level >= 0.02)) {
            // QA `CO_AI_LOG=1`: why a guard changes his mind.
            eprintln!("[ai] {now:.2} bot{} {}->{} level {level0:.2}->{:.2} cause {} sight {:.3} heard {:.2} shadow {:.3} at ({:.1},{:.1},{:.1}) act {:?} agent ({:.1},{:.1},{:.1}) v {pspeed:.1} light {tv_light:.2} vis {tv_vis:.2} dt {dt:.3} knows {:.1?} by {}", me.0, prev_state.name(), br.mind.state.name(), br.mind.level, br.mind.cause.as_str(), s.sight, s.hear_cont.max(s.hear_impulse), s.shadow, tf.translation.x, tf.translation.y, tf.translation.z, br.activity, ppos.x, ppos.y, ppos.z, br.mind.last_known.map(|p| p.to_array()), br.mind.known_by.as_str());
        }
        if br.mind.state > prev_state && br.mind.cause == co_ai::Cause::Shadow {
            ai.shadow_causes += (br.mind.state == Alert::Searching) as u32;
            if ai.shadow_first.is_none() {
                ai.shadow_first = Some((now, ai.sight_peak));
            }
            if br.mind.state == Alert::Searching && br.w6.rank == Rank::Recruit {
                // He challenges an empty wall: the agent learns that his shadow was seen, and where.
                br.w6.corner_s = chal::CHAL_COVER_CORNER_S;
                events.send(SimEvent(GameEvent::Noise { pos: eye, loudness: chal::HALT_LOUD, kind: NoiseKind::Voice, source: me }));
                cues.write(shout(eye, me));
            } else if br.mind.state == Alert::Searching && br.w6.rank == Rank::Elite {
                br.w6.corner_s = chal::CHAL_COVER_CORNER_S;
            }
        }
        if rows.d2 && armed {
            let m = br.mind;
            let was = br.w6.chal.active();
            let i = chal::ChalIn {
                dt,
                rank: br.w6.rank,
                may_start: owes && m.state == Alert::Searching && chal_prev < chal::CHAL_MAX_GUARDS,
                seeing: sees,
                score: s.sight,
                // N1: out of sight, nobody can rush him.
                distance: if ai.hunt.n1 && !sees { chal::CHAL_RUSH_M.max(tf.translation.distance(m.last_known.unwrap_or(tf.translation))) } else { tf.translation.distance(ppos) },
                target_speed: pspeed,
                provoked: skip || gun_on_me,
                // E1: the agent holds a man in front of him.
                shield: ai.snaps.iter().any(|o| o.cond == CondKind::Held && o.pos.distance(ppos) < HOSTAGE_M),
                warn_all: ai.spawn_ctx.is_some_and(|c| c.mission == 5),
            };
            match br.w6.chal.step(&i) {
                chal::Out::None => {}
                o @ (chal::Out::Halt | chal::Out::Raise) => {
                    ai.challenges += 1;
                    chal_prev += 1;
                    br.w6.halt_age = None;
                    if o == chal::Out::Halt {
                        br.w6.halt_age = Some(0.0);
                        br.shouted = true;
                        events.send(SimEvent(GameEvent::Noise { pos: eye, loudness: chal::HALT_LOUD, kind: NoiseKind::Voice, source: me }));
                        cues.write(shout(eye, me));
                    }
                }
                chal::Out::Escaped => {
                    ai.chal_escaped += 1;
                    br.w6.halt_age = None;
                }
                chal::Out::Fight(c) => {
                    br.mind.fight();
                    br.w6.paid = true;
                    br.w6.wild = c == chal::Courtesy::WildShot;
                    br.contact_bursts = (c == chal::Courtesy::Paid) as u32;
                    br.burst_left = br.weapon.burst;
                    br.cooldown = if br.w6.wild { 0.0 } else { chal::CHAL_FIRE_DELAY_S };
                }
            }
            ai.chal_n += br.w6.chal.active() as usize;
            if prev_state != Alert::Combat && br.mind.state == Alert::Combat && !was {
                ai.chal_skipped += 1;
            }
        }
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
        if m.unseen_time > skill::RECONTACT_S {
            br.contact_bursts = 0;
            br.w6.paid = false;
            br.w6.wild = false;
        }

        // Nearest working alarm.
        let my_alarm = ai.alarms.iter().min_by(|a, b| a.0.distance_squared(tf.translation).total_cmp(&b.0.distance_squared(tf.translation))).copied();

        // Behaviour.
        let threat = m.last_known.unwrap_or(if ai.hunt.n1 { tf.translation + sn::yaw_forward(br.gaze_yaw) * 5.0 } else { ppos });
        br.cover_age += dt;
        let mut opts = if ai.h8_off { beh::CoverOpts::V3 } else { beh::CoverOpts::default() };
        if !ai.h8_off {
            opts.avoid = br.avoid.filter(|(_, until)| now < *until).map(|(p, _)| p);
        }
        if br.role.armed() && (!rows.d3 || !rr.cover_after_hit || br.w6.was_hit || br.contact_bursts >= RECRUIT_BURSTS) && m.state >= Alert::Alerted && (br.cover.is_none() || br.cover_threat.distance(threat) > 4.0) && br.cover_age > 1.0 && cover_budget > 0 {
            // H8: the threat moved but my cover still hides me from it -> keep it (no cover-to-cover thrash).
            let keep = !ai.h8_off && br.cover.is_some_and(|c| beh::cover_holds(c.pos, threat + Vec3::Y * 1.5, &occ, &opts));
            br.cover_age = 0.0;
            br.cover_threat = threat;
            if keep {
                ai.cover_kept += 1;
            } else {
                cover_budget -= 1;
                br.cover = beh::find_cover_band_with(tf.translation, threat + Vec3::Y * 1.5, &ai.solids, &occ, &br.band, &opts);
                br.cover_run = 0.0;
            }
        }
        let at_cover = br.cover.is_some_and(|c| c.pos.distance(tf.translation) < 0.6 || c.peek.distance(tf.translation) < 0.6);
        let supp = stress.suppression.max(br.crack_supp);
        // One runner at a time may leave the fight for the alarm.
        let alarm_available = my_alarm.is_some() && !ai.alarm_raised;
        let friend = ai.snaps.iter().filter(|o| o.id != me.0 && o.alive && o.armed && o.cond == CondKind::Fine && o.rank != Rank::Recruit).min_by(|a, b| a.pos.distance_squared(tf.translation).total_cmp(&b.pos.distance_squared(tf.translation))).map(|o| (o.pos, o.pos.distance(tf.translation)));
        if rows.d3 && alarm_available && ai.alarm_runner.is_none() && now >= ai.alarm_ticket_at && br.w6.alarm_wait <= 0.0 && path_budget > 0 {
            // Rank decides: a recruit follows, a regular goes when it is near, a veteran leaves even the fight for it.
            let ready = m.state == Alert::Alerted || (m.state == Alert::Combat && m.state_time >= rr.alarm_combat_s);
            if let (Some((ap, _)), Some(reach), true) = (my_alarm, rank::alarm_reach(br.role, br.w6.rank, friend.map_or(f32::MAX, |f| f.1)), ready) {
                br.w6.alarm_wait = 1.0;
                if ap.distance(tf.translation) <= reach {
                    path_budget -= 1;
                    if mover.path_m(tf.translation, ap, &mut ai.path_buf).is_some_and(|m| m <= reach) {
                        ai.alarm_runner = Some(me.0);
                        ai.alarm_ticket_t = 0.0;
                        ai.alarm_runs += 1;
                    }
                }
            }
        } else if !rows.d3 && alarm_available && ai.alarm_runner.is_none() && now >= ai.alarm_ticket_at {
            if let Some((ap, _)) = my_alarm {
                if beh::alarm_ticket_ok(br.role, m.state, m.state_time, ap.distance(tf.translation)) {
                    ai.alarm_runner = Some(me.0);
                    ai.alarm_runs += 1;
                }
            }
        }
        let bi = beh::BrainIn {
            state: m.state,
            state_time: m.state_time,
            seeing: m.seeing,
            health_frac: hp.hp / hp.max.max(1.0),
            suppression: supp,
            has_cover: br.cover.is_some(),
            at_cover,
            alarm_available: alarm_available && (!rows.d3 || ai.alarm_runner == Some(me.0)),
            reached_last_known: br.reached_last_known,
            alarm_runner: ai.alarm_runner == Some(me.0),
        };
        let mut act = beh::choose(&bi);
        // Unarmed roles: civilians raise the alarm or run, dogs chase.
        if !br.role.armed() && m.state >= Alert::Alerted {
            act = match br.role {
                Role::Dog => Activity::Engage,
                _ if bi.alarm_available => Activity::RaiseAlarm,
                _ => Activity::Flee,
            };
        }
        if armed && matches!(act, Activity::TakeCover | Activity::Peek | Activity::Engage | Activity::Search) && rows.d3 {
            if m.state == Alert::Combat && ai.budget.flanker == Some(me.0) && !br.w6.was_hit {
                act = Activity::Flank;
            } else if m.state == Alert::Alerted && rr.follow_m > 0.0 && friend.is_some_and(|f| f.1 < rr.follow_m) {
                act = Activity::Follow;
            }
        }
        if armed {
            act = ai.hunt.act(me.0, act, &m, br.reached_last_known);
        }
        // D2: gun up, feet planted. Also the corner he lost the agent at, or where a shadow says he must come from.
        if br.w6.chal.phase != chal::Phase::Off && m.state <= Alert::Searching || (br.w6.corner_s > 0.0 && m.state == Alert::Searching) {
            act = Activity::Challenge;
        } else if owes && sees && m.state == Alert::Searching {
            // Two others shout already: he stops and keeps his eyes on the man.
            act = Activity::Stare;
        } else if rows.d2 && armed && m.seeing && m.state == Alert::Alerted && act == Activity::Search {
            // Wave 5 sent an alerted guard on to his next search point with the man in plain sight.
            act = Activity::Stare;
        } else if rows.d2 && armed && br.w6.paid && m.state == Alert::Combat && m.seeing && br.contact_bursts <= 1 && !br.w6.was_hit && m.state_time < FIRST_BURST_S && matches!(act, Activity::TakeCover | Activity::Peek | Activity::Hide) {
            // His gun is on the man already: the first aimed burst comes before he looks for cover.
            act = Activity::Engage;
        }
        if let Some(c) = br.w6.check {
            let sn_ = ai.snaps.iter().find(|x| x.id == c.id);
            if m.state >= Alert::Alerted || sees || !sn_.is_some_and(|x| looks_dead(x.alive, x.cond)) {
                // Something more urgent, or the man got up by himself.
                br.w6.check = None;
                br.corpses_seen.retain(|i| *i != c.id);
                ai.claims.retain(|x| x.1 != me.0);
            } else {
                act = Activity::CheckBody;
            }
        }
        if let (true, Some(mut d)) = (rows.e4 && br.w6.dis.as_ref().is_some_and(|d| m.state >= Alert::Searching || d.released.is_some()), br.w6.dis.clone()) {
            use co_ai::disarm::{self as da, Plan};
            // N1: where he thinks the agent is.
            let ppos = if ai.hunt.n1 && !sees { threat } else { ppos };
            d.t += dt;
            d.replan -= dt;
            if d.sat && d.plan == Some(Plan::Surrender) {
                // Free again: his time ran out, or the agent grabbed him and let him go.
                (d.freed, d.plan, d.replan) = (true, None, 0.0);
            }
            let busy = d.gun.is_some_and(|e| ai.guns.iter().any(|g| g.e == e)) || matches!(d.plan, Some(Plan::Backup | Plan::Surrender)) || d.blow.t.is_some();
            if let Some(t) = d.released.as_mut() {
                // The agent spared him: he runs, he tells nobody.
                *t += dt;
                if d.plan != Some(Plan::Flee) {
                    br.nav.clear();
                    br.flee_to = None;
                    (d.plan, d.gun, d.blow) = (Some(Plan::Flee), None, default());
                    if ai.alarm_runner == Some(me.0) {
                        ai.alarm_runner = None;
                    }
                    ai.released += 1;
                }
            } else if d.t >= da::DISARM_SHOCK_S && d.replan <= 0.0 && !busy {
                d.replan = da::DISARM_REPLAN_S;
                let here = tf.translation;
                let free = |g: &&six::FloorGun| g.claimed.is_none_or(|c| c == me || !ai.snaps.iter().any(|x| x.id == c.0 && x.alive)) && g.pos.distance(here) < rr.rearm_m;
                let near: Vec<six::FloorGun> = ai.guns.iter().filter(free).copied().collect();
                let mut buf = std::mem::take(&mut ai.path_buf);
                let guns: Vec<da::Gun> = near
                    .iter()
                    .map(|g| {
                        let eye_a = ppos + Vec3::Y * 1.6;
                        let open = |p: Vec3| {
                            let v = p + Vec3::Y - eye_a;
                            solids.raycast(&Ray::new(eye_a, v.normalize_or(Vec3::NEG_Y)), v.length()).is_none()
                        };
                        da::Gun { path_m: mover.path_m(here, g.pos, &mut buf).unwrap_or(f32::MAX), agent_m: g.pos.distance(ppos), exposed: [0.25, 0.6, 1.0].iter().filter(|u| open(here.lerp(g.pos, **u))).count() as f32 / 3.0 }
                    })
                    .collect();
                let ticket = !ai.alarm_raised && ai.alarm_runner.is_none_or(|r| r == me.0);
                let alarm_m = my_alarm.filter(|_| ticket).and_then(|(ap, _)| mover.path_m(here, ap, &mut buf));
                ai.path_buf = buf;
                let case = da::Case { rank: br.w6.rank, roll: d.roll, agent_m: here.distance(ppos), agent_seen: sees, agent_aims: gun_on_me, ally_m: friend.map_or(f32::MAX, |f| f.1), backup: true, guns: &guns, alarm_m, freed: d.freed };
                let plan = da::choose(&case);
                if d.plan != Some(plan) {
                    // A Partial path to the last goal would block a new one for 1.5 s.
                    br.nav.clear();
                    d.work = 0.0;
                    br.flee_to = None;
                }
                d.gun = None;
                match plan {
                    Plan::Rearm(i) => {
                        d.gun = Some(near[i].e);
                        ai.orders.push(six::Order::Claim(me, near[i].e));
                    }
                    Plan::Surrender => {
                        ai.surrenders += 1;
                        ai.orders.push(six::Order::Cond(me, CondKind::Surrendered, 0.0));
                    }
                    Plan::Alarm if ai.alarm_runner.is_none() => {
                        ai.alarm_runner = Some(me.0);
                        ai.alarm_ticket_t = 0.0;
                        ai.alarm_runs += 1;
                    }
                    _ => {}
                }
                d.plan = Some(plan);
            }
            act = match d.plan {
                // Far enough and nobody behind him: he stays down where he is.
                Some(Plan::Flee) if d.released.is_some_and(|t| t > RELEASED_RUN_S && m.state < Alert::Searching) => Activity::Disarmed,
                Some(Plan::Flee) => Activity::Flee,
                Some(Plan::Alarm) if ai.alarm_runner == Some(me.0) => Activity::RaiseAlarm,
                _ => Activity::Disarmed,
            };
            br.w6.dis = Some(d);
        }
        // H1: his part in the level's little scene, as long as nothing is wrong.
        br.w6.acts = [None; 2];
        let mut scene = None;
        if rows.h1 && m.state == Alert::Unaware && act == Activity::Patrol {
            for (si, sc) in ai.scenes.iter().enumerate() {
                if let Some(i) = sc.def.actors.iter().position(|a| 100 + a.bot as u32 == me.0) {
                    if let Some(r) = sc.role(i) {
                        if !r.walk && r.at.distance(tf.translation) < 0.6 {
                            br.w6.acts = sc.acts(i);
                        }
                        scene = Some((si, i, r));
                    }
                }
            }
        }
        if act != br.activity && (matches!(act, Activity::Flank | Activity::Follow | Activity::CheckBody) || rows.d3 && act == Activity::RaiseAlarm) {
            br.nav.clear();
        }
        if act != br.activity && matches!(act, Activity::Flee | Activity::Flank) {
            br.flee_to = None;
        }
        if bi.alarm_runner && (act == Activity::Flee || m.state < Alert::Alerted) {
            ai.alarm_runner = None;
            ai.alarm_ticket_at = now + beh::ALARM_TICKET_GAP_S;
        }
        br.activity = act;
        ai.activity_counts[act as usize] += 1;
        if br.shove.length_squared() > 0.0025 {
            let step = br.shove * dt;
            tf.translation = match mover.grid {
                Some(g) => g.move_body(tf.translation, step),
                None => tf.translation,
            };
            br.shove *= (1.0 - 8.0 * dt).max(0.0);
        } else {
            br.shove = Vec3::ZERO;
        }
        let face = |from: Vec3, to: Vec3| sn::yaw_toward((to - from).with_y(0.0).normalize_or_zero());
        let mut want_stance = Stance::Stand;
        let mut exposed = true;
        if br.down > 0.0 {
            // Kick knockdown (C1): on the ground (prone pose), then a crouched get-up; no move, no fire.
            br.down -= dt;
            stop(&mut k);
            want_stance = if br.down > co_ai::kick::GET_UP_S { Stance::Prone } else { Stance::Crouch };
            exposed = false;
        } else {
        match act {
            Activity::Patrol if ai.hunt.errand(me.0) => hunt::run_errand(&mut ai.hunt, me.0, &mut tf, &mut k, br, &mut mover),
            Activity::Flank if ai.hunt.goes_round(me.0) => hunt::go_round(&mut ai.hunt, me.0, &mut tf, &mut k, br, &mut mover, now),
            Activity::Search if ai.hunt.n1 && armed && mover.grid.is_some() => hunt::walk(&mut ai.hunt, me.0, &mut tf, &mut k, br, &mut mover, threat, now, rr.look_behind_p),
            Activity::Patrol if rows.h2 && m.state == Alert::Unaware && ai.hats.iter().any(|h| h.0 == me && h.2.distance(tf.translation) < HAT_FETCH_M) => {
                // H2: his hat first. A noise and he forgets it (the state leaves Unaware).
                let (_, hat, at) = *ai.hats.iter().find(|h| h.0 == me).unwrap();
                if at.with_y(0.0).distance(tf.translation.with_y(0.0)) > 1.1 && br.nav.stuck < 2.0 {
                    let floor = at.with_y(tf.translation.y);
                    mover.go(&mut tf, &mut k, &mut br.nav, floor, 1.9, Gait::Walk);
                    br.gaze_yaw = face(tf.translation, at);
                    br.w6.hat_t = 0.0;
                } else {
                    stop(&mut k);
                    want_stance = Stance::Crouch;
                    br.gaze_yaw = face(tf.translation, at);
                    k.body_yaw = turn(k.body_yaw, br.gaze_yaw, 5.0 * dt);
                    br.w6.hat_t += dt;
                    if br.w6.hat_t >= HAT_PICK_S {
                        br.w6.hat_t = 0.0;
                        br.nav.clear();
                        ai.orders.push(six::Order::Wear(hat));
                    }
                }
            }
            Activity::Patrol if scene.is_some() => {
                let (si, i, r) = scene.unwrap();
                let left = (r.at - tf.translation).with_y(0.0);
                if left.length() > 0.5 {
                    mover.go(&mut tf, &mut k, &mut br.nav, r.at, 1.5, Gait::Walk);
                    br.gaze_yaw = k.body_yaw;
                } else {
                    // The last half metre is a shuffle, so that hands meet what they are meant to touch.
                    stop(&mut k);
                    tf.translation += left * (4.0 * dt).min(1.0);
                    k.body_yaw = turn(k.body_yaw, r.yaw, 2.5 * dt);
                    br.gaze_yaw = k.body_yaw;
                    ai.scenes[si].ready[i] |= left.length() < 0.1 && chal::off(k.body_yaw, r.yaw).abs() < 0.1;
                }
            }
            Activity::Patrol => {
                if br.patrol.len() >= 2 {
                    let n = br.patrol.len();
                    let at = (br.patrol_idx + n - 1) % n;
                    if br.wait > 0.0 {
                        br.wait -= dt;
                        stop(&mut k);
                        // Holding a post: face the threat side and scan it.
                        if let Some(&y) = br.stop_yaw.get(at) {
                            k.body_yaw = turn(k.body_yaw, y, 2.5 * dt);
                            br.gaze_yaw = k.body_yaw + 0.55 * (now * 0.5 + br.phase).sin();
                        } else {
                            br.gaze_yaw = k.body_yaw;
                        }
                    } else {
                        if mover.go(&mut tf, &mut k, &mut br.nav, br.patrol[br.patrol_idx], 1.6, Gait::Walk) {
                            let i = br.patrol_idx;
                            // "Arrived" at the end of a Partial path on another floor (under / over the post):
                            // that post is not walkable from here -> back to the authored stop.
                            if (tf.translation.y - br.patrol[i].y).abs() > 1.2 && br.spawn_patrol.get(i).is_some_and(|a| *a != br.patrol[i]) {
                                br.patrol[i] = br.spawn_patrol[i];
                                br.stop_cover[i] = false;
                                ai.posts_reverted += 1;
                            }
                            br.patrol_idx = (i + 1) % n;
                            br.wait = match br.stop_cover.get(i) {
                                Some(true) => tac::POST_WAIT,
                                Some(false) => tac::PASS_WAIT,
                                None => 1.5,
                            };
                        }
                        br.gaze_yaw = k.body_yaw;
                    }
                } else if tf.translation.with_y(0.0).distance(br.home.with_y(0.0)) > 0.6 || (tf.translation.y - br.home.y).abs() > 1.2 {
                    let arrived = mover.go(&mut tf, &mut k, &mut br.nav, br.home, 1.6, Gait::Walk);
                    // Partial path ended on another floor (e.g. under a tower-top post): revert to the authored spot.
                    if arrived && (tf.translation.y - br.home.y).abs() > 1.2 && br.home != br.spawn_pos {
                        br.home = br.spawn_pos;
                        br.home_yaw = br.spawn_yaw;
                        ai.posts_reverted += 1;
                    }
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
                br.gaze_yaw = if rows.d2 { face(tf.translation, threat) } else { k.body_yaw };
            }
            Activity::Challenge => {
                stop(&mut k);
                let to = face(tf.translation, threat);
                k.body_yaw = turn(k.body_yaw, to, rr.track_deg_s.to_radians() * dt);
                br.gaze_yaw = to;
            }
            Activity::Flank => {
                let round = threat::exit_point(threat, &ai.snaps.iter().filter(|o| ai.budget.may_hit(o.id)).map(|o| o.pos).collect::<Vec<_>>());
                let goal = *br.flee_to.get_or_insert(round);
                if goal.distance(round) > 8.0 {
                    br.flee_to = Some(round);
                }
                exposed = mover.go(&mut tf, &mut k, &mut br.nav, goal, 3.4, Gait::Run) || br.nav.stuck > 1.2;
                br.gaze_yaw = k.body_yaw;
                if exposed {
                    // There: down on one knee, gun on the way he will come.
                    stop(&mut k);
                    want_stance = Stance::Crouch;
                    k.body_yaw = turn(k.body_yaw, face(tf.translation, threat), 6.0 * dt);
                    br.gaze_yaw = face(tf.translation, threat);
                }
            }
            Activity::Follow => {
                let (fp, fd) = friend.unwrap_or((tf.translation, 0.0));
                if fd > FOLLOW_GAP_M {
                    mover.go(&mut tf, &mut k, &mut br.nav, fp, 3.2, Gait::Run);
                    br.gaze_yaw = k.body_yaw;
                } else {
                    stop(&mut k);
                    k.body_yaw = turn(k.body_yaw, face(tf.translation, threat), 3.0 * dt);
                    br.gaze_yaw = k.body_yaw;
                }
            }
            Activity::CheckBody => {
                use co_ai::body::Step;
                if let Some(mut c) = br.w6.check.take() {
                    let asleep = ai.snaps.iter().any(|x| x.id == c.id && x.alive && x.cond == CondKind::Asleep);
                    let mut step = c.step(tf.translation, asleep, dt);
                    if step == Step::Walk {
                        mover.go(&mut tf, &mut k, &mut br.nav, c.pos, co_ai::body::BODY_APPROACH_V, Gait::Walk);
                        br.gaze_yaw = face(tf.translation, c.pos);
                        if br.nav.stuck > 2.5 {
                            // No way there: he has seen enough.
                            step = Step::Dead;
                        }
                    } else {
                        stop(&mut k);
                        want_stance = Stance::Crouch;
                        k.body_yaw = turn(k.body_yaw, face(tf.translation, c.pos), 5.0 * dt);
                        br.gaze_yaw = k.body_yaw;
                    }
                    match step {
                        Step::Dead | Step::Woken => {
                            ai.bodies_checked += 1;
                            ai.claims.retain(|x| x.1 != me.0);
                            br.shouted = true;
                            events.send(SimEvent(GameEvent::Noise { pos: eye, loudness: chal::HALT_LOUD, kind: NoiseKind::Voice, source: me }));
                            // No drawn word: "HALT!" is wrong here and `CueId` has no other call yet.
                            if step == Step::Dead {
                                br.w6.know = Some(c.pos);
                                ai.shout_next = Some(tf.translation);
                            } else {
                                br.corpses_seen.retain(|i| *i != c.id);
                                ai.woken.push(c.id);
                                ai.orders.push(six::Order::Cond(EntityId(c.id), CondKind::Fine, 0.0));
                            }
                        }
                        _ => br.w6.check = Some(c),
                    }
                }
                exposed = false;
            }
            Activity::Disarmed => {
                use co_ai::disarm::{self as da, Plan};
            // N1: he runs to where he thinks the agent is; his fist still needs the real one.
            let (agent_at, ppos) = (ppos, if ai.hunt.n1 && !sees { threat } else { ppos });
                exposed = false;
                stop(&mut k);
                br.gaze_yaw = face(tf.translation, threat);
                if let Some(mut d) = br.w6.dis.take() {
                    match d.plan {
                        Some(Plan::Backup) => {
                            d.work += dt;
                            if d.work >= da::BACKUP_DRAW_S && d.work - dt < da::BACKUP_DRAW_S {
                                ai.orders.push(six::Order::Arm(me, None));
                            }
                        }
                        Some(Plan::Rearm(_)) => match ai.guns.iter().find(|g| Some(g.e) == d.gun).map(|g| g.pos) {
                            // Gone: think again.
                            None => (d.plan, d.gun, d.replan) = (None, None, 0.0),
                            Some(g) => {
                                let floor = g.with_y(tf.translation.y);
                                br.gaze_yaw = face(tf.translation, g);
                                k.body_yaw = turn(k.body_yaw, br.gaze_yaw, 6.0 * dt);
                                if d.work < da::REARM_TELL_S {
                                    // He LOOKS at it first: the player's moment.
                                    d.work += dt;
                                } else if floor.distance(tf.translation) > 0.75 && d.work < da::REARM_TELL_S + 0.05 {
                                    mover.go(&mut tf, &mut k, &mut br.nav, floor, da::RUN_V, Gait::Run);
                                    if br.nav.stuck > 1.5 {
                                        (d.plan, d.gun, d.replan) = (Some(Plan::Flee), None, 3.0);
                                    }
                                } else {
                                    want_stance = Stance::Crouch;
                                    d.work += dt;
                                    if d.work >= da::REARM_TELL_S + da::PICK_S {
                                        ai.orders.push(six::Order::Arm(me, d.gun));
                                    }
                                }
                            }
                        },
                        Some(Plan::Melee) => {
                            let to = ppos - tf.translation;
                            let eye_l = to.length();
                            let open = palive && to.y.abs() < 0.8 && solids.raycast(&Ray::new(tf.translation + Vec3::Y * 1.2, to.normalize_or(Vec3::Y)), (eye_l - 0.2).max(0.0)).is_none();
                            match d.blow.step(dt, to.with_y(0.0).length(), open) {
                                da::Fist::Run => {
                                    mover.go(&mut tf, &mut k, &mut br.nav, ppos, da::RUN_V, Gait::Run);
                                }
                                // The hands are out: a stagger, a few points of health, never the last ones.
                                da::Fist::Land { hit } => {
                                    ai.blows += 1;
                                    if let (true, Some((pa, .., php, _))) = (hit && (!ai.hunt.n1 || agent_at.distance(tf.translation) < 2.0), player) {
                                        ai.blows_hit += 1;
                                        let dir = to.with_y(0.0).normalize_or(Vec3::NEG_Z);
                                        events.send(SimEvent(GameEvent::BodyHit { victim: pa.id, shooter: me, part: co_core::BodyPart::Chest, pos: ppos + Vec3::Y * 1.3 - dir * 0.15, dir, damage: da::blow_hp(php.hp), energy_j: da::BLOW_J, projectile: None }));
                                        ai.orders.push(six::Order::Cond(pa.id, CondKind::Stunned, da::BLOW_STAGGER_S));
                                    }
                                }
                                da::Fist::Swing => k.body_yaw = turn(k.body_yaw, br.gaze_yaw, 6.0 * dt),
                            }
                        }
                        Some(Plan::Ally) => match friend {
                            Some((p, d)) if d > 3.0 => {
                                mover.go(&mut tf, &mut k, &mut br.nav, p, da::RUN_V, Gait::Run);
                            }
                            _ => want_stance = Stance::Crouch,
                        },
                        Some(Plan::Flee) if d.released.is_some() => want_stance = Stance::Crouch,
                        _ => {}
                    }
                    br.w6.dis = Some(d);
                }
            }
            Activity::Investigate => {
                if mover.go(&mut tf, &mut k, &mut br.nav, threat, 2.2, Gait::Walk) || tf.translation.distance(threat.with_y(tf.translation.y)) < 1.2 {
                    br.reached_last_known = true;
                    beh::fill_search_points(threat, 77 + br.index as u64 + (now as u64), if rows.d3 { rr.search_n } else { 4 }, &mut br.search);
                    br.search_idx = 0;
                }
                br.gaze_yaw = k.body_yaw;
            }
            Activity::Search => {
                if br.search.is_empty() {
                    beh::fill_search_points(threat, 91 + br.index as u64, if rows.d3 { rr.search_n } else { 4 }, &mut br.search);
                }
                let tgt = br.search[br.search_idx % br.search.len()];
                if br.wait > 0.0 {
                    br.wait -= dt;
                    stop(&mut k);
                    if br.w6.look_back {
                        // D3: a man who was taught to look behind him (the turn is over in time to walk on).
                        k.body_yaw += std::f32::consts::PI / SEARCH_STOP_S * dt;
                    }
                } else if mover.go(&mut tf, &mut k, &mut br.nav, tgt, 2.0, Gait::Walk) {
                    br.search_idx += 1;
                    br.wait = SEARCH_STOP_S;
                    br.w6.look_back = rows.d3 && br.rng.f32() < rr.look_behind_p;
                }
                br.gaze_yaw = k.body_yaw + 0.9 * (now * 1.3 + br.phase).sin();
            }
            Activity::RaiseAlarm => {
                if let Some((ap, aid)) = my_alarm {
                    let arrived = mover.go(&mut tf, &mut k, &mut br.nav, ap, if rows.d3 { rr.alarm_speed } else { 4.2 }, Gait::Run);
                    if (arrived || tf.translation.with_y(0.0).distance(ap.with_y(0.0)) < 1.6) && !ai.alarm_raised {
                        ai.alarm_raised = true;
                        ai.alarm_raised_at = Some(now);
                        ai.alarm_at = Some(ap);
                        ai.alarm_events += 1;
                        events.send(SimEvent(GameEvent::AlarmRaised { by: me, pos: ap, interactive: aid }));
                        events.send(SimEvent(GameEvent::Noise { pos: ap, loudness: 1.3, kind: NoiseKind::Voice, source: me }));
                    }
                }
                br.gaze_yaw = k.body_yaw;
            }
            Activity::TakeCover => {
                if let Some(c) = br.cover {
                    mover.go(&mut tf, &mut k, &mut br.nav, c.pos, 4.2, Gait::Run);
                }
                br.gaze_yaw = face(tf.translation, threat);
                // H8: no running-and-gunning in the open on the way to cover (J30 M8_J5: mid-stride in the open).
                exposed = ai.h8_off;
                if m.state == Alert::Combat && m.seeing {
                    ai.hold_running += 1;
                    // A cover run that has not ended after 4 s while the target is in sight: give it up and fight
                    // from here, crouched (Engage); no new cover search for 3 s.
                    br.cover_run += dt;
                    if !ai.h8_off && br.cover_run > COVER_RUN_MAX_S {
                        br.cover = None;
                        br.cover_age = -2.0;
                        br.cover_run = 0.0;
                        ai.cover_runs_dropped += 1;
                    }
                }
            }
            Activity::Peek => {
                let c = br.cover.expect("peek implies cover");
                exposed = beh::peek_exposed(now, br.phase) && !(supp > beh::HIDE_SUPPRESSION);
                let spot = if exposed { c.peek } else { c.pos };
                if spot.distance(tf.translation) > 0.3 {
                    mover.go(&mut tf, &mut k, &mut br.nav, spot, 2.4, Gait::Walk);
                } else {
                    stop(&mut k);
                }
                // Low cover (desk / sandbags, H8): fight crouched over it, head + shoulders showing; else stand to peek.
                // H8: exposed here for 3 s without ever seeing the target = a blind cover: leave it (avoided for 10 s).
                let no_shot = !m.seeing || br.shot_blocked > 0.4;
                br.blind_peek = if exposed && no_shot { br.blind_peek + dt } else { 0.0 };
                if !ai.h8_off && br.blind_peek > BLIND_PEEK_S {
                    br.avoid = Some((c.pos, now + 10.0));
                    br.cover = None;
                    br.cover_age = 1.1;
                    br.blind_peek = 0.0;
                    ai.blind_covers += 1;
                }
                // A crouched eye that has not seen the target for 0.6 s while exposed stands up to look over (for the rest of
                // this exposed phase).
                br.low_blind = if exposed && c.low && (no_shot || br.low_blind > 0.6) { br.low_blind + dt } else { 0.0 };
                want_stance = if exposed && (!c.low || br.low_blind > 0.6) { Stance::Stand } else { Stance::Crouch };
                // Threat beyond what this weapon can fight at (pistol at 40 m): after 3 s leave the cover and close in.
                if m.seeing && tf.translation.distance(threat) > br.band.max {
                    br.out_band += dt;
                    if br.out_band > 3.0 {
                        br.cover = None;
                        br.cover_age = -3.0;
                        br.out_band = 0.0;
                    }
                } else {
                    br.out_band = 0.0;
                }
                k.body_yaw = turn(k.body_yaw, face(tf.translation, threat), 6.0 * dt);
                br.gaze_yaw = k.body_yaw;
            }
            Activity::Hide => {
                if let Some(c) = br.cover {
                    if c.pos.distance(tf.translation) > 0.3 {
                        mover.go(&mut tf, &mut k, &mut br.nav, c.pos, 4.2, Gait::Run);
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
                if mover.go(&mut tf, &mut k, &mut br.nav, tgt, 5.5, Gait::Sprint) || br.nav.stuck > 1.2 {
                    // Next leg: away from the threat, rotated a little each time so dead ends are left.
                    let rot = Quat::from_rotation_y(br.rng.range(-0.9, 0.9));
                    br.flee_to = Some(tf.translation + rot * away * 18.0);
                }
                br.gaze_yaw = k.body_yaw;
                exposed = false;
            }
            Activity::Engage => {
                let chase = br.role == Role::Dog;
                let d = tf.translation.distance(threat);
                // Close to the weapon's band: search toward the threat unseen, advance while it is out of range.
                let advance = if chase { d > 1.5 } else { (!m.seeing && d > br.band.ideal.min(12.0)) || d > br.band.max * 0.9 };
                if advance {
                    let (sp, g) = if chase { (5.0, Gait::Run) } else { (2.4, Gait::Walk) };
                    mover.go(&mut tf, &mut k, &mut br.nav, threat, sp, g);
                } else {
                    stop(&mut k);
                    k.body_yaw = turn(k.body_yaw, face(tf.translation, threat), 6.0 * dt);
                    // H8: no cover in reach -> kneel to fire (smaller, trained read) instead of standing in the open.
                    if !chase && !ai.h8_off {
                        want_stance = Stance::Crouch;
                    }
                }
                br.gaze_yaw = face(tf.translation, threat);
            }
        }
        }
        if act == Activity::Patrol && scene.is_none() {
            br.gaze_yaw += ai.hunt.doubt_turn(me.0);
        }
        if k.stance != want_stance {
            k.stance = want_stance;
        }
        if k.stance == Stance::Crouch && k.gait != Gait::Idle {
            k.gait = Gait::Sneak;
        }
        tf.rotation = Quat::from_rotation_y(k.body_yaw);
        if rows.d2 {
            // Eyes and gun (ANIM-1): the eyes feed the senses, the gun feeds `aim`; both have a top speed.
            let running = matches!(k.gait, Gait::Run | Gait::Sprint);
            let up = armed && br.down <= 0.0 && !running && (act == Activity::Challenge || (m.state == Alert::Combat && exposed && !matches!(act, Activity::RaiseAlarm | Activity::Flee | Activity::Hide)));
            let raising = br.w6.chal.active();
            aim.ads = if raising { br.w6.chal.ready.max(aim.ads) } else if up { (aim.ads + dt / rr.raise_s).min(1.0) } else { (aim.ads - dt / LOWER_S).max(0.0) };
            let gun_to = if up { face(tf.translation, threat) } else { br.gaze_yaw };
            let (g, z) = chal::eyes_and_gun(gaze0, muzzle0, br.gaze_yaw, gun_to, up, br.w6.rank, dt);
            (br.gaze_yaw, br.w6.muzzle_yaw) = (g, z);
            if dt > 1e-4 {
                ai.gaze_rate_max = ai.gaze_rate_max.max(chal::off(gaze0, g).abs().to_degrees() / dt);
                if up {
                    ai.muzzle_rate_max = ai.muzzle_rate_max.max(chal::off(muzzle0, z).abs().to_degrees() / dt);
                }
            }
            aim.yaw = z;
            let chest = if m.seeing { pchest } else { threat + Vec3::Y * 1.2 };
            let to = chest - (tf.translation + Vec3::Y * (map_stance(k.stance).eye_height() - 0.2));
            let pitch = if up { to.y.atan2(to.with_y(0.0).length()).clamp(-1.2, 1.2) } else { 0.0 };
            aim.pitch = chal::turn(aim.pitch, pitch, rr.track_deg_s.to_radians() * dt);
        } else {
            aim.yaw = br.gaze_yaw;
            br.w6.muzzle_yaw = br.gaze_yaw;
        }

        // Idle / combat bookkeeping (F12 metrics): standing still, or in Combat, within 1.5 m of cover?
        let still = k.velocity.with_y(0.0).length() < 0.1;
        if (still || m.state == Alert::Combat) && tf.translation.distance_squared(br.idle_probe) > 0.0625 {
            br.idle_probe = tf.translation;
            br.idle_near = tac::near_cover(tf.translation, &ai.solids);
        }
        if m.state == Alert::Combat && br.role.armed() {
            ai.combat_s += dt as f64;
            if br.idle_near {
                ai.combat_cover_s += dt as f64;
            }
        }
        if still {
            ai.idle_s += dt as f64;
            if br.idle_near {
                ai.idle_cover_s += dt as f64;
            }
            if m.state == Alert::Unaware {
                ai.idle_unaware_s += dt as f64;
                if br.idle_near {
                    ai.idle_unaware_cover_s += dt as f64;
                }
            }
        }

        // Callout once on entering Combat.
        if m.state == Alert::Combat && prev_state != Alert::Combat && !br.shouted {
            br.shouted = true;
            events.send(SimEvent(GameEvent::Noise { pos: eye, loudness: 0.55, kind: NoiseKind::Voice, source: me }));
        }

        // Fire: armed, Combat, seeing for >= reaction time, exposed, clear line from the muzzle.
        br.cooldown -= dt;
        if br.reload_left > 0.0 {
            br.reload_left -= dt;
            if br.reload_left <= 0.0 {
                br.mag = br.weapon.mag;
            }
        }
        // H8: is this bot on the player's screen (in frame, off the HUD cards, clear line from the camera)?
        // Only bots that can matter (armed, in Combat or alerted and seeing) are tested; <= 3 rays each.
        let was_view = br.view;
        br.onscreen = false;
        if let (Some(v), true) = (view.as_ref(), br.role.armed() && (m.state == Alert::Combat || br.w6.chal.active() || (m.state >= Alert::Alerted && m.seeing))) {
            let tv0 = std::time::Instant::now();
            let bp = sn::body_points(tf.translation, map_stance(k.stance));
            br.onscreen = fair::bot_on_screen(v, bp[0], bp[1], &occ);
            ai.view_us += tv0.elapsed().as_secs_f64() * 1e6;
            if br.onscreen {
                ai.onscreen_n += 1;
                let d = tf.translation.distance(ppos);
                if ai.onscreen_near_m == 0.0 || d < ai.onscreen_near_m {
                    ai.onscreen_near_m = d;
                }
            }
        }
        br.view.step(br.onscreen, dt);
        // Rounds of mine that hit the player this frame: was I in shot (and for long enough)?
        for sh in &ai.player_hits {
            if *sh == me {
                ai.player_hit_n += 1;
                if !(was_view.t > 0.0 || br.onscreen) {
                    ai.dmg_offscreen += 1;
                }
                if !was_view.fair() {
                    ai.dmg_unfair += 1;
                }
            }
        }
        // The challenge was his reaction time; without one, a recruit freezes first (first burst of a contact only).
        let react = if br.w6.paid { 0.0 } else { br.reaction.max(beh::MIN_REACTION) + if rows.d3 && br.contact_bursts == 0 { rr.freeze_s } else { 0.0 } };
        let mut can_fire = sk.fires && br.w6.dis.is_none() && palive && m.state == Alert::Combat && m.seeing && m.seen_time >= react && exposed && br.cooldown <= 0.0 && br.reload_left <= 0.0;
        // Hit flinch / stagger (MOTION3's balance) holds fire; beyond the weapon's band the bot does not fire.
        if can_fire && (br.flinch > 0.0 || k.balance <= FIRE_BALANCE) {
            can_fire = false;
            ai.flinch_holds += 1;
        }
        if can_fire && eye.distance(pchest) > br.band.max {
            can_fire = false;
            ai.out_of_band_holds += 1;
        }
        if can_fire && ai.smoke.transmission(eye, pchest, now) < 0.5 {
            can_fire = false;
        }
        if can_fire && rows.d2 && chal::off(br.w6.muzzle_yaw, face(tf.translation, pchest)).abs() > chal::FIRE_ALIGN_DEG.to_radians() {
            can_fire = false;
            ai.align_holds += 1;
        }
        if can_fire && ai.snaps.iter().any(|o| o.cond == CondKind::Held && on_the_line(eye, pchest, o.pos)) {
            // A comrade is in front of the agent.
            can_fire = false;
            ai.hostage_holds += 1;
        }
        if can_fire && ai.dogs.iter().any(|o| dog_on_the_line(eye, pchest, *o)) {
            can_fire = false;
            ai.dog_holds += 1;
        }
        if can_fire {
            let fwd = sn::yaw_forward(k.body_yaw);
            let right = Vec3::new(-fwd.z, 0.0, fwd.x);
            let muzzle = tf.translation + Vec3::Y * (stance.eye_height() - 0.2) + fwd * 0.55 + right * 0.2;
            let clear = co_ai::visual_transmission(&occ, muzzle, pchest) >= 0.5 && co_ai::visual_transmission(&occ, eye, pchest) >= 0.5;
            br.shot_blocked = if clear { 0.0 } else { br.shot_blocked + dt };
            if clear {
                let dist = muzzle.distance(pchest);
                let settle = 1.0 - (-1.5 * m.seen_time).exp();
                // Darkness makes the sight picture worse: x1 in full light .. x2.2 in the dark.
                let dark = 1.0 + 1.2 * (1.0 - tv_light.clamp(0.0, 1.0));
                let spread = (co_combat::bot_spread(sk.aim, settle, dist, pspeed) + 6.0 * supp.clamp(0.0, 1.0)) * dark;
                // Fair-fire (H8): a bot the player has not had in shot for FAIR_VIEW_S only suppresses the known
                // position (deliberate misses); `CO_AI_H8=0` = V3 rule (aimed fire from anywhere).
                let fair_ok = (ai.h8_off || (br.onscreen && br.view.fair())) && (!rows.d3 || ai.budget.may_hit(me.0));
                let wild = br.w6.wild;
                let pick = if wild && ai.spawn_ctx.is_some_and(|c| c.mission == 5) {
                    // 1972, the wall: one round into the air.
                    skill::AimPick { point: muzzle + fwd + Vec3::Y * 2.0, warning: true, spread_mult: 0.35 }
                } else if wild {
                    skill::aim_point(Role::Guard, 0, 0.0, pchest, phead, right, &mut br.rng)
                } else if fair_ok { skill::aim_point(br.role, br.contact_bursts, m.seen_time, pchest, phead, right, &mut br.rng) } else { fair::suppress_point(pchest, right, &mut br.rng) };
                if !fair_ok && !wild {
                    ai.fire_supp += 1;
                } else if !pick.warning {
                    ai.fire_aimed += 1;
                    if let Some(t) = br.w6.halt_age.take() {
                        ai.chal_to_fire = (t, ai.chal_to_fire.1 + t as f64, ai.chal_to_fire.2 + 1);
                    }
                    if !br.onscreen {
                        ai.fire_offscreen += 1;
                    }
                }
                // Fired from cover: a cover solid (>= desk height) within 1.2 m in front of or beside the shooter.
                if tac::fighting_from_cover(tf.translation, pchest, &ai.solids) {
                    ai.fire_cover += 1;
                }
                let dir = beh::aim_dir(muzzle, pick.point, spread * pick.spread_mult, &mut br.rng);
                let dir = skill::keep_off_body(muzzle, dir, &pick, pchest, phead, 0.6);
                if !rows.d2 {
                    aim.pitch = dir.y.asin();
                }
                events.send(SimEvent(GameEvent::ShotFired { shooter: me, origin: muzzle, dir, caliber: br.weapon.caliber, suppressed: false }));
                events.send(SimEvent(GameEvent::Noise { pos: muzzle, loudness: br.weapon.caliber.props().loudness, kind: NoiseKind::Gunshot, source: me }));
                ai.shots_fired += 1;
                let fd = &mut ai.fire_dist[br.class as usize];
                fd.0 += dist as f64;
                fd.1 += 1;
                if pick.warning {
                    ai.warning_shots += 1;
                }
                br.mag = br.mag.saturating_sub(1);
                br.burst_left = br.burst_left.saturating_sub(1);
                br.cooldown = 60.0 / br.weapon.rpm;
                if wild {
                    br.w6.wild = false;
                    br.burst_left = br.weapon.burst;
                    br.cooldown = chal::CHAL_WARN_TO_AIM_S;
                    br.contact_bursts = 1;
                }
                if br.burst_left == 0 {
                    br.burst_left = br.weapon.burst;
                    br.cooldown += br.weapon.burst_pause;
                    br.contact_bursts += 1;
                    br.w6.cover_bursts += 1;
                    if let (true, Some(c)) = (rows.d3 && rr.cover_move_bursts > 0 && at_cover && br.w6.cover_bursts >= rr.cover_move_bursts, br.cover) {
                        // A veteran never fires a third burst from the same place.
                        br.avoid = Some((c.pos, now + 6.0));
                        br.cover = None;
                        br.cover_age = 1.1;
                        br.w6.cover_bursts = 0;
                    }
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
    ai.shadow_us += shadows.us;
    navr.plans += mover.plans;
    navr.plans_frame = mover.plans;
    navr.plan_us = mover.plan_us;
    ai.perception_us = t0.elapsed().as_secs_f64() * 1e6;
}

/// D1 geometry, 10 Hz: the agent's shadows (what guards may notice and, as `CastShadow`, what the page draws) and in turn the
/// shadow of one of the two guards nearest to him (STEALTH-8: theirs warn him).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn cast_shadows(
    mut commands: Commands,
    time: Res<Time>,
    solids: Res<WorldSolids>,
    wl: Option<Res<WorldLights>>,
    env: Option<Res<Environment>>,
    ai: Res<AiWorld>,
    mut rt: ResMut<ShadowRt>,
    player: Query<(Entity, &Transform, &Kinematics, &Health, Option<&HitboxSet>), (With<Player>, Without<Bot>)>,
    guards: Query<(Entity, &Transform, &Health, Option<&HitboxSet>, Has<CastShadow>), (With<Bot>, Without<Player>)>,
) {
    rt.us = 0.0;
    let dt = time.delta_secs();
    rt.age += dt;
    rt.due -= dt;
    let (Some(wl), true) = (wl, ai.rows.d1) else { return };
    if rt.due > 0.0 {
        return;
    }
    let t0 = std::time::Instant::now();
    rt.due = 1.0 / shd::SHADOW_GEOM_HZ;
    let age = std::mem::take(&mut rt.age);
    let Ok((pe, ptf, k, hp, hb)) = player.single() else { return };
    let occ = Occ(&solids);
    let land = |r: &Ray, max: f32| {
        let s = solids.raycast(r, max).map(|(_, h)| h.t_enter);
        let g = solids.ground_ray(r, max).map(|(_, h)| h.t_enter);
        s.into_iter().chain(g).min_by(f32::total_cmp)
    };
    let hard = env.as_ref().map_or(1.0, |e| {
        use co_world::Weather as W;
        let w = match e.weather {
            W::Clear => 1.0,
            W::Overcast | W::Snow => 0.35,
            W::Rain => 0.30,
            W::Storm => 0.20,
            W::Fog => 0.15,
        };
        shd::sun_hardness(w, e.cloud_cover)
    });
    let drawn: Vec<bool> = wl.lights.iter().map(|l| l.draws_shadow != LampShadow::None).collect();
    let lit = shd::Lit { lamps: &ai.lights, drawn: &drawn, sky: ai.sky, to_sun: -wl.sun_dir, sun_hard: hard };
    if lit.lamps.len() != drawn.len() || wl.sun_dir == Vec3::ZERO {
        rt.casts.clear();
        return;
    }
    let part = |hb: Option<&HitboxSet>, p, far: bool| cap_point(hb, p, far);
    let probes = |tf: &Transform, hb: Option<&HitboxSet>, st: sn::Stance| {
        use co_core::BodyPart as P;
        let b = sn::body_points(tf.translation, st);
        [part(hb, P::Head, true).unwrap_or(b[0]), part(hb, P::Chest, false).unwrap_or(b[1]), part(hb, P::Hips, false).unwrap_or(b[2]), tf.translation + Vec3::Y * 0.03]
    };
    // LIGHT draws the hit capsules from this source; the points are what a guard tests.
    let shape = |c: &shd::Cast| CastShadow { points: c.points.iter().flatten().copied().collect(), source: c.source, strength: c.contrast };
    let old = std::mem::take(&mut rt.casts);
    if hp.alive {
        let pr = probes(ptf, hb, map_stance(k.stance));
        let v = k.velocity.with_y(0.0).length();
        for s in lit.casters(pr[1], &occ).into_iter().flatten() {
            let prev = old.iter().find(|c| c.source == s).map(|c| (c, age));
            rt.casts.extend(shd::cast(&lit, s, &pr, v, prev, &occ, &land));
        }
    }
    let ink = |c: &&shd::Cast| c.source.is_some_and(|i| wl.lights[i].draws_shadow == LampShadow::Ink);
    match rt.casts.iter().find(ink).or(rt.casts.first()) {
        Some(c) => commands.entity(pe).insert(shape(c)),
        None => commands.entity(pe).insert(CastShadow::default()),
    };
    // One of the two nearest guards per round.
    let mut near: Vec<_> = guards.iter().filter(|g| g.2.alive).map(|g| (g.1.translation.distance(ptf.translation), g)).filter(|g| g.0 < shd::GUARD_SHADOW_M).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(shd::GUARD_SHADOW_N);
    for g in guards.iter().filter(|g| g.4 && !near.iter().any(|n| n.1 .0 == g.0)) {
        commands.entity(g.0).remove::<CastShadow>();
    }
    rt.turn += 1;
    if let Some((_, (e, tf, _, hb, _))) = near.get(rt.turn % shd::GUARD_SHADOW_N.min(near.len()).max(1)) {
        let pr = probes(tf, *hb, sn::Stance::Stand);
        let c = lit.casters(pr[1], &occ)[0].and_then(|s| shd::cast(&lit, s, &pr, 0.0, None, &occ, &land));
        commands.entity(*e).insert(c.map_or(CastShadow::default(), |c| shape(&c)));
    }
    rt.us = t0.elapsed().as_secs_f64() * 1e6;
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

const ACT_KEYS: [&str; Activity::COUNT] = ["ai_act_patrol", "ai_act_stare", "ai_act_investigate", "ai_act_search", "ai_act_alarm", "ai_act_cover", "ai_act_peek", "ai_act_hide", "ai_act_flee", "ai_act_engage", "ai_act_challenge", "ai_act_flank", "ai_act_follow", "ai_act_check_body", "ai_act_disarmed"];
const STATE_KEYS: [&str; 5] = ["ai_states_unaware", "ai_states_suspicious", "ai_states_searching", "ai_states_alerted", "ai_states_combat"];
const BOT_KEYS: [[&str; 11]; 12] = [
    ["ai_bot0_awareness", "ai_bot0_light", "ai_bot0_state", "ai_bot0_act", "ai_bot0_x", "ai_bot0_yaw", "ai_bot0_z", "ai_bot0_y", "ai_bot0_path", "ai_bot0_hear", "ai_bot0_cond"],
    ["ai_bot1_awareness", "ai_bot1_light", "ai_bot1_state", "ai_bot1_act", "ai_bot1_x", "ai_bot1_yaw", "ai_bot1_z", "ai_bot1_y", "ai_bot1_path", "ai_bot1_hear", "ai_bot1_cond"],
    ["ai_bot2_awareness", "ai_bot2_light", "ai_bot2_state", "ai_bot2_act", "ai_bot2_x", "ai_bot2_yaw", "ai_bot2_z", "ai_bot2_y", "ai_bot2_path", "ai_bot2_hear", "ai_bot2_cond"],
    ["ai_bot3_awareness", "ai_bot3_light", "ai_bot3_state", "ai_bot3_act", "ai_bot3_x", "ai_bot3_yaw", "ai_bot3_z", "ai_bot3_y", "ai_bot3_path", "ai_bot3_hear", "ai_bot3_cond"],
    ["ai_bot4_awareness", "ai_bot4_light", "ai_bot4_state", "ai_bot4_act", "ai_bot4_x", "ai_bot4_yaw", "ai_bot4_z", "ai_bot4_y", "ai_bot4_path", "ai_bot4_hear", "ai_bot4_cond"],
    ["ai_bot5_awareness", "ai_bot5_light", "ai_bot5_state", "ai_bot5_act", "ai_bot5_x", "ai_bot5_yaw", "ai_bot5_z", "ai_bot5_y", "ai_bot5_path", "ai_bot5_hear", "ai_bot5_cond"],
    ["ai_bot6_awareness", "ai_bot6_light", "ai_bot6_state", "ai_bot6_act", "ai_bot6_x", "ai_bot6_yaw", "ai_bot6_z", "ai_bot6_y", "ai_bot6_path", "ai_bot6_hear", "ai_bot6_cond"],
    ["ai_bot7_awareness", "ai_bot7_light", "ai_bot7_state", "ai_bot7_act", "ai_bot7_x", "ai_bot7_yaw", "ai_bot7_z", "ai_bot7_y", "ai_bot7_path", "ai_bot7_hear", "ai_bot7_cond"],
    ["ai_bot8_awareness", "ai_bot8_light", "ai_bot8_state", "ai_bot8_act", "ai_bot8_x", "ai_bot8_yaw", "ai_bot8_z", "ai_bot8_y", "ai_bot8_path", "ai_bot8_hear", "ai_bot8_cond"],
    ["ai_bot9_awareness", "ai_bot9_light", "ai_bot9_state", "ai_bot9_act", "ai_bot9_x", "ai_bot9_yaw", "ai_bot9_z", "ai_bot9_y", "ai_bot9_path", "ai_bot9_hear", "ai_bot9_cond"],
    ["ai_bot10_awareness", "ai_bot10_light", "ai_bot10_state", "ai_bot10_act", "ai_bot10_x", "ai_bot10_yaw", "ai_bot10_z", "ai_bot10_y", "ai_bot10_path", "ai_bot10_hear", "ai_bot10_cond"],
    ["ai_bot11_awareness", "ai_bot11_light", "ai_bot11_state", "ai_bot11_act", "ai_bot11_x", "ai_bot11_yaw", "ai_bot11_z", "ai_bot11_y", "ai_bot11_path", "ai_bot11_hear", "ai_bot11_cond"],
];

/// Set a counter without allocating when the key already exists.
fn tset(tel: &mut Telemetry, k: &str, v: f64) {
    if let Some(x) = tel.counters.get_mut(k) {
        *x = v;
    } else {
        tel.set(k, v);
    }
}

/// Per-bot keys (first 12 bots): awareness, light, state (0 unaware..4 combat, -1 dead),
/// activity index (ACT_KEYS order), x, body yaw, z, y, remaining path waypoints, hearing strength.
#[allow(clippy::type_complexity)]
fn ai_telemetry(ai: Res<AiWorld>, nav: Res<NavRes>, mut tel: ResMut<Telemetry>, mut keys6: Local<Vec<[String; 7]>>, bots: Query<(&Awareness, &Brain, &Health, &StealthSignature, &Transform, &Kinematics, Option<&ConditionC>, &AimState)>, player: Query<&StealthSignature, With<Player>>) {
    let mut counts = [0u32; 5];
    let mut max_aw: f32 = 0.0;
    let mut with_path = 0;
    if keys6.is_empty() {
        *keys6 = (0..BOT_KEYS.len()).map(|i| ["rank", "chal", "ads", "muzzle", "gaze", "sees_shadow", "lkx"].map(|k| format!("ai_bot{i}_{k}"))).collect();
    }
    for (aw, br, hp, sig, tf, k, cond, aim) in &bots {
        if br.index < BOT_KEYS.len() {
            let w = &br.w6;
            let v = [w.rank as usize as f64, w.chal.phase as usize as f64, aim.ads as f64, w.muzzle_yaw as f64, br.gaze_yaw as f64, w.shadow.0 as f64, aw.last_known.map_or(999.0, |p| p.x as f64)];
            for (k, v) in keys6[br.index].iter().zip(v) {
                tset(&mut tel, k, v);
            }
            let key = &BOT_KEYS[br.index];
            tset(&mut tel, key[0], aw.level as f64);
            tset(&mut tel, key[1], sig.light_level as f64);
            tset(&mut tel, key[2], if hp.alive { br.mind.state.idx() as f64 } else { -1.0 });
            tset(&mut tel, key[3], br.activity as usize as f64);
            tset(&mut tel, key[4], tf.translation.x as f64);
            tset(&mut tel, key[5], k.body_yaw as f64);
            tset(&mut tel, key[6], tf.translation.z as f64);
            tset(&mut tel, key[7], tf.translation.y as f64);
            tset(&mut tel, key[8], br.nav.remaining().len() as f64);
            tset(&mut tel, key[9], br.heard as f64);
            tset(&mut tel, key[10], cond.map_or(0, |c| c.kind as usize) as f64);
        }
        if !hp.alive {
            continue;
        }
        if !br.nav.remaining().is_empty() {
            with_path += 1;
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
    tset(&mut tel, "ai_warning_shots", ai.warning_shots as f64);
    tset(&mut tel, "ai_alarm_raised", if ai.alarm_raised { 1.0 } else { 0.0 });
    tset(&mut tel, "ai_alarm_events", ai.alarm_events as f64);
    tset(&mut tel, "ai_alarm_runs", ai.alarm_runs as f64);
    tset(&mut tel, "ai_sleepers_found", ai.sleepers_found as f64);
    let (last, sum, n) = ai.chal_to_fire;
    for (k, v) in [
        ("ai_challenges", ai.challenges as f64),
        ("ai_challenge_n", ai.chal_n as f64),
        ("ai_challenge_escaped", ai.chal_escaped as f64),
        ("ai_challenge_skipped", ai.chal_skipped as f64),
        ("ai_challenge_to_fire_s", last as f64),
        ("ai_challenge_to_fire_mean_s", if n > 0 { sum / n as f64 } else { 0.0 }),
        ("ai_align_holds", ai.align_holds as f64),
        ("ai_disarms", ai.disarms as f64),
        ("ai_rearms", ai.rearms as f64),
        ("ai_surrenders", ai.surrenders as f64),
        ("ai_released", ai.released as f64),
        ("ai_leaf_clumps", ai.foliage.0.len() as f64),
        ("ai_leaf_denied", ai.leaf_denied as f64),
        ("ai_dog_holds", ai.dog_holds as f64),
        ("ai_blows", ai.blows as f64),
        ("ai_blows_hit", ai.blows_hit as f64),
        ("ai_bodies_checked", ai.bodies_checked as f64),
        ("ai_trouble_seen", ai.trouble_seen as f64),
        ("ai_scene_rounds", ai.scene_rounds as f64),
        ("ai_hats_fetched", ai.hats_fetched as f64),
        ("ai_hostage_holds", ai.hostage_holds as f64),
        ("ai_cause_shadow", ai.shadow_causes as f64),
        ("ai_sight_peak", ai.sight_peak as f64),
        ("ai_shadow_first_s", ai.shadow_first.map_or(-1.0, |x| x.0 as f64)),
        ("ai_shadow_first_sight_peak", ai.shadow_first.map_or(99.0, |x| x.1 as f64)),
        // 1 while a guard notices the agent's shadow (LIGHT-12: draw its edge crisper then).
        ("ai_shadow_noticed", f64::from(u8::from(ai.shadow_seen_age < 0.2))),
        ("ai_shadow_us", ai.shadow_us),
        ("ai_gaze_rate_max", ai.gaze_rate_max as f64),
        ("ai_muzzle_rate_max", ai.muzzle_rate_max as f64),
        ("threat_shooters", ai.budget.shooters() as f64),
        ("threat_runners", f64::from(u8::from(ai.alarm_runner.is_some()))),
        ("threat_flankers", f64::from(u8::from(ai.budget.flanker.is_some()))),
    ] {
        tset(&mut tel, k, v);
    }
    tset(&mut tel, "ai_cracks_near", ai.cracks_near as f64);
    tset(&mut tel, "ai_footsteps_heard", ai.footsteps_heard as f64);
    tset(&mut tel, "ai_player_step_loud", ai.player_step_loud as f64);
    tset(&mut tel, "ai_perception_us", ai.perception_us);
    let pct = |a: f64, b: f64| if b > 0.0 { 100.0 * a / b } else { 0.0 };
    tset(&mut tel, "ai_idle_s", ai.idle_s);
    tset(&mut tel, "ai_idle_cover_pct", pct(ai.idle_cover_s, ai.idle_s));
    tset(&mut tel, "ai_idle_unaware_s", ai.idle_unaware_s);
    tset(&mut tel, "ai_idle_unaware_cover_pct", pct(ai.idle_unaware_cover_s, ai.idle_unaware_s));
    tset(&mut tel, "ai_posts_assigned", ai.posts_assigned as f64);
    tset(&mut tel, "ai_posts_cover", ai.posts_cover as f64);
    tset(&mut tel, "ai_posts_protected", ai.posts_protected as f64);
    tset(&mut tel, "ai_posts_us", ai.posts_us);
    tset(&mut tel, "ai_smoke_events", ai.smoke_events as f64);
    tset(&mut tel, "ai_smoke_clouds", ai.smoke.clouds.len() as f64);
    tset(&mut tel, "ai_smoke_denied", ai.smoke_denied as f64);
    tset(&mut tel, "ai_smoke_seen_through", ai.smoke_seen_through as f64);
    tset(&mut tel, "ai_flinches", ai.flinches as f64);
    tset(&mut tel, "ai_out_of_band_holds", ai.out_of_band_holds as f64);
    tset(&mut tel, "ai_flinch_holds", ai.flinch_holds as f64);
    tset(&mut tel, "ai_posts_reverted", ai.posts_reverted as f64);
    tset(&mut tel, "ai_combat_s", ai.combat_s);
    tset(&mut tel, "ai_combat_cover_pct", pct(ai.combat_cover_s, ai.combat_s));
    tset(&mut tel, "ai_sight_max", ai.sight_max as f64);
    tset(&mut tel, "ai_fire_aimed", ai.fire_aimed as f64);
    tset(&mut tel, "ai_fire_supp", ai.fire_supp as f64);
    tset(&mut tel, "ai_fire_offscreen", ai.fire_offscreen as f64);
    tset(&mut tel, "ai_fire_cover_pct", pct(ai.fire_cover as f64, ai.shots_fired as f64));
    tset(&mut tel, "ai_player_hits", ai.player_hit_n as f64);
    tset(&mut tel, "ai_dmg_offscreen", ai.dmg_offscreen as f64);
    tset(&mut tel, "ai_dmg_unfair", ai.dmg_unfair as f64);
    tset(&mut tel, "ai_onscreen_n", ai.onscreen_n as f64);
    tset(&mut tel, "ai_onscreen_near_m", ai.onscreen_near_m as f64);
    tset(&mut tel, "ai_view_us", ai.view_us);
    tset(&mut tel, "ai_h8", if ai.h8_off { 0.0 } else { 1.0 });
    tset(&mut tel, "ai_hold_running", ai.hold_running as f64);
    tset(&mut tel, "ai_cover_kept", ai.cover_kept as f64);
    tset(&mut tel, "ai_cover_runs_dropped", ai.cover_runs_dropped as f64);
    tset(&mut tel, "ai_blind_covers", ai.blind_covers as f64);
    const FD: [(&str, &str); 6] = [
        ("ai_fire_dist_pistol", "ai_fire_n_pistol"),
        ("ai_fire_dist_smg", "ai_fire_n_smg"),
        ("ai_fire_dist_shotgun", "ai_fire_n_shotgun"),
        ("ai_fire_dist_rifle", "ai_fire_n_rifle"),
        ("ai_fire_dist_mg", "ai_fire_n_mg"),
        ("ai_fire_dist_sniper", "ai_fire_n_sniper"),
    ];
    for (i, (kd, kn)) in FD.iter().enumerate() {
        let (sum, n) = ai.fire_dist[i];
        tset(&mut tel, kd, if n > 0 { sum / n as f64 } else { 0.0 });
        tset(&mut tel, kn, n as f64);
    }
    tset(&mut tel, "ai_light_us", ai.light_us);
    tset(&mut tel, "ai_nav_nodes", nav.grid.as_ref().map_or(0.0, |g| g.node_count() as f64));
    tset(&mut tel, "ai_nav_build_ms", nav.build_ms);
    tset(&mut tel, "ai_nav_rebuilds", nav.rebuilds as f64);
    tset(&mut tel, "ai_nav_rebuild_us", nav.rebuild_us);
    tset(&mut tel, "ai_nav_plans", nav.plans as f64);
    tset(&mut tel, "ai_nav_plans_frame", nav.plans_frame as f64);
    tset(&mut tel, "ai_nav_plan_us", nav.plan_us);
    tset(&mut tel, "ai_nav_paths", with_path as f64);
    if let Ok(sig) = player.single() {
        tset(&mut tel, "ai_player_light", sig.light_level as f64);
        tset(&mut tel, "ai_player_visibility", sig.visibility as f64);
    }
}

/// `CO_AI_DEBUG=1`: draw each bot's remaining path (state colour) and a ring at its goal.
fn nav_debug_draw(nav: Res<NavRes>, mut gizmos: Gizmos<AiGizmos>, bots: Query<(&Transform, &Brain, &Health)>) {
    if !nav.debug {
        return;
    }
    for (tf, br, hp) in &bots {
        if !hp.alive {
            continue;
        }
        let rest = br.nav.remaining();
        if rest.is_empty() {
            continue;
        }
        let col = match br.mind.state {
            Alert::Unaware => Color::srgb(0.1, 0.9, 0.2),
            Alert::Suspicious | Alert::Searching => Color::srgb(1.0, 0.85, 0.1),
            Alert::Alerted | Alert::Combat => Color::srgb(1.0, 0.15, 0.1),
        };
        let lift = Vec3::Y * 0.15;
        gizmos.linestrip(std::iter::once(tf.translation + lift).chain(rest.iter().map(|p| *p + lift)), col);
        for p in rest {
            gizmos.sphere(Isometry3d::from_translation(*p + lift), 0.12, col);
        }
        if let Some(last) = rest.last() {
            gizmos.circle(Isometry3d::new(*last + lift, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)), 0.5, col);
        }
    }
}

// ============================================================== wave 5 (TACTICS4): entrances, kicks, GOLIATH

/// `CO_TACTICS4_OFF=1`: entrance squads, kick reactions and GOLIATH's brain do nothing (pre-wave-5 behaviour).
fn tactics4_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var("CO_TACTICS4_OFF").is_ok_and(|v| v == "1"))
}

/// A bot playing its scripted entrance (D5): `co_ai::entrance::step` drives it until `done`, then it joins tactics.
#[derive(Component, Clone, Debug)]
pub struct Entering {
    pub kind: co_ai::entrance::Kind,
    pub anchor: Vec3,
    pub yaw: f32,
    pub ground: f32,
    pub slot: usize,
    pub t: f32,
    /// The cue was the alarm (the squad knows where the agent is).
    pub alarm: bool,
}

pub fn entrance_kind(k: co_world::EntranceKind) -> co_ai::entrance::Kind {
    use co_ai::entrance::Kind as K;
    match k {
        co_world::EntranceKind::Rappel => K::Rappel,
        co_world::EntranceKind::DoorBreach => K::DoorBreach,
        co_world::EntranceKind::Van => K::Van,
        co_world::EntranceKind::Lift => K::Lift,
        co_world::EntranceKind::Parachute => K::Parachute,
    }
}

/// Spawn the squad of every `EntranceTrigger` (entrances.rs decides when; the ids come from `entrance::bot_id`).
#[allow(clippy::too_many_arguments)]
fn entrance_squads(
    mut commands: Commands,
    mut trig: EventReader<EntranceTrigger>,
    mut ai: ResMut<AiWorld>,
    nav: Res<NavRes>,
    level: Option<Res<LevelInfo>>,
    mut tel: ResMut<Telemetry>,
) {
    if tactics4_off() {
        trig.clear();
        return;
    }
    // `maps::level` builds the whole level (5 ms with plants and banks): only when somebody really comes in.
    if trig.is_empty() {
        return;
    }
    let mission = level.as_ref().map_or(0, |l| l.mission_id);
    let defs = co_world::maps::level(mission).map(|l| co_world::missions::entrances_for(&l)).unwrap_or_default();
    let ctx = ai.spawn_ctx.unwrap_or(SpawnCtx { mission, year: level.as_ref().map_or(1965, |l| l.era_year), passive: false, pistol_level: false });
    for ev in trig.read() {
        let Some((ei, def)) = defs.iter().enumerate().find(|(_, d)| d.id == ev.id) else { continue };
        let kind = entrance_kind(def.kind);
        let roles = co_ai::entrance::squad(&def.roles);
        let ranks = co_world::maps::ranks::squad(mission, def);
        let ground = nav.grid.as_ref().map_or(def.pos.y, |g| {
            let probe = if kind == co_ai::entrance::Kind::Rappel { def.pos + sn::yaw_forward(def.yaw) * 2.5 } else { def.pos + sn::yaw_forward(def.yaw) * 3.0 };
            let top = if kind == co_ai::entrance::Kind::Rappel { def.pos.y - 0.5 } else { def.pos.y + 0.6 };
            if kind == co_ai::entrance::Kind::Parachute { g.ground_at(def.pos.x, def.pos.z, def.pos.y + 0.6) } else { g.ground_at(probe.x, probe.z, top) }
        });
        let alarm = matches!(def.cue, co_world::EntranceCue::Alarm) || ai.alarm_raised;
        for (slot, role) in roles.iter().enumerate() {
            let id = co_ai::entrance::bot_id(ei, slot);
            let st = co_ai::entrance::step(kind, def.pos, def.yaw, ground, slot, 0.0);
            let i = 40 + (id - co_ai::entrance::ID_BASE) as usize;
            let r = Role::parse(role);
            let e = spawn_bot(&mut commands, &ctx, i, id, st.pos, st.yaw, &[], r, 1, test_rank(i).unwrap_or(ranks.get(slot).copied().unwrap_or_default()));
            commands.entity(e).insert((Entering { kind, anchor: def.pos, yaw: def.yaw, ground, slot, t: 0.0, alarm }, if st.hidden { Visibility::Hidden } else { Visibility::Inherited }));
            ai.entrance_bots += 1;
        }
        tel.add("tactics4_entrances_fired", 1.0);
        info!("[tactics4] entrance {} {:?} at {:?}: {} bots", def.id, def.kind, def.pos, roles.len());
    }
}

/// Play the entrance timeline; at the end hand the bot to the normal brain with a first thought.
fn entering_move(
    mut commands: Commands,
    time: Res<Time>,
    mut ai: ResMut<AiWorld>,
    player: Query<&Transform, (With<Player>, Without<Bot>)>,
    mut q: Query<(Entity, &mut Entering, &mut Transform, &mut Kinematics, &mut AimState, &mut Brain, &mut Visibility, &Health), (With<Bot>, Without<Player>)>,
) {
    let dt = time.delta_secs().min(0.25);
    let ppos = player.iter().next().map(|t| t.translation);
    for (e, mut en, mut tf, mut k, mut aim, mut br, mut vis, hp) in &mut q {
        en.t += dt;
        let st = co_ai::entrance::step(en.kind, en.anchor, en.yaw, en.ground, en.slot, en.t);
        if !hp.alive {
            commands.entity(e).remove::<Entering>();
            *vis = Visibility::Inherited;
            continue;
        }
        let prev = tf.translation;
        tf.translation = st.pos;
        k.body_yaw = st.yaw;
        tf.rotation = Quat::from_rotation_y(st.yaw);
        aim.yaw = st.yaw;
        br.gaze_yaw = st.yaw;
        br.w6.muzzle_yaw = st.yaw;
        k.velocity = if dt > 0.0 { (st.pos - prev) / dt } else { Vec3::ZERO };
        k.grounded = !st.airborne;
        k.since_landed = if st.airborne { 0.0 } else { k.since_landed + dt };
        k.gait = if st.airborne { Gait::Airborne } else if st.speed > 2.5 { Gait::Run } else if st.speed > 0.2 { Gait::Walk } else { Gait::Idle };
        k.stance = Stance::Stand;
        let want = if st.hidden { Visibility::Hidden } else { Visibility::Inherited };
        if *vis != want {
            *vis = want;
        }
        if st.done {
            commands.entity(e).remove::<Entering>();
            k.velocity = Vec3::ZERO;
            k.gait = Gait::Idle;
            br.home = st.pos;
            br.home_yaw = st.yaw;
            br.spawn_pos = st.pos;
            br.spawn_yaw = st.yaw;
            br.posted = true;
            // First thought: the alarm -> straight at the agent; otherwise "something is up over there": search the
            // area 10 m ahead of the entrance (fair: they still have to SEE the agent to fight).
            let look = if en.alarm { if w8_off("N1") { ppos.unwrap_or(st.pos) } else { ai.alarm_at.unwrap_or(st.pos + sn::yaw_forward(en.yaw) * 10.0) } } else { st.pos + sn::yaw_forward(en.yaw) * 10.0 };
            br.boot = Some((look, en.alarm));
            ai.entrance_done += 1;
        }
    }
}

/// C1: `KickHit` on a bot -> stagger (no fire, shove, balance dip) or knockdown (prone on the ground, then up).
fn kick_reactions(mut kicks: EventReader<KickHit>, mut ai: ResMut<AiWorld>, mut q: Query<(&Actor, &mut Kinematics, &mut Brain, &Health), With<Bot>>, mut tel: ResMut<Telemetry>) {
    if tactics4_off() {
        kicks.clear();
        return;
    }
    for kh in kicks.read() {
        let KickTarget::Actor(id) = kh.target else { continue };
        for (a, mut k, mut br, hp) in &mut q {
            if a.id != id || !hp.alive {
                continue;
            }
            let mass = match br.role {
                Role::Dog => co_ai::kick::DOG_KG,
                Role::Heavy => 105.0,
                _ => co_ai::kick::HUMAN_KG,
            };
            let behind = co_ai::kick::from_behind(kh.dir, sn::yaw_forward(k.body_yaw));
            let moving = k.velocity.with_y(0.0).length() > 1.5;
            let o = co_ai::kick::react(kh.impulse, mass, k.stance == Stance::Crouch, behind, moving);
            match o.reaction {
                co_ai::kick::Reaction::None => {}
                co_ai::kick::Reaction::Stagger => ai.kicks_stagger += 1,
                co_ai::kick::Reaction::Knockdown => {
                    ai.kicks_down += 1;
                    br.down = o.stun_s;
                }
            }
            br.flinch = br.flinch.max(o.stun_s);
            br.cooldown = br.cooldown.max(o.stun_s);
            br.burst_left = br.weapon.burst;
            br.shove += kh.dir.with_y(0.0).normalize_or_zero() * o.shove;
            br.cover_age = 99.0;
            k.balance = k.balance.min(o.balance);
            // Being kicked is a contact: the bot knows where the agent is (a hit from the kick's origin).
            br.boot = Some((kh.pos - kh.dir * 0.8, true));
            tel.set("tactics4_kick_last_reaction", o.reaction as u8 as f64);
            tel.set("tactics4_kick_last_dv", co_ai::kick::effective_dv(kh.impulse, mass, k.stance == Stance::Crouch, behind, moving) as f64);
        }
    }
    tset(&mut tel, "tactics4_kicks_stagger", ai.kicks_stagger as f64);
    tset(&mut tel, "tactics4_kicks_down", ai.kicks_down as f64);
    tset(&mut tel, "tactics4_entrance_bots", ai.entrance_bots as f64);
    tset(&mut tel, "tactics4_entrance_done", ai.entrance_done as f64);
}

/// GOLIATH memory (D7). The robot entity itself (Actor 250, `RobotState`, model, part loss) is CHAR5's (`robot.rs`).
#[derive(Resource, Default)]
pub struct BossRt {
    pub brain: co_ai::boss::Brain,
    pub engaged: bool,
    pub rng: Option<Rng>,
    pub shots: u32,
    pub stomps: u32,
    pub charge_hits: u32,
    pub charge_hit_done: bool,
    pub stagger: f32,
    pub prev_attached: Option<[bool; co_core::RobotPart::COUNT]>,
    pub parts_lost: u32,
    pub nav: NavAgent,
    pub stuck_s: f32,
    /// Row N1: where he thinks the agent is.
    pub belief: co_ai::boss::Belief,
    pub hits: u32,
}

/// Point of a `HitboxSet` part (capsule centre / far end).
fn cap_point(hb: Option<&HitboxSet>, part: co_core::BodyPart, far: bool) -> Option<Vec3> {
    hb?.parts.iter().find(|(p, _)| *p == part).map(|(_, c)| if far { c.b } else { (c.a + c.b) * 0.5 })
}

/// GOLIATH's brain (D7): phases from part loss (`co_ai::boss::phase` -> `RobotState.phase`), telegraphed attacks,
/// arm cannons as real `ShotFired` from the arms that still exist, stomp / charge `BodyHit`s, crawl when a leg is gone,
/// kick = brief shudder. Publishes `boss_*` telemetry (attack code + wind-up = the telegraph for FX6 / CHAR5).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn boss_brain(
    time: Res<Time>,
    solids: Res<WorldSolids>,
    mut nav: ResMut<NavRes>,
    mut ai: ResMut<AiWorld>,
    mut rt: ResMut<BossRt>,
    mut bus: SimBus,
    mut kicks: EventReader<KickHit>,
    mut tel: ResMut<Telemetry>,
    player: Query<(&Actor, &Transform, &Health, Option<&HitboxSet>), (With<Player>, Without<RobotState>)>,
    mut boss: Query<(&Actor, &mut Transform, Option<&mut Kinematics>, Option<&mut AimState>, &mut RobotState, Option<&HitboxSet>), (Without<Player>, Without<Bot>)>,
) {
    use co_ai::boss::{self, Attack};
    use co_core::{BodyPart as BP, RobotPart as RP};
    let events = bus.read_new();
    let Some((actor, mut tf, mut k, mut aim, mut rs, hb)) = boss.iter_mut().next() else {
        kicks.clear();
        return;
    };
    tset(&mut tel, "boss_present", 1.0);
    ai.hunt.robot = Some(actor.id);
    let ai = &*ai;
    // `CO_AI_PASSIVE=1` (QA): GOLIATH walks and telegraphs but never deals damage (no rounds, stomp or charge hits).
    let passive = ai.spawn_ctx.is_some_and(|c| c.passive) || std::env::var("CO_AI_PASSIVE").is_ok_and(|v| v == "1");
    if tactics4_off() {
        kicks.clear();
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let me = actor.id;
    let rng = rt.rng.get_or_insert_with(|| Rng::new(0x601A7));
    let roll = rng.range(0.0, 1.0);
    // Part-loss bookkeeping (CHAR5 flips `attached`): count losses, log what went.
    if let Some(prev) = rt.prev_attached {
        for p in RP::ALL {
            if prev[p.index()] && !rs.attached[p.index()] {
                rt.parts_lost += 1;
                info!("[tactics4] GOLIATH lost {:?} -> phase {}", p, boss::phase_name(boss::phase(&rs.attached, &rs.hp)));
            }
        }
    }
    rt.prev_attached = Some(rs.attached);
    let ph = boss::phase(&rs.attached, &rs.hp);
    if rs.phase != ph {
        rs.phase = ph;
    }
    let pos = tf.translation;
    let Some((pa, ptf, php, phb)) = player.iter().next() else { return };
    let pchest = cap_point(phb, BP::Chest, false).unwrap_or(ptf.translation + Vec3::Y * 1.3);
    let eye = cap_point(hb, BP::Head, false).unwrap_or(pos + Vec3::Y * 3.0);
    let occ = Occ(&solids);
    let n1 = ai.hunt.n1;
    let los = co_ai::visual_transmission(&occ, eye, pchest) >= 0.5 && (!n1 || eye.distance(pchest) < boss::SEE_MAX);
    // Engage: agent within 32 m in sight, any hit on the robot, a raised alarm.
    let hit_me = events.iter().any(|e| matches!(e, GameEvent::BodyHit { victim, .. } if *victim == me));
    // --- Row N1: from here on `at` and `chest` are where he believes the agent. The true place (`ptf`, `pchest`) is for his eyes
    // above, and for what touches the agent's body below: stomp, charge.
    let (mut at, mut chest) = (ptf.translation, pchest);
    if n1 {
        let (mut heard, mut told) = (None, None);
        for e in &events {
            match *e {
                GameEvent::Noise { pos: p, loudness, kind, source } if source == pa.id && matches!(kind, NoiseKind::Gunshot | NoiseKind::SuppressedShot | NoiseKind::Footstep | NoiseKind::Landing) => {
                    if sn::hear(eye, p, loudness, &occ) > 0.0 {
                        heard = Some(p);
                    }
                }
                GameEvent::BodyHit { victim, dir, projectile, .. } if victim == me => {
                    rt.hits += 1;
                    told = Some(if projectile.is_some() { co_ai::hunt::guess_shooter(pos, dir, None, rt.hits, &ai.hunt.law).0 } else { pos - dir.with_y(0.0).normalize_or_zero() });
                }
                _ => {}
            }
        }
        if !rt.engaged && ai.alarm_raised {
            told = told.or(ai.alarm_at);
        }
        rt.belief.step(dt, pos, (los && php.alive).then_some(at), heard, told);
        if !rt.belief.sees {
            at = rt.belief.at.unwrap_or(pos).with_y(pos.y);
            chest = at + Vec3::Y * 1.3;
        }
    }
    let knows = !n1 || rt.belief.at.is_some();
    if !rt.engaged && php.alive && ((los && pos.distance(at) < 32.0) || hit_me || ai.alarm_raised) {
        rt.engaged = true;
        info!("[tactics4] GOLIATH engages");
    }
    // Kick: a man's kick barely registers on 900 kg; a strong one makes it shudder (no attack progress for a moment).
    for kh in kicks.read() {
        if kh.target == KickTarget::Actor(me) {
            let o = co_ai::kick::react(kh.impulse, co_ai::kick::ROBOT_KG, false, false, false);
            if o.reaction != co_ai::kick::Reaction::None {
                rt.stagger = rt.stagger.max(o.stun_s.min(0.8));
            }
        }
    }
    rt.stagger = (rt.stagger - dt).max(0.0);
    let step_dt = if rt.stagger > 0.0 { 0.0 } else { dt };
    let inp = boss::In { dt: step_dt, pos, target: at, los, engaged: rt.engaged && php.alive && knows, roll };
    let out = rt.brain.step(&inp, &rs.attached, &rs.hp);
    let fwd = sn::yaw_forward(k.as_ref().map_or(0.0, |k| k.body_yaw));
    let right = Vec3::new(-fwd.z, 0.0, fwd.x);
    // Face the agent (slowly while telegraphing a charge: the lock happens at the end of the wind-up).
    let turn_rate = if out.attack == Attack::Charge && out.stage == boss::Stage::Active { 0.0 } else { 1.6 };
    let mut yaw = k.as_ref().map_or(0.0, |k| k.body_yaw);
    // Nobody here: he stands and turns, looking.
    let want_yaw = if knows { sn::yaw_toward((at - pos).with_y(0.0).normalize_or_zero()) } else { yaw + 1.0 };
    let turn_rate = if knows { turn_rate } else { 0.6 };
    if ph < 4 && rt.engaged {
        yaw = turn(yaw, want_yaw, turn_rate * dt);
    }
    // Move (direct, collision via the nav grid's body mover).
    let mob = boss::mobility(&rs.attached);
    let mut vel = Vec3::ZERO;
    if ph < 4 && out.speed > 0.0 && step_dt > 0.0 {
        let NavRes { grid, scratch, .. } = &mut *nav;
        let mut dir = out.move_dir;
        if let (Some(g), false) = (grid.as_ref(), out.attack == Attack::Charge) {
            // Approach along a nav path (around the lair's cover), straight line while charging.
            if rt.nav.needs_plan(pos, at, g.version) {
                rt.nav.plan(g, scratch, pos, at);
            }
            if rt.nav.has_path {
                if let Some(w) = rt.nav.waypoint(pos, dt) {
                    dir = (w - pos).with_y(0.0).normalize_or_zero();
                }
            }
        }
        let stepv = dir * out.speed * dt;
        let np = grid.as_ref().map_or(pos + stepv, |g| {
            let np = g.move_body(pos, stepv);
            if np != pos {
                return np;
            }
            // A 2 m machine spawned hugging a stair or crate fails the bot body-clearance rule: let it shoulder past
            // as long as the floor stays within a step and it does not walk INTO a solid.
            let (x, z) = (pos.x + stepv.x, pos.z + stepv.z);
            let gy = g.ground_at(x, z, pos.y);
            if (gy - pos.y).abs() <= 0.5 && g.clear(x, z, gy, 0.0) { Vec3::new(x, gy, z) } else { pos }
        });
        if np == pos {
            if rt.stuck_s < 1.0 && rt.stuck_s + dt >= 1.0 {
                if let Some(g) = grid.as_ref() {
                    let (x, z) = (pos.x + stepv.x, pos.z + stepv.z);
                    let gy = g.ground_at(x, z, pos.y);
                    warn!("[tactics4] GOLIATH stuck at {pos:?} step {stepv:?}: ground {gy:.2} clear0 {} clear.3 {} dir {dir:?}", g.clear(x, z, gy, 0.0), g.clear(x, z, gy, 0.3));
                }
            }
            rt.stuck_s += dt;
        } else {
            rt.stuck_s = 0.0;
        }
        vel = (np - pos) / dt.max(1e-3);
        tf.translation = np;
    }
    tf.rotation = Quat::from_rotation_y(yaw);
    if let Some(k) = k.as_mut() {
        k.body_yaw = yaw;
        k.velocity = vel;
        k.grounded = true;
        k.gait = if vel.length() < 0.1 { Gait::Idle } else if out.speed > 3.0 { Gait::Run } else { Gait::Walk };
        k.stance = if mob == boss::Mobility::Crawl { Stance::Prone } else { Stance::Stand };
        k.balance = if rt.stagger > 0.0 { 0.4 } else { 1.0 };
    }
    // Fire: rounds from each arm the attack uses (sweep = every remaining arm), aimed at the chest (or at the height of one where he saw him last), fair spread.
    if out.rounds > 0 && php.alive && !passive {
        let arms: Vec<(RP, BP, f32)> = match out.attack {
            Attack::CannonL => vec![(RP::ArmL, BP::LowerArmL, -1.0)],
            Attack::CannonR => vec![(RP::ArmR, BP::LowerArmR, 1.0)],
            Attack::Sweep => vec![(RP::ArmL, BP::LowerArmL, -1.0), (RP::ArmR, BP::LowerArmR, 1.0)],
            _ => vec![],
        };
        for _ in 0..out.rounds {
            for (rp, bp, side) in &arms {
                if !rs.attached[rp.index()] {
                    continue;
                }
                let muzzle = cap_point(hb, *bp, true).unwrap_or(pos + Vec3::Y * 2.1 + right * (1.0 * side)) + fwd * 0.4;
                let aim_pt = if out.attack == Attack::Sweep { muzzle + Quat::from_rotation_y(out.sweep) * (chest - muzzle) } else { chest };
                let rngm = rt.rng.as_mut().expect("rng");
                let dir = beh::aim_dir(muzzle, aim_pt, if out.attack == Attack::Sweep { 3.5 } else { 2.2 }, rngm);
                if let Some(a) = aim.as_mut() {
                    a.yaw = yaw;
                    a.pitch = dir.y.asin();
                }
                bus.emit(GameEvent::ShotFired { shooter: me, origin: muzzle, dir, caliber: co_core::Caliber::Nato762, suppressed: false });
                bus.emit(GameEvent::Noise { pos: muzzle, loudness: 1.2, kind: NoiseKind::Gunshot, source: me });
                rt.shots += 1;
            }
        }
    }
    // Stomp shockwave: blunt hit on the agent inside STOMP_R (falls off with distance).
    if out.stomp && !passive {
        rt.stomps += 1;
        bus.emit(GameEvent::Noise { pos, loudness: 1.4, kind: NoiseKind::Impact, source: me });
        let d = pos.with_y(0.0).distance(ptf.translation.with_y(0.0));
        if d < boss::STOMP_R && (ptf.translation.y - pos.y).abs() < 1.5 {
            let dmg = 26.0 * (1.0 - d / boss::STOMP_R);
            let dir = (ptf.translation - pos).with_y(0.0).normalize_or_zero();
            bus.emit(GameEvent::BodyHit { victim: pa.id, shooter: me, part: BP::Chest, pos: pchest, dir, damage: dmg, energy_j: 800.0, projectile: None });
        }
    }
    // Charge contact, once per charge.
    if out.attack == Attack::Charge && out.stage == boss::Stage::Active {
        if !passive && !rt.charge_hit_done && pos.with_y(0.0).distance(ptf.translation.with_y(0.0)) < boss::CHARGE_HIT_R {
            rt.charge_hit_done = true;
            rt.charge_hits += 1;
            let dir = (ptf.translation - pos).with_y(0.0).normalize_or_zero();
            bus.emit(GameEvent::BodyHit { victim: pa.id, shooter: me, part: BP::Chest, pos: pchest, dir, damage: 28.0, energy_j: 1500.0, projectile: None });
            // The charge ends on contact (no grinding through the agent).
            rt.brain.stage = boss::Stage::Recover;
            rt.brain.t = 0.0;
            bus.emit(GameEvent::Noise { pos, loudness: 1.2, kind: NoiseKind::Impact, source: me });
        }
    } else {
        rt.charge_hit_done = false;
    }
    let weak = boss::weak_points(&rs.attached).len();
    tset(&mut tel, "boss_phase", ph as f64);
    tset(&mut tel, "boss_attack", out.attack.code() as f64);
    tset(&mut tel, "boss_stage", out.stage as u8 as f64);
    tset(&mut tel, "boss_windup01", out.windup01 as f64);
    tset(&mut tel, "boss_crawl", f64::from(u8::from(mob == boss::Mobility::Crawl)));
    tset(&mut tel, "boss_weak_n", weak as f64);
    tset(&mut tel, "boss_health01", boss::health01(&rs.hp) as f64);
    tset(&mut tel, "boss_shots", rt.shots as f64);
    tset(&mut tel, "boss_stomps", rt.stomps as f64);
    tset(&mut tel, "boss_charge_hits", rt.charge_hits as f64);
    tset(&mut tel, "boss_windups", rt.brain.windups as f64);
    tset(&mut tel, "boss_parts_lost", rt.parts_lost as f64);
    tset(&mut tel, "boss_engaged", f64::from(u8::from(rt.engaged)));
    tset(&mut tel, "boss_los", f64::from(u8::from(los)));
    tset(&mut tel, "boss_stuck_s", rt.stuck_s as f64);
    tset(&mut tel, "boss_x", tf.translation.x as f64);
    tset(&mut tel, "boss_z", tf.translation.z as f64);
    tset(&mut tel, "boss_dist", pos.distance(ptf.translation) as f64);
    tset(&mut tel, "boss_speed", out.speed as f64);
    tset(&mut tel, "boss_eye_y", (eye.y - pos.y) as f64);
}

/// QA `CO_TACTICS4_TEST_KICK=<period s>`: every period a real `KickHit` lands on the bot nearest the agent (from the
/// agent's side), alternating a light (60 N*s: stagger) and a heavy (140 N*s: knockdown from behind / stagger braced)
/// kick, until MOTION6's kick drives them in play.
fn test_kicks(time: Res<Time>, mut out: EventWriter<KickHit>, mut st: Local<(Option<Option<f32>>, f32, u32)>, player: Query<(&Actor, &Transform), With<Player>>, bots: Query<(&Actor, &Transform, &Health), With<Bot>>) {
    let period = *st.0.get_or_insert_with(|| std::env::var("CO_TACTICS4_TEST_KICK").ok().and_then(|v| v.parse().ok()));
    let Some(period) = period else { return };
    st.1 += time.delta_secs();
    if st.1 < period {
        return;
    }
    st.1 = 0.0;
    let Some((pa, ptf)) = player.iter().next() else { return };
    let Some((ba, btf, _)) = bots.iter().filter(|b| b.2.alive).min_by(|a, b| a.1.translation.distance(ptf.translation).total_cmp(&b.1.translation.distance(ptf.translation))) else { return };
    st.2 += 1;
    let dir = (btf.translation - ptf.translation).with_y(0.0).normalize_or_zero();
    let impulse = if st.2 % 2 == 1 { 60.0 } else { 140.0 };
    out.write(KickHit { by: pa.id, target: KickTarget::Actor(ba.id), pos: btf.translation + Vec3::Y * 1.0, dir, impulse });
}

#[cfg(test)]
mod boss_tests;

#[cfg(test)]
mod wave6_tests {
    use super::*;

    /// Two guards 6 m apart, face to face, in daylight; the second one is prepared by `f`. One second of the real systems.
    fn face_to_face(f: impl Fn(&mut EntityCommands)) -> (u32, usize, Vec3) {
        let mut w = World::new();
        w.init_resource::<Time>();
        w.init_resource::<Events<SimEvent>>();
        w.init_resource::<Telemetry>();
        w.init_resource::<NavRes>();
        w.init_resource::<SpawnPoints>();
        w.init_resource::<WorldSolids>();
        w.init_resource::<AiWorld>();
        w.init_resource::<ShadowRt>();
        w.init_resource::<Events<SoundCue>>();
        let ctx = SpawnCtx { mission: 0, year: 1965, passive: true, pistol_level: false };
        let at = Vec3::new(0.0, 0.0, -6.0);
        let b = {
            let mut c = w.commands();
            spawn_bot(&mut c, &ctx, 0, 100, Vec3::ZERO, 0.0, &[], Role::Guard, 1, Rank::Regular);
            let b = spawn_bot(&mut c, &ctx, 1, 101, at, std::f32::consts::PI, &[], Role::Guard, 1, Rank::Regular);
            f(&mut c.entity(b));
            b
        };
        w.flush();
        let mut q = w.query::<&mut StealthSignature>();
        for mut s in q.iter_mut(&mut w) {
            s.light_level = 1.0;
        }
        let mut sys = Schedule::default();
        sys.add_systems((snapshot_bots, brain).chain());
        for _ in 0..60 {
            w.resource_mut::<Time>().advance_by(std::time::Duration::from_millis(16));
            sys.run(&mut w);
        }
        let ai = w.resource::<AiWorld>();
        (ai.sleepers_found, ai.snaps.len(), w.get::<Transform>(b).unwrap().translation - at)
    }

    /// ARCH-1: `brain` skips a `Puppet`, yet a guard finds a man who is Asleep and a Puppet. One who is only a puppet is
    /// nothing to find.
    #[test]
    fn a_guard_finds_a_sleeping_puppet() {
        let asleep = ConditionC { kind: CondKind::Asleep, left_s: 60.0, total_s: 60.0, ..default() };
        let (found, seen, moved) = face_to_face(|e| {
            e.insert((asleep, Puppet { by: PuppetBy::Asleep }));
        });
        assert_eq!((found, seen, moved), (1, 2, Vec3::ZERO));
        let (found, seen, _) = face_to_face(|e| {
            e.insert((ConditionC::default(), Puppet { by: PuppetBy::Hostage }));
        });
        assert_eq!((found, seen), (0, 2));
    }

    // ------------------------------------------------ gate 6.1: the real systems, one agent, some guards

    struct Bench {
        w: World,
        sys: Schedule,
        t: f32,
        agent: Entity,
        light: f32,
    }

    const TICK: f32 = 1.0 / 60.0;

    impl Bench {
        /// `guards` = (feet, yaw, rank). Rifles, no nav grid (they walk straight), passive only if asked.
        fn new(guards: &[(Vec3, f32, Rank)], solids: &[Aabb], light: f32, rows: Rows, passive: bool) -> Bench {
            let mut w = World::new();
            w.init_resource::<Time>();
            w.init_resource::<Events<SimEvent>>();
            w.init_resource::<Events<SoundCue>>();
            w.init_resource::<Events<ConditionRequest>>();
            w.init_resource::<Events<Sedated>>();
            w.init_resource::<Events<Disarmed>>();
            w.init_resource::<Telemetry>();
            w.init_resource::<NavRes>();
            w.init_resource::<SpawnPoints>();
            w.init_resource::<ShadowRt>();
            let mut ws = WorldSolids::default();
            ws.solids.extend(solids.iter().map(|b| Solid { aabb: *b, material: MaterialId::Concrete, chunk: u32::MAX, alive: true, entity: None, surface: Surface::Stone }));
            w.insert_resource(ws);
            w.insert_resource(WorldLights { lights: vec![], sky: 1.0, sun_dir: Vec3::new(-0.4, -1.0, -0.3).normalize() });
            w.insert_resource(AiWorld { rows, sky: 1.0, spawn_ctx: Some(SpawnCtx { mission: 1, year: 1965, passive, pistol_level: false }), ..default() });
            let ctx = SpawnCtx { mission: 1, year: 1965, passive, pistol_level: false };
            {
                let mut c = w.commands();
                for (i, (p, yaw, r)) in guards.iter().enumerate() {
                    spawn_bot(&mut c, &ctx, i, 100 + i as u32, *p, *yaw, &[], Role::Guard, 1, *r);
                }
            }
            w.flush();
            // `light_levels` does not run here.
            w.query::<&mut StealthSignature>().iter_mut(&mut w).for_each(|mut s| s.light_level = light);
            let agent = w
                .spawn((Player, Actor { id: EntityId(1), team: 0 }, Transform::default(), Kinematics { grounded: true, ..default() }, StealthSignature::default(), Health::default(), AimState::default()))
                .id();
            w.flush();
            w.spawn((MainCamera, GlobalTransform::default(), Projection::Perspective(PerspectiveProjection { fov: 52f32.to_radians(), aspect_ratio: 16.0 / 9.0, ..default() })));
            let mut sys = Schedule::default();
            sys.add_systems((six::incoming, six::floor_guns, snapshot_bots, cast_shadows, brain, six::deliver, ai_telemetry).chain());
            Bench { w, sys, t: 0.0, agent, light }
        }

        /// One frame: the agent stands at `feet` moving with `v`, the camera 3 m behind him looks at `look`.
        fn tick(&mut self, feet: Vec3, v: Vec3, look: Vec3) {
            self.t += TICK;
            let light = self.light;
            self.w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(TICK));
            let mut e = self.w.entity_mut(self.agent);
            e.get_mut::<Transform>().unwrap().translation = feet;
            e.get_mut::<Kinematics>().unwrap().velocity = v;
            // Quiet feet: these scenes are about eyes.
            e.get_mut::<Kinematics>().unwrap().gait = Gait::Idle;
            let mut s = e.get_mut::<StealthSignature>().unwrap();
            s.visibility = sn::default_visibility(sn::Stance::Stand, v.length());
            s.light_level = light;
            let mut cams = self.w.query_filtered::<&mut GlobalTransform, With<MainCamera>>();
            let back = (feet - look).with_y(0.0).normalize_or(Vec3::Z);
            *cams.single_mut(&mut self.w).unwrap() = GlobalTransform::from(Transform::from_translation(feet + back * 3.0 + Vec3::Y * 1.8 + Vec3::new(-back.z, 0.0, back.x) * 0.6).looking_at(look + Vec3::Y * 1.3, Vec3::Y));
            self.sys.run(&mut self.w);
            self.w.resource_mut::<Events<SimEvent>>().update();
        }

        /// One frame far from the agent, with `status.rs`' part played here: requests become conditions.
        fn away(&mut self) {
            self.tick(Vec3::new(0.0, 0.0, 200.0), Vec3::ZERO, Vec3::ZERO);
            self.conditions();
        }

        fn conditions(&mut self) {
            let asked: Vec<_> = self.w.resource_mut::<Events<ConditionRequest>>().drain().collect();
            for r in asked {
                let e = self.man(r.victim.0 - 100);
                let mut c = self.w.get::<ConditionC>(e).copied().unwrap_or_default();
                c.apply(r.kind, r.seconds, r.by);
                self.w.entity_mut(e).insert(c).remove::<Puppet>();
            }
        }

        fn man(&mut self, i: u32) -> Entity {
            let mut q = self.w.query::<(Entity, &Actor)>();
            q.iter(&self.w).find(|(_, a)| a.id.0 == 100 + i).unwrap().0
        }

        fn set(&mut self, i: u32, kind: CondKind) {
            let e = self.man(i);
            self.w.entity_mut(e).insert(ConditionC { kind, left_s: 60.0, total_s: 60.0, ..default() });
            if kind >= CondKind::Held {
                self.w.entity_mut(e).insert(Puppet { by: if kind == CondKind::Asleep { PuppetBy::Asleep } else { PuppetBy::Hostage } });
            }
        }

        fn ai(&self) -> &AiWorld {
            self.w.resource::<AiWorld>()
        }

        fn brain(&mut self, i: u32) -> (Mind, Activity, Six, AimState) {
            let mut q = self.w.query::<(&Actor, &Brain, &AimState)>();
            let (_, b, a) = q.iter(&self.w).find(|(a, ..)| a.id.0 == 100 + i).unwrap();
            (b.mind, b.activity, b.w6.clone(), a.clone())
        }
    }

    const ON: Rows = Rows { d1: true, d2: true, d3: true, e1: false, e4: false, e5: false, e6: false, h1: false, h2: false, s3: true };
    const LATER: Rows = Rows { e1: true, e4: true, e5: true, e6: true, h1: true, h2: true, ..ON };
    const OFF: Rows = Rows { d1: false, d2: false, d3: false, ..ON };

    /// The agent walks sideways in place `d` m in front of a guard who looks at him. Seconds to (halt, first round, first aimed round).
    fn contact(rank: Rank, d: f32, light: f32, rows: Rows) -> (Option<f32>, Option<f32>, Option<f32>) {
        let mut b = Bench::new(&[(Vec3::new(0.0, 0.0, -d), std::f32::consts::PI, rank)], &[], light, rows, false);
        let (mut halt, mut first) = (None, None);
        while b.t < 30.0 {
            b.tick(Vec3::ZERO, Vec3::X * 2.6, Vec3::new(0.0, 0.0, -d));
            let (n, shots, aimed, t) = (b.ai().challenges, b.ai().shots_fired, b.ai().fire_aimed, b.t);
            if n > 0 && halt.is_none() {
                halt = Some(t);
            }
            if shots > 0 && first.is_none() {
                first = Some(t);
            }
            if aimed > 0 {
                return (halt, first, Some(t));
            }
        }
        (halt, first, None)
    }

    /// `cargo test -p co_game real_brain -- --nocapture`: the timing table once more, measured on the systems of the game.
    #[test]
    fn real_brain_first_aimed_round() {
        let f = |v: Option<f32>| v.map_or("never".to_string(), |x| format!("{x:.2}"));
        for (light, name) in [(1.0, "day"), (0.45, "lamp"), (0.1, "night")] {
            for d in [5.0, 10.0, 20.0] {
                let old = contact(Rank::Regular, d, light, OFF);
                let new = [Rank::Recruit, Rank::Regular, Rank::Elite].map(|r| contact(r, d, light, ON));
                println!("REAL {name:5} {d:>2} m | before {} | recruit {} | regular {} | veteran {}  (halt {} {} {})", f(old.2), f(new[0].2), f(new[1].2), f(new[2].2), f(new[0].0), f(new[1].0), f(new[2].0));
                if light == 1.0 {
                    let t = new.map(|n| n.2.unwrap());
                    assert!(t[0] > t[1] && t[1] > t[2], "ranks in order at {d} m: {t:?}");
                    for n in new {
                        assert!(n.1.unwrap() - n.0.expect("he shouts first") > 0.7, "{n:?}");
                    }
                }
            }
        }
    }

    /// D1 as it plays: a wall end, a guard who cannot see the agent, the sun of M0. `back` = metres the lane lies further behind.
    fn shadow_scene(back: f32, rank: Rank) -> (f32, u32, Mind, Activity, Vec3) {
        let wall = Aabb::new(Vec3::new(3.0, 0.0, 1.85), Vec3::new(13.0, 2.2, 2.15));
        let g = Vec3::new(2.4, 0.0, -4.0);
        let yaw = sn::yaw_toward(Vec3::new(2.6, 0.0, 2.5) - g);
        let mut b = Bench::new(&[(g, yaw, rank)], &[wall], 1.0, ON, false);
        let (mut sight, mut feet) = (0.0f32, Vec3::ZERO);
        while b.t < 12.0 {
            let a = b.t * 1.3 / 0.7;
            feet = Vec3::new(3.45 + back, 0.0, 3.3 + 0.7 * a.sin());
            b.tick(feet, Vec3::Z * 1.3 * a.cos(), g);
            sight = sight.max(b.ai().sight_max);
            if b.brain(0).0.state == Alert::Searching {
                break;
            }
        }
        let n = b.ai().shadow_causes;
        let (m, act, ..) = b.brain(0);
        (sight, n, m, act, feet)
    }

    #[test]
    fn real_brain_comes_for_a_shadow_and_not_without_one() {
        for r in [Rank::Recruit, Rank::Regular, Rank::Elite] {
            let (sight, n, m, act, feet) = shadow_scene(0.0, r);
            println!("REAL SHADOW {r:?}: sight max {sight:.3}, causes {n}, {:?} level {:.2} cause {:?} act {act:?}, clue {:.2} m from the agent", m.state, m.level, m.cause, m.last_known.unwrap().distance(feet));
            assert!(sight == 0.0 && n == 1 && m.state == Alert::Searching && m.cause.as_str() == "shadow", "{r:?}");
            // Control: the lane lies 1.5 m further behind the wall, so the shadow stays behind it too.
            let (sight, n, m, ..) = shadow_scene(1.5, r);
            println!("REAL CONTROL {r:?}: sight max {sight:.3}, causes {n}, {:?} level {:.2}", m.state, m.level);
            assert_eq!((sight, n, m.state, m.level), (0.0, 0, Alert::Unaware, 0.0), "{r:?}");
        }
    }

    #[test]
    fn eight_guards_two_may_hit_one_runs_none_snaps() {
        let g: Vec<_> = (0..8).map(|i| (Vec3::new(i as f32 * 2.0 - 7.0, 0.0, -14.0), std::f32::consts::PI, [Rank::Recruit, Rank::Regular, Rank::Elite][i % 3])).collect();
        let mut b = Bench::new(&g, &[], 1.0, ON, false);
        let (mut chal_max, mut hitters) = (0, std::collections::BTreeSet::new());
        while b.t < 15.0 {
            let x = (b.t * 1.5).sin();
            let aimed = b.ai().fire_aimed;
            b.tick(Vec3::new(x, 0.0, 0.0), Vec3::X * 2.6, Vec3::new(0.0, 0.0, -14.0));
            chal_max = chal_max.max(b.ai().chal_n);
            assert!(b.ai().budget.shooters() <= threat::SHOOTERS_MAX);
            if b.ai().fire_aimed > aimed {
                hitters.extend((100..108).filter(|i| b.ai().budget.may_hit(*i)));
            }
        }
        let ai = b.ai();
        println!("EIGHT: challenges {} (at once {chal_max}), rounds {} aimed {} suppressing {}, may-hit men {hitters:?}, flanker {:?}, eyes {:.0} deg/s, gun {:.0} deg/s", ai.challenges, ai.shots_fired, ai.fire_aimed, ai.fire_supp, ai.budget.flanker, ai.gaze_rate_max, ai.muzzle_rate_max);
        assert!((1..=chal::CHAL_MAX_GUARDS).contains(&chal_max) && ai.fire_aimed > 0 && ai.fire_supp > 0 && ai.budget.flanker.is_some());
        assert!(ai.gaze_rate_max <= chal::GAZE_DEG_S + 2.0 && ai.muzzle_rate_max <= 202.0);
    }

    /// A yard with one alarm button. Everybody is put into Combat at t = 0. Returns (seconds until he runs, seconds until it
    /// rings, most runners at once, runs).
    fn alarm_yard(guards: &[(Vec3, f32, Rank)], button: Vec3, rows: Rows, runner: u32, kill_at: Option<f32>) -> (Option<f32>, Option<f32>, usize, u32) {
        let mut b = Bench::new(guards, &[], 1.0, rows, true);
        let grid = NavGrid::build(Vec3::new(-60.0, -1.0, -60.0), Vec3::new(60.0, 8.0, 60.0), &[], NavParams::default());
        b.w.resource_mut::<NavRes>().grid = Some(grid);
        b.w.resource_mut::<AiWorld>().no_posts = true;
        b.w.spawn((InteractiveC { id: 9, kind: co_world::InteractiveKind::Alarm, on: true, hp: 10.0, links: vec![] }, GlobalTransform::from_translation(button)));
        let mut q = b.w.query::<&mut Brain>();
        for mut br in q.iter_mut(&mut b.w) {
            br.mind.fight();
        }
        let (mut run, mut ring, mut most) = (None, None, 0);
        while b.t < 25.0 && ring.is_none() {
            b.tick(Vec3::ZERO, Vec3::X * 2.6, Vec3::new(0.0, 0.0, -10.0));
            let mut q = b.w.query::<(&Actor, &Brain, &Health)>();
            let r: Vec<u32> = q.iter(&b.w).filter(|(_, br, h)| h.alive && br.activity == Activity::RaiseAlarm).map(|(a, ..)| a.id.0).collect();
            most = most.max(r.len());
            if run.is_none() && r.contains(&runner) {
                run = Some(b.t);
            }
            if b.ai().alarm_raised {
                ring = Some(b.t);
            }
            if kill_at.is_some_and(|k| b.t >= k) {
                let mut q = b.w.query::<(&Actor, &mut Health)>();
                q.iter_mut(&mut b.w).filter(|(a, _)| r.contains(&a.id.0) && a.id.0 != runner).for_each(|(_, mut h)| h.alive = false);
            }
        }
        (run, ring, most, b.ai().alarm_runs)
    }

    #[test]
    fn the_veteran_goes_for_the_alarm_and_only_one_man_runs() {
        let south = std::f32::consts::PI;
        let at = Vec3::new(0.0, 1.4, -40.0);
        let one = |r| alarm_yard(&[(Vec3::new(0.0, 0.0, -10.0), south, r)], at, ON, 100, None);
        // The button is 30 m away.
        let v = one(Rank::Elite);
        println!("ALARM 30 m: veteran runs after {:?} s, rings after {:?} s; regular {:?}; lone recruit {:?}", v.0, v.1, one(Rank::Regular).0, one(Rank::Recruit).0);
        assert!(v.0.unwrap() < 0.5 && v.1.unwrap() < 8.0);
        assert_eq!((one(Rank::Regular).0, one(Rank::Recruit).0), (None, None), "too far for them");
        let six: Vec<_> = (0..6).map(|i| (Vec3::new(i as f32 * 2.0 - 5.0, 0.0, -10.0 - i as f32 * 0.1), south, Rank::Elite)).collect();
        let (_, ring, most, runs) = alarm_yard(&six, at, ON, 105, None);
        println!("ALARM six veterans: at most {most} runs, {runs} ticket(s), rings after {ring:?} s");
        assert!(most == 1 && runs == 1 && ring.is_some());
        // The runner is shot after 2 s: the next man starts, four seconds later or more.
        let (_, ring, most, runs) = alarm_yard(&six, at, ON, 999, Some(2.0));
        println!("ALARM the runner dies: at most {most} at once, {runs} tickets, rings {ring:?}");
        assert!(most == 1 && runs >= 2);
    }

    // ------------------------------------------------ rows after gate 6.1 (closed until the parent opens them)

    fn two(d: f32, rows: Rows) -> Bench {
        // Man 0 looks along -z at man 1, `d` m away; man 2 stands 6 m to the side and looks away.
        Bench::new(&[(Vec3::ZERO, 0.0, Rank::Regular), (Vec3::new(0.0, 0.0, -d), 0.0, Rank::Regular), (Vec3::new(6.0, 0.0, 3.0), std::f32::consts::PI, Rank::Regular)], &[], 1.0, rows, true)
    }

    #[test]
    fn a_body_is_walked_to_and_checked_by_one_man() {
        let mut b = two(8.0, LATER);
        b.w.resource_mut::<AiWorld>().no_posts = true;
        let e = b.man(1);
        b.w.get_mut::<Health>(e).unwrap().alive = false;
        let (mut noticed, mut told, mut kneel) = (None, None, None);
        while b.t < 15.0 && told.is_none() {
            b.away();
            let (m, act, six, _) = b.brain(0);
            if act == Activity::CheckBody && noticed.is_none() {
                noticed = Some(b.t);
                assert!(m.state <= Alert::Searching, "a clue, no alarm yet");
            }
            if six.check.is_some_and(|c| c.t > 0.0) && kneel.is_none() {
                kneel = Some(b.t);
            }
            assert!(b.ai().claims.len() <= 1);
            if m.state == Alert::Alerted {
                told = Some(b.t);
            }
        }
        for _ in 0..10 {
            b.away();
        }
        println!("BODY dead 8 m away: noticed {noticed:?}, kneels {kneel:?}, knows {told:?}; the other man {:?}", b.brain(2).0.state);
        let (n, k, t) = (noticed.unwrap(), kneel.unwrap(), told.unwrap());
        assert!((0.45..0.7).contains(&n) && k - n > 2.0 && (t - k - 2.0).abs() < 0.15);
        assert_eq!((b.brain(2).0.state, b.ai().bodies_checked), (Alert::Alerted, 1), "he heard the shout");
        // Row off: wave 5, at once and from afar.
        let mut b = two(8.0, ON);
        let e = b.man(1);
        b.w.get_mut::<Health>(e).unwrap().alive = false;
        (0..4).for_each(|_| b.away());
        assert_eq!(b.brain(0).0.state, Alert::Alerted);
    }

    #[test]
    fn a_sleeper_is_shaken_awake_and_warned() {
        let mut b = two(5.0, LATER);
        b.w.resource_mut::<AiWorld>().no_posts = true;
        b.set(1, CondKind::Asleep);
        let (mut woke, mut up) = (None, None);
        while b.t < 20.0 && up.is_none() {
            b.away();
            let e = b.man(1);
            if woke.is_none() && b.w.get::<ConditionC>(e).unwrap().kind == CondKind::Fine {
                woke = Some(b.t);
            }
            if b.brain(1).0.state == Alert::Searching {
                up = Some(b.t);
            }
        }
        println!("SLEEPER 5 m away: awake {woke:?}, searching {up:?}, the finder {:?}", b.brain(0).0.state);
        assert!((up.unwrap() - woke.unwrap() - 3.0).abs() < 0.2 && woke.unwrap() > 6.0);
        assert!(b.brain(0).0.state <= Alert::Searching, "nobody died: no alarm");
    }

    #[test]
    fn held_alerts_stunned_puzzles_and_stops_the_mind() {
        for (kind, want) in [(CondKind::Held, Alert::Alerted), (CondKind::Stunned, Alert::Searching)] {
            let mut b = two(8.0, LATER);
            b.set(1, kind);
            let mut t = None;
            while b.t < 3.0 && t.is_none() {
                b.away();
                t = (b.brain(0).0.state == want).then_some(b.t);
            }
            println!("TROUBLE {kind:?}: {want:?} after {t:?}");
            assert!(t.is_some_and(|t| (0.45..0.8).contains(&t)), "{kind:?} {t:?}");
            // Rows closed: nothing to see.
            let mut b = two(8.0, ON);
            b.set(1, kind);
            (0..120).for_each(|_| b.away());
            assert_eq!(b.brain(0).0.state, Alert::Unaware);
        }
        // The stunned man looks straight at the agent for two seconds and learns nothing.
        let mut b = two(8.0, LATER);
        b.set(0, CondKind::Stunned);
        (0..120).for_each(|_| b.tick(Vec3::new(1.0, 0.0, -5.0), Vec3::X, Vec3::ZERO));
        assert_eq!((b.brain(0).0.state, b.brain(0).0.level), (Alert::Unaware, 0.0));
    }

    /// The gun is shot out of his hands; another one lies 4 m to his left.
    fn disarmed(rank: Rank, agent: Vec3, aim: bool, gun: bool, roll: f32) -> (Vec<co_ai::disarm::Plan>, Option<f32>, Bench) {
        let mut b = Bench::new(&[(Vec3::ZERO, 0.0, rank)], &[], 1.0, LATER, false);
        b.w.resource_mut::<AiWorld>().no_posts = true;
        b.w.resource_mut::<NavRes>().grid = Some(NavGrid::build(Vec3::new(-40.0, -1.0, -40.0), Vec3::new(40.0, 8.0, 40.0), &[], NavParams::default()));
        (0..6).for_each(|_| b.tick(agent, Vec3::ZERO, Vec3::ZERO));
        if gun {
            b.w.spawn((GroundWeapon { weapon: "p9".into(), rounds: 8, at_rest: true, ..default() }, Transform::from_xyz(-4.0, 0.02, 0.0)));
        }
        b.w.send_event(Disarmed { victim: EntityId(100), by: EntityId(1), pos: Vec3::Y, dir: Vec3::Z, weapon: "ar762".into(), broken: false });
        let (t0, mut plans, mut armed) = (b.t, vec![], None);
        while b.t - t0 < 9.0 && armed.is_none() {
            if aim {
                let mut a = b.w.get_mut::<AimState>(b.agent).unwrap();
                (a.ads, a.target_point) = (1.0, Vec3::Y * 1.2);
            }
            b.tick(agent, Vec3::ZERO, Vec3::ZERO);
            b.conditions();
            let w = b.brain(0).2;
            if let Some(p) = w.dis.as_ref().and_then(|d| d.plan) {
                if plans.last() != Some(&p) {
                    plans.push(p);
                }
                if p == co_ai::disarm::Plan::Surrender {
                    break;
                }
            }
            if w.dis.is_none() && b.t - t0 > 0.1 {
                armed = Some(b.t - t0);
            }
            if b.t - t0 < 0.05 {
                let mut q = b.w.query::<&mut Brain>();
                if let Some(d) = q.single_mut(&mut b.w).unwrap().w6.dis.as_mut() {
                    d.roll = roll;
                }
            }
        }
        (plans, armed, b)
    }

    #[test]
    fn a_man_without_a_gun_decides() {
        use co_ai::disarm::Plan;
        let far = Vec3::new(0.0, 0.0, -14.0);
        let (p, t, mut b) = disarmed(Rank::Regular, far, false, true, 0.9);
        println!("DISARMED regular, gun 4 m, agent 14 m: {p:?}, armed again after {t:?}");
        assert!(matches!(p[..], [Plan::Rearm(0)]) && t.is_some_and(|t| (2.5..5.0).contains(&t)));
        assert_eq!(b.w.query::<&GroundWeapon>().iter(&b.w).count(), 0, "it is in his hands");
        let (p, t, _) = disarmed(Rank::Elite, far, false, false, 0.9);
        println!("DISARMED veteran, no gun: {p:?}, second pistol after {t:?}");
        assert!(p == [Plan::Backup] && t.is_some_and(|t| (2.0..2.6).contains(&t)));
        let near = Vec3::new(0.0, 0.0, -6.0);
        let (p, t, mut b) = disarmed(Rank::Recruit, near, true, true, 0.3);
        println!("DISARMED recruit under the gun at 6 m: {p:?}");
        assert!(p == [Plan::Surrender] && t.is_none());
        let e = b.man(0);
        (0..5).for_each(|_| {
            b.tick(near, Vec3::ZERO, Vec3::ZERO);
            b.conditions();
        });
        assert_eq!(b.w.get::<ConditionC>(e).unwrap().kind, CondKind::Surrendered);
        let shots = b.ai().shots_fired;
        // The agent leaves: 20 s later he is up again and does not give up a second time.
        let t0 = b.t;
        while b.w.get::<ConditionC>(e).unwrap().kind == CondKind::Surrendered && b.t - t0 < 30.0 {
            b.away();
        }
        println!("DISARMED left alone: up after {:.1} s, shots {shots}", b.t - t0);
        assert!((b.t - t0 - 20.0).abs() < 0.3 && shots == 0 && b.brain(0).2.dis.unwrap().freed);
        // The same man grabbed on his knees and let go: he acts again instead of kneeling for ever.
        let (_, _, mut b) = disarmed(Rank::Recruit, near, true, false, 0.3);
        (0..5).for_each(|_| {
            b.tick(near, Vec3::ZERO, Vec3::ZERO);
            b.conditions();
        });
        let e = b.man(0);
        b.w.entity_mut(e).insert(ConditionC::default());
        (0..60).for_each(|_| b.tick(near, Vec3::ZERO, Vec3::ZERO));
        let d = b.brain(0).2.dis.unwrap();
        assert!(d.freed && d.plan != Some(Plan::Surrender), "{d:?}");
    }

    /// S3: the bush that hides a guard from the agent hides the agent from him, except from close by and once they fight.
    #[test]
    fn leaves_hide_the_agent_too() {
        // A mound 6 m across round the agent; the guard looks at him from `d` metres. (highest sight score, state, frames denied) after 6 s.
        let run = |d: f32, rows: Rows, plant: bool, fights: bool| {
            let g = Vec3::new(0.0, 0.0, -d);
            let mut b = Bench::new(&[(g, std::f32::consts::PI, Rank::Regular)], &[], 1.0, rows, true);
            if plant && rows.s3 {
                b.w.resource_mut::<AiWorld>().foliage.0.push(sn::foliage::Clump { center: Vec3::Y * 0.6, half: Vec3::new(3.0, 1.6, 3.0), rot: Quat::IDENTITY });
            }
            if fights {
                let mut q = b.w.query::<&mut Brain>();
                q.single_mut(&mut b.w).unwrap().mind.fight();
            }
            while b.t < 6.0 {
                b.tick(Vec3::ZERO, Vec3::X * 1.0, g);
            }
            (b.ai().sight_peak, b.brain(0).0.state, b.ai().leaf_denied)
        };
        let (open, hidden, off) = (run(12.0, ON, false, false), run(12.0, ON, true, false), run(12.0, Rows { s3: false, ..ON }, true, false));
        let (near, fight) = (run(2.5, ON, true, false), run(12.0, ON, true, true));
        println!("LEAVES open {open:?} hidden {hidden:?} row off {off:?} from 2.5 m {near:?} in combat {fight:?}");
        assert!(open.1 >= Alert::Searching && open.2 == 0 && off == open);
        assert!(hidden.1 == Alert::Unaware && hidden.0 < 0.04 && hidden.2 > 300);
        assert!(near.1 >= Alert::Searching && near.2 == 0);
        assert!(fight.1 == Alert::Combat && fight.0 > 0.1, "he keeps his eyes on the spot");
    }

    /// Shot and strike in one frame, either order: he turns to the shooter if he can hear him, to the strike if he cannot.
    #[test]
    fn he_turns_to_the_shooter_not_to_the_hole() {
        let (shooter, hole) = (Vec3::new(-14.0, 1.4, 0.0), Vec3::new(3.0, 1.0, 0.0));
        let run = |shot: f32, late: u32, swap: bool| {
            let mut b = Bench::new(&[(Vec3::ZERO, 0.0, Rank::Regular)], &[], 1.0, ON, true);
            let far = Vec3::new(0.0, 0.0, 200.0);
            (0..5).for_each(|_| b.tick(far, Vec3::ZERO, Vec3::ZERO));
            let bang = SimEvent(GameEvent::Noise { pos: shooter, loudness: shot, kind: NoiseKind::Gunshot, source: EntityId(1) });
            let hit = SimEvent(GameEvent::Noise { pos: hole, loudness: 0.3, kind: NoiseKind::Impact, source: EntityId(1) });
            for n in 0..90 {
                let mut now = vec![];
                if n == 0 {
                    now.push(bang.clone());
                }
                if n == late {
                    now.push(hit.clone());
                }
                if swap {
                    now.reverse();
                }
                now.into_iter().for_each(|e| {
                    b.w.send_event(e);
                });
                b.tick(far, Vec3::ZERO, Vec3::ZERO);
            }
            let yaw = { let e = b.man(0); b.w.get::<Kinematics>(e).unwrap().body_yaw };
            let off = |p: Vec3| chal::off(yaw, sn::yaw_toward(p.with_y(0.0))).abs().to_degrees();
            (b.brain(0).0.last_known, off(shooter), off(hole))
        };
        for (late, swap) in [(0, false), (0, true), (6, false)] {
            let r = run(1.0, late, swap);
            println!("SHOT heard, strike {late} frames later, strike first {swap}: {r:.1?}");
            assert!(r.0 == Some(shooter) && r.1 < 10.0, "{r:?}");
        }
        let r = run(0.02, 0, false);
        println!("SHOT too quiet: {r:.1?}");
        assert!(r.0 == Some(hole) && r.2 < 10.0, "{r:?}");
        let r = run(1.0, 80, false);
        assert_eq!(r.0, Some(hole), "a noise of its own, a second later");
    }

    /// LANES3 item 4: a man who gave up and is let go runs away and tells nobody; one who tears himself loose may still ring.
    #[test]
    fn a_released_prisoner_flees_and_rings_nothing() {
        use co_ai::disarm::Plan;
        let near = Vec3::new(0.0, 0.0, -6.0);
        // `by`: whose word frees him.
        let run = |by: u32| {
            let (_, _, mut b) = disarmed(Rank::Recruit, near, true, false, 0.3);
            b.w.spawn((InteractiveC { id: 7, kind: co_world::InteractiveKind::Alarm, on: true, hp: 10.0, links: vec![] }, GlobalTransform::from_xyz(-6.0, 1.4, 0.0)));
            (0..5).for_each(|_| {
                b.tick(near, Vec3::ZERO, Vec3::ZERO);
                b.conditions();
            });
            let e = b.man(0);
            assert_eq!(b.w.get::<ConditionC>(e).unwrap().kind, CondKind::Surrendered);
            let combat_before = b.ai().chal_skipped;
            // Grabbed, then freed with a shove (`knife/run.rs`, `kick_reactions`).
            b.set(0, CondKind::Held);
            (0..30).for_each(|_| b.tick(near, Vec3::ZERO, Vec3::ZERO));
            b.w.send_event(ConditionRequest { victim: EntityId(100), kind: CondKind::Fine, seconds: 0.0, by: Some(EntityId(by)) });
            b.w.entity_mut(e).insert(ConditionC::default()).remove::<Puppet>();
            b.w.get_mut::<Brain>(e).unwrap().boot = Some((Vec3::new(0.0, 1.0, -0.8), true));
            let (t0, mut worst, mut alarm_cause, mut voices) = (b.t, Alert::Unaware, false, 0);
            let mut cur = b.w.resource::<Events<SimEvent>>().get_cursor_current();
            while b.t - t0 < 30.0 {
                b.tick(near, Vec3::X, Vec3::ZERO);
                b.w.resource_mut::<Events<ConditionRequest>>().clear();
                worst = worst.max(b.brain(0).0.state);
                alarm_cause |= b.w.get::<Awareness>(e).unwrap().cause == "alarm";
                voices += cur.read(b.w.resource::<Events<SimEvent>>()).filter(|x| matches!(x.0, GameEvent::Noise { kind: NoiseKind::Voice, .. })).count();
            }
            let gone = b.w.get::<Transform>(e).unwrap().translation.distance(near);
            let d = b.brain(0).2.dis.unwrap();
            (b.ai().alarm_raised, alarm_cause, worst, voices, gone, d.plan, b.ai().chal_skipped - combat_before, b.ai().alarm_runs)
        };
        let free = run(1);
        println!("RELEASED by the agent: rang {}, cause alarm {}, worst {:?}, shouts {}, {:.0} m away, plan {:?}", free.0, free.1, free.2, free.3, free.4, free.5);
        assert!(!free.0 && !free.1 && free.2 <= Alert::Searching && free.3 == 0 && free.4 > 20.0 && free.5 == Some(Plan::Flee) && free.6 == 0 && free.7 == 0, "{free:?}");
        let loose = run(100);
        println!("TORE LOOSE: rang {}, worst {:?}, plan {:?}, runs {}", loose.0, loose.2, loose.5, loose.7);
        assert!(loose.0 && loose.7 == 1, "{loose:?}");
    }

    /// WORLD2: at 12 frames a second the guards must live as fast as the agent once I3 is on; with it off nothing changes.
    #[test]
    fn guards_do_not_lose_time_on_long_frames() {
        let lived = |frame: f32, off: bool| (0..(60.0 / frame) as u32).map(|_| guard_dt(frame, off)).sum::<f32>();
        assert!((lived(0.08, false) - 60.0).abs() < 0.1 && lived(0.08, true) < 38.0);
        assert_eq!((guard_dt(0.02, true), guard_dt(0.02, false), guard_dt(1.0, false)), (0.02, 0.02, 0.1));
    }

    /// Seen on M5: the dog stood before the agent while its handler opened the clip, and a guard's round hit it.
    #[test]
    fn nobody_shoots_through_his_own_dog() {
        let (eye, chest) = (Vec3::new(0.0, 1.6, 0.0), Vec3::new(0.0, 1.25, -10.0));
        assert!(!dog_on_the_line(eye, chest, Vec3::new(0.0, 0.0, -1.0)), "pulling at the shooter's own feet: the round goes over it");
        assert!(!dog_on_the_line(eye, chest, Vec3::new(1.5, 0.0, -8.0)));
        assert!(!dog_on_the_line(eye, chest, Vec3::new(0.0, -4.0, -8.0)), "a floor below");
        let at = Vec3::new(0.0, 0.0, -9.0);
        let shots = |dog: Option<Vec3>| {
            let mut b = Bench::new(&[(Vec3::ZERO, 0.0, Rank::Elite)], &[], 1.0, LATER, false);
            for _ in 0..720 {
                b.w.resource_mut::<AiWorld>().dogs = dog.into_iter().collect();
                b.tick(at, Vec3::ZERO, Vec3::ZERO);
            }
            (b.ai().shots_fired, b.ai().dog_holds)
        };
        let (free, held) = (shots(None), shots(Some(at + Vec3::Z * 1.2)));
        println!("DOG LINE without {free:?}, with a dog before the agent {held:?}");
        assert!(free.0 > 0 && free.1 == 0 && held.0 == 0 && held.1 > 0);
    }

    /// BRAIN's open end: he ran at the agent and then stood there. Now he shoves: a warning, a hit that costs health and balance, a
    /// miss for whoever steps away in time, and never the last of the agent's health.
    #[test]
    fn an_unarmed_man_who_charges_can_hurt() {
        let near = Vec3::new(0.0, 0.0, -2.4);
        // `dodge`: the agent backs off as soon as the arms are drawn back.
        let fight = |dodge: bool, hp: f32| {
            let mut b = Bench::new(&[(Vec3::ZERO, 0.0, Rank::Regular)], &[], 1.0, LATER, false);
            b.w.resource_mut::<AiWorld>().no_posts = true;
            b.w.resource_mut::<NavRes>().grid = Some(NavGrid::build(Vec3::new(-40.0, -1.0, -40.0), Vec3::new(40.0, 8.0, 40.0), &[], NavParams::default()));
            let agent = b.agent;
            b.w.get_mut::<Health>(agent).unwrap().hp = hp;
            (0..6).for_each(|_| b.tick(near, Vec3::ZERO, Vec3::ZERO));
            b.w.send_event(Disarmed { victim: EntityId(100), by: EntityId(1), pos: Vec3::Y, dir: Vec3::Z, weapon: "ar762".into(), broken: true });
            let (mut at, mut first, mut stuns, mut seen) = (near, None, 0, b.w.resource::<Events<SimEvent>>().get_cursor_current());
            let t0 = b.t;
            while b.t - t0 < 8.0 {
                let swing = b.brain(0).2.dis.as_ref().and_then(|d| d.blow.t);
                if dodge && swing.is_some_and(|t| (0.15..0.6).contains(&t)) {
                    at.z -= 2.6 * TICK;
                }
                b.tick(at, Vec3::ZERO, Vec3::ZERO);
                let hits: Vec<GameEvent> = seen.read(b.w.resource::<Events<SimEvent>>()).map(|e| e.0.clone()).filter(|e| matches!(e, GameEvent::BodyHit { .. })).collect();
                for h in hits {
                    if let GameEvent::BodyHit { victim, shooter, damage, .. } = h {
                        assert_eq!((victim, shooter), (EntityId(1), EntityId(100)));
                        first.get_or_insert(b.t - t0);
                        b.w.get_mut::<Health>(agent).unwrap().hp -= damage;
                    }
                }
                stuns += b.w.resource_mut::<Events<ConditionRequest>>().drain().filter(|r| r.victim == EntityId(1) && r.kind == CondKind::Stunned).count();
            }
            (b.w.get::<Health>(agent).unwrap().hp, first, stuns, b.ai().blows, b.ai().shots_fired)
        };
        let (hp, first, stuns, blows, shots) = fight(false, 100.0);
        println!("MELEE stands still: hp {hp}, first after {first:?}, {blows} blows, {stuns} staggers asked");
        assert!((60.0..95.0).contains(&hp) && stuns as u32 == blows && blows >= 2 && shots == 0);
        assert!(first.unwrap() > co_ai::disarm::DISARM_SHOCK_S + co_ai::disarm::BLOW_WINDUP_S, "he is warned");
        let (hp, _, stuns, blows, _) = fight(true, 100.0);
        println!("MELEE steps back each time: hp {hp}, {blows} blows");
        assert!(hp == 100.0 && stuns == 0 && blows >= 1);
        let (hp, ..) = fight(false, 30.0);
        assert_eq!(hp, co_ai::disarm::BLOW_SPARE_HP);
    }

    #[test]
    fn a_scene_gathers_plays_and_stops_for_a_noise() {
        let mut b = Bench::new(&[(Vec3::ZERO, 0.0, Rank::Regular), (Vec3::new(4.0, 0.0, 0.0), 0.0, Rank::Regular)], &[], 0.1, LATER, true);
        b.w.resource_mut::<AiWorld>().no_posts = true;
        let who = |bot, x: f32, yaw| co_world::SceneActor { bot, at: Vec3::new(x, 0.0, -3.0), yaw };
        let beat = |actor, t, dur, act| co_world::SceneBeat { actor, t, dur, act, hand: None, prop: None };
        let def = co_world::SceneDef { id: 1, name: "t".into(), actors: vec![who(0, 0.0, 0.0), who(1, 1.0, 1.0)], beats: vec![beat(0, 0.0, 4.6, co_world::SceneAct::LightUp), beat(1, 5.0, 3.0, co_world::SceneAct::Talk)], loop_s: 9.0, gap_s: 4.0, opening: [0.0, 5.0], why: String::new(), word: None };
        b.w.resource_mut::<AiWorld>().scenes = vec![six::Scene::new(def)];
        let mut start = None;
        while b.t < 15.0 && start.is_none() {
            b.away();
            start = matches!(b.ai().scenes[0].phase, six::Phase::Play(_)).then_some(b.t);
        }
        (0..180).for_each(|_| b.away());
        let w = b.brain(0).2;
        println!("SCENE plays after {start:?}; act {:?}, night eyes gone for {:.1} s", w.acts[1].map(|a| a.act), w.night_blind);
        assert!(start.is_some() && w.acts[1].is_some_and(|a| a.act == co_motion::idle::Act::LightUp) && w.night_blind > 2.0);
        b.w.send_event(SimEvent(GameEvent::Noise { pos: Vec3::new(5.0, 1.0, -8.0), loudness: 1.0, kind: NoiseKind::Impact, source: EntityId(1) }));
        (0..3).for_each(|_| b.away());
        let (m, act, w, _) = b.brain(0);
        println!("SCENE after a noise: {:?} {act:?}, act {:?}", m.state, w.acts[1].is_some());
        assert!(m.state > Alert::Unaware && w.acts.iter().all(|a| a.is_none()));
    }

    #[test]
    fn he_fetches_his_hat() {
        use super::super::hats::{LooseHat, WearHat};
        for (rows, want) in [(LATER, true), (ON, false)] {
            let mut b = Bench::new(&[(Vec3::ZERO, 0.0, Rank::Regular)], &[], 1.0, rows, true);
            b.w.resource_mut::<AiWorld>().no_posts = true;
            let owner = b.man(0);
            let hat = b.w.spawn((LooseHat { owner, at_rest: true }, Transform::from_xyz(5.0, 0.05, 2.0))).id();
            while b.t < 10.0 && b.w.get::<WearHat>(hat).is_none() {
                b.away();
            }
            println!("HAT row {want}: back on after {:.1} s", b.t);
            assert_eq!(b.w.get::<WearHat>(hat).is_some(), want);
        }
    }

    /// Nobody stands in the open and empties his magazine at 4 m (M5): with cover in reach every rank goes there after his
    /// first aimed burst.
    #[test]
    fn no_rank_keeps_firing_from_the_open() {
        let block = Aabb::new(Vec3::new(3.0, 0.0, -9.6), Vec3::new(5.0, 1.3, -8.8));
        for r in [Rank::Recruit, Rank::Regular, Rank::Elite] {
            let mut b = Bench::new(&[(Vec3::new(0.0, 0.0, -5.0), std::f32::consts::PI, r)], &[block], 1.0, ON, false);
            let boxes = [block];
            b.w.resource_mut::<NavRes>().grid = Some(NavGrid::build(Vec3::new(-30.0, -1.0, -30.0), Vec3::new(30.0, 8.0, 30.0), &boxes, NavParams::default()));
            b.w.resource_mut::<AiWorld>().no_posts = true;
            let (mut open, mut left) = (0, None);
            while b.t < 12.0 && left.is_none() {
                b.tick(Vec3::ZERO, Vec3::X * 1.0, Vec3::new(0.0, 0.0, -5.0));
                let (_, act, ..) = b.brain(0);
                open = b.ai().fire_aimed;
                if open > 0 && matches!(act, Activity::TakeCover | Activity::Peek | Activity::Hide) {
                    left = Some(b.t);
                }
            }
            println!("OPEN {r:?}: {open} aimed rounds, then to cover at {left:?}");
            assert!(left.is_some() && open <= 4, "{r:?}");
        }
    }
}
