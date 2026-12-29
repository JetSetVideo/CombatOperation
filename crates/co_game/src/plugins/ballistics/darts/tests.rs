//! The real systems on a bare world: no window, no renderer.
use super::super::*;
use super::*;
use crate::plugins::gear::ground::WeaponBox;
use bevy::ecs::system::RunSystemOnce;
use co_core::{BodyPart, Caliber, Capsule, Vec3};
use std::time::Duration;

#[test]
fn systems_have_no_conflicts() {
    let mut w = World::new();
    macro_rules! ok { ($($s:expr),*) => { $( IntoSystem::into_system($s).initialize(&mut w); )* } }
    ok!(fly, sleep, gun_hits, step_projectiles);
}

fn count<E: Event>(w: &mut World) -> usize {
    w.resource_mut::<Events<E>>().drain().count()
}

fn body_hits(w: &mut World) -> usize {
    w.resource_mut::<Events<SimEvent>>().drain().filter(|e| matches!(e.0, GameEvent::BodyHit { .. })).count()
}

/// Player at the origin; a guard 5 m ahead, his gun held out to one side (x = 0.45), the chest at x = 0.
fn stage(long: bool) -> (World, Entity) {
    let mut w = World::new();
    w.init_resource::<Time>();
    w.init_resource::<Projectiles>();
    w.init_resource::<WorldSolids>();
    w.init_resource::<BallisticHistory>();
    w.init_resource::<Darts>();
    w.init_resource::<Telemetry>();
    w.init_resource::<Events<SimEvent>>();
    w.init_resource::<Events<Disarmed>>();
    w.init_resource::<Events<Sedated>>();
    w.init_resource::<Events<ConditionRequest>>();
    w.resource_mut::<Time>().advance_by(Duration::from_millis(16));
    w.spawn((Player, Actor { id: EntityId(1), team: 0 }));
    let parts = vec![
        (BodyPart::Chest, Capsule::new(Vec3::new(0.0, 1.2, -5.0), Vec3::new(0.0, 1.4, -5.0), 0.16)),
        (BodyPart::HandR, Capsule::new(Vec3::new(0.45, 1.18, -5.0), Vec3::new(0.45, 1.22, -5.0), 0.04)),
    ];
    let grip = WeaponGrip { held: true, two_handed: long, length_m: if long { 0.9 } else { 0.2 }, name: "9mm service pistol".into(), ..default() };
    let shape = co_body::gear::GunBox { centre: Vec3::new(0.45, 1.2, -5.2), rot: Quat::IDENTITY, half: Vec3::new(0.04, 0.08, 0.15) };
    let e = w.spawn((Bot, Actor { id: EntityId(100), team: 1 }, Health::default(), Awareness::default(), HitboxSet { parts, ..default() }, grip, WeaponBox { on: true, shape }, ConditionC::default())).id();
    (w, e)
}

/// One round at `at` through the real system. Returns whether it flies on.
fn shoot(w: &mut World, c: Caliber, at: Vec3) -> bool {
    let from = Vec3::new(at.x, 1.2, 0.0);
    let p = Projectile::new(7, EntityId(1), c, from, at - from, 1);
    w.resource_mut::<Projectiles>().list = vec![Tracked { prev: from, p, dead_for: 0.0, tracer: false }];
    w.run_system_once(gun_hits).unwrap();
    w.flush();
    assert_eq!(body_hits(w), 0, "a disarm is never a BodyHit");
    w.resource::<Projectiles>().list[0].p.alive
}

