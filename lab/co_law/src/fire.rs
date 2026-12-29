//! FIRE: oil leak and drips, pool outline, ripples, flames, smoke, breath, fireball (rows F1-F6, D6). Pure, no state.
//! Ground points are `Vec2(x, z)` in metres, air points `Vec3` (y up). Ages and times in seconds. Bad input (NaN) counts as 0.
use crate::tunable;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const G: f32 = 9.81;
/// Hidden circles per spill.
pub const CIRCLES: usize = 7;
/// About as many tongues as one pool may draw.
pub const MAX_TONGUES: f32 = 60.0;

tunable!(OilLaw, "oil", {
    drum_l = 200.0, 5.0, 400.0, "L", "a drum holds more, so it leaks longer and the pool ends larger";
    drum_h_m = 0.85, 0.2, 1.5, "m", "stronger jet from a full drum";
    discharge = 0.6, 0.2, 1.0, "ratio", "the same hole lets more through";
    hurry = 6.0, 1.0, 30.0, "ratio", "the leak plays faster than a real one, with the same oil in the end";
    k_leak = 1.0, 0.25, 4.0, "x", "this level's drums leak faster";
    thread_m_per_lps = 1.2, 0.2, 4.0, "m.s/L", "the thread holds together further down before it breaks into drops";
    drop_ml = 20.0, 4.0, 80.0, "ml", "fewer, fatter drops at the end";
    drop_hz_max = 8.0, 2.0, 20.0, "1/s", "a busier string of drops while the flow is strong";
    thick_mm = 10.2, 2.0, 40.0, "mm", "a smaller, deeper pool for the same oil";
    fill_m = 0.30, 0.02, 0.6, "m", "wider webs fill the gaps between lobes and between pools";
    cycle_s = 9.0, 3.0, 60.0, "s", "the rim creeps more slowly";
    settle_s = 8.0, 1.0, 60.0, "s", "the rim keeps creeping longer after the spill";
    ring_mps = 0.45, 0.1, 1.5, "m/s", "rings run outward faster";
    ring_m = 0.16, 0.05, 0.6, "m", "rings stand further apart";
    ring_fade_s = 0.7, 0.1, 3.0, "s", "rings live longer";
    bounce = 0.5, 0.0, 0.9, "ratio", "rings come back more strongly from the rim";
});

tunable!(FlameLaw, "flame", {
    top_m = 8.0, 1.0, 12.0, "m", "taller fires";
    k_height = 1.0, 0.25, 1.5, "x", "this level's flames stand taller";
    half_m = 2.8, 0.5, 6.0, "m", "a fire must be wider before it stands tall";
    edge_m = 0.9, 0.1, 3.0, "m", "flames climb more slowly from the rim to the heart";
    reach_m = 5.0, 0.5, 10.0, "m", "fires feed each other from further away";
    gap_m = 0.45, 0.2, 1.5, "m", "fewer, wider tongues";
    curl = 0.16, 0.0, 0.4, "ratio", "tongues snake more";
    dance_hz = 1.6, 0.2, 5.0, "1/s", "tongues move faster";
    flicker = 0.18, 0.0, 0.5, "ratio", "heights jump more";
    inward = 0.35, 0.0, 0.6, "ratio", "tips lean more to the heart";
    wind_half_mps = 7.0, 1.0, 30.0, "m/s", "flames stand up better in the wind";
    burn_s = 20.0, 4.0, 120.0, "s", "a pool burns longer";
    ball_share = 0.45, 0.1, 1.0, "ratio", "the fireball fills more of the blast radius";
    ball_grow_s = 0.35, 0.05, 1.5, "s", "the fireball opens more slowly";
    ball_cool_s = 1.2, 0.2, 5.0, "s", "the fireball glows longer";
});

tunable!(AirLaw, "air", {
    warm_c = 20.0, 12.0, 30.0, "C", "smoke is already brisk in milder air";
    cold_c = -10.0, -40.0, 8.0, "C", "the full winter look comes sooner";
    cold_push = 0.9, 0.0, 3.0, "ratio", "smoke and breath climb faster in the cold";
    cold_more = 0.6, 0.0, 2.0, "ratio", "more smoke and breath in the cold";
    k_rise = 1.0, 0.25, 4.0, "x", "everything that rises, rises faster here";
    slow_s = 1.2, 0.2, 10.0, "s", "the plume keeps its speed longer";
    take_s = 0.5, 0.05, 3.0, "s", "smoke goes straight up longer before the wind bends it";
    wander = 0.22, 0.0, 0.6, "ratio", "smoke snakes more in warm air";
    spread = 0.22, 0.05, 0.6, "ratio", "puffs swell more as they climb";
    breath_none_c = 9.0, 8.0, 18.0, "C", "breath shows on milder days";
    breath_full_c = -5.0, -30.0, 5.0, "C", "breath is solid white sooner";
    wet_c = 2.0, 0.0, 5.0, "C", "rain and fog make breath show on milder days";
});

