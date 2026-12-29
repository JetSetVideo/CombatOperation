//! RADAR: disc, fading rim, shrink with alert, knowledge fog, cones, noise circles, TAB map.
//!
//! Angles: degrees, clockwise from straight up on the screen. Screen y points down. World: yaw 0 looks along -Z, north = -Z.
use crate::alert::Level;
use crate::param::rand01;
use crate::tunable;
use glam::Vec2;

tunable!(RadarLaw, "radar", {
    r_full_px = 96.0, 70.0, 130.0, "px", "a bigger map in the calm";
    r_floor_px = 52.0, 44.0, 64.0, "px", "the disc never gets smaller than this";
    range_m = 45.0, 25.0, 80.0, "m", "the map reaches further";
    shrink = 0.42, 0.0, 0.6, "ratio", "danger takes more of the map away";
    snap = 0.35, 0.0, 1.0, "ratio", "more of the shrinking happens in jumps at the thresholds";
    cut = 1.0, 0.0, 1.0, "ratio", "shrinking cuts metres off the rim instead of making everything smaller";
    snap_s = 0.12, 0.02, 0.6, "s", "the disc takes longer to reach its new size";
    paper = 0.86, 0.4, 1.0, "alpha", "the paper hides more of the world at its middle";
    rim = 0.12, 0.0, 0.4, "alpha", "the paper hides more of the world at its rim";
    core = 0.45, 0.1, 0.9, "ratio", "the paper stays solid further out";
    aim_fade = 0.45, 0.0, 0.8, "ratio", "the paper gets clearer while aiming";
    band_px = 14.0, 11.0, 20.0, "px", "thicker arcs and larger digits";
    band_grow_px = 4.0, 0.0, 10.0, "px", "arcs get thicker as the disc shrinks";
    gap_px = 4.0, 1.0, 8.0, "px", "more air between disc and arcs";
    ring_out_s = 0.35, 0.1, 1.0, "s", "noise circles travel more slowly";
    ring_life_s = 1.0, 0.5, 2.5, "s", "noise circles stay longer";
    notice_s = 0.15, 0.0, 1.0, "s", "a man must be in view longer before he is drawn";
    fresh_s = 1.5, 0.0, 6.0, "s", "a last-seen mark resists being moved by sounds for longer";
    forget_s = 30.0, 8.0, 120.0, "s", "last-seen marks stay longer";
    heard_s = 4.0, 1.0, 12.0, "s", "smudges of heard men stay longer";
    smudge_m = 7.0, 1.0, 15.0, "m", "faint sounds are placed less exactly";
    cone = 0.5, 0.2, 0.9, "alpha", "stronger vision cones";
    cone_fade_s = 6.0, 1.0, 20.0, "s", "the cone of a man out of view stays longer";
    wobble_m = 0.18, 0.0, 0.5, "m", "walls look more hand-drawn and less exact";
});

fn c01(x: f32) -> f32 {
    if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 }
}
fn pos(x: f32) -> f32 {
    if x.is_finite() { x.max(0.0) } else { 0.0 }
}
fn v2(v: Vec2) -> Vec2 {
    if v.is_finite() { v.clamp(Vec2::splat(-1e4), Vec2::splat(1e4)) } else { Vec2::ZERO }
}
fn ui01(ui: f32) -> f32 {
    if ui.is_finite() { ui.clamp(0.85, 1.6) } else { 1.0 }
}

/// B5. Size of the disc, `1 - shrink ..= 1`. Never grows with the alert. `level` comes from ALERT's latch so it cannot flicker.
pub fn size(alert: f32, level: Level, law: &RadarLaw) -> f32 {
    1.0 - law.shrink * ((1.0 - law.snap) * c01(alert) + law.snap * level as usize as f32 / 4.0)
}

/// One frame of the shown size on its way to `target`, 0..1, no overshoot.
pub fn follow(shown: f32, target: f32, dt: f32, law: &RadarLaw) -> f32 {
    let (s, t) = (c01(shown), c01(target));
    c01(s + (t - s) * (1.0 - (-pos(dt).min(0.25) / law.snap_s).exp()))
}

/// Screen scale from the logical height, 0.85..=1.6; 1 at 900 px.
pub fn ui_scale(screen_h: f32) -> f32 {
    ui01(screen_h / 900.0)
}

