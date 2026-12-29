//! CRITIC-9, CRITIC-17 and MIL-20 as numbers: the leap warns, a side step wins, the bite has a cap, no dog dies.
use co_ai::dog::*;
use co_core::{Rng, Vec3};

const DT: f32 = 1.0 / 60.0;

fn open(p: Vec3, s: Vec3) -> Vec3 {
    p + s
}

struct World {
    dog: Dog,
    handler: Handler,
    man: Target,
    now: f32,
    was: Vec3,
    log: Vec<(f32, DogEvent)>,
}

impl World {
    fn new(year: u32, dist: f32) -> Self {
        let handler = Handler { pos: Vec3::ZERO, yaw: 0.0, speed: 0.0, ok: true, alert: 0 };
        Self { dog: Dog::new(heel_spot(&handler), 0.0, year), handler, man: Target { pos: Vec3::new(0.0, 0.0, -dist), vel: Vec3::ZERO, alive: true, seen: true, rolling: false, hp: 100.0 }, now: 0.0, was: Vec3::new(0.0, 0.0, -dist), log: vec![] }
    }
    fn tick(&mut self, dt: f32, shake_off: bool, hurt: Option<Hurt>) {
        self.man.vel = (self.man.pos - self.was) / dt;
        self.was = self.man.pos;
        let arm = self.man.pos + Vec3::Y * 1.15 + (self.dog.pos - self.man.pos).with_y(0.0).normalize_or_zero() * 0.3;
        let i = DogIn { handler: Some(self.handler), target: Some(self.man), scent: None, corner: None, may_release: true, clear: true, shake_off, hurt, calm: false, arm: Some(arm), walk: &open };
        self.dog.step(&i, dt);
        self.now += dt;
        for e in self.dog.events.clone() {
            if let DogEvent::Bite(x) | DogEvent::Hold(x) = e {
                self.man.hp -= x;
            }
            self.log.push((self.now, e));
        }
    }
    fn until(&mut self, m: DogMode, max: f32) -> bool {
        let end = self.now + max;
        while self.now < end {
            self.tick(DT, false, None);
            if self.dog.mode == m {
                return true;
            }
        }
        false
    }
    fn when(&self, f: impl Fn(&DogEvent) -> bool) -> Option<f32> {
        self.log.iter().find(|e| f(&e.1)).map(|e| e.0)
    }
}

#[test]
fn release_takes_a_second_and_starts_with_a_bark() {
    let mut w = World::new(1972, 25.0);
    for _ in 0..120 {
        w.tick(DT, false, None);
    }
    assert!(w.dog.mode.on_leash(), "nobody is alarmed: {:?}", w.dog.mode);
    w.handler.alert = 4;
    assert!(w.until(DogMode::Chase, 3.0));
    let (bark, clip) = (w.when(|e| *e == DogEvent::Bark).unwrap(), w.when(|e| *e == DogEvent::Clip).unwrap());
    println!("bark {bark:.2}, clip {clip:.2}, loose {:.2}", w.now);
    assert!((w.now - bark - 1.0).abs() < 0.05 && clip - bark > 0.6);
    let free = w.now;
    let mut v = 0.0f32;
    while w.now < free + 1.8 && w.dog.mode == DogMode::Chase {
        w.tick(DT, false, None);
        v = v.max(w.dog.vel.length());
    }
    println!("{v:.1} m/s {:.2} s after the clip", w.now - free);
    assert!(v > 7.4);
}