fn fin(x: f32, lo: f32, hi: f32) -> f32 {
    if x.is_nan() { 0f32.clamp(lo, hi) } else { x.clamp(lo, hi) }
}
fn fin2(v: Vec2) -> Vec2 {
    Vec2::new(fin(v.x, -1e4, 1e4), fin(v.y, -1e4, 1e4))
}
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// 0..1, the same for the same numbers on every machine.
fn hash(a: i32, b: i32, k: u32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B9) ^ (b as u32).wrapping_mul(0x85EB_CA6B) ^ k.wrapping_mul(0xC2B2_AE35);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

// ---------------------------------------------------------------- F1 leak, thread, drops

/// One hole in one drum. Outflow follows the root of the height of oil above the hole, so the flow falls in a straight line to
/// 0 at `dry_s` and everything below has an exact formula at any time: no state, same drops at any frame rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leak {
    /// Litres above the hole at the start.
    pub litres: f32,
    /// First flow, L/s.
    pub q0: f32,
    /// The hole runs dry after so long.
    pub dry_s: f32,
    /// First speed of the oil in the hole, m/s.
    pub v0: f32,
}

/// Flow in L/s through a hole of `hole_mm` under `level01` of a drum of oil. 0..about 1800 at the wildest bounds.
pub fn leak_rate(level01: f32, hole_mm: f32, law: &OilLaw) -> f32 {
    let r = fin(hole_mm, 1.0, 60.0) * 0.0005;
    let v = (2.0 * G * law.drum_h_m * fin(level01, 0.0, 1.0)).sqrt();
    law.k_leak * law.hurry * law.discharge * PI * r * r * v * 1000.0
}

impl Leak {
    /// `level01` = height of oil ABOVE the hole as a share of the drum: 0.7 for a hole near the foot, 0 above the oil.
    pub fn new(level01: f32, hole_mm: f32, law: &OilLaw) -> Self {
        let level = fin(level01, 0.0, 1.0);
        let q0 = leak_rate(level, hole_mm, law);
        let litres = law.drum_l * level;
        Self { litres, q0, dry_s: if q0 > 1e-6 { 2.0 * litres / q0 } else { 0.0 }, v0: (2.0 * G * law.drum_h_m * level).sqrt() }
    }
    /// 1 at the start, 0 when dry: flow and jet speed both follow it.
    fn left(&self, t: f32) -> f32 {
        if self.dry_s > 0.0 { 1.0 - fin(t, 0.0, self.dry_s) / self.dry_s } else { 0.0 }
    }
    /// L/s now, `q0..0`, never rising.
    pub fn flow(&self, t: f32) -> f32 {
        self.q0 * self.left(t)
    }
    /// Litres on the ground so far, 0..=litres.
    pub fn spilled(&self, t: f32) -> f32 {
        self.litres * (1.0 - self.left(t).powi(2))
    }
    /// Unbroken oil under the hole, metres, 0..3. Longer than the fall = a thread all the way down to the pool.
    pub fn thread_len(&self, t: f32, law: &OilLaw) -> f32 {
        (law.thread_m_per_lps * self.flow(t)).min(3.0)
    }
    /// Oil that left the hole `tau` s ago: metres (away from the drum, down). The arc shortens as the drum empties.
    pub fn arc(&self, t: f32, tau: f32) -> Vec2 {
        let tau = fin(tau, 0.0, 2.0);
        Vec2::new(self.v0 * self.left(t) * tau, 0.5 * G * tau * tau)
    }
    /// Share of its width a thread still has after falling `down_m`, 0..1: it stretches thin.
    pub fn thin(&self, t: f32, down_m: f32) -> f32 {
        let v2 = (self.v0 * self.left(t)).powi(2) + 0.05;
        (v2 / (v2 + 2.0 * G * fin(down_m, 0.0, 10.0))).powf(0.25)
    }
    /// When the flow gets too weak for the full drop rate.
    fn slow_from(&self, law: &OilLaw) -> f32 {
        if self.q0 <= 0.0 { return 0.0; }
        self.dry_s * (1.0 - law.drop_hz_max * law.drop_ml * 0.001 / self.q0).max(0.0)
    }
    /// Drops let go up to `t` (a fraction = the one still hanging). Never falls, never faster than `drop_hz_max`.
    pub fn drops(&self, t: f32, law: &OilLaw) -> f32 {
        let (t, t1) = (fin(t, 0.0, self.dry_s), self.slow_from(law));
        let early = law.drop_hz_max * t.min(t1);
        if t <= t1 { early } else { early + (self.spilled(t) - self.spilled(t1)) / (law.drop_ml * 0.001) }
    }
    /// Moment at which drop `n` (0 = the first) lets go; None when the drum has fewer.
    pub fn drop_time(&self, n: u32, law: &OilLaw) -> Option<f32> {
        let (n, t1) = (n as f32 + 1.0, self.slow_from(law));
        let early = law.drop_hz_max * t1;
        if n <= early { return Some(n / law.drop_hz_max); }
        let share = 1.0 - (self.spilled(t1) + (n - early) * law.drop_ml * 0.001) / self.litres.max(1e-6);
        (share >= 0.0 && self.dry_s > 0.0).then(|| self.dry_s * (1.0 - share.sqrt()))
    }
    /// Radius of a drop that lets go now, metres, that of `drop_ml` at least, 0.12 at most.
    pub fn drop_radius(&self, t: f32, law: &OilLaw) -> f32 {
        let litres = (self.flow(t) / law.drop_hz_max).max(law.drop_ml * 0.001);
        (0.75 * litres * 0.001 / PI).cbrt().min(0.12)
    }
}

