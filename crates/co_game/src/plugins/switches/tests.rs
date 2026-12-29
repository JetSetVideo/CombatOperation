//! S1 in a small world: the hand, the switches, the real power graph, the sirens. No window.
use super::*;
use co_core::{Aabb, EntityId};
use co_destruction::PowerNode;
use co_input::context::{Strike, Tag};
use std::time::Duration;

const ME: EntityId = EntityId(1);
const GUARD: EntityId = EntityId(9);
const FUSE: u32 = BOX_ID;
const CUT: u32 = BOX_ID + 1;
const LAMP: u32 = 3;
const SIREN: u32 = 4;

struct Bench {
    w: World,
    s: Schedule,
    siren: Entity,
}

impl Bench {
    /// Generator 1 feeds lamp 3 and siren 4; a fuse box commands both, a cut-off the siren.
    fn new() -> Self {
        let (mut w, mut s) = (World::new(), Schedule::default());
        w.init_resource::<Time>();
        w.init_resource::<Telemetry>();
        w.init_resource::<HandJob>();
        w.init_resource::<HandWork>();
        w.init_resource::<ContextAction>();
        w.init_resource::<Sirens>();
        w.init_resource::<Palette>();
        w.init_resource::<Events<DoorPush>>();
        w.init_resource::<Events<Switched>>();
        w.init_resource::<Events<SimEvent>>();
        w.init_resource::<Events<SoundCue>>();
        let mut lights = WorldLights::default();
        lights.lights.push(WorldLight::new(Vec3::Y * 3.0, 1.0, 10.0, Some(LAMP)));
        w.insert_resource(lights);
        w.spawn((Actor { id: ME, team: 0 }, Player, Transform::default(), Kinematics::default(), Health::default()));
        let mut nodes = vec![];
        let mut siren = Entity::PLACEHOLDER;
        for (id, ik, pk, links) in [
            (1, InteractiveKind::Generator, PowerKind::Generator, vec![LAMP, SIREN]),
            (LAMP, InteractiveKind::Lamp, PowerKind::Lamp, vec![]),
            (SIREN, InteractiveKind::Alarm, PowerKind::Alarm, vec![]),
            (FUSE, InteractiveKind::LightSwitch, PowerKind::Breaker, vec![LAMP, SIREN]),
            (CUT, InteractiveKind::LightSwitch, PowerKind::Breaker, vec![SIREN]),
        ] {
            let at = Vec3::new(0.0, 1.3, -1.0);
            let e = w.spawn((InteractiveC { id, kind: ik, on: true, hp: 100.0, links: links.clone() }, Transform::from_translation(at), GlobalTransform::from_translation(at))).id();
            if ik == InteractiveKind::Alarm {
                w.entity_mut(e).insert(SirenC::default());
                siren = e;
            }
            nodes.push((e, PowerNode::new(id, pk, Aabb::from_center_half(at, Vec3::splat(0.1)), links)));
        }
        s.add_systems((hands, work_switches).chain().before(CoSet::Destruction));
        super::super::destruction::power_bench(&mut w, &mut s, nodes);
        s.add_systems(sirens.after(CoSet::Destruction));
        let mut b = Self { w, s, siren };
        b.frame(0.016);
        b
    }
    fn frame(&mut self, dt: f32) {
        self.w.resource_mut::<Time>().advance_by(Duration::from_secs_f32(dt));
        self.w.resource_mut::<HandJob>().offers = [1, FUSE, CUT].map(|id| (id, HandAct::Flip, 0.5)).to_vec();
        self.s.run(&mut self.w);
    }
    fn press(&mut self, id: u32) {
        *self.w.resource_mut::<ContextAction>() = ContextAction { tag: Some(Tag { hand: Hand::Switch, strike: Strike::Kick, target: Target::Interactive(id), pos: Vec3::new(0.0, 1.3, -1.0), word: "" }), hand_pressed: true, strike_pressed: false };
    }
    fn release(&mut self) {
        self.w.resource_mut::<ContextAction>().hand_pressed = false;
    }
    fn lamp(&self) -> bool {
        self.w.resource::<WorldLights>().lights[0].on
    }
    fn rings(&self) -> SirenC {
        *self.w.get::<SirenC>(self.siren).unwrap()
    }
    fn alarm(&mut self) {
        self.w.send_event(SimEvent(GameEvent::AlarmRaised { by: GUARD, pos: Vec3::ZERO, interactive: SIREN }));
    }
    fn use_hand(&mut self, id: u32) {
        self.press(id);
        self.frame(0.016);
        self.release();
        for _ in 0..40 {
            self.frame(0.016);
        }
    }
}

