//! One flash limiter for the whole page (CRITIC-16, gate 6.0). Everything that brightens the page asks first. Safe by
//! default: at most 3 general flashes in any second, impact frames 1 s apart, automatic fire is ONE flash and then a glow.
//! Lane LIGHT adds the muzzle-flash table here (gate 6.1).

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
}