/// Needs row E3: `CO_W6_ON=E3` (the switch list is read once per process, so the test says so instead of passing empty).
#[test]
fn a_gun_is_shot_out_of_a_hand() {
    if w6_off("E3") {
        println!("SKIPPED: row E3 is off, run with CO_W6_ON=E3");
        return;
    }
    let gun = Vec3::new(0.45, 1.2, -5.0);
    // One pistol round, one-handed gun: gone, and the round with it. The next round is an ordinary round.
    let (mut w, _) = stage(false);
    assert!(!shoot(&mut w, Caliber::Para9, gun));
    let d: Vec<Disarmed> = w.resource_mut::<Events<Disarmed>>().drain().collect();
    assert!(d.len() == 1 && d[0].victim == EntityId(100) && !d[0].broken && d[0].weapon == "p9", "{d:?}");
    assert!(shoot(&mut w, Caliber::Para9, gun) && count::<Disarmed>(&mut w) == 0, "once per man");
    // Long gun: the first pistol round only jolts it, the second takes it. Both are spent on the steel.
    let (mut w, _) = stage(true);
    assert!(!shoot(&mut w, Caliber::Para9, gun) && count::<Disarmed>(&mut w) == 0);
    // It stings: he stands long enough for the second round to be aimed (0.35 s) inside its 2 s.
    let sting: Vec<ConditionRequest> = w.resource_mut::<Events<ConditionRequest>>().drain().collect();
    assert!(sting.len() == 1 && sting[0].kind == CondKind::Stunned && (0.7..2.0).contains(&sting[0].seconds), "{sting:?}");
    assert!(!shoot(&mut w, Caliber::Para9, gun) && count::<Disarmed>(&mut w) == 1);
    assert_eq!(count::<ConditionRequest>(&mut w), 0);
    // A rifle breaks it at once.
    let (mut w, _) = stage(true);
    assert!(!shoot(&mut w, Caliber::Nato556, gun));
    let d: Vec<Disarmed> = w.resource_mut::<Events<Disarmed>>().drain().collect();
    assert!(d.len() == 1 && d[0].broken);
    // The chest is still the chest.
    let (mut w, _) = stage(false);
    assert!(shoot(&mut w, Caliber::Para9, Vec3::new(0.0, 1.3, -5.0)) && count::<Disarmed>(&mut w) == 0);
}

/// BRAIN's find: two guards in one line. The gun of the man behind is behind the man in front, whoever the query names first.
#[test]
fn the_man_in_front_covers_the_gun_behind() {
    if w6_off("E3") {
        println!("SKIPPED: row E3 is off, run with CO_W6_ON=E3");
        return;
    }
    let front = |w: &mut World, alive: bool, kind: CondKind, x: f32| {
        let parts = vec![(BodyPart::Chest, Capsule::new(Vec3::new(x, 1.0, -3.0), Vec3::new(x, 1.4, -3.0), 0.16))];
        let grip = WeaponGrip { held: true, two_handed: true, length_m: 0.9, name: "9mm service pistol".into(), ..default() };
        w.spawn((Bot, Actor { id: EntityId(101), team: 1 }, Health { alive, ..default() }, Awareness::default(), HitboxSet { parts, ..default() }, grip, ConditionC { kind, ..default() }));
    };
    let gun = Vec3::new(0.45, 1.2, -5.0);
    // On his own feet or a hostage: the round flies on into him, the gun behind stays where it is.
    for kind in [CondKind::Fine, CondKind::Held] {
        let (mut w, _) = stage(false);
        front(&mut w, true, kind, 0.45);
        assert!(shoot(&mut w, Caliber::Nato556, gun), "{kind:?}");
        assert_eq!(count::<Disarmed>(&mut w), 0, "{kind:?}");
    }
    // Beside the line he covers nothing, and a dead man never does (rounds pass him).
    for (alive, kind, x) in [(true, CondKind::Fine, -0.6), (false, CondKind::Dead, 0.45)] {
        let (mut w, _) = stage(false);
        front(&mut w, alive, kind, x);
        assert!(!shoot(&mut w, Caliber::Nato556, gun) && count::<Disarmed>(&mut w) == 1);
    }
}

