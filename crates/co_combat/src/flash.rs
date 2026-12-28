//! One flash limiter for the whole page (CRITIC-16, gate 6.0). Everything that brightens the page asks first. Safe by
//! default: at most 3 general flashes in any second, impact frames 1 s apart, automatic fire is ONE flash and then a glow.
//! Below it the muzzle-flash table (C1): one row per catalogue id, one multiplier set per weather, never a table of both.

/// A flash covering less of the screen than this is not a "general" flash (stars at the muzzle, sparks): always allowed.
pub const GENERAL_AREA: f32 = 0.20;
pub const MAX_PER_S: usize = 3;
pub const IMPACT_GAP_S: f32 = 1.0;
/// Shots closer than this belong to one burst; from the second on the room keeps this share of the peak.
pub const BURST_GAP_S: f32 = 0.35;
pub const BURST_HOLD: f32 = 0.75;
/// Strength left with "REDUCE FLASHES".
pub const REDUCED: f32 = 0.40;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlashKind {
    /// Full-page impact frame.
    Impact,
    /// Room light of a shot.
    Muzzle,
    /// Explosion, fireball.
    Blast,
    /// Flash grenade white-out.
    Grenade,
    Lightning,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FlashBudget {
    /// Setting "REDUCE FLASHES".
    pub reduce: bool,
    /// Times of the last general flashes, newest first.
    last: [Option<f32>; MAX_PER_S],
    last_impact: Option<f32>,
    last_muzzle: Option<f32>,
    pub granted: u32,
    pub refused: u32,
}

impl FlashBudget {
    /// May a flash of `kind`, over `area` (0..1 of the screen), start at `now` (seconds, real time)? Returns the allowed
    /// strength 0..1; 0 = do not draw it. Ask once per flash, when it starts.
    pub fn ask(&mut self, kind: FlashKind, area: f32, now: f32) -> f32 {
        let scale = if self.reduce { REDUCED } else { 1.0 };
        if area < GENERAL_AREA {
            return scale;
        }
        if kind == FlashKind::Muzzle {
            let burst = self.last_muzzle.is_some_and(|t| now - t < BURST_GAP_S);
            if burst {
                self.last_muzzle = Some(now);
                return BURST_HOLD * scale;
            }
        }
        let full = self.last[MAX_PER_S - 1].is_some_and(|t| now - t < 1.0);
        let impact = kind == FlashKind::Impact && (self.reduce || self.last_impact.is_some_and(|t| now - t < IMPACT_GAP_S));
        if full || impact {
            self.refused += 1;
            return 0.0;
        }
        self.last.rotate_right(1);
        self.last[0] = Some(now);
        match kind {
            FlashKind::Impact => self.last_impact = Some(now),
            FlashKind::Muzzle => self.last_muzzle = Some(now),
            _ => {}
        }
        self.granted += 1;
        scale
    }
}

// ------------------------------------------------------------------ C1: the flash as a printed sign

/// Outline of the star. MIL owns the shapes, LIGHT the colours and the light.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlashShape {
    /// Suppressed or no powder: no star, no light.
    None,
    /// Short points, pistols.
    Points,
    /// Round with fat points, slow heavy pistol rounds.
    Round,
    /// Star plus two thin jets at the cylinder gap, across the bore.
    GapJets,
    /// Three outlines in turn, never the same twice.
    Flicker,
    /// Wide ragged star, kicked 20 degrees up-right by the slant muzzle.
    Kicked,
    /// Thin petals of a slotted flash hider.
    Birdcage,
    /// Powder burning outside a short barrel.
    Ball,
    /// Four petals in a cross.
    Cross,
    /// Long and narrow along the bore.
    Spear,
    /// Forward cone and sparks.
    Cone,
    /// Sideways T of a muzzle brake.
    Brake,
    /// Dull disc and thick smoke.
    Disc,
}

/// One weapon's flash. Sizes in metres, colour sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlashSpec {
    pub id: &'static str,
    pub shape: FlashShape,
    /// Widest drawn extent of the star.
    pub star_m: f32,
    pub petals: u8,
    pub hue: [f32; 3],
    /// Rendered frames the star stays, at least 2 whatever the frame rate.
    pub frames: u8,
    pub light_ms: f32,
    pub light_lm: f32,
    pub range_m: f32,
    /// Chance of one frame at 1.8 x size (ask `FlashBudget` first).
    pub fireball_p: f32,
    /// Smoke puff size, 1 = pistol.
    pub smoke: f32,
}

