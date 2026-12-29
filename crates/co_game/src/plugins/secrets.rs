//! Wave 8, lane SECRETS (row E2): the hidden place of a level (`co_world::maps::secrets8`), spawned at run time.
//!
//! * The walls and the panel join `WorldSolids` in the first frame, after the destruction cells are built: they stop feet, sight
//!   and rounds, and nothing chews a hole into them. `Solid.chunk` = `SECRET_CHUNK`.
//! * The hand is the one of `switches.rs`: this file offers the latch, then the find, and hears the contact as a `DoorPush`.
//!   Without that hand (S1 and S2 off) the key itself is the contact.
//! * A blast at the panel opens it too. That is loud, and honest.
//! * The find is taken once. `SecretLog::pay` puts the bonus on the score card (`mission.rs`), so the debrief shows it.
//!
//! Telemetry: `secret8_here`, `secret8_open`, `secret8_found`, `secret8_points`.
use super::switches::{clear_line, hand_reaches, HandJob, EYE_M, REACH_M};
use super::world::CurrentLevel;
use crate::state::*;
use bevy::prelude::*;
use co_core::events::NoiseKind;
use co_core::{Aabb, CueId, EntityId, GameEvent, MaterialId, Surface};
use co_input::context::{Candidate, Hand, Target};
use co_world::maps::secrets8::{secret, Glow, Move, Secret8, Work, FIND_ID, LATCH_ID, PTS_SECRET};
use co_world::scoring::ScoreCard;
use co_world::{PropDef, PropShape, SolidDef};
use std::collections::HashMap;

pub struct SecretsPlugin;

/// `Solid.chunk` of a false wall. Not `PROP_CHUNK` (loose props must hit it), not a door leaf (guards must not plan through it).
pub const SECRET_CHUNK: u32 = u32::MAX - 2;
/// The panel blocks below this.
const BLOCKS_01: f32 = 0.6;
/// The card with the find stays this long.
const CARD_S: f32 = 9.0;

impl Plugin for SecretsPlugin {
    fn build(&self, app: &mut App) {
        if w8_off("E2") {
            return;
        }
        app.init_resource::<SecretLog>()
            .add_systems(Startup, build)
            .add_systems(Update, offer.in_set(ContextSet::Submit))
            .add_systems(Update, (work, show).chain().after(CoSet::Ai).before(CoSet::Combat))
            .add_systems(Update, card.in_set(CoSet::Hud));
    }
}

/// What was found in this run. Writer: here. Reader: `mission.rs` (score card).
#[derive(Resource, Default)]
pub struct SecretLog {
    here: Option<Secret8>,
    found: bool,
}

impl SecretLog {
    pub fn pay(&self, card: &mut ScoreCard, completed: bool) {
        if let Some(s) = self.here.as_ref().filter(|_| self.found) {
            s.pay(card, completed);
        }
    }
}

#[derive(Resource)]
struct Rt {
    /// 0 shut .. 1 open, and whether it is on its way.
    open01: f32,
    opening: bool,
    /// Index of the panel in `WorldSolids`, once the walls stand.
    panel: Option<usize>,
    /// Indices in `WorldLights`: the lamp inside, the lamp that goes out.
    lights: [Option<usize>; 2],
}

/// Pieces of the place.
#[derive(Component, Clone, Copy, PartialEq)]
enum Piece {
    Panel,
    /// Only while shut.
    Before,
    /// Only once open.
    After,
}

/// Moves in the air: rest pose and a phase of its own.
#[derive(Component)]
struct Draught(Quat, f32);

/// Lamp inside (true) / the one that goes out (false), with its lumens.
#[derive(Component)]
struct Lamp(bool, f32);

// ------------------------------------------------------------------ what stands there

/// Unit meshes and shared materials, as `world.rs` makes them.
struct Shop<'a> {
    meshes: &'a mut Assets<Mesh>,
    mats: &'a mut Assets<StandardMaterial>,
    shape: HashMap<u8, Handle<Mesh>>,
    paint: HashMap<([u32; 3], u32), Handle<StandardMaterial>>,
}