#[test]
fn a_dart_sends_him_to_sleep_and_he_wakes() {
    let (mut w, e) = stage(false);
    w.run_system_once(record_hitboxes).unwrap();
    w.resource_mut::<Darts>().0.push(Dart::new(EntityId(1), Vec3::new(0.0, 1.35, 0.0), Vec3::NEG_Z));
    let mut frame = Schedule::default();
    frame.add_systems((fly, sleep).chain());
    let (mut t, mut asleep_at) = (0.0f32, None);
    while t < 90.0 && asleep_at.is_none_or(|a| t < a + SLEEP_S + 1.0) {
        w.resource_mut::<Time>().advance_by(Duration::from_millis(16));
        t += 0.016;
        frame.run(&mut w);
        // What `status.rs` does with the request, one frame later.
        let asks: Vec<ConditionRequest> = w.resource_mut::<Events<ConditionRequest>>().drain().collect();
        let mut c = w.get_mut::<ConditionC>(e).unwrap();
        c.tick(0.016);
        for r in asks {
            assert_eq!(r.kind, CondKind::Asleep);
            c.apply(r.kind, r.seconds, r.by);
            asleep_at = Some(t);
        }
    }
    let a = asleep_at.expect("he never slept");
    println!("asleep after {a:.2} s, awake after {t:.1} s");
    assert!((a - 6.05).abs() < 0.12, "torso 6 s + flight: {a}");
    assert_eq!(w.get::<ConditionC>(e).unwrap().kind, CondKind::Fine);
    assert!(w.get::<Puppet>(e).is_none(), "awake = his own master again");
    assert_eq!((count::<Sedated>(&mut w), body_hits(&mut w)), (1, 0));
}

/// The dog has neither `Bot` nor `Health`: the dart must still put it to sleep, and nothing may be a `BodyHit`.
#[test]
fn a_dart_reaches_the_dog() {
    let (mut w, _) = stage(false);
    let dog = EntityId(crate::plugins::dogs::DOG_ID);
    let parts = vec![(BodyPart::Chest, Capsule::new(Vec3::new(2.0, 0.5, -4.0), Vec3::new(2.0, 0.5, -4.6), 0.14))];
    w.spawn((Actor { id: dog, team: 1 }, HitboxSet { parts, ..default() }));
    w.run_system_once(record_hitboxes).unwrap();
    w.resource_mut::<Darts>().0.push(Dart::new(EntityId(1), Vec3::new(2.0, 0.55, 0.0), Vec3::NEG_Z));
    for _ in 0..60 {
        w.resource_mut::<Time>().advance_by(Duration::from_millis(16));
        w.run_system_once(fly).unwrap();
    }
    let s: Vec<Sedated> = w.resource_mut::<Events<Sedated>>().drain().collect();
    assert!(s.len() == 1 && s[0].victim == dog && s[0].by == EntityId(1), "{s:?}");
    assert_eq!(body_hits(&mut w), 0);
}

/// Seen on M5: the reticle had closed on the hand, the round came in at an angle, met the end of the forearm first and only winged him.
#[test]
fn the_wrist_is_part_of_the_hand_and_the_arm_is_not() {
    if w6_off("E3") {
        println!("SKIPPED: row E3 is off, run with CO_W6_ON=E3");
        return;
    }
    let armed = |w: &mut World, e: Entity| {
        // Forearm from the elbow, before the hand as the shooter sees it, into the palm.
        let arm = Capsule::new(Vec3::new(0.30, 1.2, -4.75), Vec3::new(0.44, 1.2, -4.97), 0.045);
        w.get_mut::<HitboxSet>(e).unwrap().parts.push((BodyPart::LowerArmR, arm));
        w.get_mut::<WeaponBox>(e).unwrap().on = false;
        w.run_system_once(record_hitboxes).unwrap();
    };
    let (mut w, e) = stage(false);
    armed(&mut w, e);
    assert!(!shoot(&mut w, Caliber::Lr22, Vec3::new(0.45, 1.2, -5.0)) && count::<Disarmed>(&mut w) == 1, "at the wrist it is the hand");
    let (mut w, e) = stage(false);
    armed(&mut w, e);
    assert!(shoot(&mut w, Caliber::Lr22, Vec3::new(0.32, 1.2, -4.78)) && count::<Disarmed>(&mut w) == 0, "near the elbow it is an arm");
}
