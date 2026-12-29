//! The scene alert: one number 0..1 above the individual guards. Owner: ALERT (contract written by PARENT, public names frozen).
//!
//! Rise:  A moves toward `pressure` (what the guards report) at `rise_per_s`.
//! Hold:  after the last report the value waits `hold(level)` seconds.
//! Fall:  dA/dt = -fall_per_s * k_fall * weight(level) * (floor + (1 - floor) * u), u = place inside the band, 0 at its lower
//!        threshold, 1 at the next one. So the loss is proportional to the warning level, quick just under the next threshold
//!        and slow near the lower one. `floor` > 0 makes every band end in finite time.
//! A report holds the value only while it is worth the band the ring is in; a weaker one lets it sink, never below the report.
//!
//! Around it: `pressure` (guards -> scene), `Latch` (level without flicker), `order` (scene -> guard), `contagion` (guard -> guard
//! who sees him), `cone`/`lobe` (what he sees), `tempo` (how awake he moves). Spec: `docs/wave7/spec/ALERT.md`.
use crate::tunable;

/// 0..1, NaN counts as 0.
fn s01(x: f32) -> f32 {
    if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) }
}
/// Smooth 0..1 with flat ends.
fn smooth(x: f32) -> f32 {
    let x = s01(x);
    x * x * (3.0 - 2.0 * x)
}

/// Lower thresholds of the five bands. Colours: none, grey, yellow, orange, red.
pub const ENTER: [f32; 5] = [0.0, 0.10, 0.35, 0.65, 0.90];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// No ring at all. Rounds and idle scenes go on.
    #[default]
    Calm,
    /// Grey. One or two guards look up; rounds go on.
    Noticed,
    /// Yellow. Guards leave their rounds and search in pairs.
    Search,
    /// Orange. Weapons up, exits held, the runner goes for the alarm.
    Hunt,
    /// Red. Shoot on sight, reinforcements.
    OpenFire,
}

impl Level {
    pub const ALL: [Level; 5] = [Level::Calm, Level::Noticed, Level::Search, Level::Hunt, Level::OpenFire];
    pub fn of(a: f32) -> Level {
        let mut l = Level::Calm;
        for (i, t) in ENTER.iter().enumerate() {
            if a >= *t {
                l = Level::ALL[i];
            }
        }
        l
    }
    /// (lower threshold, next threshold or 1).
    pub fn band(self) -> (f32, f32) {
        let i = self as usize;
        (ENTER[i], ENTER.get(i + 1).copied().unwrap_or(1.0))
    }
}

tunable!(AlertLaw, "alert", {
    rise_per_s = 0.9, 0.1, 4.0, "1/s", "the ring fills faster after a guard reacts";
    fall_per_s = 0.03, 0.005, 0.2, "1/s", "the ring empties faster while hidden";
    k_fall = 1.0, 0.25, 4.0, "x", "this level forgives sooner";
    floor = 0.25, 0.05, 1.0, "ratio", "less waiting just above each threshold";
    hold_s = 1.5, 0.0, 6.0, "s", "longer pause before the ring starts to empty";
    margin = 0.03, 0.0, 0.08, "ratio", "the ring must sink further under a threshold before the guards relax";
    stay_s = 2.0, 0.0, 8.0, "s", "each level lasts at least this long on the way down";
});

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneAlert {
    pub a: f32,
    /// Seconds since a guard last reported something.
    pub quiet_s: f32,
}

impl SceneAlert {
    pub fn level(&self) -> Level {
        Level::of(self.a)
    }
    /// `pressure` 0..1 = what the guards know now, 0 when nobody has anything new.
    pub fn step(&mut self, dt: f32, pressure: f32, law: &AlertLaw) {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.25) } else { 0.0 };
        let g = s01(pressure);
        self.a = s01(self.a);
        self.quiet_s = if self.quiet_s.is_finite() { self.quiet_s.max(0.0) } else { 0.0 };
        if g > 0.0 && g >= self.a {
            self.a = (self.a + law.rise_per_s * dt).min(g);
            self.quiet_s = 0.0;
        } else if g > 0.0 && Level::of(g) == self.level() {
            // Somebody still knows something worth this band: no loss while he does.
            self.quiet_s = 0.0;
        } else {
            self.quiet_s += dt;
            if self.quiet_s >= law.hold_s * (self.level() as usize as f32) {
                self.a = (self.a - fall_rate(self.a, law) * dt).max(g);
            }
        }
    }
}

/// Points lost per second at alert `a`.
pub fn fall_rate(a: f32, law: &AlertLaw) -> f32 {
    let a = s01(a);
    let l = Level::of(a);
    let (lo, hi) = l.band();
    let u = ((a - lo) / (hi - lo)).clamp(0.0, 1.0);
    let weight = (l as usize).max(1) as f32;
    law.fall_per_s * law.k_fall * weight * (law.floor + (1.0 - law.floor) * u)
}

