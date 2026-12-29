//! Wave 6, lane ARMS, row E1: knife from behind, GRAB (human shield), rope cut, bomb defuse, all through HAND (F) and
//! STRIKE (G) and the one tag on screen. Off = nothing is submitted, nothing runs.
//!
//! * `find.rs` offers men (rear 120 deg, sleepers, stunned, surrendered). PROPS submits ropes and bombs itself
//!   (`Hand::CutRope` / `Hand::Defuse`, `Target::Interactive(id)`); finished work sets `InteractiveC.on = false`.
//! * `run.rs` owns the clock and the results. A knife kill writes `Health` + `Killed`, never `BodyHit`.
//! * `drive.rs` places both roots and lays `co_motion::pair` over MOTION's poses.
//! * The victim is a `Puppet` with `ConditionC::Held`, so his brain sleeps while others still see him.
//!
//! Telemetry `arms6_*`: acts, grabs, knife_kills, let_go, broke_free, ropes_cut, defused, work_s, hold_left_s,
//! hold_speed, palm_miss_cm, overlap_cm, knife01, pair_us.
//! QA: `CO_ARMS6_START=x,z,yaw_deg` puts the player there at the start.
//! `CO_ARMS6_WORK=<rope|bomb>:x,y,z[;...]` puts invisible work points in the level until PROPS' objects exist.
use super::player::collide;
use crate::state::*;
use bevy::prelude::*;
use co_input::context::{Candidate, Hand, Target};
use co_motion::pair::{self, Act};

mod drive;
mod find;
mod run;

const EYE_M: f32 = 1.62;
/// Reach for a man, and for a rope or bomb.
const GRAB_M: f32 = 1.3;
const WORK_M: f32 = 1.5;
/// Heard within about 4 m.
const KNIFE_LOUD: f32 = 0.12;
/// Shove of LET GO, N s: a stagger, never a knockdown.
const SHOVE_NS: f32 = 60.0;
/// After this long a man let go is as patient as before.
const REST_S: f32 = 30.0;
const EMPTY_HANDS_S: f32 = 0.6;
/// After a kill: so long he minds his feet, and so far from the body he puts the middle of his stance (the boots reach
/// 0.3 m from it: at 0.24 one still stood on the helmet).
const CLEAR_S: f32 = 1.4;
const CLEAR_M: f32 = 0.38;
/// Stick length while holding a man (1.6 m/s at most).
const HOLD_AXIS: f32 = 0.6;

/// Seconds until he breaks free, by rank.
fn hold_s(r: co_core::Rank) -> f32 {
    match r {
        co_core::Rank::Recruit => 12.0,
        co_core::Rank::Regular => 8.0,
        co_core::Rank::Elite => 5.0,
    }
}

#[derive(Clone, Copy, Debug)]
struct Run {
    act: Act,
    t: f32,
    /// Clock at the start (> 0 when the act begins in the middle).
    t0: f32,
    /// Work seconds kept from earlier tries (rope, bomb).
    done: f32,
    target: Target,
    man: Option<Entity>,
    /// He had surrendered: no knife for him.
    mercy: bool,
    from: Vec3,
    from_yaw: f32,
    root: Vec3,
    yaw: f32,
    man_from: Vec3,
    man_yaw: f32,
    /// Work point, world.
    point: Vec3,
    tremor: f32,
}

