//! Wave 8 A2: what the arms do while he runs, by the thing in his hands. Pure; `locomotion::step` places the result.
//!
//! Sign: `s` = +1 means the LEFT arm is forward (and the right leg with it), -1 the right arm.
use crate::locomotion::GripInput;
use crate::skeleton::Skeleton;
use glam::Vec3;
use std::f32::consts::TAU;

/// How this weapon travels at a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Carry {
    /// Rifle, shotgun, sniper: across the chest in both hands.
    Port,
    /// Compact SMG, short carbine: both hands, muzzle low and outboard (at port the chest would hide it from the camera).
    LowTwo,
    /// Handgun: right hand low beside the thigh, left arm pumps.
    OneLow,
    /// Over [`CarryLaw::heavy_kg`]: at the hip in both hands, trunk back.
    Heavy,
    /// Knife or nothing: both arms pump.
    Free,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarryLaw {
    /// Pace (speed / his own top run speed with this load; a brisk walk is 0.565) where the run carry begins. 0.56..0.7
    pub from_pace: f32,
    /// Width of that change, same unit. 0.1..0.3. A loaded man runs at 3 m/s: a limit in m/s would leave him half way.
    pub over_pace: f32,
    /// Swing of the upper arm at walk, run, sprint, deg each way. 5..25, 20..40, 35..55
    pub swing_deg: [f32; 3],
    /// Elbow at walk, run, sprint, deg. 10..30, 70..95, 80..100
    pub elbow_deg: [f32; 3],
    /// Chest turn against the hips at walk, run, sprint, deg each way. 1..5, 4..10, 8..16
    pub girdle_deg: [f32; 3],
    /// Share of that chest turn left with a gun in both hands. 0.2..0.8
    pub gun_girdle: f32,
    /// Weight that makes a gun heavy, kg. 5..9
    pub heavy_kg: f32,
    /// Trunk back with a heavy gun at a run, rad. 0.1..0.4
    pub heavy_lean: f32,
    /// Speed lost with a 13 kg gun at a run, share. 0..0.3
    pub heavy_slow: f32,
    /// Handgun: palm outside the hip joint, m (x scale). 0.12..0.24
    pub low_out_m: f32,
    /// Seconds from the walking to the running carry and back. 0.25..0.6
    pub ease_s: f32,
    /// Seconds to pass from one carry to another. 0.15..0.5
    pub change_s: f32,
    /// All amplitudes together. 0..1.3
    pub k_swing: f32,
}

