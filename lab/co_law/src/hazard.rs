//! HAZARD (H4-H6): claymores, buried mines, disarming from behind, dog and leash tension. Owner: HAZARD.
//!
//! These are GAME rules for drawn traps: every number is a play value (metres on our maps, hp of our health arc).
//! Fairness is a state: `Notice` counts how long the tell was really visible to the player. A trap he had no chance to
//! notice only CLICKS and shows itself; it cannot wound him, not even as part of a chain. Yaw 0 looks along -Z, as in the game.
use crate::tunable;
use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Faces one way, with a wire across its front.
    Claymore,
    /// Under the ground, same on all sides, seen only by its tell.
    Mine,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trap {
    pub kind: Kind,
    pub pos: Vec3,
    pub yaw: f32,
    /// False once cut or spent.
    pub live: bool,
}

tunable!(HazardLaw, "hazard", {
    fan_deg = 60.0, 30.0, 120.0, "deg", "the claymore covers a wider slice";
    fan_soft_deg = 8.0, 1.0, 20.0, "deg", "a softer border beside the slice";
    fan_full_m = 3.0, 0.5, 3.9, "m", "full harm reaches further";
    fan_reach_m = 9.0, 4.0, 16.0, "m", "the slice is longer";
    fan_hp = 75.0, 20.0, 160.0, "hp", "a claymore hurts more";
    back_m = 1.2, 0.1, 3.0, "m", "standing close behind it is less safe when it fires";
    back_hp = 10.0, 0.0, 20.0, "hp", "the knock behind it hurts more";
    mine_reach_m = 3.5, 1.5, 6.0, "m", "a mine hurts from further away";
    mine_hp = 65.0, 20.0, 160.0, "hp", "a mine hurts more";
    k_hp = 1.0, 0.25, 2.0, "x", "every trap of this level hurts more";
    step_m = 0.45, 0.25, 0.8, "m", "a foot sets it off from further away";
    wire_ahead_m = 2.0, 1.0, 3.5, "m", "the wire lies further in front";
    wire_half_m = 1.5, 0.5, 2.5, "m", "the wire is longer, harder to walk round";
    warn_m = 2.0, 1.0, 3.5, "m", "more ground to get away between CLICK and the blast, at any speed";
    warn_min_s = 0.3, 0.2, 0.6, "s", "a sprinter gets more time after the CLICK";
    warn_max_s = 1.4, 0.8, 2.0, "s", "a careful man gets more time after the CLICK";
    tell_m = 11.0, 6.0, 20.0, "m", "tells are seen from further away";
    tell_night = 0.6, 0.4, 1.0, "ratio", "tells stay clearer in the dark";
    notice_s = 0.25, 0.1, 0.6, "s", "the player gets more time before a trap may wound him";
    zone_deg = 120.0, 60.0, 180.0, "deg", "the safe side behind it is wider";
    cut_m = 1.1, 0.7, 1.6, "m", "the wire can be cut from further away";
    cut_s = 1.6, 0.8, 4.0, "s", "cutting takes longer";
    k_cut = 1.0, 0.5, 2.0, "x", "this level's traps take longer to cut";
    chain_m = 2.5, 0.5, 5.0, "m", "traps set each other off from further away";
    chain_step_s = 0.22, 0.12, 0.5, "s", "a slower ripple from trap to trap";
    chain_max = 3.0, 1.0, 6.0, "count", "more traps go in one ripple";
    chain_hp = 85.0, 40.0, 150.0, "hp", "a whole ripple may hurt one man more";
    keep_out_m = 0.8, 0.3, 2.0, "m", "guards and dogs walk a wider curve round their traps";
});