impl Shop<'_> {
    fn mesh(&mut self, s: PropShape) -> Handle<Mesh> {
        let m = &mut *self.meshes;
        let make = || match s {
            PropShape::Box => m.add(Cuboid::new(1.0, 1.0, 1.0)),
            PropShape::Cylinder => m.add(Cylinder::new(0.5, 1.0)),
            PropShape::Cone => m.add(Cone { radius: 0.5, height: 1.0 }),
            PropShape::Sphere => m.add(Sphere::new(0.5).mesh().ico(2).unwrap()),
            PropShape::Capsule => m.add(Capsule3d::new(0.25, 0.5)),
            PropShape::Wedge => m.add(Extrusion::new(Triangle2d::new(Vec2::new(-0.5, -0.5), Vec2::new(0.5, -0.5), Vec2::new(-0.5, 0.5)), 1.0)),
            PropShape::Torus => m.add(Torus { minor_radius: 0.1, major_radius: 0.4 }),
        };
        self.shape.entry(s as u8).or_insert_with(make).clone()
    }
    fn paint(&mut self, c: [f32; 3], glow: f32) -> Handle<StandardMaterial> {
        let mats = &mut *self.mats;
        let make = || {
            let g = if glow > 0.0 { glow.clamp(1.0, 6.0) } else { 1.0 };
            mats.add(StandardMaterial { base_color: Color::linear_rgb(c[0] * g, c[1] * g, c[2] * g), emissive: LinearRgba::rgb(c[0] * glow, c[1] * glow, c[2] * glow), unlit: glow > 0.0, perceptual_roughness: 0.9, ..default() })
        };
        self.paint.entry((c.map(f32::to_bits), glow.to_bits())).or_insert_with(make).clone()
    }
    fn prop(&mut self, p: &PropDef) -> impl Bundle {
        let rotation = Quat::from_euler(EulerRot::YXZ, p.rot.x, p.rot.y, p.rot.z);
        let look = (Mesh3d(self.mesh(p.shape)), MeshMaterial3d(self.paint(p.color, p.emissive)));
        (look, Transform { translation: p.center, rotation, scale: p.size.max(Vec3::splat(0.001)) }, Name::new(p.tag.clone()))
    }
    fn wall(&mut self, s: &SolidDef) -> impl Bundle {
        let look = super::world::material_color(s.material).to_linear();
        let c = s.color.unwrap_or([look.red, look.green, look.blue]);
        (Mesh3d(self.meshes.add(Cuboid::from_size(s.size))), MeshMaterial3d(self.paint(c, 0.0)), Transform::from_translation(s.center), Name::new(s.tag.clone()))
    }
}

fn build(mut commands: Commands, level: Option<Res<CurrentLevel>>, mut log: ResMut<SecretLog>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut tel: ResMut<Telemetry>) {
    let Some(s) = level.and_then(|l| secret(&l.0)) else { return };
    let mut shop = Shop { meshes: &mut meshes, mats: &mut mats, shape: default(), paint: default() };
    for w in &s.solids {
        commands.spawn(shop.wall(w));
    }
    // Pieces on the panel are its children: a turn, a slide or a fall takes them along.
    let panel = commands.spawn((shop.wall(&s.panel.solid), Piece::Panel)).id();
    for p in &s.panel.look {
        commands.spawn((shop.prop(p), ChildOf(panel)));
    }
    let kinds = [(&s.props, None), (&s.before, Some(Piece::Before)), (&s.after, Some(Piece::After))];
    for (list, kind) in kinds {
        for (i, p) in list.iter().enumerate() {
            let mut e = commands.spawn(shop.prop(p));
            if let Some(k) = kind {
                e.insert((k, if k == Piece::After { Visibility::Hidden } else { Visibility::Inherited }));
            }
            if p.tag.starts_with("draught") {
                e.insert(Draught(Quat::from_euler(EulerRot::YXZ, p.rot.x, p.rot.y, p.rot.z), i as f32 * 1.7));
            }
        }
    }
    // No shadow map: the light of the room shows only once the panel is open, or it would leak through the wall.
    let mut lamp = |g: &Glow, inside: bool| {
        let color = Color::linear_rgb(g.color[0], g.color[1], g.color[2]);
        let intensity = if inside { 0.0 } else { g.lumens };
        commands.spawn((PointLight { intensity, range: g.range, color, shadows_enabled: false, ..default() }, Transform::from_translation(g.pos), Lamp(inside, g.lumens), Name::new("SecretLamp")));
    };
    lamp(&s.lamp, true);
    if let Some(g) = &s.lamp_before {
        lamp(g, false);
    }
    commands.insert_resource(Rt { open01: 0.0, opening: false, panel: None, lights: [None; 2] });
    tel.set("secret8_here", 1.0);
    for k in ["secret8_open", "secret8_found", "secret8_points"] {
        tel.set(k, 0.0);
    }
    log.here = Some(s);
}

// ------------------------------------------------------------------ the hand

/// The latch while it is shut, the find once it is open.
fn on_offer(s: &Secret8, open: bool, found: bool) -> Option<(u32, Vec3, &'static str, Hand, HandAct, f32)> {
    match (open, found) {
        (false, _) => {
            let (act, t) = match s.work {
                Work::Flip => (HandAct::Flip, 0.5),
                Work::Pull => (HandAct::Pull, 0.7),
                Work::Crank => (HandAct::Crank, 1.2),
            };
            Some((LATCH_ID, s.latch, s.word, Hand::Switch, act, t))
        }
        (true, false) => Some((FIND_ID, s.find.at, "TAKE", Hand::Take, HandAct::Take, 0.8)),
        _ => None,
    }
}

