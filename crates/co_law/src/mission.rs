//! MISSION: clocks that can be missed (H1), a hostage in danger (H2), secrets (H3), a briefing map that may be wrong (B9).
//! Rule of the lane: failing changes the mission. Only the agent's own death (or giving up) ends it.
//! Places are metres in level coordinates (x, y, z) copied from `co_world/src/maps`; `anchor` quotes the map code, the sheet looks it up.
use crate::alert::hostage_push;
use crate::tunable;

fn s01(x: f32) -> f32 {
    if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 }
}
/// Seconds of one step: 0 for nonsense, never above a quarter second (as in `alert`).
fn step_s(dt: f32) -> f32 {
    if dt.is_finite() { dt.clamp(0.0, 0.25) } else { 0.0 }
}
fn metres(x: f32) -> f32 {
    if x.is_finite() { x.clamp(0.0, 5000.0) } else { 0.0 }
}

// ---- H1: clocks
tunable!(ClockLaw, "clock", {
    pace_mps = 2.0, 1.0, 2.6, "m/s", "clocks for sneaking become shorter";
    hurry_mps = 4.0, 2.6, 4.6, "m/s", "clocks that start with the alarm become shorter";
    slack = 1.4, 1.1, 3.0, "ratio", "more spare time on every clock";
    k_time = 1.0, 0.8, 2.0, "x", "this level gives more time";
    min_s = 90.0, 45.0, 120.0, "s", "no clock is shorter than this";
    max_s = 300.0, 120.0, 900.0, "s", "the longest clock grows";
    last_s = 10.0, 5.0, 20.0, "s", "the red, loud end of a clock starts earlier";
});

/// Seconds a clock must give, `min_s..=max_s`: the way at a steady pace plus the work, with slack.
/// `hurry` = the clock starts with the alarm, so nobody sneaks any more.
pub fn fair_total_s(way_m: f32, work_s: f32, hurry: bool, law: &ClockLaw) -> f32 {
    let pace = if hurry { law.hurry_mps } else { law.pace_mps };
    let work = if work_s.is_finite() { work_s.clamp(0.0, 600.0) } else { 0.0 };
    (law.slack * law.k_time * (metres(way_m) / pace + work)).clamp(law.min_s, law.max_s)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClockState {
    /// Drawn on the map sheet, not yet moving.
    #[default]
    Waiting,
    Running,
    /// Done in time, or another act took the danger away (a jammed crane loads nothing).
    Kept,
    Missed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    pub total_s: f32,
    pub left_s: f32,
    pub state: ClockState,
}

impl Clock {
    pub fn new(total_s: f32) -> Clock {
        let t = if total_s.is_finite() { total_s.clamp(1.0, 3600.0) } else { 60.0 };
        Clock { total_s: t, left_s: t, state: ClockState::Waiting }
    }
    /// Returns the new state in the step where it changes. Work finished in the very step the clock runs out counts.
    pub fn step(&mut self, dt: f32, started: bool, done: bool) -> Option<ClockState> {
        let next = match self.state {
            ClockState::Waiting | ClockState::Running if done => ClockState::Kept,
            ClockState::Waiting if started => ClockState::Running,
            ClockState::Running => {
                self.left_s = if self.left_s.is_finite() { (self.left_s - step_s(dt)).max(0.0) } else { 0.0 };
                if self.left_s > 0.0 { return None }
                ClockState::Missed
            }
            _ => return None,
        };
        self.state = next;
        Some(next)
    }
    /// Share of the pie still white, 0..1.
    pub fn left01(&self) -> f32 {
        s01(self.left_s / self.total_s)
    }
    /// Share used up, 0..1, for the hostage law. A clock that was kept, or has not begun, presses nobody.
    pub fn used01(&self) -> f32 {
        if matches!(self.state, ClockState::Running | ClockState::Missed) { 1.0 - self.left01() } else { 0.0 }
    }
    /// How loud the drawing is: 0 waiting or over, 1 running, 2 under half, 3 under a quarter, 4 last seconds.
    pub fn beat(&self, law: &ClockLaw) -> u8 {
        if self.state != ClockState::Running { return 0 }
        if self.left_s <= law.last_s { return 4 }
        let u = self.left01();
        if u <= 0.25 { 3 } else if u <= 0.5 { 2 } else { 1 }
    }
}

// ---- H2: the hostage
tunable!(HostageLaw, "hostage", {
    calm_per_s = 0.001, 0.0, 0.01, "1/s", "danger creeps up even in a quiet scene";
    clock_per_s = 0.012, 0.0, 0.05, "1/s", "the end of the clock presses harder";
    alert_per_s = 0.035, 0.01, 0.10, "1/s", "a loud scene kills him sooner";
    k_danger = 1.0, 0.25, 3.0, "x", "this captor is quicker to shoot";
    fall_per_s = 0.02, 0.0, 0.10, "1/s", "danger eases sooner once the scene is quiet";
    gap_s = 4.0, 2.5, 12.0, "s", "more time between two warnings and before the shot";
    shock = 0.10, 0.0, 0.30, "ratio", "a gunshot nearby frightens the captor more";
    shock_max = 0.30, 0.0, 0.50, "ratio", "a whole gunfight nearby counts for more";
    back = 0.05, 0.02, 0.10, "ratio", "a warning is taken back later";
    ease_s = 12.0, 5.0, 30.0, "s", "the captor stays on edge longer after the last fright";
});

/// Danger at which the three warnings begin, then the shot.
pub const WARN: [f32; 4] = [0.40, 0.65, 0.88, 1.0];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    #[default]
    Held,
    /// The captor looks at his watch and hauls him to his knees. Word: a barked order.
    Warn1,
    /// Pistol out, slide drawn. Word: KLIK.
    Warn2,
    /// Muzzle at the head, he counts to three aloud.
    Warn3,
    Executed,
    Freed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hostage {
    /// 0..1.
    pub danger: f32,
    pub stage: Stage,
    /// Fright not yet turned into danger, 0..=`shock_max`: a shock is quick, but it cannot jump over a warning, and a
    /// gunfight that is over does not doom him.
    pub fright: f32,
    /// Seconds since anything pushed him, 0..=1000. Warnings are taken back only after `ease_s` of this.
    pub calm_s: f32,
}

/// What the scene does to him in this step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scene {
    /// `SceneAlert.a`.
    pub alert: f32,
    /// Share of the clock used up, 0 without a clock.
    pub clock01: f32,
    /// Gunshots and blasts within earshot of the captor since the last step.
    pub shocks: u32,
    /// The captor is alive, awake, on his feet and at the hostage.
    pub captor: bool,
    pub freed: bool,
}