/// The level the game acts on and RADAR colours: up at once, down one step at a time with a margin and a minimum stay.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Latch {
    pub level: Level,
    pub stay_s: f32,
}

impl Latch {
    /// Returns (from, to) on the frame the level changes.
    pub fn step(&mut self, a: f32, dt: f32, law: &AlertLaw) -> Option<(Level, Level)> {
        let (a, from) = (s01(a), self.level);
        self.stay_s = (self.stay_s + if dt.is_finite() { dt.clamp(0.0, 0.25) } else { 0.0 }).min(1e3);
        if Level::of(a) > from {
            self.level = Level::of(a);
        } else if from > Level::Calm && self.stay_s >= law.stay_s && a < from.band().0 - law.margin {
            self.level = Level::ALL[from as usize - 1];
        }
        (self.level != from).then(|| {
            self.stay_s = 0.0;
            (from, self.level)
        })
    }
}

/// Same variants as `co_core::Rank`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rank { Recruit, #[default] Regular, Elite }

/// Same variants as `co_ai::skill::Role`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role { #[default] Guard, Sentry, Sniper, Officer, Heavy, Civilian, Dog }

impl Rank {
    pub const ALL: [Rank; 3] = [Rank::Recruit, Rank::Regular, Rank::Elite];
}
impl Role {
    pub const ALL: [Role; 7] = [Role::Guard, Role::Sentry, Role::Sniper, Role::Officer, Role::Heavy, Role::Civilian, Role::Dog];
}

/// `co_ai::MindParams::enter`: where a guard's OWN level changes state. `to_scene` maps it onto `ENTER`.
pub const OWN_ENTER: [f32; 5] = [0.0, 0.25, 0.5, 0.8, 1.0];

fn remap(x: f32, from: &[f32; 5], to: &[f32; 5]) -> f32 {
    let x = s01(x);
    let i = (1..4).rev().find(|&i| x >= from[i]).unwrap_or(0);
    to[i] + (to[i + 1] - to[i]) * s01((x - from[i]) / (from[i + 1] - from[i]))
}
/// A guard's own level 0..1 in scene units 0..0.90 (his states land on the scene thresholds).
pub fn to_scene(own: f32) -> f32 {
    remap(own, &OWN_ENTER, &ENTER)
}
/// The way back: scene units to a guard's own level 0..1.
pub fn to_own(a: f32) -> f32 {
    remap(a, &ENTER, &OWN_ENTER)
}

/// What one living guard knows now. The dead, the sleeping and the held send no report, nor does a man whose `Mind.cause` is `Ally`:
/// he only repeats what is counted already, and the ring would fall later than the player earned (test `the_whole_loop_calms_down`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Report {
    /// `Mind.level`.
    pub own: f32,
    /// `Mind.state == Combat`.
    pub combat: bool,
    /// `Mind.since_stimulus`, seconds.
    pub age_s: f32,
    /// Seconds he has had to shout or use the radio. A man who fires is heard: pass a large number.
    pub told_s: f32,
}

tunable!(PressureLaw, "alert", {
    fresh_s = 3.0, 0.5, 10.0, "s", "old news keeps the ring up for longer";
    lone = 0.6, 0.2, 1.0, "ratio", "a guard who has told nobody already fills more of the ring";
    tell_s = 1.2, 0.1, 6.0, "s", "more time to silence a guard before the others know";
    crowd = 0.15, 0.0, 0.5, "ratio", "several unsure guards add up to more";
    k_crowd = 1.0, 0.0, 4.0, "x", "this garrison talks more";
});

/// 0..1: the surest report, plus a limited bonus when others agree. With all reports <= 0.5 it never passes 0.75 (Hunt), however
/// many they are, and without a fighting man it stays under red; one told `combat` report alone gives 1.
pub fn pressure(reports: &[Report], law: &PressureLaw) -> f32 {
    let worth = |r: &Report| {
        if !(r.age_s <= law.fresh_s) {
            return 0.0;
        }
        let know = if r.combat { 1.0 } else { to_scene(r.own).min(ENTER[4] - 0.01) };
        know * (law.lone + (1.0 - law.lone) * smooth(r.told_s / law.tell_s))
    };
    // Red needs one man who fights: any number of men without him stops just under it.
    let cap = if reports.iter().any(|r| r.combat && worth(r) > 0.0) { 1.0 } else { ENTER[4] - 0.01 };
    let (mut best, mut silent) = (0.0f32, 1.0f32);
    for w in reports.iter().map(worth) {
        silent *= 1.0 - best.min(w);
        best = best.max(w);
    }
    s01(best + (1.0 - best) * (law.crowd * law.k_crowd).min(0.5) * (1.0 - silent)).min(cap)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Duty { Rounds, Post, LookUp, Search, Command, HoldExit, Overwatch, Assault, Flee, Panic }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd)]
