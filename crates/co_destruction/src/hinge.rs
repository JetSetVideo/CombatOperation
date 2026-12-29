//! Wave 8, lane SWITCH. S2: a door leaf as a damped hinge, with the noise it makes.
//!
//! `a'' = (torque - c a') / I` between a shut and an open stop. Written per unit of inertia, the free motion is
//! `v' = (goal - v) * damp`: a hand pulls the leaf towards a hand speed, a kick gives it a speed at once. Both steps are
//! the exact solution of that line, so any time step gives the same door (a frame of 5 ms or one of 250 ms).

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HingeLaw {
    /// Fully open, radians. 1.0..=2.4 (57 to 137 deg). Default 100 deg.
    pub max_rad: f32,
    /// Damping / inertia, 1/s. 1.0..=5.0.
    pub damp: f32,
    /// Coefficient on the damping. 0.5..=2.0, ships at 1.
    pub k_c: f32,
    /// Hinge speed of a quiet hand, rad/s. 0.4..=1.2.
    pub quiet_rad_s: f32,
    /// Hinge speed of a hurried hand (`force` 0.5), rad/s. 2.0..=4.0.
    pub brisk_rad_s: f32,
    /// Hinge speed right after a kick, rad/s. 8.0..=16.0.
    pub kick_rad_s: f32,
    /// Share of the speed given back by the open stop. 0.0..=0.35.
    pub bounce: f32,
    /// Loudness of a leaf that barely moves (gunshot = 1). 0.0..=0.1.
    pub noise_min: f32,
    /// Loudness added at kick speed. 0.2..=0.8.
    pub noise_gain: f32,
}

impl Default for HingeLaw {
    fn default() -> Self {
        Self { max_rad: 100f32.to_radians(), damp: 3.5, k_c: 1.0, quiet_rad_s: 0.8, brisk_rad_s: 2.6, kick_rad_s: 11.0, bounce: 0.25, noise_min: 0.04, noise_gain: 0.5 }
    }
}

/// What the leaf did in one step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HingeStep {
    /// It met a stop at this speed, rad/s (0 = it did not).
    pub hit_rad_s: f32,
    /// The latch closed in this step.
    pub shut: bool,
}

/// State of one leaf. `rad` 0 = shut.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hinge {
    pub rad: f32,
    /// rad/s, + = opening.
    pub vel: f32,
    /// A hand on it: where to and how fast (always > 0). None = it swings freely.
    pub hand: Option<(f32, f32)>,
}

impl HingeLaw {
    /// Loudness of a leaf at this hinge speed, gunshot = 1.
    pub fn noise(&self, rad_s: f32) -> f32 {
        let k = (rad_s / self.kick_rad_s.max(0.1)).abs().min(1.5);
        (self.noise_min + self.noise_gain * k * k).clamp(0.0, 1.0)
    }

    /// Hand speed for a push of `force` 0 (quiet) .. below `KICK` (hurried).
    pub fn hand_speed(&self, force: f32) -> f32 {
        self.quiet_rad_s + (self.brisk_rad_s - self.quiet_rad_s) * (force / 0.5).clamp(0.0, 1.0)
    }
}

/// From this force on a push is a blow: speed at once, nobody holds the leaf.
pub const KICK: f32 = 0.7;

impl Hinge {
    pub fn at(open01: f32, law: &HingeLaw) -> Self {
        Self { rad: open01.clamp(0.0, 1.0) * law.max_rad, ..Default::default() }
    }

    pub fn open01(&self, law: &HingeLaw) -> f32 {
        (self.rad / law.max_rad).clamp(0.0, 1.0)
    }

    pub fn resting(&self) -> bool {
        self.hand.is_none() && self.vel == 0.0
    }

    /// Push towards open or shut.
    pub fn push(&mut self, open: bool, force: f32, law: &HingeLaw) {
        let force = if force.is_finite() { force.clamp(0.0, 1.0) } else { 0.0 };
        if force >= KICK {
            self.hand = None;
            self.vel = law.kick_rad_s * force * if open { 1.0 } else { -1.0 };
        } else {
            self.hand = Some((if open { law.max_rad } else { 0.0 }, law.hand_speed(force)));
        }
    }

