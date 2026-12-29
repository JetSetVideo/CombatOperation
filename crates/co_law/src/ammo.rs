//! AMMO: one drawn cartridge per round, spare magazines on the belt, the empty gun, the ammunition case.
//!
//! Spares are REAL magazines with their own rounds. A reload takes the fullest one off the belt; an empty magazine falls,
//! a part-full one goes back into its pouch. Rounds are never made or lost. Guns without a magazine load loose rounds.
use crate::tunable;
use glam::{Vec2, Vec3};

pub const MAX_ROUNDS: u32 = 100;

tunable!(AmmoLaw, "ammo", {
    one_row = 15.0, 8.0, 20.0, "count", "longer magazines still fit in one row";
    gap = 0.22, 0.05, 0.4, "ratio", "more paper between two cartridges";
    group_gap = 0.5, 0.0, 1.0, "ratio", "a clearer break after every fifth cartridge";
    k_icon = 1.0, 0.5, 1.0, "x", "larger cartridges";
    low = 0.25, 0.1, 0.5, "ratio", "the last rounds turn red earlier";
    waist_m = 0.17, 0.13, 0.24, "m", "pouches sit further out";
    first_deg = 32.0, 25.0, 45.0, "deg", "the first pouch sits further from the buckle";
    last_deg = 125.0, 90.0, 150.0, "deg", "pouches reach further round the back";
    drop_again_s = 1.2, 0.5, 3.0, "s", "more time for the second pull that throws an empty gun away";
    lid_deg = 105.0, 60.0, 130.0, "deg", "the lid opens wider";
    open_s = 1.6, 0.6, 4.0, "s", "a case takes longer to open";
});

fn safe(v: f32, lo: f32, hi: f32) -> f32 {
    if v.is_finite() { v.clamp(lo, hi) } else { lo }
}

// ------------------------------------------------------------------ the drawn round

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tip { Round, Point, Hollow, Crimp, Broadhead, Needle, Dome }

/// Silhouette in millimetres: case width, neck width, case length, overall length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cartridge { pub id: &'static str, pub case: f32, pub neck: f32, pub case_len: f32, pub len: f32, pub tip: Tip }

const fn c(id: &'static str, case: f32, neck: f32, case_len: f32, len: f32, tip: Tip) -> Cartridge {
    Cartridge { id, case, neck, case_len, len, tip }
}

/// Ids are the variant names of `co_core::Caliber`, plus the two weapons without a calibre.
pub const CARTRIDGES: [Cartridge; 14] = [
    c("Lr22", 5.7, 5.7, 15.6, 25.4, Tip::Round),
    c("Acp32", 8.5, 8.5, 17.3, 25.0, Tip::Round),
    c("Para9", 9.9, 9.7, 19.2, 29.7, Tip::Round),
    c("Acp45", 12.0, 12.0, 22.8, 32.4, Tip::Round),
    c("Magnum357", 9.6, 9.6, 32.8, 40.4, Tip::Hollow),
    c("Nato556", 9.6, 6.4, 44.7, 57.4, Tip::Point),
    c("Soviet762x39", 11.3, 8.6, 38.7, 56.0, Tip::Point),
    c("Nato762", 12.0, 8.8, 51.2, 71.1, Tip::Point),
    c("Lapua338", 14.9, 9.5, 69.2, 93.5, Tip::Point),
    c("Bmg50", 20.4, 14.2, 99.3, 138.4, Tip::Point),
    c("Gauge12", 20.6, 20.6, 65.0, 65.0, Tip::Crimp),
    c("Bolt", 9.0, 9.0, 150.0, 180.0, Tip::Broadhead),
    c("dart", 11.0, 11.0, 40.0, 62.0, Tip::Needle),
    c("gl40", 40.0, 40.0, 60.0, 100.0, Tip::Dome),
];

pub fn cartridge(id: &str) -> Cartridge {
    CARTRIDGES.iter().find(|c| c.id == id).copied().unwrap_or(CARTRIDGES[2])
}

impl Cartridge {
    /// Width / height of the icon, 0.18..0.6: a true rifle round would be a hair line at 14 px.
    pub fn aspect(&self) -> f32 {
        (self.case / self.len * 1.25).clamp(0.18, 0.6)
    }
    /// Outline in a unit box (x 0..1, y 0 = base .. 1 = tip), left side then right side, 12 points.
    pub fn outline(&self) -> [Vec2; 12] {
        let shoulder = self.case_len / self.len;
        let n = 0.5 * self.neck / self.case;
        let slope = if n < 0.47 { 0.86 * shoulder } else { shoulder };
        // (half width at 60 % of the bullet, half width at the tip)
        let (mid, tip) = match self.tip {
            Tip::Round | Tip::Dome => (0.85 * n, 0.45 * n),
            Tip::Point => (0.6 * n, 0.06 * n),
            Tip::Hollow => (0.8 * n, 0.6 * n),
            Tip::Crimp => (n, n),
            Tip::Broadhead => (0.5, 0.02),
            Tip::Needle => (0.15 * n, 0.1 * n),
        };
        let half = [(0.5, 0.0), (0.5, slope), (n, shoulder), (n, shoulder), (mid, shoulder + 0.6 * (1.0 - shoulder)), (tip, 1.0)];
        std::array::from_fn(|i| {
            let (w, y) = if i < 6 { half[i] } else { half[11 - i] };
            Vec2::new(if i < 6 { 0.5 - w } else { 0.5 + w }, y)
        })
    }
}

