//! Wave 8, lane SWITCH. S1: light switches, fuse boxes and siren cut-offs worked by hand (`Hand::Switch`).
//!
//! * Startup hangs the boxes of `co_world::maps::switches8` on their walls and gives every `Alarm` a beacon (`SirenC`).
//! * `hands` is the agent's one hand job, for switches here and for leaves in `doors.rs`: F on the tag starts it,
//!   `HandWork.t01` runs 0..1, and at 0.5 the hand touches: then, and not before, a `DoorPush` goes out.
//! * `work_switches` is the only reader that turns a `DoorPush` on a power node into a switch position. The agent toggles,
//!   a guard only ever switches ON. `destruction.rs` carries the change to lamps, sirens and lights in the same frame.
//! * A siren sounds when somebody raised the alarm, its wire is live and no hand silenced it. Take one of the three away
//!   and its word breaks off where it stands, its lamp goes out and its blades stop.
//!
//! Telemetry: `s8_boxes`, `s8_hand_jobs`, `s8_flips`, `s8_flips_guard`, `sirens_live` (may sound), `sirens_sounding`, `siren_word_cut`.
use super::destruction::DWorld;
use super::fx::{FxState, Word};
use super::world::CurrentLevel;
use crate::state::*;
use bevy::prelude::*;
use co_core::events::NoiseKind;
use co_core::{CueId, GameEvent, Ray, Surface};
use co_destruction::PowerKind;
use co_input::context::{Candidate, Hand, Target};
use co_world::maps::switches8::{boxes, BoxKind, BOX_ID, DOOR_ID};
use co_world::InteractiveKind;

pub struct SwitchesPlugin;

/// Reach of a hand, metres from the feet (horizontal).
pub const REACH_M: f32 = 1.6;
pub const EYE_M: f32 = 1.62;
/// A siren runs down after this long even if nobody touches it.
const SIREN_S: f32 = 180.0;
/// Click of a switch, gunshot = 1: heard in the same room, not in the next.
const CLICK_LOUD: f32 = 0.05;
const FUSE_LOUD: f32 = 0.10;

impl Plugin for SwitchesPlugin {
    fn build(&self, app: &mut App) {
        // The hand serves both rows.
        if !(w8_off("S1") && w8_off("S2")) {
            app.init_resource::<HandJob>().add_systems(Update, hands.after(ContextSet::Pick).in_set(CoSet::Script));
        }
        if w8_off("S1") {
            return;
        }
        app.init_resource::<Sirens>()
            .add_systems(Startup, hang_boxes)
            .add_systems(Update, offer_switches.in_set(ContextSet::Submit))
            .add_systems(Update, work_switches.after(CoSet::Damage).before(CoSet::Destruction))
            .add_systems(Update, (levers, sirens).chain().after(CoSet::Destruction).before(CoSet::Camera));
    }
}

/// Is this id one of the boxes this lane hangs?
pub fn is_box(id: u32) -> bool {
    (BOX_ID..DOOR_ID).contains(&id)
}

// ------------------------------------------------------------------ the hand

#[derive(Clone, Copy, Debug)]
struct Job {
    id: u32,
    act: HandAct,
    at: Vec3,
    t: f32,
    dur: f32,
    force: f32,
    sent: bool,
}

/// What the agent's hand is doing. `doors.rs` and `offer_switches` prepare the offers, `hands` plays the winner.
#[derive(Resource, Default)]
pub struct HandJob {
    /// (interactive, act, seconds) offered this frame.
    offers: Vec<(u32, HandAct, f32)>,
    job: Option<Job>,
}

impl HandJob {
    pub fn offer(&mut self, id: u32, act: HandAct, seconds: f32) {
        self.offers.push((id, act, seconds));
    }
}