    pub fn step(&mut self, dt: f32, law: &HingeLaw) -> HingeStep {
        let mut out = HingeStep::default();
        if self.resting() || dt.is_nan() || dt <= 0.0 {
            return out;
        }
        let dt = dt.min(5.0);
        // A hand is stiffer than air and hinge: it reaches its speed in about a tenth of a second.
        let (goal, c) = match self.hand {
            Some((to, v)) => (if to >= self.rad { v } else { -v }, 12.0),
            None => (0.0, (law.damp * law.k_c).max(0.1)),
        };
        let e = (-c * dt).exp();
        let v0 = self.vel;
        self.vel = goal + (v0 - goal) * e;
        let mut rad = self.rad + goal * dt + (v0 - goal) * (1.0 - e) / c;
        if let Some((to, _)) = self.hand {
            if (to - self.rad) * (to - rad) <= 0.0 {
                // The hand sets the leaf down against its stop: that is why a quiet door is quiet.
                (rad, self.hand) = (to, None);
                out.hit_rad_s = self.vel.abs();
                out.shut = to <= 0.0;
                self.vel = 0.0;
            }
        } else if rad <= 0.0 {
            // Shut: the latch takes it.
            (out.hit_rad_s, out.shut) = (self.vel.abs(), true);
            (rad, self.vel) = (0.0, 0.0);
        } else if rad >= law.max_rad {
            out.hit_rad_s = self.vel.abs();
            // It comes back, but never by more than a third of its way: a kicked door stays a way through.
            let back = (self.vel.abs() * law.bounce.clamp(0.0, 0.9)).min(0.33 * law.max_rad * c);
            (rad, self.vel) = (law.max_rad, -back);
        }
        if self.hand.is_none() && self.vel.abs() < 0.05 {
            self.vel = 0.0;
        }
        self.rad = rad.clamp(0.0, law.max_rad);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every corner of the bounds: all low, default, all high, and each field alone at both ends.
    fn laws() -> Vec<HingeLaw> {
        let d = HingeLaw::default();
        type Set = fn(&mut HingeLaw, f32);
        let f: [(Set, f32, f32); 9] = [
            (|l, v| l.max_rad = v, 1.0, 2.4),
            (|l, v| l.damp = v, 1.0, 5.0),
            (|l, v| l.k_c = v, 0.5, 2.0),
            (|l, v| l.quiet_rad_s = v, 0.4, 1.2),
            (|l, v| l.brisk_rad_s = v, 2.0, 4.0),
            (|l, v| l.kick_rad_s = v, 8.0, 16.0),
            (|l, v| l.bounce = v, 0.0, 0.35),
            (|l, v| l.noise_min = v, 0.0, 0.1),
            (|l, v| l.noise_gain = v, 0.2, 0.8),
        ];
        let (mut lo, mut hi, mut out) = (d, d, vec![d]);
        for (set, a, b) in f {
            set(&mut lo, a);
            set(&mut hi, b);
            for v in [a, b] {
                let mut l = d;
                set(&mut l, v);
                out.push(l);
            }
        }
        out.extend([lo, hi]);
        out
    }

    /// Runs until it rests. (last state, seconds, loudest moment, shut seen)
    fn run(mut h: Hinge, l: &HingeLaw, dt: f32) -> (Hinge, f32, f32, bool) {
        let (mut t, mut loud, mut shut) = (0.0, l.noise(h.vel), false);
        while !h.resting() {
            let s = h.step(dt, l);
            loud = loud.max(l.noise(h.vel)).max(l.noise(s.hit_rad_s));
            shut |= s.shut;
            t += dt;
            assert!(h.rad.is_finite() && (0.0..=l.max_rad).contains(&h.rad) && (0.0..=1.0).contains(&loud), "{l:?} {h:?}");
            assert!(t < 30.0, "never rests: {l:?} {h:?}");
        }
        (h, t, loud, shut)
    }

    #[test]
    fn a_quiet_hand_opens_and_shuts_it_without_a_guard_hearing() {
        for l in laws() {
            let mut h = Hinge::default();
            h.push(true, 0.0, &l);
            let (mut h, _, open_loud, _) = run(h, &l, 0.016);
            assert_eq!(h.rad, l.max_rad);
            h.push(false, 0.0, &l);
            let (h, _, shut_loud, shut) = run(h, &l, 0.016);
            assert!(h.rad == 0.0 && shut);
            let mut k = Hinge::default();
            k.push(true, 1.0, &l);
            let kick = run(k, &l, 0.016).2;
            assert!(open_loud.max(shut_loud) < l.noise_min + 0.03, "{l:?}");
            assert!(kick > l.noise_min + 0.9 * l.noise_gain && kick > 2.0 * open_loud.max(shut_loud), "{l:?} kick {kick}");
        }
    }

    #[test]
    fn a_kick_always_leaves_a_way_through_and_slams_an_open_door() {
        for l in laws() {
            let mut h = Hinge::default();
            h.push(true, 1.0, &l);
            let (h, t, ..) = run(h, &l, 0.016);
            assert!(h.open01(&l) > 0.3, "{l:?} rests at {}", h.open01(&l));
            assert!(t < 8.0);
        }
        let l = HingeLaw::default();
        let mut h = Hinge::at(1.0, &l);
        h.push(false, 1.0, &l);
        let (h, t, loud, shut) = run(h, &l, 0.016);
        assert!(shut && h.rad == 0.0 && t < 0.4 && loud > 0.4, "{t} {loud}");
    }

    #[test]
    fn the_frame_rate_does_not_change_the_door() {
        for l in laws() {
            for force in [0.0, 0.3, 1.0] {
                let after = |dt: f32, n: u32| {
                    let mut h = Hinge::default();
                    h.push(true, force, &l);
                    for _ in 0..n {
                        h.step(dt, &l);
                    }
                    h.rad
                };
                // Before the stop: exact. 0.08 s, in one step or in 16.
                assert!((after(0.08, 1) - after(0.005, 16)).abs() < 1e-3, "{l:?} {force}");
            }
            let mut h = Hinge::default();
            h.push(true, f32::NAN, &l);
            h.step(f32::NAN, &l);
            h.step(f32::INFINITY, &l);
            assert!(h.rad.is_finite() && h.vel.is_finite());
        }
    }
}
