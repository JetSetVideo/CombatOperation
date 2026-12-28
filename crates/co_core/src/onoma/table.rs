//! The word lists (LETTER-10 to -13). Every entry is a skeleton: `BL(A)M`. Eras: 0 ligne claire, 1 pulp, 2 manga, 3 noir.
//! The owner's own words stand in every era; every second time the local spelling is used. A cue without an entry keeps
//! today's word (`split_plain`).
use super::{CueId, Family, Surface};

/// The words the owner asked for, with the cue that writes each.
pub const OWNER: [(&str, CueId, Surface); 12] = [
    ("shhh", CueId::Hush, Surface::Stone),
    ("crash", CueId::Crash, Surface::Stone),
    ("shrack", CueId::Tear, Surface::Metal),
    ("tsss", CueId::Hiss, Surface::Stone),
    ("tink", CueId::Casing, Surface::Stone),
    ("ting", CueId::Metal, Surface::Metal),
    ("bong", CueId::Drum, Surface::Metal),
    ("blam", CueId::Shot, Surface::Stone),
    ("boom", CueId::Blast, Surface::Stone),
    ("gloo", CueId::Liquid, Surface::Water),
    ("bloop", CueId::Bubble, Surface::Water),
    ("wooo", CueId::Wind, Surface::Stone),
];

/// [canon, ligne claire, manga]; the local spelling of pulp and noir is the canon.
type Row = [&'static str; 3];

fn row(cue: CueId) -> Option<Row> {
    Some(match cue {
        CueId::Hush => ["SH(H)", "CH(U)T", "SH(I)"],
        CueId::Crash => ["CR(A)SH", "CR(A)C", "GASH(A)N"],
        CueId::Tear => ["SHR(A)CK", "CR(A)AC", "BAR(I)"],
        CueId::Hiss => ["TS(S)", "PS(S)", "J(U)"],
        CueId::Metal => ["T(I)NG", "D(I)NG", "K(I)N"],
        CueId::Drum => ["B(O)NG", "D(O)NG", "G(O)N"],
        CueId::Shot => ["BL(A)M", "P(A)N", "BAKY(U)N"],
        CueId::Blast => ["B(OO)M", "B(OU)M", "DOK(A)N"],
        CueId::Liquid => ["GL(OO)", "GL(OU)", "GOB(O)"],
        CueId::Bubble => ["BL(OO)P", "BL(OU)P", "POK(O)"],
        CueId::Wind => ["W(OO)", "(OU)H", "HY(U)"],
        CueId::Knife => ["SH(I)NK", "TCH(I)NG", "SHAK(I)N"],
        CueId::Rope => ["TW(A)NG", "DZ(OI)NG", "BACH(I)N"],
        CueId::SoftShot => ["PF(F)T", "PF(U)T", "PUSH(U)"],
        CueId::Flame => ["FW(OO)SH", "VL(OU)F", "GO(O)"],
        CueId::Fall => ["FL(U)MP", "P(OU)F", "DOS(A)"],
        CueId::Growl => ["GR(R)", "GR(R)", "GUR(U)"],
        CueId::Bark => ["W(OO)F", "OU(A)F", "W(A)N"],
        CueId::Bite => ["CH(O)MP", "GN(A)C", "GAB(U)"],
        CueId::Machine => ["BZ(Z)", "BZ(Z)", "J(I)"],
        CueId::Drip => ["PL(I)P", "PL(O)C", "POT(A)"],
        CueId::Asleep => ["Z(Z)", "R(O)N", "GU(U)"],
        CueId::Tick => ["TIC", "TIC", "KACHI"],
        _ => return None,
    })
}

/// Skeleton of a cue, or None when today's word is the word.
pub fn canon(cue: CueId, era: usize, seed: u32) -> Option<&'static str> {
    if cue == CueId::Casing {
        return Some(casing_word(Surface::Stone, 0));
    }
    let r = row(cue)?;
    let local = seed % 2 == 1;
    Some(match era {
        0 if local => r[1],
        2 if local => r[2],
        _ => r[0],
    })
}

/// The two voices of the clock.
pub fn tick_word(era: usize, second: bool) -> &'static str {
    match (era, second) {
        (0, true) => "TAC",
        (2, false) => "KACHI",
        (2, true) => "KOCHI",
        (_, false) => "TIC",
        (_, true) => "TOC",
    }
}

