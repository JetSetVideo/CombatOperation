//! MISSIONS lane (client side). Briefing dossier screen, objective tracking,
//! end zone, alarm, score (objectives + speed + accuracy + style), debrief panels.
//!
//! Flow: `Briefing` (dossier on paper, Space / Enter / gamepad South closes it;
//! with `--scenario` it auto-closes after 2 s real time unless the scenario name
//! starts with `mission_briefing`) -> `Running` (objectives tracked every frame,
//! `MissionStatus` rewritten every frame) -> `Debrief` (ScoreCard as comic panels)
//! when the player stands in the end zone with every required objective done,
//! or when the player is killed (grade F).
//!
//! Objective rules: Reach = horizontal distance <= radius. Retrieve / Sabotage /
//! Rescue = within max(radius, 1.5 m) AND (interact pressed OR 1.5 s spent there:
//! "searching"); radius 0 (unplaced) = completes inside the end zone. Eliminate =
//! `Killed` of the target bot (first `role == "officer"`, actor id `100 + index`).
//! StayUndetected = fails on any bot `AlertState::Combat`, an awareness cause
//! "alarm" (the AI lane's alarm ring, AI-3); done at the end otherwise.
use crate::cli::Args;
use crate::state::*;
use bevy::prelude::*;
use co_core::{EntityId, GameEvent, MaterialId};
use co_input::context::{Candidate, Hand, Target};
use co_world::scoring::{self, ObjectiveResult, RunStats, ScoreCard};
use co_world::{maps, missions, LevelDef, MissionDef, ObjectiveKind, Season, TimeOfDay, Weather};

pub struct MissionPlugin;

impl Plugin for MissionPlugin {
    fn build(&self, app: &mut App) {
        // Before any `maps::level()`: those are read from Startup on.
        maps::switch_rows_off(w6_off("H1"), w6_off("E2"), w6_off("I3"), w6_off("I2"), w6_off("I1"));
        app.init_resource::<MissionRt>()
            .init_resource::<PauseMenu>()
            .add_systems(Startup, setup_mission)
            .add_systems(PostStartup, cast_agent)
            .add_systems(Update, submit_objectives.in_set(ContextSet::Submit))
            .add_systems(
                Update,
                (briefing_input, pause_menu, track_mission, show_debrief, sim_clock, trace_run, end_hook, objective_markers, range_exit).chain().after(CoSet::Destruction).before(CoSet::Camera),
            );
    }
}

const MIN_INTERACT_R: f32 = 1.5;
/// Max |player feet y - objective floor y| for Reach (m): one storey is ~3 m, so 1.5 m = same floor.
const REACH_DY: f32 = 1.5;
/// Same gate for Retrieve / Sabotage / Rescue (items may sit on a table or shelf).
const INTERACT_DY: f32 = 2.0;
/// Scenario runs: briefing auto-closes after this many real seconds AND `AUTO_CLOSE_FRAMES` frames
/// (the harness clock starts after 30 boot frames; under load 2 s of real time can pass before it, so
/// without the frame floor a shot at scenario t 0.3 could never show the dossier: FXHUD2-7).
const AUTO_CLOSE_S: f32 = 2.0;
const AUTO_CLOSE_FRAMES: u32 = 45;
/// A BodyHit is attributed to the player projectile whose last streak (prev -> pos) passes
/// within this distance (m) of the hit point.
const LINK_M: f32 = 0.6;
/// Remembered penetrating / ricocheting player projectile ids (ring, bounded).
const PROJ_MEMORY: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Phase {
    #[default]
    Briefing,
    Running,
    Debrief,
}

#[derive(Clone, Debug)]
struct ObjRt {
    id: u32,
    kind: ObjectiveKind,
    pos: Vec3,
    radius: f32,
    label: String,
    optional: bool,
    score: u32,
    done: bool,
    failed: bool,
}

#[derive(Resource, Default)]
struct MissionRt {
    phase: Phase,
    def: Option<MissionDef>,
    objs: Vec<ObjRt>,
    briefing_t: f32,
    briefing_frames: u32,
    auto_close: Option<f32>,
    run_t: f32,
    target: Option<EntityId>,
    stats: RunStats,
    kill_times: Vec<f32>,
    /// Player projectile ids that went through a material / bounced.
    pen_proj: Vec<u32>,
    ric_proj: Vec<u32>,
    /// (victim, projectile id) of the latest player hit on each victim.
    last_hit_proj: Vec<(EntityId, u32)>,
    /// (actor id, alert state) of every bot at the end of last frame.
    prev_alert: Vec<(EntityId, AlertState)>,
    card: Option<ScoreCard>,
    player_dead: bool,
    /// `CO_MISSION_TEST_DEBRIEF=<s>`: force a completed run after <s> s (debrief screenshots).
    test_debrief_at: Option<f32>,
    /// ABORT MISSION chosen in the pause menu: debrief as a failed run.
    aborted: bool,
    /// Wave 5 R1 (TACTICS4): the shooting range (level 12): no objectives, no end zone, Esc / [M] -> menu.
    range: bool,
    /// Wave 5 D7: GOLIATH went down (RobotState phase 4 or `Killed`).
    boss_down: bool,
    /// R1: Esc / [M] on the range: finish the run (progress records the visit), then relaunch the menu.
    range_leave: bool,
}

/// `CO_TACTICS4_OFF=1`: pre-wave-5 mission behaviour (no world markers, range runs like the Proving Ground).
fn tactics4_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var("CO_TACTICS4_OFF").is_ok_and(|v| v == "1"))
}

/// GOLIATH's actor id as CHAR5 spawns it (`robot.rs`, Actor 900); the live id is re-read from the `RobotState` entity.
const BOSS_ACTOR: u32 = 900;

/// Pause menu (CAMPAIGN). Keyboard P toggles it while a mission runs (Esc / Start stay INPUT's
/// settings key until the shared `UiFlow` lands, requests-CAMPAIGN C2; pad Select is Sneak). Entries:
/// RESUME (P / Enter), SETTINGS (O: raises `settings_requested` for INPUT's screen),
/// ABORT MISSION (X: failed debrief). The simulation clock is paused while it is open.
#[derive(Resource, Default)]
struct PauseMenu {
    open: bool,
    /// Set when SETTINGS is chosen; INPUT's settings screen consumes it once `UiFlow` exists.
    settings_requested: bool,
    /// `CO_CAMPAIGN_TEST_PAUSE=<s>`: open the menu once after <s> s of run time (screenshots; the
    /// harness cannot press P). (read once, fired once)
    test_at: Option<Option<f32>>,
    test_fired: bool,
}

#[derive(Component)]
struct PauseUi;

/// Run outcome: `None` = keep playing, `Some(completed)` = go to the debrief. Death or ABORT end the
/// run as failed (grade F) wherever the agent stands; success needs the end zone + all required objectives.
fn finish_state(in_end: bool, required_done: bool, dead: bool, aborted: bool) -> Option<bool> {
    if dead || aborted {
        Some(false)
    } else if in_end && required_done {
        Some(true)
    } else {
        None
    }
}

/// The simulation (`Time<Virtual>`) runs only while the mission is `Running` and the pause menu is closed.
fn sim_should_pause(phase: Phase, pause_open: bool) -> bool {
    phase != Phase::Running || pause_open
}

#[derive(Component)]
struct BriefingUi;

#[derive(Component)]
struct DebriefUi;

/// Mission 0 (Proving Ground) has no CANON entry: a training dossier.
fn proving_ground_def(year: u32) -> MissionDef {
    MissionDef {
        id: 0,
        codename: "PROVING GROUND".into(),
        title: "Basic Training, Range 0".into(),
        year,
        city: "Undisclosed".into(),
        country: "Training Annex".into(),
        location: "test range".into(),
        season: Season::Summer,
        time_of_day: TimeOfDay::Day,
        weather: Weather::Clear,
        agent_name: "Recruit".into(),
        agent_matricule: format!("CO-{year}-00-R"),
        briefing: vec![
            "TRAINING ANNEX, RANGE 0. Before the Directorate trusts you with a dossier, it trusts you with a range. \
             Walls, fences, steel and glass: learn what a bullet goes through and what it does not."
                .into(),
            "Cross the range to the extraction flag. Shoot what you must, count what you shoot. Instructors grade \
             objectives, speed, accuracy and style, exactly as in the field."
                .into(),
            "Nothing you do here leaves this building. Everything you learn here leaves with you. -- Training Desk, C.O.D.".into(),
        ],
        film_inspirations: vec!["Every training montage ever filmed".into()],
        loadout: ["p22s", "smg9c", "br762", "sg12p", "frag"].iter().map(|w| w.to_string()).collect(),
        par_time_s: 120.0,
    }
}

