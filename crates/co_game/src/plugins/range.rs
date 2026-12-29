//! SETS5 lane (wave 5b). D6 shooting range logic for level 12 (`--range`).
//!
//! - Weapon table: every `co_combat::weapons::catalogue()` entry laid on its slot mat (`kit_d::range_table_slot`) as
//!   GEAR's REAL model (`co_body::gear::gun_spec` parts; throwables as grenades). Walking up to a slot shows its name;
//!   `interact` there files a pickup request (`RangeRt.pickup_request`, telemetry `range_pickup_requests`) — the
//!   loadout swap itself needs ARMS (combat.rs owns `Weapons`): see `artifacts/wave5/messages-SETS5.md`.
//! - Targets (`kit_d::range_targets`, solids tagged `range target <i>`): pop-ups drop when hit and rise after 3 s,
//!   movers slide on a sinusoid; the collider (`WorldSolids` entry) and its render entity move together.
//! - Scoring: every bullet impact on an UP target scores rings 10 / 7 / 4 x distance (10 m x1, 25 m x1.5, 50 m x2.5,
//!   100 m x4; movers x1.5), one score per projectile per target.
//! - Timer course: step on the START mat -> all pop-ups drop, GO after 1 s, the clock stops when every pop-up is down.
//! - Score board: a screen panel (score, hits/shots, accuracy, course time, weapon) + per-weapon stats saved to
//!   `<progress dir>/range.json` (atomic; harness runs only with `CO_PROGRESS_DIR`, never with `CO_PROGRESS_OFF=1`).
//!   Schema `RangeFile {version, weapons: {name: WeaponStat}}` — FRONT reads it for the Codex weapon pages.
//!
//! Does nothing unless `LevelInfo.mission_id == co_world::RANGE_LEVEL_ID`. Kill switch: `CO_SETS5_OFF=1` (targets stay
//! static solids, no table models, no panel, no file). Telemetry `range_*` + `range_us`.
//! QA hook: `CO_SETS5_RANGE_TEST=1` starts the timer course at t = 1 s without walking to the mat.
use crate::state::*;
use bevy::prelude::*;
use co_core::{Aabb, GameEvent};
use co_input::context::{Candidate, Hand, Target};
use co_world::maps::kit_d::{self as kd, RangeTarget, TargetKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub struct RangePlugin;

impl Plugin for RangePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RangeRt>().add_systems(PostStartup, setup).add_systems(Update, submit_slot.in_set(ContextSet::Submit)).add_systems(Update, tick.in_set(CoSet::Destruction));
    }
}

/// The nearest gun of the table (one candidate, so the tag never jumps between neighbours by angle).
fn submit_slot(rt: Res<RangeRt>, player: Query<&GlobalTransform, With<Player>>, mut out: ResMut<ContextCandidates>) {
    let Ok(p) = player.single().map(|g| g.translation()) else { return };
    let near = rt.table.iter().enumerate().map(|(i, t)| (i, t.2, (t.2 - p).with_y(0.0).length())).filter(|x| x.2 < 1.3).min_by(|a, b| a.2.total_cmp(&b.2));
    if let Some((i, pos, dist)) = near {
        out.0.push(Candidate { hand: Hand::Take, target: Target::RangeSlot(i as u32), pos, range: 1.3, dist, clear: true, any_angle: true, word: Hand::Take.word() });
    }
}

