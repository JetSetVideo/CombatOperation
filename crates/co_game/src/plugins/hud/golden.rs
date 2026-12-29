//! The whole HUD on a fixed world, 130 frames, compared with values recorded before gate 7.1 took `hud.rs` apart: place, size, turn,
//! visibility, text, colours and picture of every widget. All rows of wave 7 are closed here, so this stays the proof that "off" is
//! wave 8. A new widget is spawned only while its row is on, else it shows up as a difference.
//! Recording again (`CO_W7_RECORD=1 tools/co t co_game golden`) is right only for a wanted change of the OFF picture.
use super::*;
use bevy::render::camera::{camera_system, ManualTextureViews};
use bevy::time::TimeUpdateStrategy;
use bevy::window::{ExitCondition, WindowResolution};
use co_core::{events::NoiseKind, Caliber, Capsule, EntityId};
use std::fmt::Write as _;
use std::time::Duration;

const ME: EntityId = EntityId(1);
const START: Vec3 = Vec3::new(-20.0, 0.0, 30.0);
const SHOTS: [u32; 8] = [2, 16, 28, 40, 54, 74, 96, 129];

struct Bench {
    app: App,
    me: Entity,
    cam: Entity,
    men: Vec<Entity>,
}

fn man(app: &mut App, id: u32, at: Vec3, yaw: f32, state: AlertState, level: f32) -> Entity {
    let head = at + Vec3::Y * 1.7;
    let hit = HitboxSet { parts: vec![(BodyPart::Head, Capsule::new(head, head + Vec3::Y * 0.1, 0.1))] };
    let tf = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw));
    app.world_mut().spawn((Bot, Actor { id: EntityId(id), team: 1 }, tf, GlobalTransform::from(tf), Awareness { level, state, ..default() }, Health::default(), hit)).id()
}

fn bench() -> Bench {
    let mut app = App::new();
    let window = Window { resolution: WindowResolution::new(1600.0, 900.0), ..default() };
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin { file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")), ..default() },
        WindowPlugin { primary_window: Some(window), exit_condition: ExitCondition::DontExit, close_when_requested: false },
    ))
    .init_asset::<Image>()
    .init_asset::<Font>()
    .init_resource::<ManualTextureViews>()
    .init_resource::<LevelInfo>()
    .init_resource::<SpawnPoints>()
    .insert_resource(crate::cli::Args::default())
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(16)))
    .add_plugins(crate::state::StatePlugin)
    .add_plugins(HudPlugin)
    .add_systems(First, camera_system);
    // No real level: a moved objective must not look like a changed HUD.
    let near = START;
    let zone = co_core::Aabb::new(near + Vec3::new(18.0, 0.0, -44.0), near + Vec3::new(24.0, 3.0, -38.0));
    app.insert_resource(LevelInfo { mission_id: 99, name: "La Joliette".into(), era_year: 1977, end_zone: zone, ..default() });
    app.world_mut().resource_mut::<MissionStatus>().objectives = (0..4).map(|i| (60 + i, format!("Objective {i}"), i == 0, i == 2)).collect();
    let mut st = app.world_mut().resource_mut::<HudState>();
    st.obj_mission = Some(99);
    st.obj_pos = [Vec3::X * 3.0, Vec3::new(-12.0, 0.0, 9.0), Vec3::new(60.0, 0.0, 30.0), Vec3::new(8.0, 6.0, -15.0)].iter().enumerate().map(|(i, p)| (60 + i as u32, near + *p)).collect();
    let gun = LoadoutView { ammo_in_mag: 8, ammo_reserve: 24, weapon_name: "9mm service pistol".into(), ..default() };
    let sig = StealthSignature { visibility: 0.4, noise: 0.2, light_level: 0.5 };
    let me = app.world_mut().spawn((Player, Actor { id: ME, team: 0 }, GlobalTransform::from_translation(near), AimState { yaw: 0.3, ..default() }, Kinematics { grounded: true, balance: 1.0, ..default() }, Health::default(), Stress::default(), sig, gun)).id();
    let cam = app.world_mut().spawn((MainCamera, Camera::default(), Projection::Perspective(PerspectiveProjection { fov: 52f32.to_radians(), ..default() }), GlobalTransform::default())).id();
    let men = vec![
        man(&mut app, 100, near + Vec3::new(-3.0, 0.0, -12.0), 0.4, AlertState::Suspicious, 0.3),
        man(&mut app, 101, near + Vec3::new(2.0, 0.0, -20.0), 2.0, AlertState::Unaware, 0.0),
        man(&mut app, 102, near + Vec3::new(-9.0, 0.0, -26.0), -1.2, AlertState::Searching, 0.6),
        man(&mut app, 103, near + Vec3::new(14.0, 3.0, 9.0), 3.0, AlertState::Alerted, 0.9),
        man(&mut app, 104, near + Vec3::new(-20.0, 0.0, -60.0), 0.0, AlertState::Combat, 1.0),
    ];
    Bench { app, me, cam, men }
}

