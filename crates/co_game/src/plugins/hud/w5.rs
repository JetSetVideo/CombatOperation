//! FX6 (wave 5b) HUD for the new systems:
//!   * objective checklist under the récitatif (every objective, all mission long: box / tick, optional ones marked +)
//!     and a comic rubber STAMP slammed onto an objective the moment it is ticked (era-lettered: ACCOMPLI! / DONE! /
//!     CLEAR! / CLOSED.);
//!   * barrel heat gauge over the weapon card (ARMS `WeaponHeat.heat01`, OVERHEAT! when locked);
//!   * 40 mm launcher shells (pips) when the held weapon is a launcher (ARMS `LoadoutView` ammo);
//!   * boss health bar for GOLIATH (CHAR5 `RobotState::health01`, armour plates as segments, phase pips).
//! Kill switch `CO_FX6_OFF=1` (or `CO_FX6_HUD_OFF=1`). QA hooks (display only): `CO_FX6_TEST_STAMP=<s>[,<every>]` ticks the
//! next objective at app time s (then every <every> s), `CO_FX6_TEST_HEAT=<0..1>`, `CO_FX6_TEST_BOSS=1` (fake GOLIATH that
//! loses a part every 2 s), `CO_FX6_TEST_LAUNCHER=<n>` (launcher pips with n shells).
use super::{HudState, CAPTION_YELLOW, EDGE, FONT_HEAD, FONT_TEXT, OBJ_W};
use crate::state::*;
use bevy::prelude::*;
use co_core::RobotPart;

pub const N_ROWS: usize = 8;
pub const N_PLATES: usize = 7;
pub const STAMP_LIFE: f32 = 2.2;
pub const STAMP_RED: Color = Color::srgb(0.80, 0.10, 0.08);

/// Stamp wording by era (same year bands as the FX lettering).
pub fn stamp_word(year: u32) -> &'static str {
    match year {
        0..=1965 => "ACCOMPLI !",
        1966..=1985 => "DONE!",
        1986..=2000 => "CLEAR!!",
        _ => "CLOSED.",
    }
}

/// Stamp slam: scale 2.3 -> 1.0 in 0.12 s with a small bounce, hold, then shrink/fade from 1.7 s. (scale, alpha)
pub fn stamp_anim(age: f32) -> (f32, f32) {
    if age < 0.12 {
        (2.3 - 1.3 * (age / 0.12), (age / 0.06).min(1.0))
    } else if age < 0.22 {
        (1.0 - 0.06 * ((age - 0.12) / 0.1 * std::f32::consts::PI).sin(), 1.0)
    } else if age < 1.7 {
        (1.0, 1.0)
    } else {
        let k = ((age - 1.7) / (STAMP_LIFE - 1.7)).clamp(0.0, 1.0);
        (1.0 - 0.35 * k, 1.0 - k)
    }
}

/// One checklist row (box / tick, optional prefix +), upper case, ellipsized to `n` chars.
pub fn row_text(label: &str, done: bool, optional: bool, n: usize) -> String {
    let mark = if done { "\u{2714}" } else { "\u{25a1}" };
    let plus = if optional { "+ " } else { "" };
    format!("{mark} {plus}{}", super::ellipsize(&label.to_uppercase(), n))
}

/// Heat gauge fill colour: cold blue-grey -> yellow -> red.
pub fn heat_color(h: f32) -> Color {
    let h = h.clamp(0.0, 1.0);
    if h < 0.5 {
        let k = h / 0.5;
        Color::srgb(0.45 + 0.53 * k, 0.55 + 0.27 * k, 0.65 - 0.45 * k)
    } else {
        let k = (h - 0.5) / 0.5;
        Color::srgb(0.98 - 0.13 * k, 0.82 - 0.68 * k, 0.2 - 0.1 * k)
    }
}

pub fn is_launcher(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("launcher") || n.contains("m79") || n.contains("40mm") || n.contains("40 mm")
}

#[derive(Component)]
pub struct W5Row(pub usize);
#[derive(Component)]
pub struct W5Stamp;
#[derive(Component)]
pub struct W5StampText;
#[derive(Component)]
pub struct W5Heat;
#[derive(Component)]
pub struct W5HeatFill;
#[derive(Component)]
pub struct W5HeatText;
#[derive(Component)]
pub struct W5Shells;
#[derive(Component)]
pub struct W5Shell(pub usize);
#[derive(Component)]
pub struct W5ShellText;
#[derive(Component)]
pub struct W5Boss;
#[derive(Component)]
pub struct W5BossFill;
#[derive(Component)]
pub struct W5BossText;
#[derive(Component)]
pub struct W5Plate(pub usize);