fn num(x: f32, or: f32) -> f32 { if x.is_finite() { x } else { or } }
/// 0 at `a`, 1 at `b`, smooth between, for a < b.
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let u = num((x - a) / (b - a).max(1e-6), 0.0).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}
fn dt_of(dt: f32) -> f32 { num(dt, 0.0).clamp(0.0, 0.25) }
impl Trap {
    /// `p` seen from the trap: (metres ahead of its face, metres to its side). Another floor or NaN counts as far away.
    pub fn local(&self, p: Vec3) -> Vec2 {
        let d = p - self.pos;
        let (f, g) = (Vec2::new(-self.yaw.sin(), -self.yaw.cos()), Vec2::new(d.x, d.z));
        let v = Vec2::new(g.dot(f), g.dot(Vec2::new(-f.y, f.x)));
        if v.is_finite() && d.y.abs() < 1.6 { v } else { Vec2::splat(1e6) }
    }
    /// Metres from `p` to what sets it off: the wire of a claymore, the middle of a mine.
    pub fn trigger_dist(&self, p: Vec3, law: &HazardLaw) -> f32 {
        let q = self.local(p);
        match self.kind {
            Kind::Mine => q.length(),
            Kind::Claymore => Vec2::new(q.x - law.wire_ahead_m, (q.y.abs() - law.wire_half_m).max(0.0)).length(),
        }
    }
    /// Did feet that went from `a` to `b` this frame touch it? Checked along the way: a sprinter at 7 fps covers 1 m a frame.
    pub fn triggers(&self, a: Vec3, b: Vec3, law: &HazardLaw) -> bool {
        let len = num(a.distance(b), 1e6);
        // Further than any step: he was moved there, not walked.
        let n = if len > 4.0 { 0 } else { (2.0 * len / law.step_m).ceil() as i32 };
        self.live && (0..=n).any(|i| self.trigger_dist(b.lerp(a, i as f32 / n.max(1) as f32), law) <= law.step_m)
    }
}
/// Share of a claymore's harm, 0..1: `off_deg` from its facing, `dist` metres. Exactly 0 behind the face and beyond the reach.
pub fn fan(off_deg: f32, dist: f32, law: &HazardLaw) -> f32 {
    let (a, d) = (num(off_deg, 180.0).abs(), num(dist, 1e6).max(0.0));
    let half = 0.5 * law.fan_deg;
    (1.0 - smooth(half, half + law.fan_soft_deg, a)) * (1.0 - smooth(law.fan_full_m, law.fan_reach_m, d))
}
/// Where the fan falls to `share`, as (ahead, side) metres: `n` points from the left border to the right one.
pub fn fan_outline(share: f32, n: usize, law: &HazardLaw) -> Vec<Vec2> {
    let (n, edge) = (n.max(2), 0.5 * law.fan_deg + law.fan_soft_deg);
    let at = |i: usize| {
        let a = edge * (2.0 * i as f32 / (n - 1) as f32 - 1.0);
        let (mut lo, mut hi) = (0.0, law.fan_reach_m);
        for _ in 0..20 {
            let m = 0.5 * (lo + hi);
            if fan(a, m, law) >= share { lo = m } else { hi = m }
        }
        Vec2::from_angle(a.to_radians()) * lo
    };
    (0..n).map(at).collect()
}
/// Harm of one trap to a man at `p`, hp, 0..=320. `open` = share of his body with a free line to it (0 behind a wall).
pub fn blast_hp(t: &Trap, p: Vec3, open: f32, law: &HazardLaw) -> f32 {
    let q = t.local(p);
    let d = q.length();
    let hp = match t.kind {
        Kind::Mine => law.mine_hp * (1.0 - smooth(0.3 * law.mine_reach_m, law.mine_reach_m, d)),
        Kind::Claymore => (law.fan_hp * fan(q.y.atan2(q.x).to_degrees(), d, law)).max(law.back_hp * (1.0 - smooth(0.0, law.back_m, d))),
    };
    hp * law.k_hp * num(open, 0.0).clamp(0.0, 1.0)
}
/// Seconds from CLICK to the blast for feet that came at `speed` m/s, `warn_min_s..=warn_max_s`. Everybody gets the same ground,
/// so running on through a trap is no way out, and a careful step leaves the most time.
pub fn fuse_s(speed: f32, law: &HazardLaw) -> f32 { (law.warn_m / num(speed, 0.0).max(0.1)).clamp(law.warn_min_s, law.warn_max_s) }
/// How clearly the tell reads, 0..1. `dist` to the nearest drawn part, `light` 0 night .. 1 day.
pub fn tell(dist: f32, light: f32, law: &HazardLaw) -> f32 {
    let r = law.tell_m * (law.tell_night + (1.0 - law.tell_night) * num(light, 0.0).clamp(0.0, 1.0));
    1.0 - smooth(0.4 * r, r, num(dist, 1e6))
}
/// At or below this the tell does not count as visible.
pub const TELL_READS: f32 = 0.2;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    /// It shows itself and nothing else. He has to step off and on again before it is dangerous.
    Click,
    /// CLICK, then the blast `fuse_s(..)` later; harm is taken where he stands THEN.
    Fire,
}
/// What the player had a chance to notice of one trap. One per trap, kept for the mission.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Notice {
    /// Seconds the tell was on his screen, readable and unobstructed. 0..=10.
    pub seen_s: f32,
    /// He stands on it after a harmless click.
    pub held: bool,
}
impl Notice {
    pub fn known(&self, law: &HazardLaw) -> bool { self.seen_s >= law.notice_s }
    /// `reads` = `tell(..)`, or 0 when it is off screen or hidden. `on` = `Trap::triggers`.
    pub fn step(&mut self, dt: f32, reads: f32, on: bool, law: &HazardLaw) -> Outcome {
        // Judged on what he knew BEFORE this frame.
        let known = self.known(law);
        if num(reads, 0.0) > TELL_READS {
            self.seen_s = (self.seen_s + dt_of(dt)).min(10.0);
        }
        self.held &= on;
        if !on || self.held {
            return Outcome::Nothing;
        }
        if known {
            return Outcome::Fire;
        }
        self.held = true;
        self.seen_s = self.seen_s.max(law.notice_s);
        Outcome::Click
    }
}
/// May he cut it from here: a claymore, his feet in the rear zone, crouched, knife free. A mine has no wire: go round it.
pub fn rear_zone(t: &Trap, p: Vec3, crouched: bool, knife: bool, law: &HazardLaw) -> bool {
    let q = t.local(p);
    let off_back = q.y.atan2(-q.x).to_degrees().abs();
    t.kind == Kind::Claymore && t.live && crouched && knife && q.length() <= law.cut_m && off_back <= 0.5 * law.zone_deg
}
/// Work done on one wire. Letting go keeps it, as wave 6's bomb does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Disarm {
    pub work_s: f32,
}
impl Disarm {
    /// Progress 0..1; 1 = cut: the caller sets `Trap::live` to false.
    pub fn step(&mut self, dt: f32, working: bool, law: &HazardLaw) -> f32 {
        let need = law.cut_s * law.k_cut;
        self.work_s = (num(self.work_s, 0.0) + if working { dt_of(dt) } else { 0.0 }).clamp(0.0, need);
        self.work_s / need
    }
}
/// Which traps go after `first`, and when: (index, seconds). Nearest first, one per beat, at most `chain_max`, each once.
pub fn chain(traps: &[Trap], first: usize, law: &HazardLaw) -> Vec<(usize, f32)> {
    let mut out = vec![];
    if traps.get(first).is_some_and(|t| t.live) {
        out.push((first, 0.0));
    }
    while !out.is_empty() && out.len() < law.chain_max.round() as usize {
        let near = |i: usize| out.iter().map(|o| traps[o.0].pos.distance(traps[i].pos)).fold(f32::MAX, f32::min);
        let next = (0..traps.len())
            .filter(|i| traps[*i].live && out.iter().all(|o| o.0 != *i))
            .map(|i| (i, near(i)))
            .filter(|x| x.1 <= law.chain_m)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, _)) = next else { break };
        out.push((i, out.len() as f32 * law.chain_step_s));
    }
    out
}
/// Harm of a whole ripple to one man, hp, 0..=`chain_hp`. `known[i]`: the player's `Notice::known`; for a guard pass all true.
pub fn chain_harm(traps: &[Trap], ripple: &[(usize, f32)], known: &[bool], p: Vec3, open: f32, law: &HazardLaw) -> f32 {
    let sum: f32 = ripple.iter().filter(|r| known.get(r.0) == Some(&true)).map(|r| blast_hp(&traps[r.0], p, open, law)).sum();
    sum.min(law.chain_hp)
}
/// Guards and dogs know their traps: true where the navigation grid stays closed to them. Always holds the trigger inside.
pub fn guard_keep_out(t: &Trap, p: Vec3, law: &HazardLaw) -> bool {
    t.live && (t.trigger_dist(p, law) <= law.step_m + law.keep_out_m || t.local(p).length() <= law.keep_out_m)
}
/// One proposed place. `at` = (x, z) on the map; the ground height comes from the level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub mission: u32,
    pub year: u32,
    pub kind: Kind,
    pub at: (f32, f32),
    pub yaw_deg: f32,
}