/// The disc at one size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disc {
    pub r_px: f32,
    /// Metres from the arrow to the rim.
    pub range_m: f32,
}

impl Disc {
    pub fn new(size: f32, ui: f32, law: &RadarLaw) -> Disc {
        let full = law.r_full_px * ui01(ui);
        let r_px = (full * c01(size)).max(law.r_floor_px * ui01(ui)).min(full);
        Disc { r_px, range_m: law.range_m * (1.0 - law.cut + law.cut * r_px / full) }
    }
    pub fn px_per_m(&self) -> f32 {
        self.r_px / self.range_m
    }
    /// World offset from the player (x, z) to disc pixels, the player's view up. Same turn as `hud.rs::radar_xy`.
    pub fn place(&self, rel_xz: Vec2, yaw: f32) -> Vec2 {
        let (r, (s, c)) = (v2(rel_xz), if yaw.is_finite() { yaw.sin_cos() } else { (0.0, 1.0) });
        Vec2::new(r.x * c - r.y * s, r.x * s + r.y * c) * self.px_per_m()
    }
    /// Where a mark at `p` px goes: itself, or a tick on the rim (true) when it lies beyond the map. For SEEN men only.
    pub fn rim(&self, p: Vec2) -> (Vec2, bool) {
        let (p, most) = (v2(p), self.r_px - 5.0);
        if p.length() > most { (p.normalize_or(Vec2::NEG_Y) * most, true) } else { (p, false) }
    }
    /// Middle of the N: always just inside the rim, always drawn at full strength.
    pub fn north(&self, yaw: f32) -> Vec2 {
        self.place(Vec2::NEG_Y, yaw).normalize_or(Vec2::NEG_Y) * (self.r_px - 10.0)
    }
}

/// B2. Opacity of the PAPER at `r01` (0 middle, 1 rim), 0..1, never rising outward. `aim` 0..1 = how far the sights are up.
/// The N, men and arcs are ink and do not use it.
pub fn disc_alpha(r01: f32, aim: f32, law: &RadarLaw) -> f32 {
    let r = if r01.is_finite() { r01.clamp(0.0, 1.0) } else { 1.0 };
    let x = c01((r - law.core) / (1.0 - law.core));
    let a = law.paper + (law.rim.min(law.paper) - law.paper) * x * x * (3.0 - 2.0 * x);
    c01(a * (1.0 - law.aim_fade * c01(aim)))
}

/// B1. PORT of `co_ai::senses` (read 28 Dec). In the game call `co_ai::audible_radius` and `DIFFRACTION` and delete these;
/// the test `the_port_matches_the_game` reads the real file and fails when it changes.
pub const HEAR_M: f32 = 70.0;
pub const HEAR_POW: f32 = 1.3;
pub const DIFFRACTION: f32 = 0.4;
/// Ear of a standing guard over his feet, metres.
pub const EAR_M: f32 = 1.62;

/// Metres at which a guard could just hear `loudness` (0..=10) with nothing between, measured in 3D from his ear.
pub fn audible_radius(loudness: f32) -> f32 {
    HEAR_M * pos(loudness).min(10.0).powf(HEAR_POW)
}

/// The two true distances on the ground, metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reach {
    /// Heard in the open up to here.
    pub open_m: f32,
    /// Heard up to here whatever wall stands between.
    pub walled_m: f32,
}

/// How far a sound at foot height reaches a standing guard on the same floor. His ear is 1.62 m up, so a sneaking step
/// (1.07 m in 3D) reaches nobody and gets no circle. No parameter: the circle is the truth.
pub fn reach(loudness: f32) -> Reach {
    let flat = |r: f32| (r * r - EAR_M * EAR_M).max(0.0).sqrt();
    let r = audible_radius(loudness);
    Reach { open_m: flat(r), walled_m: flat(r * DIFFRACTION) }
}

/// A noise circle `age` seconds after the sound: (radius in metres, alpha 0..1). It leaves the arrow, stops AT the reach, fades there.
pub fn noise_ring(age: f32, reach_m: f32, law: &RadarLaw) -> (f32, f32) {
    let still = 1.0 - c01(pos(age) / law.ring_out_s);
    let hold = law.ring_life_s.max(law.ring_out_s + 0.2) - law.ring_out_s;
    let fade = 1.0 - c01((pos(age) - law.ring_out_s) / hold);
    (pos(reach_m) * (1.0 - still * still), if pos(reach_m) > 0.0 { fade } else { 0.0 })
}