/// Danger gained per second by the scene alone, >= 0: quiet + end of the clock + loud scene.
pub fn danger_rate(alert: f32, clock01: f32, law: &HostageLaw) -> f32 {
    let c = s01(clock01);
    law.k_danger * (law.calm_per_s + law.clock_per_s * c * c * c + law.alert_per_s * hostage_push(s01(alert)))
}

/// Most danger per second at `danger`: every band lasts at least `gap_s`.
fn cap(danger: f32, law: &HostageLaw) -> f32 {
    let i = WARN.iter().position(|w| danger < *w).unwrap_or(3);
    (WARN[i] - if i == 0 { 0.0 } else { WARN[i - 1] }) / law.gap_s
}

impl Hostage {
    /// Returns the new stage in the step where it changes. Executed and Freed are final.
    pub fn step(&mut self, dt: f32, s: &Scene, law: &HostageLaw) -> Option<Stage> {
        if self.stage >= Stage::Executed { return None }
        if s.freed {
            self.stage = Stage::Freed;
            return Some(Stage::Freed);
        }
        let dt = step_s(dt);
        self.danger = s01(self.danger);
        self.fright = if s.captor { (s01(self.fright) + law.shock * s.shocks.min(20) as f32).min(law.shock_max) } else { 0.0 };
        let quiet = hostage_push(s01(s.alert)) <= 0.0 && self.fright <= 0.0 && s01(s.clock01) < 0.5;
        // A quiet scene rests below the first warning: hiding well is never punished.
        let (relax, rest) = (!s.captor || quiet, if s.captor { WARN[0] - 2.0 * law.back } else { 0.0 });
        self.calm_s = if relax { (metres(self.calm_s) + dt).min(1000.0) } else { 0.0 };
        if relax && self.danger > rest {
            self.danger = (self.danger - law.fall_per_s * dt).max(rest);
        } else {
            let push = danger_rate(s.alert, s.clock01, law) * dt;
            let gain = (push + self.fright).min(cap(self.danger, law) * dt);
            self.fright = (self.fright - (gain - push).max(0.0)).max(0.0);
            // Never past the start of the next warning in one step.
            let next = if relax { rest } else { WARN.iter().copied().find(|w| self.danger < *w).unwrap_or(1.0) };
            self.danger = (self.danger + gain).min(next);
        }
        let now = match self.danger {
            d if d >= WARN[3] => Stage::Executed,
            d if d >= WARN[2] => Stage::Warn3,
            d if d >= WARN[1] => Stage::Warn2,
            d if d >= WARN[0] => Stage::Warn1,
            _ => Stage::Held,
        };
        // Up at once; down only when well below the line AND after a real rest, so a warning does not flicker.
        let hold = now < self.stage && (self.calm_s < law.ease_s || self.danger > WARN[self.stage as usize - 1] - law.back);
        if now == self.stage || hold { return None }
        self.stage = now;
        Some(now)
    }
    /// Seconds the player still has at the very least, 0 when it is over.
    pub fn least_s(&self, law: &HostageLaw) -> f32 {
        if self.stage >= Stage::Executed { return 0.0 }
        let d = s01(self.danger);
        let (mut lo, mut t) = (0.0, 0.0);
        for w in WARN {
            t += (w - d.max(lo)).max(0.0) / (w - lo) * law.gap_s;
            lo = w;
        }
        t
    }
}

