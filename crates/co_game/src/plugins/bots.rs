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
use co_ai::{Alert, Mind, MindParams, Occluder, Stimuli};
use co_core::events::NoiseKind;
use co_core::{Aabb, EntityId, GameEvent, MaterialId, Ray, RayHit, Rng};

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
            .init_gizmo_group::<AiGizmos>()
            .add_systems(Startup, (spawn_bots, setup_ai_gizmos))
            .add_systems(Update, (nav_sync, light_levels, entrance_squads, entering_move, test_kicks, kick_reactions, brain, boss_brain, death_topple, ai_telemetry, nav_debug_draw).chain().in_set(CoSet::Ai));
    }
}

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
}

/// Shared AI scratch (re-used buffers, no per-frame allocation once warm).
#[derive(Resource, Default)]
pub struct AiWorld {
    pub alarm_raised: bool,
    pub alarm_raised_at: Option<f32>,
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
    pub activity_counts: [u32; 10],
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
    /// Shots fired: (sum of distances, count) per `ArmClass` (pistol, smg, shotgun, rifle, mg, sniper, unarmed).
    pub fire_dist: [(f64, u32); 7],
    /// Wave 4 (H8). `CO_AI_H8=0` = V3 rules (no fair-fire, desk-height cover ignored, fire while running to cover).
    h8_off: bool,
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
    for (i, (pos, yaw, pts)) in spawns.bots.iter().enumerate() {
        let (role, slot) = def.as_ref().and_then(|d| d.bots.get(i)).map_or((Role::Guard, 1), |b| (Role::parse(&b.role), b.weapon_slot));
        let ctx = SpawnCtx { year, passive, pistol_level };
        ai.spawn_ctx = Some(ctx);
        spawn_bot(&mut commands, &ctx, i, 100 + i as u32, *pos, *yaw, pts, role, slot);
    }
}

/// Era / level facts every spawned bot needs (level bots at Startup, entrance squads later).
#[derive(Clone, Copy, Debug)]
pub struct SpawnCtx {
    pub year: u32,
    pub passive: bool,
    pub pistol_level: bool,
}

/// Spawn one bot (index `i` seeds tint/body/rng; `id` = actor id). Returns the entity for extra components.
#[allow(clippy::too_many_arguments)]
fn spawn_bot(commands: &mut Commands, ctx: &SpawnCtx, i: usize, id: u32, pos: Vec3, yaw: f32, pts: &[Vec3], role: Role, slot: u8) -> Entity {
    let (year, passive, pistol_level) = (ctx.year, ctx.passive, ctx.pistol_level);
    let (pos, yaw) = (&pos, &yaw);
    let pts = pts.to_vec();
    let pts = &pts;
    let tint = [Color::srgb(0.45, 0.38, 0.25), Color::srgb(0.35, 0.36, 0.33), Color::srgb(0.5, 0.18, 0.15)][i % 3];
    let mut sk = skill::skill(role);
    let armed_role = sk.fires;
    if passive {
        sk.fires = false;
    }
    let wid = skill::role_weapon_id(role, year, slot);
    let (mut weapon, wname) = weapon_from_catalogue(wid, i);
    let class = if armed_role { if role == Role::Heavy { ArmClass::Mg } else { arm_class(wid) } } else { ArmClass::Unarmed };
    weapon.burst = skill::burst_len(weapon.burst, &sk);
    let outfit = if role == Role::Civilian { Color::srgb(0.62, 0.55, 0.42) } else { tint };
    commands.spawn((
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
            },
        ),
    )).id()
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