const fn site(mission: u32, year: u32, kind: Kind, x: f32, z: f32, yaw_deg: f32) -> Site {
    Site { mission, year, kind, at: (x, z), yaw_deg }
}
/// Shortcuts only, never the main road. Reasons and history: docs/wave7/spec/HAZARD.md.
pub const SITES: [Site; 14] = [
    site(1, 1954, Kind::Mine, -24.0, 60.0, 0.0), site(1, 1954, Kind::Mine, -20.0, 56.0, 0.0),
    site(1, 1954, Kind::Mine, -27.0, 54.0, 0.0), site(7, 1985, Kind::Claymore, 27.0, 1.0, 180.0),
    site(7, 1985, Kind::Claymore, -22.0, 38.0, -90.0), site(7, 1985, Kind::Mine, 24.0, 60.0, 0.0),
    site(7, 1985, Kind::Mine, 27.0, 57.0, 0.0), site(7, 1985, Kind::Mine, 30.0, -38.0, 0.0),
    site(7, 1985, Kind::Mine, 33.0, -41.0, 0.0), site(11, 2014, Kind::Claymore, -39.5, 40.0, 180.0),
    site(11, 2014, Kind::Claymore, 12.0, -40.0, 0.0), site(11, 2014, Kind::Claymore, -38.0, -12.0, 180.0),
    site(11, 2014, Kind::Mine, 24.0, 57.0, 0.0), site(11, 2014, Kind::Mine, 27.0, 53.0, 0.0),
];

