use super::*;
use std::time::Duration;

/// The real systems in their real order, without a window. The agent with a 9 mm, a guard with a rifle at `z`.
pub fn stage(z: f32) -> (World, Schedule, Entity, Entity) {
    let mut w = World::new();
    w.init_resource::<Assets<Mesh>>();
    w.init_resource::<Assets<StandardMaterial>>();
    w.init_resource::<Telemetry>();
    w.init_resource::<WorldSolids>();
    w.init_resource::<Time>();
    w.init_resource::<GearCost>();
    w.init_resource::<Events<SimEvent>>();
    let mut start = Schedule::default();
    start.add_systems(init_gear_assets);
    start.run(&mut w);
    w.spawn((MainCamera, GlobalTransform::from_xyz(0.0, 1.6, 3.6)));
    let name = |id: &str| cc::by_id(id).unwrap().name.to_string();
    let me = w
        .spawn((
            Actor { id: co_core::EntityId(1), team: 0 },
            Player,
            Transform::default(),
            Health::default(),
            ProportionsC(Proportions::default()),
            WeaponGrip::default(),
            LoadoutView { weapon_name: name("p9"), ammo_in_mag: 5, ..default() },
        ))
        .id();
    let man = w
        .spawn((Actor { id: co_core::EntityId(100), team: 1 }, Bot, Transform::from_xyz(0.0, 0.0, z), Health::default(), ProportionsC(Proportions::default()), WeaponGrip { held: true, name: name("ar762"), ..default() }))
        .id();
    let mut s = Schedule::default();
    s.add_systems((attach_gear, write_grips, place_gear, work_guns).chain());
    (w, s, me, man)
}

fn run(w: &mut World, s: &mut Schedule, n: usize) {
    for _ in 0..n {
        w.resource_mut::<Time>().advance_by(Duration::from_millis(16));
        s.run(w);
        w.resource_mut::<Events<SimEvent>>().update();
    }
}

fn shoot(w: &mut World, id: u32) {
    w.send_event(SimEvent(co_core::GameEvent::ShotFired { shooter: co_core::EntityId(id), origin: Vec3::ZERO, dir: Vec3::NEG_Z, caliber: co_core::Caliber::Para9, suppressed: false }));
}

/// Where a moving part of the gun in somebody's hands stands now.
fn part(w: &World, who: Entity, m: Moving) -> Option<Transform> {
    let item = w.get::<GearItem>(w.get::<Gear>(who)?.hand)?;
    let l = w.resource::<GearAssets>().models[item.model].looks.get(item.look)?;
    let i = l.parts.iter().position(|p| p.0 == m)?;
    w.get::<Transform>(item.parts[i + 1]).copied()
}

#[test]
fn only_the_gun_that_fires_works() {
    if w8_off("G1") {
        return eprintln!("SKIPPED: G1 off");
    }
    let (mut w, mut s, me, man) = stage(-4.0);
    run(&mut w, &mut s, 3);
    let back = |w: &World, e: Entity| part(w, e, Moving::Slide).unwrap().translation.z;
    assert!(back(&w, me) == 0.0 && back(&w, man) == 0.0);
    shoot(&mut w, 1);
    let mut most = 0.0f32;
    for _ in 0..12 {
        run(&mut w, &mut s, 1);
        most = most.max(back(&w, me));
        assert_eq!(back(&w, man), 0.0, "the guard's rifle moved on the agent's shot");
    }
    assert!(most > 0.025, "slide only {most} m back");
    assert!(back(&w, me) < 0.001, "slide did not come home");
    shoot(&mut w, 100);
    run(&mut w, &mut s, 2);
    assert!(back(&w, man) > 0.02 && back(&w, me) < 0.001);
    // Last round: the slide stays back.
    w.get_mut::<LoadoutView>(me).unwrap().ammo_in_mag = 0;
    run(&mut w, &mut s, 30);
    assert!(back(&w, me) > 0.03);
}

#[test]
fn a_far_gun_is_one_mesh_and_comes_back_whole() {
    if w8_off("G1") {
        return eprintln!("SKIPPED: G1 off");
    }
    let (mut w, mut s, _, man) = stage(-40.0);
    run(&mut w, &mut s, 3);
    let shown = |w: &World| {
        let item = w.get::<GearItem>(w.get::<Gear>(man).unwrap().hand).unwrap();
        item.parts.iter().filter(|p| *w.get::<Visibility>(**p).unwrap() != Visibility::Hidden).count()
    };
    assert_eq!(shown(&w), 1);
    w.get_mut::<Transform>(man).unwrap().translation.z = -4.0;
    run(&mut w, &mut s, 3);
    assert!(shown(&w) >= 3, "{} parts near", shown(&w));
}

/// MOTION's reload opens the action of the agent's gun, and only his; the magazine disappears while it is out.
#[test]
fn a_reload_opens_the_action() {
    if w8_off("G1") {
        return eprintln!("SKIPPED: G1 off");
    }
    for (id, m, least) in [("gl40", Moving::Break, 0.4f32), ("sg12d", Moving::Break, 0.4), ("r357", Moving::Cylinder, 0.03), ("sn762", Moving::BoltHandle, 0.07)] {
        let (mut w, mut s, me, man) = stage(-4.0);
        w.get_mut::<LoadoutView>(me).unwrap().weapon_name = cc::by_id(id).unwrap().name.to_string();
        run(&mut w, &mut s, 3);
        let shut = part(&w, me, m).unwrap();
        w.resource_mut::<Telemetry>().set("motion6.open01", 1.0);
        run(&mut w, &mut s, 1);
        let open = part(&w, me, m).unwrap();
        let way = open.rotation.angle_between(shut.rotation).max(open.translation.distance(shut.translation));
        assert!(way > least, "{id}: {m:?} opens by {way}");
        assert_eq!(part(&w, man, Moving::Slide).unwrap().translation, Vec3::ZERO);
        w.resource_mut::<Telemetry>().set("motion6.open01", 0.0);
        run(&mut w, &mut s, 1);
        assert_eq!(part(&w, me, m).unwrap(), shut, "{id} stays open");
    }
}

/// B0001 / B0002: a query conflict compiles and panics at start-up.
#[test]
fn systems_do_not_conflict() {
    use bevy::ecs::system::{IntoSystem, System};
    let mut w = World::new();
    IntoSystem::into_system(work_guns).initialize(&mut w);
    IntoSystem::into_system(hang).initialize(&mut w);
}