// ------------------------------------------------------------------ the row on the page

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round { Full, Last, Spent }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rows { pub n: u32, pub rows: u32, pub per_row: u32, pub icon: Vec2, pub pitch: Vec2, pub group: f32 }

/// One icon per round of the magazine inside a box `w` x `h` px. One row up to `one_row`; above it, the number of rows that
/// draws the largest cartridge. Every icon is inside the box and none touches another.
pub fn row_layout(mag: u32, w: f32, h: f32, shape: &Cartridge, law: &AmmoLaw) -> Rows {
    let (n, w, h) = (mag.clamp(1, MAX_ROUNDS), safe(w, 8.0, 8000.0), safe(h, 4.0, 4000.0));
    let first = if n <= law.one_row.round() as u32 { 1 } else { 2 };
    let fit = |rows: u32| {
        // Whole fives per row, so that the breaks stand under each other.
        let mut per_row = n.div_ceil(rows);
        if rows > 1 {
            per_row = per_row.div_ceil(5) * 5;
        }
        let breaks = ((per_row - 1) / 5) as f32;
        let px = w / (per_row as f32 + breaks * law.group_gap);
        let py = h / rows as f32;
        let ih = (py * (1.0 - 0.5 * law.gap)).min(px * (1.0 - law.gap) / shape.aspect()) * law.k_icon;
        let iw = ih * shape.aspect();
        // Few or thin rounds stand together at the left instead of spreading over the box.
        let px = px.min(iw * 1.7);
        Rows { n, rows, per_row, icon: Vec2::new(iw, ih), pitch: Vec2::new(px, py), group: px * law.group_gap }
    };
    let last = if first == 1 { 1 } else { 8 };
    (first..=last).map(fit).max_by(|a, b| a.icon.y.total_cmp(&b.icon.y).then(b.rows.cmp(&a.rows))).unwrap_or_else(|| fit(1))
}

impl Rows {
    /// Top left corner of icon `i`. Round 0 is the last one to be fired.
    pub fn at(&self, i: u32) -> Vec2 {
        let (row, col) = (i / self.per_row, i % self.per_row);
        Vec2::new(col as f32 * self.pitch.x + (col / 5) as f32 * self.group, row as f32 * self.pitch.y)
    }
    pub fn state(&self, i: u32, loaded: u32, law: &AmmoLaw) -> Round {
        if i >= loaded {
            Round::Spent
        } else if loaded < self.n && loaded as f32 <= (law.low * self.n as f32).max(1.0) {
            Round::Last
        } else {
            Round::Full
        }
    }
}

// ------------------------------------------------------------------ magazines