// ---------------------------------------------------------------- F2 pool

/// Oil that came down at one place. `litres` = what lies there NOW (grows while it pours, shrinks while it burns).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spill {
    pub at: Vec2,
    pub litres: f32,
    pub age: f32,
    pub seed: i32,
}

/// Ground covered by so much oil, m2, 0..2500.
pub fn pool_area(litres: f32, law: &OilLaw) -> f32 {
    fin(litres, 0.0, 5000.0) / law.thick_mm
}

/// One hidden circle. `r` may be negative: then it only adds to its neighbours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub at: Vec2,
    pub r: f32,
    /// The m2 of oil it stands for (the flames are fed by this).
    pub share: f32,
}

/// One outline: hidden circles joined by a smooth union, cut at the `level` where the area equals the oil.
/// These numbers are all the shader needs; `sdf` is the same formula, so what burns is what is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Pool {
    pub circles: Vec<Circle>,
    pub join: f32,
    pub level: f32,
    pub area: f32,
}

impl Pool {
    /// One spill alone, its level already folded into the radii (so `level` = 0).
    fn single(s: &Spill, law: &OilLaw) -> Self {
        let area = pool_area(s.litres, law);
        let (r, at, age) = ((area / PI).sqrt(), fin2(s.at), fin(s.age, 0.0, 1e4));
        // Runs while oil arrives, then creeps at a seventh of the pace.
        let turn = TAU / law.cycle_s * (0.15 * age + 0.85 * law.settle_s * (1.0 - (-age / law.settle_s).exp()));
        let mut circles = vec![Circle { at, r: 0.60 * r, share: 0.36 }];
        for i in 1..CIRCLES {
            let h = |k: u32| hash(s.seed, i as i32, k);
            let a = TAU * i as f32 / (CIRCLES - 1) as f32 + 0.9 * h(1) + 0.4 * (turn + TAU * h(2)).sin();
            let d = 0.50 + 0.16 * (1.3 * turn + TAU * h(3)).sin();
            let rr = 0.32 + 0.14 * h(4) + 0.05 * (0.7 * turn + TAU * h(5)).sin();
            circles.push(Circle { at: at + Vec2::from_angle(a) * d * r, r: rr * r, share: rr * rr });
        }
        let all: f32 = circles.iter().map(|c| c.share).sum();
        let mut q = Self { circles, join: law.fill_m, level: 0.0, area };
        let level = q.find_level();
        q.level = 0.0;
        q.circles.iter_mut().for_each(|c| (c.r, c.share) = (c.r + level, c.share * area / all));
        q
    }
    /// Spills that belong together (see `pools`).
    pub fn new(spills: &[Spill], law: &OilLaw) -> Self {
        let mut one: Vec<Pool> = spills.iter().map(|s| Pool::single(s, law)).collect();
        if one.len() == 1 { return one.remove(0); }
        let k = law.fill_m;
        // A newborn spill at the rim of another pool swells in; it does not push out a bulge at once.
        let quiet: Vec<f32> = (0..one.len()).map(|i| {
            let near = (0..one.len()).filter(|j| *j != i).map(|j| one[j].sdf(spills[i].at)).fold(1e4, f32::min);
            let grown = smooth((one[i].area / PI).sqrt() / (4.0 * k)).max(1e-3);
            k * (1.0 + (grown - 1.0) * smooth(1.0 - near / (3.0 * k))).ln()
        }).collect();
        let circles = one.iter().zip(&quiet).flat_map(|(q, less)| q.circles.iter().map(move |c| Circle { r: c.r + less, ..*c })).collect();
        let mut pool = Self { circles, join: k, level: 0.0, area: one.iter().map(|q| q.area).sum() };
        pool.find_level();
        pool
    }
    /// Box round everything, with room for the webs.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let r = (self.area / PI).sqrt();
        let m = self.level.max(0.0) + (3.0 * self.join).min(r) + 0.15 * r + 1e-3;
        let lo = self.circles.iter().map(|c| c.at - c.r.max(0.0)).reduce(Vec2::min).unwrap_or_default();
        let hi = self.circles.iter().map(|c| c.at + c.r.max(0.0)).reduce(Vec2::max).unwrap_or_default();
        (lo - m, hi + m)
    }
    /// The joined field: -k ln sum(exp(-d / k)). The order of the circles does not matter.
    fn field(&self, p: Vec2) -> f32 {
        let d = |c: &Circle| p.distance(c.at) - c.r;
        let m = self.circles.iter().map(d).fold(f32::INFINITY, f32::min);
        if !m.is_finite() { return 1e4; }
        m - self.join * self.circles.iter().map(|c| (-(d(c) - m) / self.join).exp()).sum::<f32>().ln()
    }
    /// The level that gives the right area: the n-th smallest of a grid of samples. Works for any number of lobes.
    /// Spills on top of each other need a high level, so the box grows until the level fits into it.
    fn find_level(&mut self) -> f32 {
        const N: usize = 56;
        self.level = 0.0;
        for _ in 0..6 {
            let (lo, hi) = self.bounds();
            let step = (hi - lo) / N as f32;
            let mut v: Vec<f32> = (0..N * N).map(|i| self.field(lo + step * Vec2::new((i % N) as f32 + 0.5, (i / N) as f32 + 0.5))).collect();
            v.sort_by(f32::total_cmp);
            let want = (self.area / (step.x * step.y).max(1e-12)).clamp(0.0, (N * N - 2) as f32);
            let found = v[want as usize] + (v[want as usize + 1] - v[want as usize]) * want.fract();
            let room = 0.1 * (self.area / PI).sqrt();
            let fits = found <= self.level + room;
            self.level = found;
            if fits { break; }
        }
        self.level
    }
    /// Metres to the rim, negative on oil. Slope at most 1: it never claims more depth than there is.
    pub fn sdf(&self, p: Vec2) -> f32 {
        if self.area <= 0.0 { 1e4 } else { self.field(fin2(p)) - self.level }
    }
    /// Metres inside the rim, 0 off the oil.
    pub fn depth(&self, p: Vec2) -> f32 {
        (-self.sdf(p)).max(0.0)
    }
}