macro_rules! row {
    ($id:literal $shape:ident $star:literal $petals:literal [$r:literal $g:literal $b:literal] $fr:literal $ms:literal $klm:literal $range:literal $p:literal $smoke:literal) => {
        FlashSpec { id: $id, shape: FlashShape::$shape, star_m: $star, petals: $petals, hue: [$r, $g, $b], frames: $fr, light_ms: $ms, light_lm: $klm * 1000.0, range_m: $range, fireball_p: $p, smoke: $smoke }
    };
}

/// Colours stay at least 18 degrees of hue away from every level's enemy rim (test in `render.rs`).
pub const FLASHES: [FlashSpec; 21] = [
    row!("p22s" None 0.09 0 [1.0 0.94 0.82] 2 0.0 0.0 0.0 0.0 0.5),
    row!("p765" Points 0.22 4 [1.0 0.90 0.50] 2 45.0 55.0 5.0 0.02 0.8),
    row!("p9" Points 0.26 5 [1.0 0.88 0.40] 2 45.0 65.0 5.0 0.04 1.0),
    row!("p45" Round 0.30 5 [1.0 0.76 0.34] 2 50.0 70.0 5.0 0.03 1.2),
    row!("r357" GapJets 0.40 6 [1.0 0.94 0.66] 3 60.0 100.0 6.0 0.15 1.5),
    row!("r357s" GapJets 0.52 5 [1.0 0.94 0.66] 3 60.0 120.0 6.0 0.35 1.6),
    row!("smg9s" Flicker 0.28 5 [1.0 0.86 0.36] 2 40.0 70.0 5.0 0.05 0.8),
    row!("smg9c" Flicker 0.28 5 [1.0 0.86 0.36] 2 40.0 70.0 5.0 0.05 0.8),
    row!("smg45" Flicker 0.34 4 [1.0 0.78 0.32] 2 40.0 80.0 5.0 0.04 1.0),
    row!("ar762" Kicked 0.48 7 [1.0 0.78 0.26] 2 50.0 120.0 7.0 0.18 1.3),
    row!("ar556" Birdcage 0.32 6 [0.99 0.96 0.62] 2 40.0 80.0 6.0 0.05 0.8),
    row!("cb556" Ball 0.58 6 [1.0 0.84 0.38] 3 50.0 140.0 7.0 0.15 1.0),
    row!("br762" Cross 0.50 4 [1.0 0.90 0.52] 3 60.0 140.0 7.0 0.08 1.4),
    row!("sn762" Spear 0.55 2 [1.0 0.90 0.52] 3 60.0 140.0 7.0 0.05 1.4),
    row!("sg12p" Cone 0.60 8 [1.0 0.80 0.30] 3 70.0 160.0 8.0 0.12 2.2),
    row!("sg12d" Cone 0.85 10 [1.0 0.80 0.30] 3 70.0 180.0 8.0 0.45 3.0),
    row!("sn338" Brake 0.85 2 [1.0 0.95 0.72] 3 70.0 180.0 9.0 0.10 1.8),
    row!("am50" Brake 1.20 2 [1.0 0.92 0.58] 4 90.0 260.0 11.0 0.25 2.6),
    row!("gl40" Disc 0.25 0 [1.0 0.80 0.46] 2 40.0 40.0 4.0 0.0 3.0),
    row!("dart" None 0.0 0 [1.0 1.0 1.0] 0 0.0 0.0 0.0 0.0 0.3),
    row!("xbow" None 0.0 0 [1.0 1.0 1.0] 0 0.0 0.0 0.0 0.0 0.0),
];

/// The row of a catalogue id. Unknown weapons flash like a 9 mm pistol.
pub fn flash_of(id: &str) -> &'static FlashSpec {
    FLASHES.iter().find(|f| f.id == id).unwrap_or(&FLASHES[2])
}

/// What the air does to every flash.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlashAir {
    pub star: f32,
    pub range: f32,
    /// Hue the star leans to, and how far 0..1.
    pub lean: ([f32; 3], f32),
    /// Share of blue mixed into the spill only (snow answers a warm flash cooler).
    pub cool_spill: f32,
    pub smoke_life: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Air {
    Dry,
    Rain,
    Fog,
    Snow,
}

impl FlashAir {
    pub fn of(air: Air, temp_c: f32) -> Self {
        const CREAM: [f32; 3] = [1.0, 0.98, 0.90];
        const LEMON: [f32; 3] = [1.0, 0.97, 0.66];
        let dry = FlashAir { star: 1.0, range: 1.0, lean: (CREAM, 0.0), cool_spill: 0.0, smoke_life: 1.0 };
        match air {
            Air::Rain => FlashAir { star: 0.85, lean: (CREAM, 0.10), smoke_life: 0.6, ..dry },
            Air::Fog => FlashAir { star: 0.8, range: 1.3, lean: (LEMON, 0.35), smoke_life: 1.4, ..dry },
            Air::Snow => FlashAir { range: 1.35, cool_spill: 0.15, smoke_life: 1.8, ..dry },
            Air::Dry if temp_c <= 0.0 => FlashAir { smoke_life: 1.8, ..dry },
            Air::Dry if temp_c >= 28.0 => FlashAir { star: 0.9, range: 0.9, smoke_life: 0.7, ..dry },
            Air::Dry => dry,
        }
    }