#[test]
fn the_light_goes_out_at_the_touch_and_not_before() {
    for dt in [0.004, 0.016, 0.4] {
        let mut b = Bench::new();
        assert!(b.lamp());
        b.press(FUSE);
        b.frame(dt);
        b.release();
        let mut seen_contact = false;
        for _ in 0..400 {
            let h = *b.w.resource::<HandWork>();
            let touched = h.t01 >= 0.5 || seen_contact;
            seen_contact |= h.t01 == 0.5 || h.t01 > 0.5;
            assert_eq!(b.lamp(), !touched, "dt {dt}: t01 {} lamp {}", h.t01, b.lamp());
            b.frame(dt);
        }
        assert!(seen_contact, "dt {dt}: contact never shown");
        assert_eq!(*b.w.resource::<HandWork>(), HandWork::default(), "hands free again");
        assert_eq!(b.w.resource::<Events<Switched>>().len(), 1);
    }
}

#[test]
fn a_ringing_siren_dies_by_cut_off_fuse_or_generator() {
    for id in [CUT, FUSE, 1] {
        let mut b = Bench::new();
        assert!(!b.rings().sounding, "nobody raised an alarm");
        b.alarm();
        b.frame(0.016);
        assert!(b.rings().sounding);
        for _ in 0..300 {
            b.frame(0.1);
        }
        assert!(b.rings().sounding, "it lasts");
        b.use_hand(id);
        assert!(!b.rings().sounding, "{id}");
        assert_eq!(b.lamp(), id == CUT, "{id}: the cut-off leaves the lamps alone");
        // Same hand again: the wire is whole, and the alarm still stands.
        b.use_hand(id);
        assert!(b.rings().sounding && b.lamp());
        for _ in 0..200 {
            b.frame(1.0);
        }
        assert!(!b.rings().sounding, "it runs down");
    }
}

#[test]
fn a_dead_wire_does_not_start_to_ring() {
    let mut b = Bench::new();
    b.use_hand(CUT);
    b.alarm();
    b.frame(0.016);
    assert!(!b.rings().sounding);
}

#[test]
fn a_guard_only_puts_the_light_back() {
    let mut b = Bench::new();
    let ask = DoorPush { id: FUSE, by: GUARD, from: Vec3::ZERO, force: 0.0 };
    b.w.send_event(ask);
    b.frame(0.016);
    assert!(b.lamp(), "a guard does not switch off a light that burns");
    b.use_hand(FUSE);
    assert!(!b.lamp());
    b.w.send_event(ask);
    b.frame(0.016);
    assert!(b.lamp());
}

#[test]
fn he_who_walks_away_before_the_touch_has_not_touched() {
    let mut b = Bench::new();
    b.press(FUSE);
    b.frame(0.016);
    b.release();
    let me = b.w.query_filtered::<Entity, With<Player>>().single(&b.w).unwrap();
    b.w.get_mut::<Transform>(me).unwrap().translation.x = 5.0;
    for _ in 0..60 {
        b.frame(0.016);
    }
    assert!(b.lamp());
}

#[test]
fn every_system_of_the_row_starts() {
    fn ok<M>(s: impl IntoSystem<(), (), M>) {
        let mut w = World::new();
        IntoSystem::into_system(s).initialize(&mut w);
    }
    ok(hands);
    ok(hang_boxes);
    ok(offer_switches);
    ok(work_switches);
    ok(levers);
    ok(sirens);
}