fn offer(log: Res<SecretLog>, rt: Option<Res<Rt>>, player: Query<&Transform, With<Player>>, solids: Res<WorldSolids>, hj: Option<ResMut<HandJob>>, mut out: ResMut<ContextCandidates>) {
    let (Some(s), Some(rt), Ok(tf)) = (&log.here, rt, player.single()) else { return };
    let Some((id, pos, word, hand, act, secs)) = on_offer(s, rt.opening, log.found) else { return };
    let root = tf.translation;
    if !hand_reaches(root, pos) {
        return;
    }
    if let Some(mut hj) = hj {
        hj.offer(id, act, secs);
    }
    out.0.push(Candidate { hand, target: Target::Interactive(id), pos, range: REACH_M, dist: (pos - root).with_y(0.0).length(), clear: clear_line(&solids, root + Vec3::Y * EYE_M, pos), any_angle: false, word });
}

#[allow(clippy::too_many_arguments)]
fn work(
    time: Res<Time>,
    mut log: ResMut<SecretLog>,
    rt: Option<ResMut<Rt>>,
    hj: Option<Res<HandJob>>,
    ctx: Res<ContextAction>,
    player: Query<&Actor, With<Player>>,
    mut pushes: EventReader<DoorPush>,
    mut blasts: EventReader<Explosion>,
    mut solids: ResMut<WorldSolids>,
    mut lights: ResMut<WorldLights>,
    mut bus: EventWriter<SimEvent>,
    mut cues: EventWriter<SoundCue>,
    mut tel: ResMut<Telemetry>,
) {
    let log = &mut *log;
    let (Some(s), Some(mut rt)) = (&log.here, rt) else { return };
    let me = player.single().map_or(EntityId(u32::MAX), |a| a.id);
    if rt.panel.is_none() {
        let mut add = |d: &SolidDef| solids.solids.push(Solid { aabb: Aabb::from_center_half(d.center, d.size * 0.5), material: d.material, chunk: SECRET_CHUNK, alive: true, entity: None, surface: Surface::of(d.material, "wall") });
        s.solids.iter().for_each(&mut add);
        add(&s.panel.solid);
        rt.panel = Some(solids.solids.len() - 1);
        for (i, g) in [Some(&s.lamp), s.lamp_before.as_ref()].into_iter().enumerate() {
            let Some(g) = g else { continue };
            let mut w = WorldLight::new(g.pos, (g.lumens / 150_000.0).min(1.0), g.range, None);
            w.on = i == 1;
            rt.lights[i] = Some(lights.lights.len());
            lights.lights.push(w);
        }
    }
    // ---- the hand arrives (or the key alone, when nobody plays the hand)
    let mut touched: Vec<u32> = pushes.read().filter(|p| p.by == me).map(|p| p.id).collect();
    if hj.is_none() {
        touched.extend([LATCH_ID, FIND_ID].into_iter().filter(|id| ctx.hand_on(Target::Interactive(*id))));
    }
    let blown = blasts.read().any(|b| b.pos.distance(s.panel.solid.center) < b.radius * 0.7);
    let mut sound = |cue: CueId, pos: Vec3, loud: f32, m: MaterialId| {
        bus.write(SimEvent(GameEvent::Noise { pos, loudness: loud, kind: NoiseKind::Door, source: me }));
        cues.write(SoundCue { cue, pos, normal: None, vel: Vec3::ZERO, loud, dur_s: 0.0, surface: Surface::of(m, "door"), source: me, hold: None });
    };
    let pulled = touched.contains(&LATCH_ID);
    if !rt.opening && (pulled || blown) {
        rt.opening = true;
        for (i, on) in [(0, true), (1, false)] {
            if let Some(w) = rt.lights[i].and_then(|n| lights.lights.get_mut(n)) {
                w.on = on;
            }
        }
        if pulled {
            sound(CueId::Small, s.latch, 0.04, MaterialId::Steel);
        }
        // A panel that falls is heard in the next room; the others are not.
        sound(CueId::Door, s.panel.solid.center, if s.panel.how == Move::Fall { 0.25 } else { 0.10 }, s.panel.solid.material);
        tel.set("secret8_open", 1.0);
    } else if rt.opening && !log.found && touched.contains(&FIND_ID) {
        log.found = true;
        tel.add("secret8_found", 1.0);
        tel.set("secret8_points", PTS_SECRET as f64);
    }
    // ---- the panel moves
    if rt.opening && rt.open01 < 1.0 {
        rt.open01 = (rt.open01 + time.delta_secs() / s.panel.seconds).min(1.0);
        let want = rt.open01 < BLOCKS_01;
        if let Some(p) = rt.panel.and_then(|i| solids.bypass_change_detection().solids.get(i)).map(|p| p.alive) {
            if p != want {
                let i = rt.panel.unwrap();
                solids.solids[i].alive = want;
            }
        }
    }
}