/// How much of a circle's radius lies outside the paper, 0..1. Above 0 the rim draws outward strokes: "heard beyond this map".
pub fn overflow(reach_m: f32, disc: &Disc) -> f32 {
    c01(1.0 - disc.range_m / pos(reach_m).max(disc.range_m))
}

/// B3. What the player knows of one man.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Know {
    /// Draw nothing.
    #[default]
    Unknown,
    /// A smudge, no direction, placed inexactly.
    Heard,
    /// Head, direction, cone; follows the man.
    Seen,
    /// Outline that stays where he was.
    LastSeen,
}

/// What reaches the player from one man in this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Percept {
    /// On screen, not behind wall or smoke.
    pub visible: bool,
    pub alive: bool,
    /// `co_ai::hear` with the player as the listener, 0..1.
    pub heard: f32,
    /// He has a roof over him and the player is not under the same one.
    pub indoor: bool,
    pub at: Vec2,
    pub yaw: f32,
}

/// Everything the radar draws of a man comes from here, never from the man himself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Memory {
    pub know: Know,
    pub at: Vec2,
    pub yaw: f32,
    /// Radius of the smudge, metres; 0 for seen men.
    pub blur_m: f32,
    /// Seconds since the last news.
    pub age: f32,
    /// Seconds of view gathered, up to `notice_s`; gaps drain it at half speed, so a man behind a fence is noticed too.
    pub view_s: f32,
    /// Smudges placed so far.
    pub placed: u32,
    /// Seen at least once.
    pub met: bool,
}

impl Memory {
    /// `seed` = the man's id. Each smudge lies off his true place by another angle and distance, so it does not copy his walk.
    pub fn step(&mut self, dt: f32, p: &Percept, seed: u32, law: &RadarLaw) {
        let dt = pos(dt).min(0.25);
        self.age = (self.age + dt).min(1e4);
        // A man at no real place is skipped for this frame.
        let (sane, dt_v) = (p.at.is_finite(), if p.visible { dt } else { -0.5 * dt });
        let visible = p.visible && sane;
        self.view_s = (self.view_s + dt_v).clamp(0.0, law.notice_s);
        if visible && self.view_s >= law.notice_s {
            // A man seen dead needs no mark. One who died unseen keeps his old mark: the player cannot know.
            let gone = Memory { view_s: self.view_s, placed: self.placed, met: true, ..Default::default() };
            let yaw = if p.yaw.is_finite() { p.yaw } else { 0.0 };
            *self = if p.alive { Memory { know: Know::Seen, at: v2(p.at), yaw, ..gone } } else { gone };
            return;
        }
        if self.know == Know::Seen {
            self.know = Know::LastSeen;
        }
        let h = c01(p.heard);
        // Heard men are re-placed once a second, not each frame, or the player could follow them exactly.
        let stale = match self.know {
            Know::Heard => self.age >= 1.0,
            Know::LastSeen => self.age >= law.fresh_s,
            _ => true,
        };
        if h > 0.0 && sane && p.alive && stale && (self.met || !p.indoor) {
            let blur = 1.0 + (law.smudge_m - 1.0) * (1.0 - h);
            let mut dice = (seed as u64) << 32 | self.placed as u64;
            let (turn, out) = (rand01(&mut dice) * std::f32::consts::TAU, 0.35 + 0.55 * rand01(&mut dice));
            let at = v2(p.at) + Vec2::from_angle(turn) * blur * out;
            *self = Memory { know: Know::Heard, at, blur_m: blur, age: 0.0, yaw: 0.0, placed: self.placed.wrapping_add(1), ..*self };
        }
        let life = if self.know == Know::Heard { law.heard_s } else { law.forget_s };
        if self.age >= life {
            *self = Memory { met: self.met, view_s: self.view_s, placed: self.placed, ..Default::default() };
        }
    }
    /// Strength of his mark, 0..1.
    pub fn mark_alpha(&self, law: &RadarLaw) -> f32 {
        match self.know {
            Know::Unknown => 0.0,
            Know::Seen => 1.0,
            Know::Heard => 0.7 * (1.0 - c01(self.age / law.heard_s)),
            Know::LastSeen => 0.75 * (1.0 - c01(self.age / law.forget_s)).sqrt(),
        }
    }
    /// B4. Strength of his cone, 0..=law.cone: only men who were seen, fading with the age of the sighting.
    pub fn cone_alpha(&self, law: &RadarLaw) -> f32 {
        match self.know {
            Know::Seen => law.cone,
            Know::LastSeen => law.cone * (1.0 - c01(self.age / law.cone_fade_s)).powi(2),
            _ => 0.0,
        }
    }
}