fn hands(
    time: Res<Time>,
    ctx: Res<ContextAction>,
    mut hj: ResMut<HandJob>,
    mut work: ResMut<HandWork>,
    player: Query<(&Actor, &Transform, &Kinematics, &Health), With<Player>>,
    mut push: EventWriter<DoorPush>,
    mut tel: ResMut<Telemetry>,
) {
    let hj = &mut *hj;
    let offers = std::mem::take(&mut hj.offers);
    let Ok((me, tf, k, hp)) = player.single() else { return };
    if hj.job.is_none() {
        let won = offers.iter().find(|o| ctx.hand_on(Target::Interactive(o.0)));
        if let (Some(&(id, act, s)), Some(tag)) = (won, ctx.tag) {
            // Bent low or on tiptoe he takes his time, and nobody hears it.
            let quiet = k.gait == Gait::Sneak || k.stance != Stance::Stand;
            hj.job = Some(Job { id, act, at: tag.pos, t: 0.0, dur: s * if quiet { 1.5 } else { 1.0 }, force: if quiet { 0.0 } else { 0.3 }, sent: false });
            tel.add("s8_hand_jobs", 1.0);
        }
    }
    let Some(j) = &mut hj.job else {
        work.set_if_neq(HandWork::default());
        return;
    };
    let far = (j.at - tf.translation).with_y(0.0).length() > REACH_M + 0.5;
    if !hp.alive || far && !j.sent {
        hj.job = None;
        *work = HandWork::default();
        return;
    }
    // A slow frame may not jump over the contact.
    j.t = (j.t + time.delta_secs()).min(if j.sent { f32::MAX } else { j.dur * 0.5 });
    let t01 = (j.t / j.dur).min(1.0);
    *work = HandWork { act: j.act, at: j.at, t01 };
    if t01 >= 0.5 && !j.sent {
        j.sent = true;
        push.write(DoorPush { id: j.id, by: me.id, from: tf.translation, force: j.force });
    }
    if t01 >= 1.0 {
        hj.job = None;
    }
}

/// Eye to `p` without a wall between; the last 15 cm belong to the thing itself.
pub fn clear_line(solids: &WorldSolids, eye: Vec3, p: Vec3) -> bool {
    let d = p - eye;
    !solids.raycast(&Ray::new(eye, d.normalize_or(Vec3::NEG_Y)), (d.length() - 0.15).max(0.0)).is_some_and(|(i, _)| solids.solids[i].material.props().transparency < 0.5)
}

/// In reach of a hand, seen from the feet at `root`.
pub fn hand_reaches(root: Vec3, p: Vec3) -> bool {
    (p - root).with_y(0.0).length() <= REACH_M && (0.2..2.2).contains(&(p.y - root.y))
}

// ------------------------------------------------------------------ boxes on the wall

/// A box of `switches8` on its wall.
#[derive(Component)]
struct BoxC(BoxKind);

/// Handle that shows the position; child of a switch or a box.
#[derive(Component)]
struct Lever {
    /// Metres up when on, down when off.
    travel: f32,
    rest_y: f32,
    owner: Entity,
}

/// S1: the siren of an `Alarm` interactive, on the same entity. Writer: here. Reader: MIND.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct SirenC {
    pub sounding: bool,
    /// A hand opened its own wire (not: the power is off).
    pub silenced: bool,
}

#[derive(Component)]
enum Beacon {
    Dark(Entity),
    Lit(Entity),
    Blades(Entity),
}

fn paint(mats: &mut Assets<StandardMaterial>, c: [f32; 3], unlit: bool) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: 0.8, unlit, ..default() })
}