/// Per-weapon range stats (persisted in `range.json`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WeaponStat {
    #[serde(default)]
    pub shots: u32,
    #[serde(default)]
    pub hits: u32,
    #[serde(default)]
    pub points: u32,
    #[serde(default)]
    pub bulls: u32,
    /// Best timer-course time with this weapon (s), 0 = never finished.
    #[serde(default)]
    pub best_course_s: f32,
    /// Longest distance hit (m).
    #[serde(default)]
    pub best_dist_m: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RangeFile {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub weapons: BTreeMap<String, WeaponStat>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pose {
    Up,
    /// Dropping / down since `t` (s, range clock).
    Down(f32),
}

struct Tgt {
    def: RangeTarget,
    solid: Option<usize>,
    pose: Pose,
    /// 0 = fully up, 1 = fully down (animated).
    drop: f32,
    x: f32,
    hits: u32,
    hit_by: HashSet<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Course {
    Idle,
    /// Armed at range time t (GO at t + 1).
    Armed(f32),
    Running(f32),
    Done(f32),
}

/// Range runtime (writer: SETS5 range.rs). `pickup_request` = catalogue id the player asked for at the table.
#[derive(Resource)]
pub struct RangeRt {
    active: bool,
    t: f32,
    targets: Vec<Tgt>,
    table: Vec<(&'static str, &'static str, Vec3)>,
    pub score: u32,
    pub shots: u32,
    pub hits: u32,
    course: Course,
    last_course_s: f32,
    in_start: bool,
    stats: RangeFile,
    dirty: bool,
    save_t: f32,
    pub pickup_request: Option<&'static str>,
    pickups: u32,
    panel: Option<Entity>,
    panel_text: String,
    test_course: bool,
}

impl Default for RangeRt {
    fn default() -> Self {
        Self {
            active: false,
            t: 0.0,
            targets: Vec::new(),
            table: Vec::new(),
            score: 0,
            shots: 0,
            hits: 0,
            course: Course::Idle,
            last_course_s: 0.0,
            in_start: false,
            stats: RangeFile { version: 1, weapons: BTreeMap::new() },
            dirty: false,
            save_t: 0.0,
            pickup_request: None,
            pickups: 0,
            panel: None,
            panel_text: String::new(),
            test_course: false,
        }
    }
}

fn off() -> bool {
    std::env::var("CO_SETS5_OFF").is_ok_and(|v| v == "1")
}

fn face_center(t: &RangeTarget, x: f32, drop: f32) -> Vec3 {
    let c = Vec3::new(x, t.base.y + t.size.y * 0.5, t.base.z);
    // a dropped board sinks below the ground (bullets pass over the stand)
    c - Vec3::Y * ((t.size.y + t.base.y + 0.1) * drop)
}

fn range_file_path() -> Option<std::path::PathBuf> {
    if std::env::var("CO_PROGRESS_OFF").is_ok_and(|v| v == "1") {
        return None;
    }
    Some(crate::flow::progress_dir().join("range.json"))
}

fn save_atomic(path: &std::path::Path, f: &RangeFile) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(f).unwrap_or_default())?;
    std::fs::rename(&tmp, path)
}

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    level: Res<LevelInfo>,
    mode: Option<Res<AppMode>>,
    solids: Res<WorldSolids>,
    mut rt: ResMut<RangeRt>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
    mut tel: ResMut<Telemetry>,
) {
    if level.mission_id != co_world::RANGE_LEVEL_ID || off() {
        tel.set("range_active", 0.0);
        return;
    }
    rt.active = true;
    rt.test_course = std::env::var("CO_SETS5_RANGE_TEST").is_ok_and(|v| v == "1");
    // targets <-> their WorldSolids entry (matched by centre + size: world.rs pushes the level solids in order)
    for def in kd::range_targets() {
        let c = face_center(&def, def.base.x, 0.0);
        let solid = solids.solids.iter().position(|s| (s.aabb.center() - c).length() < 0.02 && ((s.aabb.max - s.aabb.min) - def.size).abs().max_element() < 0.02);
        rt.targets.push(Tgt { def, solid, pose: Pose::Up, drop: 0.0, x: def.base.x, hits: 0, hit_by: HashSet::new() });
    }
    tel.set("range_targets", rt.targets.len() as f64);
    tel.set("range_targets_bound", rt.targets.iter().filter(|t| t.solid.is_some()).count() as f64);
    // persisted stats (scenario runs only touch a file when CO_PROGRESS_DIR is set)
    let scenario = mode.is_some_and(|m| *m == AppMode::Scenario);
    if let Some(p) = range_file_path() {
        if !scenario || std::env::var("CO_PROGRESS_DIR").is_ok() {
            if let Ok(txt) = std::fs::read_to_string(&p) {
                if let Ok(f) = serde_json::from_str::<RangeFile>(&txt) {
                    rt.stats = f;
                }
            }
        }
    }
    // the weapon table: GEAR's real models lying on their side, muzzle downrange (-Z)
    let cat = co_combat::weapons::catalogue();
    let n = cat.len();
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let cyl = meshes.add(Cylinder::new(0.5, 1.0));
    let ball = meshes.add(Sphere::new(0.5).mesh().ico(2).unwrap());
    let flat = |mats: &mut Assets<StandardMaterial>, c: [f32; 3]| mats.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: 0.6, ..default() });
    let metal = flat(&mut mats, co_body::gear::METAL_RGB);
    let accent = flat(&mut mats, co_body::gear::ACCENT_RGB);
    let mut furn_cache: BTreeMap<[u32; 3], Handle<StandardMaterial>> = BTreeMap::new();
    let olive = flat(&mut mats, [0.30, 0.34, 0.18]);
    let mut parts_total = 0usize;
    let paint = super::gear::work::paint(&mut mats);
    for (i, w) in cat.iter().enumerate() {
        // The table has `RANGE_SLOTS` mats, the catalogue may be longer: the grenades share the last one.
        let guns = cat.iter().filter(|w| w.throwable.is_none()).count();
        let slot = match cat[..i].iter().filter(|o| o.throwable.is_some() == w.throwable.is_some()).count() {
            k if w.throwable.is_some() => kd::range_table_slot(guns.min(kd::RANGE_SLOTS - 1), kd::RANGE_SLOTS) + Vec3::X * (k as f32 - 1.0) * 0.4,
            k => kd::range_table_slot(k, kd::RANGE_SLOTS.max(guns + 1)),
        };
        rt.table.push((w.id, w.name, slot));
        let parent = commands.spawn((Transform::from_translation(slot + Vec3::Y * 0.045), Visibility::default(), Name::new(format!("RangeGun {}", w.id)))).id();
        // Gate 8.2: the drawn gun (`co_body::guns8`), on its right side, touching the mat; grenades too.
        if let Some(mut m) = super::gear::work::on_show(w) {
            let lay = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
            m.transform(bevy::math::Affine3A::from_quat(lay));
            let (lo, hi) = m.bounds();
            let at = Vec3::new(-0.5 * (lo.x + hi.x), -0.043 - lo.y, -0.5 * (lo.z + hi.z));
            commands.spawn((Mesh3d(meshes.add(super::gear::work::to_mesh(&m))), MeshMaterial3d(paint.clone()), Transform::from_translation(at), ChildOf(parent)));
            parts_total += 1;
            continue;
        }
        match co_body::gear::GunFamily::from_id(w.id) {
            Some(fam) if w.throwable.is_none() => {
                let can = w.suppressed && fam != co_body::gear::GunFamily::Crossbow;
                let spec = co_body::gear::gun_spec(fam, w.length_m, can, w.era_from);
                let fc = spec.furniture.rgb();
                let fk = [fc[0].to_bits(), fc[1].to_bits(), fc[2].to_bits()];
                let furn = furn_cache.entry(fk).or_insert_with(|| flat(&mut mats, fc)).clone();
                // lie on the right side: roll the gun's up (+Y) onto -X; centre the length on the slot
                let lay = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
                let shift = Vec3::new(0.0, 0.0, spec.length * 0.5);
                for p in &spec.parts {
                    let mat = match p.mat {
                        co_body::gear::PartMat::Metal => metal.clone(),
                        co_body::gear::PartMat::Furniture => furn.clone(),
                        co_body::gear::PartMat::Accent => accent.clone(),
                    };
                    let (mesh, rot, scale) = match p.shape {
                        co_body::gear::Shape::Box => (cube.clone(), p.rot, p.size),
                        co_body::gear::Shape::Cyl => (cyl.clone(), p.rot * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), Vec3::new(p.size.x, p.size.z, p.size.y)),
                        co_body::gear::Shape::Ball => (ball.clone(), p.rot, p.size),
                    };
                    let tr = Transform { translation: lay * (p.center + shift), rotation: lay * rot, scale: scale.max(Vec3::splat(0.002)) };
                    let child = commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), tr)).id();
                    commands.entity(parent).add_child(child);
                    parts_total += 1;
                }
            }
            _ => {
                // throwables: a grenade body + fuse lever (olive / grey)
                let body = commands.spawn((Mesh3d(ball.clone()), MeshMaterial3d(olive.clone()), Transform::from_xyz(0.0, 0.03, 0.0).with_scale(Vec3::new(0.07, 0.07, 0.09)))).id();
                let lever = commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(accent.clone()), Transform::from_xyz(0.0, 0.07, 0.0).with_scale(Vec3::new(0.015, 0.02, 0.08)))).id();
                commands.entity(parent).add_children(&[body, lever]);
                parts_total += 2;
            }
        }
    }
    tel.set("range_table_guns", n as f64);
    tel.set("range_table_parts", parts_total as f64);
    // score board panel
    let font = assets.load("fonts/ComicNeue-Bold.ttf");
    let panel = commands
        .spawn((
            Text::new("RANGE"),
            TextFont { font, font_size: 17.0, ..default() },
            TextColor(Color::srgb(0.10, 0.09, 0.12)),
            BackgroundColor(Color::srgba(0.98, 0.86, 0.30, 0.92)),
            Node { position_type: PositionType::Absolute, top: Val::Percent(38.0), left: Val::Percent(1.0), padding: UiRect::all(Val::Px(6.0)), ..default() },
            Name::new("RangePanel"),
        ))
        .id();
    rt.panel = Some(panel);
    tel.set("range_active", 1.0);
}

