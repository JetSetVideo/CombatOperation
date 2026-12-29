//! The real systems in a small world: offer, contact, panel, find, bonus. No window.
use super::*;
use co_input::context::{Strike, Tag};
use std::time::Duration;

const ME: EntityId = EntityId(1);

struct Bench {
    w: World,
    s: Schedule,
}

impl Bench {
    fn new(mission: u32) -> Self {
        let (mut w, mut s) = (World::new(), Schedule::default());
        w.init_resource::<Time>();
        w.init_resource::<Telemetry>();
        w.init_resource::<SecretLog>();
        w.init_resource::<HandJob>();
        w.init_resource::<ContextAction>();
        w.init_resource::<ContextCandidates>();
        w.init_resource::<WorldSolids>();
        w.init_resource::<WorldLights>();
        w.init_resource::<Assets<Mesh>>();
        w.init_resource::<Assets<StandardMaterial>>();
        w.init_resource::<Events<DoorPush>>();
        w.init_resource::<Events<Explosion>>();
        w.init_resource::<Events<SimEvent>>();
        w.init_resource::<Events<SoundCue>>();
        let level = co_world::maps::level(mission).unwrap();
        for d in &level.solids {
            w.resource_mut::<WorldSolids>().solids.push(Solid { aabb: Aabb::from_center_half(d.center, d.size * 0.5), material: d.material, chunk: 0, alive: true, entity: None, surface: Surface::Stone });
        }
        w.insert_resource(CurrentLevel(level));
        w.spawn((Actor { id: ME, team: 0 }, Player, Transform::default()));
        let mut first = Schedule::default();
        first.add_systems(build);
        first.run(&mut w);
        s.add_systems((offer, work, show).chain());
        let mut b = Self { w, s };
        b.frame();
        b
    }
    fn frame(&mut self) {
        self.w.resource_mut::<Time>().advance_by(Duration::from_millis(50));
        self.w.resource_mut::<ContextCandidates>().0.clear();
        self.s.run(&mut self.w);
    }
    fn secret(&self) -> Secret8 {
        self.w.resource::<SecretLog>().here.clone().unwrap()
    }
    /// Stands `d` metres before `p`, feet on the floor of the room.
    fn stand(&mut self, p: Vec3, out: Vec3, d: f32) {
        let y = self.secret().room.min.y;
        let mut q = self.w.query_filtered::<&mut Transform, With<Player>>();
        q.single_mut(&mut self.w).unwrap().translation = (p + out * d).with_y(y);
    }
    fn words(&self) -> Vec<&'static str> {
        self.w.resource::<ContextCandidates>().0.iter().filter(|c| c.clear).map(|c| c.word).collect()
    }
    fn push(&mut self, id: u32, by: EntityId) {
        self.w.send_event(DoorPush { id, by, from: Vec3::ZERO, force: 0.3 });
    }
    fn walls(&self) -> usize {
        self.w.resource::<WorldSolids>().solids.iter().filter(|s| s.chunk == SECRET_CHUNK && s.alive).count()
    }
    fn tel(&self, k: &str) -> f64 {
        self.w.resource::<Telemetry>().counters.get(k).copied().unwrap_or(-1.0)
    }
    fn bonus(&self) -> u32 {
        let mut c = co_world::scoring::score(&default());
        self.w.resource::<SecretLog>().pay(&mut c, false);
        c.style
    }
}