// ---- what failing changes
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// The thing is now somewhere else; same objective, new place.
    Moves { to: Place, why: &'static str },
    /// This objective is lost; that optional one must now be done instead.
    Promotes { objective: u32, why: &'static str },
    /// One more step first, then the old place.
    Adds { at: Place, why: &'static str },
    /// Points and a line in the debrief: for optional objectives only.
    Costs { why: &'static str },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obj {
    pub id: u32,
    pub required: bool,
    pub done: bool,
    pub lost: bool,
}

/// Applies a miss or a death. Afterwards no lost objective is still required, so the exit can always open.
pub fn apply(objs: &mut [Obj], id: u32, change: &Change) {
    let was = objs.iter().any(|o| o.id == id && o.required && !o.done);
    for o in objs.iter_mut().filter(|o| !o.done) {
        match change {
            Change::Promotes { objective, .. } if o.id == *objective && !o.lost => o.required |= was,
            Change::Promotes { .. } | Change::Costs { .. } if o.id == id => (o.lost, o.required) = (true, false),
            _ => {}
        }
    }
}
/// The exit can still open: something is asked, and nothing asked is lost.
pub fn completable(objs: &[Obj]) -> bool {
    objs.iter().any(|o| o.required) && !objs.iter().any(|o| o.required && o.lost)
}

// ---- B9: the briefing map
tunable!(IntelLaw, "intel", {
    ask_below = 0.7, 0.6, 0.9, "ratio", "more marks on the sketch carry a question mark";
    look_s = 0.6, 0.2, 2.0, "s", "the player must look longer before the map is corrected";
    see_m = 18.0, 6.0, 40.0, "m", "places are recognised from further away";
    touch_m = 2.5, 1.0, 4.0, "m", "standing near is enough from further away";
    ink_s = 0.9, 0.3, 3.0, "s", "the correcting pen moves slower";
    wobble_px = 5.0, 0.0, 9.0, "px", "doubtful lines shake more";
    circle_m = 14.0, 6.0, 30.0, "m", "the search circle after a wrong mark is wider";
    detour_m = 40.0, 15.0, 80.0, "m", "a lie may cost a longer way before its circle is on the briefing";
});

/// One thing on the sketch. `real == drawn` for a true mark; the player is never told which kind it is, only `trust`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub drawn: [f32; 3],
    pub real: [f32; 3],
    /// How sure the source was, 0..1. Always printed as line quality.
    pub trust: f32,
    /// 0..1: the drawn place has been looked at / the real place has been looked at.
    pub checked: f32,
    pub found: f32,
    /// Pen strokes on the paper, 0..1: crossing out / inking the truth.
    pub strike: f32,
    pub ink: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shown {
    /// The marker stands at the drawn place, with this certainty 0..1.
    Drawn([f32; 3], f32),
    /// The drawn place was empty: search inside this circle (centre, radius).
    Circle([f32; 3], f32),
    Real([f32; 3]),
}

pub fn gap(a: [f32; 3], b: [f32; 3]) -> f32 {
    metres((0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum::<f32>().sqrt())
}

impl Mark {
    pub fn new(drawn: [f32; 3], real: [f32; 3], trust: f32) -> Mark {
        Mark { drawn, real, trust: s01(trust), checked: 0.0, found: 0.0, strike: 0.0, ink: 0.0 }
    }
    pub fn lies(&self) -> bool {
        self.drawn != self.real
    }
    /// Per place: (distance in metres, clear line from the eye). A paper or an overheard guard sets `told`.
    pub fn step(&mut self, dt: f32, drawn: (f32, bool), real: (f32, bool), told: bool, law: &IntelLaw) {
        let dt = step_s(dt);
        let look = |(m, sees): (f32, bool)| m.is_finite() && (m <= law.touch_m || sees && m <= law.see_m);
        let grow = |x: f32, on: bool, s: f32| s01(s01(x) + if on { dt / s } else { 0.0 });
        self.checked = grow(self.checked, look(drawn), law.look_s);
        self.found = if told { 1.0 } else { grow(self.found, look(real), law.look_s) };
        let (known, empty) = (self.found >= 1.0, self.lies() && (self.checked >= 1.0 || self.found >= 1.0));
        self.strike = grow(self.strike, empty, law.ink_s);
        // First the wrong line goes, then the right one comes.
        self.ink = grow(self.ink, known && (!self.lies() || self.strike >= 1.0), law.ink_s);
    }
    /// 0..1: the source's word, then what the player saw himself.
    pub fn certainty(&self) -> f32 {
        let t = s01(self.trust);
        t + (1.0 - t) * s01(self.found)
    }
    /// Where to search (centre, radius): the red circle, and the faint pencil one of a `hinted` lie before that. Off centre by
    /// 0.6 of the radius, on a side that differs from mark to mark: neither the middle nor a habit gives the place away.
    pub fn search(&self, law: &IntelLaw) -> ([f32; 3], f32) {
        let a = s01((self.real[0] * 0.618 + self.real[2] * 0.755 + self.drawn[0] * 0.57).rem_euclid(1.0)) * std::f32::consts::TAU;
        let [x, y, z] = self.real;
        ([x + 0.6 * law.circle_m * a.cos(), y, z + 0.6 * law.circle_m * a.sin()], law.circle_m)
    }
    /// What radar, TAB sheet and the floating marker may point at.
    pub fn shown(&self, law: &IntelLaw) -> Shown {
        if self.found >= 1.0 { return Shown::Real(self.real) }
        if !(self.lies() && self.checked >= 1.0) { return Shown::Drawn(self.drawn, self.certainty()) }
        let (c, r) = self.search(law);
        Shown::Circle(c, r)
    }
    /// (shake in pixels, part of the line that is gap 0..0.5, question mark).
    pub fn pencil(&self, law: &IntelLaw) -> (f32, f32, bool) {
        let doubt = 1.0 - self.certainty();
        (law.wobble_px * doubt, 0.5 * doubt, self.certainty() < law.ask_below)
    }
}

/// B9's promise: a wrong mark always looks doubtful, and one that costs a long way has a second, faint "?" circle (`Mark::search`).
pub fn fair(trust: f32, detour_m: f32, hinted: bool, law: &IntelLaw) -> bool {
    s01(trust) < law.ask_below && detour_m.is_finite() && (detour_m <= law.detour_m || hinted)
}

// ---- H3: secrets
tunable!(SecretLaw, "secret", {
    chalk_m = 7.0, 3.5, 15.0, "m", "the chalk sign shows from further away";
    full_m = 2.5, 1.0, 3.0, "m", "the chalk sign is complete from further away";
    k_chalk = 1.0, 0.3, 1.5, "x", "this level draws its signs stronger";
});

/// Strength of the small drawn sign beside a secret, 0..1. Never on the radar: only the eye finds it.
pub fn chalk(dist_m: f32, sees: bool, law: &SecretLaw) -> f32 {
    if !sees || !dist_m.is_finite() { return 0.0 }
    let u = s01((law.chalk_m - dist_m) / (law.chalk_m - law.full_m).max(0.1));
    s01(law.k_chalk * u * u * (3.0 - 2.0 * u))
}

// ---- the proposal, one row per campaign level (reasons: docs/wave7/spec/MISSION.md)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub name: &'static str,
    pub at: [f32; 3],
    /// The room or deck it lies in: x0, z0, x1, z1.
    pub room: [f32; 4],
    /// Text that stands in this level's map file today.
    pub anchor: &'static str,
}
const fn place(name: &'static str, at: [f32; 3], room: [f32; 4], anchor: &'static str) -> Place {
    Place { name, at, room, anchor }
}
/// `way_m` = way from the start of the clock to the work, measured on the level's scripted route, without any detour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timed {
    /// Objective id; 0 = the exit; 8990 = wave 6's bomb case.
    pub objective: u32,
    pub starts: &'static str,
    pub way_m: f32,
    pub work_s: f32,
    pub hurry: bool,
    /// A clock that exists already keeps its own time.
    pub fixed_s: Option<f32>,
    /// Doing this other objective stops the clock for good.
    pub saved_by: Option<u32>,
    pub miss: Change,
}
/// `captor` = index in the level's bot list, the man who stands nearest today.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Captive {
    pub objective: u32,
    pub at: [f32; 3],
    pub captor: usize,
    pub dies: Change,
}
/// `detour_m` is an estimate from the plan, `hinted` = the search circle is on the briefing map already, faint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lie {
    /// 0 = no objective hangs on it.
    pub objective: u32,
    pub says: &'static str,
    pub drawn: [f32; 3],
    pub real: [f32; 3],
    pub anchor: &'static str,
    pub detour_m: f32,
    pub hinted: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stakes {
    pub level: u32,
    /// (objective id, required) as in `co_world::missions`.
    pub asks: &'static [(u32, bool)],
    pub timed: Timed,
    pub captive: Option<Captive>,
    pub secrets: &'static [Place],
    pub lie: Lie,
}
impl Stakes {
    /// Seconds on this level's clock. A lie about the same objective adds its detour.
    pub fn total_s(&self, law: &ClockLaw) -> f32 {
        let extra = if self.lie.objective == self.timed.objective { self.lie.detour_m } else { 0.0 };
        self.timed.fixed_s.unwrap_or_else(|| fair_total_s(self.timed.way_m + extra, self.timed.work_s, self.timed.hurry, law))
    }
}
/// Source certainty printed on every wrong mark.
pub const LIE_TRUST: f32 = 0.45;

const fn timed(objective: u32, starts: &'static str, way_m: f32, hurry: bool, miss: Change) -> Timed {
    Timed { objective, starts, way_m, work_s: 4.0, hurry, fixed_s: None, saved_by: None, miss }
}
const fn lie(objective: u32, says: &'static str, drawn: [f32; 3], real: [f32; 3], anchor: &'static str, detour_m: f32) -> Lie {
    Lie { objective, says, drawn, real, anchor, detour_m, hinted: detour_m > 40.0 }
}
const fn captive(objective: u32, at: [f32; 3], captor: usize, dies: Change) -> Option<Captive> {
    Some(Captive { objective, at, captor, dies })
}
use Change::*;

#[rustfmt::skip]
pub const STAKES: [Stakes; 11] = [
    Stakes { level: 1, asks: &[(11, true), (12, true), (13, false)],
        timed: timed(12, "the bells ring: the Grey Hand burns its archive", 335.0, true, Moves { to: place("safe in the keep", [-25.5, 6.0, -60.0], [-28.0, -62.0, -8.0, -46.0], "x0: -28.0, z0: -62.0, x1: -8.0, z1: -46.0"), why: "the tower copy is ash, the second film lies in the keep" }),
        captive: None,
        secrets: &[place("Snowdrop's room, Pension Edelweiss", [23.0, 0.0, 54.0], [18.0, 50.0, 28.0, 58.0], "x0: 18.0, z0: 50.0, x1: 28.0, z1: 58.0"), place("radio room, tower 1st floor", [17.5, 9.2, -61.0], [10.0, -64.0, 20.0, -52.0], "v(18.0, tower.floor_y[1] + 1.0, -62.5)")],
        lie: lie(12, "tower door on the west side", [10.0, 6.0, -58.0], [15.0, 6.0, -52.0], "v(15.0, p, -52.15)", 12.0) },
    Stakes { level: 2, asks: &[(21, true), (22, true), (23, false)],
        timed: timed(22, "she is over the garden wall: the buyer comes at midnight", 265.0, false, Moves { to: place("the buyer's case on the jetty", [35.0, 0.6, -63.0], [33.0, -78.0, 37.0, -58.2], "v(33.0, 0.0, -78.0), v(37.0, 0.6, -58.2)"), why: "the necklace is sold and walks to the boat" }),
        captive: None,
        secrets: &[place("the cat's cache under the pergola", [15.5, 9.8, -45.5], [12.5, -48.5, 18.5, -42.5], "(12.5f32, -48.5f32)"), place("guests' films, pool house", [27.0, 1.5, 6.5], [25.0, 0.0, 33.0, 8.0], "x0: 25.0, z0: 0.0, x1: 33.0, z1: 8.0")],
        lie: lie(23, "study in the east wing", [12.0, 3.0, -45.0], [-12.0, 3.0, -45.0], "v(-12.0, b, -45.0)", 24.0) },
    Stakes { level: 3, asks: &[(31, true), (32, true), (33, false), (34, false)],
        timed: timed(32, "he stands on the mangrove path: the rocket lifts off soon", 140.0, false, Adds { at: place("generator by the tanks", [12.0, 0.0, -50.4], [10.0, -53.0, 14.0, -49.0], "v(12.0, 0.0, -52.0)"), why: "the beam is on, its power must be cut before anybody climbs up" }),
        captive: captive(34, [-65.0, 0.0, -6.0], 8, Costs { why: "nobody can say whose signals were read" }),
        secrets: &[place("the dragon, end of the east boardwalk", [41.0, 0.5, 33.0], [40.0, 30.0, 42.0, 56.0], "v(40.0, 0.0, 30.0), v(42.0, 0.5, 56.0)"), place("crates behind the seaplane", [33.0, 0.0, -72.5], [30.0, -75.0, 65.0, -45.0], "k.crates(36.0, -70.0, 4")],
        lie: lie(34, "surveyor in the decontamination block (bunker)", [-32.5, 0.0, -31.0], [-65.0, 0.0, -6.0], "v(-65.0, 0.0, -6.0)", 50.0) },
    Stakes { level: 4, asks: &[(41, true), (42, true), (43, false)],
        timed: timed(42, "mission start: Varga fetches his ledger for the last game", 240.0, false, Moves { to: place("bridge above the cabin", [1.0, 6.0, -47.5], [-3.0, -50.0, 5.0, -45.0], "x0: -3.0, z0: -50.0, x1: 5.0, z1: -45.0"), why: "the ledger lies beside the chessboard on the bridge" }),
        captive: None,
        secrets: &[place("harbour master's log, upper floor", [-49.0, 4.9, -14.0], [-58.0, -20.0, -46.0, -8.0], "x0: -58.0, z0: -20.0, x1: -46.0, z1: -8.0"), place("Varga's private table, casino upstairs", [-12.0, 5.1, 80.0], [-30.0, 70.0, 0.0, 86.0], "x0: -30.0, z0: 70.0, x1: 0.0, z1: 86.0")],
        lie: lie(41, "gangway at the stern", [1.0, 3.0, -10.0], [12.0, 1.2, -40.0], "v(12.0, 1.2, -40.0)", 0.0) },
    Stakes { level: 5, asks: &[(51, true), (52, true), (53, true)],
        timed: timed(53, "the papers leave wagon 7: Section Grey opens crates", 98.0, false, Moves { to: place("checkpoint booth", [7.0, 0.0, -72.0], [5.0, -74.0, 9.0, -70.0], "x0: 5.0, z0: -74.0, x1: 9.0, z1: -70.0"), why: "they found Kestrel and hold him at the barrier" }),
        captive: None,
        secrets: &[place("lever 7 in the signal box", [44.5, 3.2, -7.8], [37.0, -10.0, 47.0, 0.0], "v(43.0, f1, -9.5), v(46.5, f1 + 1.0, -8.8)"), place("water tower walkway", [-43.0, 8.0, 28.0], [-47.5, 27.5, -42.5, 32.5], "k.slab(-47.5, 27.5, -42.5, 32.5, 8.0")],
        lie: lie(53, "crate stands in wagon 7", [12.5, 1.2, -7.0], [-47.0, 0.0, -55.5], "v(-47.0, 0.0, -55.5)", 0.0) },
    Stakes { level: 6, asks: &[(61, true), (62, true), (63, false), (64, false)],
        timed: Timed { saved_by: Some(64), ..timed(62, "mission start: the freighter loads at noon", 140.0, false, Moves { to: place("freighter deck, beside Le Chimiste", [63.0, 6.0, 0.0], [55.0, -40.0, 72.0, 8.0], "v(63.0, 6.0, 0.0)"), why: "the case is on board" }) },
        captive: None,
        secrets: &[place("the printing press, warehouse 12", [-62.5, 0.0, -35.0], [-75.0, -50.0, -50.0, -20.0], "x0: -75.0, z0: -50.0, x1: -50.0, z1: -20.0"), place("freighter bow locker", [63.0, 6.0, -36.0], [55.0, -40.0, 72.0, -30.0], "v(55.0, 0.0, -40.0), v(72.0, 6.0, 20.0)")],
        lie: lie(62, "the case is in warehouse 14", [-25.0, 0.0, -35.0], [23.0, 6.4, 39.5], "v(23.0, off.floor_y[2], 39.5)", 116.0) },
    Stakes { level: 7, asks: &[(71, true), (72, true), (73, true), (74, false), (75, false)],
        timed: timed(0, "the depot goes up: the helicopter waits so long and no longer", 297.0, false, Adds { at: place("the colonel's map table: keys of his gunship", [4.0, 3.2, -46.2], [-10.0, -50.0, 10.0, -38.0], "v(2.0, f1, -48.0), v(6.0, f1 + 0.8, -47.0)"), why: "the rescue has left, the parked gunship has not" }),
        captive: captive(73, [-46.0, 2.4, -27.0], 8, Promotes { objective: 74, why: "without the engineer only the codebook saves the dam" }),
        secrets: &[place("the watcher's perch on the south ridge", [-40.0, 4.0, 37.5], [-90.0, 35.0, 60.0, 40.0], "v(-90.0, 0.0, 35.0), v(60.0, r, 40.0)"), place("vanished patrol's kit, barracks", [-50.0, 0.0, -64.0], [-60.0, -70.0, -40.0, -58.0], "x0: -60.0, z0: -70.0, x1: -40.0, z1: -58.0")],
        lie: lie(73, "Dr Ruiz in the command hut", [0.0, 0.0, -44.0], [-46.0, 2.4, -27.0], "v(-46.0, hy, -27.0)", 49.0) },
    Stakes { level: 8, asks: &[(81, true), (82, true), (83, false), (84, false)],
        timed: Timed { fixed_s: Some(90.0), ..timed(8990, "she walks onto the party floor (wave 6's bomb)", 30.0, false, Costs { why: "the east half of the party floor is gone" }) },
        captive: captive(83, [-8.0, 14.4, -36.0], 8, Costs { why: "one of the guests is dead" }),
        secrets: &[place("plant room roof", [12.0, 21.0, -13.0], [8.0, -16.0, 16.0, -10.0], "v(8.0, roof, -16.0), v(16.0, roof + 3.0, -10.0)"), place("the crew's van papers, loading dock", [29.0, 1.2, -36.0], [22.0, -40.0, 30.0, -25.0], "v(22.0, 0.0, -40.0), v(30.0, 1.2, -25.0)")],
        lie: lie(0, "a whole floor above the lobby (sales brochure)", [11.5, 3.6, -14.5], [11.5, 0.0, -14.5], "let atrium = [6.0, -21.0, 17.0, -8.0]", 0.0) },
    Stakes { level: 9, asks: &[(91, true), (92, true), (93, false), (94, false)],
        timed: timed(92, "the alarm: the office starts wiping the disk", 131.0, true, Promotes { objective: 93, why: "the only other copy is Cheung's own" }),
        captive: captive(94, [-30.0, 0.0, -10.0], 3, Costs { why: "a shop girl is dead" }),
        secrets: &[place("counting room behind the red screen", [-1.0, 5.0, -45.5], [-12.0, -49.6, 10.0, -42.0], "v(-12.0, l1, -42.0), v(10.0, l1 + 2.0, -41.85)"), place("empty shop, 2nd floor west", [-30.0, 10.0, -34.0], [-39.6, -45.0, -20.0, -22.0], "(l2, -39.6, -20.0)")],
        lie: lie(91, "the only way up is inside the atrium", [11.3, 0.0, 0.0], [10.6, 5.0, 30.0], "const PODIUM_DOOR_X: f32 = 10.6", 0.0) },
    Stakes { level: 10, asks: &[(101, true), (102, true), (103, false)],
        timed: timed(102, "mission start: Hollis is looking for the same drive", 240.0, false, Promotes { objective: 103, why: "Hollis has the drive in his jacket" }),
        captive: None,
        secrets: &[place("walled court, west", [-43.5, 0.0, -18.5], [-49.0, -24.0, -38.0, -13.0], "(2, 4) | (9, 1)"), place("foot of the minaret", [39.5, 0.0, -53.0], [38.0, -61.5, 49.0, -50.5], "let mc = v(mid(9), 0.0, mid(1))")],
        lie: lie(102, "safe house door on the north lane", [31.0, 0.0, -36.5], [31.0, 0.0, -25.65], "k.door_leaf(v((sx0 + sx1) * 0.5, 0.0, sz1 - 0.15), true)", 25.0) },
    Stakes { level: 11, asks: &[(111, true), (112, true), (113, false)],
        timed: timed(112, "the sirens: Voss sends the archive to his satellite", 127.0, true, Adds { at: place("equipment hut on the dish plateau", [29.5, 4.8, 5.0], [16.4, -12.0, 40.0, 14.0], "v(28.0, Y2, 1.0), v(31.0, Y2 + 2.4, 4.0)"), why: "the uplink must be cut before the core is worth wiping" }),
        captive: None,
        secrets: &[place("cabin of the wrecked catcher", [17.0, 0.0, 54.5], [15.0, 52.0, 18.0, 57.0], "v(18.0, 0.0, 53.0), v(28.0, 1.3, 56.0)"), place("the oldest file, archive safe", [-20.2, 0.0, -2.5], [-21.8, -11.8, -8.0, -0.2], "v(-21.3, 0.5, -2.5)")],
        lie: lie(112, "control room at yard level (whalers' plan of 1961)", [-14.0, 2.4, -6.0], [-17.5, 0.0, -8.0], "v(-17.5, 0.0, -8.0)", 10.0) },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{storm, sweep, Tunable, HOSTILE};

    fn both<T: Tunable>(mut f: impl FnMut(&T, &str)) {
        sweep::<T>(&mut f);
        storm::<T>(200, 11, &mut f);
    }
    const LOUD: Scene = Scene { alert: 1.0, clock01: 1.0, shocks: 3, captor: true, freed: false };

    #[test]
    fn every_warning_lasts_even_in_the_worst_scene() {
        both::<HostageLaw>(|law, who| {
            for dt in [1.0 / 144.0, 1.0 / 20.0, 0.25] {
                let (mut h, mut t, mut at) = (Hostage::default(), 0.0f32, vec![]);
                while h.stage < Stage::Executed && t < 3000.0 {
                    t += dt;
                    if let Some(s) = h.step(dt, &LOUD, law) { at.push((s, t)) }
                    assert!((0.0..=1.0).contains(&h.danger) && (0.0..=1.0).contains(&h.fright), "{who}");
                }
                assert!(t < 420.0, "{who}: an alarm that scares nobody, {t} s");
                let order: Vec<Stage> = at.iter().map(|x| x.0).collect();
                assert_eq!(order, [Stage::Warn1, Stage::Warn2, Stage::Warn3, Stage::Executed], "{who} dt {dt}");
                for w in at.windows(2) {
                    assert!(w[1].1 - w[0].1 >= law.gap_s - 2.0 * dt - 0.02, "{who} dt {dt}: {:?} after only {} s", w[1].0, w[1].1 - w[0].1);
                }
            }
        });
    }

    #[test]
    fn a_quiet_agent_has_time_and_a_dead_captor_shoots_nobody() {
        let law = HostageLaw::default();
        let run = |s: Scene, secs: f32| {
            let mut h = Hostage::default();
            for _ in 0..(secs * 30.0) as u32 { h.step(1.0 / 30.0, &s, &law); }
            h
        };
        let calm = Scene { alert: 0.3, captor: true, ..Default::default() };
        assert_eq!(run(calm, 3600.0).stage, Stage::Held, "a quiet hour");
        assert_eq!(run(Scene { alert: 1.0, ..calm }, 60.0).stage, Stage::Executed);
        assert_eq!(run(Scene { captor: false, ..LOUD }, 600.0).danger, 0.0);
        let mut h = Hostage { danger: 0.95, stage: Stage::Warn3, fright: 1.0, calm_s: 0.0 };
        assert_eq!(h.step(0.1, &Scene { freed: true, ..LOUD }, &law), Some(Stage::Freed));
        assert!((0..600).all(|i| h.step(0.1, if i < 300 { &LOUD } else { &calm }, &law).is_none()) && h.stage == Stage::Freed, "free is free");
        // Hiding after the second warning takes it back, without flicker.
        let (mut h, mut n) = (Hostage { danger: 0.66, stage: Stage::Warn2, ..Default::default() }, 0);
        for _ in 0..3000 { n += u32::from(h.step(1.0 / 30.0, &calm, &law).is_some()); }
        assert!(h.stage == Stage::Held && n == 2, "{:?} after {n} changes", h.stage);
        assert!((h.danger - (WARN[0] - 2.0 * law.back)).abs() < 1e-3, "rests below the first warning, not at {}", h.danger);
        // With the captor down the danger ebbs, it does not vanish: another man may walk up.
        let mut h = Hostage { danger: 0.95, stage: Stage::Warn3, fright: 1.0, calm_s: 0.0 };
        for _ in 0..30 { h.step(1.0 / 30.0, &Scene { captor: false, ..LOUD }, &law); }
        assert!((h.danger - 0.93).abs() < 0.005, "{}", h.danger);
        // Alert trembling round the line of a warning: one word, not ten.
        let (mut h, mut n) = (Hostage { danger: 0.649, stage: Stage::Warn1, ..Default::default() }, 0);
        for i in 0..900 { n += u32::from(h.step(1.0 / 30.0, &Scene { alert: if i % 20 < 5 { 0.75 } else { 0.3 }, ..calm }, &law).is_some()); }
        assert!(n <= 2, "{n} changes of stage in 30 s");
        // Twenty shots, then silence: he is frightened, not doomed.
        let mut h = Hostage::default();
        for i in 0..1800 { h.step(1.0 / 30.0, &Scene { shocks: u32::from(i < 60 && i % 3 == 0), ..calm }, &law); assert!(h.stage <= Stage::Warn1, "{:?}", h.stage); }
        assert_eq!(h.stage, Stage::Held);
        // GROUND's find: a shot every 10 s made him kneel and rise 172 times in 15 minutes.
        let (mut h, mut n) = (Hostage::default(), 0);
        for i in 0..27_000 { n += u32::from(h.step(1.0 / 30.0, &Scene { alert: 0.0, shocks: u32::from(i % 300 == 0), ..calm }, &law).is_some()); }
        assert!(n <= 3, "{n} changes of stage in 15 min of single shots");
    }

    #[test]
    fn danger_grows_with_alert_and_clock_and_survives_nonsense() {
        both::<HostageLaw>(|law, who| {
            let mut last = [0.0; 2];
            for i in 0..=100 {
                let u = i as f32 / 100.0;
                for (k, r) in [danger_rate(u, 0.3, law), danger_rate(0.5, u, law)].into_iter().enumerate() {
                    assert!(r.is_finite() && r >= last[k] - 1e-7, "{who}");
                    last[k] = r;
                }
            }
            for a in HOSTILE {
                for b in HOSTILE {
                    let mut h = Hostage { danger: a, stage: Stage::Warn1, fright: b, calm_s: a };
                    h.step(a, &Scene { alert: b, clock01: a, shocks: u32::MAX, captor: true, freed: false }, law);
                    assert!((0.0..=1.0).contains(&h.danger) && (0.0..=1.0).contains(&h.fright) && h.least_s(law).is_finite(), "{who} {a} {b}");
                }
            }
        });
    }

    #[test]
    fn clocks_are_walkable_end_once_and_favour_the_player() {
        both::<ClockLaw>(|law, who| {
            for m in [0.0, 41.0, 150.0, 335.0, f32::NAN, f32::NEG_INFINITY, 1e9] {
                let t = fair_total_s(m, 4.0, false, law);
                assert!((law.min_s..=law.max_s).contains(&t), "{who}: {t}");
                assert!(t >= law.max_s || !m.is_finite() || t >= 0.87 * m / law.pace_mps, "{who}: {m} m in {t} s");
            }
            let mut c = Clock::new(20.0);
            assert_eq!(c.step(0.1, false, false), None);
            assert_eq!(c.step(0.1, true, false), Some(ClockState::Running));
            let (mut n, mut beat) = (0, 0);
            for _ in 0..400 {
                assert!(c.beat(law) >= beat || c.state != ClockState::Running, "{who}: the clock calmed down");
                beat = c.beat(law);
                n += u32::from(c.step(0.1, true, false).is_some());
            }
            assert_eq!((n, c.state, c.left01()), (1, ClockState::Missed, 0.0));
            assert_eq!(c.step(0.1, true, true), None, "too late is too late");
        });
        let mut c = Clock { left_s: 0.01, state: ClockState::Running, ..Clock::new(9.0) };
        assert_eq!(c.step(0.25, true, true), Some(ClockState::Kept), "a tie is won");
    }

    #[test]
    fn the_map_first_doubts_then_strikes_then_inks() {
        both::<IntelLaw>(|law, who| {
            let mut m = Mark::new([0.0; 3], [30.0, 6.0, 40.0], LIE_TRUST);
            assert!(m.pencil(law).2, "{who}: a lie without a question mark");
            for _ in 0..200 { m.step(0.05, (law.touch_m, false), (50.0, false), false, law); }
            assert_eq!((m.checked, m.strike, m.ink), (1.0, 1.0, 0.0), "{who}");
            let Shown::Circle(c, r) = m.shown(law) else { panic!("{who}: still points at the wrong place") };
            assert!(gap(c, m.real) <= r && gap(c, m.real) > 0.3 * r, "{who}: circle {r} m, truth {} m off", gap(c, m.real));
            for _ in 0..200 {
                let before = m.ink;
                m.step(0.05, (90.0, false), (1.0, true), false, law);
                assert!(m.ink >= before, "{who}");
            }
            assert_eq!((m.shown(law), m.ink, m.certainty()), (Shown::Real(m.real), 1.0, 1.0), "{who}");
            for a in HOSTILE {
                m = Mark { trust: a, checked: a, found: a, strike: a, ink: a, ..m };
                m.step(a, (a, true), (a, true), false, law);
                let (w, d, _) = m.pencil(law);
                assert!((0.0..=9.0).contains(&w) && (0.0..=0.5).contains(&d) && (0.0..=1.0).contains(&m.ink), "{who} {a}");
            }
        });
    }

    #[test]
    fn chalk_is_near_only() {
        both::<SecretLaw>(|law, who| {
            let mut last = 1.0;
            for i in 0..200 {
                let c = chalk(i as f32 * 0.1, true, law);
                assert!((0.0..=1.0).contains(&c) && c <= last, "{who}");
                last = c;
            }
            assert_eq!((chalk(law.chalk_m, true, law), chalk(0.0, false, law), chalk(f32::NAN, true, law)), (0.0, 0.0, 0.0), "{who}");
        });
    }

    #[test]
    fn no_failure_locks_a_mission_and_every_row_is_fair() {
        let (clock, intel) = (ClockLaw::default(), IntelLaw::default());
        let mut sides = vec![];
        for (i, s) in STAKES.iter().enumerate() {
            let m = s.level;
            assert_eq!(m as usize, i + 1);
            let asked = |id: u32| s.asks.iter().find(|a| a.0 == id).copied();
            // Every mix of: clock missed or not, hostage dead or not, in both orders.
            for mix in 0..8 {
                let mut objs: Vec<Obj> = s.asks.iter().map(|&(id, required)| Obj { id, required, done: false, lost: false }).collect();
                let mut ev = vec![];
                if mix & 1 > 0 { ev.push((s.timed.objective, s.timed.miss)) }
                if let (true, Some(c)) = (mix & 2 > 0, s.captive) { ev.push((c.objective, c.dies)) }
                if mix & 4 > 0 { ev.reverse() }
                ev.iter().for_each(|(id, c)| apply(&mut objs, *id, c));
                assert!(completable(&objs), "M{m}: mission locked after mix {mix}: {objs:?}");
                for (_, c) in &ev {
                    if let Promotes { objective, .. } = c { assert!(objs.iter().any(|o| o.id == *objective && o.required), "M{m}: nobody asks for {objective}") }
                }
            }
            // Even a promoted objective that is already lost stays lost: the exit must open (found by GROUND).
            if let Some((id, c @ Promotes { objective, .. })) = [Some((s.timed.objective, s.timed.miss)), s.captive.map(|c| (c.objective, c.dies))].into_iter().flatten().find(|x| matches!(x.1, Promotes { .. })) {
                let mut objs: Vec<Obj> = s.asks.iter().map(|&(id, required)| Obj { id, required, done: false, lost: false }).collect();
                apply(&mut objs, objective, &Costs { why: "" });
                apply(&mut objs, id, &c);
                assert!(completable(&objs), "M{m}: locked by a lost promotion: {objs:?}");
            }
            let changes = [Some((s.timed.objective, s.timed.miss)), s.captive.map(|c| (c.objective, c.dies))];
            for (id, c) in changes.into_iter().flatten() {
                match c {
                    Costs { .. } => assert!(!asked(id).is_some_and(|a| a.1), "M{m}: {id} is required, losing it must lead somewhere"),
                    Promotes { objective, .. } => assert_eq!(asked(objective), Some((objective, false)), "M{m}: promote an optional one"),
                    Moves { to: p, .. } | Adds { at: p, .. } => inside(m, &p),
                }
            }
            let t = &s.timed;
            assert!(s.total_s(&clock) >= t.way_m / if t.hurry { clock.hurry_mps } else { clock.pace_mps } + t.work_s, "M{m}: nobody makes this clock");
            assert!((1..=2).contains(&s.secrets.len()));
            s.secrets.iter().for_each(|p| inside(m, p));
            let mut k = Mark { checked: 1.0, ..Mark::new(s.lie.drawn, s.lie.real, LIE_TRUST) };
            let Shown::Circle(c, r) = k.shown(&intel) else { panic!("M{m}: no circle") };
            sides.push((c[2] - k.real[2]).atan2(c[0] - k.real[0]).to_degrees());
            assert!(gap(c, k.real) > 0.5 * r && gap(c, k.real) < 0.7 * r, "M{m}: circle gives the place away");
            k.step(0.1, (0.0, true), (0.0, true), true, &intel);
            assert_eq!(k.shown(&intel), Shown::Real(s.lie.real));
            assert!(s.lie.drawn != s.lie.real && fair(LIE_TRUST, s.lie.detour_m, s.lie.hinted, &intel), "M{m}: unfair map");
        }
        let quarters: std::collections::BTreeSet<i32> = sides.iter().map(|a: &f32| (a / 90.0).floor() as i32).collect();
        assert!(quarters.len() >= 3, "the truth always lies on the same side: {sides:?}");
    }
    fn inside(m: u32, p: &Place) {
        let [x0, z0, x1, z1] = p.room;
        assert!(p.at[0] >= x0 && p.at[0] <= x1 && p.at[2] >= z0 && p.at[2] <= z1, "M{m}: {} is outside its room", p.name);
    }
}
