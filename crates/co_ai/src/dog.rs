//! Lane DOG (wave 6, E7, ANIM-9 + CRITIC-9 / -17 + MIL-20): what the dog wants and where its body goes.
//!
//! A dog is a clock, not a bullet sponge: one bark and a 1.0 s unclip, a run, a gather, a committed leap. First sign to bite is
//! never under 1.0 s, a side step in the last 0.4 s always wins. It is never killed: hurt = yelp, limp home, lie down.
//! `Dog::step` owns position, speed and facing (the client only lends the walk grid), so all of it is tested here.
use co_core::Vec3;

pub const GATHER_S: f32 = 0.50;
pub const AIR_S: f32 = 0.53;
/// Upward speed of the leap: back on the floor after `AIR_S`.
pub const LEAP_UP: f32 = 9.81 * AIR_S * 0.5;
pub const LEAP_MAX: f32 = 6.4;
pub const RUN: f32 = 8.0;
pub const ACCEL: f32 = 4.5;
pub const BRAKE: f32 = 9.0;
/// Sideways grip: tan(25 deg) g. 14 m radius at 8 m/s.
pub const GRIP: f32 = 4.57;
/// Jaws in front of the withers at the end of the leap.
pub const JAW_REACH: f32 = 0.50;
/// The jaws find the arm within this distance of the body's middle (which stands 0.3 m behind the raised arm).
pub const BITE_R: f32 = 0.55;
/// The leap's direction may still turn this much when the paws leave the floor.
pub const AIM_FIX: f32 = 12.0 * std::f32::consts::PI / 180.0;
pub const BITE_HP: f32 = 8.0;
pub const HOLD_HP_S: f32 = 4.0;
pub const LATCH_HP_MAX: f32 = 25.0;
/// A dog never takes the last of these.
pub const SPARE_HP: f32 = 10.0;
pub const LATCH_S: f32 = 4.0;
/// Shaking off works after this.
pub const SHAKE_AFTER_S: f32 = 0.6;
pub const BETWEEN_LATCHES_S: f32 = 6.0;
/// Bites until it is called off, and seconds at heel before it can be sent again.
pub const BITES_A_RUN: u32 = 3;
pub const HOME_S: f32 = 20.0;
pub const UNCLIP_S: f32 = 1.0;
/// Withers this far from the handler when the dog pulls: the 1.5 m line is straight then.
pub const STRAIN_M: f32 = 1.0;
/// Collar before the withers, and how far the line lets it get from the man's feet (1.5 m of line, his hand 0.35 m over the ring).
const COLLAR: f32 = 0.45;
pub const LINE_M: f32 = 1.42;
/// The line takes up its slack this much faster than he walks.
const DRAG_MS: f32 = 3.5;
/// The clip opens inside the unclip gesture.
pub const CLIP_AT: f32 = 0.7;
/// From this year on a dog can be called back (US doctrine of 1969).
pub const RECALL_YEAR: u32 = 1969;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DogMode {
    // On the leash.
    Heel,
    Sit,
    Rest,
    Alert,
    Strain,
    Unclip,
    // Loose.
    Chase,
    Gather,
    Leap,
    Latched,
    Miss,
    Shaken,
    /// Circles and barks until it may bite again.
    Bay,
    /// Lost him: stands where he was, nose up.
    Search,
    /// Called off: trots back.
    Return,
    /// Beside its fallen handler.
    Guard,
    // Hurt.
    Yelp,
    LimpHome,
    Out,
    Asleep,
}