    /// (star colour, spill colour) of a weapon in this air, sRGB.
    pub fn colours(&self, f: &FlashSpec) -> ([f32; 3], [f32; 3]) {
        let mix = |a: [f32; 3], b: [f32; 3], k: f32| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
        let star = mix(f.hue, self.lean.0, self.lean.1);
        (star, mix(star, [0.75, 0.88, 1.0], self.cool_spill))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_more_than_three_general_flashes_in_any_second() {
        let kinds = [FlashKind::Impact, FlashKind::Blast, FlashKind::Grenade, FlashKind::Lightning, FlashKind::Muzzle];
        let mut b = FlashBudget::default();
        let mut starts: Vec<f32> = vec![];
        for i in 0..3000 {
            let now = i as f32 * 0.013;
            let before = b.granted;
            b.ask(kinds[(i * 7) % 5], 1.0, now);
            if b.granted > before {
                starts.push(now);
            }
        }
        assert!(starts.len() > 60);
        assert!(starts.windows(4).all(|w| w[3] - w[0] >= 1.0 - 1e-4), "4 flashes inside one second");
    }

    #[test]
    fn impacts_are_one_second_apart_and_a_burst_is_one_flash() {
        let mut b = FlashBudget::default();
        assert_eq!((b.ask(FlashKind::Impact, 1.0, 0.0), b.ask(FlashKind::Impact, 1.0, 0.4), b.ask(FlashKind::Impact, 1.0, 1.01)), (1.0, 0.0, 1.0));
        let mut b = FlashBudget::default();
        let s: Vec<f32> = (0..20).map(|i| b.ask(FlashKind::Muzzle, 0.6, 5.0 + i as f32 * 0.09)).collect();
        assert!(s[0] == 1.0 && s[1..].iter().all(|v| *v == BURST_HOLD) && b.granted == 1);
        assert_eq!(b.ask(FlashKind::Muzzle, 0.05, 7.0), 1.0);
    }

    #[test]
    fn reduced_mode_has_no_impact_frames() {
        let mut b = FlashBudget { reduce: true, ..Default::default() };
        assert_eq!((b.ask(FlashKind::Impact, 1.0, 0.0), b.ask(FlashKind::Blast, 1.0, 0.1)), (0.0, REDUCED));
    }

    #[test]
    fn every_catalogue_weapon_has_its_own_row() {
        for w in crate::catalogue().into_iter().filter(|w| w.throwable.is_none()) {
            assert!(FLASHES.iter().any(|f| f.id == w.id), "{} has no flash", w.id);
        }
        for f in &FLASHES {
            assert!(f.shape == FlashShape::None || f.frames >= 2 && f.light_lm > 0.0 && f.star_m > 0.1, "{}", f.id);
        }
        assert_eq!(flash_of("no such gun").id, "p9");
    }

    /// No two families look alike: same shape, size within 10 % and nearly the same colour (the two 9 mm SMGs are one family).
    #[test]
    fn families_are_told_apart() {
        for (i, a) in FLASHES.iter().enumerate() {
            for b in &FLASHES[i + 1..] {
                let hue = (0..3).map(|k| (a.hue[k] - b.hue[k]).abs()).fold(0.0, f32::max);
                let same = a.shape == b.shape && (a.star_m / b.star_m.max(0.01) - 1.0).abs() < 0.10 && hue < 0.05;
                assert!(!same || (a.id, b.id) == ("smg9s", "smg9c"), "{} = {}", a.id, b.id);
            }
        }
    }

    #[test]
    fn weather_bends_size_and_hue_but_keeps_the_weapon() {
        let (ar, sg) = (flash_of("ar556"), flash_of("sg12p"));
        for air in [Air::Dry, Air::Rain, Air::Fog, Air::Snow] {
            let a = FlashAir::of(air, 5.0);
            let d: f32 = (0..3).map(|i| (a.colours(ar).0[i] - a.colours(sg).0[i]).abs()).sum();
            assert!(d > 0.2, "{air:?} washes the weapons together: {d}");
            assert!((0.8..=1.0).contains(&a.star) && (0.9..=1.35).contains(&a.range));
        }
        assert!(FlashAir::of(Air::Snow, -5.0).colours(ar).1[2] > ar.hue[2], "snow answers cooler");
    }
}