/// The one promise to the player: at least 1.0 s between the first sign and the teeth, at every distance and frame rate.
#[test]
fn the_bite_is_never_less_than_a_second_after_the_gather() {
    let (mut least, mut bites, mut n) = (f32::MAX, 0, 0);
    let mut rng = Rng::new(7);
    for k in 0..300 {
        let mut w = World::new(1972, rng.range(6.0, 30.0));
        w.man.pos.x = rng.range(-8.0, 8.0);
        w.handler.alert = 4;
        let dt = [1.0 / 120.0, 1.0 / 60.0, 1.0 / 30.0, 0.05][k % 4];
        let walk = Vec3::new(rng.range(-1.0, 1.0), 0.0, rng.range(-1.0, 1.0)).normalize_or_zero() * rng.range(0.0, 1.5);
        while w.now < 14.0 && w.dog.mode != DogMode::Latched {
            w.man.pos += walk * dt;
            w.tick(dt, false, None);
        }
        n += 1;
        if let Some(b) = w.when(|e| matches!(e, DogEvent::Bite(_))) {
            let g = w.log.iter().filter(|e| e.1 == DogEvent::Gather && e.0 < b).map(|e| e.0).fold(0.0, f32::max);
            bites += 1;
            least = least.min(b - g);
        }
    }
    println!("{bites} of {n} walkers bitten, shortest warning {least:.3} s");
    assert!(least >= 1.0 - 1e-3 && bites * 10 > n * 7);
}

#[test]
fn a_side_step_in_the_last_moment_always_wins() {
    let (mut hit, mut n, mut closest) = (0, 0, f32::MAX);
    let mut rng = Rng::new(3);
    for k in 0..200 {
        let mut w = World::new(1972, rng.range(8.0, 25.0));
        w.handler.alert = 4;
        if !w.until(DogMode::Leap, 14.0) {
            continue;
        }
        // 0.53 s of flight: he starts to move 0.13 s after take-off, 0.4 s before the teeth.
        for _ in 0..8 {
            w.tick(DT, false, None);
        }
        let to_dog = (w.dog.pos - w.man.pos).with_y(0.0).normalize();
        let side = Vec3::new(-to_dog.z, 0.0, to_dog.x) * if k % 2 == 0 { 3.0 } else { -3.0 };
        while w.dog.mode == DogMode::Leap {
            w.man.pos += side * DT;
            w.tick(DT, false, None);
        }
        n += 1;
        hit += (w.dog.mode == DogMode::Latched) as u32;
        closest = closest.min(w.dog.miss_m);
    }
    println!("{hit} of {n} evaders bitten; the jaws came within {closest:.2} m of the body's middle");
    assert!(n > 150 && hit == 0);
}

#[test]
fn standing_still_is_bitten_and_the_bite_has_a_cap() {
    for (hp, want) in [(100.0, 25.0 - 1.5), (22.0, 12.0), (9.0, 0.0)] {
        let mut w = World::new(1972, 18.0);
        w.man.hp = hp;
        w.handler.alert = 4;
        assert!(w.until(DogMode::Latched, 12.0), "{:?}", w.log);
        let from = w.now;
        while w.dog.mode == DogMode::Latched {
            w.tick(DT, false, None);
        }
        println!("{hp} hp: {:.1} taken in {:.2} s", hp - w.man.hp, w.now - from);
        assert!((hp - w.man.hp - want).abs() < 1.6 && hp - w.man.hp <= LATCH_HP_MAX + 1e-3);
        assert!(w.man.hp >= SPARE_HP.min(hp) - 1e-3);
        assert!((w.now - from - LATCH_S).abs() < 0.05);
    }
}

#[test]
fn one_press_after_0_6_s_shakes_it_off_and_it_waits_6_s() {
    let mut w = World::new(1954, 18.0);
    w.handler.alert = 4;
    assert!(w.until(DogMode::Latched, 12.0));
    w.tick(DT, true, None);
    assert_eq!(w.dog.mode, DogMode::Latched, "too early");
    while w.dog.t < SHAKE_AFTER_S {
        w.tick(DT, false, None);
    }
    w.tick(DT, true, None);
    assert_eq!(w.dog.mode, DogMode::Shaken);
    let (off, at) = (w.now, w.dog.pos);
    assert!(w.until(DogMode::Bay, 3.0));
    println!("thrown {:.1} m away", at.distance(w.dog.pos));
    assert!((0.8..2.0).contains(&at.distance(w.dog.pos)));
    let bites = |w: &World| w.log.iter().filter(|e| matches!(e.1, DogEvent::Bite(_))).count();
    while bites(&w) < 2 && w.now < off + 30.0 {
        w.tick(DT, false, None);
    }
    println!("second bite {:.1} s later", w.now - off);
    assert!(bites(&w) == 2 && w.now - off > BETWEEN_LATCHES_S);
}