/// Is a solid between `lo_y` and `hi_y` a wall for feet at `feet_y`? Kerbs, ceilings and other floors are not.
pub fn is_wall(lo_y: f32, hi_y: f32, feet_y: f32) -> bool {
    lo_y < feet_y + 1.2 && hi_y > feet_y + 0.9
}

/// A pen line from `a` to `b`, metres: the ends run over a little, no point is further than `wobble_m` from the true line.
pub fn sketch(a: Vec2, b: Vec2, seed: u32, law: &RadarLaw) -> [Vec2; 7] {
    let (a, b) = (v2(a), v2(b));
    let dir = (b - a).normalize_or_zero();
    std::array::from_fn(|i| {
        let t = i as f32 / 6.0;
        let w = match i {
            0 => -dir,
            6 => dir,
            _ => dir.perp() * ((seed % 628) as f32 * 0.01 + t * 9.0).sin(),
        };
        a.lerp(b, t) + w * law.wobble_m
    })
}

/// The part of segment `a b` inside a circle of radius `r` round the origin.
pub fn clip(a: Vec2, b: Vec2, r: f32) -> Option<(Vec2, Vec2)> {
    let (a, b, r) = (v2(a), v2(b), pos(r));
    let (d, l2) = (b - a, (b - a).length_squared());
    if l2 < 1e-9 {
        return (a.length() <= r).then_some((a, b));
    }
    let m = -a.dot(d) / l2;
    let h = ((r * r - (a + d * m).length_squared()) / l2).max(0.0).sqrt();
    let (t0, t1) = ((m - h).max(0.0), (m + h).min(1.0));
    (t0 < t1).then(|| (a + d * t0, a + d * t1))
}

/// A piece of ring from `from` to `to`, degrees; `to` may be smaller (against the clock).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    pub from: f32,
    pub to: f32,
    pub r_in: f32,
    pub r_out: f32,
}

impl Arc {
    pub fn at(&self, u: f32) -> f32 {
        self.from + (self.to - self.from) * c01(u)
    }
    pub fn len_px(&self) -> f32 {
        (self.to - self.from).abs().to_radians() * 0.5 * (self.r_in + self.r_out)
    }
}

/// Point on the screen, from the disc's middle.
pub fn polar(r: f32, deg: f32) -> Vec2 {
    let (s, c) = deg.to_radians().sin_cos();
    Vec2::new(s, -c) * r
}

/// B7. Alert over the top, health under the disc, on ONE ring: neither hides the other and the box stays as large as today's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arcs {
    /// The whole track; what is charged comes from `alert_fill`.
    pub alert: Arc,
    /// All health segments together, number excluded.
    pub health: Arc,
    /// Middle of the number, inside the ring at the left end of the health arc, and its cap height.
    pub number: Vec2,
    pub digit_px: f32,
    /// Half side of the square that holds everything.
    pub half_px: f32,
}

pub fn arcs(disc: &Disc, size: f32, ui: f32, law: &RadarLaw) -> Arcs {
    let band = ((law.band_px + law.band_grow_px * (1.0 - c01(size))) * ui01(ui)).max(11.0);
    let r_in = disc.r_px + law.gap_px;
    let (r_out, mid) = (r_in + band, r_in + 0.5 * band);
    // Room for three digits of 0.62 em and some air.
    let tab = ((3.0 * 0.62 * band + 6.0) / mid).to_degrees();
    Arcs {
        alert: Arc { from: 262.0, to: 458.0, r_in, r_out },
        health: Arc { from: 252.0 - tab, to: 108.0, r_in, r_out },
        number: polar(mid, 252.0 - tab * 0.5),
        digit_px: band,
        half_px: r_out + 1.0,
    }
}