impl Default for CarryLaw {
    fn default() -> Self {
        Self { from_pace: 0.58, over_pace: 0.17, swing_deg: [16.0, 32.0, 48.0], elbow_deg: [20.0, 82.0, 92.0], girdle_deg: [3.0, 7.0, 12.0], gun_girdle: 0.55, heavy_kg: 6.0, heavy_lean: 0.26, heavy_slow: 0.18, low_out_m: 0.17, ease_s: 0.46, change_s: 0.28, k_swing: 1.0 }
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Walk 0.5, run 1.25, sprint 2.1 (speed over sqrt(g leg)); zero when he stands.
fn by_speed(t: [f32; 3], vn: f32) -> f32 {
    if vn < 0.5 {
        t[0] * (vn / 0.5).max(0.0)
    } else if vn < 1.25 {
        t[0] + (t[1] - t[0]) * smooth((vn - 0.5) / 0.75)
    } else {
        t[1] + (t[2] - t[1]) * smooth((vn - 1.25) / 0.85)
    }
}

impl CarryLaw {
    pub fn kind(&self, grip: Option<&GripInput>, kg: f32, free: bool) -> Carry {
        match grip {
            _ if free => Carry::Free,
            None => Carry::Free,
            Some(g) if g.length_m <= 0.0 => Carry::Free,
            Some(g) if !g.long_gun() => Carry::OneLow,
            Some(_) if kg >= self.heavy_kg => Carry::Heavy,
            Some(g) if g.short_long_gun() => Carry::LowTwo,
            Some(_) => Carry::Port,
        }
    }

    /// 0..1: how much of the run carry applies at this pace (linear: the reader smooths it).
    pub fn run01(&self, pace: f32) -> f32 {
        ((pace - self.from_pace) / self.over_pace.max(1e-3)).clamp(0.0, 1.0)
    }

    /// Speed factor of a man who runs with a gun of `kg`.
    pub fn slow(&self, kg: f32) -> f32 {
        if kg < self.heavy_kg {
            return 1.0;
        }
        1.0 - self.heavy_slow * (0.4 + 0.6 * ((kg - self.heavy_kg) / (13.0 - self.heavy_kg).max(1.0)).clamp(0.0, 1.0))
    }

    /// Where the left arm is in its swing, from the gait clock. Measured on the posed legs: the left knee and foot are foremost
    /// at 0.01 of the cycle at a walk (duty 0.62), at -0.17 at a run (0.37), at -0.21 at a sprint (0.29).
    pub fn arm_phase(phase: f32, duty: f32) -> f32 {
        -((phase - (duty - 0.606) * 0.7) * TAU).cos()
    }

    /// Chest turn, rad, + = left, for swing `s`: the shoulder goes with its arm.
    pub fn girdle(&self, kind: Carry, vn: f32) -> f32 {
        let k = match kind {
            Carry::Free => 1.0,
            Carry::OneLow => 0.85,
            Carry::Port | Carry::LowTwo => self.gun_girdle,
            Carry::Heavy => self.gun_girdle * 0.6,
        };
        by_speed(self.girdle_deg, vn).to_radians() * k * self.k_swing
    }

    /// A pumping arm: (palm, hand direction, elbow pole), in the chest frame `(right, up, forward)` = `c`. `side` -1 left,
    /// +1 right; `s` = +1 this arm is forward.
    pub fn pump(&self, sk: &Skeleton, sh: Vec3, c: [Vec3; 3], side: f32, s: f32, vn: f32) -> (Vec3, Vec3, Vec3) {
        let [r, u, f] = c;
        let a = (-7.0 * smooth(vn) + by_speed(self.swing_deg, vn) * self.k_swing * s).to_radians();
        // The elbow closes a little on the way forward and opens on the way back.
        let e = (by_speed(self.elbow_deg, vn.max(0.35)) * (1.0 + 0.12 * s)).to_radians();
        let run = smooth((vn - 0.5) / 0.75);
        let dir = |x: f32| f * x.sin() - u * x.cos();
        // The upper arm hangs a little out; the forearm comes in toward the middle when it is in front.
        let up = (dir(a) + r * side * (0.12 + 0.08 * run)).normalize();
        let fo = (dir(a + e) - r * side * (0.05 + 0.20 * run * (0.5 + 0.5 * s))).normalize();
        let elbow = sh + up * sk.upper_arm;
        let wrist = elbow + fo * sk.forearm;
        let pole = elbow - (sh + wrist) * 0.5;
        (wrist + fo * crate::locomotion::PALM_AT * sk.hand, fo, pole.normalize_or(-f))
    }
}

/// What the carry remembers between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CarryState {
    /// Speed over sqrt(g leg), eased.
    pub vn: f32,
    /// 0..1 run carry, eased.
    pub run: f32,
    /// Arm swing now (+1 = left arm forward), never faster than an arm.
    pub s: f32,
    /// Chest swing amplitude now, rad.
    pub gird: f32,
    /// 0..1 heavy lean now.
    pub heavy: f32,
    /// 0..1: the hands are wanted elsewhere (reload, pick-up).
    pub busy: f32,
    pub kind: Option<Carry>,
    /// Chest yaw a long gun asks for, rad, and the support shoulder's way (forward, in), m: they belong to the weapon as well.
    pub blade: f32,
    pub glide_l: [f32; 2],
    /// Hands as drawn last frame (palm from the neck, hand direction, elbow side) in the chest frame, and what is left of the
    /// last change.
    last: [Hand; 2],
    off: [Hand; 2],
    t: f32,
    /// Side of each elbow last frame (right, left), chest frame.
    elbow: [Option<Vec3>; 2],
}

/// Palm, hand direction, elbow side.
pub type Hand = (Vec3, Vec3, Vec3);

/// Fastest turn of an elbow about the line from shoulder to hand, rad/s: half a circle in 0.35 s.
const ELBOW_RATE: f32 = 9.0;

/// Fastest change of the swing, 1/s: a full pump in 0.1 s, more than any gait asks.
const SWING_RATE: f32 = 20.0;

impl CarryState {
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, law: &CarryLaw, kind: Carry, vn: f32, pace: f32, swing: f32, grounded: bool, busy: bool, dt: f32) {
        let k = |r: f32| 1.0 - (-r * dt).exp();
        if grounded {
            self.vn += (vn - self.vn) * k(9.0);
            self.run += (law.run01(pace) - self.run).clamp(-dt / law.ease_s, dt / law.ease_s);
            // He stops: the arms come to rest, they are not stopped.
            let rate = if swing == 0.0 { 5.0 } else { SWING_RATE };
            self.s += (swing - self.s).clamp(-rate * dt, rate * dt);
            self.gird += (law.girdle(kind, vn) - self.gird) * k(9.0);
        }
        self.heavy += ((kind == Carry::Heavy) as u8 as f32 - self.heavy) * k(6.0);
        self.busy += (busy as u8 as f32 - self.busy) * k(12.0);
    }