impl Run {
    fn new(target: Target) -> Self {
        Self { act: Act::Grab, t: 0.0, t0: 0.0, done: 0.0, target, man: None, mercy: false, from: Vec3::ZERO, from_yaw: 0.0, root: Vec3::ZERO, yaw: 0.0, man_from: Vec3::ZERO, man_yaw: 0.0, point: Vec3::ZERO, tremor: 0.0 }
    }
    /// One-man job: stand at the right distance, facing the work.
    fn stand_at(&mut self, me: Vec3) {
        let away = (me - self.point).with_y(0.0).normalize_or(Vec3::Z);
        self.root = (self.point + away * self.act.stand_off()).with_y(me.y);
        self.yaw = away.x.atan2(away.z);
    }
    /// Clock at which the work begins and ends.
    fn work(&self) -> (f32, f32) {
        match self.act {
            Act::Defuse => (pair::DEFUSE_IN, pair::DEFUSE_IN + pair::DEFUSE_WORK - self.done),
            _ => (self.done, pair::ROPE_FREE),
        }
    }
    fn work_done(&self) -> f32 {
        let (a, b) = self.work();
        self.done + (self.t.min(b) - a).max(0.0)
    }
    fn total(&self) -> f32 {
        self.act.total() - if self.act == Act::Defuse { self.done } else { 0.0 }
    }
}

#[derive(Clone, Copy, Debug)]
struct Hold {
    man: Entity,
    left: f32,
    mercy: bool,
    last: Option<Vec3>,
    speed: f32,
}

/// The one act of the player.
#[derive(Resource, Default)]
struct Acting {
    run: Option<Run>,
    hold: Option<Hold>,
    /// Men held before: (who, seconds he still puts up with it, seconds since).
    tired: Vec<(co_core::EntityId, f32, f32)>,
    /// Unfinished work, seconds per target.
    kept: Vec<(Target, f32)>,
    /// The player was hit since last frame.
    hurt: bool,
    /// Seconds before the hands take hold again after letting a man go (a double tap must not re-grab him).
    rest: f32,
    /// Killed this frame.
    dead: Option<Entity>,
    /// The man just let down at the agent's knee, and for how long: he steps out of him.
    clear_of: Option<(Entity, f32)>,
    /// Last pair pose of the agent, fading out.
    out: Option<(co_body::Pose, f32)>,
}

/// The authored level (roles and ranks of placed guards).
#[derive(Resource, Default)]
struct LevelDefC(Option<co_world::LevelDef>, Option<u32>);

pub struct KnifePlugin;

impl Plugin for KnifePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Acting>()
            .init_resource::<LevelDefC>()
            .add_systems(PostStartup, (test_work, test_start))
            .add_systems(Update, (load_level, find::submit, submit_test_work).chain().in_set(ContextSet::Submit))
            .add_systems(Update, (run::hurt, run::run, run::finish).chain().after(ContextSet::Pick).in_set(CoSet::Script))
            .add_systems(Update, drive::place.after(CoSet::Movement).before(CoSet::Animation))
            .add_systems(Update, drive::pose.after(CoSet::Animation).before(CoSet::Rig));
    }
}

fn load_level(info: Option<Res<LevelInfo>>, mut def: ResMut<LevelDefC>) {
    let id = info.map(|i| i.mission_id);
    if def.1 != id {
        *def = LevelDefC(id.and_then(co_world::maps::level), id);
    }
}

#[derive(Component)]
struct TestWork(Hand);

fn parse_work(v: &str) -> Vec<(Hand, Vec3)> {
    v.split(';')
        .filter_map(|e| {
            let (kind, at) = e.split_once(':')?;
            let hand = match kind.trim() {
                "rope" => Hand::CutRope,
                "bomb" => Hand::Defuse,
                _ => return None,
            };
            let n: Vec<f32> = at.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (n.len() == 3).then(|| (hand, Vec3::new(n[0], n[1], n[2])))
        })
        .collect()
}

fn test_start(mut q: Query<(&mut Transform, &mut Kinematics, &mut AimState), With<Player>>, solids: Res<WorldSolids>) {
    let n: Vec<f32> = std::env::var("CO_ARMS6_START").unwrap_or_default().split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if let (&[x, z, yaw], Ok((mut t, mut k, mut a))) = (&n[..], q.single_mut()) {
        let yaw = yaw.to_radians();
        t.translation = Vec3::new(x, solids.ground_height(x, z, 3.0), z);
        t.rotation = Quat::from_rotation_y(yaw);
        (k.body_yaw, a.yaw) = (yaw, yaw);
    }
}