fn hang_boxes(mut commands: Commands, level: Option<Res<CurrentLevel>>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, old: Query<(Entity, &InteractiveC, &Transform)>, mut tel: ResMut<Telemetry>) {
    let Some(level) = level else { return };
    let l = &level.0;
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let plate = paint(&mut mats, if matches!(l.mission_id, 1 | 2) { [0.30, 0.19, 0.11] } else { [0.93, 0.91, 0.82] }, false);
    let steel = paint(&mut mats, [0.44, 0.50, 0.50], false);
    let red = paint(&mut mats, [0.78, 0.12, 0.09], false);
    let ink = paint(&mut mats, [0.07, 0.07, 0.08], false);
    let sign = paint(&mut mats, [0.98, 0.80, 0.12], false);
    let all = boxes(l);
    for b in &all {
        let s = Vec3::from_array(b.kind.size());
        let turn = Transform::from_translation(b.pos).with_rotation(Quat::from_rotation_y(b.out.x.atan2(b.out.z)));
        let ic = InteractiveC { id: b.id, kind: InteractiveKind::LightSwitch, on: true, hp: 120.0, links: b.links.clone() };
        let e = commands.spawn((Name::new(format!("{:?}Box#{}", b.kind, b.id)), ic, BoxC(b.kind), turn, Visibility::Inherited)).id();
        let mut part = |m: &Handle<StandardMaterial>, at: Vec3, size: Vec3| commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(m.clone()), Transform::from_translation(at).with_scale(size), ChildOf(e))).id();
        let f = s.z * 0.5;
        // Conduit up the wall: the eye follows the wire to what it feeds.
        part(&ink, Vec3::new(0.0, s.y * 0.5 + 0.35, 0.02 - f), Vec3::new(0.03, 0.7, 0.03));
        let (lever, rest_y, travel) = match b.kind {
            BoxKind::Wall => {
                part(&plate, Vec3::ZERO, s);
                (part(&ink, Vec3::new(0.0, 0.0, f + 0.012), Vec3::new(0.045, 0.07, 0.03)), 0.0, 0.03)
            }
            BoxKind::Fuse => {
                part(&steel, Vec3::ZERO, s);
                part(&sign, Vec3::new(0.0, s.y * 0.36, f + 0.004), Vec3::new(0.26, 0.10, 0.012));
                part(&ink, Vec3::new(0.0, -0.04, f + 0.004), Vec3::new(0.07, 0.34, 0.012));
                (part(&red, Vec3::new(0.0, -0.04, f + 0.045), Vec3::new(0.24, 0.05, 0.08)), -0.04, 0.12)
            }
            BoxKind::Siren => {
                part(&red, Vec3::ZERO, s);
                (part(&sign, Vec3::new(0.0, 0.0, f + 0.025), Vec3::new(0.10, 0.06, 0.05)), 0.0, 0.06)
            }
        };
        commands.entity(lever).insert(Lever { travel, rest_y, owner: e });
    }
    tel.set("s8_boxes", all.len() as f64);
    let dome = meshes.add(Sphere::new(0.17));
    let (dark, lit) = (paint(&mut mats, [0.30, 0.05, 0.05], false), paint(&mut mats, [1.0, 0.16, 0.08], true));
    for (e, ic, tf) in &old {
        if ic.kind == InteractiveKind::LightSwitch {
            // The old switches do not know their wall: a band round the box that every side shows.
            commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(ink.clone()), Transform::from_scale(Vec3::new(0.18, 0.05, 0.13)), Lever { travel: 0.07, rest_y: 0.0, owner: e }, ChildOf(e)));
        }
        if ic.kind == InteractiveKind::Alarm {
            commands.entity(e).insert(SirenC::default());
            let at = Transform::from_translation(tf.translation + Vec3::Y * 0.2);
            commands.spawn((Name::new("SirenDark"), Beacon::Dark(e), Mesh3d(dome.clone()), MeshMaterial3d(dark.clone()), at));
            commands.spawn((Name::new("SirenLit"), Beacon::Lit(e), Mesh3d(dome.clone()), MeshMaterial3d(lit.clone()), at, Visibility::Hidden));
            let blades = commands.spawn((Name::new("SirenBlades"), Beacon::Blades(e), at, Visibility::Hidden)).id();
            for side in [-1.0f32, 1.0] {
                let t = Transform::from_xyz(side * 0.55, 0.0, 0.0).with_scale(Vec3::new(0.62, 0.07, 0.16));
                commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(lit.clone()), t, ChildOf(blades)));
            }
        }
    }
}

/// Can a hand work this one?
fn by_hand(k: PowerKind) -> bool {
    matches!(k, PowerKind::Switch | PowerKind::Breaker | PowerKind::Generator | PowerKind::Alarm)
}