fn setup_mission(
    mut commands: Commands,
    mut rt: ResMut<MissionRt>,
    mut status: ResMut<MissionStatus>,
    args: Res<Args>,
    level: Res<LevelInfo>,
    solids: Res<WorldSolids>,
    assets: Res<AssetServer>,
    mut tel: ResMut<Telemetry>,
) {
    let id = args.mission;
    let range = id == co_world::RANGE_LEVEL_ID && !tactics4_off();
    rt.range = range;
    let def = missions::mission(id).or_else(|| range.then(|| missions::range_mission(level.era_year.max(2014)))).unwrap_or_else(|| proving_ground_def(level.era_year));
    let end_c = level.end_zone.center();
    let lvl: Option<LevelDef> = maps::level(id).map(|mut l| {
        missions::apply_specs(&mut l);
        l
    });
    let defs = match &lvl {
        _ if range => Vec::new(),
        Some(l) if !l.objectives.is_empty() => l.objectives.clone(),
        _ if id > 0 => missions::objective_defs(id, end_c),
        _ => vec![co_world::ObjectiveDef { id: 1, kind: ObjectiveKind::Reach, pos: end_c, radius: 0.0, label: "Cross the range to the extraction flag".into(), optional: false, score: 500 }],
    };
    rt.objs = defs
        .into_iter()
        .map(|o| ObjRt { id: o.id, kind: o.kind, pos: o.pos, radius: o.radius, label: o.label, optional: o.optional, score: o.score, done: false, failed: false })
        .collect();
    // Eliminate target: first "officer" bot, else the bot spawned nearest to the Eliminate
    // objective's position; actor ids are 100 + spawn index (plugins/bots.rs).
    if let Some(l) = &lvl {
        let elim_pos = rt.objs.iter().find(|o| o.kind == ObjectiveKind::Eliminate).map(|o| o.pos);
        let nearest = elim_pos.and_then(|p| {
            l.bots.iter().enumerate().min_by(|a, b| a.1.pos.distance(p).total_cmp(&b.1.pos.distance(p))).map(|(i, _)| i)
        });
        let idx = l.bots.iter().position(|b| b.role == "officer").or(nearest);
        rt.target = idx.map(|i| EntityId(100 + i as u32));
        // Mission 11: the Eliminate objective is GOLIATH itself.
        if id == co_world::FINALE_MISSION_ID && !tactics4_off() {
            rt.target = Some(EntityId(BOSS_ACTOR));
        }
        tel.set("mission_target_actor", rt.target.map_or(-1.0, |e| e.0 as f64));
    }
    // Loadout ids must resolve in COMBAT's catalogue and fit the era (COMBAT-2).
    let bad: Vec<&String> = def.loadout.iter().filter(|w| co_combat::weapons::by_name(w).is_none_or(|d| d.era_from as u32 > def.year.max(1950))).collect();
    if !bad.is_empty() {
        warn!("mission {}: loadout entries not in COMBAT catalogue / era: {bad:?}", def.id);
    }
    tel.set("mission_loadout_unresolved", bad.len() as f64);
    tel.set("mission_id", def.id as f64);
    rt.stats.par_time_s = def.par_time_s;
    rt.auto_close = args.scenario.as_ref().map(|s| if s.starts_with("mission_briefing") { f32::INFINITY } else { AUTO_CLOSE_S });
    rt.test_debrief_at = std::env::var("CO_MISSION_TEST_DEBRIEF").ok().and_then(|v| v.parse().ok());
    rt.phase = Phase::Briefing;
    status.briefing_open = true;
    let map = MapSketch::from_world(&solids, &level, &rt.objs);
    spawn_briefing(&mut commands, &assets, &def, &rt.objs, &map);
    rt.def = Some(def);
}

fn briefing_input(
    mut commands: Commands,
    mut rt: ResMut<MissionRt>,
    mut status: ResMut<MissionStatus>,
    real: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    ui: Query<Entity, With<BriefingUi>>,
    mut tel: ResMut<Telemetry>,
) {
    if rt.phase != Phase::Briefing {
        return;
    }
    rt.briefing_t += real.delta_secs();
    rt.briefing_frames += 1;
    let pressed = keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) || pads.iter().any(|p| p.just_pressed(GamepadButton::South));
    let auto = rt.auto_close.is_some_and(|t| rt.briefing_t >= t) && rt.briefing_frames >= AUTO_CLOSE_FRAMES;
    tel.set("mission_briefing_open", 1.0);
    if pressed || auto {
        for e in &ui {
            commands.entity(e).despawn();
        }
        rt.phase = Phase::Running;
        status.briefing_open = false;
        tel.set("mission_briefing_open", 0.0);
        tel.set("mission_briefing_closed_at", rt.briefing_t as f64);
    }
}

/// Casting: the player is the mission's agent (Historian table `missions::agent_is_female`).
/// Runs in PostStartup, after PLAYER spawned the `NeedsRig` and before RIG builds it (`Added`).
fn cast_agent(args: Res<Args>, mut q: Query<&mut NeedsRig, With<Player>>, mut tel: ResMut<Telemetry>) {
    let sex = if missions::agent_is_female(args.mission) { co_body::Sex::Female } else { co_body::Sex::Male };
    for mut rig in &mut q {
        rig.archetype = Some((co_body::Archetype::Agent, sex));
    }
    tel.set("mission_agent_female", f64::from(u8::from(sex == co_body::Sex::Female)));
}

#[allow(clippy::too_many_arguments)]
fn pause_menu(
    mut commands: Commands,
    mut rt: ResMut<MissionRt>,
    mut pm: ResMut<PauseMenu>,
    keys: Res<ButtonInput<KeyCode>>,
    assets: Res<AssetServer>,
    ui: Query<Entity, With<PauseUi>>,
    mut tel: ResMut<Telemetry>,
) {
    // Keyboard P only: pad Select is INPUT's Sneak (INPUT-2). Switches to `PlayerIntent.pause_pressed` once `UiFlow` lands.
    let mut toggle = keys.just_pressed(KeyCode::KeyP);
    let test_at = *pm.test_at.get_or_insert_with(|| std::env::var("CO_CAMPAIGN_TEST_PAUSE").ok().and_then(|v| v.parse().ok()));
    if !pm.test_fired && !pm.open && rt.phase == Phase::Running && test_at.is_some_and(|t| rt.run_t >= t) {
        pm.test_fired = true;
        toggle = true;
    }
    if rt.phase != Phase::Running {
        pm.open = false;
    } else if !pm.open && toggle {
        pm.open = true;
    } else if pm.open {
        if toggle || keys.just_pressed(KeyCode::Enter) {
            pm.open = false;
        } else if keys.just_pressed(KeyCode::KeyO) {
            pm.settings_requested = true;
        } else if keys.just_pressed(KeyCode::KeyX) {
            rt.aborted = true;
            pm.open = false;
        }
    }
    let shown = !ui.is_empty();
    if pm.open && !shown {
        spawn_pause(&mut commands, &assets);
    } else if !pm.open && shown {
        for e in &ui {
            commands.entity(e).despawn();
        }
    }
    tel.set("mission_pause_open", f64::from(u8::from(pm.open)));
    tel.set("mission_settings_requested", f64::from(u8::from(pm.settings_requested)));
}

/// Pause `Time<Virtual>` under the briefing, the debrief and the pause menu. Only acts on our own
/// transitions, so another lane pausing the clock (settings screen) is never overridden every frame.
fn sim_clock(rt: Res<MissionRt>, pm: Res<PauseMenu>, mut vt: ResMut<Time<Virtual>>, mut last: Local<Option<bool>>, mut tel: ResMut<Telemetry>) {
    let want = sim_should_pause(rt.phase, pm.open);
    if *last != Some(want) {
        if want {
            vt.pause();
        } else {
            vt.unpause();
        }
        *last = Some(want);
    }
    tel.set("mission_sim_paused", f64::from(u8::from(vt.is_paused())));
}

#[derive(Default)]
struct Trace {
    init: bool,
    file: Option<std::fs::File>,
    next: f32,
    /// Hits on the player since the last line: `[actor id, his x, y, z, damage]`.
    hits: Vec<String>,
}