impl Bench {
    fn say(&mut self, e: GameEvent) {
        self.app.world_mut().send_event(SimEvent(e));
    }
    fn gun(&mut self, f: impl Fn(&mut LoadoutView)) {
        f(&mut self.app.world_mut().get_mut::<LoadoutView>(self.me).unwrap());
    }
    fn hp(&mut self, hp: f32, cap: f32) {
        let mut h = self.app.world_mut().get_mut::<Health>(self.me).unwrap();
        (h.hp, h.regen_cap) = (hp, cap);
    }

    /// One frame of the script.
    fn frame(&mut self, f: u32) {
        let w = self.app.world_mut();
        let base = Vec3::new(f as f32 * 0.05, 0.0, f as f32 * -0.03);
        let at = START + base;
        let yaw = 0.3 - f as f32 * 0.004;
        *w.get_mut::<GlobalTransform>(self.me).unwrap() = GlobalTransform::from_translation(at);
        let eye = Transform::from_translation(at + Vec3::new(0.4, 1.7, 2.6)).with_rotation(Quat::from_rotation_y(yaw));
        *w.get_mut::<GlobalTransform>(self.cam).unwrap() = eye.into();
        let mut aim = w.get_mut::<AimState>(self.me).unwrap();
        (aim.yaw, aim.ads) = (yaw, if (12..30).contains(&f) { 1.0 } else { 0.0 });
        let hit = |victim, shooter, part, damage| GameEvent::BodyHit { victim, shooter, part, pos: at + Vec3::Y, dir: Vec3::X, damage, energy_j: 300.0, projectile: None };
        let guard = EntityId(100);
        match f {
            3 => self.say(GameEvent::Noise { pos: at, loudness: 0.3, kind: NoiseKind::Footstep, source: ME }),
            8 => self.say(GameEvent::Noise { pos: at + Vec3::new(10.0, 0.0, -14.0), loudness: 1.0, kind: NoiseKind::Gunshot, source: EntityId(103) }),
            10 => self.say(GameEvent::SmokeDeployed { pos: START + Vec3::new(-7.0, 0.0, -20.0), radius: 3.0, seconds: 0.9 }),
            15 => {
                self.gun(|g| g.ammo_in_mag = 7);
                self.say(GameEvent::ShotFired { shooter: ME, origin: at, dir: Vec3::NEG_Z, caliber: Caliber::Para9, suppressed: false });
            }
            25 => {
                self.hp(80.0, 95.0);
                self.say(hit(ME, guard, BodyPart::Chest, 20.0));
            }
            36 => {
                self.gun(|g| (g.switching, g.switch_phase, g.switch_progress) = (1.0, 1, 0.5));
                self.say(GameEvent::WeaponSwitched { who: ME, from: 0, to: 1, seconds: 1.5 });
            }
            44 => {
                let mut k = self.app.world_mut().get_mut::<Kinematics>(self.me).unwrap();
                (k.stance, k.gait) = (Stance::Crouch, Gait::Sneak);
                self.gun(|g| (g.switching, g.switch_phase, g.switch_progress, g.active_slot, g.weapon_name) = (0.4, 2, 0.5, 1, "9mm compact SMG".into()));
            }
            50 => self.hp(30.0, 90.0),
            56 => {
                self.gun(|g| (g.switching, g.switch_phase, g.switch_progress, g.ammo_in_mag, g.ammo_reserve) = (0.0, 0, 0.0, 30, 60));
                self.say(GameEvent::AlarmRaised { by: guard, pos: at, interactive: 7 });
            }
            60 => {
                let m = self.men[1];
                *self.app.world_mut().get_mut::<Awareness>(m).unwrap() = Awareness { level: 1.0, state: AlertState::Combat, ..default() };
                self.app.world_mut().resource_mut::<MissionStatus>().objectives[1].2 = true;
            }
            70 => self.say(hit(guard, ME, BodyPart::Chest, 60.0)),
            73 => {
                let m = self.men[0];
                self.app.world_mut().get_mut::<Health>(m).unwrap().alive = false;
                self.say(GameEvent::Killed { victim: guard, killer: ME, part: BodyPart::Chest });
            }
            90 => self.say(hit(EntityId(101), ME, BodyPart::Head, 100.0)),
            _ => {}
        }
        self.app.update();
    }