impl DogMode {
    pub fn on_leash(self) -> bool {
        use DogMode::*;
        matches!(self, Heel | Sit | Rest | Alert | Strain | Unclip)
    }
    /// Counts for "one dog loose" of the threat budget.
    pub fn loose(self) -> bool {
        use DogMode::*;
        matches!(self, Chase | Gather | Leap | Latched | Miss | Shaken | Bay | Search)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hurt {
    /// Bullet, blade, blast: out of the fight for good.
    Wound,
    /// Limps home, can work again later.
    Kick { dir: Vec3 },
    /// Asleep after about 3 s.
    Dart,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handler {
    pub pos: Vec3,
    pub yaw: f32,
    pub speed: f32,
    /// On his feet and in his senses.
    pub ok: bool,
    /// 0 unaware, 1 suspicious, 2 searching, 3 alerted, 4 combat.
    pub alert: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub pos: Vec3,
    pub vel: Vec3,
    pub alive: bool,
    /// The dog or its handler sees him now.
    pub seen: bool,
    /// In a roll: throws the dog off and cannot be bitten.
    pub rolling: bool,
    pub hp: f32,
}

pub struct DogIn<'a> {
    pub handler: Option<Handler>,
    pub target: Option<Target>,
    /// What the nose or the ears point at.
    pub scent: Option<Vec3>,
    /// Next corner on the way to `Dog::goal`, from the client's path.
    pub corner: Option<Vec3>,
    /// The level allows a release now (threat budget, M1's alarm rule).
    pub may_release: bool,
    /// Clear arc and headroom to the target, tested by the client.
    pub clear: bool,
    pub shake_off: bool,
    pub hurt: Option<Hurt>,
    /// CALM setting: holds at bay, never bites.
    pub calm: bool,
    /// The arm between the jaws while latched.
    pub arm: Option<Vec3>,
    /// Slides a step along the walls (`NavGrid::move_body`).
    pub walk: &'a dyn Fn(Vec3, Vec3) -> Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DogEvent {
    Bark,
    Growl,
    Clip,
    /// Two short strides begin: the warning.
    Gather,
    Leap,
    /// Jaws closed; damage.
    Bite(f32),
    /// Damage while hanging on.
    Hold(f32),
    LetGo { thrown: bool },
    Missed,
    Yelp,
    Recalled,
    Shake,
}

#[derive(Clone, Debug)]
pub struct Dog {
    pub mode: DogMode,
    /// Seconds in this mode.
    pub t: f32,
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    /// Where it wants to be, for the client's path.
    pub goal: Vec3,
    pub look: Option<Vec3>,
    pub year: u32,
    pub events: Vec<DogEvent>,
    /// Seconds until the next bite is allowed.
    pub rest: f32,
    /// Leap statistics for telemetry: distance at the gather, closest pass.
    pub leap_from: f32,
    pub miss_m: f32,
    /// Gathers may start again after this (a refused leap does not flicker).
    hold: f32,
    pub latches: u32,
    took: f32,
    lost: f32,
    floor: f32,
    bark: f32,
    aim: Vec3,
    home: Vec3,
    kicked: bool,
    side: f32,
    /// Too close for a run-up: swings out before it comes again.
    wide: bool,
}

pub fn fwd(yaw: f32) -> Vec3 {
    Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
}
pub fn yaw_of(d: Vec3) -> f32 {
    (-d.x).atan2(-d.z)
}
fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

/// Place of the withers at heel: shoulder at the handler's left knee, 0.35 m beside his leg.
pub fn heel_spot(h: &Handler) -> Vec3 {
    let f = fwd(h.yaw);
    let right = Vec3::new(-f.z, 0.0, f.x);
    h.pos - right * 0.48 - f * 0.10
}

impl Dog {
    pub fn new(pos: Vec3, yaw: f32, year: u32) -> Self {
        Self { mode: DogMode::Heel, t: 0.0, pos, vel: Vec3::ZERO, yaw, goal: pos, look: None, year, events: vec![], rest: 0.0, leap_from: 0.0, miss_m: 0.0, hold: 0.0, latches: 0, took: 0.0, lost: 0.0, floor: pos.y, bark: 0.0, aim: Vec3::ZERO, home: pos, kicked: false, side: 1.0, wide: false }
    }

    pub fn recallable(&self) -> bool {
        self.year >= RECALL_YEAR
    }

    fn to(&mut self, m: DogMode) {
        (self.mode, self.t) = (m, 0.0);
    }

    fn say(&mut self, every: f32) {
        if self.bark <= 0.0 {
            self.bark = every;
            self.events.push(DogEvent::Bark);
        }
    }

    /// Run towards a point: speeds up and brakes like 34 kg on four paws, turns only as tight as its grip allows.
    fn run(&mut self, i: &DogIn, to: Vec3, top: f32, face: Option<f32>, dt: f32) {
        let d = (to - self.pos).with_y(0.0);
        let dist = d.length();
        let speed = self.vel.with_y(0.0).length();
        let want_yaw = if dist > 0.05 && (dist > 0.4 || speed > 0.6 || face.is_none()) { yaw_of(d) } else { face.unwrap_or(self.yaw) };
        let err = wrap(want_yaw - self.yaw);
        // Past 25 deg off its line it slows down until it can turn.
        let bend = if err.abs() > 0.45 { (GRIP / (err.abs() * 2.2)).max(0.7) } else { top };
        let stop = (2.0 * 0.6 * BRAKE * (dist - 0.03).max(0.0)).sqrt();
        let want = top.min(bend).min(stop).min(dist / 0.12);
        let v = speed + (want - speed).clamp(-BRAKE * dt, ACCEL * dt);
        let turn = (GRIP / v.max(0.01)).min(if v < 0.4 { 4.5 } else { 6.0 }) * dt;
        self.yaw = wrap(self.yaw + err.clamp(-turn, turn));
        // Close to its place it may side-step.
        let dir = if dist < 0.6 && dist > 1e-3 { d / dist } else { fwd(self.yaw) };
        self.go(i, dir * v, dt);
    }

    fn go(&mut self, i: &DogIn, vel: Vec3, dt: f32) {
        let next = (i.walk)(self.pos, vel * dt);
        let moved = next - self.pos;
        // What the walls take away is gone; steps in height are not speed.
        self.vel = if dt > 0.0 { (moved.with_y(0.0) / dt).clamp_length_max(vel.length()) } else { self.vel };
        self.pos = next;
        self.floor = next.y;
    }

    fn brake(&mut self, i: &DogIn, dt: f32) {
        let v = self.vel.with_y(0.0);
        self.go(i, v * (1.0 - BRAKE * dt / v.length().max(1e-3)).max(0.0), dt);
    }

    fn face(&mut self, p: Vec3, rate: f32, dt: f32) {
        let e = wrap(yaw_of(p - self.pos) - self.yaw);
        self.yaw = wrap(self.yaw + e.clamp(-rate * dt, rate * dt));
    }

    pub fn step(&mut self, i: &DogIn, dt: f32) {
        use DogMode::*;
        self.events.clear();
        self.t += dt;
        for c in [&mut self.rest, &mut self.hold, &mut self.bark] {
            *c = (*c - dt).max(0.0);
        }
        if let Some(h) = i.hurt {
            self.hurt(h);
        }
        let handler = i.handler.filter(|h| h.ok);
        let target = i.target.filter(|t| t.alive);
        self.lost = if target.is_some_and(|t| t.seen) { 0.0 } else { self.lost + dt };
        let near = target.map_or(f32::MAX, |t| (t.pos - self.pos).with_y(0.0).length());

        // The leash means nothing without a man at the other end.
        if self.mode.on_leash() && handler.is_none() {
            self.to(Guard);
        }
        if self.mode.loose() && !matches!(self.mode, Gather | Leap) {
            // The third bite is hung out like the others; after it the handler has had enough.
            let over = target.is_none() || self.lost > 8.0 || (self.latches >= BITES_A_RUN && self.mode != Latched);
            let called = handler.is_some_and(|h| h.alert < 3) && self.lost > 2.0;
            // Before 1969 nobody calls him back: he stays on the man until shaken off or put down.
            if self.recallable() && (over || called || i.handler.is_some_and(|h| !h.ok)) && self.mode != Shaken {
                if self.mode == Latched {
                    self.events.push(DogEvent::LetGo { thrown: false });
                }
                self.events.push(DogEvent::Recalled);
                self.to(Return);
            } else if self.mode != Search && self.mode != Latched && (target.is_none() || self.lost > 5.0) {
                self.to(Search);
            }
        }

        match self.mode {
            Heel | Sit | Rest | Alert | Strain => self.leashed(i, handler, target, dt),
            Unclip => {
                // A handler who walks on while he opens the clip takes the dog along.
                let led = handler.filter(|h| (h.pos - self.pos).with_y(0.0).length() > if h.speed > 0.3 { 0.6 } else { 0.9 });
                self.look = target.map(|t| t.pos + Vec3::Y);
                match (led, target) {
                    (Some(h), _) => self.run(i, heel_spot(&h), h.speed.max(1.0) * 1.6, Some(h.yaw), dt),
                    (None, t) => {
                        self.brake(i, dt);
                        if let Some(t) = t {
                            self.face(t.pos, 4.0, dt);
                        }
                    }
                }
                if let Some(h) = handler.filter(|_| self.t < CLIP_AT) {
                    self.pull(i, &h, dt);
                }
                if self.t >= CLIP_AT && self.t - dt < CLIP_AT {
                    self.events.push(DogEvent::Clip);
                }
                if self.t >= UNCLIP_S {
                    self.latches = 0;
                    self.to(Chase);
                }
            }
            Chase => {
                let Some(t) = target else { return };
                self.look = Some(t.pos + Vec3::Y * 1.1);
                self.goal = t.pos;
                if i.calm || self.rest > 0.0 {
                    if near < 7.0 {
                        self.to(Bay);
                    }
                }
                let off = wrap(yaw_of(t.pos - self.pos) - self.yaw).abs();
                if near < 2.6 || (near < 5.0 && off > 0.6) {
                    self.wide = true;
                } else if near > 6.5 {
                    self.wide = false;
                }
                if self.wide {
                    let out = (self.pos - t.pos).with_y(0.0).normalize_or(fwd(self.yaw));
                    let to = t.pos + (out + fwd(self.yaw) * 0.5).normalize_or(out) * 8.0;
                    let old = self.pos;
                    self.run(i, to, 5.0, None, dt);
                    // Cornered by a wall: comes from where it stands.
                    if self.t > 0.5 && self.pos.distance(old) < 0.3 * dt && near > 3.0 {
                        self.wide = false;
                    }
                    return;
                }
                self.run(i, i.corner.unwrap_or(t.pos), RUN, None, dt);
                let off = wrap(yaw_of(t.pos - self.pos) - self.yaw).abs();
                if self.mode == Chase && self.hold <= 0.0 && i.clear && off < AIM_FIX && self.can_leap(near) {
                    self.leap_from = near;
                    self.events.push(DogEvent::Gather);
                    self.events.push(DogEvent::Growl);
                    self.to(Gather);
                }
            }
            Gather => {
                let Some(t) = target else { return self.to(Search) };
                self.look = Some(t.pos + Vec3::Y * 1.1);
                // It jumps where he will be if he keeps walking; whoever changes his mind after the take-off is missed.
                let there = |s: f32| t.pos + t.vel.with_y(0.0).clamp_length_max(5.0) * s;
                self.face(there(GATHER_S - self.t + AIR_S), 1.2, dt);
                // Two short strides, a quarter of the speed gone.
                let v = self.vel.with_y(0.0).length();
                let v = (v - 4.0 * dt).max(v.min(1.5));
                self.go(i, fwd(self.yaw) * v, dt);
                if self.t >= GATHER_S {
                    if !i.clear {
                        self.hold = 1.0;
                        return self.to(Chase);
                    }
                    let d = (there(AIR_S) - self.pos).with_y(0.0);
                    let e = wrap(yaw_of(d) - self.yaw).clamp(-AIM_FIX, AIM_FIX);
                    self.yaw = wrap(self.yaw + e);
                    let reach = (d.length() - JAW_REACH - 0.25).max(0.2);
                    self.aim = fwd(self.yaw) * (reach / AIR_S).min(LEAP_MAX);
                    self.vel = self.aim + Vec3::Y * LEAP_UP;
                    self.floor = self.pos.y;
                    self.miss_m = f32::MAX;
                    self.events.push(DogEvent::Leap);
                    self.to(Leap);
                }
            }
            Leap => {
                let was = self.pos;
                let flat = (i.walk)(Vec3::new(was.x, self.floor, was.z), self.aim * dt);
                let y = self.floor + LEAP_UP * self.t - 4.905 * self.t * self.t;
                self.pos = Vec3::new(flat.x, y.max(flat.y), flat.z);
                self.vel = self.aim + Vec3::Y * (LEAP_UP - 9.81 * self.t);
                if let Some(t) = target {
                    let jaw = self.pos + fwd(self.yaw) * JAW_REACH;
                    self.miss_m = self.miss_m.min((t.pos - jaw).with_y(0.0).length());
                    // Only at the end of the arc, so that the warning is never shorter than a second.
                    let reach = (t.pos - jaw).with_y(0.0).length() <= BITE_R && (t.pos.y - self.floor).abs() < 0.9;
                    if self.t >= AIR_S - 0.03 && reach && !t.rolling && !i.calm {
                        self.pos.y = self.floor;
                        self.took = BITE_HP.min((t.hp - SPARE_HP).max(0.0));
                        self.latches += 1;
                        self.events.push(DogEvent::Bite(self.took));
                        self.vel = Vec3::ZERO;
                        return self.to(Latched);
                    }
                }
                if self.t >= AIR_S {
                    self.pos = flat;
                    self.vel = self.aim * 0.75;
                    self.events.push(DogEvent::Missed);
                    self.to(Miss);
                }
            }
            Latched => {
                let Some(t) = target else { return self.to(Search) };
                self.look = None;
                if let Some(a) = i.arm {
                    let d = (t.pos - self.pos).with_y(0.0);
                    let e = wrap(yaw_of(d) - self.yaw);
                    self.yaw = wrap(self.yaw + e.clamp(-5.0 * dt, 5.0 * dt));
                    let at = a.with_y(t.pos.y) - fwd(self.yaw) * 0.60;
                    let old = self.pos;
                    self.pos = (i.walk)(old, (at - old).with_y(0.0) * (1.0 - (-dt / 0.05f32).exp()));
                    self.floor = self.pos.y;
                    self.vel = Vec3::ZERO;
                }
                let more = (HOLD_HP_S * dt).min(LATCH_HP_MAX - self.took).min(t.hp - SPARE_HP).max(0.0);
                if more > 0.0 {
                    self.took += more;
                    self.events.push(DogEvent::Hold(more));
                }
                let thrown = (i.shake_off && self.t >= SHAKE_AFTER_S) || t.rolling;
                if thrown || self.t >= LATCH_S {
                    self.rest = BETWEEN_LATCHES_S;
                    self.events.push(DogEvent::LetGo { thrown });
                    self.vel = if thrown { -fwd(self.yaw) * 3.0 } else { Vec3::ZERO };
                    self.to(if thrown { Shaken } else { Bay });
                }
            }
            Miss => {
                // Claws out: 1.5 to 2.5 m, then turns on its hinds.
                self.brake_by(i, 5.0, dt);
                if self.t > 0.55 {
                    if let Some(t) = target {
                        self.face(t.pos, 5.0, dt);
                    }
                }
                if self.t >= 1.0 {
                    self.hold = 0.4;
                    self.to(Chase);
                }
            }
            Shaken => {
                self.brake_by(i, 4.0, dt);
                if self.t >= 0.80 && self.t - dt < 0.80 {
                    self.events.push(DogEvent::Shake);
                }
                if self.t >= 1.60 {
                    self.to(Bay);
                }
            }
            Bay => {
                let Some(t) = target else { return };
                self.look = Some(t.pos + Vec3::Y);
                self.say(0.9);
                // A ring 7 m around him, walked sideways to his gun.
                let out = (self.pos - t.pos).with_y(0.0).normalize_or(-fwd(self.yaw));
                let along = Vec3::new(-out.z, 0.0, out.x) * self.side;
                let to = t.pos + (out + along * 0.55).normalize() * 7.0;
                let old = self.pos;
                self.run(i, to, if near < 5.0 { 4.0 } else { 2.6 }, None, dt);
                if self.pos.distance(old) < 0.3 * dt && self.t > 0.5 {
                    self.side = -self.side;
                }
                if self.rest <= 0.0 && !i.calm {
                    self.to(Chase);
                }
            }
            Search => {
                self.run(i, i.corner.unwrap_or(self.goal), 3.0, None, dt);
                self.look = i.scent;
                self.say(3.0);
                if target.is_some_and(|t| t.seen) {
                    self.to(Chase);
                } else if let (Some(h), true) = (handler, self.lost > 25.0) {
                    // Nobody called, but nobody is there either: he goes and finds his man.
                    let _ = h;
                    self.to(Return);
                }
            }
            Return => {
                let Some(h) = i.handler else { return self.to(Guard) };
                self.look = None;
                self.goal = if h.ok { heel_spot(&h) } else { h.pos };
                if self.t < 0.15 {
                    return self.brake(i, dt);
                }
                let far = (self.goal - self.pos).with_y(0.0).length();
                self.run(i, if far > 1.5 { i.corner.unwrap_or(self.goal) } else { self.goal }, 3.0, Some(h.yaw), dt);
                if !h.ok && far < 1.1 {
                    self.to(Guard);
                } else if h.ok && far < 0.25 {
                    self.latches = 0;
                    self.rest = self.rest.max(HOME_S);
                    self.to(Sit);
                }
            }
            Guard => {
                if let Some(h) = i.handler {
                    self.goal = h.pos;
                    if h.ok && self.t > 1.0 {
                        return self.to(Return);
                    }
                    if (h.pos - self.pos).with_y(0.0).length() > 1.2 {
                        return self.run(i, i.corner.unwrap_or(h.pos), 2.5, None, dt);
                    }
                }
                self.brake(i, dt);
                self.look = target.filter(|_| near < 15.0).map(|t| t.pos + Vec3::Y);
                if near < 15.0 {
                    self.say(1.3);
                }
            }
            Yelp => {
                self.brake_by(i, 4.0, dt);
                if self.t >= if self.kicked { 0.9 } else { 0.5 } {
                    self.to(LimpHome);
                }
            }
            LimpHome => {
                self.look = None;
                self.goal = i.handler.map_or(self.home, |h| heel_spot(&h));
                let far = (self.goal - self.pos).with_y(0.0).length();
                self.run(i, if far > 1.5 { i.corner.unwrap_or(self.goal) } else { self.goal }, 1.5, None, dt);
                if far < 0.5 || self.t > 40.0 {
                    if self.kicked && handler.is_some() {
                        self.kicked = false;
                        self.rest = 12.0;
                        self.to(Sit);
                    } else {
                        self.to(Out);
                    }
                }
            }
            Out | Asleep => {
                self.look = None;
                self.brake(i, dt);
            }
        }
    }

    fn brake_by(&mut self, i: &DogIn, a: f32, dt: f32) {
        let v = self.vel.with_y(0.0);
        self.go(i, v * (1.0 - a * dt / v.length().max(1e-3)).max(0.0), dt);
    }

    /// Would gather plus flight end at his arm? From a full run that is 6.9 m; from a standstill 2 to 4.
    pub fn can_leap(&self, dist: f32) -> bool {
        let v = self.vel.with_y(0.0).length();
        let run_up = (v - 0.25 * 4.0 * GATHER_S * 2.0 * 0.5).max(v.min(1.5)) * GATHER_S;
        let air = (dist - run_up - JAW_REACH - 0.25) / AIR_S;
        (3.0..=LEAP_MAX - 0.4).contains(&air)
    }

    fn leashed(&mut self, i: &DogIn, handler: Option<Handler>, target: Option<Target>, dt: f32) {
        use DogMode::*;
        let Some(h) = handler else { return };
        let spot = heel_spot(&h);
        self.goal = spot;
        let known = target.filter(|t| h.alert >= 3 && (t.seen || self.lost < 3.0));
        // A man at arm's length keeps the clip shut; so does one out of reach.
        let range = known.map(|t| (t.pos - h.pos).with_y(0.0).length()).filter(|d| (3.0..45.0).contains(d));
        if range.is_some() && i.may_release && self.rest <= 0.0 && !matches!(self.mode, Unclip) {
            self.bark = 0.0;
            self.say(0.4);
            return self.to(Unclip);
        }
        let point = i.scent.or(target.filter(|_| h.alert >= 2).map(|t| t.pos));
        self.look = point.map(|p| p + Vec3::Y);
        let far = (spot - self.pos).with_y(0.0).length();
        // A straining dog stands at the end of the line, not at heel.
        let next = if h.speed > 0.15 || (far > 0.5 && !(self.mode == Strain && point.is_some())) {
            Heel
        } else if point.is_some() && h.alert >= 2 {
            Strain
        } else if point.is_some() {
            Alert
        } else if matches!(self.mode, Rest) || (self.mode == Sit && self.t > 14.0) {
            Rest
        } else if self.mode == Sit || self.t > 2.5 || matches!(self.mode, Alert | Strain) && self.t > 1.0 {
            Sit
        } else {
            self.mode
        };
        if next != self.mode {
            if next == Alert {
                self.events.push(DogEvent::Growl);
            }
            self.to(next);
        }
        match self.mode {
            Heel => self.run(i, spot, (h.speed * 1.35 + 0.5).clamp(1.0, 5.5), Some(h.yaw), dt),
            Alert | Strain => {
                if let (Strain, Some(p)) = (self.mode, point) {
                    let to = (p - h.pos).with_y(0.0).normalize_or(fwd(h.yaw));
                    let end = h.pos + to * STRAIN_M.min((p - h.pos).with_y(0.0).length());
                    self.run(i, end, 1.6, Some(yaw_of(to)), dt);
                } else {
                    self.brake(i, dt);
                }
                if let Some(p) = point {
                    // The nose turns first, then the dog; the leash lets it swing 60 deg around the man's knee.
                    if self.t > 0.3 {
                        let e = wrap(yaw_of(p - self.pos) - h.yaw).clamp(-1.6, 1.6);
                        self.face(self.pos + fwd(h.yaw + e), 2.5, dt);
                    }
                }
                if self.mode == Strain {
                    self.say(1.6);
                }
            }
            _ => self.brake(i, dt),
        }
        self.pull(i, &h, dt);
    }

    /// A line does not stretch: he walks off while the dog looks the other way, and it is pulled along.
    fn pull(&mut self, i: &DogIn, h: &Handler, dt: f32) {
        // A running man's fist is well before his feet.
        let fist = h.pos + fwd(h.yaw) * 0.5 * (h.speed / 3.5).clamp(0.0, 1.0);
        let off = (fist - self.pos - fwd(self.yaw) * COLLAR).with_y(0.0);
        let over = off.length() - LINE_M;
        if over > 0.0 {
            let was = self.pos;
            self.pos = (i.walk)(was, off.normalize_or_zero() * over.min((h.speed + DRAG_MS) * dt));
            self.floor = self.pos.y;
            if dt > 0.0 {
                self.vel += (self.pos - was).with_y(0.0) / dt;
            }
        }
    }

    fn hurt(&mut self, h: Hurt) {
        use DogMode::*;
        if matches!(self.mode, Out | Asleep) || (matches!(self.mode, Yelp | LimpHome) && !self.kicked && h != Hurt::Dart) {
            return;
        }
        if self.mode == Latched {
            self.events.push(DogEvent::LetGo { thrown: true });
        }
        self.pos.y = self.floor;
        self.vel.y = 0.0;
        match h {
            Hurt::Dart => return self.to(Asleep),
            Hurt::Wound => self.kicked = false,
            Hurt::Kick { dir } => {
                self.kicked = true;
                self.vel = dir.with_y(0.0).normalize_or_zero() * 3.0;
            }
        }
        self.events.push(DogEvent::Yelp);
        self.to(Yelp);
    }
}