pub enum Gun { None, Slung, Ready, Up }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd)]
pub enum Fire { Never, AfterChallenge, OnSight }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    pub duty: Duty,
    pub gun: Gun,
    pub fire: Fire,
    /// Men who move together, himself included.
    pub group: u8,
}

/// The behaviour table. `level` = the HIGHER of the scene level he has been told and his own state, so the scene never calms a man
/// who sees the agent. `fire` is a permission: the shot still needs his own `Mind` in Combat with the agent in sight.
pub fn order(level: Level, rank: Rank, role: Role) -> Order {
    use Duty::*;
    let l = level as usize;
    let duty = match role {
        Role::Guard => match rank {
            Rank::Elite => [Rounds, LookUp, Search, HoldExit, Assault],
            _ => [Rounds, Rounds, Search, Search, Assault],
        },
        Role::Sentry => [Post, LookUp, LookUp, HoldExit, HoldExit],
        Role::Sniper => [Post, Overwatch, Overwatch, Overwatch, Overwatch],
        Role::Officer => [Rounds, LookUp, Command, Command, Command],
        Role::Heavy => [Post, LookUp, HoldExit, HoldExit, Assault],
        Role::Civilian => [Rounds, LookUp, Flee, Panic, Panic],
        Role::Dog => [Rounds, LookUp, Search, Assault, Assault],
    }[l];
    if matches!(role, Role::Civilian | Role::Dog) {
        return Order { duty, gun: Gun::None, fire: Fire::Never, group: if role == Role::Dog { 2 } else { 1 } };
    }
    let gun = [Gun::Slung, if rank == Rank::Elite { Gun::Ready } else { Gun::Slung }, Gun::Ready, Gun::Up, Gun::Up][l];
    let fire = if level == Level::OpenFire { Fire::OnSight } else { Fire::AfterChallenge };
    let group = match (duty, rank) {
        (Search | Assault, Rank::Recruit) => 3,
        (Search | Assault, Rank::Regular) => 2,
        _ => 1,
    };
    Order { duty, gun, fire, group }
}

tunable!(GuardLaw, "alert", {
    calm_tempo = 1.15, 0.35, 1.3, "ratio", "guards at a calm post move faster (1 = wave 6; D32)";
    top_tempo = 1.15, 1.0, 1.3, "ratio", "guards move more hastily at red";
    k_tempo = 1.0, 0.5, 1.5, "x", "this garrison is more awake";
    sweep_deg = 35.0, 0.0, 60.0, "deg", "guards turn their heads further";
    panic = 0.35, 0.0, 0.8, "ratio", "more recruits lose their nerve at red";
    k_panic = 1.0, 0.0, 3.0, "x", "this garrison breaks sooner";
});

/// Chance 0..0.8 (civilians 1) that this man panics. Compare with ONE number 0..1 drawn per man at spawn, never drawn again.
pub fn panic01(level: Level, rank: Rank, role: Role, friends_down: u32, alone: bool, law: &GuardLaw) -> f32 {
    let heat = [0.0, 0.0, 0.0, 0.5, 1.0][level as usize];
    match role {
        Role::Civilian => return if level >= Level::Hunt { 1.0 } else { 0.0 },
        Role::Dog => return 0.0,
        _ => {}
    }
    let base = [1.0, 0.25, 0.0][rank as usize] * law.panic * law.k_panic;
    (base * heat * (1.0 + 0.4 * friends_down.min(4) as f32) * if alone { 1.4 } else { 1.0 }).clamp(0.0, 0.8)
}

/// Speed 0.3..1.3 of idle animation at scene alert `a`. Never slower than wave 6 when calm (D32), never falls as the alert rises, hasty at red.
/// Rounds on foot use `tempo.min(1.0)` until Hunt, for the walking speed and its clip together.
pub fn tempo(a: f32, rank: Rank, role: Role, law: &GuardLaw) -> f32 {
    let a = s01(a);
    let calm = if role == Role::Dog { 1.0 } else { law.calm_tempo + [-0.05, 0.0, 0.1][rank as usize] }.min(law.top_tempo);
    let mid = calm.max(1.0);
    let t = calm + (mid - calm) * smooth(a / ENTER[3]) + (law.top_tempo - mid) * smooth((a - ENTER[3]) / (1.0 - ENTER[3]));
    (t * law.k_tempo).clamp(0.3, 1.3)
}

/// Input 0..1 for MISSION's danger curve: nothing below Search, 1 at full red.
pub fn hostage_push(a: f32) -> f32 {
    smooth((s01(a) - ENTER[2]) / (1.0 - ENTER[2]))
}