/// Spills grouped into pools: those whose webs can touch share one outline.
pub fn pools(spills: &[Spill], law: &OilLaw) -> Vec<Pool> {
    let r = |s: &Spill| 1.2 * (pool_area(s.litres, law) / PI).sqrt() + 3.0 * law.fill_m;
    let mut groups: Vec<Vec<Spill>> = vec![];
    for s in spills.iter().filter(|s| pool_area(s.litres, law) > 1e-5) {
        let (near, mut rest): (Vec<_>, Vec<_>) = groups.into_iter().partition(|g| g.iter().any(|o| fin2(o.at).distance(fin2(s.at)) < r(o) + r(s)));
        let mut one: Vec<Spill> = near.into_iter().flatten().collect();
        one.push(*s);
        rest.push(one);
        groups = rest;
    }
    groups.iter().map(|g| Pool::new(g, law)).collect()
}

// ---------------------------------------------------------------- F3 ripples

/// Height of the oil skin, -1..1, `dist` m from a drop that landed `age` s ago. `depth_drop`, `depth_here` = `Pool::depth` at
/// both places: they put the mirror image of the drop behind the rim, so the ring comes back from it.
pub fn ripple(dist: f32, age: f32, depth_drop: f32, depth_here: f32, law: &OilLaw) -> f32 {
    let (d, age) = (fin(dist, 0.0, 100.0), fin(age, 0.0, 60.0));
    let wave = |d: f32| {
        let x = (d - law.ring_mps * age) / law.ring_m;
        (TAU * x).cos() * (-x * x).exp() / (1.0 + d / law.ring_m).sqrt()
    };
    let mirror = (d * d + 4.0 * fin(depth_drop, 0.0, 100.0) * fin(depth_here, 0.0, 100.0)).sqrt();
    smooth(age / 0.06) * (-age / law.ring_fade_s).exp() * (wave(d) + law.bounce * wave(mirror)) / (1.0 + law.bounce)
}

// ---------------------------------------------------------------- F4 flames

/// Share of the oil still there after burning for `t` s, 1..0: whole for long, then the rim draws in fast.
pub fn burn_share(t: f32, law: &FlameLaw) -> f32 {
    1.0 - fin(t / law.burn_s, 0.0, 1.0).powi(3)
}

/// All pools of a place and the fronts that run across them: (where it was lit, how far the front has come).
#[derive(Clone, Copy, Debug)]
pub struct Blaze<'a> {
    pub pools: &'a [Pool],
    pub fronts: &'a [(Vec2, f32)],
}