/// A step on this ground (LETTER-12), left and right foot apart, and how it stretches.
pub fn step_word(s: Surface, era: usize, right: bool, seed: u32) -> (&'static str, Family) {
    use Family::{Hiss as H, Percussion as P, Ring as R};
    use Surface::*;
    let local = seed % 2 == 1;
    let (canon, fr, jp, f): ([&str; 2], [&str; 2], [&str; 2], Family) = match s {
        PackedSnow => (["K(R)UTCH", "K(R)ATCH"], ["SC(R)ONTCH", "SC(R)ANTCH"], ["GY(U)", "GY(U)"], H),
        FreshSnow => (["F(F)MP", "F(F)MP"], ["P(OU)F", "P(OU)F"], ["ZUB(O)", "ZUB(O)"], H),
        Ice => (["SK(R)IK", "SK(R)AK"], ["CR(I)C", "CR(A)C"], ["TSUR(U)", "TSUR(U)"], H),
        Stone => (["TAP", "TOP"], ["TAP", "TOP"], ["KATSU", "KOTSU"], P),
        Wood => (["TOK", "TUK"], ["TOC", "TOC"], ["GISH(I)", "GISH(I)"], P),
        Metal => (["T(A)NG", "T(O)NG"], ["T(I)NG", "T(A)NG"], ["K(A)N", "K(O)N"], R),
        Gravel => (["K(R)SH", "K(R)SH"], ["C(R)IS", "C(R)IS"], ["JAR(I)", "JAR(I)"], H),
        Sand => (["F(S)H", "F(S)H"], ["F(S)", "F(S)"], ["Z(A)", "Z(A)"], H),
        Mud => (["SKW(E)LCH", "SKW(E)LCH"], ["FL(O)TCH", "FL(O)TCH"], ["GUCH(A)", "GUCH(A)"], P),
        Grass => (["SW(S)H", "SW(S)H"], ["F(R)T", "F(R)T"], ["KAS(A)", "KAS(A)"], H),
        Leaves => (["K(R)SH", "K(R)ASH"], ["F(R)T", "C(R)IC"], ["KAS(A)", "KAS(A)"], H),
        Carpet => (["PF", "PF"], ["PF", "PF"], ["PF", "PF"], P),
        Water => (["SPL(A)T", "SL(O)SH"], ["FL(A)C", "FL(O)C"], ["PASH(A)", "PASH(A)"], P),
        Glass => (["K(R)NCH", "K(R)NCH"], ["C(R)IC", "C(R)IC"], ["JAR(I)", "JAR(I)"], H),
    };
    let set = match era {
        0 if local => fr,
        2 if local => jp,
        _ => canon,
    };
    (set[right as usize], f)
}

/// Brass on this floor, contact 0, 1, 2 (LETTER-13). Wood says O, hard floors say I.
pub fn casing_word(s: Surface, contact: u32) -> &'static str {
    use Surface::*;
    let w: [&str; 3] = match s {
        Wood => ["T(O)K", "TOK", "TK"],
        Stone => ["T(I)NK", "TINK", "TK"],
        Glass | Ice => ["T(I)NG", "TING", "TI"],
        Metal => ["TL(I)NG", "TLING", "LING"],
        Water => ["PL(I)P", "", ""],
        PackedSnow | FreshSnow => ["PF", "TS(S)", ""],
        _ => ["PF", "", ""],
    };
    w.get(contact as usize).copied().unwrap_or("")
}

/// Syllables of automatic fire: one word that gains one per round.
pub fn burst_syllables(era: usize) -> [&'static str; 2] {
    match era {
        0 => ["RA", "TA"],
        2 => ["DO", "RU"],
        _ => ["TA", "KA"],
    }
}

/// What the challenge sounds like (MIL-17 as amended by LETTER): one line per mission. M8 calls on the radio first.
pub fn challenge(mission: u32) -> &'static str {
    match mission {
        1 => "H(A)LT! WER DA?",
        2 => "H\u{c9}, V(OU)S !",
        3 => "H(A)LT! IDENTIFY!",
        4 => "CHI VA L(\u{c0})?",
        5 => "H(A)LT! STEHENBLEIBEN!",
        6 => "H\u{c9}, T(OI) !",
        7 => "\u{a1}(A)LTO! \u{bf}QUI\u{c9}N VIVE?",
        9 => "B\u{12a}N G(O)?!",
        10 => "H(A)NDS!",
        11 => "ST(O)P! IDENTIFY!",
        _ => "H(A)LT!",
    }
}