/// What an ally is seen doing. `worth` = the scene value at which a man starts to do it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act { Nothing, LooksUp, Searches, Runs, Aims, LiesDown, Fires }

impl Act {
    pub const ALL: [Act; 7] = [Act::Nothing, Act::LooksUp, Act::Searches, Act::Runs, Act::Aims, Act::LiesDown, Act::Fires];
    pub fn worth(self) -> f32 {
        [0.0, 0.10, 0.35, 0.50, 0.65, 0.70, 0.90][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub act: Act,
    pub by: Rank,
    /// `lobe` toward the ally times the free line of sight, 0..1.
    pub clarity: f32,
    /// Seconds he has watched this act without a break.
    pub seen_s: f32,
}

tunable!(ContagionLaw, "alert", {
    keep = 0.85, 0.3, 0.95, "ratio", "more of a friend's fear jumps over";
    k_contagion = 1.0, 0.0, 2.0, "x", "this garrison copies more";
    see_min = 0.08, 0.02, 0.5, "ratio", "guards must see a friend more clearly to react to him";
    delay_s = 0.8, 0.2, 4.0, "s", "a guard takes longer to understand what a friend does";
    ramp_s = 0.6, 0.1, 4.0, "s", "the change comes more gently";
    tire_s = 20.0, 5.0, 90.0, "s", "the same sight worries him for longer";
    run_m_s = 5.0, 1.0, 15.0, "m/s", "news reaches far posts sooner without a radio";
});

/// Scene units 0..0.86: what he takes over from ONE ally he sees. Use the largest, not the sum. Always weaker than the value that
/// makes a man act so, hence a copy of a copy dies out and two men staring at each other calm down.
pub fn contagion(me: Rank, s: &Seen, law: &ContagionLaw) -> f32 {
    let c = s01(s.clarity);
    if c < law.see_min || !s.seen_s.is_finite() {
        return 0.0;
    }
    // Clear sight: the plain delay. At the limit of sight: twice as long.
    let delay = law.delay_s * [1.3, 1.0, 0.8][me as usize] * (2.0 - s01((c - law.see_min) / (1.0 - law.see_min)));
    let t = s.seen_s - delay;
    let trust = if s.by == Rank::Recruit && me != Rank::Recruit { 0.8 } else { 1.0 };
    let fresh = smooth(t / law.ramp_s) * (1.0 - smooth((t - law.tire_s) / law.tire_s));
    s.act.worth() * (law.keep * law.k_contagion).min(0.95) * trust * fresh
}

/// Seconds (0..60) until a post `dist_m` away knows a new scene level. Radio or alarm bell: only the delay.
pub fn word_s(dist_m: f32, radio: bool, law: &ContagionLaw) -> f32 {
    let d = if dist_m.is_nan() { 0.0 } else { dist_m.clamp(0.0, 1e4) };
    (law.delay_s + if radio { 0.0 } else { d / law.run_m_s }).min(60.0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Posture { #[default] Walks, Stands, Sits, Smokes, Searches, Aims }

impl Posture {
    pub const ALL: [Posture; 6] = [Posture::Walks, Posture::Stands, Posture::Sits, Posture::Smokes, Posture::Searches, Posture::Aims];
}

tunable!(ConeLaw, "alert", {
    near_half_deg = 55.0, 30.0, 80.0, "deg", "guards notice more beside them at close range";
    near_blur_deg = 35.0, 5.0, 45.0, "deg", "softer border of the near lobe";
    near_m = 14.0, 4.0, 25.0, "m", "the near lobe reaches further";
    far_half_deg = 25.0, 5.0, 45.0, "deg", "the far lobe is wider";
    far_blur_deg = 20.0, 3.0, 30.0, "deg", "softer border of the far lobe";
    far_m = 55.0, 20.0, 90.0, "m", "guards see further ahead";
    half_m = 11.0, 4.0, 30.0, "m", "distance hides the player less";
    k_width = 1.0, 0.4, 1.6, "x", "all cones of this level are wider";
    k_range = 1.0, 0.4, 1.6, "x", "all cones of this level are longer";
});

/// Half angles in degrees, ranges in metres in full light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone { pub near_half: f32, pub near_blur: f32, pub near_m: f32, pub far_half: f32, pub far_blur: f32, pub far_m: f32, pub half_m: f32 }

/// Nobody sees anything this far off his gaze, whatever the numbers: the way up from behind stays open.
pub const BACK_DEG: f32 = 120.0;

/// Regular guard on his feet = 1 everywhere, so on his line of gaze he sees exactly what wave 6 sees.
pub fn cone(role: Role, rank: Rank, posture: Posture, law: &ConeLaw) -> Cone {
    // near angle, near range, far angle, far range
    let r: [f32; 4] = match role {
        Role::Guard => [1.0, 1.0, 1.0, 1.0],
        Role::Sentry => [1.15, 1.0, 1.1, 1.1],
        Role::Sniper => [0.6, 0.7, 0.35, 1.5],
        Role::Officer => [1.1, 1.15, 1.0, 1.0],
        Role::Heavy => [0.75, 0.9, 0.8, 0.95],
        Role::Civilian => [1.0, 0.9, 0.8, 0.7],
        Role::Dog => [1.6, 1.0, 1.3, 0.55],
    };
    let p: [f32; 4] = match posture {
        Posture::Walks | Posture::Stands => [1.0, 1.0, 1.0, 1.0],
        Posture::Sits => [0.85, 0.9, 0.9, 0.7],
        Posture::Smokes => [0.6, 0.8, 0.7, 0.6],
        Posture::Searches => [1.15, 1.1, 1.25, 1.0],
        Posture::Aims => [0.55, 0.8, 0.5, 1.15],
    };
    let k = [0.85, 1.0, 1.2][rank as usize] * law.k_range;
    Cone {
        near_half: (law.near_half_deg * r[0] * p[0] * law.k_width).min(100.0),
        near_blur: law.near_blur_deg,
        near_m: (law.near_m * r[1] * p[1] * k).max(1.0),
        far_half: (law.far_half_deg * r[2] * p[2] * law.k_width).min(90.0),
        far_blur: law.far_blur_deg * r[2] * p[2],
        far_m: (law.far_m * r[3] * p[3] * k).max(1.0),
        half_m: law.half_m,
    }
}

/// 0..1: how well he sees a point `off_deg` from his gaze at `dist_m` in `light` 0..1. Never rises with angle or distance, falls with
/// darkness. Replaces `acuity * distance_falloff` in `co_ai::senses::see_with`; walls, smoke and body size stay there.
pub fn lobe(c: &Cone, off_deg: f32, dist_m: f32, light: f32) -> f32 {
    if !off_deg.is_finite() || !dist_m.is_finite() || off_deg.abs() >= BACK_DEG {
        return 0.0;
    }
    let (off, d, light) = (off_deg.abs(), dist_m.max(0.0), s01(light));
    let edge = |half: f32, blur: f32| 1.0 - smooth((off - half) / (blur.min(BACK_DEG - half)).max(1.0));
    let dim = 0.2 + 0.8 * light;
    let half = c.half_m.max(0.1) * dim.max(0.5);
    let fall = |r: f32| if d >= r { 0.0 } else { (1.0 - (d / r).powi(4)) / (1.0 + (d / half).powi(2)) };
    let near = edge(c.near_half, c.near_blur) * fall(c.near_m * (0.5 + 0.5 * light));
    let far = edge(c.far_half, c.far_blur) * fall(c.far_m * dim);
    s01(near.max(far))
}

/// Head turn in degrees, within +-1.5 `sweep_deg`. Advance `phase` (turns) yourself by `dt * tempo / 6 s`: a changed tempo then never jumps.
pub fn gaze_sweep(phase: f32, role: Role, posture: Posture, law: &GuardLaw) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let k = match (posture, role) {
        (Posture::Aims, _) => 0.1,
        (Posture::Searches, _) => 1.5,
        (_, Role::Sentry) => 1.3,
        (_, Role::Sniper) => 0.35,
        (Posture::Smokes, _) => 0.4,
        _ => 1.0,
    };
    let t = std::f32::consts::TAU * phase.rem_euclid(5.0);
    law.sweep_deg * k * (0.7 * t.sin() + 0.3 * (1.6 * t).sin())
}

pub struct Signature { pub posture: &'static str, pub gear: &'static str, pub habit: &'static str, pub mark: &'static str }

/// Base for STYLE, which varies the gear by level. `mark` is the drawn sign over him when he notices.
pub fn signature(role: Role) -> Signature {
    let s = |posture, gear, habit, mark| Signature { posture, gear, habit, mark };
    match role {
        Role::Guard => s("weight on one leg", "rifle on its sling", "kicks a stone, then walks on", "short tick strokes"),
        Role::Sentry => s("straight, feet apart", "lamp or whistle on the chest", "looks left, looks right, checks his watch", "two arcs, left and right"),
        Role::Sniper => s("low behind the edge", "long barrel over the parapet", "wipes the lens, one glint", "one thin long line"),
        Role::Officer => s("hands behind his back", "peaked cap, map case", "points, others move", "a pointing-hand stamp"),
        Role::Heavy => s("wide, leaning back", "belt of rounds across the chest", "shifts the gun to the other shoulder", "thick black block"),
        Role::Civilian => s("small, arms close", "bag or tool in the hand", "hums, looks at the ground", "wobbly line"),
        Role::Dog => s("nose down", "collar and leash", "stops, one paw up, ears to you", "spiked ruff"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::sweep;

    /// Seconds to fall from full to nothing.
    fn cool(law: &AlertLaw) -> f32 {
        let mut s = SceneAlert { a: 1.0, quiet_s: 0.0 };
        let mut t = 0.0;
        while s.a > 0.0 && t < 4000.0 {
            let before = s.a;
            s.step(1.0 / 30.0, 0.0, law);
            assert!(s.a.is_finite() && s.a <= before, "never rises while hidden");
            t += 1.0 / 30.0;
        }
        t
    }

    #[test]
    fn it_always_ends_for_every_bound() {
        sweep::<AlertLaw>(|law, who| {
            let t = cool(law);
            assert!(t < 4000.0, "{who}: still alert after {t} s");
        });
        println!("ALERT full to calm with defaults: {:.1} s", cool(&AlertLaw::default()));
    }

    #[test]
    fn loss_grows_with_level_and_inside_the_band() {
        let law = AlertLaw::default();
        for l in &Level::ALL[1..] {
            let (lo, hi) = l.band();
            assert!(fall_rate(hi - 1e-3, &law) > fall_rate(lo + 1e-3, &law));
        }
        for w in Level::ALL[1..].windows(2) {
            let mid = |l: Level| 0.5 * (l.band().0 + l.band().1);
            assert!(fall_rate(mid(w[1]), &law) > fall_rate(mid(w[0]), &law));
        }
    }

    #[test]
    fn rise_is_bounded_by_what_the_guards_know() {
        let mut s = SceneAlert::default();
        for _ in 0..600 {
            s.step(1.0 / 60.0, 0.5, &AlertLaw::default());
        }
        assert!((s.a - 0.5).abs() < 1e-6);
        assert_eq!(s.level(), Level::Search);
        s.step(f32::NAN, f32::NAN, &AlertLaw::default());
        assert!(s.a.is_finite());
    }

    fn said(own: f32, combat: bool) -> Report {
        Report { own, combat, age_s: 0.0, told_s: 99.0 }
    }

    #[test]
    fn a_weak_report_lets_red_sink_to_its_own_band() {
        let (mut s, law) = (SceneAlert { a: 1.0, quiet_s: 0.0 }, AlertLaw::default());
        (0..9000).for_each(|_| s.step(1.0 / 30.0, 0.2, &law));
        // It rests where the report is worth the band again.
        assert!(s.a >= 0.2 && s.level() == Level::Noticed, "{s:?}");
    }

    #[test]
    fn many_unsure_men_weigh_less_than_one_sure_man() {
        sweep::<PressureLaw>(|law, who| {
            let sure = pressure(&[said(1.0, true)], law);
            assert_eq!(sure, 1.0, "{who}");
            for own in [0.1, 0.3, 0.5, 0.62] {
                let (one, crowd) = (pressure(&[said(own, false)], law), pressure(&[said(own, false); 60], law));
                assert!(one <= crowd && crowd <= 0.75 && crowd < sure, "{who}: {own} -> {one} {crowd}");
            }
            assert!(pressure(&[said(0.99, false); 60], law) < ENTER[4], "{who}: red without a fight");
            let hushed = pressure(&[Report { told_s: 0.0, ..said(1.0, true) }], law);
            assert!(hushed <= sure && hushed >= law.lone - 1e-6, "{who}");
            assert_eq!(pressure(&[Report { age_s: f32::NAN, ..said(1.0, true) }], law), 0.0);
        });
    }

    #[test]
    fn own_states_land_on_scene_thresholds_and_back() {
        for (o, e) in OWN_ENTER.iter().zip(ENTER) {
            assert!((to_scene(*o) - e).abs() < 1e-6 && (to_own(e) - o).abs() < 1e-6);
        }
        (0..=90).for_each(|i| assert!((to_scene(to_own(i as f32 / 100.0)) - i as f32 / 100.0).abs() < 1e-5));
    }

    #[test]
    fn the_level_never_flickers_and_always_ends() {
        sweep::<AlertLaw>(|law, who| {
            let (mut l, mut n) = (Latch::default(), 0);
            for i in 0..1000 {
                n += l.step(0.65 + if i % 2 == 0 { 0.0 } else { -1e-4 }, 0.02, law).is_some() as u32;
            }
            assert!(law.margin == 0.0 || n == 1, "{who}: {n} changes");
            for _ in 0..2000 { l.step(0.0, 0.05, law); }
            assert_eq!(l.level, Level::Calm, "{who}");
        });
    }

    #[test]
    fn the_table_escalates_and_the_unarmed_never_fire() {
        for role in Role::ALL {
            for rank in Rank::ALL {
                let rows = Level::ALL.map(|l| order(l, rank, role));
                for w in rows.windows(2) {
                    assert!(w[1].gun >= w[0].gun && w[1].fire >= w[0].fire, "{role:?} {rank:?}");
                }
                let armed = !matches!(role, Role::Civilian | Role::Dog);
                assert_eq!(rows[4].fire == Fire::OnSight, armed);
                assert!(rows[..4].iter().all(|r| r.fire != Fire::OnSight), "a challenge before red");
                assert!(matches!(rows[0].duty, Duty::Rounds | Duty::Post));
            }
        }
        sweep::<GuardLaw>(|law, _| {
            for l in Level::ALL {
                let p = |r| panic01(l, r, Role::Guard, 9, true, law);
                assert!(p(Rank::Elite) == 0.0 && p(Rank::Regular) <= p(Rank::Recruit) && p(Rank::Recruit) <= 0.8);
            }
        });
    }

    /// Eight men in a ring, everyone sees everyone. One is frightened for 5 s. Alone with each other they must calm down.
    #[test]
    fn fear_spreads_and_then_dies_out() {
        sweep::<ContagionLaw>(|law, who| {
            let show = |a: f32| Act::ALL.into_iter().filter(|x| *x != Act::LiesDown && a >= x.worth()).last().unwrap();
            let (mut a, mut act, mut since, mut peak) = ([0.0f32; 8], [Act::Nothing; 8], [0.0f32; 8], 0.0f32);
            for f in 0..(400 * 20) {
                let now = a;
                for i in 0..8 {
                    if show(now[i]) != act[i] {
                        (act[i], since[i]) = (show(now[i]), 0.0);
                    }
                    since[i] += 0.05;
                }
                for i in 0..8 {
                    let c = (0..8).filter(|j| *j != i).map(|j| contagion(Rank::Regular, &Seen { act: act[j], by: Rank::Regular, clarity: 1.0, seen_s: since[j] }, law));
                    a[i] = (now[i] - 0.05 * 0.05).max(c.fold(0.0, f32::max));
                }
                if f < 100 { a[0] = 0.95 }
                peak = peak.max(a[1]);
            }
            assert!(peak <= 0.95 * 0.95 && a.iter().all(|x| *x < 0.01), "{who}: peak {peak} end {a:?}");
            assert!(law.k_contagion < 0.5 || law.delay_s > 3.0 || peak > 0.2, "{who}: nobody noticed, {peak}");
        });
    }

    #[test]
    fn he_must_see_him_and_it_takes_a_moment() {
        let s = |clarity, seen_s| contagion(Rank::Regular, &Seen { act: Act::Aims, by: Rank::Elite, clarity, seen_s }, &ContagionLaw::default());
        assert_eq!((s(0.0, 9.0), s(1.0, 0.7), s(f32::NAN, 9.0), s(1.0, f32::NAN)), (0.0, 0.0, 0.0, 0.0));
        assert!(s(1.0, 1.5) > 0.5 && s(0.1, 1.5) == 0.0 && s(0.1, 3.0) > 0.5);
    }

    #[test]
    fn cones_are_bounded_monotone_blind_behind_and_all_different() {
        sweep::<ConeLaw>(|law, who| {
            for role in Role::ALL {
                for (rank, posture) in Rank::ALL.into_iter().flat_map(|r| Posture::ALL.map(|p| (r, p))) {
                    let c = cone(role, rank, posture, law);
                    for light in [0.0, 0.3, 1.0] {
                        for i in 0..=18 {
                            let mut last = 1.0;
                            for j in 0..=40 {
                                let (off, d) = (i as f32 * 10.0, j as f32 * 5.0);
                                let v = lobe(&c, off, d, light);
                                assert!((0.0..=1.0).contains(&v) && v <= last + 1e-6, "{who} {role:?} {off} {d}: {v}");
                                assert!(off < BACK_DEG || v == 0.0, "{who} {role:?} sees behind");
                                assert!(lobe(&c, off + 5.0, d, light) <= v + 1e-6 && lobe(&c, off, d, light * 0.5) <= v + 1e-6, "{who}");
                                last = v;
                            }
                        }
                    }
                }
            }
        });
        let area = |r: Role| -> f32 {
            let c = cone(r, Rank::Regular, Posture::Walks, &ConeLaw::default());
            (0..120).flat_map(|o| (0..90).map(move |d| (o as f32, d as f32))).map(|(o, d)| lobe(&c, o, d, 1.0) * d).sum()
        };
        let mut all = Role::ALL.map(area);
        println!("ALERT cone weights {all:.0?}");
        all.sort_by(f32::total_cmp);
        assert!(all.windows(2).all(|w| w[1] > w[0] * 1.02), "two roles see alike: {all:?}");
    }

    /// Port of `VisionParams::distance_falloff` (co_ai/senses.rs, read 28 Dec): straight ahead nothing changes for a Regular guard.
    #[test]
    fn straight_ahead_equals_wave_6() {
        let c = cone(Role::Guard, Rank::Regular, Posture::Walks, &ConeLaw::default());
        for light in [0.1, 0.45, 1.0] {
            let range = 55.0 * (0.2 + 0.8 * light);
            for d in 0..60 {
                let d = d as f32;
                let old = if d >= range { 0.0 } else { (1.0 - (d / range).powi(4)) / (1.0 + (d / (11.0 * (range / 55.0).max(0.5))).powi(2)) };
                assert!((lobe(&c, 0.0, d, light) - old).abs() < 1e-5, "{light} {d}");
            }
        }
    }

    #[test]
    fn calm_men_are_slow_and_nothing_jumps() {
        sweep::<GuardLaw>(|law, who| {
            for (role, rank) in Role::ALL.into_iter().flat_map(|r| Rank::ALL.map(|k| (r, k))) {
                for i in 0..1000 {
                    let (a, b) = (tempo(i as f32 / 1000.0, rank, role, law), tempo((i + 1) as f32 / 1000.0, rank, role, law));
                    assert!((0.3..=1.3).contains(&a) && b >= a - 1e-6 && b - a < 0.01, "{who}");
                    let g = gaze_sweep(i as f32 * 0.037, role, Posture::Searches, law);
                    assert!(g.abs() <= 1.5 * law.sweep_deg + 1e-3, "{who}: {g}");
                }
            }
        });
        let g = GuardLaw::default();
        assert!([Rank::Recruit, Rank::Regular, Rank::Elite].iter().all(|r| [Role::Guard, Role::Sentry, Role::Dog].iter().all(|o| tempo(0.0, *r, *o, &g) >= 1.0)), "D32: calm guards are not slower than wave 6");
        assert!( hostage_push(0.34) == 0.0 && hostage_push(1.0) == 1.0);
        assert!(tempo(f32::NAN, Rank::Regular, Role::Guard, &g).is_finite() && word_s(f32::NAN, false, &ContagionLaw::default()) <= 60.0);
        assert!((gaze_sweep(4.9999, Role::Guard, Posture::Walks, &g) - gaze_sweep(5.0, Role::Guard, Posture::Walks, &g)).abs() < 0.1);
    }

    /// Scene -> orders -> what guards show -> contagion -> own level -> reports -> scene. Seconds from the end of a 10 s fight to Calm.
    fn loop_after_a_fight(copies_report: bool, cl: &ContagionLaw) -> f32 {
        let (al, pl) = (AlertLaw::default(), PressureLaw::default());
        let (mut s, mut latch) = (SceneAlert::default(), Latch::default());
        let (mut own, mut ally, mut act, mut since) = ([0.0f32; 8], [false; 8], [Act::Nothing; 8], [0.0f32; 8]);
        for f in 0..(1000 * 20) {
            let fight = f < 200;
            for i in 0..8 {
                // The gun he carries by order is what the others see.
                let l = latch.level.max(Level::of(to_scene(own[i])));
                let shows = match order(l, Rank::Regular, Role::Guard).gun { Gun::Up => Act::Aims, Gun::Ready => Act::Searches, _ => Act::Nothing };
                if shows != act[i] { (act[i], since[i]) = (shows, 0.0) }
                since[i] += 0.05;
            }
            for i in 0..8 {
                let c = (0..8).filter(|j| *j != i).map(|j| contagion(Rank::Regular, &Seen { act: act[j], by: Rank::Regular, clarity: 1.0, seen_s: since[j] }, cl)).fold(0.0, f32::max);
                // `Mind::step`: a call from an ally lifts him to 0.7 at most; without news he loses 0.06 per second.
                let c = to_own(c).min(0.7);
                own[i] = (own[i] - 0.003).max(0.0);
                if c > own[i] { (own[i], ally[i]) = (c, true) }
            }
            if fight { (own[0], ally[0]) = (1.0, false) }
            let r: Vec<Report> = (0..8).filter(|i| own[*i] > 0.25 && (copies_report || !ally[*i])).filter(|i| fight || ally[*i])
                .map(|i| Report { own: own[i], combat: fight && i == 0, age_s: 0.0, told_s: 9.0 }).collect();
            s.step(0.05, pressure(&r, &pl), &al);
            latch.step(s.a, 0.05, &al);
            if !fight && latch.level == Level::Calm { return (f - 200) as f32 * 0.05 }
        }
        f32::INFINITY
    }

    #[test]
    fn the_whole_loop_calms_down() {
        let d = ContagionLaw::default();
        let (right, wrong) = (loop_after_a_fight(false, &d), loop_after_a_fight(true, &d));
        println!("ALERT fight to calm: {right:.1} s; if men who only copy also report: {wrong:.1} s");
        assert!(right < 60.0 && wrong > right, "{right} {wrong}");
        sweep::<ContagionLaw>(|law, who| assert!(loop_after_a_fight(false, law) < 60.0, "{who}"));
    }
}
