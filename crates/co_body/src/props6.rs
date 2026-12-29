//! Wave 6, lane GEAR, pure data: rank blocks on the upper arm (row D3), later knives, dart gun, syringe, hats.
//!
//! Rank blocks (CRITIC-12, MIL-11): 0, 1 or 2 bands round BOTH upper arms in every mission = Recruit, Regular, Veteran.
//! Number and place never change; colour and make follow the mission. Every arm block is invented design (only M5's shoulder
//! cords are documented), the codex must say so.
use crate::wardrobe::{Camo, Sleeves};
use crate::{OutfitHint, Proportions};
use co_core::Rank;

pub mod dart;
pub mod hat;
pub mod knife;
pub mod small;

/// The cloth surface of an upper arm, shoulder joint (t = 0) to elbow joint (t = 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmMount {
    /// Drawn radius at the shoulder end and the elbow end, metres.
    pub r0: f32,
    pub r1: f32,
    /// A thicker sleeve down to `sleeve_t` (short sleeves), as a radius factor.
    pub sleeve_k: f32,
    pub sleeve_t: f32,
}

impl ArmMount {
    pub fn radius(&self, t: f32) -> f32 {
        (self.r0 + (self.r1 - self.r0) * t) * if t < self.sleeve_t { self.sleeve_k } else { 1.0 }
    }
}

/// Cloth radius from BODY's table (`bodies::sleeve_radius`), plus today's painted stripes and short sleeves.
pub fn arm_mount(p: &Proportions, o: &OutfitHint) -> ArmMount {
    let k = if o.camo == Camo::TigerStripe && o.sleeves != Sleeves::Bare { 1.07 } else { 1.0 };
    let short = o.sleeves == Sleeves::Short;
    let r = |t| crate::bodies::sleeve_radius(p, t) * k;
    ArmMount { r0: r(0.0), r1: r(1.0), sleeve_k: if short { 1.1 } else { 1.0 }, sleeve_t: if short { 0.5 } else { 0.0 } }
}

/// (t0, t1) of each block, shoulder to elbow. One block sits where the upper one of two does, so if two ever melt together
/// far away they still read as a LONG mark against a short one.
pub const RANK_BLOCKS: [(f32, f32); 2] = [(0.18, 0.42), (0.68, 0.92)];
/// How far a block stands off the cloth, metres.
pub const RANK_PROUD: f32 = 0.010;

pub fn rank_count(r: Rank) -> usize {
    match r {
        Rank::Recruit => 0,
        Rank::Regular => 1,
        Rank::Elite => 2,
    }
}

/// One mission's block: what it is (codex, tests) and two paints. They are PRINTED colours (unlit material): at 15 m a figure
/// prints far darker than its cloth, in ink by day and as a black mass at night, so a shaded band is lost in it (seen).
/// `pale` = light, for dark and middling cloth. `hot` = saturated, for white cloth, which prints white under a lamp, grey at
/// dusk and black in the moonlight: only a hue survives all three.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RankStyle {
    pub what: &'static str,
    pub pale: [f32; 3],
    pub hot: [f32; 3],
}

pub fn rank_style(mission: u32) -> RankStyle {
    const BONE: [f32; 3] = [0.98, 0.95, 0.84];
    const YELLOW: [f32; 3] = [1.0, 0.84, 0.18];
    const ORANGE: [f32; 3] = [1.0, 0.50, 0.04];
    let s = |what, pale, hot| RankStyle { what, pale, hot };
    match mission {
        // In the desert sun this sleeve prints nearly white (seen): bone was lost on it.
        0 => s("orange cloth stripe", ORANGE, ORANGE),
        1 => s("grey armband", [0.92, 0.93, 0.95], ORANGE),
        2 => s("silk steward's ribbon", [0.94, 0.97, 0.94], [0.95, 0.10, 0.14]),
        3 => s("painted band", YELLOW, ORANGE),
        4 => s("sailor's sleeve stripe", [0.96, 0.97, 1.0], [1.0, 0.66, 0.08]),
        5 => s("sleeve stripe", BONE, ORANGE),
        6 => s("mourning band, bone on dark cloth", BONE, ORANGE),
        7 => s("cloth stripe", YELLOW, ORANGE),
        8 => s("strip of coloured tape", YELLOW, ORANGE),
        9 => s("mourning band, bone on dark cloth", BONE, ORANGE),
        10 => s("hook-and-loop patch", BONE, ORANGE),
        11 => s("taped band", [1.0, 0.60, 0.10], ORANGE),
        _ => s("arm band", BONE, ORANGE),
    }
}