#[derive(Clone, Debug, PartialEq)]
pub enum Feed {
    /// Box magazines: rounds in each spare on the belt.
    Box(Vec<u32>),
    /// Revolver, pump, bolt gun, launcher, crossbow.
    Loose(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gun { pub cap: u32, pub loaded: u32, pub feed: Feed }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reload {
    No,
    /// The empty magazine falls to the floor, one leaves the belt.
    Fell,
    /// The part-full magazine went into the pouch of the new one.
    Kept,
    Loaded(u32),
}

impl Gun {
    /// From today's numbers (`reserve` is a pool): whole magazines, the rest in a last one.
    pub fn new(cap: u32, loaded: u32, reserve: u32, boxed: bool) -> Gun {
        let cap = cap.clamp(1, MAX_ROUNDS);
        let reserve = reserve.min(cap * 20);
        let mut v = vec![cap; (reserve / cap) as usize];
        v.extend(Some(reserve % cap).filter(|r| *r > 0));
        Gun { cap, loaded: loaded.min(cap), feed: if boxed { Feed::Box(v) } else { Feed::Loose(reserve) } }
    }
    pub fn spare_rounds(&self) -> u32 {
        match &self.feed {
            Feed::Box(v) => v.iter().sum(),
            Feed::Loose(n) => *n,
        }
    }
    pub fn total(&self) -> u32 {
        self.loaded + self.spare_rounds()
    }
    /// How many objects hang on the belt.
    pub fn spares(&self) -> u32 {
        match &self.feed {
            Feed::Box(v) => v.len() as u32,
            Feed::Loose(n) => n.div_ceil(self.cap.max(1)),
        }
    }
    pub fn reload(&mut self) -> Reload {
        if self.loaded >= self.cap {
            return Reload::No;
        }
        match &mut self.feed {
            Feed::Loose(n) => {
                let k = (self.cap - self.loaded).min(*n);
                (*n, self.loaded) = (*n - k, self.loaded + k);
                if k == 0 { Reload::No } else { Reload::Loaded(k) }
            }
            Feed::Box(v) => {
                // The fullest; never a worse one than the magazine already in the gun.
                let Some(i) = (0..v.len()).max_by_key(|i| v[*i]).filter(|i| v[*i] > self.loaded) else { return Reload::No };
                let old = std::mem::replace(&mut self.loaded, v[i]);
                if old == 0 {
                    v.remove(i);
                    return Reload::Fell;
                }
                v[i] = old;
                Reload::Kept
            }
        }
    }
    /// Rounds from a case or a dead man's gun, up to `max_spares` magazines. Returns what stays behind.
    pub fn take(&mut self, rounds: u32, max_spares: u32) -> u32 {
        let cap = self.cap;
        let mut left = rounds;
        match &mut self.feed {
            Feed::Loose(n) => {
                let k = left.min(cap.saturating_mul(max_spares).saturating_sub(*n));
                *n += k;
                left -= k;
            }
            Feed::Box(v) => {
                for m in v.iter_mut() {
                    let k = left.min(cap.saturating_sub(*m));
                    *m += k;
                    left -= k;
                }
                while left > 0 && cap > 0 && (v.len() as u32) < max_spares {
                    v.push(left.min(cap));
                    left -= left.min(cap);
                }
            }
        }
        left
    }
}

/// Places of the spares on the belt in the pelvis frame (x right, y up, z back): left side first, that is the hand that loads.
/// The right hip belongs to the holster, the back to the sling. Returns as many as fit without touching, at most `n`.
pub fn belt_slots(n: u32, mag_w_m: f32, law: &AmmoLaw) -> Vec<(Vec3, f32)> {
    let step = (safe(mag_w_m, 0.02, 0.16) + 0.008) / law.waist_m;
    let (first, last) = (law.first_deg.to_radians(), law.last_deg.to_radians());
    let fits = ((last - first) / step + 1e-3).floor() as u32 + 1;
    (0..n.min(fits)).map(|i| first + i as f32 * step).map(|a| (Vec3::new(-a.sin(), 0.0, -a.cos()) * law.waist_m, a)).collect()
}

// ------------------------------------------------------------------ the empty gun and the case

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dry {
    /// There is a spare: reload as today.
    Reload,
    /// Nothing left. The hammer clicks; the gun is still in the hands.
    Click,
    /// Second pull: the gun goes to the floor as a `GroundWeapon` with 0 rounds.
    Drop,
}

/// Trigger pulled on an empty chamber. `last_click` = seconds since the previous click on this gun, None = never.
pub fn dry_trigger(gun: &Gun, last_click: Option<f32>, law: &AmmoLaw) -> Dry {
    if gun.spare_rounds() > 0 {
        Dry::Reload
    } else if last_click.is_some_and(|t| (0.0..=law.drop_again_s).contains(&t)) {
        Dry::Drop
    } else {
        Dry::Click
    }
}

/// Hand and lid over a case, all 0..1 except `lid_deg`. Same picture backwards when `t` runs back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CasePose { pub reach: f32, pub latch: f32, pub lid_deg: f32, pub lift: f32, pub done: bool }

pub fn case_pose(t: f32, law: &AmmoLaw) -> CasePose {
    let x = safe(t, 0.0, 60.0) / law.open_s;
    let part = |a: f32, b: f32| {
        let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    };
    CasePose { reach: part(0.0, 0.25), latch: part(0.2, 0.4), lid_deg: law.lid_deg * part(0.35, 0.7), lift: part(0.65, 1.0), done: x >= 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{audit, sweep, Tunable};

    #[test]
    fn every_magazine_from_1_to_100_is_drawn_round_by_round() {
        assert!(audit(&AmmoLaw::default().list()).is_empty());
        sweep::<AmmoLaw>(|law, who| {
            for shape in &CARTRIDGES {
                for n in 1..=MAX_ROUNDS {
                    let (w, h) = (220.0, 44.0);
                    let r = row_layout(n, w, h, shape, law);
                    assert!(r.rows * r.per_row >= n && (n > law.one_row.round() as u32 || r.rows == 1), "{who} {n}: {r:?}");
                    let p: Vec<Vec2> = (0..n).map(|i| r.at(i)).collect();
                    for (i, a) in p.iter().enumerate() {
                        assert!(a.x + r.icon.x <= w + 0.01 && a.y + r.icon.y <= h + 0.01, "{who} {} {n}: icon {i} leaves the box", shape.id);
                        for b in &p[..i] {
                            let apart = (a.x - b.x).abs() > r.icon.x || (a.y - b.y).abs() > r.icon.y;
                            assert!(apart, "{who} {} {n}: two icons touch", shape.id);
                        }
                    }
                    assert_eq!((0..n).filter(|i| r.state(*i, n / 2, law) != Round::Spent).count() as u32, n / 2);
                }
            }
        });
    }

    #[test]
    fn rounds_are_never_made_or_lost() {
        for (cap, boxed) in [(15, true), (30, true), (6, false), (1, false), (100, true)] {
            let mut g = Gun::new(cap, cap, cap * 3, boxed);
            assert_eq!((g.total(), g.spares()), (cap * 4, 3));
            let (mut fired, mut taken, mut k) = (0, 0, 0u32);
            while g.total() > 0 && k < 5000 {
                k += 1;
                if g.loaded == 0 || k % 7 == 0 {
                    let (n, before) = (g.spares(), g.total());
                    let r = g.reload();
                    assert_eq!(g.total(), before, "{r:?}");
                    assert!(r != Reload::Fell || g.spares() + 1 == n, "one leaves the belt");
                    assert!(r != Reload::Kept || g.spares() == n);
                }
                if k == 40 {
                    taken = 50 - g.take(50, 4);
                    assert!(g.spares() <= 4);
                }
                if g.loaded > 0 {
                    g.loaded -= 1;
                    fired += 1;
                }
            }
            assert_eq!(fired, cap * 4 + taken, "cap {cap}: every round can be fired");
            assert_eq!(g.reload(), Reload::No);
            let law = AmmoLaw::default();
            assert_eq!((dry_trigger(&g, None, &law), dry_trigger(&g, Some(0.6), &law), dry_trigger(&g, Some(9.0), &law)), (Dry::Click, Dry::Drop, Dry::Click));
            assert_eq!(dry_trigger(&Gun::new(cap, 0, 1, boxed), Some(0.6), &law), Dry::Reload, "never throws a gun that can be loaded");
        }
    }

    #[test]
    fn a_reload_never_makes_it_worse() {
        let one = row_layout(1, 220.0, 44.0, &cartridge("gl40"), &AmmoLaw::default());
        assert_eq!((one.state(0, 1, &AmmoLaw::default()), one.state(0, 0, &AmmoLaw::default())), (Round::Full, Round::Spent));
        let five = row_layout(5, 220.0, 44.0, &cartridge("Nato762"), &AmmoLaw::default());
        assert!(five.at(4).x < 80.0, "five thin rounds stand together");
        let mut g = Gun { cap: 30, loaded: 20, feed: Feed::Box(vec![4, 11]) };
        assert_eq!((g.reload(), g.loaded), (Reload::No, 20));
        g.loaded = 7;
        assert_eq!((Gun { cap: 0, loaded: 0, feed: Feed::Loose(3) }.spares(), Gun::new(6, 0, 0, false).take(5, u32::MAX)), (3, 0));
        assert_eq!((g.reload(), g.loaded, &g.feed), (Reload::Kept, 11, &Feed::Box(vec![4, 7])));
    }

    #[test]
    fn pouches_do_not_touch_each_other_the_holster_or_the_sling() {
        sweep::<AmmoLaw>(|law, who| {
            for w in [0.025, 0.035, 0.07, 0.15, f32::NAN] {
                let s = belt_slots(6, w, law);
                assert!(!s.is_empty() && s.iter().all(|(p, a)| p.x < 0.0 && a.to_degrees() <= 150.1), "{who} {w}");
                for q in s.windows(2) {
                    assert!((q[1].1 - q[0].1) * law.waist_m >= if w.is_finite() { w } else { 0.02 }, "{who} {w}");
                }
            }
        });
        assert!(belt_slots(3, 0.07, &AmmoLaw::default()).len() == 3, "three rifle magazines fit");
    }

    #[test]
    fn the_case_opens_without_a_jump() {
        sweep::<AmmoLaw>(|law, who| {
            let mut a = case_pose(0.0, law);
            assert!(a.lid_deg == 0.0 && !a.done);
            for i in 1..=600 {
                let b = case_pose(law.open_s * i as f32 / 600.0, law);
                assert!(b.lid_deg >= a.lid_deg && b.lid_deg - a.lid_deg < 1.0 && b.lift >= a.lift, "{who} at {i}");
                assert!(b.lift == 0.0 || b.lid_deg > 0.5 * law.lid_deg, "{who}: the hand goes through the lid");
                a = b;
            }
            assert!(case_pose(law.open_s, law).done && !case_pose(f32::NAN, law).done, "{who}");
        });
    }
}