// ------------------------------------------------------------------ what one sees

fn show(
    time: Res<Time>,
    log: Res<SecretLog>,
    rt: Option<Res<Rt>>,
    mut pieces: Query<(&Piece, &mut Transform, &mut Visibility), Without<Draught>>,
    mut air: Query<(&Draught, &mut Transform, Option<&Piece>, &mut Visibility)>,
    mut lamps: Query<(&Lamp, &mut PointLight)>,
) {
    let (Some(s), Some(rt)) = (&log.here, rt) else { return };
    let gust = |phase: f32| {
        let t = time.elapsed_secs() + phase;
        0.5 + 0.3 * (t * 2.3).sin() + 0.2 * (t * 5.9).sin()
    };
    for (d, mut tf, k, mut v) in &mut air {
        tf.rotation = d.0 * Quat::from_euler(EulerRot::YXZ, 0.12 * gust(d.1 + 2.0), 0.35 * gust(d.1), 0.25 * gust(d.1 + 0.6));
        if k.is_some() && rt.opening {
            v.set_if_neq(Visibility::Hidden);
        }
    }
    if !rt.is_changed() {
        return;
    }
    let ease = rt.open01 * rt.open01 * (3.0 - 2.0 * rt.open01);
    for (k, mut tf, mut v) in &mut pieces {
        match k {
            Piece::Panel => {
                let (translation, rotation, scale) = s.panel.pose(ease);
                tf.set_if_neq(Transform { translation, rotation, scale });
            }
            _ => {
                v.set_if_neq(if (*k == Piece::After) == rt.opening { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
    }
    for (l, mut p) in &mut lamps {
        p.intensity = if l.0 { l.1 * ease } else if rt.opening { 0.0 } else { l.1 };
    }
}

// ------------------------------------------------------------------ the card

#[derive(Component)]
struct CardUi(f32);

/// A paper slip between the status and the weapon box: what it is, what it says, what it pays.
fn card(mut commands: Commands, time: Res<Time>, log: Res<SecretLog>, status: Res<MissionStatus>, assets: Option<Res<AssetServer>>, win: Query<&Window>, mut ui: Query<(Entity, &mut CardUi)>, mut shown: Local<bool>) {
    for (e, mut c) in &mut ui {
        c.0 -= time.delta_secs();
        if c.0 <= 0.0 || status.finished {
            commands.entity(e).despawn();
        }
    }
    let (Some(s), Some(assets), true, false) = (&log.here, assets, log.found, *shown) else { return };
    *shown = true;
    let k = win.iter().next().map_or(1.0, |w| (w.width() / 1280.0).min(w.height() / 720.0)).clamp(0.5, 3.0);
    let (paper, ink, red) = (Color::srgb(0.93, 0.89, 0.78), Color::srgb(0.08, 0.07, 0.10), Color::srgb(0.78, 0.12, 0.10));
    let font = |f: &str, px: f32| TextFont { font: assets.load(format!("fonts/{f}")), font_size: px * k, ..default() };
    let slip = Node {
        position_type: PositionType::Absolute,
        left: Val::Percent(50.0),
        bottom: Val::Px(26.0 * k),
        width: Val::Px(500.0 * k),
        margin: UiRect::left(Val::Px(-250.0 * k)),
        flex_direction: FlexDirection::Column,
        padding: UiRect::axes(Val::Px(18.0 * k), Val::Px(10.0 * k)),
        row_gap: Val::Px(3.0 * k),
        border: UiRect::all(Val::Px(4.0 * k)),
        ..default()
    };
    commands.spawn((CardUi(CARD_S), slip, BackgroundColor(paper), BorderColor(ink), GlobalZIndex(60), Transform::from_rotation(Quat::from_rotation_z(-0.012)))).with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
            r.spawn((Text::new(s.find.title), font("Bangers-Regular.ttf", 32.0), TextColor(ink)));
            r.spawn((Text::new(format!("+{PTS_SECRET}")), font("Bangers-Regular.ttf", 32.0), TextColor(red)));
        });
        c.spawn((Text::new(s.find.text), font("SpecialElite-Regular.ttf", 17.0), TextColor(ink)));
    });
}

#[cfg(test)]
mod tests;
