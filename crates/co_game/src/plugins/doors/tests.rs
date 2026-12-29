//! S2 in a small world: the real systems of `doors.rs` and the hand of `switches.rs`, no window.
use super::*;
use co_core::Ray;
use std::time::Duration;

const DOOR: u32 = 5;
const ME: EntityId = EntityId(1);
const GUARD: EntityId = EntityId(9);

/// A wall along X at z = 0 with a doorway from x = -0.6 to 0.6. Leaf hinged at x = -0.6.
struct Bench {
    w: World,
    s: Schedule,
    door: Entity,
    me: Entity,
}

impl Bench {
    fn new(ajar: bool, locked: bool) -> Self {
        let mut w = World::new();
        w.init_resource::<Time>();
        w.init_resource::<Telemetry>();
        let wall = |x: f32| Solid { aabb: Aabb::from_center_half(Vec3::new(x, 1.5, 0.0), Vec3::new(2.4, 1.5, 0.15)), material: MaterialId::Brick, chunk: 0, alive: true, entity: None, surface: Surface::Stone };
        w.insert_resource(WorldSolids { solids: vec![wall(-3.05), wall(3.05)], ..default() });
        w.init_resource::<Events<DoorPush>>();
        w.init_resource::<Events<KickHit>>();
        w.init_resource::<Events<Explosion>>();
        w.init_resource::<Events<EntranceTrigger>>();
        w.init_resource::<Events<SimEvent>>();
        w.init_resource::<Events<SoundCue>>();
        let x = Door8 { id: DOOR, center: Vec3::new(0.0, 1.1, 0.0), size: Vec3::new(1.2, 2.2, 0.08), material: MaterialId::Wood, ajar, locked, added: false };
        let (d, rt) = new_door(&x);
        let door = w.spawn((d, rt, Transform::from_translation(x.center))).id();
        let me = w.spawn((Actor { id: ME, team: 0 }, Player, Transform::from_xyz(0.0, 0.0, 6.0), Health::default())).id();
        let mut s = Schedule::default();
        s.add_systems((crate::plugins::bots::nav_sync, brain_eye, guards_at_doors, move_doors).chain());
        w.init_resource::<BrainEye>();
        w.init_resource::<crate::plugins::bots::NavRes>();
        w.resource_mut::<crate::plugins::bots::NavRes>().bounds = Some((Vec3::new(-10.0, -1.0, -10.0), Vec3::new(10.0, 6.0, 10.0)));
        let mut b = Self { w, s, door, me };
        b.run(0.05);
        b
    }
    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / 0.016).ceil() as u32 {
            self.w.resource_mut::<Time>().advance_by(Duration::from_millis(16));
            for e in self.w.query::<(&mut Transform, &Kinematics)>().iter_mut(&mut self.w) {
                let (mut t, k) = e;
                t.translation += k.velocity * 0.016;
            }
            self.s.run(&mut self.w);
        }
    }
    fn push(&mut self, by: EntityId, z: f32, force: f32) {
        self.w.send_event(DoorPush { id: DOOR, by, from: Vec3::new(0.0, 0.0, z), force });
    }
    fn d(&self) -> DoorC {
        *self.w.get::<DoorC>(self.door).unwrap()
    }
    /// Sight or a round through the middle of the doorway.
    fn blocked(&self) -> bool {
        self.w.resource::<WorldSolids>().raycast(&Ray::new(Vec3::new(0.0, 1.4, 3.0), Vec3::NEG_Z), 6.0).is_some()
    }
    fn tel(&self, k: &str) -> f64 {
        self.w.resource::<Telemetry>().counters.get(k).copied().unwrap_or(0.0)
    }
    fn noise(&mut self) -> f32 {
        let n = self.w.resource_mut::<Events<SimEvent>>().drain().filter_map(|e| if let GameEvent::Noise { loudness, .. } = e.0 { Some(loudness) } else { None }).fold(0.0, f32::max);
        n
    }
    fn guard(&mut self, z: f32, v: Vec3, state: AlertState, gait: Gait) -> Entity {
        self.w.spawn((Actor { id: GUARD, team: 1 }, Bot, Transform::from_xyz(0.1, 0.0, z), Kinematics { velocity: v, gait, ..default() }, Health::default(), Awareness { state, ..default() })).id()
    }
}