/// `CO_CAMPAIGN_TRACE=<file>`: one JSON line every 0.25 s real time (run clock, player position, hp,
/// mission phase / objectives / alarm, AI max awareness, who hit the player from where, who is in Combat, where every guard stands) to diagnose
/// scripted mission runs. Actor ids: 100+ = the level's bots, 300+ = entrance squads (4 per entrance), 900 = GOLIATH.
fn trace_run(
    rt: Res<MissionRt>,
    real: Res<Time<Real>>,
    player: Query<(&GlobalTransform, &Health, Option<&Kinematics>), With<Player>>,
    bots: Query<&Awareness, With<Bot>>,
    actors: Query<(&Actor, &GlobalTransform, Option<&Awareness>, Has<Player>)>,
    mut events: EventReader<SimEvent>,
    mut tr: Local<Trace>,
) {
    use std::io::Write;
    if !tr.init {
        tr.init = true;
        tr.file = std::env::var("CO_CAMPAIGN_TRACE").ok().and_then(|p| std::fs::File::create(p).ok());
    }
    let now = real.elapsed_secs();
    if tr.file.is_none() {
        events.clear();
        return;
    }
    for e in events.read() {
        let GameEvent::BodyHit { victim, shooter, damage, .. } = &e.0 else { continue };
        if actors.iter().any(|a| a.3 && a.0.id == *victim) {
            let at = actors.iter().find(|a| a.0.id == *shooter).map_or(Vec3::ZERO, |a| a.1.translation());
            tr.hits.push(format!("[{},{:.1},{:.1},{:.1},{damage:.0}]", shooter.0, at.x, at.y, at.z));
        }
    }
    if now < tr.next {
        return;
    }
    tr.next = now + 0.25;
    let hits = std::mem::take(&mut tr.hits).join(",");
    // [id, x, y, z, yaw in degrees, awareness]: where every guard was, to compare two runs of one route
    let at = actors
        .iter()
        .filter_map(|(a, t, w, _)| w.map(|w| (a.id.0, t.translation(), t.rotation().to_euler(EulerRot::YXZ).0.to_degrees(), w.level)))
        .map(|(id, p, yaw, w)| format!("[{id},{:.1},{:.1},{:.1},{yaw:.0},{w:.2}]", p.x, p.y, p.z))
        .collect::<Vec<_>>()
        .join(",");
    let fight: Vec<u32> = actors.iter().filter(|a| a.2.is_some_and(|w| w.state == AlertState::Combat)).map(|a| a.0.id.0).collect();
    let Ok((tf, hp, kin)) = player.single() else { return };
    let p = tf.translation();
    let aw = bots.iter().map(|a| a.level).fold(0.0f32, f32::max);
    let combat = bots.iter().filter(|a| a.state == AlertState::Combat).count();
    let done: Vec<u32> = rt.objs.iter().filter(|o| o.done).map(|o| o.id).collect();
    let line = format!(
        "{{\"real\":{now:.2},\"run\":{:.2},\"phase\":{},\"pos\":[{:.2},{:.2},{:.2}],\"hp\":{:.1},\"gait\":\"{}\",\"done\":{done:?},\"alarm\":{},\"aw\":{aw:.2},\"combat\":{combat},\"kills\":{},\"shots\":{},\"hits\":[{hits}],\"fight\":{fight:?},\"bots\":[{at}]}}",
        rt.run_t,
        rt.phase as u8,
        p.x,
        p.y,
        p.z,
        hp.hp,
        kin.map(|k| format!("{:?}/{:?}", k.gait, k.stance)).unwrap_or_default(),
        rt.stats.alarm_raised,
        rt.stats.kills,
        rt.stats.shots_fired,
    );
    if let Some(f) = tr.file.as_mut() {
        let _ = writeln!(f, "{line}");
    }
}

#[derive(Default)]
struct EndHook {
    init: bool,
    dir: Option<std::path::PathBuf>,
    since: Option<f32>,
    shot: bool,
    /// Stall watchdog: last position that moved > STALL_M, and the run time it was set.
    anchor: Option<(Vec3, f32)>,
}

/// Stall watchdog for scripted runs (`CO_CAMPAIGN_END`): no progress beyond this radius for STALL_S
/// of run time = stuck geometry -> `<dir>/stuck.json` + quit (frees the run slot, gives the spot).
const STALL_M: f32 = 1.0;
const STALL_S: f32 = 75.0;

/// `CO_CAMPAIGN_END=<dir>` (scripted mission runs): once the debrief is up, save `<dir>/debrief.png`
/// after 2.0 s real time, write `<dir>/debrief.json` (score card + run stats) and quit once the PNG is on disk,
/// so a 15-minute run budget is not spent staring at a K.I.A. or a finished debrief.
fn end_hook(
    mut commands: Commands,
    rt: Res<MissionRt>,
    real: Res<Time<Real>>,
    player: Query<&GlobalTransform, With<Player>>,
    mut st: Local<EndHook>,
    mut exit: EventWriter<AppExit>,
) {
    if !st.init {
        st.init = true;
        st.dir = std::env::var("CO_CAMPAIGN_END").ok().map(std::path::PathBuf::from);
    }
    let Some(dir) = st.dir.clone() else { return };
    if rt.phase == Phase::Running {
        if let Ok(tf) = player.single() {
            let p = tf.translation();
            match st.anchor {
                Some((a, t)) if p.distance(a) <= STALL_M => {
                    if rt.run_t - t >= STALL_S {
                        let _ = std::fs::create_dir_all(&dir);
                        let done: Vec<u32> = rt.objs.iter().filter(|o| o.done).map(|o| o.id).collect();
                        let _ = std::fs::write(
                            dir.join("stuck.json"),
                            format!("{{\"run_s\":{:.1},\"since_s\":{:.1},\"pos\":[{:.2},{:.2},{:.2}],\"done\":{done:?}}}", rt.run_t, t, p.x, p.y, p.z),
                        );
                        exit.write(AppExit::Success);
                    }
                }
                _ => st.anchor = Some((p, rt.run_t)),
            }
        }
    }
    if rt.phase != Phase::Debrief {
        return;
    }
    let now = real.elapsed_secs();
    let since = *st.since.get_or_insert(now);
    if !st.shot && now - since >= 2.0 {
        st.shot = true;
        let _ = std::fs::create_dir_all(&dir);
        commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(dir.join("debrief.png")));
        if let (Some(def), Some(c)) = (&rt.def, &rt.card) {
            let objs: Vec<String> = rt.objs.iter().map(|o| format!("{{\"id\":{},\"done\":{},\"failed\":{},\"optional\":{},\"score\":{}}}", o.id, o.done, o.failed, o.optional, o.score)).collect();
            let styles: Vec<String> = c.style_lines.iter().map(|l| format!("{{\"label\":{:?},\"count\":{},\"points\":{}}}", l.label, l.count, l.points)).collect();
            let j = format!(
                "{{\"mission\":{},\"codename\":{:?},\"completed\":{},\"aborted\":{},\"dead\":{},\"time_s\":{:.1},\"par_s\":{:.0},\"shots\":{},\"hits\":{},\"headshots\":{},\"kills\":{},\"alarm\":{},\"damage_taken\":{:.1},\"objectives_pts\":{},\"speed_pts\":{},\"accuracy_pts\":{},\"style_pts\":{},\"total\":{},\"percent\":{:.3},\"grade\":\"{}\",\"objectives\":[{}],\"style\":[{}]}}",
                def.id, def.codename, rt.stats.completed, rt.aborted, rt.player_dead, rt.stats.elapsed_s, rt.stats.par_time_s, rt.stats.shots_fired, rt.stats.shots_hit, rt.stats.headshots, rt.stats.kills,
                rt.stats.alarm_raised, rt.stats.damage_taken, c.objectives, c.speed, c.accuracy, c.style, c.total, c.percent, c.grade, objs.join(","), styles.join(",")
            );
            let _ = std::fs::write(dir.join("debrief.json"), j);
        }
    }
    // Quit once the PNG is on disk (under GPU load it can take seconds), at most 12 s after the shot.
    if st.shot && (dir.join("debrief.png").exists() && now - since >= 3.5 || now - since >= 14.0) {
        exit.write(AppExit::Success);
    }
}

fn remember(v: &mut Vec<u32>, id: u32) {
    if !v.contains(&id) {
        if v.len() >= PROJ_MEMORY {
            v.remove(0);
        }
        v.push(id);
    }
}