#[test]
fn a_roll_throws_it_off_and_cannot_be_bitten() {
    let mut w = World::new(1972, 18.0);
    w.handler.alert = 4;
    assert!(w.until(DogMode::Latched, 12.0));
    w.man.rolling = true;
    w.tick(DT, false, None);
    assert_eq!(w.dog.mode, DogMode::Shaken);
    let mut w = World::new(1972, 18.0);
    w.handler.alert = 4;
    assert!(w.until(DogMode::Leap, 12.0));
    w.man.rolling = true;
    while w.dog.mode == DogMode::Leap {
        w.tick(DT, false, None);
    }
    assert_eq!(w.dog.mode, DogMode::Miss);
}

#[test]
fn recall_belongs_to_the_years_after_1969() {
    for (year, back) in [(1954, false), (1968, false), (1972, true)] {
        let mut w = World::new(year, 40.0);
        w.handler.alert = 4;
        assert!(w.until(DogMode::Chase, 4.0));
        for _ in 0..60 {
            w.tick(DT, false, None);
        }
        (w.handler.alert, w.man.seen) = (2, false);
        let home = w.until(DogMode::Sit, 20.0);
        println!("{year}: recalled {}, back at heel {home}, mode {:?}", w.when(|e| *e == DogEvent::Recalled).is_some(), w.dog.mode);
        assert_eq!((w.when(|e| *e == DogEvent::Recalled).is_some(), home), (back, back));
        if back {
            assert!(w.dog.pos.distance(heel_spot(&w.handler)) < 0.4);
        }
    }
}

#[test]
fn a_fallen_handler_brings_it_back_to_his_side() {
    let mut w = World::new(1972, 30.0);
    w.handler.alert = 4;
    assert!(w.until(DogMode::Chase, 4.0));
    w.handler.ok = false;
    assert!(w.until(DogMode::Guard, 10.0));
    assert!(w.dog.pos.distance(w.handler.pos) < 1.3);
    // On the leash the same.
    let mut w = World::new(1954, 30.0);
    w.handler.ok = false;
    assert!(w.until(DogMode::Guard, 1.0));
    w.handler.alert = 4;
    for _ in 0..600 {
        w.tick(DT, false, None);
    }
    assert_eq!(w.dog.mode, DogMode::Guard, "nobody left to open the clip");
}

#[test]
fn hurt_dogs_go_home_and_lie_down_whatever_hits_them() {
    let mut rng = Rng::new(11);
    for k in 0..200 {
        let mut w = World::new(if k % 2 == 0 { 1954 } else { 1972 }, 22.0);
        w.handler.alert = 4;
        let at = rng.range(0.2, 9.0);
        while w.now < at {
            w.tick(DT, false, None);
        }
        // Ten hits in a row change nothing.
        for _ in 0..10 {
            w.tick(DT, false, Some(Hurt::Wound));
        }
        assert_eq!(w.log.iter().filter(|e| e.1 == DogEvent::Yelp).count(), 1);
        assert!(w.until(DogMode::Out, 45.0), "{:?}", w.dog.mode);
        assert!(w.dog.pos.distance(w.handler.pos) < 1.3 && w.dog.pos.y.abs() < 1e-4);
        let hp = w.man.hp;
        for _ in 0..600 {
            w.tick(DT, false, None);
        }
        assert!(w.dog.mode == DogMode::Out && w.man.hp == hp, "out of the fight for good");
    }
}

#[test]
fn a_kicked_dog_limps_home_and_may_come_again() {
    let mut w = World::new(1972, 15.0);
    w.handler.alert = 4;
    assert!(w.until(DogMode::Chase, 4.0));
    w.tick(DT, false, Some(Hurt::Kick { dir: Vec3::Z }));
    assert_eq!(w.dog.mode, DogMode::Yelp);
    assert!(w.until(DogMode::LimpHome, 1.0) && w.until(DogMode::Sit, 30.0));
    let t = w.now;
    assert!(w.until(DogMode::Unclip, 30.0));
    println!("back in the fight after {:.0} s at the handler", w.now - t);
    assert!(w.now - t > 10.0);
    w.tick(DT, false, Some(Hurt::Dart));
    assert_eq!(w.dog.mode, DogMode::Asleep);
}