    /// Every widget under a root of `part`, in spawn order. A root is named by its place among ALL roots, so the drawing order counts too.
    fn dump(&mut self, part: Part, out: &mut String) {
        let w = self.app.world_mut();
        let mut roots: Vec<Entity> = w.query_filtered::<Entity, (With<Node>, Without<ChildOf>)>().iter(w).collect();
        roots.sort();
        let w = &*w;
        for (r, &root) in roots.iter().enumerate().filter(|(_, e)| part_of(w, **e) == part) {
            let mut todo = vec![(root, format!("{r}"))];
            while let Some((e, name)) = todo.pop() {
                let kids: Vec<Entity> = w.get::<Children>(e).map(|c| c.iter().collect()).unwrap_or_default();
                todo.extend(kids.iter().enumerate().rev().map(|(k, c)| (*c, format!("{name}.{k}"))));
                if w.get::<Visibility>(e) == Some(&Visibility::Hidden) {
                    continue;
                }
                line(w, e, &name, out);
            }
        }
    }
}

fn hex(c: Color) -> String {
    let v = c.to_srgba();
    format!("{:.3}/{:.3}/{:.3}/{:.3}", v.red, v.green, v.blue, v.alpha)
}

fn val(v: Val) -> String {
    match v {
        Val::Auto => "-".into(),
        Val::Px(x) => format!("{x:.2}"),
        Val::Percent(x) => format!("{x:.2}%"),
        _ => format!("{v:?}"),
    }
}

fn line(w: &World, e: Entity, name: &str, out: &mut String) {
    let n = w.get::<Node>(e).unwrap();
    let _ = write!(out, "{name} [{} {} {} {}] {}x{}", val(n.left), val(n.top), val(n.right), val(n.bottom), val(n.width), val(n.height));
    if let Some(t) = w.get::<Transform>(e).filter(|t| t.rotation != Quat::IDENTITY || t.scale != Vec3::ONE) {
        let _ = write!(out, " turn {:.3} x{:.3}", t.rotation.to_euler(EulerRot::ZYX).0, t.scale.x);
    }
    if let Some(z) = w.get::<GlobalZIndex>(e) {
        let _ = write!(out, " z{}", z.0);
    }
    if let Some(b) = w.get::<BackgroundColor>(e).filter(|b| b.0 != Color::NONE) {
        let _ = write!(out, " bg {}", hex(b.0));
    }
    if let Some(b) = w.get::<BorderColor>(e).filter(|b| b.0 != Color::NONE) {
        let _ = write!(out, " line {}", hex(b.0));
    }
    if let Some(i) = w.get::<ImageNode>(e) {
        let data = w.resource::<Assets<Image>>().get(&i.image).and_then(|i| i.data.as_ref());
        // FNV-1a of the pixels: the drawn textures moved house too.
        let sum = data.map(|d| d.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3)));
        let _ = write!(out, " img {} {:x}", hex(i.color), sum.unwrap_or(0));
    }
    if let Some(t) = w.get::<Text>(e) {
        let _ = write!(out, " {:?} {} {}", t.0, w.get::<TextFont>(e).map_or(0.0, |f| f.font_size), w.get::<TextColor>(e).map_or(String::new(), |c| hex(c.0)));
    }
    out.push('\n');
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Disc,
    Know,
    Cards,
    Rest,
}