fn offer_switches(
    items: Query<(&InteractiveC, &GlobalTransform, Option<&BoxC>)>,
    player: Query<&Transform, With<Player>>,
    solids: Res<WorldSolids>,
    dw: Option<Res<DWorld>>,
    rt: Res<Sirens>,
    mut hj: ResMut<HandJob>,
    mut out: ResMut<ContextCandidates>,
) {
    let (Ok(tf), Some(dw)) = (player.single(), dw) else { return };
    let root = tf.translation;
    for (ic, gt, b) in &items {
        let p = gt.translation();
        // A machine is worked at its near side.
        let at = if ic.kind == InteractiveKind::Generator { p + (root - p).with_y(0.0).clamp_length_max(0.5) + Vec3::Y * 0.4 } else { p };
        if !hand_reaches(root, at) {
            continue;
        }
        let Some(n) = dw.w.power.get(ic.id).filter(|n| n.alive && by_hand(n.kind)) else { continue };
        let kind = b.map(|b| b.0);
        let siren = kind == Some(BoxKind::Siren) || n.kind == PowerKind::Alarm;
        let word = match (kind, n.closed) {
            (Some(BoxKind::Fuse), true) => "PULL FUSE",
            (Some(BoxKind::Fuse), false) => "PUSH FUSE",
            (_, true) if siren => if rt.at_s.is_some() { "SILENCE" } else { "CUT SIREN" },
            (_, false) if siren => "WIRE SIREN",
            (_, true) if n.kind == PowerKind::Generator => "STOP",
            (_, false) if n.kind == PowerKind::Generator => "START",
            (_, true) => "LIGHTS OFF",
            (_, false) => "LIGHTS ON",
        };
        let (act, s) = match (kind, n.kind) {
            (_, PowerKind::Generator) => (HandAct::Crank, 1.2),
            (Some(BoxKind::Fuse), _) => (HandAct::Pull, 0.7),
            _ => (HandAct::Flip, 0.5),
        };
        hj.offer(ic.id, act, s);
        out.0.push(Candidate { hand: Hand::Switch, target: Target::Interactive(ic.id), pos: at, range: REACH_M, dist: (at - root).with_y(0.0).length(), clear: clear_line(&solids, root + Vec3::Y * EYE_M, at), any_angle: false, word });
    }
}

#[allow(clippy::too_many_arguments)]
fn work_switches(
    mut pushes: EventReader<DoorPush>,
    dw: Option<ResMut<DWorld>>,
    items: Query<(&InteractiveC, &GlobalTransform, Option<&BoxC>)>,
    player: Query<&Actor, With<Player>>,
    mut switched: EventWriter<Switched>,
    mut cues: EventWriter<SoundCue>,
    mut bus: EventWriter<SimEvent>,
    mut tel: ResMut<Telemetry>,
) {
    let Some(mut dw) = dw else { return };
    let me = player.single().ok().map(|a| a.id);
    for p in pushes.read() {
        let Some(n) = dw.w.power.get(p.id).filter(|n| n.alive && by_hand(n.kind)) else { continue };
        let (was, kind) = (n.closed, n.kind);
        let mine = Some(p.by) == me;
        // A guard comes to put the light back, never to take it away.
        let on = !mine || !was;
        if on == was {
            continue;
        }
        dw.throw_switch(p.id, on);
        let found = items.iter().find(|x| x.0.id == p.id);
        let pos = found.map_or(p.from, |x| x.1.translation());
        let big = kind == PowerKind::Generator || found.and_then(|x| x.2).is_some_and(|b| b.0 == BoxKind::Fuse);
        switched.write(Switched { id: p.id, kind: found.map_or(InteractiveKind::LightSwitch, |x| x.0.kind), on, by: p.by, pos });
        let loud = if big { FUSE_LOUD } else { CLICK_LOUD };
        if mine {
            bus.write(SimEvent(GameEvent::Noise { pos, loudness: loud, kind: NoiseKind::Impact, source: p.by }));
        }
        cues.write(SoundCue { cue: CueId::Small, pos, normal: None, vel: Vec3::ZERO, loud, dur_s: 0.0, surface: Surface::Metal, source: p.by, hold: None });
        tel.add(if mine { "s8_flips" } else { "s8_flips_guard" }, 1.0);
    }
}

fn levers(dw: Option<Res<DWorld>>, owners: Query<&InteractiveC>, mut q: Query<(&Lever, &mut Transform, &mut Visibility)>) {
    let Some(dw) = dw else { return };
    for (l, mut t, mut v) in &mut q {
        let Some(n) = owners.get(l.owner).ok().and_then(|ic| dw.w.power.get(ic.id)) else { continue };
        let y = l.rest_y + if n.closed { l.travel } else { -l.travel };
        if t.translation.y != y {
            t.translation.y = y;
        }
        if !n.alive {
            v.set_if_neq(Visibility::Hidden); // shot away
        }
    }
}