/// Stands where `brain` stands: after `nav_sync`, before the leaves move. Looks through the doorway on every frame.
#[derive(Resource, Default)]
struct BrainEye {
    /// Frames on which a solid had changed / of those, frames on which he saw through a leaf that is shut.
    changed: u32,
    through: u32,
}
fn brain_eye(solids: Res<WorldSolids>, doors: Query<&DoorRt>, mut n: ResMut<BrainEye>) {
    let shut = doors.iter().any(|d| d.blocks);
    let open = solids.raycast(&Ray::new(Vec3::new(0.0, 1.4, 3.0), Vec3::NEG_Z), 6.0).is_none();
    n.changed += solids.is_changed() as u32;
    n.through += (shut && open) as u32;
}

/// The guards' planner finds the way through the doorway.
fn route(b: &Bench) -> bool {
    let g = b.w.resource::<crate::plugins::bots::NavRes>().grid.as_ref().unwrap();
    let mut path = vec![];
    let st = g.find_path(&mut co_ai::nav::NavScratch::default(), Vec3::new(0.0, 0.0, 4.0), Vec3::new(0.0, 0.0, -4.0), &mut path);
    st == co_ai::nav::PathStatus::Found && path.iter().all(|p| p.x.abs() < 2.0)
}

/// LIGHT's finding: on every frame on which any solid changed (a crate breaks, a drum rolls) guards saw through shut doors.
#[test]
fn a_shut_leaf_hides_him_also_while_a_drum_rolls_and_the_route_stays() {
    let mut b = Bench::new(false, false);
    b.w.resource_mut::<WorldSolids>().solids.push(Solid { aabb: Aabb::from_center_half(Vec3::new(7.0, 0.5, 7.0), Vec3::splat(0.3)), material: MaterialId::Wood, chunk: 0, alive: true, entity: None, surface: Surface::Wood });
    let before = b.w.resource::<BrainEye>().changed;
    for i in 0..60 {
        let c = Vec3::new(7.0 - i as f32 * 0.05, 0.5, 7.0);
        b.w.resource_mut::<WorldSolids>().solids.last_mut().unwrap().aabb = Aabb::from_center_half(c, Vec3::splat(0.3));
        b.run(0.016);
        assert!(b.blocked() && route(&b), "frame {i}");
    }
    let n = b.w.resource::<BrainEye>();
    println!("LEAF: {} frames with a change, seen through the shut leaf on {}", n.changed - before, n.through);
    assert!(n.changed - before >= 60 && n.through == 0, "he saw through a shut door on {} of {} frames", n.through, n.changed - before);
}

#[test]
fn a_shut_leaf_stops_sight_and_a_quiet_hand_opens_it() {
    let mut b = Bench::new(false, false);
    assert!(b.blocked(), "a shut door is a wall");
    b.noise();
    b.push(ME, 1.0, 0.0);
    b.run(3.0);
    assert!(!b.blocked() && b.d().open01 > 0.95 && b.d().speed == 0.0, "{:?}", b.d());
    assert!(b.noise() < 0.06, "quiet");
    // It went away from him: he stood at +Z, the free edge is at -Z now.
    let t = *b.w.get::<Transform>(b.door).unwrap();
    assert!(t.translation.z < -0.4, "{}", t.translation);
    // Hinge stays where it is.
    let edge = t.transform_point(Vec3::new(-0.6, 0.0, 0.0));
    assert!((edge - Vec3::new(-0.6, 1.1, 0.0)).length() < 0.01, "{edge}");
    b.push(ME, -1.0, 0.0);
    b.run(3.0);
    assert!(b.blocked() && b.d().open01 == 0.0);
    let t = *b.w.get::<Transform>(b.door).unwrap();
    assert!((t.translation - Vec3::new(0.0, 1.1, 0.0)).length() < 1e-3);
    assert_eq!(b.d().guards_left01, 0.0, "the agent's hand is not a guard's");
}