/// Distance from `p` to the segment a-b.
fn seg_dist(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 1e-8 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}

fn horiz_dist(a: Vec3, b: Vec3) -> f32 {
    Vec2::new(a.x - b.x, a.z - b.z).length()
}

fn in_zone(z: &co_core::Aabb, p: Vec3) -> bool {
    p.x >= z.min.x && p.x <= z.max.x && p.z >= z.min.z && p.z <= z.max.z && p.y >= z.min.y - 1.0 && p.y <= z.max.y + 2.5
}

/// Within reach of a hands-on objective (unplaced ones live in the end zone).
fn near_objective(o: &ObjRt, ppos: Vec3, in_end: bool) -> bool {
    if o.radius <= 0.0 {
        in_end
    } else {
        horiz_dist(ppos, o.pos) <= o.radius.max(MIN_INTERACT_R) && (ppos.y - o.pos.y).abs() < INTERACT_DY
    }
}

/// Hands-on objectives in reach. Any view angle: the authored points lie inside desks and at the captive's feet.
fn submit_objectives(rt: Res<MissionRt>, level: Res<LevelInfo>, player: Query<&GlobalTransform, With<Player>>, mut out: ResMut<ContextCandidates>) {
    let Ok(ptf) = player.single() else { return };
    let ppos = ptf.translation();
    if rt.phase != Phase::Running {
        return;
    }
    let in_end = !rt.range && in_zone(&level.end_zone, ppos);
    for o in rt.objs.iter().filter(|o| !o.done && !o.failed) {
        let word = match o.kind {
            ObjectiveKind::Retrieve => "TAKE",
            ObjectiveKind::Sabotage => "SABOTAGE",
            ObjectiveKind::Rescue => "FREE",
            _ => continue,
        };
        if near_objective(o, ppos, in_end) {
            let pos = if o.radius <= 0.0 { ppos } else { o.pos };
            out.0.push(Candidate { hand: Hand::Objective, target: Target::Objective(o.id), pos: pos + Vec3::Y, range: o.radius.max(MIN_INTERACT_R), dist: horiz_dist(ppos, pos), clear: true, any_angle: true, word });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn track_mission(
    mut rt: ResMut<MissionRt>,
    mut status: ResMut<MissionStatus>,
    mut bus: SimBus,
    mut tel: ResMut<Telemetry>,
    time: Res<Time>,
    ctx: Res<ContextAction>,
    level: Res<LevelInfo>,
    projectiles: Res<ProjectileView>,
    player: Query<(&Actor, &GlobalTransform), With<Player>>,
    bots: Query<(&Actor, &Awareness, &GlobalTransform), With<Bot>>,
    robots: Query<(&Actor, &RobotState)>,
    secrets: Option<Res<super::secrets::SecretLog>>,
) {
    let t0 = std::time::Instant::now();
    let events = bus.read_new();
    if rt.phase != Phase::Running {
        write_status(&rt, &mut status, &mut tel);
        return;
    }
    let dt = time.delta_secs();
    rt.run_t += dt;
    let now = rt.run_t;
    let Ok((pa, ptf)) = player.single() else {
        write_status(&rt, &mut status, &mut tel);
        return;
    };
    let pid = pa.id;
    let ppos = ptf.translation();
    let mut completed_ids: Vec<u32> = Vec::new();

    // ---- combat bookkeeping from the event bus
    let player_proj = |proj: u32| projectiles.list.iter().any(|p| p.id == proj && p.shooter == pid);
    let hit_proj = |hit: Vec3| {
        projectiles
            .list
            .iter()
            .filter(|p| p.shooter == pid)
            .map(|p| (p.id, seg_dist(hit, p.prev, p.pos)))
            .filter(|(_, d)| *d <= LINK_M)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    };
    for e in &events {
        match e {
            GameEvent::ShotFired { shooter, .. } if *shooter == pid => rt.stats.shots_fired += 1,
            GameEvent::BodyHit { victim, shooter, part, damage, pos, .. } => {
                if *shooter == pid && *victim != pid {
                    if let Some(id) = hit_proj(*pos) {
                        rt.last_hit_proj.retain(|(v, _)| v != victim);
                        rt.last_hit_proj.push((*victim, id));
                    }
                    rt.stats.shots_hit += 1;
                    if part.is_headshot() {
                        rt.stats.headshots += 1;
                    }
                }
                if *victim == pid {
                    rt.stats.damage_taken += damage.max(0.0);
                }
            }
            // Body tissue / vests do not make a "through the wall" kill.
            GameEvent::Penetration { projectile, material, .. }
                if player_proj(*projectile) && !matches!(material, MaterialId::Flesh | MaterialId::Bone | MaterialId::Kevlar) =>
            {
                remember(&mut rt.pen_proj, *projectile)
            }
            GameEvent::Ricochet { projectile, .. } if player_proj(*projectile) => remember(&mut rt.ric_proj, *projectile),
            GameEvent::Killed { victim, killer, .. } => {
                if *victim == pid {
                    rt.player_dead = true;
                }
                if robots.iter().any(|(a, _)| a.id == *victim) {
                    rt.boss_down = true;
                }
                if *killer == pid && *victim != pid {
                    rt.stats.kills += 1;
                    rt.kill_times.push(now);
                    // Through-the-wall / ricochet only if the projectile that last hit this victim did so.
                    if let Some(&(_, proj)) = rt.last_hit_proj.iter().find(|(v, _)| v == victim) {
                        if rt.pen_proj.contains(&proj) {
                            rt.stats.penetration_kills += 1;
                        }
                        if rt.ric_proj.contains(&proj) {
                            rt.stats.ricochet_kills += 1;
                        }
                    }
                    if let Some((_, _, btf)) = bots.iter().find(|(a, _, _)| a.id == *victim) {
                        if btf.translation().distance(ppos) >= scoring::LONG_SHOT_M {
                            rt.stats.long_shots += 1;
                        }
                    }
                    let was = rt.prev_alert.iter().find(|(id, _)| id == victim).map(|(_, s)| *s).unwrap_or_default();
                    if matches!(was, AlertState::Unaware | AlertState::Suspicious) {
                        rt.stats.stealth_kills += 1;
                    }
                    if rt.target == Some(*victim) {
                        for o in rt.objs.iter_mut().filter(|o| o.kind == ObjectiveKind::Eliminate && !o.done) {
                            o.done = true;
                            completed_ids.push(o.id);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    rt.stats.multi_kill_extras = scoring::multi_kill_extras(&rt.kill_times, scoring::MULTI_KILL_WINDOW_S);
    // GOLIATH counts as eliminated when its brain reports phase 4 (core / torso destroyed), whoever's round did it.
    let boss_id = robots.iter().next().map(|(a, _)| a.id);
    if rt.target == Some(EntityId(BOSS_ACTOR)) {
        if let Some(id) = boss_id {
            rt.target = Some(id);
        }
    }
    if robots.iter().any(|(_, r)| r.phase >= 4) {
        rt.boss_down = true;
    }
    if rt.boss_down && boss_id.is_some_and(|id| rt.target == Some(id)) {
        for o in rt.objs.iter_mut().filter(|o| o.kind == ObjectiveKind::Eliminate && !o.done) {
            o.done = true;
            completed_ids.push(o.id);
        }
    }

    // ---- alarm / detection
    // `InteractiveC.on` on an Alarm means "powered" (WORLD spawns it on), not "ringing": the AI
    // lane rings it by setting every bot's `Awareness.cause = "alarm"` (AI-3), so only that counts.
    let detected = bots.iter().any(|(_, aw, _)| aw.state == AlertState::Combat || aw.cause == "alarm");
    if detected && !rt.stats.alarm_raised {
        rt.stats.alarm_raised = true;
        for o in rt.objs.iter_mut().filter(|o| o.kind == ObjectiveKind::StayUndetected) {
            o.failed = true;
        }
    }
    rt.prev_alert.clear();
    for (a, aw, _) in &bots {
        rt.prev_alert.push((a.id, aw.state));
    }

    // ---- positional objectives
    // R1: the range has no end zone (the run only ends through Esc / [M] -> menu).
    let in_end = !rt.range && in_zone(&level.end_zone, ppos);
    for o in rt.objs.iter_mut().filter(|o| !o.done && !o.failed) {
        let unplaced = o.radius <= 0.0;
        match o.kind {
            ObjectiveKind::Reach => {
                // Vertical gate: several Reach goals are floors/roofs above the route (MAPS-6).
                if (unplaced && in_end) || (!unplaced && horiz_dist(ppos, o.pos) <= o.radius && (ppos.y - o.pos.y).abs() < REACH_DY) {
                    o.done = true;
                }
            }
            ObjectiveKind::Retrieve | ObjectiveKind::Sabotage | ObjectiveKind::Rescue => {
                let near = near_objective(o, ppos, in_end);
                // One press = one action: only the target on the tag (`submit_objectives`).
                if near && ctx.hand_on(Target::Objective(o.id)) {
                    o.done = true;
                }
            }
            _ => {}
        }
        if o.done {
            completed_ids.push(o.id);
        }
    }

    // ---- test hook (screenshots only, like RENDER's CO_RENDER_TEST_FLASH): CO_MISSION_TEST_DEBRIEF=<s>
    // completes every non-stealth objective after <s> s of play and counts as standing in the end zone.
    let forced = rt.test_debrief_at.is_some_and(|at| now >= at);
    if forced {
        for o in rt.objs.iter_mut().filter(|o| !o.done && o.kind != ObjectiveKind::StayUndetected) {
            o.done = true;
            completed_ids.push(o.id);
        }
    }
    let in_end = in_end || forced || rt.range_leave;

    // ---- finish
    // Range: no objectives; the run ends (and is recorded as a visit) through Esc / [M] or the forced test debrief.
    let required_done = (rt.range && (forced || rt.range_leave)) || !rt.range && rt.objs.iter().filter(|o| !o.optional && o.kind != ObjectiveKind::StayUndetected).all(|o| o.done);
    if let Some(completed) = finish_state(in_end, required_done, rt.player_dead, rt.aborted) {
        rt.stats.completed = completed;
        if rt.stats.completed {
            for o in rt.objs.iter_mut().filter(|o| o.kind == ObjectiveKind::StayUndetected && !o.failed && !o.done) {
                o.done = true;
                completed_ids.push(o.id);
            }
        }
        rt.phase = Phase::Debrief;
    }
    rt.stats.elapsed_s = rt.run_t;
    rt.stats.objectives = rt.objs.iter().map(|o| ObjectiveResult { id: o.id, score: o.score, optional: o.optional, done: o.done }).collect();
    let mut card = scoring::score(&rt.stats);
    if let Some(s) = secrets {
        s.pay(&mut card, rt.stats.completed); // wave 8 E2: the hidden place of this level
    }
    rt.card = Some(card);
    for id in completed_ids {
        bus.emit(GameEvent::ObjectiveCompleted { id });
    }
    status.in_end_zone = in_end;
    write_status(&rt, &mut status, &mut tel);
    tel.set("mission_cpu_ms", t0.elapsed().as_secs_f64() * 1000.0);
    tel.set("campaign_mission_us", t0.elapsed().as_secs_f64() * 1e6);
}

fn write_status(rt: &MissionRt, status: &mut MissionStatus, tel: &mut Telemetry) {
    status.objectives.clear();
    if rt.range {
        status.objectives.push((0, "Free practice - Esc / [M] menu".to_string(), rt.phase == Phase::Debrief, true));
    }
    for o in &rt.objs {
        let label = if o.failed { format!("{} (BLOWN)", o.label) } else { o.label.clone() };
        status.objectives.push((o.id, label, o.done, o.optional));
    }
    status.alarm_raised = rt.stats.alarm_raised;
    status.shots_fired = rt.stats.shots_fired;
    status.shots_hit = rt.stats.shots_hit;
    status.headshots = rt.stats.headshots;
    if let Some(c) = &rt.card {
        status.style_points = c.style;
        status.score = c.total;
    }
    status.finished = rt.phase == Phase::Debrief;
    status.briefing_open = rt.phase == Phase::Briefing;
    // wave 5 (CORE): run outcome for progress.json (plugins/progress.rs reads it at the debrief).
    (status.kills, status.elapsed_s, status.completed) = (rt.stats.kills, rt.stats.elapsed_s, rt.stats.completed);
    (status.player_dead, status.aborted) = (rt.player_dead, rt.aborted);
    tel.set("mission_phase", rt.phase as u8 as f64);
    tel.set("mission_elapsed", rt.run_t as f64);
    tel.set("mission_obj_done", rt.objs.iter().filter(|o| o.done).count() as f64);
    tel.set("mission_obj_total", rt.objs.len() as f64);
    tel.set("mission_shots", rt.stats.shots_fired as f64);
    tel.set("mission_hits", rt.stats.shots_hit as f64);
    tel.set("mission_headshots", rt.stats.headshots as f64);
    tel.set("mission_kills", rt.stats.kills as f64);
    tel.set("mission_alarm", f64::from(u8::from(rt.stats.alarm_raised)));
    tel.set("mission_in_end_zone", f64::from(u8::from(status.in_end_zone)));
    tel.set("mission_score", status.score as f64);
    if let Some(c) = &rt.card {
        tel.set("mission_percent", c.percent as f64);
        tel.set("mission_grade", c.grade as u32 as f64);
    }
}

fn show_debrief(mut commands: Commands, rt: Res<MissionRt>, assets: Res<AssetServer>, palette: Res<Palette>, existing: Query<(), With<DebriefUi>>) {
    if rt.phase != Phase::Debrief || !existing.is_empty() {
        return;
    }
    let (Some(def), Some(card)) = (&rt.def, &rt.card) else { return };
    spawn_debrief(&mut commands, &assets, &palette, def, &rt.objs, &rt.stats, card);
}

// ============================================================== UI (dossier + debrief)

const PAPER: Color = Color::srgb(0.93, 0.89, 0.78);
const PAPER_DARK: Color = Color::srgb(0.86, 0.81, 0.68);
const INK: Color = Color::srgb(0.08, 0.07, 0.10);
const STAMP_RED: Color = Color::srgb(0.78, 0.12, 0.10);
const MAP_W: f32 = 360.0;
const MAP_H: f32 = 250.0;

struct Fonts {
    type_: Handle<Font>,
    bang: Handle<Font>,
    hand: Handle<Font>,
    comic: Handle<Font>,
}

impl Fonts {
    fn load(a: &AssetServer) -> Self {
        Self {
            type_: a.load("fonts/SpecialElite-Regular.ttf"),
            bang: a.load("fonts/Bangers-Regular.ttf"),
            hand: a.load("fonts/PermanentMarker-Regular.ttf"),
            comic: a.load("fonts/ComicNeue-Bold.ttf"),
        }
    }
}

fn txt(font: &Handle<Font>, s: impl Into<String>, size: f32, color: Color) -> (Text, TextFont, TextColor) {
    (Text::new(s), TextFont { font: font.clone(), font_size: size, ..default() }, TextColor(color))
}

fn mmss(t: f32) -> String {
    let t = t.max(0.0).round() as u32;
    format!("{}:{:02}", t / 60, t % 60)
}

/// Top-down sketch of the level (normalised to the map panel, z+ = down).
struct MapSketch {
    rects: Vec<(Rect, f32)>,
    start: Rect,
    end: Rect,
    objs: Vec<(u32, Vec2, ObjectiveKind)>,
}

impl MapSketch {
    fn from_world(solids: &WorldSolids, level: &LevelInfo, objs: &[ObjRt]) -> Self {
        let mut lo = Vec2::new(level.start_zone.min.x.min(level.end_zone.min.x), level.start_zone.min.z.min(level.end_zone.min.z));
        let mut hi = Vec2::new(level.start_zone.max.x.max(level.end_zone.max.x), level.start_zone.max.z.max(level.end_zone.max.z));
        for s in &solids.solids {
            lo = lo.min(Vec2::new(s.aabb.min.x, s.aabb.min.z));
            hi = hi.max(Vec2::new(s.aabb.max.x, s.aabb.max.z));
        }
        lo -= Vec2::splat(3.0);
        hi += Vec2::splat(3.0);
        let size = (hi - lo).max(Vec2::splat(1.0));
        let scale = (MAP_W / size.x).min(MAP_H / size.y);
        let off = (Vec2::new(MAP_W, MAP_H) - size * scale) * 0.5;
        let to_px = |x: f32, z: f32| off + (Vec2::new(x, z) - lo) * scale;
        let rect = |a: &co_core::Aabb| Rect::from_corners(to_px(a.min.x, a.min.z), to_px(a.max.x, a.max.z));
        let area = size.x * size.y;
        let mut list: Vec<(Rect, f32, f32)> = solids
            .solids
            .iter()
            .filter(|s| s.alive)
            .map(|s| {
                let fp = (s.aabb.max.x - s.aabb.min.x) * (s.aabb.max.z - s.aabb.min.z);
                (rect(&s.aabb), s.aabb.max.y, fp)
            })
            .filter(|(_, _, fp)| *fp < area * 0.4)
            .collect();
        list.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
        list.truncate(300);
        // Markers for objectives with a meaningful place; nudge overlapping ones apart so none hides another (MAPS-6).
        let mut marks: Vec<(u32, Vec2, ObjectiveKind)> = Vec::new();
        for o in objs.iter().filter(|o| o.radius > 0.0 && o.kind != ObjectiveKind::StayUndetected) {
            let mut p = to_px(o.pos.x, o.pos.z);
            while marks.iter().any(|(_, q, _)| q.distance(p) < 16.0) {
                p.x += 18.0;
            }
            marks.push((o.id % 10, p, o.kind));
        }
        let objs = marks;
        Self { rects: list.into_iter().map(|(r, h, _)| (r, h)).collect(), start: rect(&level.start_zone), end: rect(&level.end_zone), objs }
    }
}

fn abs_rect(r: Rect) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(r.min.x),
        top: Val::Px(r.min.y),
        width: Val::Px(r.width().max(1.5)),
        height: Val::Px(r.height().max(1.5)),
        ..default()
    }
}

fn stamp(p: &mut ChildSpawnerCommands, f: &Handle<Font>, s: &str, size: f32, angle_deg: f32) {
    p.spawn((
        Node { border: UiRect::all(Val::Px(3.0)), padding: UiRect::axes(Val::Px(10.0), Val::Px(2.0)), align_self: AlignSelf::Start, ..default() },
        BorderColor(STAMP_RED),
        Transform::from_rotation(Quat::from_rotation_z(angle_deg.to_radians())),
    ))
    .with_children(|p| {
        p.spawn(txt(f, s, size, STAMP_RED));
    });
}

fn kind_tag(k: ObjectiveKind) -> &'static str {
    match k {
        ObjectiveKind::Reach => "REACH",
        ObjectiveKind::Retrieve => "RETRIEVE",
        ObjectiveKind::Eliminate => "ELIMINATE",
        ObjectiveKind::Sabotage => "SABOTAGE",
        ObjectiveKind::StayUndetected => "STEALTH",
        ObjectiveKind::Rescue => "RESCUE",
    }
}

fn spawn_briefing(commands: &mut Commands, assets: &AssetServer, def: &MissionDef, objs: &[ObjRt], map: &MapSketch) {
    let f = Fonts::load(assets);
    commands
        .spawn((
            BriefingUi,
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            BackgroundColor(INK),
            GlobalZIndex(200),
        ))
        .with_children(|root| {
            root.spawn((
                Node { width: Val::Percent(95.0), height: Val::Percent(93.0), flex_direction: FlexDirection::Row, padding: UiRect::all(Val::Px(18.0)), column_gap: Val::Px(20.0), border: UiRect::all(Val::Px(4.0)), ..default() },
                BackgroundColor(PAPER),
                BorderColor(INK),
            ))
            .with_children(|sheet| {
                // ---------------- left: personnel card
                sheet
                    .spawn(Node { width: Val::Percent(25.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), ..default() })
                    .with_children(|c| {
                        c.spawn(txt(&f.type_, "C.O.D. - PERSONNEL FILE", 15.0, INK));
                        // photo panel with silhouette + paper clip
                        c.spawn((
                            Node { width: Val::Percent(100.0), height: Val::Px(230.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::End, border: UiRect::all(Val::Px(3.0)), overflow: Overflow::clip(), ..default() },
                            BackgroundColor(Color::srgb(0.62, 0.60, 0.55)),
                            BorderColor(INK),
                        ))
                        .with_children(|ph| {
                            ph.spawn((Node { width: Val::Px(84.0), height: Val::Px(96.0), margin: UiRect::bottom(Val::Px(-6.0)), ..default() }, BackgroundColor(Color::srgb(0.20, 0.19, 0.21)), BorderRadius::all(Val::Percent(50.0))));
                            ph.spawn((Node { width: Val::Px(210.0), height: Val::Px(100.0), ..default() }, BackgroundColor(Color::srgb(0.16, 0.15, 0.17)), BorderRadius::top(Val::Px(70.0))));
                            ph.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(8.0), bottom: Val::Px(4.0), ..default() }, txt(&f.type_, format!("PHOTO - {}", def.agent_name.to_uppercase()), 12.0, PAPER)));
                            ph.spawn((Node { position_type: PositionType::Absolute, top: Val::Px(-4.0), left: Val::Px(18.0), width: Val::Px(14.0), height: Val::Px(46.0), border: UiRect::all(Val::Px(2.0)), ..default() }, BorderColor(Color::srgb(0.75, 0.75, 0.78)), BorderRadius::all(Val::Px(7.0))));
                        });
                        c.spawn(txt(&f.type_, format!("AGENT  {}", def.agent_name), 22.0, INK));
                        c.spawn(txt(&f.type_, "MATRICULE", 12.0, INK));
                        stamp(c, &f.type_, &def.agent_matricule, 27.0, -5.0);
                        c.spawn(txt(&f.type_, format!("YEAR   {}", def.year), 16.0, INK));
                        c.spawn(txt(&f.type_, format!("PLACE  {}, {}", def.city, def.country), 16.0, INK));
                        c.spawn(txt(&f.type_, format!("SITE   {}", def.location), 16.0, INK));
                        c.spawn(txt(&f.type_, missions::conditions_line(def), 15.0, INK));
                        c.spawn(txt(&f.type_, format!("PAR    {}", mmss(def.par_time_s)), 16.0, INK));
                        c.spawn(txt(&f.hand, "inspired by:", 15.0, STAMP_RED));
                        for film in &def.film_inspirations {
                            c.spawn(txt(&f.hand, format!("- {film}"), 16.0, INK));
                        }
                    });
                // ---------------- middle: the dossier text
                sheet
                    .spawn(Node { width: Val::Percent(45.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(12.0), ..default() })
                    .with_children(|c| {
                        c.spawn(Node { flex_direction: FlexDirection::Row, justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                            r.spawn(txt(&f.type_, format!("DOSSIER No {:02} - OPERATION {}", def.id, def.codename), 22.0, INK));
                            stamp(r, &f.type_, "TOP SECRET", 24.0, 7.0);
                        });
                        c.spawn(txt(&f.bang, def.title.to_uppercase(), 40.0, INK));
                        c.spawn((Node { width: Val::Percent(100.0), height: Val::Px(2.0), ..default() }, BackgroundColor(INK)));
                        for p in &def.briefing {
                            c.spawn(txt(&f.type_, p.clone(), 15.5, INK));
                        }
                    });
                // ---------------- right: map sketch, objectives, loadout
                sheet
                    .spawn(Node { width: Val::Percent(28.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), ..default() })
                    .with_children(|c| {
                        c.spawn(txt(&f.hand, "map sketch", 18.0, INK));
                        c.spawn((
                            Node { width: Val::Px(MAP_W + 6.0), height: Val::Px(MAP_H + 6.0), border: UiRect::all(Val::Px(3.0)), overflow: Overflow::clip(), ..default() },
                            BackgroundColor(PAPER_DARK),
                            BorderColor(INK),
                        ))
                        .with_children(|m| {
                            for (r, h) in &map.rects {
                                let a = (0.25 + h / 8.0).min(0.9);
                                m.spawn((abs_rect(*r), BackgroundColor(INK.with_alpha(a))));
                            }
                            m.spawn((abs_rect(map.start), BackgroundColor(Color::srgba(0.15, 0.55, 0.20, 0.45)), BorderColor(Color::srgb(0.10, 0.40, 0.12)), Outline::new(Val::Px(2.0), Val::ZERO, Color::srgb(0.10, 0.40, 0.12))));
                            m.spawn((abs_rect(map.end), BackgroundColor(STAMP_RED.with_alpha(0.45)), Outline::new(Val::Px(2.0), Val::ZERO, STAMP_RED)));
                            for (k, p, _) in &map.objs {
                                m.spawn((
                                    Node { position_type: PositionType::Absolute, left: Val::Px(p.x - 9.0), top: Val::Px(p.y - 9.0), width: Val::Px(18.0), height: Val::Px(18.0), border: UiRect::all(Val::Px(2.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                                    BackgroundColor(PAPER),
                                    BorderColor(STAMP_RED),
                                    BorderRadius::all(Val::Percent(50.0)),
                                ))
                                .with_children(|b| {
                                    b.spawn(txt(&f.comic, k.to_string(), 11.0, STAMP_RED));
                                });
                            }
                        });
                        c.spawn(txt(&f.hand, "start = green   exit = red", 13.0, INK));
                        if def.id == co_world::RANGE_LEVEL_ID && objs.is_empty() {
                            c.spawn(txt(&f.type_, "DRILLS", 18.0, INK));
                            for (i, d) in missions::RANGE_DRILLS.iter().enumerate() {
                                c.spawn(txt(&f.type_, format!("{}. {d}", i + 1), 13.5, INK));
                            }
                        } else {
                            c.spawn(txt(&f.type_, "OBJECTIVES", 18.0, INK));
                        }
                        for o in objs {
                            let opt = if o.optional { " (optional)" } else { "" };
                            c.spawn(txt(&f.type_, format!("[ ] {}. {}{}  +{}", o.id % 10, o.label, opt, o.score), 13.5, INK));
                            c.spawn(txt(&f.type_, format!("      {}", kind_tag(o.kind)), 11.0, STAMP_RED));
                        }
                        c.spawn(txt(&f.type_, "LOADOUT", 18.0, INK));
                        for (i, w) in def.loadout.iter().enumerate() {
                            let name = co_combat::weapons::by_name(w).map(|d| d.name.to_string()).unwrap_or_else(|| w.clone());
                            c.spawn(txt(&f.type_, format!("{}. {name}", i + 1), 14.0, INK));
                        }
                        c.spawn(Node { flex_grow: 1.0, ..default() });
                        c.spawn(txt(&f.bang, "PRESS [SPACE] / (A) TO BEGIN", 28.0, STAMP_RED));
                    });
            });
        });
}

fn spawn_pause(commands: &mut Commands, assets: &AssetServer) {
    let f = Fonts::load(assets);
    commands
        .spawn((
            PauseUi,
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            BackgroundColor(INK.with_alpha(0.72)),
            GlobalZIndex(205),
        ))
        .with_children(|root| {
            root.spawn((
                Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(14.0), padding: UiRect::axes(Val::Px(48.0), Val::Px(28.0)), border: UiRect::all(Val::Px(5.0)), ..default() },
                BackgroundColor(PAPER),
                BorderColor(INK),
                Transform::from_rotation(Quat::from_rotation_z(-0.012)),
            ))
            .with_children(|c| {
                c.spawn(txt(&f.bang, "PAUSED", 72.0, INK));
                c.spawn((Node { width: Val::Percent(100.0), height: Val::Px(3.0), ..default() }, BackgroundColor(INK)));
                c.spawn(txt(&f.type_, "[P]   RESUME", 26.0, INK));
                c.spawn(txt(&f.type_, "[O]   SETTINGS", 26.0, INK));
                c.spawn(txt(&f.type_, "[X]   ABORT MISSION", 26.0, STAMP_RED));
                c.spawn(txt(&f.hand, "the clock is stopped. so are they.", 18.0, INK.with_alpha(0.7)));
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn panel<'a>(p: &'a mut ChildSpawnerCommands, bg: Color, width: Val, angle_deg: f32) -> EntityCommands<'a> {
    p.spawn((
        Node { width, height: Val::Percent(100.0), flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Px(14.0)), row_gap: Val::Px(6.0), border: UiRect::all(Val::Px(5.0)), ..default() },
        BackgroundColor(bg),
        BorderColor(INK),
        Transform::from_rotation(Quat::from_rotation_z(angle_deg.to_radians())),
    ))
}

fn spawn_debrief(commands: &mut Commands, assets: &AssetServer, pal: &Palette, def: &MissionDef, objs: &[ObjRt], stats: &RunStats, card: &ScoreCard) {
    let f = Fonts::load(assets);
    let (red, yellow, blue) = (pal.accents[0], pal.accents[1], pal.accents[2]);
    let headline = if stats.completed { "MISSION ACCOMPLISHED!" } else { "MISSION FAILED!" };
    commands
        .spawn((
            DebriefUi,
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Percent(2.5)), row_gap: Val::Px(16.0), ..default() },
            BackgroundColor(INK.with_alpha(0.95)),
            GlobalZIndex(210),
        ))
        .with_children(|root| {
            // title strip
            root.spawn((
                Node { width: Val::Percent(100.0), flex_direction: FlexDirection::Row, justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(24.0), Val::Px(8.0)), border: UiRect::all(Val::Px(5.0)), ..default() },
                BackgroundColor(yellow),
                BorderColor(INK),
            ))
            .with_children(|t| {
                t.spawn(txt(&f.bang, headline, 76.0, INK));
                t.spawn(txt(&f.type_, format!("OPERATION {}  -  {}\nAGENT {}  {}\n{}, {} {}", def.codename, def.title, def.agent_name, def.agent_matricule, def.city, def.country, def.year), 18.0, INK));
            });
            // four score panels
            root.spawn(Node { width: Val::Percent(100.0), height: Val::Percent(48.0), flex_direction: FlexDirection::Row, column_gap: Val::Px(16.0), ..default() }).with_children(|row| {
                panel(row, PAPER, Val::Percent(31.0), -0.8).with_children(|p| {
                    p.spawn(txt(&f.bang, "OBJECTIVES", 38.0, INK));
                    for o in objs {
                        let mark = if o.done { "[X]" } else if o.failed { "[-]" } else { "[ ]" };
                        let pts = if o.done { format!("+{}", o.score) } else { "0".into() };
                        p.spawn(txt(&f.comic, format!("{mark} {}  {pts}", o.label), 16.0, if o.done { INK } else { INK.with_alpha(0.55) }));
                    }
                    p.spawn(Node { flex_grow: 1.0, ..default() });
                    p.spawn(txt(&f.bang, format!("+{}", card.objectives), 48.0, red));
                });
                panel(row, PAPER, Val::Percent(20.0), 0.9).with_children(|p| {
                    p.spawn(txt(&f.bang, "SPEED", 38.0, INK));
                    p.spawn(txt(&f.comic, format!("TIME  {}", mmss(stats.elapsed_s)), 22.0, INK));
                    p.spawn(txt(&f.comic, format!("PAR   {}", mmss(stats.par_time_s)), 22.0, INK));
                    p.spawn(txt(&f.hand, if stats.elapsed_s <= stats.par_time_s { "under par!" } else { "over par..." }, 20.0, blue));
                    p.spawn(Node { flex_grow: 1.0, ..default() });
                    p.spawn(txt(&f.bang, format!("+{}", card.speed), 48.0, red));
                });
                panel(row, PAPER, Val::Percent(20.0), -0.6).with_children(|p| {
                    p.spawn(txt(&f.bang, "ACCURACY", 38.0, INK));
                    p.spawn(txt(&f.comic, format!("SHOTS  {}", stats.shots_fired), 22.0, INK));
                    p.spawn(txt(&f.comic, format!("HITS   {}", stats.shots_hit), 22.0, INK));
                    p.spawn(txt(&f.comic, format!("HEADSHOTS  {}", stats.headshots), 22.0, INK));
                    p.spawn(txt(&f.hand, format!("{:.0}% on target", card.accuracy_ratio * 100.0), 20.0, blue));
                    p.spawn(Node { flex_grow: 1.0, ..default() });
                    p.spawn(txt(&f.bang, format!("+{}", card.accuracy), 48.0, red));
                });
                panel(row, PAPER, Val::Percent(29.0), 0.7).with_children(|p| {
                    p.spawn(txt(&f.bang, "STYLE", 38.0, INK));
                    if card.style_lines.is_empty() {
                        p.spawn(txt(&f.hand, "no style. just business.", 20.0, blue));
                    }
                    for l in &card.style_lines {
                        p.spawn(txt(&f.comic, format!("{} x{}  +{}", l.label, l.count, l.points), 18.0, INK));
                    }
                    p.spawn(Node { flex_grow: 1.0, ..default() });
                    p.spawn(txt(&f.bang, format!("+{}", card.style), 48.0, red));
                });
            });
            // total + grade
            root.spawn(Node { width: Val::Percent(100.0), flex_grow: 1.0, flex_direction: FlexDirection::Row, column_gap: Val::Px(16.0), ..default() }).with_children(|row| {
                panel(row, PAPER, Val::Percent(62.0), 0.0).with_children(|p| {
                    p.spawn(txt(&f.bang, "TOTAL SCORE", 40.0, INK));
                    p.spawn(txt(&f.bang, card.total.to_string(), 120.0, INK));
                    p.spawn(txt(&f.type_, format!("{:.0}% of the Directorate's par file", card.percent * 100.0), 18.0, INK));
                });
                panel(row, red, Val::Percent(36.0), -1.5).with_children(|p| {
                    p.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(24.0), ..default() }).with_children(|g| {
                        g.spawn(txt(&f.bang, "GRADE", 52.0, PAPER));
                        g.spawn((txt(&f.bang, card.grade.to_string(), 170.0, PAPER), Transform::from_rotation(Quat::from_rotation_z(-0.12))));
                    });
                    p.spawn(txt(&f.hand, if card.grade == 'S' || card.grade == 'A' { "KA-CHING!" } else if stats.completed { "FILED." } else { "K.I.A." }, 34.0, yellow));
                });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sim_runs_only_while_running_and_unpaused() {
        assert!(sim_should_pause(Phase::Briefing, false));
        assert!(sim_should_pause(Phase::Debrief, false));
        assert!(!sim_should_pause(Phase::Running, false));
        assert!(sim_should_pause(Phase::Running, true));
    }

    #[test]
    fn finish_rules_death_and_abort_fail_end_zone_needs_required() {
        assert_eq!(finish_state(true, true, false, false), Some(true));
        assert_eq!(finish_state(true, false, false, false), None, "end zone without the required objectives keeps playing");
        assert_eq!(finish_state(false, true, false, false), None);
        assert_eq!(finish_state(true, true, true, false), Some(false), "death in the end zone is still a failure");
        assert_eq!(finish_state(false, false, false, true), Some(false), "abort from the pause menu = failed debrief");
    }

    #[test]
    fn seg_dist_links_hit_to_streak() {
        let (a, b) = (Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0));
        assert!(seg_dist(Vec3::new(5.0, 0.5, 0.0), a, b) <= LINK_M);
        assert!(seg_dist(Vec3::new(12.0, 0.0, 0.0), a, b) > LINK_M);
    }
}

// ============================================================== wave 5 (TACTICS4): world markers, range exit

/// A5: one floating comic marker per objective (yellow = required, cyan = optional, green = exit once every required
/// objective is done). Reach/Retrieve/Sabotage/Rescue sit over their spot (unplaced ones over the exit); Eliminate
/// follows its target actor; StayUndetected has nothing to point at. Hidden when done / failed.
#[derive(Component)]
struct ObjMarker {
    /// Objective id, or 0 = the exit.
    id: u32,
}

#[derive(Default)]
struct MarkerSt {
    built: bool,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn objective_markers(
    mut commands: Commands,
    mut st: Local<MarkerSt>,
    rt: Res<MissionRt>,
    level: Res<LevelInfo>,
    real: Res<Time<Real>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    actors: Query<(&Actor, &GlobalTransform), Without<ObjMarker>>,
    mut markers: Query<(&ObjMarker, &mut Transform, &mut Visibility)>,
    mut tel: ResMut<Telemetry>,
) {
    if tactics4_off() || rt.objs.is_empty() && !rt.range {
        return;
    }
    if !st.built {
        st.built = true;
        if rt.range {
            return;
        }
        let mesh = meshes.add(Cuboid::new(0.42, 0.42, 0.42));
        let stem = meshes.add(Cuboid::new(0.06, 0.9, 0.06));
        let mat = |m: &mut Assets<StandardMaterial>, c: Color| m.add(StandardMaterial { base_color: c, emissive: c.to_linear() * 3.0, unlit: true, ..default() });
        let yellow = mat(&mut mats, Color::srgb(1.0, 0.82, 0.10));
        let cyan = mat(&mut mats, Color::srgb(0.25, 0.85, 1.0));
        let green = mat(&mut mats, Color::srgb(0.30, 0.95, 0.35));
        let ink = mat(&mut mats, Color::srgb(0.05, 0.05, 0.06));
        let mut ids: Vec<(u32, Handle<StandardMaterial>)> = rt.objs.iter().filter(|o| o.kind != ObjectiveKind::StayUndetected).map(|o| (o.id, if o.optional { cyan.clone() } else { yellow.clone() })).collect();
        ids.push((0, green));
        for (id, m) in ids {
            commands
                .spawn((Name::new(format!("ObjMarker{id}")), ObjMarker { id }, Transform::from_xyz(0.0, -100.0, 0.0), Visibility::Hidden))
                .with_children(|c| {
                    c.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()), Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_4))));
                    c.spawn((Mesh3d(stem.clone()), MeshMaterial3d(ink.clone()), Transform::from_xyz(0.0, -0.7, 0.0)));
                });
        }
        return;
    }
    let t = real.elapsed_secs();
    let required_done = rt.objs.iter().filter(|o| !o.optional && o.kind != ObjectiveKind::StayUndetected).all(|o| o.done);
    let exit = level.end_zone.center().with_y(level.end_zone.min.y);
    let running = rt.phase == Phase::Running;
    let (mut shown, mut missing) = (0u32, 0u32);
    for (m, mut tf, mut vis) in &mut markers {
        let spot: Option<Vec3> = if m.id == 0 {
            required_done.then_some(exit)
        } else {
            rt.objs.iter().find(|o| o.id == m.id).filter(|o| !o.done && !o.failed).and_then(|o| match o.kind {
                ObjectiveKind::Eliminate => match rt.target.and_then(|id| actors.iter().find(|(a, _)| a.id == id)) {
                    Some((_, g)) => Some(g.translation() + Vec3::Y * if m.id / 10 == co_world::FINALE_MISSION_ID { 2.6 } else { 0.6 }),
                    None => {
                        missing += 1;
                        None
                    }
                },
                _ if o.radius <= 0.0 => Some(exit),
                _ => Some(o.pos),
            })
        };
        match (spot, running) {
            (Some(p), true) => {
                tf.translation = p + Vec3::Y * (2.3 + 0.12 * (t * 2.2 + m.id as f32).sin());
                tf.rotation = Quat::from_rotation_y(t * 1.4);
                if *vis != Visibility::Inherited {
                    *vis = Visibility::Inherited;
                }
                shown += 1;
            }
            _ => {
                if *vis != Visibility::Hidden {
                    *vis = Visibility::Hidden;
                }
            }
        }
    }
    tel.set("mission_markers_shown", shown as f64);
    tel.set("mission_markers_missing", missing as f64);
}

/// R1: on the range, Esc or [M] (pad Select is Sneak, so keyboard only) returns to the menu by re-executing the
/// binary (`flow::relaunch --menu`). Harness runs never relaunch: they only count the request in telemetry.
fn range_exit(
    mut rt: ResMut<MissionRt>,
    mode: Res<AppMode>,
    args: Res<Args>,
    real: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut exit: EventWriter<AppExit>,
    mut tel: ResMut<Telemetry>,
    mut st: Local<(Option<f32>, bool)>,
) {
    if !rt.range {
        return;
    }
    if rt.phase == Phase::Running && !rt.range_leave {
        let test = std::env::var("CO_TACTICS4_RANGE_EXIT_AT").ok().and_then(|v| v.parse::<f32>().ok()).is_some_and(|at| rt.run_t >= at);
        if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyM) || test {
            // track_mission finishes the run next frame (completed visit -> progress.json), then we relaunch the menu.
            rt.range_leave = true;
            tel.add("range_exit_requests", 1.0);
        }
        return;
    }
    if !rt.range_leave || rt.phase != Phase::Debrief || st.1 {
        return;
    }
    let since = *st.0.get_or_insert(real.elapsed_secs());
    // Give progress.rs a moment to write progress.json; harness runs never relaunch.
    if real.elapsed_secs() - since < 0.4 || *mode != AppMode::Mission {
        return;
    }
    match crate::flow::relaunch(&["--menu".to_string()], &args.passthrough, &[]) {
        Ok(pid) => {
            info!("[range] back to the menu (pid {pid}); exiting");
            st.1 = true;
            exit.write(AppExit::Success);
        }
        Err(e) => warn!("[range] relaunch failed: {e}"),
    }
}