// ------------------------------------------------------------------ sirens

#[derive(Resource, Default)]
struct Sirens {
    /// Seconds since the alarm was raised (None = nobody did).
    at_s: Option<f32>,
}

/// The one rule: raised, on a live wire, not worn out.
fn sounds(raised_s: Option<f32>, wire_on: bool, hp: f32) -> bool {
    wire_on && hp > 0.0 && raised_s.is_some_and(|t| t < SIREN_S)
}

fn siren_word(year: u32) -> &'static str {
    match year {
        ..=1959 => "HOU(U)",
        1960..=1989 => "WE(E)",
        _ => "BI(I)",
    }
}

#[allow(clippy::too_many_arguments)]
fn sirens(
    time: Res<Time>,
    mut rt: ResMut<Sirens>,
    mut ev: EventReader<SimEvent>,
    level: Option<Res<LevelInfo>>,
    palette: Res<Palette>,
    dw: Option<Res<DWorld>>,
    mut q: Query<(&InteractiveC, &GlobalTransform, &mut SirenC)>,
    mut lamps: Query<(&Beacon, &mut Transform, &mut Visibility)>,
    fx: Option<ResMut<FxState>>,
    mut tel: ResMut<Telemetry>,
    mut test: Local<Option<f32>>,
) {
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    if let Some(t) = &mut rt.at_s {
        *t += dt;
    }
    // QA: `CO_SWITCH8_ALARM=<s>` rings at that second.
    let at = *test.get_or_insert_with(|| std::env::var("CO_SWITCH8_ALARM").ok().and_then(|v| v.parse().ok()).unwrap_or(f32::INFINITY));
    let raised = ev.read().filter(|e| matches!(e.0, GameEvent::AlarmRaised { .. })).count() > 0 || now >= at && now - dt < at;
    if raised && rt.at_s.is_none_or(|t| t > 1.0) {
        rt.at_s = Some(0.0);
    }
    let (mut words, mut cut, mut live) = (vec![], vec![], 0);
    for (ic, gt, mut s) in &mut q {
        let hold = 7_000_000 + ic.id;
        let node = dw.as_ref().and_then(|d| d.w.power.get(ic.id));
        let wire = node.map_or(ic.on, |n| n.powered && n.alive);
        let next = SirenC { sounding: sounds(rt.at_s, wire, ic.hp), silenced: node.is_some_and(|n| !n.closed) };
        if s.sounding && !next.sounding {
            cut.push(hold);
        }
        if next.sounding {
            words.push((hold, gt.translation() + Vec3::Y * 0.7));
        }
        live += wire as u32;
        s.set_if_neq(next);
    }
    for (b, mut t, mut v) in &mut lamps {
        let (Beacon::Dark(e) | Beacon::Lit(e) | Beacon::Blades(e)) = b;
        let on = q.get(*e).is_ok_and(|x| x.2.sounding);
        v.set_if_neq(if on != matches!(b, Beacon::Dark(_)) { Visibility::Inherited } else { Visibility::Hidden });
        if on && matches!(b, Beacon::Blades(_)) {
            // 0.8 turns a second: a sweep, not a flash (flash limit of wave 6).
            t.rotation = Quat::from_rotation_y((now * 0.8 * std::f32::consts::TAU) % std::f32::consts::TAU);
        }
    }
    tel.set("sirens_live", live as f64);
    tel.set("sirens_sounding", words.len() as f64);
    let Some(mut fx) = fx else { return };
    // Broken off in the middle of its word: "WEEE-".
    for x in fx.words.iter_mut().filter(|x| x.active && x.g.l.open && x.hold.is_some_and(|h| cut.contains(&h))) {
        let age = x.age;
        x.g.l.close(age, true);
        tel.add("siren_word_cut", 1.0);
    }
    let text = siren_word(level.map_or(1970, |l| l.era_year));
    for (hold, pos) in words {
        fx.say(Word { text, pos, cue: Some(CueId::Menace), loud: 0.9, dur: 0.6, hold: Some(hold), color: palette.paper, shadow: Color::srgb(0.75, 0.08, 0.06), shooter: u32::MAX, ..default() });
    }
}

#[cfg(test)]
mod tests;