impl Arcs {
    /// Place of health segment `i` of `n` (1..=10). Segment 0 lies beside the number and is the last one the player loses.
    pub fn segment(&self, i: usize, n: usize) -> Arc {
        let n = n.clamp(1, 10);
        let i = i.min(n - 1);
        let air = if i + 1 < n { 3.0 * (self.health.to - self.health.from).abs() / self.health.len_px() } else { 0.0 };
        Arc { from: self.health.at(i as f32 / n as f32), to: self.health.at((i + 1) as f32 / n as f32) + air, ..self.health }
    }
    /// The charged part of the alert arc. Nothing at Calm. `level` from ALERT's latch.
    pub fn alert_fill(&self, alert: f32, level: Level) -> Option<Arc> {
        (level != Level::Calm && c01(alert) > 0.0).then(|| Arc { to: self.alert.at(alert), ..self.alert })
    }
    /// Middle of the disc on the screen: the square stays in the top right corner.
    pub fn centre(&self, screen: Vec2, edge: f32) -> Vec2 {
        Vec2::new(screen.x - edge - self.half_px, edge + self.half_px)
    }
}

/// Ink teeth on the charged arc, 0..=11: the level told by a shape, for those who cannot tell the colours.
pub fn teeth(level: Level) -> u32 {
    [0, 0, 3, 6, 11][level as usize]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }
    pub fn overlaps(&self, o: &Rect) -> bool {
        self.min.x < o.max.x && o.min.x < self.max.x && self.min.y < o.max.y && o.min.y < self.max.y
    }
}