    /// Side of elbow `k` for a hand at `v` from its shoulder (chest frame). An elbow turns about the line from shoulder to hand
    /// at `ELBOW_RATE` at most: a hand that passes close to the shoulder (a gun from the back) does not whip it round.
    pub fn swivel(&mut self, k: usize, v: Vec3, pole: Vec3, dt: f32) -> Vec3 {
        let d = v.normalize_or(Vec3::NEG_Y);
        let flat = |p: Vec3| (p - d * p.dot(d)).normalize_or_zero();
        let want = flat(pole);
        let was = self.elbow[k].map_or(Vec3::ZERO, flat);
        let out = if want == Vec3::ZERO {
            if was == Vec3::ZERO { pole } else { was }
        } else if was == Vec3::ZERO {
            want
        } else {
            let a = was.cross(want).dot(d).atan2(was.dot(want));
            glam::Quat::from_axis_angle(d, a.clamp(-ELBOW_RATE * dt, ELBOW_RATE * dt)) * was
        };
        self.elbow[k] = Some(out);
        out
    }

    /// What the weapon asks of the chest, eased. The first time he takes it as it is.
    pub fn chest(&mut self, blade: f32, dt: f32) -> f32 {
        self.blade = if self.kind.is_none() { blade } else { self.blade + (blade - self.blade) * (1.0 - (-9.0 * dt).exp()) };
        self.blade
    }

    pub fn support(&mut self, to: [f32; 2], dt: f32) -> [f32; 2] {
        let k = if self.kind.is_none() { 1.0 } else { 1.0 - (-9.0 * dt).exp() };
        self.glide_l = std::array::from_fn(|i| self.glide_l[i] + (to[i] - self.glide_l[i]) * k);
        self.glide_l
    }