fn ring_points(t: &RangeTarget, c: Vec3, p: Vec3) -> (u32, bool) {
    let rx = (p.x - c.x) / (t.size.x * 0.5);
    let ry = (p.y - c.y) / (t.size.y * 0.5);
    let r = (rx * rx + ry * ry).sqrt();
    let ring = if r < 0.25 { 10.0 } else if r < 0.55 { 7.0 } else { 4.0 };
    let dist = if t.dist >= 100.0 { 4.0 } else if t.dist >= 50.0 { 2.5 } else if t.dist >= 25.0 { 1.5 } else { 1.0 };
    let mv = if t.kind == TargetKind::Mover { 1.5 } else { 1.0 };
    ((ring * dist * mv) as u32, r < 0.25)
}

#[allow(clippy::too_many_arguments)]
fn tick(
    time: Res<Time>,
    mut rt: ResMut<RangeRt>,
    mut events: EventReader<SimEvent>,
    mut solids: ResMut<WorldSolids>,
    player: Query<(&Transform, &Actor, Option<&LoadoutView>), With<Player>>,
    ctx: Res<ContextAction>,
    mut xf: Query<&mut Transform, Without<Player>>,
    mut texts: Query<&mut Text>,
    mut tel: ResMut<Telemetry>,
) {
    if !rt.active {
        events.clear();
        return;
    }
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs().min(0.25);
    rt.t += dt;
    let now = rt.t;
    let (ppos, pid, weapon) = match player.single() {
        Ok((tr, a, lo)) => (tr.translation, Some(a.id), lo.map(|l| l.weapon_name.clone()).unwrap_or_default()),
        Err(_) => (Vec3::ZERO, None, String::new()),
    };
    let wkey = if weapon.is_empty() { "unknown".to_string() } else { weapon.clone() };

    // ---- course start (edge on the START mat, or the QA hook)
    let [x0, z0, x1, z1] = kd::COURSE_START;
    let in_start = ppos.x >= x0 && ppos.x <= x1 && ppos.z >= z0 && ppos.z <= z1;
    let hook = rt.test_course && now >= 1.0 && rt.course == Course::Idle;
    if (in_start && !rt.in_start) || hook {
        rt.test_course = false;
        rt.course = Course::Armed(now);
        for tg in rt.targets.iter_mut().filter(|t| t.def.kind == TargetKind::Popup) {
            tg.pose = Pose::Down(now);
            tg.hit_by.clear();
        }
    }
    rt.in_start = in_start;
    if let Course::Armed(ta) = rt.course {
        if now >= ta + 1.0 {
            rt.course = Course::Running(now);
            for tg in rt.targets.iter_mut().filter(|t| t.def.kind == TargetKind::Popup) {
                tg.pose = Pose::Up;
            }
        }
    }

    // ---- events: shots + hits
    let mut fired = 0u32;
    let mut hits: Vec<(u32, Vec3)> = vec![];
    for SimEvent(e) in events.read() {
        match *e {
            GameEvent::ShotFired { shooter, .. } if Some(shooter) == pid => fired += 1,
            GameEvent::Impact { projectile, pos, .. } => hits.push((projectile, pos)),
            GameEvent::Penetration { projectile, entry, .. } => hits.push((projectile, entry)),
            _ => {}
        }
    }
    if fired > 0 {
        rt.shots += fired;
        rt.stats.weapons.entry(wkey.clone()).or_default().shots += fired;
        rt.dirty = true;
    }
    let running = matches!(rt.course, Course::Running(_));
    for (proj, p) in hits {
        let mut scored: Option<(u32, bool, f32)> = None;
        for tg in rt.targets.iter_mut() {
            if tg.pose != Pose::Up || tg.drop > 0.3 {
                continue;
            }
            let c = face_center(&tg.def, tg.x, tg.drop);
            let h = tg.def.size * 0.5 + Vec3::splat(0.06);
            if (p - c).abs().cmple(h).all() && tg.hit_by.insert(proj) {
                let (pts, bull) = ring_points(&tg.def, c, p);
                tg.hits += 1;
                if tg.def.kind == TargetKind::Popup {
                    tg.pose = Pose::Down(now);
                }
                scored = Some((pts, bull, tg.def.dist));
                break;
            }
        }
        if let Some((pts, bull, dist)) = scored {
            rt.hits += 1;
            rt.score += pts;
            let s = rt.stats.weapons.entry(wkey.clone()).or_default();
            s.hits += 1;
            s.points += pts;
            s.bulls += bull as u32;
            s.best_dist_m = s.best_dist_m.max(dist);
            rt.dirty = true;
        }
    }
    // course finish: every pop-up down
    if let Course::Running(tg0) = rt.course {
        if rt.targets.iter().filter(|t| t.def.kind == TargetKind::Popup).all(|t| matches!(t.pose, Pose::Down(_))) {
            let secs = now - tg0;
            rt.course = Course::Done(secs);
            rt.last_course_s = secs;
            let s = rt.stats.weapons.entry(wkey.clone()).or_default();
            if s.best_course_s <= 0.0 || secs < s.best_course_s {
                s.best_course_s = secs;
            }
            rt.dirty = true;
        }
    }

    // ---- animate targets (pop-ups rise 3 s after a hit unless the course holds them down; movers slide)
    let course_live = running || matches!(rt.course, Course::Armed(_));
    let mut up = 0;
    let mut mover_x = f32::NAN;
    for tg in rt.targets.iter_mut() {
        if let Pose::Down(td) = tg.pose {
            if !course_live && now - td > 3.0 {
                tg.pose = Pose::Up;
                tg.hit_by.clear();
            }
        }
        let goal = if tg.pose == Pose::Up { 0.0 } else { 1.0 };
        tg.drop += (goal - tg.drop).clamp(-dt * 4.0, dt * 4.0);
        if tg.def.kind == TargetKind::Mover {
            tg.x = tg.def.base.x + tg.def.amp * (now * std::f32::consts::TAU / tg.def.period).sin();
            if mover_x.is_nan() {
                mover_x = tg.x;
            }
        }
        up += (tg.pose == Pose::Up && tg.drop < 0.05) as u32;
        let c = face_center(&tg.def, tg.x, tg.drop);
        if let Some(i) = tg.solid {
            if let Some(s) = solids.solids.get_mut(i) {
                s.aabb = Aabb::from_center_half(c, tg.def.size * 0.5);
                if let Some(e) = s.entity {
                    if let Ok(mut tr) = xf.get_mut(e) {
                        tr.translation = c;
                    }
                }
            }
        }
    }

    // ---- table: nearest slot hint + pickup request
    let near = rt.table.iter().map(|&(id, name, p)| (id, name, (p - ppos).with_y(0.0).length())).filter(|x| x.2 < 1.3).min_by(|a, b| a.2.total_cmp(&b.2));
    if let Some((id, _, _)) = near {
        if ctx.hand_pressed && ctx.tag.is_some_and(|t| matches!(t.target, Target::RangeSlot(_))) {
            rt.pickup_request = Some(id);
            rt.pickups += 1;
        }
    }

    // ---- save (debounced) + panel
    rt.save_t += dt;
    if rt.dirty && rt.save_t > 2.0 {
        rt.save_t = 0.0;
        rt.dirty = false;
        if let Some(p) = range_file_path() {
            if std::env::var("CO_PROGRESS_DIR").is_ok() || !cfg!(test) && !std::env::args().any(|a| a == "--scenario") {
                if save_atomic(&p, &rt.stats).is_ok() {
                    tel.add("range_saves", 1.0);
                }
            }
        }
    }
    let acc = if rt.shots > 0 { 100.0 * rt.hits as f32 / rt.shots as f32 } else { 0.0 };
    let course = match rt.course {
        Course::Idle => "step on the START mat".to_string(),
        Course::Armed(_) => "READY...".to_string(),
        Course::Running(tg0) => format!("GO! {:.1} s", now - tg0),
        Course::Done(s) => format!("{s:.2} s"),
    };
    let best = rt.stats.weapons.get(&wkey).map(|s| s.best_course_s).unwrap_or(0.0);
    let mut txt = format!(
        "SHOOTING RANGE\nSCORE {}   HITS {}/{}   ACC {:.0}%\nCOURSE {}{}\n{}",
        rt.score,
        rt.hits,
        rt.shots,
        acc,
        course,
        if best > 0.0 { format!("  (best {best:.2} s)") } else { String::new() },
        if weapon.is_empty() { String::new() } else { format!("WEAPON {weapon}") }
    );
    if let Some((_, name, _)) = near {
        txt.push_str(&format!("\nTAKE {}", name.to_uppercase()));
    }
    if txt != rt.panel_text {
        if let Some(e) = rt.panel {
            if let Ok(mut t) = texts.get_mut(e) {
                t.0 = txt.clone();
            }
        }
        rt.panel_text = txt;
    }

    tel.set("range_score", rt.score as f64);
    tel.set("range_shots", rt.shots as f64);
    tel.set("range_hits", rt.hits as f64);
    tel.set("range_targets_up", up as f64);
    tel.set("range_mover0_x", if mover_x.is_nan() { 0.0 } else { mover_x as f64 });
    tel.set(
        "range_course_state",
        match rt.course {
            Course::Idle => 0.0,
            Course::Armed(_) => 1.0,
            Course::Running(_) => 2.0,
            Course::Done(_) => 3.0,
        },
    );
    tel.set("range_course_s", match rt.course {
        Course::Running(tg0) => (now - tg0) as f64,
        _ => rt.last_course_s as f64,
    });
    tel.set("range_pickup_near", near.map_or(-1.0, |n| rt.table.iter().position(|x| x.0 == n.0).unwrap_or(0) as f64));
    tel.set("range_pickup_requests", rt.pickups as f64);
    tel.set("range_us", t0.elapsed().as_secs_f64() * 1e6);
}