/// The whole act on every level: latch, panel, find, bonus once.
#[test]
fn every_secret_can_be_opened_and_taken_once() {
    for m in 0..=11 {
        let mut b = Bench::new(m);
        let s = b.secret();
        let all = s.solids.len() + 1;
        assert_eq!(b.walls(), all, "M{m}");
        // M5's latch hangs on the floor above its room, M11's low on a safe: `hand_reaches` measures from the feet.
        let mut q = b.w.query_filtered::<&mut Transform, With<Player>>();
        let floor = if m == 5 { 3.2 } else { s.room.min.y };
        q.single_mut(&mut b.w).unwrap().translation = (s.latch + s.latch_out * 0.8).with_y(floor);
        b.frame();
        assert_eq!(b.words(), [s.word], "M{m}");
        assert_eq!((b.bonus(), b.tel("secret8_open")), (0, 0.0));
        // The find cannot be taken before the panel goes, and a guard does not open it.
        b.push(FIND_ID, ME);
        b.push(LATCH_ID, EntityId(7));
        b.frame();
        assert_eq!((b.tel("secret8_found"), b.tel("secret8_open"), b.walls()), (0.0, 0.0, all), "M{m}");
        b.push(LATCH_ID, ME);
        b.frame();
        assert_eq!(b.walls(), all, "M{m}: the panel blocks while it starts");
        for _ in 0..30 {
            b.frame();
        }
        assert_eq!((b.tel("secret8_open"), b.walls()), (1.0, all - 1), "M{m}");
        b.stand(s.find.at, s.panel.out, 0.9);
        b.frame();
        assert_eq!(b.words(), ["TAKE"], "M{m}");
        for _ in 0..3 {
            b.push(FIND_ID, ME);
            b.frame();
        }
        assert_eq!((b.tel("secret8_found"), b.bonus()), (1.0, PTS_SECRET), "M{m}");
        b.frame();
        assert!(b.words().is_empty(), "M{m}: nothing is left to take");
    }
}

/// M2's door hangs on its lamp: hand on the switch, lamp out, room lit, and the guards' light list agrees.
#[test]
fn the_lamp_goes_out_and_the_room_lights_up() {
    let mut b = Bench::new(2);
    let on = |b: &Bench| b.w.resource::<WorldLights>().lights.iter().map(|l| l.on).collect::<Vec<_>>();
    let lumens = |b: &mut Bench| {
        let mut q = b.w.query::<(&Lamp, &PointLight)>();
        let mut v: Vec<(bool, bool)> = q.iter(&b.w).map(|(l, p)| (l.0, p.intensity > 0.0)).collect();
        v.sort_unstable();
        v
    };
    assert_eq!((on(&b), lumens(&mut b)), (vec![false, true], vec![(false, true), (true, false)]));
    b.push(LATCH_ID, ME);
    for _ in 0..30 {
        b.frame();
    }
    assert_eq!((on(&b), lumens(&mut b)), (vec![true, false], vec![(false, false), (true, true)]));
}

/// A blast at the panel opens it, one far away does not. Without the hand of `switches.rs` the key itself does.
#[test]
fn a_blast_or_the_bare_key_opens_it_too() {
    let mut b = Bench::new(1);
    let s = b.secret();
    let blast = |b: &mut Bench, d: f32| {
        b.w.send_event(Explosion { pos: s.panel.solid.center + s.panel.out * d, radius: 5.0, energy_j: 1e6, source: ExplosionSource::Grenade, by: ME });
        b.frame();
    };
    blast(&mut b, 9.0);
    assert_eq!(b.tel("secret8_open"), 0.0);
    blast(&mut b, 2.0);
    assert_eq!(b.tel("secret8_open"), 1.0);

    let mut b = Bench::new(1);
    let press = |id: u32| ContextAction { tag: Some(Tag { hand: Hand::Switch, strike: Strike::Kick, target: Target::Interactive(id), pos: Vec3::ZERO, word: "" }), hand_pressed: true, strike_pressed: false };
    b.w.insert_resource(press(LATCH_ID));
    b.frame();
    assert_eq!(b.tel("secret8_open"), 0.0, "the hand of switches.rs is still on its way");
    b.w.remove_resource::<HandJob>();
    b.frame();
    assert_eq!(b.tel("secret8_open"), 1.0);
}

/// Query conflicts show at start-up only: find them here.
#[test]
fn systems_have_no_conflicts() {
    let mut w = World::new();
    IntoSystem::into_system(card).initialize(&mut w);
    IntoSystem::into_system(show).initialize(&mut w);
    IntoSystem::into_system(work).initialize(&mut w);
}