#[derive(Resource, Default)]
pub struct HudW5 {
    pub off: bool,
    pub list: Option<Entity>,
    pub prev: Vec<(u32, bool)>,
    pub stamp: Option<(usize, f32)>,
    pub test_stamp: Option<(f32, f32)>,
    pub test_done: Vec<u32>,
    pub test_heat: Option<f32>,
    pub test_boss: bool,
    pub boss_t: f32,
    pub boss_fake: Option<RobotState>,
    pub test_launcher: Option<u32>,
    // counters
    pub stamps: u64,
    pub rows: u32,
    pub heat_shown: bool,
    pub heat_frac: f32,
    pub shells_shown: u32,
    pub boss_shown: bool,
    pub boss_frac: f32,
    pub boss_plates: u32,
}

const N_SHELLS: usize = 6;

pub fn spawn_w5(mut commands: Commands, asset_server: Res<AssetServer>, palette: Res<Palette>, level: Res<LevelInfo>, mut w: ResMut<HudW5>) {
    w.off = std::env::var("CO_FX6_OFF").is_ok_and(|v| v == "1") || std::env::var("CO_FX6_HUD_OFF").is_ok_and(|v| v == "1");
    w.test_stamp = std::env::var("CO_FX6_TEST_STAMP").ok().and_then(|v| {
        let mut it = v.split(',').map(|x| x.trim().parse::<f32>().ok());
        let at = it.next()??;
        Some((at, it.next().flatten().unwrap_or(0.0)))
    });
    w.test_heat = std::env::var("CO_FX6_TEST_HEAT").ok().and_then(|v| v.parse().ok());
    w.test_boss = std::env::var("CO_FX6_TEST_BOSS").is_ok_and(|v| v == "1");
    w.test_launcher = std::env::var("CO_FX6_TEST_LAUNCHER").ok().and_then(|v| v.parse().ok());
    let text = asset_server.load(FONT_TEXT);
    let head = asset_server.load(FONT_HEAD);
    let ink = palette.ink;
    // checklist: a cream strip under the récitatif card, one Text per row
    let list = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(EDGE + 6.0),
                top: Val::Px(150.0),
                width: Val::Px(OBJ_W - 12.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                border: UiRect::all(Val::Px(2.0)),
                row_gap: Val::Px(1.0),
                ..default()
            },
            BackgroundColor(palette.paper.with_alpha(0.86)),
            BorderColor(ink),
            Transform::default(),
            GlobalZIndex(7),
            Visibility::Hidden,
        ))
        .id();
    w.list = Some(list);
    for i in 0..N_ROWS {
        commands.spawn((Text::new(""), TextFont { font: text.clone(), font_size: 14.0, ..default() }, TextColor(ink), Node { display: Display::None, ..default() }, W5Row(i), ChildOf(list)));
    }
    // rubber stamp
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                padding: UiRect::axes(Val::Px(12.0), Val::Px(2.0)),
                border: UiRect::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(Color::NONE),
            BorderColor(STAMP_RED),
            Transform::default(),
            GlobalZIndex(9),
            Visibility::Hidden,
            W5Stamp,
        ))
        .with_children(|p| {
            p.spawn((Text::new(stamp_word(level.era_year)), TextFont { font: head.clone(), font_size: 30.0, ..default() }, TextColor(STAMP_RED), W5StampText));
        });
    // heat gauge
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: Val::Px(320.0), height: Val::Px(26.0), border: UiRect::all(Val::Px(3.0)), align_items: AlignItems::Center, ..default() },
            BackgroundColor(palette.paper.with_alpha(0.9)),
            BorderColor(ink),
            Transform::default(),
            GlobalZIndex(7),
            Visibility::Hidden,
            W5Heat,
        ))
        .with_children(|p| {
            p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(heat_color(0.0)), W5HeatFill));
            p.spawn((Text::new("HEAT"), TextFont { font: head.clone(), font_size: 15.0, ..default() }, TextColor(ink), Node { margin: UiRect::left(Val::Px(8.0)), ..default() }, W5HeatText));
        });
    // launcher shells
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(5.0), ..default() },
            Transform::default(),
            GlobalZIndex(7),
            Visibility::Hidden,
            W5Shells,
        ))
        .with_children(|p| {
            for i in 0..N_SHELLS {
                p.spawn((Node { width: Val::Px(14.0), height: Val::Px(26.0), border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(Color::srgb(0.48, 0.52, 0.30)), BorderColor(ink), BorderRadius::top(Val::Px(7.0)), W5Shell(i)));
            }
            p.spawn((Text::new(""), TextFont { font: head.clone(), font_size: 18.0, ..default() }, TextColor(ink), TextShadow { offset: Vec2::splat(1.5), color: palette.paper }, W5ShellText));
        });
    // boss bar: caption + red bar + plate segments
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(520.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(6.0)),
                border: UiRect::all(Val::Px(3.0)),
                row_gap: Val::Px(4.0),
                ..default()
            },
            BackgroundColor(CAPTION_YELLOW),
            BorderColor(ink),
            Transform::default(),
            GlobalZIndex(7),
            Visibility::Hidden,
            W5Boss,
        ))
        .with_children(|p| {
            p.spawn((Text::new("GOLIATH"), TextFont { font: head.clone(), font_size: 22.0, ..default() }, TextColor(ink), W5BossText));
            p.spawn((Node { width: Val::Percent(100.0), height: Val::Px(18.0), border: UiRect::all(Val::Px(3.0)), ..default() }, BackgroundColor(palette.paper), BorderColor(ink))).with_children(|b| {
                b.spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(STAMP_RED), W5BossFill));
            });
            p.spawn(Node { width: Val::Percent(100.0), flex_direction: FlexDirection::Row, justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                for i in 0..N_PLATES {
                    r.spawn((Node { width: Val::Percent(12.0), height: Val::Px(10.0), border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(Color::srgb(0.55, 0.58, 0.62)), BorderColor(ink), W5Plate(i)));
                }
            });
        });
}

