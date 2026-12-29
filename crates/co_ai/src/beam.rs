//! Wave 8, lane LIGHT. L3: a searchlight. The goal walks a path over the ground, the head follows it (critically damped, limited
//! speed and acceleration), the cone touches body points it has a clear line to, dwell rises and falls, and while it touches the
//! head slows down and turns after the man. It knows only what its own light touches, never the agent's position.
use crate::{visual_transmission, Cone, Occluder};
use co_core::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeamLaw {
    /// How stiffly the head follows its goal, 1/s (1..8).
    pub stiffness: f32,
    /// Fastest turn, rad/s (0.1..1.5).
    pub max_speed: f32,
    /// Hardest start and stop, rad/s^2 (0.1..4).
    pub max_accel: f32,
    /// Seconds in the full light until the operator is sure (0.4..4).
    pub dwell_s: f32,
    /// Time constant of forgetting, s (0.3..5).
    pub forget_s: f32,
    /// Share of the speed lost when he is sure (0..0.9).
    pub slow: f32,
    /// From this dwell on the head turns after what it touches (0..1).
    pub hold_from: f32,
    /// Seconds it rests where it lost him (0..3).
    pub hold_s: f32,
    /// Longest hold, s (1..6): then he has made his report and the light goes back to its round. The way out for a man who cannot run.
    pub hold_max_s: f32,
    /// After a hold it neither turns after anybody nor slows down for so long, s (2..20).
    pub rest_s: f32,
    /// Seconds between two calls while he stays in the light (1..10).
    pub again_s: f32,
    /// Touch under this is no touch (0.01..0.2).
    pub floor: f32,
}

impl Default for BeamLaw {
    fn default() -> Self {
        Self { stiffness: 4.0, max_speed: 0.40, max_accel: 1.0, dwell_s: 1.2, forget_s: 1.0, slow: 0.7, hold_from: 0.35, hold_s: 1.2, hold_max_s: 2.5, rest_s: 9.0, again_s: 4.0, floor: 0.05 }
    }
}

/// Where the lamp stands and what it looks at.
#[derive(Clone, Debug, PartialEq)]
pub struct BeamPath {
    /// Ends of the rail; twice the same point = it stands.
    pub rail: [Vec3; 2],
    /// Seconds from one end of the rail to the other (ignored when it stands).
    pub rail_s: f32,
    /// Ground points and the seconds it hesitates at each. It goes to the last one and comes back.
    pub stops: Vec<(Vec3, f32)>,
    /// Speed of the goal, rad/s as seen from the middle of the rail.
    pub speed: f32,
    /// Seconds into the round at the start.
    pub phase_s: f32,
}

impl BeamPath {
    fn legs(&self) -> impl Iterator<Item = f32> + '_ {
        let mid = (self.rail[0] + self.rail[1]) * 0.5;
        self.stops.windows(2).map(move |w| ((w[0].0 - mid).angle_between(w[1].0 - mid) / self.speed.max(1e-3)).max(0.05))
    }

    /// Seconds of one round, there and back.
    pub fn round_s(&self) -> f32 {
        let n = self.stops.len();
        let inner: f32 = self.stops.iter().take(n.saturating_sub(1)).skip(1).map(|s| 2.0 * s.1).sum();
        let ends = self.stops.first().map_or(0.0, |s| s.1) + if n > 1 { self.stops[n - 1].1 } else { 0.0 };
        (2.0 * self.legs().sum::<f32>() + inner + ends).max(0.1)
    }

    /// Ground point the goal is at, `t` seconds into the round.
    pub fn goal(&self, t: f32) -> Vec3 {
        let n = self.stops.len();
        if n < 2 {
            return self.stops.first().map_or(self.rail[0] - Vec3::Y, |s| s.0);
        }
        let legs: Vec<f32> = self.legs().collect();
        let mut t = t.rem_euclid(self.round_s());
        for k in 0..2 * (n - 1) {
            let (a, b, leg) = if k < n - 1 { (k, k + 1, legs[k]) } else { (2 * (n - 1) - k, 2 * (n - 1) - k - 1, legs[2 * (n - 1) - k - 1]) };
            if t < self.stops[a].1 {
                return self.stops[a].0;
            }
            t -= self.stops[a].1;
            if t < leg {
                return self.stops[a].0.lerp(self.stops[b].0, t / leg);
            }
            t -= leg;
        }
        self.stops[0].0
    }

    /// Lamp on its rail after `t` seconds: eased at both ends.
    pub fn lamp(&self, t: f32) -> Vec3 {
        if self.rail[0].distance_squared(self.rail[1]) < 1e-6 {
            return self.rail[0];
        }
        let u = 0.5 - 0.5 * (std::f32::consts::PI * t / self.rail_s.max(0.5)).cos();
        self.rail[0].lerp(self.rail[1], u)
    }
}

