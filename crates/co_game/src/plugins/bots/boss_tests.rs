//! Gate 8.2: GOLIATH believes, he does not know. The real `boss_brain` on a bare yard.
use super::*;

const TICK: f32 = 1.0 / 60.0;
const ROBOT: EntityId = EntityId(900);
const ME: EntityId = EntityId(1);

struct Lair {
    w: World,
    sys: Schedule,
    t: f32,
    agent: Entity,
    robot: Entity,
}

impl Lair {
    /// He stands at the origin; a wall 12 m wide hides whatever is north of z = -10.
    fn new(n1: bool) -> Lair {
        let mut w = World::new();
        w.init_resource::<Time>();
        w.init_resource::<Telemetry>();
        w.init_resource::<BossRt>();
        w.init_resource::<Events<SimEvent>>();
        w.init_resource::<Events<KickHit>>();
        let mut ws = WorldSolids::default();
        let wall = Aabb::new(Vec3::new(-6.0, 0.0, -10.3), Vec3::new(6.0, 4.0, -10.0));
        // Under the floor there is no line of sight from anywhere.
        let floor = Aabb::new(Vec3::new(-60.0, -2.0, -60.0), Vec3::new(60.0, -0.001, 60.0));
        ws.solids.extend([wall, floor].map(|aabb| Solid { aabb, material: MaterialId::Concrete, chunk: u32::MAX, alive: true, entity: None, surface: Surface::Stone }));
        w.insert_resource(ws);
        w.insert_resource(NavRes { bounds: Some((Vec3::new(-40.0, -1.0, -40.0), Vec3::new(40.0, 8.0, 40.0))), ..default() });
        let mut ai = AiWorld::default();
        ai.hunt.n1 = n1;
        w.insert_resource(ai);
        let agent = w.spawn((Player, Actor { id: ME, team: 0 }, Transform::from_xyz(0.0, 0.0, -8.0), Health::default())).id();
        let robot = w.spawn((Actor { id: ROBOT, team: 1 }, Transform::default(), Kinematics::default(), AimState::default(), RobotState::default())).id();
        let mut sys = Schedule::default();
        sys.add_systems((nav_sync, boss_brain).chain());
        Lair { w, sys, t: 0.0, agent, robot }
    }
    fn tick(&mut self, feet: Vec3) {
        self.t += TICK;
        self.w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(TICK));
        self.w.get_mut::<Transform>(self.agent).unwrap().translation = feet;
        self.sys.run(&mut self.w);
        self.w.resource_mut::<Events<SimEvent>>().update();
    }
    fn at(&self) -> Vec3 {
        self.w.get::<Transform>(self.robot).unwrap().translation
    }
    fn state(&self) -> [u32; 5] {
        let (p, yaw, n) = (self.at(), self.w.get::<Kinematics>(self.robot).unwrap().body_yaw, self.w.resource::<BossRt>().shots);
        [p.x.to_bits(), p.y.to_bits(), p.z.to_bits(), yaw.to_bits(), n]
    }
    fn hear(&mut self, kind: NoiseKind, pos: Vec3, loudness: f32) {
        self.w.send_event(SimEvent(GameEvent::Noise { pos, loudness, kind, source: ME }));
    }
}

/// Under the floor, on opposite sides of the yard: `boss_brain` may do nothing different.
const HIDE: [Vec3; 2] = [Vec3::new(30.0, -30.0, -30.0), Vec3::new(-30.0, -30.0, -30.0)];

/// Both worlds equal until the agent is out of sight. First frame on which the robot differs, and where he ends.
fn apart(n1: bool, before: impl Fn(&mut Lair)) -> (Option<usize>, Vec3, u32) {
    let run = |hide: Vec3| {
        let mut l = Lair::new(n1);
        before(&mut l);
        let mut log = vec![];
        for _ in 0..(25.0 / TICK) as u32 {
            l.tick(hide);
            log.push(l.state());
        }
        (log, l.at(), l.w.resource::<BossRt>().shots)
    };
    let (a, b) = (run(HIDE[0]), run(HIDE[1]));
    (a.0.iter().zip(&b.0).position(|(x, y)| x != y), a.1, a.2)
}