fn show(v: &mut Visibility, on: bool) {
    let want = if on { Visibility::Inherited } else { Visibility::Hidden };
    if *v != want {
        *v = want;
    }
}

type ListQ<'w, 's> = Query<'w, 's, (&'static mut Node, &'static mut Visibility), (Without<W5Row>, Without<W5Stamp>, Without<W5Heat>, Without<W5HeatFill>, Without<W5Shells>, Without<W5Shell>, Without<W5Boss>, Without<W5BossFill>, Without<W5Plate>)>;
type RowQ<'w, 's> = Query<'w, 's, (&'static W5Row, &'static mut Text, &'static mut TextColor, &'static mut Node), (Without<W5Stamp>, Without<W5StampText>, Without<W5HeatText>, Without<W5ShellText>, Without<W5BossText>)>;
type StampQ<'w, 's> = Query<'w, 's, (&'static mut Node, &'static mut Transform, &'static mut Visibility, &'static mut BorderColor), (With<W5Stamp>, Without<W5Row>, Without<W5Heat>, Without<W5Shells>, Without<W5Boss>)>;
type HeatQ<'w, 's> = Query<'w, 's, (&'static mut Node, &'static mut Visibility), (With<W5Heat>, Without<W5Row>, Without<W5Stamp>, Without<W5HeatFill>, Without<W5Shells>, Without<W5Shell>, Without<W5Boss>, Without<W5BossFill>, Without<W5Plate>)>;
type HeatFillQ<'w, 's> = Query<'w, 's, (&'static mut Node, &'static mut BackgroundColor), (With<W5HeatFill>, Without<W5Row>, Without<W5Stamp>, Without<W5Heat>, Without<W5Shells>, Without<W5Shell>, Without<W5Boss>, Without<W5BossFill>, Without<W5Plate>)>;
type ShellsQ<'w, 's> = Query<'w, 's, (&'static mut Node, &'static mut Visibility), (With<W5Shells>, Without<W5Row>, Without<W5Stamp>, Without<W5Heat>, Without<W5HeatFill>, Without<W5Shell>, Without<W5Boss>, Without<W5BossFill>, Without<W5Plate>)>;
type ShellQ<'w, 's> = Query<'w, 's, (&'static W5Shell, &'static mut Node, &'static mut BackgroundColor), (Without<W5Row>, Without<W5Stamp>, Without<W5Heat>, Without<W5HeatFill>, Without<W5Shells>, Without<W5Boss>, Without<W5BossFill>, Without<W5Plate>)>;
type BossQ<'w, 's> = Query<'w, 's, (&'static mut Node, &'static mut Visibility), (With<W5Boss>, Without<W5Row>, Without<W5Stamp>, Without<W5Heat>, Without<W5HeatFill>, Without<W5Shells>, Without<W5Shell>, Without<W5BossFill>, Without<W5Plate>)>;
type BossFillQ<'w, 's> = Query<'w, 's, &'static mut Node, (With<W5BossFill>, Without<W5Row>, Without<W5Stamp>, Without<W5Heat>, Without<W5HeatFill>, Without<W5Shells>, Without<W5Shell>, Without<W5Boss>, Without<W5Plate>)>;
type PlateQ<'w, 's> = Query<'w, 's, (&'static W5Plate, &'static mut BackgroundColor), (Without<W5Row>, Without<W5Stamp>, Without<W5Heat>, Without<W5HeatFill>, Without<W5Shells>, Without<W5Shell>, Without<W5Boss>, Without<W5BossFill>)>;
type TextsQ<'w, 's> = Query<'w, 's, (&'static mut Text, &'static mut TextColor, Option<&'static W5StampText>, Option<&'static W5HeatText>, Option<&'static W5ShellText>), (Without<W5Row>, Or<(With<W5StampText>, With<W5HeatText>, With<W5ShellText>)>)>;

fn setw(n: &mut Node, w: Val) {
    if n.width != w {
        n.width = w;
    }
}

fn at(n: &mut Node, l: f32, t: f32) {
    if n.left != Val::Px(l) {
        n.left = Val::Px(l);
    }
    if n.top != Val::Px(t) {
        n.top = Val::Px(t);
    }
}

/// Objective checklist + stamps, heat gauge, launcher shells, boss bar.
#[allow(clippy::too_many_arguments)]
pub fn hud_w5(
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut w: ResMut<HudW5>,
    st: Res<HudState>,
    res: (Res<MissionStatus>, Res<LevelInfo>, Res<Palette>, Res<CameraFx>, Res<Time<Virtual>>),
    windows: Query<&Window>,
    vis_of: Query<(&InheritedVisibility, &ComputedNode, &GlobalTransform)>,
    player: Query<(Option<&WeaponHeat>, Option<&LoadoutView>, &GlobalTransform), With<Player>>,
    robots: Query<(&RobotState, &GlobalTransform)>,
    mut q: (ListQ, RowQ, StampQ, HeatQ, HeatFillQ, ShellsQ, ShellQ, BossQ, BossFillQ, PlateQ),
    mut texts: TextsQ,
    mut tel: ResMut<Telemetry>,
) {
    let (mission, _level, palette, camfx, virt) = res;
    let (list_q, rows, stamp, heat, heat_fill, shells, shell, boss, boss_fill, plates) = &mut q;
    let w = &mut *w;
    let Ok(win) = windows.single() else { return };
    let scr = Vec2::new(win.width(), win.height());
    let Some(u) = st.ui.as_ref() else { return };
    // the checklist / stamp live and hide with the récitatif card (briefing, pause, cinematics, strip cover)
    let card = vis_of.get(u.obj_card).ok();
    let card_on = !w.off && card.is_some_and(|c| c.0.get());
    let card_bottom = card.map(|(_, cn, gt)| (gt.translation().y + cn.size().y * 0.5) * cn.inverse_scale_factor()).filter(|b| b.is_finite() && *b > 20.0).unwrap_or(150.0);
    let rdt = real.delta_secs().min(0.1);
    // ---- objective data (+ QA tick hook, display only)
    if let Some((t, every)) = w.test_stamp {
        if time.elapsed_secs() >= t {
            if let Some((id, ..)) = mission.objectives.iter().find(|(id, _, d, _)| !*d && !w.test_done.contains(id)) {
                w.test_done.push(*id);
            }
            w.test_stamp = if every > 0.0 { Some((t + every, every)) } else { None };
        }
    }
    let objs: Vec<(u32, String, bool, bool)> = mission.objectives.iter().map(|(id, l, d, o)| (*id, l.clone(), *d || w.test_done.contains(id), *o)).collect();
    // rising edges -> stamp
    for (k, (id, _, done, _)) in objs.iter().enumerate() {
        let was = w.prev.iter().find(|(i, _)| i == id).map(|p| p.1);
        if was == Some(false) && *done {
            w.stamp = Some((k, 0.0));
            w.stamps += 1;
        }
    }
    w.prev = objs.iter().map(|(id, _, d, _)| (*id, *d)).collect();
    let n = objs.len().min(N_ROWS);
    w.rows = if card_on { n as u32 } else { 0 };
    if let Some(Ok((mut node, mut v))) = w.list.map(|e| list_q.get_mut(e)) {
        show(&mut v, card_on && n > 0);
        at(&mut node, EDGE + 6.0, card_bottom + 4.0);
    }
    let line_h = 14.0 * 1.3 + 1.0;
    for (r, mut txt, mut col, mut node) in rows.iter_mut() {
        let Some((_, label, done, opt)) = objs.get(r.0).filter(|_| r.0 < n) else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
        let s = row_text(label, *done, *opt, 34);
        if txt.0 != s {
            txt.0 = s;
        }
        let c = if *done { STAMP_RED } else { palette.ink };
        if col.0 != c {
            col.0 = c;
        }
    }
    // ---- stamp slam onto the ticked row
    if let Ok((mut node, mut tf, mut v, mut bc)) = stamp.single_mut() {
        match w.stamp {
            Some((k, age)) if card_on => {
                let age = age + rdt;
                w.stamp = if age > STAMP_LIFE { None } else { Some((k, age)) };
                let (sc, a) = stamp_anim(age);
                // overhangs the list's right edge on the ticked row (the row text stays readable)
                at(&mut node, EDGE + OBJ_W - 95.0, card_bottom + 4.0 + 5.0 + k as f32 * line_h - 16.0);
                tf.rotation = Quat::from_rotation_z(-0.21);
                tf.scale = Vec3::splat(sc);
                bc.0 = STAMP_RED.with_alpha(a);
                for (_, mut c, s, ..) in texts.iter_mut() {
                    if s.is_some() {
                        c.0 = STAMP_RED.with_alpha(a);
                    }
                }
                show(&mut v, true);
            }
            _ => {
                if !card_on {
                    w.stamp = None;
                }
                show(&mut v, false);
            }
        }
    }
    // ---- heat gauge (over the weapon card)
    let pl = player.single().ok();
    let (h, over) = match (pl.and_then(|p| p.0), w.test_heat) {
        (_, Some(t)) => (t.clamp(0.0, 1.0), t >= 1.0),
        (Some(hh), _) => (hh.heat01, hh.overheated),
        _ => (0.0, false),
    };
    // heat / shells / boss bar stay up while the strip covers the récitatif; they hide with the HUD (briefing, pause, cinematics)
    let hud_on = !w.off && !mission.briefing_open && !mission.finished && camfx.cinematic < 0.5 && !virt.is_paused();
    w.heat_shown = hud_on && (h > 0.03 || over);
    w.heat_frac = h;
    let wx = scr.x - 22.0 - 320.0;
    let wy = scr.y - 22.0 - 160.0;
    if let Ok((mut node, mut v)) = heat.single_mut() {
        at(&mut node, wx, wy - 34.0);
        show(&mut v, w.heat_shown);
    }
    if let Ok((mut node, mut bg)) = heat_fill.single_mut() {
        setw(&mut node, Val::Percent(h * 100.0));
        let blink = over && (real.elapsed_secs() * 6.0).fract() < 0.5;
        let c = if blink { palette.paper } else { heat_color(h) };
        if bg.0 != c {
            bg.0 = c;
        }
    }
    for (mut t, _, _, hh, _) in texts.iter_mut() {
        if hh.is_some() {
            let s = if over { "OVERHEAT!" } else { "HEAT" };
            if t.0 != s {
                t.0 = s.to_string();
            }
        }
    }
    // ---- launcher shells
    let lv = pl.and_then(|p| p.1);
    let launcher = w.test_launcher.map(|n| (n, n * 2)).or_else(|| lv.filter(|l| is_launcher(&l.weapon_name)).map(|l| (l.ammo_in_mag, l.ammo_reserve)));
    w.shells_shown = if hud_on { launcher.map_or(0, |l| l.0) } else { 0 };
    if let Ok((mut node, mut v)) = shells.single_mut() {
        at(&mut node, wx, wy - 34.0 - 34.0);
        show(&mut v, hud_on && launcher.is_some());
    }
    if let Some((mag, reserve)) = launcher {
        for (s, mut node, mut bg) in shell.iter_mut() {
            let on = (s.0 as u32) < mag.min(N_SHELLS as u32);
            let d = if (s.0 as u32) < mag.max(1).min(N_SHELLS as u32) { Display::Flex } else { Display::None };
            if node.display != d {
                node.display = d;
            }
            let c = if on { Color::srgb(0.48, 0.52, 0.30) } else { Color::NONE };
            if bg.0 != c {
                bg.0 = c;
            }
        }
        for (mut t, _, _, _, sh) in texts.iter_mut() {
            if sh.is_some() {
                let s = format!("40MM +{reserve}");
                if t.0 != s {
                    t.0 = s;
                }
            }
        }
    }
    // ---- boss bar (GOLIATH): real RobotState, else the QA fake
    if w.test_boss {
        w.boss_t += time.delta_secs();
        let fake = w.boss_fake.get_or_insert_with(|| RobotState { phase: 1, ..default() });
        if w.boss_t >= 2.0 {
            w.boss_t = 0.0;
            if let Some(p) = RobotPart::ALL.into_iter().find(|p| fake.attached[p.index()]) {
                fake.attached[p.index()] = false;
                fake.hp[p.index()] = 0.0;
                fake.phase = fake.phase.saturating_add(1).min(3);
            }
        }
    }
    let me = pl.map(|p| p.2.translation()).unwrap_or(Vec3::ZERO);
    let real_boss = robots.iter().filter(|(r, g)| r.phase > 0 || g.translation().distance(me) < 50.0).map(|(r, _)| r.clone()).next();
    let bs = real_boss.or_else(|| w.boss_fake.clone());
    w.boss_shown = hud_on && bs.is_some();
    if let Ok((mut node, mut v)) = boss.single_mut() {
        // never wider than the gap between the récitatif and the radar
        let bw = (scr.x * 0.34).min(520.0);
        setw(&mut node, Val::Px(bw));
        at(&mut node, (scr.x - bw) * 0.5, EDGE);
        show(&mut v, w.boss_shown);
    }
    if let Some(b) = &bs {
        w.boss_frac = b.health01();
        if let Ok(mut node) = boss_fill.single_mut() {
            setw(&mut node, Val::Percent(w.boss_frac * 100.0));
        }
        let plates_list: Vec<RobotPart> = RobotPart::ALL.into_iter().filter(|p| p.is_plate()).collect();
        w.boss_plates = plates_list.iter().filter(|p| b.attached[p.index()]).count() as u32;
        for (p, mut bg) in plates.iter_mut() {
            let on = plates_list.get(p.0).is_some_and(|pp| b.attached[pp.index()]);
            let c = if on { Color::srgb(0.55, 0.58, 0.62) } else { Color::NONE };
            if bg.0 != c {
                bg.0 = c;
            }
        }
    }
    tel.set("hud_obj_rows", w.rows as f64);
    tel.set("hud_obj_stamps", w.stamps as f64);
    tel.set("hud_obj_stamp_on", w.stamp.is_some() as u8 as f64);
    tel.set("hud_heat_shown", w.heat_shown as u8 as f64);
    tel.set("hud_heat_frac", w.heat_frac as f64);
    tel.set("hud_launcher_shells", w.shells_shown as f64);
    tel.set("hud_boss_shown", w.boss_shown as u8 as f64);
    tel.set("hud_boss_frac", w.boss_frac as f64);
    tel.set("hud_boss_plates", w.boss_plates as f64);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamp_slams_holds_and_fades() {
        let (s0, _) = stamp_anim(0.0);
        let (s1, a1) = stamp_anim(0.5);
        let (_, a2) = stamp_anim(STAMP_LIFE);
        assert!(s0 > 2.0 && (s1 - 1.0).abs() < 1e-5 && a1 == 1.0 && a2 == 0.0);
        assert_eq!(stamp_word(1954), "ACCOMPLI !");
        assert_eq!(stamp_word(1997), "CLEAR!!");
    }

    #[test]
    fn checklist_rows_and_heat_colours() {
        assert!(row_text("Reach the radio room", true, false, 34).starts_with('\u{2714}'));
        assert!(row_text("Stay undetected", false, true, 34).contains("+ STAY UNDETECTED"));
        assert!(row_text("Climb to the bougainvillea terrace above the pool house", false, false, 34).chars().count() <= 34 + 2);
        let (c, h) = (heat_color(0.0).to_srgba(), heat_color(1.0).to_srgba());
        assert!(c.blue > c.red && h.red > h.blue && h.red > 0.8);
        assert!(is_launcher("M79 Grenade Launcher") && !is_launcher("Walther PPK"));
    }
}