pub fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Paint of the blocks on an upper arm of colour `arm`.
pub fn rank_rgb(mission: u32, arm: [f32; 3]) -> [f32; 3] {
    let s = rank_style(mission);
    if luma(arm) > 0.60 { s.hot } else { s.pale }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wardrobe::bot_outfit;
    use crate::{Archetype, BodyDims, Sex};

    const ARMED: [Archetype; 4] = [Archetype::Guard, Archetype::Heavy, Archetype::Officer, Archetype::Sniper];

    /// Pixels per metre at 15 m on a 1080-line page through the hip lens (vertical 52 deg).
    fn px_per_m() -> f32 {
        1080.0 / (2.0 * 15.0 * 26f32.to_radians().tan())
    }

    #[test]
    fn blocks_and_the_gap_have_pixels_at_15_m_on_every_body() {
        assert_eq!([Rank::Recruit, Rank::Regular, Rank::Elite].map(rank_count), [0, 1, 2]);
        let (mut h_min, mut gap_min, mut w_min) = (f32::MAX, f32::MAX, f32::MAX);
        for a in ARMED {
            for sex in [Sex::Male, Sex::Female] {
                let p = a.proportions(sex);
                let l = BodyDims::from(&p).upper_arm;
                let m = arm_mount(&p, &bot_outfit(3, 1963, a, sex, 0));
                for (t0, t1) in RANK_BLOCKS {
                    h_min = h_min.min((t1 - t0) * l * px_per_m());
                    w_min = w_min.min(2.0 * m.radius(t1) * px_per_m());
                }
                gap_min = gap_min.min((RANK_BLOCKS[1].0 - RANK_BLOCKS[0].1) * l * px_per_m());
            }
        }
        // BODY's three soldiers, women's scale included.
        for i in 0..crate::bodies::shapes().len() {
            let p = crate::bodies::props_of(i);
            let l = BodyDims::from(&p).upper_arm;
            for (t0, t1) in RANK_BLOCKS {
                h_min = h_min.min((t1 - t0) * l * px_per_m());
                w_min = w_min.min(2.0 * (crate::bodies::sleeve_radius(&p, t1) + RANK_PROUD) * px_per_m());
            }
            gap_min = gap_min.min((RANK_BLOCKS[1].0 - RANK_BLOCKS[0].1) * l * px_per_m());
        }
        println!("at 15 m, 1080 lines: block {h_min:.1} px high, {w_min:.1} wide, gap {gap_min:.1}");
        assert!(h_min >= 4.0 && w_min >= 6.0 && gap_min >= 2.5, "{h_min} {w_min} {gap_min}");
    }

    #[test]
    fn every_mission_paints_a_block_that_differs_from_its_sleeve() {
        let dist = |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt();
        for m in 0..=11u32 {
            for a in ARMED {
                for seed in 0..6 {
                    let o = bot_outfit(m, 0, a, Sex::Male, seed);
                    let c = rank_rgb(m, o.jacket_rgb);
                    assert!(dist(c, o.jacket_rgb) >= 0.6, "M{m} {a:?} seed {seed}: {:.2} from the cloth", dist(c, o.jacket_rgb));
                    // And from the dark mass every figure becomes at night or in the shade.
                    assert!(dist(c, [0.12; 3]) >= 0.8, "M{m} {a:?} against the dark");
                }
            }
        }
    }

    #[test]
    fn a_block_stands_proud_of_every_sleeve() {
        let p = Proportions::default();
        for sl in [Sleeves::Long, Sleeves::Rolled, Sleeves::Short, Sleeves::Bare] {
            let mut o = bot_outfit(7, 1985, Archetype::Guard, Sex::Male, 0);
            o.sleeves = sl;
            let m = arm_mount(&p, &o);
            assert!((0.03..0.10).contains(&m.radius(0.3)) && m.radius(0.3) >= m.radius(0.9), "{sl:?} {m:?}");
        }
    }
}