/// Was this kind around that year? The claymore was standardised in 1960; buried mines are older than the campaign.
pub fn era_ok(kind: Kind, year: u32) -> bool { kind == Kind::Mine || year >= 1960 }

// ---- the leash (H4)
tunable!(LeashLaw, "leash", {
    len_m = 1.5, 1.0, 3.0, "m", "the dog gets further from the handler";
    calm_pull = 0.05, 0.0, 0.2, "ratio", "the dog pulls a little even at heel";
    scent_pull = 0.45, 0.2, 0.6, "ratio", "a dog with a scent pulls harder";
    found_pull = 0.95, 0.7, 1.0, "ratio", "the dog throws itself harder at a man it has found";
    k_eager = 1.0, 0.5, 2.0, "x", "this dog is slower or quicker to throw itself forward";
    grow_per_s = 1.6, 0.5, 5.0, "1/s", "the line snaps tight sooner";
    ease_per_s = 0.5, 0.1, 2.0, "1/s", "the dog calms down sooner";
    lunge_hz = 0.9, 0.3, 2.0, "Hz", "more lunges each second";
    lunge = 0.25, 0.0, 0.5, "ratio", "deeper slack between two lunges";
    toward = 0.9, 0.7, 1.0, "ratio", "more of the lunges go straight at the player";
    aside_deg = 30.0, 5.0, 45.0, "deg", "the other lunges go further aside";
    lean_deg = 14.0, 4.0, 22.0, "deg", "the handler leans back further";
    release_at = 0.85, 0.5, 0.95, "ratio", "the dog must pull harder before the clip opens";
    release_s = 1.2, 0.4, 4.0, "s", "a longer warning before the clip opens";
});

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Leash {
    /// Smoothed will of the dog, 0..1.
    pub pull: f32,
    /// Lunges since the start; the fraction is the place inside the current one.
    pub lunges: f32,
    /// Seconds the pull stayed over the release threshold.
    pub over_s: f32,
}
/// What the dog wants, 0..1. `scent`, `found` 0..1: how sure it is of a trace / of the man himself.
pub fn pull_want(scent: f32, found: f32, law: &LeashLaw) -> f32 {
    let (s, f) = (num(scent, 0.0).clamp(0.0, 1.0), num(found, 0.0).clamp(0.0, 1.0));
    law.calm_pull.max(law.scent_pull * s).max(law.found_pull * f)
}
impl Leash {
    /// True once: the clip opens now. `may` = the level and the scene alert allow it (wave 6 `may_release`).
    pub fn step(&mut self, dt: f32, scent: f32, found: f32, may: bool, law: &LeashLaw) -> bool {
        let (dt, want) = (dt_of(dt), pull_want(scent, found, law));
        (self.pull, self.lunges, self.over_s) = (num(self.pull, 0.0), num(self.lunges, 0.0), num(self.over_s, 0.0));
        let rate = law.k_eager * if want > self.pull { law.grow_per_s } else { law.ease_per_s };
        self.pull = (self.pull + (want - self.pull).clamp(-rate * dt, rate * dt)).clamp(0.0, 1.0);
        self.lunges = (self.lunges + law.lunge_hz * dt) % 1024.0;
        // Relative to what this dog can reach, so that every legal pair of numbers can open the clip.
        let over = may && self.pull >= law.release_at * law.found_pull;
        self.over_s = if over { self.over_s + dt } else { 0.0 };
        let open = self.over_s >= law.release_s;
        if open {
            *self = Leash::default();
        }
        open
    }
    /// Tension of the line, 0 slack .. 1 tight: the pull, pulsing with the lunges, once the dog is away from heel
    /// (the handler shortens the line in his fist, so it is tight well before `len_m`).
    pub fn tension(&self, dist: f32, law: &LeashLaw) -> f32 {
        let beat = 0.5 + 0.5 * (num(self.lunges, 0.0).fract() * std::f32::consts::TAU).cos();
        num(self.pull, 0.0).clamp(0.0, 1.0) * (1.0 - law.lunge * beat) * smooth(0.35 * law.len_m, 0.65 * law.len_m, num(dist, 0.0))
    }
    /// Degrees this lunge goes beside the player, 0 for `toward` of them.
    pub fn aside(&self, law: &LeashLaw) -> f32 {
        // Golden-ratio steps spread evenly: no long runs, no random numbers.
        let r = (self.lunges.floor() * 0.618_034).fract();
        if r < law.toward { 0.0 } else if (self.lunges as i32) % 2 == 0 { law.aside_deg } else { -law.aside_deg }
    }
}
/// Handler's lean away from the dog, degrees, 0..=`lean_deg`. Nothing below a light pull.
pub fn lean_deg(tension: f32, law: &LeashLaw) -> f32 { law.lean_deg * smooth(0.15, 0.9, tension) }
/// Metres of line between hand and ring: slack hangs at heel, none left at full tension. Never shorter than the gap
/// (up to `len_m`). Feeds wave 6's `quad::leash::leash`, in place of its `paid_out`.
pub fn paid_out(dist: f32, tension: f32, law: &LeashLaw) -> f32 {
    let d = num(dist, 0.0).clamp(0.0, law.len_m);
    (d + (0.10 + 0.10 * d) * (1.0 - smooth(0.1, 0.8, tension))).min(law.len_m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{audit, sweep, Tunable};

    fn trap(kind: Kind) -> Trap { Trap { kind, pos: Vec3::ZERO, yaw: 0.0, live: true } }
    fn at(ahead: f32, side: f32) -> Vec3 { Vec3::new(side, 0.0, -ahead) }
    #[test]
    fn numbers_are_lawful() {
        assert_eq!([audit(&HazardLaw::default().list()), audit(&LeashLaw::default().list())].concat(), Vec::<String>::new());
        assert!(SITES.iter().all(|s| era_ok(s.kind, s.year)) && !era_ok(Kind::Claymore, 1954));
    }
    #[test]
    fn fan_is_bounded_falls_off_and_spares_the_back() {
        sweep::<HazardLaw>(|law, who| {
            for a in 0..=36 {
                let mut last = 1.0;
                for d in 0..=80 {
                    let (a, d) = (a as f32 * 5.0, d as f32 * 0.25);
                    let f = fan(a, d, law);
                    assert!((0.0..=1.0).contains(&f) && f <= last && fan(a + 5.0, d, law) <= f, "{who}: {a} deg {d} m");
                    assert!(f == 0.0 || (a < 90.0 && d < law.fan_reach_m), "{who}: {f} at {a} deg {d} m");
                    last = f;
                    for k in [Kind::Claymore, Kind::Mine] {
                        let hp = blast_hp(&trap(k), Vec3::from((0.0, 0.0, -d)), 1.0, law);
                        assert!((0.0..=320.0).contains(&hp), "{who}: {hp} hp");
                    }
                }
            }
        });
    }
    /// Walks straight over the trap from 25 m. `look` = the tell is on screen. Returns (outcome, seconds he could see it).
    fn walk(k: Kind, v: f32, light: f32, look: bool, law: &HazardLaw) -> (Outcome, f32) {
        let (t, mut n, mut seen, mut last, dt) = (trap(k), Notice::default(), 0.0, at(25.0, 0.0), if v > 9.0 { 0.15 } else { 1.0 / 60.0 });
        for i in 0..2400 {
            let p = at(25.0 - v * dt * i as f32, 0.0);
            let reads = if look { tell(t.trigger_dist(p, law), light, law) } else { 0.0 };
            match n.step(dt, reads, t.triggers(last, p, law), law) {
                Outcome::Nothing if reads > TELL_READS => seen += dt,
                Outcome::Nothing => {}
                o => return (o, seen),
            }
            last = p;
        }
        (Outcome::Nothing, seen)
    }
    #[test]
    fn no_wound_without_a_tell() {
        sweep::<HazardLaw>(|law, who| {
            for k in [Kind::Claymore, Kind::Mine] {
                for (v, light) in [(1.9, 0.0), (4.6, 0.0), (6.8, 0.0), (6.8, 1.0), (9.5, 1.0)] {
                    assert_eq!(walk(k, v, light, false, law).0, Outcome::Click, "{who}: he looked away");
                    let (o, seen) = walk(k, v, light, true, law);
                    assert!(o == Outcome::Click || seen >= law.notice_s - 0.02, "{who}: {o:?} after {seen} s");
                }
            }
        });
        // With the shipped numbers a sprinter in the dark did see it, so it is dangerous.
        let (o, seen) = walk(Kind::Mine, 6.8, 0.0, true, &HazardLaw::default());
        println!("HAZARD sprint at night: tell visible {seen:.2} s before the step, {o:?}");
        assert_eq!(o, Outcome::Fire);
        // Nobody outruns it by going straight on; a careful man who turns aside does.
        let law = HazardLaw::default();
        for v in [1.5, 1.9, 2.6, 4.6, 6.8] {
            let (t, s) = (trap(Kind::Claymore), v * fuse_s(v, &law));
            let (on, aside) = (blast_hp(&t, at(2.45 - s, 0.0), 1.0, &law), blast_hp(&t, at(2.45, v.min(2.6) * fuse_s(v, &law)), 1.0, &law));
            println!("HAZARD after CLICK at {v} m/s: {:.2} s, straight on {on:.0} hp, aside {aside:.0} hp", fuse_s(v, &law));
            assert!(on >= 60.0 && (v > 2.6 || aside <= 5.0), "{v} m/s: {on} hp straight on, {aside} aside");
        }
        assert_eq!(fuse_s(f32::NAN, &law), law.warn_max_s);
        // A harmless click does not turn into a blast under his feet; the second step does.
        let mut n = Notice::default();
        let got: Vec<_> = [true, true, true, false, true].map(|on| n.step(0.1, 1.0, on, &law)).into();
        assert_eq!(got, [Outcome::Click, Outcome::Nothing, Outcome::Nothing, Outcome::Nothing, Outcome::Fire]);
    }
    #[test]
    fn cutting_is_safe_from_behind_only() {
        sweep::<HazardLaw>(|law, who| {
            let t = trap(Kind::Claymore);
            for i in 0..3600 {
                let (a, d) = ((i % 72) as f32 * 5f32.to_radians(), (i / 72) as f32 * 0.04 + 0.01);
                let p = at(-a.cos() * d, a.sin() * d);
                if rear_zone(&t, p, true, true, law) {
                    assert!(!t.triggers(p, p, law) && blast_hp(&t, p, 1.0, law) <= law.back_hp * law.k_hp, "{who}: {p}");
                }
                assert!(!t.triggers(p, p, law) || guard_keep_out(&t, p, law), "{who}: a guard may step on it at {p}");
            }
            let mut d = Disarm::default();
            assert!((0..180).any(|_| d.step(0.05, true, law) >= 1.0), "{who}: endless");
        });
        let (t, law) = (trap(Kind::Claymore), HazardLaw::default());
        let ok = |p, c, k| rear_zone(&t, p, c, k, &law);
        assert!(ok(at(-0.8, 0.0), true, true) && ok(at(-0.5, 0.8), true, true));
        assert!(!ok(at(-0.8, 0.0), false, true) && !ok(at(-0.8, 0.0), true, false) && !ok(at(0.8, 0.0), true, true) && !ok(at(0.0, 0.8), true, true));
        assert!(!rear_zone(&trap(Kind::Mine), at(-0.8, 0.0), true, true, &law));
    }
    #[test]
    fn ripples_end() {
        let row: Vec<Trap> = (0..40).map(|i| Trap { pos: at(0.0, i as f32 * 0.3), ..trap(Kind::Mine) }).collect();
        sweep::<HazardLaw>(|law, who| {
            let r = chain(&row, 7, law);
            assert!(!r.is_empty() && r.len() <= 6 && r.last().unwrap().1 <= 2.5, "{who}: {r:?}");
            assert!(r.iter().enumerate().all(|(i, x)| r[..i].iter().all(|y| y.0 != x.0 && y.1 < x.1)), "{who}: {r:?}");
            assert!(chain_harm(&row, &r, &[true; 40], row[7].pos, 1.0, law) <= law.chain_hp);
            assert_eq!(chain_harm(&row, &r, &[false; 40], row[7].pos, 1.0, law), 0.0, "{who}: never seen, never hurt");
        });
        assert!(chain(&row, 99, &HazardLaw::default()).is_empty());
    }
    #[test]
    fn the_dog_pulls_at_the_man_and_the_clip_opens_once_allowed() {
        sweep::<LeashLaw>(|law, who| {
            for (found, may) in [(1.0, true), (1.0, false), (0.0, true), (f32::NAN, true)] {
                let (mut l, mut opened, mut straight) = (Leash::default(), None, 0);
                for i in 0..3000 {
                    if l.step(1.0 / 60.0, 1.0, found, may, law) {
                        opened = opened.or(Some(i as f32 / 60.0));
                    }
                    for d in [0.0, 0.7, law.len_m, 9.0, f32::NAN] {
                        let t = l.tension(d, law);
                        assert!((0.0..=1.0).contains(&t) && (0.0..=law.lean_deg).contains(&lean_deg(t, law)), "{who}: {t}");
                        let p = paid_out(d, t, law);
                        assert!(p <= law.len_m && p >= num(d, 0.0).min(law.len_m), "{who}: {p} m of line for {d}");
                    }
                    straight += (l.aside(law) == 0.0) as u32;
                }
                assert_eq!(opened.is_some(), found == 1.0 && may, "{who}: found {found} may {may} opened {opened:?}");
                assert!(opened.is_none_or(|s| s >= law.release_s - 0.02 && s < 12.0), "{who}: {opened:?}");
                assert!(straight as f32 / 3000.0 >= law.toward - 0.12, "{who}: {straight} of 3000 toward him");
            }
        });
    }
    #[test]
    fn nonsense_in_is_nothing_out() {
        let (law, nan) = (HazardLaw::default(), Vec3::splat(f32::NAN));
        for t in [trap(Kind::Mine), trap(Kind::Claymore)] {
            assert!(!t.triggers(nan, nan, &law) && blast_hp(&t, nan, 1.0, &law) == 0.0 && !rear_zone(&t, nan, true, true, &law));
            assert!(!t.triggers(at(2.0, 0.0) + 3.0 * Vec3::Y, at(2.0, 0.0) + 3.0 * Vec3::Y, &law), "the floor above");
        }
        assert_eq!((fan(f32::NAN, 1.0, &law), fan(0.0, f32::NAN, &law), tell(f32::NAN, 1.0, &law)), (0.0, 0.0, 0.0));
        let (mut l, ll) = (Leash { pull: f32::NAN, lunges: f32::INFINITY, over_s: f32::NAN }, LeashLaw::default());
        assert!((0.0..=1.0).contains(&l.tension(1.5, &ll)) && !l.step(0.1, 0.0, 0.0, true, &ll) && l.pull.is_finite() && l.over_s == 0.0);
        assert_eq!(Notice::default().step(f32::NAN, f32::NAN, true, &law), Outcome::Click);
    }
}