/// (yaw, pitch) of a direction; yaw 0 = -Z, as everywhere.
pub fn angles(dir: Vec3) -> Vec2 {
    let d = dir.normalize_or(Vec3::NEG_Y);
    Vec2::new((-d.x).atan2(-d.z), d.y.clamp(-1.0, 1.0).asin())
}

pub fn direction(a: Vec2) -> Vec3 {
    let (sp, cp) = a.y.sin_cos();
    Vec3::new(-a.x.sin() * cp, sp, -a.x.cos() * cp)
}

fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

/// What the light finds of a body this moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    /// 0..1: cone factor x clear line, weighted over the body points.
    pub amount: f32,
    /// Middle of what it lights.
    pub at: Vec3,
}

/// Behind the lamp, outside the cone, out of range or behind a wall a point counts 0.
pub fn touch<O: Occluder + ?Sized>(lamp: Vec3, cone: &Cone, range: f32, body: &[(Vec3, f32)], occ: &O) -> Touch {
    let (mut sum, mut all, mut at) = (0.0, 0.0, Vec3::ZERO);
    for &(p, w) in body {
        all += w;
        let to = p - lamp;
        if to.dot(cone.dir) <= 0.0 || to.length() >= range {
            continue;
        }
        let k = w * cone.factor(lamp, p);
        if k > 1e-4 {
            let k = k * visual_transmission(occ, p, lamp);
            sum += k;
            at += p * k;
        }
    }
    if sum <= 1e-6 || all <= 0.0 {
        return Touch::default();
    }
    Touch { amount: (sum / all).clamp(0.0, 1.0), at: at / sum }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BeamState {
    /// Seconds into the round / along the rail.
    pub t: f32,
    pub rail_t: f32,
    pub aim: Vec2,
    pub vel: Vec2,
    pub dwell: f32,
    /// He was sure and has not forgotten yet.
    pub sure: bool,
    since_call: f32,
    /// Seconds it has held him; negative = seconds of rest left.
    held: f32,
    /// Last thing the light touched, and how long ago.
    seen: Option<(Vec3, f32)>,
}

impl BeamState {
    pub fn new(path: &BeamPath) -> Self {
        let t = path.phase_s;
        Self { t, rail_t: t, aim: angles(path.goal(t) - path.lamp(t)), ..Default::default() }
    }

    pub fn lamp(&self, path: &BeamPath) -> Vec3 {
        path.lamp(self.rail_t)
    }

    pub fn dir(&self) -> Vec3 {
        direction(self.aim)
    }

    /// It turned after him or waits where it lost him.
    pub fn holds(&self) -> bool {
        self.seen.is_some()
    }

    /// Turn for `dt`. `watched` = the lamp burns and somebody (or its motor) works it; else it stops and forgets.
    /// Some(point) = he is sure now, and again every `again_s` while the man stays in the light.
    pub fn step(&mut self, dt: f32, path: &BeamPath, law: &BeamLaw, touch: Touch, watched: bool) -> Option<Vec3> {
        let dt = dt.clamp(0.0, 0.25);
        if dt == 0.0 {
            return None;
        }
        let on = watched && touch.amount > law.floor;
        if on {
            self.dwell = (self.dwell + touch.amount * dt / law.dwell_s.max(0.05)).min(1.0);
        } else {
            self.dwell *= (-dt / law.forget_s.max(0.05)).exp();
            if self.dwell < 0.01 {
                self.dwell = 0.0;
            }
        }
        self.seen = match self.seen {
            _ if !watched => None,
            _ if on && self.dwell >= law.hold_from => Some((touch.at, 0.0)),
            Some((p, age)) if age + dt < law.hold_s => Some((p, age + dt)),
            _ => None,
        };
        if self.held < 0.0 {
            (self.held, self.seen) = ((self.held + dt).min(0.0), None);
        } else if self.seen.is_some() {
            self.held += dt;
            if self.held >= law.hold_max_s {
                (self.held, self.seen) = (-law.rest_s, None);
            }
        } else {
            self.held = 0.0;
        }
        let pace = if self.held < 0.0 { 1.0 } else { 1.0 - law.slow.clamp(0.0, 0.95) * self.dwell };
        let n = (dt / 0.01).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as usize {
            if watched {
                self.rail_t += h;
                // while it holds him the round waits
                if self.seen.is_none() {
                    self.t += h * pace;
                }
            }
            self.turn(h, path, law, pace, watched);
        }
        self.since_call += dt;
        let call = on && self.dwell >= 1.0 && (!self.sure || self.since_call >= law.again_s);
        if call {
            (self.sure, self.since_call) = (true, 0.0);
        } else if self.dwell < 0.5 {
            self.sure = false;
        }
        call.then_some(touch.at)
    }

    /// Critically damped: `a = w^2 err - 2 w v`. The error is capped at `2 v_max / w`, so the speed never passes `v_max`, and `w` is
    /// capped so that braking never needs more than `max_accel`: no overshoot from the limits.
    fn turn(&mut self, h: f32, path: &BeamPath, law: &BeamLaw, pace: f32, watched: bool) {
        let v_max = (law.max_speed * pace).max(1e-3);
        let a_max = law.max_accel.max(1e-3);
        let w = law.stiffness.clamp(0.1, 20.0).min(a_max / law.max_speed.max(1e-3));
        let mut err = Vec2::ZERO;
        if watched {
            let goal = self.seen.map_or_else(|| path.goal(self.t), |s| s.0);
            let g = angles(goal - self.lamp(path));
            err = Vec2::new(wrap(g.x - self.aim.x), g.y - self.aim.y).clamp_length_max(2.0 * v_max / w);
        }
        let a = (err * w * w - self.vel * 2.0 * w).clamp_length_max(a_max);
        self.vel = (self.vel + a * h).clamp_length_max(law.max_speed);
        self.aim += self.vel * h;
        self.aim = Vec2::new(wrap(self.aim.x), self.aim.y.clamp(-1.55, 1.55));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exposure::{points, ExposureLaw};
    use crate::senses::Stance;
    use crate::SolidList;
    use co_core::{Aabb, MaterialId};
    use co_world::maps::beams8::{beams, BeamDef, LEVELS};

    const DT: f32 = 1.0 / 60.0;

    fn laws() -> [BeamLaw; 3] {
        let d = BeamLaw::default();
        [
            BeamLaw { stiffness: 1.0, max_speed: 0.1, max_accel: 0.1, dwell_s: 0.4, forget_s: 0.3, slow: 0.0, hold_from: 0.0, hold_s: 0.0, hold_max_s: 1.0, rest_s: 2.0, again_s: 1.0, floor: 0.01 },
            d,
            BeamLaw { stiffness: 8.0, max_speed: 1.5, max_accel: 4.0, dwell_s: 4.0, forget_s: 5.0, slow: 0.9, hold_from: 1.0, hold_s: 3.0, hold_max_s: 6.0, rest_s: 20.0, again_s: 10.0, floor: 0.2 },
        ]
    }

    fn yard() -> BeamPath {
        BeamPath { rail: [Vec3::Y * 9.0; 2], rail_s: 0.0, stops: vec![(Vec3::new(-20.0, 0.0, -25.0), 1.0), (Vec3::new(0.0, 0.0, -30.0), 0.5), (Vec3::new(20.0, 0.0, -20.0), 1.0)], speed: 0.2, phase_s: 0.0 }
    }

    fn body(feet: Vec3) -> [(Vec3, f32); 4] {
        let w = ExposureLaw::default().weights;
        let p = points(feet, Stance::Stand);
        std::array::from_fn(|i| (p[i], w[i]))
    }

    fn cone(dir: Vec3) -> Cone {
        Cone { dir, inner: 0.07, outer: 0.12 }
    }

    #[test]
    fn speed_and_acceleration_keep_their_limits_and_the_round_closes() {
        let p = yard();
        assert!(p.goal(0.0).distance(p.goal(p.round_s())) < 1e-3);
        let mut last = p.goal(0.0);
        for i in 0..(p.round_s() / DT) as usize {
            let g = p.goal(i as f32 * DT);
            assert!(g.distance(last) < 0.3, "the goal jumps at {i}");
            last = g;
        }
        for law in laws() {
            for hit in [Touch::default(), Touch { amount: 1.0, at: Vec3::new(5.0, 1.0, 8.0) }] {
                let mut s = BeamState { aim: Vec2::new(3.0, 0.4), ..BeamState::new(&p) };
                for i in 0..3600 {
                    let v0 = s.vel;
                    s.step(DT, &p, &law, if (i / 200) % 2 == 0 { hit } else { Touch::default() }, true);
                    assert!(s.aim.is_finite() && s.vel.length() <= law.max_speed * 1.001, "{law:?} {}", s.vel.length());
                    assert!((s.vel - v0).length() <= law.max_accel * DT * 1.01, "{law:?}");
                    assert!((0.0..=1.0).contains(&s.dwell));
                }
            }
        }
    }

    #[test]
    fn it_arrives_without_overshoot() {
        for law in laws() {
            let p = BeamPath { stops: vec![(Vec3::new(30.0, 0.0, 0.0), 0.0)], ..yard() };
            let want = angles(p.goal(0.0) - p.lamp(0.0));
            let mut s = BeamState { aim: Vec2::new(0.0, want.y), ..BeamState::new(&p) };
            let mut over = 0.0f32;
            for _ in 0..60 * 90 {
                s.step(DT, &p, &law, Touch::default(), true);
                over = over.max(wrap(want.x - s.aim.x));
            }
            assert!(over < 0.01 && (s.aim - want).length() < 0.01, "{law:?}: over {over}, rest {}", (s.aim - want).length());
        }
    }

    #[test]
    fn it_is_blind_behind_beside_and_through_a_wall() {
        let lamp = Vec3::Y * 8.0;
        let at = Vec3::new(0.0, 0.0, -20.0);
        let c = cone((at + Vec3::Y - lamp).normalize());
        let open = SolidList::default();
        assert!(touch(lamp, &c, 100.0, &body(at), &open).amount > 0.8);
        assert_eq!(touch(lamp, &c, 100.0, &body(Vec3::new(0.0, 0.0, 6.0)), &open).amount, 0.0, "behind it");
        assert_eq!(touch(lamp, &c, 100.0, &body(Vec3::ZERO), &open).amount, 0.0, "under it");
        assert_eq!(touch(lamp, &c, 100.0, &body(at + Vec3::X * 6.0), &open).amount, 0.0, "beside the pool");
        assert_eq!(touch(lamp, &c, 15.0, &body(at), &open).amount, 0.0, "out of range");
        let wall = |h: f32| SolidList(vec![(Aabb::from_center_half(at + Vec3::new(0.0, h * 0.5, 1.0), Vec3::new(3.0, h * 0.5, 0.1)), MaterialId::Concrete)]);
        assert_eq!(touch(lamp, &c, 100.0, &body(at), &wall(3.0)).amount, 0.0);
        let half = touch(lamp, &c, 100.0, &body(at), &wall(1.35)).amount;
        assert!(half > 0.1 && half < 0.8, "a low wall hides a part: {half}");
    }

    #[test]
    fn dwell_calls_once_then_again_and_forgets() {
        let (p, law) = (yard(), BeamLaw::default());
        let hit = Touch { amount: 1.0, at: Vec3::new(0.0, 1.0, -30.0) };
        let mut s = BeamState::new(&p);
        let calls: Vec<usize> = (0..360).filter(|_| s.step(DT, &p, &law, hit, true).is_some()).collect();
        assert_eq!(calls.len(), 2, "{calls:?}");
        assert!((calls[0] as f32 * DT - law.dwell_s).abs() < 0.05 && ((calls[1] - calls[0]) as f32 * DT - law.again_s).abs() < 0.05);
        for _ in 0..(5.0 * law.forget_s / DT) as usize {
            assert!(s.step(DT, &p, &law, Touch::default(), true).is_none());
        }
        assert!(s.dwell < 0.01 && !s.sure && !s.holds());
        // half in the light takes longer, a rim under the floor never
        let time = |a| (0..6000).position({ let mut s = BeamState::new(&p); let p = &p; move |_| s.step(DT, p, &law, Touch { amount: a, ..hit }, true).is_some() });
        assert!(time(0.4).unwrap() > 2 * time(1.0).unwrap() && time(0.04).is_none());
    }

    #[test]
    fn nobody_at_the_handle_nothing_turns_and_nobody_is_called() {
        let (p, law) = (yard(), BeamLaw::default());
        let mut s = BeamState::new(&p);
        for _ in 0..600 {
            s.step(DT, &p, &law, Touch::default(), true);
        }
        let hit = Touch { amount: 1.0, at: Vec3::ZERO };
        for _ in 0..120 {
            assert!(s.step(DT, &p, &law, hit, false).is_none());
        }
        let rest = s.aim;
        for _ in 0..600 {
            s.step(DT, &p, &law, hit, false);
        }
        assert!((s.aim - rest).length() < 0.02 && s.dwell == 0.0);
    }

    /// A man who crosses the beam at speed `v`; true = the operator got sure.
    fn crosses(v: f32, stop_in_it: bool) -> bool {
        let law = BeamLaw::default();
        let p = BeamPath { stops: vec![(Vec3::new(0.0, 0.0, -30.0), 0.0)], ..yard() };
        let mut s = BeamState::new(&p);
        let mut x = -12.0f32;
        for _ in 0..60 * 20 {
            x += if stop_in_it && x > 0.0 { 0.0 } else { v * DT };
            let t = touch(s.lamp(&p), &cone(s.dir()), 200.0, &body(Vec3::new(x, 0.0, -30.0)), &SolidList::default());
            if s.step(DT, &p, &law, t, true).is_some() {
                return true;
            }
        }
        false
    }

    /// Sure of him, it turns at 30 % of its speed: the way to run out of it.
    #[test]
    fn it_slows_down_when_it_touches() {
        for law in laws() {
            let p = yard();
            let mut s = BeamState::new(&p);
            let (mut fast, mut calm) = (0.0f32, 0.0f32);
            let law = BeamLaw { hold_max_s: 1e3, ..law };
            let settle = 1.0 / law.stiffness.min(law.max_accel / law.max_speed);
            for i in 0..60 * 40 {
                // he runs round the lamp, always 60 degrees ahead of it
                let ahead = direction(s.aim + Vec2::new(1.05, 0.0)) * 30.0 + p.rail[0];
                s.step(DT, &p, &law, Touch { amount: 1.0, at: ahead }, true);
                let _ = i;
                calm = if s.holds() && s.dwell >= 1.0 { calm + DT } else { 0.0 };
                if calm > 6.0 * settle {
                    fast = fast.max(s.vel.length());
                }
            }
            let cap = law.max_speed * (1.0 - law.slow);
            assert!(fast <= cap * 1.02 && fast > cap * 0.8, "{law:?}: {fast} against {cap}");
        }
    }

    /// What the player notices: whoever stands still is caught, a walker is held, a sprinter gets through.
    #[test]
    fn standing_and_walking_are_caught_sprinting_is_not() {
        assert!(crosses(2.6, true) && crosses(1.5, false) && crosses(2.6, false));
        assert!(!crosses(6.8, false));
    }

    /// Whoever stands still in it is held, called, and let go: the light leaves him within `hold_max_s` and some.
    #[test]
    fn a_hold_ends() {
        let p = BeamPath { speed: 0.16, ..yard() };
        // longest time in the light and the calls, for a man who does not move
        let stay = |law: BeamLaw| {
            let mut s = BeamState::new(&p);
            let me = body(p.goal(0.0));
            let (mut lit, mut longest, mut calls) = (0.0f32, 0.0f32, 0);
            for _ in 0..(p.round_s() * 60.0) as usize {
                let t = touch(s.lamp(&p), &cone(s.dir()), 200.0, &me, &SolidList::default());
                lit = if t.amount > law.floor { lit + DT } else { 0.0 };
                longest = longest.max(lit);
                calls += s.step(DT, &p, &law, t, true).is_some() as u32;
            }
            (longest, calls)
        };
        let d = BeamLaw::default();
        let (longest, calls) = stay(d);
        assert!(longest < d.hold_max_s + 3.0 && calls >= 1, "{longest} s in the light, {calls} calls");
        // the controls: without the limit, or without the rest after it, the light stays on him
        let (no_limit, no_rest) = (stay(BeamLaw { hold_max_s: 1e3, ..d }).0, stay(BeamLaw { rest_s: 0.05, ..d }).0);
        println!("in the light: {longest:.1} s, no limit {no_limit:.1} s, no rest {no_rest:.1} s");
        assert!(no_limit > 2.0 * longest && no_rest > 1.5 * longest, "{longest} {no_limit} {no_rest}");
    }

    fn path(b: &BeamDef) -> BeamPath {
        BeamPath { rail: b.rail, rail_s: b.rail_s, stops: b.stops.clone(), speed: b.speed_deg.to_radians(), phase_s: b.phase_s }
    }

    /// Every metre of the scripted run (the harness route), feet.
    fn route(id: u32) -> Vec<Vec3> {
        let f = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../co_game/scenarios/mission_{id}_run.json"));
        let g = crate::tactics::route_from_scenario(&std::fs::read_to_string(f).unwrap());
        g.windows(2).flat_map(|w| { let n = w[0].distance(w[1]).ceil().max(1.0) as usize; (0..n).map(move |i| w[0].lerp(w[1], i as f32 / n as f32)) }).collect()
    }

    /// The escape: every beam, and all beams of a level together, leave every metre of the scripted run dark for 2.5 s or more in every
    /// round; no metre is lit for longer than 40 % of the time; and the beams do reach ground a man walks on.
    #[test]
    fn every_beam_leaves_a_way_through() {
        let mut faults: Vec<String> = vec![];
        for id in LEVELS {
            let l = co_world::maps::level(id).unwrap();
            let occ = SolidList(l.solids.iter().map(|s| (Aabb::from_center_half(s.center, s.size * 0.5), s.material)).collect());
            let defs = beams(id);
            let mut pts = route(id);
            let scripted = pts.len();
            if pts.is_empty() {
                pts = vec![l.player_spawn, l.end_zone.center().with_y(0.0)];
            }
            // the ground under the paths themselves: this must be reached
            let own = pts.len();
            pts.extend(defs.iter().flat_map(|b| b.stops.iter().map(|s| s.0)));
            let paths: Vec<BeamPath> = defs.iter().map(path).collect();
            let law = BeamLaw::default();
            let mut st: Vec<BeamState> = paths.iter().map(BeamState::new).collect();
            // clear lines hardly change along a rail, but they do: test every one, every tenth of a second
            let round = paths.iter().map(BeamPath::round_s).fold(0.0, f32::max);
            let (dt, n) = (0.1, (3.0 * round / 0.1) as usize);
            let k = defs.len() + 1;
            let mut run = vec![0.0f32; pts.len() * k]; // dark now, s
            let mut best = vec![0.0f32; pts.len() * k]; // longest dark of this round
            let mut worst = vec![f32::MAX; pts.len() * k];
            let mut lit = vec![0.0f32; pts.len() * k];
            for i in 0..n {
                let mut any = vec![false; pts.len()];
                for (j, (s, p)) in st.iter_mut().zip(&paths).enumerate() {
                    s.step(dt, p, &law, Touch::default(), true);
                    let c = defs[j].cone(s.dir());
                    let cone = Cone { dir: c.0, inner: c.1, outer: c.2 };
                    for (q, feet) in pts.iter().enumerate() {
                        let hit = touch(s.lamp(p), &cone, defs[j].range, &body(*feet), &occ).amount > law.floor;
                        any[q] |= hit;
                        tally(&mut run, &mut best, &mut lit, q * k + j, hit, dt);
                    }
                }
                for (q, hit) in any.iter().enumerate() {
                    tally(&mut run, &mut best, &mut lit, q * k + k - 1, *hit, dt);
                }
                if (i + 1) % (n / 3) == 0 {
                    for q in 0..best.len() {
                        worst[q] = worst[q].min(best[q]);
                        best[q] = 0.0;
                    }
                }
            }
            for j in 0..k {
                let name = if j < defs.len() { format!("beam {j}") } else { "all".into() };
                let on: Vec<f32> = (0..own).map(|q| lit[q * k + j] / (n as f32 * dt)).collect();
                let touched = on.iter().filter(|x| **x > 0.0).count();
                let dark = (0..own).map(|q| worst[q * k + j]).fold(f32::MAX, f32::min);
                let most = on.iter().copied().fold(0.0, f32::max);
                println!("M{id} {name}: round {:.1} s, {touched} of {scripted} route metres touched, most lit {:.0} %, shortest dark window {dark:.1} s", if j < defs.len() { paths[j].round_s() } else { round }, most * 100.0);
                if dark < 2.5 || most > 0.4 {
                    faults.push(format!("M{id} {name}: dark {dark} s, lit {most}"));
                }
                if j < defs.len() {
                    let first = own + defs[..j].iter().map(|b| b.stops.len()).sum::<usize>();
                    let missed: Vec<Vec3> = (first..first + defs[j].stops.len()).filter(|q| lit[q * k + j] == 0.0).map(|q| pts[q]).collect();
                    if !missed.is_empty() {
                        let hit = missed.iter().map(|p| occ.first_hit(&co_core::Ray { origin: paths[j].lamp(0.0), dir: (*p + Vec3::Y - paths[j].lamp(0.0)).normalize() }, 90.0).map(|h| (h.0, paths[j].lamp(0.0) + (*p + Vec3::Y - paths[j].lamp(0.0)).normalize() * h.1.t_enter)));
                        faults.push(format!("M{id} {name} never reaches {missed:?}, stopped by {:?}", hit.collect::<Vec<_>>()));
                    }
                }
            }
        }
        assert!(faults.is_empty(), "{faults:#?}");
    }

    /// The scripted run with the light that HOLDS, walked blindly (he never waits) at his real gait, from 16 moments of the round:
    /// no light keeps him for longer than 7 s, and from half of the moments or more he gets by without a call.
    #[test]
    fn the_scripted_run_gets_by_even_when_it_holds() {
        let mut faults: Vec<String> = vec![];
        for id in LEVELS {
            let l = co_world::maps::level(id).unwrap();
            let occ = SolidList(l.solids.iter().map(|s| (Aabb::from_center_half(s.center, s.size * 0.5), s.material)).collect());
            let f = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../co_game/scenarios/mission_{id}_run.json"));
            let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
            let is = |k: &serde_json::Value, n: &str| k[n].as_bool().unwrap_or(false);
            let legs: Vec<(Vec3, f32)> = j["keys"].as_array().unwrap().iter().filter(|k| k.get("goto").is_some()).map(|k| {
                let g = &k["goto"];
                (Vec3::from_array([0, 1, 2].map(|i| g[i].as_f64().unwrap() as f32)), if is(k, "sprint") { 6.8 } else if is(k, "sneak") { 1.5 } else { 2.6 })
            }).collect();
            if legs.is_empty() {
                continue;
            }
            // his feet every tenth of a second
            let mut walk = vec![];
            for w in legs.windows(2) {
                let n = (w[0].0.distance(w[1].0) / w[1].1 / 0.1).ceil().max(1.0) as usize;
                walk.extend((0..n).map(|i| w[0].0.lerp(w[1].0, i as f32 / n as f32)));
            }
            let law = BeamLaw::default();
            for (j, d) in beams(id).iter().enumerate() {
                let (mut longest, mut quiet, mut calls) = (0.0f32, 0, 0);
                for phase in 0..16 {
                    let p = BeamPath { phase_s: path(d).round_s() * phase as f32 / 16.0, ..path(d) };
                    let (mut s, mut lit, mut mine) = (BeamState::new(&p), 0.0f32, 0);
                    for feet in &walk {
                        let c = d.cone(s.dir());
                        let t = touch(s.lamp(&p), &Cone { dir: c.0, inner: c.1, outer: c.2 }, d.range, &body(*feet), &occ);
                        lit = if t.amount > law.floor { lit + 0.1 } else { 0.0 };
                        longest = longest.max(lit);
                        mine += s.step(0.1, &p, &law, t, true).is_some() as u32;
                    }
                    calls += mine;
                    quiet += (mine == 0) as u32;
                }
                println!("M{id} beam {j}: walked blindly from 16 moments: {quiet} without a call, {:.1} calls a run, longest {longest:.1} s in the light", calls as f32 / 16.0);
                if longest > 7.0 || quiet < 8 {
                    faults.push(format!("M{id} beam {j}: {quiet} of 16 quiet, {longest:.1} s"));
                }
            }
        }
        assert!(faults.is_empty(), "{faults:#?}");
    }

    fn tally(run: &mut [f32], best: &mut [f32], lit: &mut [f32], i: usize, hit: bool, dt: f32) {
        if hit {
            run[i] = 0.0;
            lit[i] += dt;
        } else {
            run[i] += dt;
            best[i] = best[i].max(run[i]);
        }
    }

    /// M11: the two on rails never look at the same half of the pit, and never stand at the same end.
    #[test]
    fn the_two_on_rails_are_never_blind_together() {
        let defs = beams(11);
        let p: Vec<BeamPath> = defs.iter().map(path).collect();
        let mut s: Vec<BeamState> = p.iter().map(BeamState::new).collect();
        for i in 0..60 * 120 {
            for k in 0..2 {
                s[k].step(DT, &p[k], &BeamLaw::default(), Touch::default(), true);
            }
            let (a, b) = (s[0].lamp(&p[0]), s[1].lamp(&p[1]));
            // each stands in front of the other, never in its blind back
            assert!((b - a).dot(s[0].dir()) > 0.0 && (a - b).dot(s[1].dir()) > 0.0, "at {} s", i as f32 * DT);
        }
    }
}