fn test_work(mut commands: Commands) {
    for (i, (hand, at)) in parse_work(&std::env::var("CO_ARMS6_WORK").unwrap_or_default()).into_iter().enumerate() {
        let it = InteractiveC { id: 9600 + i as u32, kind: co_world::InteractiveKind::Safe, on: true, hp: 100.0, links: vec![] };
        commands.spawn((Name::new("Arms6TestWork"), TestWork(hand), it, Transform::from_translation(at), Visibility::default()));
    }
}

/// The shape PROPS uses too.
fn submit_test_work(q: Query<(&TestWork, &InteractiveC, &GlobalTransform)>, player: Query<&Transform, With<Player>>, solids: Res<WorldSolids>, act: Res<Acting>, mut out: ResMut<ContextCandidates>) {
    let Ok(me) = player.single() else { return };
    for (w, it, gt) in q.iter().filter(|x| x.1.on && !w6_off("E1") && act.hold.is_none()) {
        let pos = gt.translation();
        let dist = (pos - me.translation).with_y(0.0).length();
        if dist <= WORK_M {
            let clear = find::clear(&solids, me.translation + Vec3::Y * EYE_M, pos);
            out.0.push(Candidate { hand: w.0, target: Target::Interactive(it.id), pos, range: WORK_M, dist, clear, any_angle: false, word: w.0.word() });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CRITIC-3: "two interrupted halves add up to one defuse".
    #[test]
    fn interrupted_work_adds_up() {
        let mut r = Run { act: Act::Defuse, ..Run::new(Target::Interactive(1)) };
        r.t = pair::DEFUSE_IN + 2.0;
        assert!((r.work_done() - 2.0).abs() < 1e-5);
        let mut again = Run { done: r.work_done(), ..Run { t: 0.0, ..r } };
        assert!((again.work_done() - 2.0).abs() < 1e-5, "kneeling down is not work");
        again.t = again.work().1;
        assert!((again.work_done() - pair::DEFUSE_WORK).abs() < 1e-5 && (again.t - (pair::DEFUSE_IN + 2.0)).abs() < 1e-5);
        let rope = Run { act: Act::RopeCut, done: 0.3, t: 0.4, ..Run::new(Target::Interactive(1)) };
        assert!((rope.work_done() - 0.4).abs() < 1e-5);
    }

    /// Conflicting parameters (B0001, B0002) only show at startup: build every system here, without a window.
    #[test]
    fn systems_have_no_conflicts() {
        let mut w = World::new();
        macro_rules! ok { ($($s:expr),*) => { $( IntoSystem::into_system($s).initialize(&mut w); )* } }
        ok!(load_level, find::submit, submit_test_work, test_work, test_start, run::hurt, run::run, run::finish, drive::place, drive::pose);
    }

    #[test]
    fn stands_off_facing_the_work() {
        let mut r = Run { act: Act::RopeCut, point: Vec3::new(2.0, 1.2, 0.0), ..Run::new(Target::Interactive(1)) };
        r.stand_at(Vec3::new(3.4, 0.0, 0.0));
        assert!((r.root - Vec3::new(2.5, 0.0, 0.0)).length() < 1e-5);
        assert!((find::yaw_fwd(r.yaw) - Vec3::NEG_X).length() < 1e-5);
        assert_eq!(parse_work("rope:1,2,3;bomb:4,0.7,5;x:1").len(), 2);
    }

    /// Player and one guard, with the real `run` and the real clock of `ConditionC`.
    fn pair_of(kind: CondKind) -> (World, Entity, Entity) {
        use super::super::combat::Weapons;
        let mut w = World::new();
        w.init_resource::<Time>();
        w.init_resource::<ContextAction>();
        w.init_resource::<PlayerIntent>();
        w.init_resource::<Acting>();
        w.init_resource::<WorldSolids>();
        w.init_resource::<LevelDefC>();
        w.init_resource::<Telemetry>();
        w.init_resource::<Events<ConditionRequest>>();
        w.init_resource::<Events<KickHit>>();
        w.init_resource::<Events<SimEvent>>();
        w.init_resource::<Events<SoundCue>>();
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_millis(16));
        let loadout = co_combat::Loadout::new(vec![co_combat::by_id("p9").unwrap()]);
        let guns = Weapons { loadout, mags: vec![8], pending: None, switch_total: 0.0, switch_left: 0.0, switch_elapsed: 0.0, switch_from: 0, cooldown: 0.0, reload_left: 0.0, recoil: default(), breath: default(), phase: 0.0 };
        let me = w.spawn((Player, Actor { id: co_core::EntityId(1), team: 0 }, Transform::default(), Kinematics::default(), AimState::default(), Health::default(), guns, ConditionC::default())).id();
        let c = ConditionC { kind, ..default() };
        let man = w.spawn((Bot, Actor { id: co_core::EntityId(100), team: 1 }, Transform::from_xyz(0.0, 0.0, -0.45), Health::default(), Awareness::default(), c, Puppet { by: PuppetBy::Hostage })).id();
        (w, me, man)
    }

    fn tick(w: &mut World) {
        use bevy::ecs::system::RunSystemOnce;
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_millis(16));
        w.run_system_once(run::run).unwrap();
        w.flush();
    }

    /// BRAIN's find: `brain` skips every `Puppet`, so a hostage blown out of the agent's arm stood frozen for ever.
    #[test]
    fn a_hostage_caught_by_a_blast_is_his_own_master_again() {
        if w6_off("E1") {
            println!("SKIPPED: row E1 is off, run with CO_W6_ON=E1");
            return;
        }
        for holding in [true, false] {
            let (mut w, _, man) = pair_of(CondKind::Held);
            let hold = Hold { man, left: 8.0, mercy: false, last: None, speed: 0.0 };
            let grab = Run { act: Act::Grab, man: Some(man), ..Run::new(Target::Actor(100)) };
            let mut a = w.resource_mut::<Acting>();
            if holding { a.hold = Some(hold) } else { a.run = Some(grab) }
            tick(&mut w);
            assert!(w.get::<Puppet>(man).is_some(), "held men stay on the string");
            // The blast: `status.rs` raises him from Held to Thrown.
            assert!(w.get_mut::<ConditionC>(man).unwrap().apply(CondKind::Thrown, 0.0, None));
            tick(&mut w);
            assert!(w.get::<Puppet>(man).is_none(), "holding {holding}: nobody else takes this string off him");
            let a = w.resource::<Acting>();
            assert!(a.hold.is_none() && a.run.is_none());
            // Down and up again: his condition ends by itself, and nothing here holds on to him.
            let mut c = w.get_mut::<ConditionC>(man).unwrap();
            c.pose_ready = true;
            c.tick(0.1);
            c.pose_ready = true;
            c.tick(DOWN_AFTER_THROW_S + 0.1);
            assert_eq!(c.kind, CondKind::Fine);
        }
        // MOTION's own string on him is MOTION's to take off.
        let (mut w, _, man) = pair_of(CondKind::Thrown);
        w.entity_mut(man).insert(Puppet { by: PuppetBy::Thrown });
        w.resource_mut::<Acting>().run = Some(Run { act: Act::Grab, man: Some(man), ..Run::new(Target::Actor(100)) });
        tick(&mut w);
        assert!(w.get::<Puppet>(man).is_some() && w.resource::<Acting>().run.is_none());
        // Asleep is another story: `darts::sleep` has the string and gives it back when he wakes.
        let (mut w, _, man) = pair_of(CondKind::Asleep);
        w.entity_mut(man).insert(Puppet { by: PuppetBy::Asleep });
        w.resource_mut::<Acting>().hold = Some(Hold { man, left: 8.0, mercy: false, last: None, speed: 0.0 });
        tick(&mut w);
        assert!(w.get::<Puppet>(man).is_some() && w.resource::<Acting>().hold.is_none());
        // The same blast takes the agent off his feet: the man he held is let go, not kept in the air beside him.
        let (mut w, me, man) = pair_of(CondKind::Held);
        w.resource_mut::<Acting>().hold = Some(Hold { man, left: 8.0, mercy: false, last: None, speed: 0.0 });
        w.get_mut::<ConditionC>(me).unwrap().apply(CondKind::Thrown, 0.0, None);
        tick(&mut w);
        assert!(w.get::<Puppet>(man).is_none() && w.resource::<Acting>().hold.is_none());
        let asks: Vec<ConditionRequest> = w.resource_mut::<Events<ConditionRequest>>().drain().collect();
        assert!(asks.iter().any(|r| r.victim.0 == 100 && r.kind == CondKind::Fine));
    }

    /// ARMS' known fault: after the kill the agent stood with his feet in the body. He steps out of it by himself, not into a wall,
    /// and never against the player's own stick.
    #[test]
    fn he_steps_out_of_the_man_he_let_down() {
        if w6_off("E1") {
            println!("SKIPPED: row E1 is off, run with CO_W6_ON=E1");
            return;
        }
        // The body as the act leaves it: seated back against his shins, the hip 10 cm before his feet.
        let lying = || {
            let c = |a: [f32; 3], b: [f32; 3], r| co_core::Capsule::new(Vec3::from(a), Vec3::from(b), r);
            let parts = vec![(co_core::BodyPart::Hips, c([-0.1, 0.14, -0.10], [0.1, 0.14, -0.10], 0.14)), (co_core::BodyPart::Chest, c([0.0, 0.2, 0.12], [0.0, 0.2, 0.3], 0.15)), (co_core::BodyPart::KneeL, c([0.0, 0.1, -0.5], [0.0, 0.1, -0.9], 0.06))];
            HitboxSet { parts, ..default() }
        };
        let wall = Solid { aabb: co_core::Aabb::new(Vec3::new(-3.0, 0.0, -9.0), Vec3::new(-0.35, 3.0, 9.0)), material: co_core::MaterialId::Concrete, chunk: 0, alive: true, entity: None, surface: co_core::Surface::Stone };
        for (walled, yaw, stick) in [(false, 0.0f32, Vec2::ZERO), (true, 0.0, Vec2::ZERO), (false, 2.0, Vec2::ZERO), (false, 0.0, Vec2::Y)] {
            let (mut w, me, man) = pair_of(CondKind::Fine);
            w.entity_mut(man).insert((lying(), Health { hp: 0.0, alive: false, ..default() })).remove::<Puppet>();
            w.get_mut::<AimState>(me).unwrap().yaw = yaw;
            if walled {
                w.resource_mut::<WorldSolids>().solids.push(wall.clone());
            }
            w.resource_mut::<Acting>().clear_of = Some((man, 0.0));
            let mut free = f32::NEG_INFINITY;
            for _ in 0..110 {
                w.resource_mut::<PlayerIntent>().move_axis = stick;
                tick(&mut w);
                // MOTION's part: sneaking, 0.9 m/s, along the view.
                let i = w.resource::<PlayerIntent>().clone();
                let f = find::yaw_fwd(yaw);
                let v = (f * i.move_axis.y + Vec3::new(-f.z, 0.0, f.x) * i.move_axis.x) * 0.9;
                assert!(v == Vec3::ZERO || i.sneak_held || stick != Vec2::ZERO, "quietly");
                assert!(stick == Vec2::ZERO || i.move_axis == stick, "the player's stick is his");
                let mut t = w.get_mut::<Transform>(me).unwrap();
                t.translation += v * 0.016;
                assert!(!walled || t.translation.x > -0.08, "into the wall: {}", t.translation);
                free = run::gap(&lying(), t.translation);
            }
            println!("FEET walled {walled}: {:.0} cm of floor between them", free * 100.0);
            assert!(stick != Vec2::ZERO || free >= CLEAR_M - 0.02, "{free}");
        }
        assert!(run::gap(&lying(), Vec3::ZERO) < 0.0, "where the act ends he stands in him");
    }
}