#[test]
fn a_kick_is_heard_and_slams_an_open_door() {
    let mut b = Bench::new(false, false);
    b.noise();
    b.w.send_event(KickHit { by: ME, target: KickTarget::Door(DOOR), pos: Vec3::new(0.0, 1.0, 0.1), dir: Vec3::NEG_Z, impulse: 90.0 });
    b.run(0.2);
    assert!(!b.blocked(), "open within 0.2 s");
    assert!(b.noise() > 0.4);
    b.run(3.0);
    assert!(b.d().open01 > 0.5 && b.tel("doors_kicked") == 1.0);
    // The leaf stands at -Z: a boot from beyond it drives it back into the frame.
    b.w.send_event(KickHit { by: ME, target: KickTarget::Door(DOOR), pos: Vec3::new(-0.5, 1.0, -1.6), dir: Vec3::new(0.7, 0.0, 0.7), impulse: 90.0 });
    b.run(1.0);
    assert!(b.blocked() && b.d().open01 == 0.0, "{:?}", b.d());
}

#[test]
fn a_lock_holds_the_hand_and_not_the_boot_nor_a_round() {
    let mut b = Bench::new(false, true);
    b.push(ME, 1.0, 0.3);
    b.run(1.0);
    assert!(b.blocked() && b.tel("doors_locked_tries") == 1.0);
    let lock = Vec3::new(0.48, 1.02, 0.04);
    let shot = |pos| SimEvent(GameEvent::Penetration { projectile: 1, entry: pos, exit: pos - Vec3::Z * 0.08, material: MaterialId::Wood, energy_left_j: 200.0 });
    b.w.send_event(shot(lock - Vec3::X * 0.6));
    b.run(0.1);
    assert!(b.d().locked, "a hole beside the lock is only a hole");
    b.w.send_event(shot(lock));
    b.run(0.1);
    assert!(!b.d().locked);
    let mut b = Bench::new(false, true);
    b.push(ME, 1.0, 1.0);
    b.run(1.0);
    assert!(!b.blocked() && !b.d().locked);
}

#[test]
fn a_guard_walks_through_shuts_it_behind_him_and_his_route_never_sees_the_leaf() {
    for (v, state, gait) in [(1.4, AlertState::Unaware, Gait::Walk), (4.2, AlertState::Combat, Gait::Run)] {
        for locked in [false, true] {
            let mut b = Bench::new(false, locked);
            let g = b.guard(4.0, Vec3::NEG_Z * v, state, gait);
            let mut met = 0;
            for _ in 0..(6.0 / v / 0.016) as u32 {
                b.run(0.016);
                let z = b.w.get::<Transform>(g).unwrap().translation.z;
                met += (z.abs() < 0.3 && b.blocked()) as u32;
            }
            assert_eq!(met, 0, "at {v} m/s he walks through a shut leaf");
            b.run(2.0);
            let calm = state == AlertState::Unaware;
            assert_eq!(b.blocked(), calm, "calm men shut doors, others do not: {:?}", b.d());
            assert_eq!(b.d().guards_left01 < 0.1, calm);
            assert_eq!(b.d().locked, locked, "his key, not a boot");
            assert_eq!(b.noise(), 0.0, "guards do not alarm guards with their own doors");
            assert!(route(&b) && b.w.resource::<BrainEye>().through == 0);
        }
    }
}

#[test]
fn a_guard_who_passes_by_leaves_the_door_alone() {
    let mut b = Bench::new(false, false);
    let g = b.guard(0.8, Vec3::X * 1.4, AlertState::Unaware, Gait::Walk);
    b.w.get_mut::<Transform>(g).unwrap().translation.x = -4.0;
    b.run(5.0);
    assert!(b.blocked() && b.tel("doors_guard") == 0.0);
}