/// Build the nav grid once the level's solids exist; afterwards rebuild only the
/// columns under solids whose box or `alive` flag changed (destruction).
fn nav_sync(solids: Res<WorldSolids>, mut nav: ResMut<NavRes>) {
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
        nav.live.extend(solids.solids.iter().filter(|s| s.alive).map(|s| s.aabb));
        nav.grid = Some(NavGrid::build(min, max, &nav.live, NavParams { max_plan_us: 1000.0, ..NavParams::default() }));
        nav.prev.clear();
        nav.prev.extend(solids.solids.iter().map(|s| (s.aabb, s.alive)));
        nav.build_ms = t0.elapsed().as_secs_f64() * 1e3;
        return;
    }
    if !solids.is_changed() {
        return;
    }
    let t0 = std::time::Instant::now();
    nav.cur.clear();
    nav.cur.extend(solids.solids.iter().map(|s| (s.aabb, s.alive)));
    if let Some(region) = nav::changed_region(&nav.prev, &nav.cur) {
        nav.live.clear();
        nav.live.extend(solids.solids.iter().filter(|s| s.alive).map(|s| s.aabb));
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

/// The whole bot brain: read the bus, perceive, think, act, fire.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn brain(
    time: Res<Time>,
    solids: Res<WorldSolids>,
    mut events: ResMut<Events<SimEvent>>,
    mut cursor: Local<EventCursor<SimEvent>>,
    mut ai: ResMut<AiWorld>,
    mut navr: ResMut<NavRes>,
    player_q: Query<(&Actor, &Transform, &Kinematics, &StealthSignature, &Health, Option<&HitboxSet>), (With<Player>, Without<Bot>)>,
    mut bots: Query<(&Actor, &mut Transform, &mut Kinematics, &mut AimState, &mut Awareness, &mut Brain, &Health, &Stress, &StealthSignature), (With<Bot>, Without<Player>, Without<Entering>)>,
    alarms: Query<(&InteractiveC, &GlobalTransform)>,
    spawns: Res<SpawnPoints>,
    cam_q: Query<(&GlobalTransform, &Projection), With<MainCamera>>,
) {
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs().min(0.05);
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
        ai.solids.extend(solids.solids.iter().filter(|s| s.alive).map(|s| s.aabb));
    }
    let occ = Occ(&solids);
    let mp = MindParams::default();

    // --- Player snapshot (first `Player`; NET's remote actors must not carry `Player`).
    let player = player_q.iter().next();
    let pid = player.map(|p| p.0.id);

    // --- Bus: noises, hits, near misses (read without collecting into a new Vec).
    ai.noises.clear();
    ai.hits.clear();
    ai.near.clear();
    ai.player_hits.clear();
    if ai.frame <= 2 {
        ai.h8_off = std::env::var("CO_AI_H8").is_ok_and(|v| v == "0");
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
            GameEvent::BodyHit { victim, shooter, pos, dir, part, energy_j, .. } => {
                ai.hits.push((victim, pos - dir * 8.0, dir, energy_j, part.region() == co_core::BodyRegion::Head));
                if Some(victim) == pid && shooter != victim {
                    ai.player_hits.push(shooter);
                }
            }
            GameEvent::SmokeDeployed { pos, radius, seconds } => {
                ai.smoke.add(pos, radius, seconds, now);
                ai.smoke_events += 1;
            }
            GameEvent::NearMiss { victim, .. } => ai.near.push(victim),
            _ => {}
        }
    }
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

    // --- Bot snapshot (corpses, callouts, avoidance).
    ai.snaps.clear();
    ai.positions.clear();
    for (a, tf, _, _, _, br, h, _, sig) in bots.iter() {
        ai.snaps.push(Snap { id: a.id.0, pos: tf.translation, alive: h.alive, light: sig.light_level, last_known: br.mind.last_known });
        if h.alive {
            ai.positions.push(tf.translation);
        }
    }
    ai.alarms.clear();
    for (ic, g) in &alarms {
        if ic.kind == co_world::InteractiveKind::Alarm && ic.hp > 0.0 {
            ai.alarms.push((g.translation(), ic.id));
        }
    }
    let mut alarm_fresh = ai.alarm_raised_at.is_some_and(|t| now - t < 0.5);
    let mut alarm_any = ai.alarm_raised_at.map(|_| ai.alarms.first().map_or(ppos, |a| a.0));
    if let (Some(at), false) = (ai.test_alarm_at, ai.test_alarm_done) {
        if now >= at && palive {
            ai.test_alarm_done = true;
            alarm_fresh = true;
            alarm_any = Some(ppos);
        }
    }
    ai.activity_counts = [0; 10];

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
        ai.no_posts = std::env::var("CO_AI_NO_POSTS").is_ok_and(|v| v == "1");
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

    for (actor, mut tf, mut k, mut aim, mut aw, mut br, hp, stress, _) in bots.iter_mut() {
        if !hp.alive {
            stop(&mut k);
            continue;
        }
        let br = &mut *br;
        let me = actor.id;
        let stance = map_stance(k.stance);
        let eye = tf.translation + Vec3::Y * stance.eye_height();
        let sk = br.skill;
        let vp = VisionParams { max_range: VisionParams::default().max_range * sk.sight_mult, ..VisionParams::default() };
        let mut s = Stimuli::default();

        // Sight of the player.
        if palive {
            let tv = sn::TargetView { points: &pts, center: pchest, visibility: tv_vis, light: tv_light, speed: pspeed };
            let sight = sn::see_smoked(eye, br.gaze_yaw, &vp, &tv, &occ, &ai.smoke, now);
            if ai.smoke.active(now) > 0 {
                // Smoke accounting: detections the clouds denied, and (must stay 0) detections through >= 1 m of full smoke on every ray.
                if sight.score <= mp.sight_floor && sn::see(eye, br.gaze_yaw, &vp, &tv, &occ).score > mp.sight_floor {
                    ai.smoke_denied += 1;
                }
                if sight.score > mp.sight_floor && pts.iter().all(|q| ai.smoke.depth(eye, *q, now) >= 1.0) {
                    ai.smoke_seen_through += 1;
                }
            }
            s.sight = sight.score;
            ai.sight_max = ai.sight_max.max(sight.score);
            s.sight_pos = Some(ppos);
            if foot_loud > 0.0 && eye.distance(ppos) < sn::audible_radius(foot_loud) {
                s.hear_cont = sn::hear(eye, ppos + Vec3::Y * 0.1, foot_loud, &occ) * sk.hearing_mult;
                s.hear_pos = Some(ppos);
            }
        }
        // Bus noises.
        br.foot_hold -= dt;
        for &(pos, loud, kind, src) in &ai.noises {
            if src == me {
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
                    s.hear_pos = Some(if Some(src) == pid { ppos } else { pos });
                    ai.cracks_near += 1;
                    continue;
                }
            }
            let h = sn::hear(eye, pos, loud, &occ) * sk.hearing_mult;
            if h <= 0.0 {
                continue;
            }
            if let Some(sn_) = ally {
                // A team-mate shouting or shooting: come and help.
                if matches!(kind, NoiseKind::Voice | NoiseKind::Gunshot) {
                    s.ally = Some((0.7, sn_.last_known.unwrap_or(sn_.pos)));
                }
            } else if matches!(kind, NoiseKind::Footstep | NoiseKind::Landing) {
                // Per-plant footsteps (MOTION2): each one counts as continuous hearing for 0.5 s.
                if h >= br.foot_heard || br.foot_hold <= 0.0 {
                    br.foot_heard = h;
                }
                br.foot_hold = 0.5;
                s.hear_pos = Some(pos);
                ai.footsteps_heard += 1;
            } else {
                s.hear_impulse = s.hear_impulse.max(h);
                s.hear_pos = Some(pos);
            }
        }
        if br.foot_hold > 0.0 {
            s.hear_cont = s.hear_cont.max(br.foot_heard);
            if s.hear_pos.is_none() {
                s.hear_pos = Some(ppos);
            }
        } else {
            br.foot_heard = 0.0;
        }
        br.crack_supp = (br.crack_supp - 0.25 * dt).max(0.0);
        br.flinch = (br.flinch - dt).max(0.0);
        for &(victim, from, dir, energy, head) in &ai.hits {
            if victim == me {
                s.hit = Some(if palive { ppos } else { from });
                // Hit reaction (behaviour side; MOTION3 animates flinch/stagger/head snap from the same BodyHit):
                // hold fire, break the burst, take a small root shove along the shot, look for cover.
                let f = FLINCH_S * if head { 1.7 } else { 1.0 };
                br.flinch = br.flinch.max(f);
                br.cooldown = br.cooldown.max(f);
                br.burst_left = br.weapon.burst;
                br.shove += dir.with_y(0.0).normalize_or_zero() * co_motion::hit::impulse_speed(energy);
                br.cover_age = 99.0;
                ai.flinches += 1;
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
            if sn::see_smoked(eye, br.gaze_yaw, &vp, &tv, &occ, &ai.smoke, now).score > 0.05 {
                br.corpses_seen.push(sn_.id);
                s.corpse = Some(sn_.pos);
            }
        }
        if alarm_fresh {
            s.alarm = alarm_any;
        }
        // Wave 5 (TACTICS4): an entrance squad just landed / a kick connected -> first thought.
        if let Some((p, alarm)) = br.boot.take() {
            if alarm {
                s.alarm = Some(p);
            } else {
                // "Something is up over there": a heard cue -> investigate / search (not combat until they SEE the agent).
                s.hear_impulse = s.hear_impulse.max(0.6);
                s.hear_pos = Some(p);
            }
        }

        br.heard = s.hear_cont.max(s.hear_impulse);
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
        if m.unseen_time > skill::RECONTACT_S {
            br.contact_bursts = 0;
        }

        // Nearest working alarm.
        let my_alarm = ai.alarms.iter().min_by(|a, b| a.0.distance_squared(tf.translation).total_cmp(&b.0.distance_squared(tf.translation))).copied();

        // Behaviour.
        let threat = m.last_known.unwrap_or(ppos);
        br.cover_age += dt;
        let mut opts = if ai.h8_off { beh::CoverOpts::V3 } else { beh::CoverOpts::default() };
        if !ai.h8_off {
            opts.avoid = br.avoid.filter(|(_, until)| now < *until).map(|(p, _)| p);
        }
        if br.role.armed() && m.state >= Alert::Alerted && (br.cover.is_none() || br.cover_threat.distance(threat) > 4.0) && br.cover_age > 1.0 && cover_budget > 0 {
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
        let bi = beh::BrainIn {
            state: m.state,
            state_time: m.state_time,
            seeing: m.seeing,
            health_frac: hp.hp / hp.max.max(1.0),
            suppression: supp,
            has_cover: br.cover.is_some(),
            at_cover,
            alarm_available: my_alarm.is_some() && !ai.alarm_raised,
            reached_last_known: br.reached_last_known,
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
        if act != br.activity && matches!(act, Activity::Flee) {
            br.flee_to = None;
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
                br.gaze_yaw = k.body_yaw;
            }
            Activity::Investigate => {
                if mover.go(&mut tf, &mut k, &mut br.nav, threat, 2.2, Gait::Walk) || tf.translation.distance(threat.with_y(tf.translation.y)) < 1.2 {
                    br.reached_last_known = true;
                    beh::fill_search_points(threat, 77 + br.index as u64 + (now as u64), 4, &mut br.search);
                    br.search_idx = 0;
                }
                br.gaze_yaw = k.body_yaw;
            }
            Activity::Search => {
                if br.search.is_empty() {
                    beh::fill_search_points(threat, 91 + br.index as u64, 4, &mut br.search);
                }
                let tgt = br.search[br.search_idx % br.search.len()];
                if br.wait > 0.0 {
                    br.wait -= dt;
                    stop(&mut k);
                } else if mover.go(&mut tf, &mut k, &mut br.nav, tgt, 2.0, Gait::Walk) {
                    br.search_idx += 1;
                    br.wait = 1.2;
                }
                br.gaze_yaw = k.body_yaw + 0.9 * (now * 1.3 + br.phase).sin();
            }
            Activity::RaiseAlarm => {
                if let Some((ap, aid)) = my_alarm {
                    let arrived = mover.go(&mut tf, &mut k, &mut br.nav, ap, 4.2, Gait::Run);
                    if (arrived || tf.translation.with_y(0.0).distance(ap.with_y(0.0)) < 1.6) && !ai.alarm_raised {
                        ai.alarm_raised = true;
                        ai.alarm_raised_at = Some(now);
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
        if k.stance != want_stance {
            k.stance = want_stance;
        }
        if k.stance == Stance::Crouch && k.gait != Gait::Idle {
            k.gait = Gait::Sneak;
        }
        tf.rotation = Quat::from_rotation_y(k.body_yaw);
        aim.yaw = br.gaze_yaw;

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
        if let (Some(v), true) = (view.as_ref(), br.role.armed() && (m.state == Alert::Combat || (m.state >= Alert::Alerted && m.seeing))) {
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
        let mut can_fire = sk.fires && palive && m.state == Alert::Combat && m.seeing && m.seen_time >= br.reaction.max(beh::MIN_REACTION) && exposed && br.cooldown <= 0.0 && br.reload_left <= 0.0;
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
                let fair_ok = ai.h8_off || (br.onscreen && br.view.fair());
                let pick = if fair_ok { skill::aim_point(br.role, br.contact_bursts, m.seen_time, pchest, phead, right, &mut br.rng) } else { fair::suppress_point(pchest, right, &mut br.rng) };
                if !fair_ok {
                    ai.fire_supp += 1;
                } else if !pick.warning {
                    ai.fire_aimed += 1;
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
                aim.pitch = dir.y.asin();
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
                if br.burst_left == 0 {
                    br.burst_left = br.weapon.burst;
                    br.cooldown += br.weapon.burst_pause;
                    br.contact_bursts += 1;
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
    navr.plans += mover.plans;
    navr.plans_frame = mover.plans;
    navr.plan_us = mover.plan_us;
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
const BOT_KEYS: [[&str; 10]; 12] = [
    ["ai_bot0_awareness", "ai_bot0_light", "ai_bot0_state", "ai_bot0_act", "ai_bot0_x", "ai_bot0_yaw", "ai_bot0_z", "ai_bot0_y", "ai_bot0_path", "ai_bot0_hear"],
    ["ai_bot1_awareness", "ai_bot1_light", "ai_bot1_state", "ai_bot1_act", "ai_bot1_x", "ai_bot1_yaw", "ai_bot1_z", "ai_bot1_y", "ai_bot1_path", "ai_bot1_hear"],
    ["ai_bot2_awareness", "ai_bot2_light", "ai_bot2_state", "ai_bot2_act", "ai_bot2_x", "ai_bot2_yaw", "ai_bot2_z", "ai_bot2_y", "ai_bot2_path", "ai_bot2_hear"],
    ["ai_bot3_awareness", "ai_bot3_light", "ai_bot3_state", "ai_bot3_act", "ai_bot3_x", "ai_bot3_yaw", "ai_bot3_z", "ai_bot3_y", "ai_bot3_path", "ai_bot3_hear"],
    ["ai_bot4_awareness", "ai_bot4_light", "ai_bot4_state", "ai_bot4_act", "ai_bot4_x", "ai_bot4_yaw", "ai_bot4_z", "ai_bot4_y", "ai_bot4_path", "ai_bot4_hear"],
    ["ai_bot5_awareness", "ai_bot5_light", "ai_bot5_state", "ai_bot5_act", "ai_bot5_x", "ai_bot5_yaw", "ai_bot5_z", "ai_bot5_y", "ai_bot5_path", "ai_bot5_hear"],
    ["ai_bot6_awareness", "ai_bot6_light", "ai_bot6_state", "ai_bot6_act", "ai_bot6_x", "ai_bot6_yaw", "ai_bot6_z", "ai_bot6_y", "ai_bot6_path", "ai_bot6_hear"],
    ["ai_bot7_awareness", "ai_bot7_light", "ai_bot7_state", "ai_bot7_act", "ai_bot7_x", "ai_bot7_yaw", "ai_bot7_z", "ai_bot7_y", "ai_bot7_path", "ai_bot7_hear"],
    ["ai_bot8_awareness", "ai_bot8_light", "ai_bot8_state", "ai_bot8_act", "ai_bot8_x", "ai_bot8_yaw", "ai_bot8_z", "ai_bot8_y", "ai_bot8_path", "ai_bot8_hear"],
    ["ai_bot9_awareness", "ai_bot9_light", "ai_bot9_state", "ai_bot9_act", "ai_bot9_x", "ai_bot9_yaw", "ai_bot9_z", "ai_bot9_y", "ai_bot9_path", "ai_bot9_hear"],
    ["ai_bot10_awareness", "ai_bot10_light", "ai_bot10_state", "ai_bot10_act", "ai_bot10_x", "ai_bot10_yaw", "ai_bot10_z", "ai_bot10_y", "ai_bot10_path", "ai_bot10_hear"],
    ["ai_bot11_awareness", "ai_bot11_light", "ai_bot11_state", "ai_bot11_act", "ai_bot11_x", "ai_bot11_yaw", "ai_bot11_z", "ai_bot11_y", "ai_bot11_path", "ai_bot11_hear"],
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
fn ai_telemetry(ai: Res<AiWorld>, nav: Res<NavRes>, mut tel: ResMut<Telemetry>, bots: Query<(&Awareness, &Brain, &Health, &StealthSignature, &Transform, &Kinematics)>, player: Query<&StealthSignature, With<Player>>) {
    let mut counts = [0u32; 5];
    let mut max_aw: f32 = 0.0;
    let mut with_path = 0;
    for (aw, br, hp, sig, tf, k) in &bots {
        if br.index < BOT_KEYS.len() {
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
    let mission = level.as_ref().map_or(0, |l| l.mission_id);
    let defs = co_world::maps::level(mission).map(|l| co_world::missions::entrances_for(&l)).unwrap_or_default();
    let ctx = ai.spawn_ctx.unwrap_or(SpawnCtx { year: level.as_ref().map_or(1965, |l| l.era_year), passive: false, pistol_level: false });
    for ev in trig.read() {
        let Some((ei, def)) = defs.iter().enumerate().find(|(_, d)| d.id == ev.id) else { continue };
        let kind = entrance_kind(def.kind);
        let roles = co_ai::entrance::squad(&def.roles);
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
            let e = spawn_bot(&mut commands, &ctx, i, id, st.pos, st.yaw, &[], r, 1);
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
            let look = if en.alarm { ppos.unwrap_or(st.pos) } else { st.pos + sn::yaw_forward(en.yaw) * 10.0 };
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
    ai: Res<AiWorld>,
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
    let los = co_ai::visual_transmission(&occ, eye, pchest) >= 0.5;
    // Engage: agent within 32 m in sight, any hit on the robot, a raised alarm.
    let hit_me = events.iter().any(|e| matches!(e, GameEvent::BodyHit { victim, .. } if *victim == me));
    if !rt.engaged && php.alive && ((los && pos.distance(ptf.translation) < 32.0) || hit_me || ai.alarm_raised) {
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
    let inp = boss::In { dt: step_dt, pos, target: ptf.translation, los, engaged: rt.engaged && php.alive, roll };
    let out = rt.brain.step(&inp, &rs.attached, &rs.hp);
    let fwd = sn::yaw_forward(k.as_ref().map_or(0.0, |k| k.body_yaw));
    let right = Vec3::new(-fwd.z, 0.0, fwd.x);
    // Face the agent (slowly while telegraphing a charge: the lock happens at the end of the wind-up).
    let want_yaw = sn::yaw_toward((ptf.translation - pos).with_y(0.0).normalize_or_zero());
    let turn_rate = if out.attack == Attack::Charge && out.stage == boss::Stage::Active { 0.0 } else { 1.6 };
    let mut yaw = k.as_ref().map_or(0.0, |k| k.body_yaw);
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
            if rt.nav.needs_plan(pos, ptf.translation, g.version) {
                rt.nav.plan(g, scratch, pos, ptf.translation);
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
    // Fire: rounds from each arm the attack uses (sweep = every remaining arm), aimed at the chest, fair spread.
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
                let aim_pt = if out.attack == Attack::Sweep { muzzle + Quat::from_rotation_y(out.sweep) * (pchest - muzzle) } else { pchest };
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