#[test]
fn goliath_does_not_follow_a_man_he_cannot_see() {
    let seen = |l: &mut Lair| (0..90).for_each(|_| l.tick(Vec3::new(2.0, 0.0, -8.0)));
    let (on, off) = (apart(true, seen), apart(false, seen));
    println!("GOLIATH lost sight of him: on differs {:?} ends {:.1} shots {}; row off differs {:?} ends {:.1}", on.0, on.1, on.2, off.0, off.1);
    assert_eq!(on.0, None, "he follows the true position");
    assert!(on.1.distance(Vec3::new(2.0, 0.0, -8.0)) < 5.0, "he goes and looks where he saw him");
    assert!(off.0.is_some(), "control: wave 5 knew");
}

#[test]
fn goliath_hit_from_nowhere_guesses() {
    let hit = |l: &mut Lair| {
        l.tick(HIDE[0]);
        l.w.send_event(SimEvent(GameEvent::BodyHit { victim: ROBOT, shooter: ME, part: co_core::BodyPart::Chest, pos: Vec3::Y * 2.0, dir: Vec3::NEG_X, damage: 5.0, energy_j: 3000.0, projectile: Some(3) }));
    };
    let on = apart(true, hit);
    println!("GOLIATH hit from +X: on differs {:?} ends {:.1}", on.0, on.1);
    assert_eq!(on.0, None);
    assert!(on.1.x > 4.0 && on.1.x < 22.0 && on.1.z.abs() < 6.0, "back along the round, not further than a guess: {}", on.1);
}

#[test]
fn goliath_goes_to_the_alarm_and_to_what_he_hears() {
    let bell = Vec3::new(15.0, 1.2, 5.0);
    let on = apart(true, |l| {
        let mut ai = l.w.resource_mut::<AiWorld>();
        (ai.alarm_raised, ai.alarm_at) = (true, Some(bell));
    });
    println!("GOLIATH alarm: differs {:?} ends {:.1}", on.0, on.1);
    assert!(on.0.is_none() && on.1.with_y(0.0).distance(bell.with_y(0.0)) < 5.5);
    // Then a shot he hears, and one too quiet for him.
    let mut l = Lair::new(true);
    l.w.resource_mut::<AiWorld>().alarm_raised = true;
    let far = Vec3::new(35.0, 0.0, 39.0);
    (0..60).for_each(|_| l.tick(HIDE[0]));
    assert!(l.at().length() < 0.1, "an alarm without a place tells no place");
    l.hear(NoiseKind::Footstep, far, 0.05);
    (0..60).for_each(|_| l.tick(HIDE[0]));
    assert!(l.at().length() < 0.1, "he did not hear that");
    let shot = Vec3::new(-14.0, 1.4, 10.0);
    l.hear(NoiseKind::Gunshot, shot, 1.0);
    (0..1500).for_each(|_| l.tick(HIDE[0]));
    println!("GOLIATH shot at {shot}: ends {:.1}", l.at());
    assert!(l.at().with_y(0.0).distance(shot.with_y(0.0)) < 5.5);
}

/// Rounds fired after he lost him go to the place where he saw him.
#[test]
fn goliath_does_not_aim_through_walls() {
    let mut l = Lair::new(true);
    let seen = Vec3::new(0.0, 0.0, -8.0);
    let mut wide = 0f32;
    let mut n = 0;
    for f in 0..1200 {
        // He steps out for a second and goes behind the wall again, to its other end.
        let hidden = f % 180 >= 60;
        let p = if hidden { Vec3::new(if f % 360 < 180 { 5.5 } else { -5.5 }, 0.0, -10.9) } else { seen };
        l.tick(p);
        let shots: Vec<_> = l.w.resource_mut::<Events<SimEvent>>().drain().filter_map(|e| if let GameEvent::ShotFired { origin, dir, .. } = e.0 { Some((origin, dir)) } else { None }).collect();
        for (o, d) in shots.into_iter().filter(|_| f % 180 > 62) {
            n += 1;
            wide = wide.max(d.with_y(0.0).angle_between((seen - o).with_y(0.0)).to_degrees());
        }
        // Keep him where he stands: this is about the gun.
        l.w.get_mut::<Transform>(l.robot).unwrap().translation = Vec3::ZERO;
    }
    println!("GOLIATH blind rounds {n}, at most {wide:.1} deg off the place where he saw him");
    assert!(n > 5 && wide < 9.0);
}