#[test]
fn it_never_shuts_on_a_body() {
    let mut b = Bench::new(true, false);
    assert!(!b.blocked() && b.d().open01 > 0.9, "a door on a route starts open: {:?}", b.d());
    b.w.get_mut::<Transform>(b.me).unwrap().translation = Vec3::ZERO;
    b.push(ME, 0.0, 0.0);
    b.run(6.0);
    assert!(!b.blocked() && b.tel("doors_met_a_body") > 0.0);
}

#[test]
fn a_squad_breaks_in_after_its_delay() {
    let mut b = Bench::new(false, false);
    b.w.send_event(EntranceTrigger { id: 1, kind: EntranceKind::DoorBreach, pos: Vec3::ZERO, bots: vec![GUARD] });
    b.run(0.4);
    assert!(b.blocked());
    b.run(0.6);
    assert!(!b.blocked() && b.d().guards_left01 > 0.5);
}

#[test]
fn a_leaf_does_not_turn_into_a_wall() {
    let mut b = Bench::new(false, false);
    // A second wall right behind the hinge, at -Z, square to the first.
    b.w.resource_mut::<WorldSolids>().solids.insert(2, Solid { aabb: Aabb::from_center_half(Vec3::new(-0.2, 1.5, -1.2), Vec3::new(0.1, 1.5, 0.9)), material: MaterialId::Brick, chunk: 0, alive: true, entity: None, surface: Surface::Stone });
    let (d, rt) = b.w.query::<(&DoorC, &DoorRt)>().single(&b.w).map(|(d, rt)| (*d, rt.width())).unwrap();
    assert_eq!(rt, 1.2);
    let e = b.w.entity(b.door);
    let rt = e.get::<DoorRt>().unwrap();
    let solids = b.w.resource::<WorldSolids>();
    let away = swing_away(d.hinge, d.along, Vec3::Z);
    assert!(free_turn(solids, &d, rt, away) < 1.6 && free_turn(solids, &d, rt, -away) == FULL_RAD);
}

/// B0001 finder: every system of the two plugins starts.
#[test]
fn every_system_of_the_row_starts() {
    fn ok<M>(s: impl IntoSystem<(), (), M>) {
        let mut w = World::new();
        IntoSystem::into_system(s).initialize(&mut w);
    }
    ok(hang_doors);
    ok(offer_doors);
    ok(guards_at_doors);
    ok(move_doors);
}

#[test]
fn he_can_shut_it_from_where_he_opened_it() {
    let mut b = Bench::new(false, false);
    let me = Vec3::new(0.0, 0.0, 1.0);
    let reach = |b: &Bench| hand_reaches(me, handle(&b.d(), b.w.get::<DoorRt>(b.door).unwrap(), me));
    assert!(reach(&b));
    b.push(ME, 1.0, 0.3);
    b.run(3.0);
    assert!(b.d().open01 > 0.95 && reach(&b));
}

/// M1's breach: the first man of the squad used to shut the door on the third.
#[test]
fn nobody_shuts_a_door_on_a_friend_behind_him() {
    let mut b = Bench::new(false, false);
    b.guard(2.0, Vec3::NEG_Z * 1.4, AlertState::Unaware, Gait::Walk);
    let second = b.guard(4.4, Vec3::NEG_Z * 1.4, AlertState::Unaware, Gait::Walk);
    b.w.get_mut::<Actor>(second).unwrap().id = EntityId(10);
    for _ in 0..(4.6 / 1.4 / 0.016) as u32 {
        b.run(0.016);
        let z = b.w.get::<Transform>(second).unwrap().translation.z;
        assert!(z.abs() > 0.5 || !b.blocked(), "shut in his face at {z}");
    }
    assert_eq!((b.tel("doors_guard"), b.tel("doors_met_a_body")), (1.0, 0.0), "opened once, never fought over");
    b.run(3.0);
    assert!(b.blocked(), "the last man shuts it");
}

/// `props.rs` skips solids that carry its own marker: a drum must not roll through a shut door.
#[test]
fn loose_props_see_the_leaf() {
    let b = Bench::new(false, false);
    let s = b.w.resource::<WorldSolids>().solids.last().unwrap();
    assert!(s.alive && s.chunk == LEAF_CHUNK && s.chunk != crate::plugins::props::PROP_CHUNK);
}