#[test]
fn it_must_brake_to_turn() {
    // Tightest circle at 8 m/s is 14 m: a man who crosses at right angles gains ground.
    let mut w = World::new(1972, 60.0);
    w.dog.mode = DogMode::Chase;
    w.handler.alert = 4;
    let mut worst = 0.0f32;
    let (mut yaw, mut speed_at_turn) = (w.dog.yaw, 0.0);
    for k in 0..400 {
        if k == 150 {
            w.man.pos = w.dog.pos + Vec3::new(30.0, 0.0, 0.0);
            speed_at_turn = w.dog.vel.length();
        }
        w.tick(DT, false, None);
        let rate = ((w.dog.yaw - yaw + 9.42478).rem_euclid(6.28319) - 3.14159).abs() / DT;
        worst = worst.max(rate * w.dog.vel.with_y(0.0).length());
        yaw = w.dog.yaw;
    }
    println!("sideways {worst:.2} m/s2 at most, speed at the turn {speed_at_turn:.1}");
    assert!(speed_at_turn > 7.5 && worst < GRIP * 1.15);
}

#[test]
fn heel_keeps_the_leash_slack() {
    let mut w = World::new(1972, 80.0);
    w.man.seen = false;
    w.handler.speed = 1.1;
    let mut worst = 0.0f32;
    for k in 0..1800 {
        let t = k as f32 * DT;
        w.handler.yaw = 0.8 * (t * 0.35).sin();
        w.handler.pos += fwd(w.handler.yaw) * 1.1 * DT;
        w.tick(DT, false, None);
        if t > 2.0 {
            worst = worst.max((w.dog.pos - w.handler.pos).with_y(0.0).length());
        }
    }
    println!("never more than {worst:.2} m from the handler's feet");
    assert!(worst < 1.0);
}

#[test]
fn a_searching_handler_is_pulled_the_line_straight() {
    let mut w = World::new(1972, 12.0);
    w.man.seen = false;
    w.handler.alert = 2;
    for _ in 0..240 {
        w.tick(DT, false, None);
    }
    let d = (w.dog.pos - w.handler.pos).with_y(0.0).length();
    println!("{:?}, {d:.2} m from his feet", w.dog.mode);
    assert!(w.dog.mode == DogMode::Strain && (d - STRAIN_M).abs() < 0.15);
    // Calm again: back to heel.
    w.handler.alert = 0;
    for _ in 0..240 {
        w.tick(DT, false, None);
    }
    assert!(w.dog.mode.on_leash() && w.dog.pos.distance(heel_spot(&w.handler)) < 0.5, "{:?}", w.dog.mode);
}

/// Seen on M5: the dog stood at the end of the line, nose away; its searching handler turned round and left, and the line stretched
/// by 66 cm. At 60 and at 20 fps.
#[test]
fn the_line_does_not_stretch_when_he_walks_the_other_way() {
    // A search at a walk, and a man who runs for cover (then the fist is half a metre before his feet).
    for (dt, v) in [(DT, 1.6), (0.05, 1.6), (DT, 3.8), (0.05, 3.8)] {
        let mut w = World::new(1972, 12.0);
        w.man.seen = false;
        w.handler.alert = 2;
        let (mut worst, mut fast) = (0.0f32, 0.0f32);
        for k in 0..(16.0 / dt) as usize {
            let away = (k as f32 * dt / 2.0) as u32 % 2 == 1;
            // Two seconds at rest, two seconds off, each time another way.
            let yaw = std::f32::consts::PI * (1.0 + (k as f32 * dt / 4.0).floor() * 0.7);
            // He turns and gets going like a man, not in one frame.
            let h = &mut w.handler;
            h.speed += ((if away { v } else { 0.0 }) - h.speed).clamp(-8.0 * dt, 8.0 * dt);
            let e = (yaw - h.yaw).sin().atan2((yaw - h.yaw).cos());
            h.yaw += e.clamp(-8.0 * dt, 8.0 * dt);
            h.pos += fwd(h.yaw) * h.speed * dt;
            w.tick(dt, false, None);
            let fist = w.handler.pos + fwd(w.handler.yaw) * 0.5 * (w.handler.speed / 3.5).min(1.0);
            worst = worst.max((w.dog.pos + fwd(w.dog.yaw) * 0.45 - fist).with_y(0.0).length());
            fast = fast.max(w.dog.vel.length());
        }
        println!("{dt:.3} s, {v} m/s: collar at most {worst:.2} m from his fist, {fast:.1} m/s");
        assert!(worst < LINE_M + 0.12 && fast < 8.5, "{worst} {fast}");
    }
}

