//! Wave 6, D3: the rank of every guard, one letter per bot in the order of the level's `k.bot` calls.
//! `R` Recruit (0 arm blocks), `G` Regular (1), `V` Veteran (2; the contract enum still calls it `Rank::Elite`),
//! `-` civilian: stored as Recruit so that nobody draws a block on him.
//!
//! Shares follow STEALTH-replies section C `RANK_MIX`: M1-M3 60/30/10, M4-M7 35/45/20, M8-M11 15/50/35. Snipers and
//! officers are never Recruits, and whoever smokes in an H1 scene is never a Veteran (MIL on WORLD H1).
use crate::def::{EntranceDef, LevelDef};
use co_core::Rank;

/// M0 stays all Regular on purpose: old scenarios and the frame-time tour run there. Its ranks live on the bench.
const RANKS: [(u32, &str); 12] = [
    (0, "GGGGG"),
    (1, "RRGGVGRRRR"),
    (2, "RRRGRGVGR-"),
    (3, "GRRRRGGVR-RR"),
    (4, "RRGGVGGVGGRR"),
    (5, "GGRGVRRVRGG"),
    (6, "RRVGGGGRVGRG"),
    (7, "RRGGGVGGRRGV"),
    (8, "RRGGGGGVV-VV"),
    (9, "R-GR-GGGVVVG"),
    (10, "VGVGGVGRG-R"),
    (11, "RGGGVGVVGVR"),
];

/// Wanted shares (Recruit, Regular, Veteran) in percent for a mission.
pub fn mix(mission_id: u32) -> [f32; 3] {
    match mission_id {
        1..=3 => [60.0, 30.0, 10.0],
        4..=7 => [35.0, 45.0, 20.0],
        _ => [15.0, 50.0, 35.0],
    }
}

fn parse(c: char) -> Rank {
    match c {
        'V' => Rank::Elite,
        'G' => Rank::Regular,
        _ => Rank::Recruit,
    }
}

/// Writes the table into `l.bots`. Bots beyond the table (the M0 bench) keep the rank they were built with.
pub fn apply(l: &mut LevelDef) {
    let Some((_, row)) = RANKS.iter().find(|r| r.0 == l.mission_id) else { return };
    for (b, c) in l.bots.iter_mut().zip(row.chars()) {
        b.rank = parse(c);
    }
}

/// Ranks of the men who come through an entrance, one per `EntranceDef::roles`. The first man leads. A heavy is
/// always a Veteran. Early squads are half recruits, late squads are led by a Veteran.
pub fn squad(mission_id: u32, e: &EntranceDef) -> Vec<Rank> {
    e.roles
        .iter()
        .enumerate()
        .map(|(i, role)| match (role.as_str(), mission_id, i) {
            ("heavy", _, _) => Rank::Elite,
            (_, 8.., 0) => Rank::Elite,
            (_, 0..=7, 1) => Rank::Recruit,
            _ => Rank::Regular,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps::level;

    #[test]
    fn every_bot_has_a_rank_and_the_mix_is_kept() {
        for (id, row) in RANKS {
            let l = level(id).unwrap();
            assert_eq!(row.len(), l.bots.len(), "M{id}: one letter per bot");
            for (b, c) in l.bots.iter().zip(row.chars()) {
                assert_eq!(c == '-', b.role == "civilian", "M{id} {} {:?}", b.role, b.pos);
                assert_eq!(b.rank, parse(c));
                if matches!(b.role.as_str(), "officer" | "sniper") {
                    assert_ne!(b.rank, Rank::Recruit, "M{id} {}", b.role);
                }
            }
            if id == 0 {
                continue;
            }
            let n = row.chars().filter(|c| *c != '-').count() as f32;
            let got = ['R', 'G', 'V'].map(|x| row.chars().filter(|c| *c == x).count() as f32);
            for (g, want) in got.iter().zip(mix(id)) {
                assert!((g - want / 100.0 * n).abs() <= 1.0, "M{id}: {got:?} of {n}, want {:?} %", mix(id));
            }
            println!("M{id:>2} armed {n:>2} R/G/V {got:?}");
        }
    }

    #[test]
    fn squads_have_one_rank_per_man() {
        for id in 1..=11u32 {
            for e in crate::missions::entrances_for(&level(id).unwrap()) {
                let r = squad(id, &e);
                assert_eq!(r.len(), e.roles.len());
                println!("M{id} entrance {} {:?} {r:?}", e.id, e.roles);
            }
        }
    }
}