#[cfg(test)]
mod tests {
    use super::super::{profile, split, stretch, Lettering, GROWN_MAX};
    use super::*;

    #[test]
    fn the_owners_words_exist_in_every_era_and_their_vowels_extend() {
        for (want, cue, surface) in OWNER {
            for era in 0..4 {
                let sk = if cue == CueId::Casing { casing_word(surface, 0) } else { canon(cue, era, 0).unwrap() };
                let f = cue.sound().family;
                let at = |d: f32| Lettering::of(sk, f, d).text().to_lowercase();
                let squeeze = |s: &str| {
                    let mut v: Vec<char> = s.chars().collect();
                    v.dedup();
                    v.into_iter().collect::<String>()
                };
                assert_eq!(squeeze(&at(0.05)), squeeze(want), "era {era}");
                let (short, long) = (at(0.05), at(4.0));
                assert!(long.len() > short.len() && long.len() <= GROWN_MAX, "{short} -> {long}");
                // only the bracket grew
                let (a, _, t) = split(sk);
                assert!(long.starts_with(&a.to_lowercase()) && long.ends_with(&t.to_lowercase()));
            }
        }
    }

    #[test]
    fn a_blast_is_read_letter_by_letter_and_leaves_fast() {
        let w = Lettering::of(canon(CueId::Blast, 1, 0).unwrap(), Family::Blast, 0.98);
        let (a, b, c) = (w.count(0.03), w.count(0.2), w.count(0.6));
        assert!((1..=2).contains(&a) && b >= 4 && c == w.len, "{a} {b} {c} of {}", w.len);
        assert!(profile(Family::Blast, 0, w.len) > profile(Family::Blast, w.len - 1, w.len));
        for (_, cue, _) in OWNER {
            for d in [0.0, 0.2, 1.0, 4.0] {
                let w = Lettering::of(canon(cue, 1, 0).unwrap(), cue.sound().family, d);
                assert!((w.end_s() - w.leave_at) / w.end_s() <= 0.2501, "{cue:?} {d}");
                assert_eq!(w.count(w.end_s() + 0.01), 0);
            }
        }
    }

    #[test]
    fn a_held_sound_gains_letters_while_it_lasts() {
        let mut w = Lettering::new(split("W(OO)"), Family::Wind, 0.0, true);
        let mut seen = vec![w.len];
        for k in 1..=120 {
            w.sustain(Family::Wind, k as f32 / 30.0);
            seen.push(w.len);
        }
        assert!(seen.windows(2).all(|p| p[1] >= p[0] && p[1] <= p[0] + 1) && w.len >= 9, "{seen:?}");
        assert!(!w.dead(99.0));
        w.close(4.0, false);
        assert!(w.dead(5.5) && !w.dead(4.2));
        // A bomb that is defused breaks off.
        let mut t = Lettering::new(("T", "I", "C"), Family::Percussion, 0.0, true);
        t.close(0.2, true);
        assert_eq!(t.text(), "TI-");
    }

    #[test]
    fn thirty_rounds_are_one_word_of_twelve_letters() {
        let syl = burst_syllables(1);
        let mut w = Lettering::new((syl[0], "", ""), Family::Percussion, 0.05, false);
        for k in 1..30 {
            w.add_syllable(syl[k % 2], k as f32 * 0.07, 12);
        }
        assert_eq!((w.len, w.text().as_str()), (12, "TAKATAKATAKA"));
        let mut id = w.id[..12].to_vec();
        id.dedup();
        assert_eq!(id.len(), 12, "each letter keeps its own hand");
    }

    #[test]
    fn floors_and_grounds_have_their_own_vowels() {
        for k in 0..3 {
            assert!(!casing_word(Surface::Wood, k).contains('I') && !casing_word(Surface::Metal, k).contains('O'));
        }
        let snow = step_word(Surface::PackedSnow, 0, false, 0);
        assert_ne!(snow.0, step_word(Surface::PackedSnow, 0, true, 0).0);
        // a sneak (0.45 s of contact) writes a longer word than a run (0.12 s)
        assert!(stretch(snow.1, 0.45) > stretch(snow.1, 0.12));
    }
}