impl Blaze<'_> {
    fn front(&self, p: Vec2) -> f32 {
        self.fronts.iter().map(|f| fin(f.1, 0.0, 1e3) - p.distance(fin2(f.0))).fold(-1e3, f32::max)
    }
    /// Metres inside the burning area, 0 where nothing burns.
    pub fn depth(&self, p: Vec2) -> f32 {
        let p = fin2(p);
        self.pools.iter().map(|q| q.depth(p)).fold(0.0, f32::max).min(self.front(p).max(0.0))
    }
    /// Burning m2 that feed the flames at `p`, and the middle of them.
    fn feed(&self, p: Vec2, law: &FlameLaw) -> (f32, Vec2) {
        let (mut sum, mut mid) = (0.0, Vec2::ZERO);
        for c in self.pools.iter().flat_map(|q| &q.circles) {
            let r = (c.share / PI).sqrt().max(1e-3);
            let a = c.share * smooth(0.5 + 0.5 * self.front(c.at) / r) / (1.0 + (p.distance(c.at) / law.reach_m).powi(2));
            sum += a;
            mid += (c.at - p) * a;
        }
        (sum, p + mid / sum.max(1e-9))
    }
    /// Height of the fire at `p` without flicker, metres, 0..top_m * k_height. 0 at the rim, tallest at the heart, more when
    /// other fires burn near.
    pub fn height(&self, p: Vec2, law: &FlameLaw) -> f32 {
        let (p, d) = (fin2(p), self.depth(p));
        if d <= 0.0 { return 0.0; }
        // Size of the fire against `half_m`. A small one has a narrow rim as well, or it would hurt without being seen.
        let size = (self.feed(p, law).0 / PI).sqrt() / law.half_m;
        let x = d / (d + law.edge_m * size / (1.0 + size)) * size.powf(1.35);
        law.top_m * law.k_height * x / (1.0 + x)
    }
    /// Distance between tongues. Give it the FINAL area: a spacing that changes would deal the tongues again.
    pub fn spacing(final_area: f32, law: &FlameLaw) -> f32 {
        law.gap_m.max((fin(final_area, 0.0, 1e4) / MAX_TONGUES).sqrt())
    }
    /// The tongues of this moment. Their roots are fixed places on the ground: a tongue grows and dies, it never slides.
    pub fn tongues(&self, spacing: f32, t: f32, wind: Vec2, law: &FlameLaw) -> Vec<Tongue> {
        let (gap, t) = (fin(spacing, 0.1, 10.0), fin(t, 0.0, 1e5));
        let w = fin2(wind);
        let push = w / (w.length() + law.wind_half_mps);
        let mut seen = std::collections::BTreeSet::new();
        for q in self.pools {
            let (lo, hi) = q.bounds();
            let (a, b) = ((lo / gap).floor().as_ivec2(), (hi / gap).ceil().as_ivec2());
            seen.extend((a.x..=b.x.min(a.x + 200)).flat_map(|i| (a.y..=b.y.min(a.y + 200)).map(move |j| (i, j))));
        }
        let mut out = vec![];
        for (i, j) in seen {
            let root = gap * Vec2::new(i as f32 + 0.7 * hash(i, j, 1), j as f32 + 0.7 * hash(i, j, 2));
            let base = self.height(root, law);
            if base < 0.05 { continue; }
            let seed = hash(i, j, 3);
            let beat = 0.6 * (TAU * (law.dance_hz * (0.8 + 0.4 * seed) * t + seed)).sin() + 0.4 * (TAU * (2.3 * law.dance_hz * t + 7.0 * seed)).sin();
            let to = self.feed(root, law).1 - root;
            let lean = (to / (to.length() + 1.0) * law.inward + push).clamp_length_max(0.85);
            out.push(Tongue { root, height: base * (1.0 + law.flicker * beat), width: (0.30 * base).min(1.6 * gap), lean, seed });
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tongue {
    pub root: Vec2,
    pub height: f32,
    /// At its widest, metres.
    pub width: f32,
    /// Sine of the lean, 0..0.85, and its direction.
    pub lean: Vec2,
    pub seed: f32,
}

impl Tongue {
    /// Middle line, `s` = 0 at the root (exactly on the oil) .. 1 at the tip. Metres, y above the oil, 0..=height.
    pub fn spine(&self, s: f32, t: f32, law: &FlameLaw) -> Vec3 {
        let (s, t) = (fin(s, 0.0, 1.0), fin(t, 0.0, 1e5));
        let snake = law.curl * s * (TAU * (0.9 * s - law.dance_hz * t + self.seed)).sin();
        let side = self.lean * s.powf(1.5) + Vec2::from_angle(TAU * 5.0 * self.seed) * snake;
        let q = self.root + side * self.height;
        Vec3::new(q.x, self.height * s * (1.0 - self.lean.length_squared()).max(0.0).sqrt(), q.y)
    }
    /// Half width at `s`, metres: broad foot, belly at a quarter, sharp tip (0 at `s` = 1).
    pub fn half_width(&self, s: f32) -> f32 {
        let s = fin(s, 0.0, 1.0);
        0.5 * self.width * (1.0 - s).powf(0.8) * (0.75 + 1.35 * s)
    }
}

// ---------------------------------------------------------------- F5 F6 smoke, breath

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plume {
    Fire,
    Gun,
    Breath,
}

impl Plume {
    pub const ALL: [Plume; 3] = [Plume::Fire, Plume::Gun, Plume::Breath];
    /// (temperature C, radius of the first puff m, first darkness 0..1, seconds it lives in mild air)
    pub fn start(self) -> (f32, f32, f32, f32) {
        match self {
            Plume::Fire => (400.0, 0.45, 0.95, 4.0),
            Plume::Gun => (150.0, 0.08, 0.35, 1.4),
            Plume::Breath => (33.0, 0.045, 0.0, 1.1),
        }
    }
}

/// 0 in warm air, 1 in deep winter.
pub fn cold01(air_c: f32, law: &AirLaw) -> f32 {
    smooth((law.warm_c - fin(air_c, -60.0, 60.0)) / (law.warm_c - law.cold_c))
}
/// Factor on the number of puffs and on their life, 1..1 + cold_more.
pub fn amount(air_c: f32, law: &AirLaw) -> f32 {
    1.0 + law.cold_more * cold01(air_c, law)
}
/// Climbing speed `age` s after it left its source, m/s, 0..15. The colder the air, the faster.
pub fn rise_speed(what: Plume, air_c: f32, age: f32, law: &AirLaw) -> f32 {
    let (hot, size, ..) = what.start();
    let air = fin(air_c, -60.0, 60.0);
    let lift = (G * size * (hot - air).max(0.0) / (air + 273.15)).sqrt();
    (law.k_rise * lift * (1.0 + law.cold_push * cold01(air, law))).min(15.0) / (1.0 + fin(age, 0.0, 60.0) / law.slow_s).sqrt()
}
/// Where a puff is `age` s after it left, metres from its source, in a steady wind. In gusts step it instead: its speed goes to
/// `wind + up * rise_speed` with the time constant `take_s`.
pub fn plume_at(what: Plume, air_c: f32, wind: Vec2, age: f32, seed: f32, law: &AirLaw) -> Vec3 {
    let (age, seed) = (fin(age, 0.0, 60.0), TAU * fin(seed, 0.0, 1.0));
    let up = 2.0 * law.slow_s * rise_speed(what, air_c, 0.0, law) * ((1.0 + age / law.slow_s).sqrt() - 1.0);
    let carried = age - law.take_s * (1.0 - (-age / law.take_s).exp());
    let snake = law.wander * (1.0 - 0.85 * cold01(air_c, law)) * up / (1.0 + 0.3 * up);
    let a = TAU * 0.35 * up + seed;
    let q = fin2(wind).clamp_length_max(60.0) * carried + Vec2::new(a.sin(), (0.7 * a).cos()) * snake;
    Vec3::new(q.x, up, q.y)
}
/// Radius of a puff that has climbed `up_m`, metres: it takes in air as it goes.
pub fn puff_radius(what: Plume, up_m: f32, law: &AirLaw) -> f32 {
    what.start().1 + law.spread * fin(up_m, 0.0, 200.0)
}
/// Ink of a puff, 0..1: darkest where it leaves the flame, then thinner, 0 at the end of its life (`start().3 * amount`).
pub fn smoke_dark(what: Plume, air_c: f32, age: f32, law: &AirLaw) -> f32 {
    let (_, _, dark, life) = what.start();
    dark * (1.0 - fin(age, 0.0, 60.0) / (life * amount(air_c, law))).max(0.0).powf(1.3)
}
/// Does breath show? 0..1; exactly 0 from `breath_none_c` up (plus `wet_c` in full rain or fog), and 0 for a NaN temperature.
pub fn breath_visible(air_c: f32, wet01: f32, law: &AirLaw) -> f32 {
    let none = law.breath_none_c + law.wet_c * fin(wet01, 0.0, 1.0);
    if air_c.is_nan() { 0.0 } else { smooth((none - air_c) / (none - law.breath_full_c)) }
}

// ---------------------------------------------------------------- D6 fireball

/// Radius of the fireball, metres: 0 at age 0, fast, then steady at `ball_share * blast_radius_m`. Never shrinks: it fades.
pub fn fireball_radius(age: f32, blast_radius_m: f32, law: &FlameLaw) -> f32 {
    let u = fin(age / law.ball_grow_s, 0.0, 1.0);
    law.ball_share * fin(blast_radius_m, 0.0, 100.0) * (1.0 - (1.0 - u).powi(3))
}
/// Red light it throws on the letters, 0..1: full while it opens, then cooling to 0.
pub fn fireball_heat(age: f32, law: &FlameLaw) -> f32 {
    1.0 - smooth((fin(age, 0.0, 1e3) - law.ball_grow_s) / law.ball_cool_s)
}
/// How far its middle has climbed, metres, at most its own full radius.
pub fn fireball_lift(age: f32, blast_radius_m: f32, law: &FlameLaw) -> f32 {
    let r = law.ball_share * fin(blast_radius_m, 0.0, 100.0);
    r * (1.0 - (-(fin(age, 0.0, 1e3) / (law.ball_grow_s + law.ball_cool_s)).powi(2)).exp())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{audit, sweep, Tunable};

    const BAD: [f32; 6] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, 0.0, 1e9];
    fn spill(x: f32, litres: f32, seed: i32) -> Spill {
        Spill { at: Vec2::new(x, 0.0), litres, age: 5.0, seed }
    }
    /// Area counted on another, finer grid than the law's own.
    fn counted(q: &Pool) -> f32 {
        let (lo, hi) = q.bounds();
        let s = (hi - lo + 0.2) / 211.0;
        (0..211 * 211).filter(|i| q.sdf(lo - 0.1 + s * Vec2::new((i % 211) as f32, (i / 211) as f32)) < 0.0).count() as f32 * s.x * s.y
    }

    #[test]
    fn oil_is_never_lost_and_the_flow_only_falls() {
        assert_eq!(audit(&[OilLaw::default().list(), FlameLaw::default().list(), AirLaw::default().list()].concat()), Vec::<String>::new());
        sweep::<OilLaw>(|law, who| {
            let l = Leak::new(0.7, 9.0, law);
            let (n, mut sum, mut last) = (4000, 0.0f64, f32::INFINITY);
            for i in 0..n {
                let t = l.dry_s * (i as f32 + 0.5) / n as f32;
                sum += (l.flow(t) * l.dry_s / n as f32) as f64;
                assert!(l.flow(t) < last && l.drops(t, law) <= law.drop_hz_max * t * 1.001 + 0.01, "{who} at {t}");
                last = l.flow(t);
            }
            assert!((sum as f32 / l.litres - 1.0).abs() < 1e-3 && (l.spilled(l.dry_s) - l.litres).abs() < 1e-3, "{who}: {sum} of {}", l.litres);
            for k in [0, 1, 7, 50, 400] {
                let Some(t) = l.drop_time(k, law) else { continue };
                assert!((l.drops(t, law) - k as f32 - 1.0).abs() < 0.06 + k as f32 * 2e-3, "{who}: drop {k} at {t}");
            }
            for b in BAD {
                let l = Leak::new(b, b, law);
                let v = [l.flow(b), l.spilled(b), l.thread_len(b, law), l.arc(b, b).length(), l.thin(b, b), l.drops(b, law), l.drop_radius(b, law)];
                assert!(v.iter().all(|x| x.is_finite() && *x >= 0.0), "{who} {b}: {v:?}");
                assert!((0..200).all(|i| ripple(0.0, i as f32 * 0.01, 0.0, 0.0, law).abs() <= 1.0), "{who}: ripple too high");
                assert!(ripple(b, b, b, b, law).abs() <= 1.0 && ripple(0.1, 0.3, b, 0.2, law).abs() <= 1.0, "{who} {b}");
            }
        });
    }

    #[test]
    fn a_pool_covers_exactly_its_oil_and_fills_the_gap() {
        sweep::<OilLaw>(|law, who| {
            for spills in [vec![spill(0.0, 200.0, 1)], vec![spill(0.0, 200.0, 1), spill(4.0, 120.0, 2)], vec![spill(0.0, 1.0, 3)],
                vec![spill(0.0, 100.0, 1), spill(0.0, 100.0, 1)], (0..6).map(|i| spill(0.1 * i as f32, 60.0, i)).collect()] {
                for q in pools(&spills, law) {
                    assert!((counted(&q) / q.area - 1.0).abs() < 0.04, "{who}: {} m2 for {}", counted(&q), q.area);
                }
            }
            for b in BAD {
                let s = Spill { at: Vec2::splat(b), litres: b, age: b, seed: 1 };
                assert!(pools(&[s], law).iter().all(|q| q.sdf(Vec2::splat(b)).is_finite() && q.level.is_finite()), "{who} {b}");
            }
        });
        // Two spills whose own outlines would leave a gap: one pool, wet in the middle.
        let law = OilLaw::default();
        let both = pools(&[spill(0.0, 200.0, 1), spill(4.7, 200.0, 2)], &law);
        assert_eq!(both.len(), 1);
        assert!((0..=47).all(|i| both[0].sdf(Vec2::new(i as f32 * 0.1, 0.0)) < 0.0), "a dry gap between the lobes");
        // Being put in one group does not make the rim jump.
        let r = (pool_area(200.0, &law) / PI).sqrt();
        let x = 2.0 * (1.2 * r + 3.0 * law.fill_m);
        let (a, b) = (pools(&[spill(0.0, 200.0, 1), spill(x + 0.01, 200.0, 2)], &law), pools(&[spill(0.0, 200.0, 1), spill(x - 0.01, 200.0, 2)], &law));
        assert_eq!((a.len(), b.len()), (2, 1));
        let jump = (0..60).map(|i| Vec2::from_angle(i as f32 * 0.105) * r).map(|p| (a[0].sdf(p) - b[0].sdf(p)).abs()).fold(0.0, f32::max);
        assert!(jump < 0.02, "rim jumps {jump} m");
        // A first drop at the rim of a pool does not push the rim out.
        let (a, b) = (pools(&[spill(0.0, 200.0, 1)], &law), pools(&[spill(0.0, 200.0, 1), spill(2.5, 0.05, 2)], &law));
        let jump = (0..60).map(|i| Vec2::from_angle(i as f32 * 0.105) * r).map(|p| (a[0].sdf(p) - b[0].sdf(p)).abs()).fold(0.0, f32::max);
        assert!(jump < 0.02, "a drop pushes the rim {jump} m");
    }

    #[test]
    fn flames_stand_on_burning_oil_and_highest_at_the_heart() {
        let oil = OilLaw::default();
        let (one, two) = (pools(&[spill(0.0, 200.0, 1)], &oil), pools(&[spill(0.0, 200.0, 1), spill(4.0, 200.0, 2)], &oil));
        let all = [(Vec2::ZERO, 50.0)];
        let top = |pools: &[Pool], law: &FlameLaw| {
            let b = Blaze { pools, fronts: &all };
            (0..3600).map(|i| Vec2::new((i % 90) as f32 * 0.1 - 2.5, (i / 90) as f32 * 0.15 - 3.0)).map(|p| (b.height(p, law), p)).fold((0.0, Vec2::ZERO), |a, b| if b.0 > a.0 { b } else { a })
        };
        let (law, h1) = (FlameLaw::default(), top(&one, &FlameLaw::default()).0);
        let b = Blaze { pools: &one, fronts: &all };
        let rim: Vec<Vec2> = (0..40_000).map(|i| Vec2::new((i % 200) as f32, (i / 200) as f32) * 0.03 - 3.0).filter(|p| (0.0..0.03).contains(&b.depth(*p)) && b.depth(*p) > 0.0).collect();
        assert!(rim.len() > 50 && rim.iter().all(|p| b.height(*p, &law) < 0.15 * h1), "flames must be low at the rim");
        // What burns is seen: five litres already carry flames.
        let small = pools(&[spill(0.0, 5.0, 1)], &oil);
        let small = Blaze { pools: &small, fronts: &all };
        assert!(top(&pools(&[spill(0.0, 5.0, 1)], &oil), &law).0 > 0.3 && small.tongues(Blaze::spacing(0.5, &law), 0.0, Vec2::ZERO, &law).len() >= 2, "a small fire is invisible");
        // Two pools that do not touch still feed each other.
        let apart = pools(&[spill(0.0, 200.0, 1), spill(8.0, 200.0, 2)], &oil);
        assert!(apart.len() == 2 && top(&apart, &law).0 > 1.03 * h1, "{h1} alone, {} with a neighbour", top(&apart, &law).0);
        sweep::<FlameLaw>(|law, who| {
            let (h1, at) = top(&one, law);
            assert!(at.length() < 1.1 && top(&two, law).0 > h1, "{who}: tallest {h1} m at {at}, merged {}", top(&two, law).0);
            assert!(*law != FlameLaw::default() || top(&two, law).0 > 1.15 * h1, "merging must be SEEN: {h1} -> {}", top(&two, law).0);
            for fronts in [vec![(Vec2::X, 1.0)], all.to_vec(), vec![], vec![(Vec2::splat(f32::NAN), f32::INFINITY)]] {
                let b = Blaze { pools: &two, fronts: &fronts };
                for w in [Vec2::ZERO, Vec2::X * 14.0, Vec2::splat(f32::NAN), Vec2::splat(1e9)] {
                    for f in b.tongues(Blaze::spacing(40.0, law), 3.3, w, law) {
                        assert!(b.depth(f.root) > 0.0 && f.spine(0.0, 3.3, law) == Vec3::new(f.root.x, 0.0, f.root.y), "{who}: no oil under a flame");
                        assert!(f.height > 0.0 && f.height <= law.top_m * law.k_height * (1.0 + law.flicker) && f.spine(1.0, 3.3, law).is_finite(), "{who}: {f:?}");
                    }
                }
            }
            let ages: Vec<f32> = (0..200).map(|i| i as f32 * 0.02).collect();
            assert!(ages.windows(2).all(|a| fireball_radius(a[1], 6.0, law) >= fireball_radius(a[0], 6.0, law) && fireball_heat(a[1], law) <= fireball_heat(a[0], law)), "{who}");
            for b in BAD {
                let v = [fireball_radius(b, b, law) / 100.0, fireball_heat(b, law), fireball_lift(b, b, law) / 100.0, burn_share(b, law)];
                assert!(v.iter().all(|x| (0.0..=1.0).contains(x)), "{who} {b}: {v:?}");
            }
        });
    }

    #[test]
    fn cold_air_lifts_faster_and_straighter_and_summer_hides_breath() {
        sweep::<AirLaw>(|law, who| {
            let wide = |c: f32, p: Plume| (0..40).map(|i| plume_at(p, c, Vec2::ZERO, i as f32 * 0.1, 0.3, law)).filter(|q| q.y > 0.0).map(|q| Vec2::new(q.x, q.z).length() / q.y).fold(0.0, f32::max);
            for p in Plume::ALL {
                assert!(rise_speed(p, -9.0, 0.5, law) > rise_speed(p, 27.0, 0.5, law), "{who} {p:?}");
                assert!(wide(-9.0, p) <= wide(27.0, p) + 1e-4, "{who} {p:?}: wanders more in the cold");
                assert!(plume_at(p, 5.0, Vec2::X * 6.0, 2.0, 0.0, law).x > plume_at(p, 5.0, Vec2::ZERO, 2.0, 0.0, law).x + 0.1, "{who}: wind does not bend it");
                for b in BAD {
                    let v = [rise_speed(p, b, b, law), puff_radius(p, b, law), smoke_dark(p, b, b, law), breath_visible(b, b, law), plume_at(p, b, Vec2::splat(b), b, b, law).length()];
                    assert!(v.iter().all(|x| x.is_finite() && *x >= 0.0) && v[0] <= 15.0 && v[2] <= 1.0 && v[3] <= 1.0, "{who} {b}: {v:?}");
                }
            }
            assert!([24.0, 27.0, 33.0].iter().all(|c| breath_visible(*c, 1.0, law) == 0.0) && breath_visible(-9.0, 0.0, law) > 0.0, "{who}");
        });
    }
}