    /// Another weapon in the hands: the drawn hands glide to their new place instead of jumping. `hands` = (palm from the neck,
    /// direction, elbow side) in the chest frame; returns what to draw.
    pub fn glide(&mut self, law: &CarryLaw, kind: Carry, hands: [Hand; 2], dt: f32) -> [Hand; 2] {
        let hands = hands.map(|h| (h.0, h.1, h.2.normalize_or(Vec3::NEG_Y)));
        if self.kind != Some(kind) {
            if self.kind.is_some() {
                for i in 0..2 {
                    self.off[i] = (self.last[i].0 - hands[i].0, self.last[i].1 - hands[i].1, self.last[i].2 - hands[i].2);
                }
                self.t = law.change_s;
            }
            self.kind = Some(kind);
        }
        self.t = (self.t - dt).max(0.0);
        let w = smooth(self.t / law.change_s.max(1e-3));
        let out = std::array::from_fn(|i| {
            let (p, d, e) = hands[i];
            (p + self.off[i].0 * w, (d + self.off[i].1 * w).normalize_or(d), (e + self.off[i].2 * w).normalize_or(e))
        });
        self.last = out;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laws() -> [CarryLaw; 3] {
        let d = CarryLaw::default();
        [
            CarryLaw { from_pace: 0.56, over_pace: 0.1, swing_deg: [5.0, 20.0, 35.0], elbow_deg: [10.0, 70.0, 80.0], girdle_deg: [1.0, 4.0, 8.0], gun_girdle: 0.2, heavy_kg: 5.0, heavy_lean: 0.1, heavy_slow: 0.0, low_out_m: 0.12, ease_s: 0.25, change_s: 0.15, k_swing: 0.0 },
            d,
            CarryLaw { from_pace: 0.7, over_pace: 0.3, swing_deg: [25.0, 40.0, 55.0], elbow_deg: [30.0, 95.0, 100.0], girdle_deg: [5.0, 10.0, 16.0], gun_girdle: 0.8, heavy_kg: 9.0, heavy_lean: 0.4, heavy_slow: 0.3, low_out_m: 0.24, ease_s: 0.60, change_s: 0.5, k_swing: 1.3 },
        ]
    }

    #[test]
    fn every_law_gives_a_human_arm_at_every_speed() {
        let sk = Skeleton::new(&co_body::Proportions::default());
        let sh = Vec3::new(-0.2, 1.4, 0.0);
        for (n, law) in laws().iter().enumerate() {
            for i in 0..=30 {
                let vn = i as f32 * 0.1;
                assert!((0.0..=1.0).contains(&law.run01(vn)));
                for j in -10..=10 {
                    let s = j as f32 * 0.1;
                    let (palm, d, _) = law.pump(&sk, sh, [Vec3::X, Vec3::Y, Vec3::NEG_Z], -1.0, s, vn);
                    let w = palm - d * crate::locomotion::PALM_AT * sk.hand;
                    let (a, b, c) = (sk.upper_arm, sk.forearm, (w - sh).length());
                    let elbow = 180.0 - ((a * a + b * b - c * c) / (2.0 * a * b)).clamp(-1.0, 1.0).acos().to_degrees();
                    assert!(palm.is_finite() && (d.length() - 1.0).abs() < 1e-4 && elbow < 140.0, "law {n} vn {vn} s {s}: elbow {elbow}");
                }
                for kg in [0.0, 5.0, 9.0, 13.0, 40.0] {
                    assert!((0.7..=1.0).contains(&law.slow(kg)));
                }
            }
        }
    }

    #[test]
    fn a_loaded_man_runs_too_and_a_walk_is_no_run() {
        for mass in [0.0, 8.0, 20.0, 35.0, 50.0] {
            let p = crate::MotionParams::new(&co_body::Proportions::default(), mass, 0.3);
            let l = CarryLaw::default();
            assert!(l.run01(p.top_walk / p.top_run) < 0.01, "{mass} kg");
            // The heaviest gun slows him below his top run speed and he still runs.
            assert!(l.run01(l.slow(13.0)) == 1.0 && l.run01(1.0) == 1.0);
        }
    }

    #[test]
    fn the_swing_grows_with_speed_and_never_shrinks() {
        let law = CarryLaw::default();
        let sk = Skeleton::new(&co_body::Proportions::default());
        let travel = |vn: f32| {
            let at = |s: f32| law.pump(&sk, Vec3::ZERO, [Vec3::X, Vec3::Y, Vec3::NEG_Z], 1.0, s, vn).0;
            at(1.0).distance(at(-1.0))
        };
        let mut last = (0.0, 0.0);
        for i in 1..=22 {
            let vn = i as f32 * 0.1;
            let now = (travel(vn), law.girdle(Carry::Free, vn));
            assert!(now.0 >= last.0 - 1e-3 && now.1 >= last.1 - 1e-5, "at {vn}: {now:?} after {last:?}");
            last = now;
        }
        println!("hand travel walk {:.2} run {:.2} sprint {:.2} m", travel(0.5), travel(1.25), travel(2.1));
        assert!(travel(2.1) > 1.4 * travel(0.5));
    }

    #[test]
    fn weapons_choose_their_carry() {
        let g = |len: f32, grip: f32, fore: f32| GripInput { held: true, two_handed: true, length_m: len, grip_from_butt: grip, foregrip_from_butt: fore };
        let l = CarryLaw::default();
        assert_eq!(l.kind(Some(&g(0.95, 0.27, 0.55)), 3.9, false), Carry::Port);
        assert_eq!(l.kind(Some(&g(1.45, 0.35, 0.70)), 13.0, false), Carry::Heavy);
        assert_eq!(l.kind(Some(&g(0.55, 0.22, 0.42)), 2.6, false), Carry::LowTwo);
        assert_eq!(l.kind(Some(&g(0.20, 0.05, 0.05)), 0.9, false), Carry::OneLow);
        assert_eq!(l.kind(Some(&g(0.95, 0.27, 0.55)), 3.9, true), Carry::Free);
        assert_eq!(l.kind(None, 0.0, false), Carry::Free);
    }

    #[test]
    fn a_new_weapon_never_makes_the_hands_jump() {
        let law = CarryLaw::default();
        let mut st = CarryState::default();
        let a = [(Vec3::new(0.1, -0.2, 0.3), Vec3::Z, Vec3::NEG_Y), (Vec3::new(-0.1, -0.1, 0.5), Vec3::X, Vec3::NEG_Y)];
        let b = [(Vec3::new(0.3, -0.6, 0.0), Vec3::NEG_Y, Vec3::Z), (Vec3::new(-0.3, -0.4, -0.2), Vec3::NEG_Y, Vec3::Z)];
        let dt = 1.0 / 60.0;
        let mut was = st.glide(&law, Carry::Port, a, dt);
        assert_eq!(was, a);
        for _ in 0..30 {
            let now = st.glide(&law, Carry::OneLow, b, dt);
            for i in 0..2 {
                assert!(now[i].0.distance(was[i].0) < 0.10, "{:.3} m in one frame", now[i].0.distance(was[i].0));
            }
            was = now;
        }
        assert!(was[0].0.distance(b[0].0) < 1e-4);
    }
}