fn part_of(w: &World, root: Entity) -> Part {
    let u = w.resource::<HudState>().ui.as_ref().unwrap();
    let top = |mut e: Entity| {
        while let Some(p) = w.get::<ChildOf>(e) {
            e = p.parent();
        }
        e
    };
    if root == top(u.disc.radar_root) {
        Part::Disc
    } else if u.know.marks.contains(&root) {
        Part::Know
    } else if [u.cards.hp_card, u.cards.wpn_name, u.vignette].map(top).contains(&root) {
        Part::Cards
    } else {
        Part::Rest
    }
}

fn compare(part: Part) {
    if !close_all_rows() {
        println!("SKIPPED: CO_W7_OFF was read before this test; run it with tools/co t");
        return;
    }
    let mut b = bench();
    let mut now = String::new();
    for f in 0..=SHOTS[SHOTS.len() - 1] {
        b.frame(f);
        if SHOTS.contains(&f) {
            let _ = writeln!(now, "== frame {f}");
            b.dump(part, &mut now);
            if part == Part::Rest {
                let tel = b.app.world().resource::<Telemetry>();
                for (k, v) in tel.counters.iter().filter(|(k, _)| k.starts_with("hud_") && !k.ends_with("_us") && !k.ends_with("_ms") && !k.contains("cpu")) {
                    let _ = writeln!(now, "{k} {v:.3}");
                }
            }
        }
    }
    let path = format!("{}/src/plugins/hud/golden/{}.txt", env!("CARGO_MANIFEST_DIR"), format!("{part:?}").to_lowercase());
    if std::env::var("CO_W7_RECORD").is_ok_and(|v| v == "1") {
        std::fs::create_dir_all(std::path::Path::new(&path).parent().unwrap()).unwrap();
        std::fs::write(&path, &now).unwrap();
        println!("RECORDED {path}: {} lines", now.lines().count());
        return;
    }
    let old = std::fs::read_to_string(&path).unwrap();
    let frame_of = |i: usize| old.lines().take(i + 1).filter(|l| l.starts_with("==")).last().unwrap_or("").to_string();
    for (i, (a, b)) in old.lines().zip(now.lines()).enumerate() {
        assert_eq!(a, b, "{part:?} line {} ({}): the picture with all rows off changed", i + 1, frame_of(i));
    }
    assert_eq!(old.lines().count(), now.lines().count(), "{part:?}: widgets came or went");
    assert!(now.lines().count() > 20, "{part:?}: nothing was drawn");
}

#[test]
fn golden_disc() {
    compare(Part::Disc);
}
#[test]
fn golden_know() {
    compare(Part::Know);
}
#[test]
fn golden_cards() {
    compare(Part::Cards);
}
#[test]
fn golden_rest() {
    compare(Part::Rest);
}

/// The systems of wave 8 still run one after the other in the same order.
#[test]
fn hud_systems_keep_their_order() {
    let mut b = bench();
    b.app.update();
    let order = ["hud_events", "reticle", "weapon_card", "health_stealth", "damage_fx", "radar", "detection_marks", "objectives", "alarm_banner", "speed_lines", "panels", "ui_audit", "hud_telemetry"];
    let names: Vec<String> = b.app.get_schedule(Update).unwrap().systems().unwrap().map(|(_, s)| s.name().to_string()).filter(|n| n.contains("::hud::")).collect();
    let last = |n: &str| n.rsplit("::").next().unwrap().to_string();
    let found: Vec<String> = names.iter().map(|n| last(n)).filter(|n| order.contains(&n.as_str())).collect();
    assert_eq!(found, order);
}