/// Seen on M5: he backs off to cover while he opens the clip, and until it is open the line was 87 cm too long.
#[test]
fn the_line_holds_while_the_clip_is_opened() {
    let mut w = World::new(1972, 12.0);
    w.handler.alert = 2;
    (0..120).for_each(|_| w.tick(DT, false, None));
    (w.handler.alert, w.handler.yaw) = (4, std::f32::consts::PI);
    let mut worst = 0.0f32;
    while w.when(|e| *e == DogEvent::Clip).is_none() && w.now < 6.0 {
        w.handler.speed = (w.handler.speed + 8.0 * DT).min(3.8);
        w.handler.pos += fwd(w.handler.yaw) * w.handler.speed * DT;
        w.tick(DT, false, None);
        if w.dog.t < CLIP_AT {
            let fist = w.handler.pos + fwd(w.handler.yaw) * 0.5 * (w.handler.speed / 3.5).min(1.0);
            worst = worst.max((w.dog.pos + fwd(w.dog.yaw) * 0.45 - fist).with_y(0.0).length());
        }
    }
    println!("while the clip opens: {worst:.2} m");
    assert!(w.when(|e| *e == DogEvent::Clip).is_some() && worst < LINE_M + 0.12, "{worst}");
}

#[test]
fn a_handler_who_walks_on_never_outruns_the_line() {
    // The man stands to the side, so that the dog wants to turn away from where its handler goes (M5).
    for side in [-14.0, 14.0] {
        let mut w = World::new(1972, 30.0);
        w.handler.speed = 1.5;
        w.man.pos = Vec3::new(side, 0.0, -6.0);
        let mut worst = 0.0f32;
        while w.dog.mode != DogMode::Chase && w.now < 6.0 {
            if w.now > 2.0 {
                w.handler.alert = 4;
            }
            w.handler.pos += Vec3::NEG_Z * 1.5 * DT;
            w.tick(DT, false, None);
            worst = worst.max((w.dog.pos - w.handler.pos).with_y(0.0).length());
        }
        println!("{worst:.2} m apart at most");
        assert!(w.dog.mode == DogMode::Chase && worst < 1.25);
    }
}

#[test]
fn three_bites_then_it_is_called_off_and_stays_at_heel() {
    let mut w = World::new(1972, 18.0);
    w.handler.alert = 4;
    let bites = |w: &World| w.log.iter().filter(|e| matches!(e.1, DogEvent::Bite(_))).count();
    while w.now < 90.0 && w.dog.mode != DogMode::Return {
        w.man.hp = 100.0;
        let shake = w.dog.mode == DogMode::Latched && w.dog.t > 1.0;
        w.tick(DT, shake, None);
    }
    let offs = w.log.iter().filter(|e| e.1 == DogEvent::LetGo { thrown: true }).count();
    assert_eq!((bites(&w), offs), (3, 3), "every bite is held until it is shaken off");
    assert!(w.until(DogMode::Sit, 20.0));
    let home = w.now;
    assert!(w.until(DogMode::Unclip, 60.0));
    println!("sent again after {:.1} s at heel", w.now - home);
    assert!(w.now - home >= HOME_S - 0.1);
}