/// B6. The unfolded sheet, logical pixels: map, radar, clocks, objectives, notes, legend, in this order. The radar with its arcs
/// keeps its corner, so health and alert never leave the page. A window under 1280x720 gets the 1280x720 sheet.
pub fn tab_layout(w: f32, h: f32, law: &RadarLaw) -> [(&'static str, Rect); 6] {
    let w = if w.is_finite() { w.clamp(1280.0, 8000.0) } else { 1280.0 };
    let h = if h.is_finite() { h.clamp(720.0, 5000.0) } else { 720.0 };
    let (ui, edge, air) = (ui_scale(h), 20.0, 14.0);
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect { min: Vec2::new(x0, y0), max: Vec2::new(x1, y1) };
    let (right, bottom) = (w - edge, h - edge);
    let side = 2.0 * arcs(&Disc::new(1.0, ui, law), 1.0, ui, law).half_px;
    let x = right - (300.0 * ui).max(side);
    let y1 = edge + side + air;
    let y2 = y1 + 96.0 * ui;
    let foot = bottom - 100.0 * ui;
    let split = edge + (x - air - edge) * 0.62;
    [
        ("map", r(edge, edge, x - air, foot - air)),
        ("radar", r(right - side, edge, right, edge + side)),
        ("clocks", r(x, y1, right, y2)),
        ("objectives", r(x, y2 + air, right, bottom)),
        ("notes", r(edge, foot, split, bottom)),
        ("legend", r(split + air, foot, x - air, bottom)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{storm, sweep, HOSTILE};

    fn both(mut f: impl FnMut(&RadarLaw, &str)) {
        sweep::<RadarLaw>(&mut f);
        storm::<RadarLaw>(300, 7, &mut f);
    }

    #[test]
    fn the_port_matches_the_game() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/co_ai/src/senses.rs");
        let src = std::fs::read_to_string(path).expect("co_ai senses");
        for s in ["70.0 * loudness.powf(1.3)", "DIFFRACTION: f32 = 0.4", "Stance::Stand => 1.62"] {
            assert!(src.contains(s), "the hearing law changed: {s:?} is gone, update the port");
        }
    }

    #[test]
    fn disc_shrinks_and_fades_only_one_way() {
        both(|law, who| {
            let (mut last, mut edge) = (1.0f32, 1.0f32);
            for i in 0..=200 {
                let x = i as f32 / 200.0;
                let s = size(x, Level::of(x), law);
                assert!(s <= last + 1e-6 && s >= 1.0 - law.shrink - 1e-5, "{who}: size {s} after {last}");
                let a = disc_alpha(x, 0.0, law);
                assert!((0.0..=edge + 1e-6).contains(&a), "{who}: paper {a} after {edge}");
                (last, edge) = (s, a);
            }
        });
        let law = RadarLaw::default();
        let jump = size(0.65, Level::Search, &law) - size(0.65, Level::Hunt, &law);
        assert!((0.03..0.05).contains(&jump), "a small snap, not {jump}");
    }

    #[test]
    fn circles_tell_the_truth() {
        let law = RadarLaw::default();
        for (l, d3) in [(0.04, 1.066), (0.15, 5.94), (0.42, 22.66), (1.0, 70.0)] {
            assert!((audible_radius(l) - d3).abs() < 0.02, "{l}: {}", audible_radius(l));
            let r = reach(l);
            assert!(r.walled_m <= r.open_m && r.open_m <= d3 + 0.01);
            // A guard standing on the circle has his ear at exactly the hearing distance.
            assert!(r.open_m == 0.0 || (r.open_m.hypot(EAR_M) - audible_radius(l)).abs() < 1e-3);
            println!("RADAR loudness {l}: 3D {:.2} m, circle {:.2} m, behind a wall {:.2} m", audible_radius(l), r.open_m, r.walled_m);
        }
        assert_eq!(reach(0.04).open_m, 0.0, "sneaking draws no circle");
        both(|law, who| {
            for i in 0..80 {
                let (r, a) = noise_ring(i as f32 * 0.05, 20.0, law);
                assert!((0.0..=20.0).contains(&r) && (0.0..=1.0).contains(&a), "{who}");
            }
            assert_eq!(noise_ring(law.ring_out_s, 20.0, law), (20.0, 1.0), "{who}: full strength at the true distance");
        });
    }

    #[test]
    fn you_know_only_what_you_learnt() {
        both(|law, who| {
            let run = |m: &mut Memory, p: Percept, s: f32| (0..(s * 20.0) as u32).for_each(|_| m.step(0.05, &p, 3, law));
            let inside = Percept { alive: true, heard: 0.9, indoor: true, at: Vec2::new(9.0, 4.0), yaw: 1.0, visible: false };
            let mut m = Memory::default();
            run(&mut m, inside, 5.0);
            assert_eq!(m, Memory { age: m.age, ..Default::default() }, "{who}: an indoor man never seen gives nothing away");
            run(&mut m, Percept { indoor: false, ..inside }, 0.1);
            assert_eq!((m.know, m.cone_alpha(law)), (Know::Heard, 0.0), "{who}");
            let off = m.at.distance(inside.at);
            assert!(off > 0.3 && off <= m.blur_m, "{who}: he is inside the smudge, not at its middle ({off})");
            run(&mut m, Percept { visible: true, ..inside }, 1.2);
            assert_eq!((m.know, m.at), (Know::Seen, inside.at), "{who}");
            // He creeps away without a sound: the mark must not go with him (longer than `fresh_s`, shorter than `forget_s`).
            let mut q = m;
            run(&mut q, Percept { heard: 0.0, at: Vec2::ZERO, ..inside }, 7.0);
            assert_eq!((q.know, q.at), (Know::LastSeen, inside.at), "{who}: the mark followed a silent man");
            // He walks off and dies unseen: the mark stays, ages, and ends.
            run(&mut m, Percept { alive: false, at: Vec2::ZERO, ..inside }, 0.5);
            assert_eq!((m.know, m.at), (Know::LastSeen, inside.at), "{who}");
            assert!(m.cone_alpha(law) < law.cone && m.mark_alpha(law) > 0.0, "{who}");
            run(&mut m, Percept::default(), 121.0);
            assert_eq!(m.know, Know::Unknown, "{who}");
        });
    }

    /// Both found by ALERT's review.
    #[test]
    fn a_fence_hides_nobody_and_a_smudge_copies_no_walk() {
        both(|law, who| {
            let (mut m, mut seen) = (Memory::default(), false);
            for i in 0..800 {
                m.step(0.05, &Percept { visible: i / 2 % 2 == 0, alive: true, ..Default::default() }, 1, law);
                seen |= m.know == Know::Seen;
            }
            assert!(seen, "{who}: in view half the time and never noticed");
            let (mut m, mut offs) = (Memory::default(), vec![]);
            for i in 0..400 {
                let at = Vec2::new(i as f32 * 0.05, 0.0);
                let n = m.placed;
                m.step(0.05, &Percept { alive: true, heard: 0.5, at, ..Default::default() }, 42, law);
                if m.placed != n {
                    offs.push(m.at - at);
                }
            }
            assert!(offs.len() >= 15 && offs.windows(2).all(|w| w[0].distance(w[1]) > 1e-3), "{who}: {offs:?}");
            let mean = offs.iter().sum::<Vec2>() / offs.len() as f32;
            assert!(mean.length() < 0.6 * m.blur_m, "{who}: they all lean one way, {mean}");
        });
    }

    #[test]
    fn arcs_stay_readable_and_apart() {
        both(|law, who| {
            for i in 0..=20 {
                for ui in [0.85, 1.0, 1.6] {
                    let s = size(i as f32 / 20.0, Level::of(i as f32 / 20.0), law);
                    let a = arcs(&Disc::new(s, ui, law), s, ui, law);
                    assert!(a.digit_px >= 11.0 && a.health.from > a.health.to + 40.0, "{who}: {a:?}");
                    // Ten segments is the hardest case: each still shows ink.
                    for k in 0..10 {
                        assert!(a.segment(k, 10).len_px() >= 2.0, "{who}: segment {k} is {:.1} px", a.segment(k, 10).len_px());
                        assert!(k == 0 || a.segment(k - 1, 10).to > a.segment(k, 10).from, "{who}: segments touch");
                    }
                    assert!(a.alert.to - 360.0 < a.health.to && a.alert.from > a.health.from, "{who}: arcs overlap");
                }
            }
        });
        let a = arcs(&Disc::new(1.0, 1.0, &RadarLaw::default()), 1.0, 1.0, &RadarLaw::default());
        assert!(2.0 * a.half_px <= 230.0, "not larger than today's 230 px box");
        assert!(a.alert_fill(0.05, Level::Calm).is_none());
    }

    #[test]
    fn tab_sheet_never_overlaps() {
        both(|law, who| {
            for (w, h) in [(1280.0, 720.0), (1600.0, 900.0), (1920.0, 1080.0)] {
                let all = tab_layout(w, h, law);
                for (i, (n, r)) in all.iter().enumerate() {
                    assert!(r.min.min_element() >= 20.0 && r.max.x <= w - 19.9 && r.max.y <= h - 19.9, "{who} {w}: {n} off the page");
                    assert!(r.size().x >= 140.0 && r.size().y >= 80.0, "{who} {w}: {n} too small {:?}", r.size());
                    assert!(all[..i].iter().all(|(_, o)| !r.overlaps(o)), "{who} {w}: {n} overlaps");
                }
            }
        });
    }

    #[test]
    fn broken_inputs_stay_finite() {
        let law = RadarLaw::default();
        for x in HOSTILE {
            for y in HOSTILE {
                let (p, q) = (Vec2::new(x, y), Vec2::new(y, x));
                let d = Disc::new(x, y, &law);
                let mut m = Memory::default();
                m.step(x, &Percept { visible: x > 0.0, alive: true, heard: y, at: p, yaw: x, indoor: false }, 1, &law);
                let a = arcs(&d, x, y, &law);
                let (nr, na) = noise_ring(x, y, &law);
                let r = reach(x);
                let mut out = vec![size(x, Level::Hunt, &law), follow(x, y, x, &law), disc_alpha(x, y, &law), d.r_px, d.range_m, nr, na, r.open_m, r.walled_m, overflow(x, &d)];
                out.extend([m.at.x, m.at.y, m.yaw, m.mark_alpha(&law), a.half_px, a.number.x, tab_layout(x, y, &law)[0].1.max.x]);
                out.extend(sketch(p, q, 5, &law).iter().chain(&[d.place(p, y), d.north(x)]).flat_map(|v| [v.x, v.y]));
                if let Some((s, e)) = clip(p, q, 30.0) {
                    out.extend([s.x, s.y, e.x, e.y]);
                }
                assert!(out.iter().all(|v| v.is_finite()), "{x} {y}: {out:?}");
            }
        }
    }
}
