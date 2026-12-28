//! Spelling and time of a drawn sound (LETTER-1, -2): `attack (held) tail`. Only the bracket grows; stops never stretch.
use super::CueId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Voice {
    Danger,
    Action,
    Mood,
}

/// How a sound lasts. Stretch `n = 1 + S log2(1 + d / 0.12 s)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Percussion,
    /// Rings and rolls.
    Ring,
    Blast,
    Hiss,
    Wind,
}

/// Where a word is written (LETTER-8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Wall,
    Floor,
    /// Along the barrel.
    Bore,
    Path,
    Air,
}

/// Character of a cue; `loud` is used when the asking lane gives none.
#[derive(Clone, Copy, Debug)]
pub struct Sound {
    pub voice: Voice,
    pub family: Family,
    pub place: Place,
    pub weight: f32,
    pub gain: f32,
    pub loud: f32,
    pub dur_s: f32,
}

impl CueId {
    pub fn sound(self) -> Sound {
        use Family::*;
        use Place::*;
        use Voice::*;
        let s = |voice, weight, family, gain, loud, dur_s, place| Sound { voice, family, place, weight, gain, loud, dur_s };
        match self {
            CueId::Tick => s(Danger, 110.0, Percussion, 1.0, 0.3, 0.05, Air),
            CueId::Growl => s(Danger, 100.0, Hiss, 1.2, 0.35, 0.8, Air),
            CueId::Shout => s(Danger, 90.0, Percussion, 1.1, 0.55, 0.9, Air),
            CueId::Menace => s(Danger, 80.0, Ring, 1.6, 1.0, 2.0, Air),
            CueId::Near => s(Danger, 70.0, Hiss, 0.8, 0.4, 0.15, Path),
            CueId::Blast => s(Action, 95.0, Blast, 2.2, 1.5, 0.9, Air),
            CueId::Hurt => s(Action, 80.0, Percussion, 0.9, 0.4, 0.10, Air),
            CueId::BodyHit => s(Action, 70.0, Percussion, 1.2, 0.5, 0.10, Air),
            CueId::Shot => s(Action, 60.0, Percussion, 1.0, 0.8, 0.05, Bore),
            CueId::Kick => s(Action, 60.0, Percussion, 1.3, 0.5, 0.15, Air),
            CueId::Hush => s(Action, 50.0, Hiss, 2.2, 0.08, 0.6, Air),
            CueId::Bite => s(Action, 50.0, Percussion, 1.2, 0.4, 0.10, Air),
            CueId::Crash => s(Action, 45.0, Blast, 1.4, 1.2, 0.8, Wall),
            CueId::Tear => s(Action, 45.0, Percussion, 1.3, 0.9, 0.3, Wall),
            CueId::Flame => s(Action, 45.0, Blast, 1.5, 1.0, 0.8, Path),
            CueId::Bark => s(Action, 45.0, Percussion, 1.1, 0.8, 0.15, Air),
            CueId::SoftShot => s(Action, 40.0, Percussion, 0.9, 0.12, 0.10, Bore),
            CueId::Drum => s(Action, 40.0, Ring, 1.2, 0.7, 1.5, Wall),
            CueId::Knife => s(Action, 40.0, Ring, 0.8, 0.06, 0.2, Path),
            CueId::Glass => s(Action, 30.0, Hiss, 1.1, 0.5, 0.4, Wall),
            CueId::Metal => s(Action, 25.0, Ring, 0.9, 0.25, 0.5, Wall),
            CueId::Rope => s(Action, 25.0, Ring, 1.2, 0.5, 0.5, Path),
            CueId::Thud => s(Action, 25.0, Percussion, 1.0, 0.25, 0.04, Wall),
            CueId::Door => s(Action, 25.0, Percussion, 1.0, 0.35, 0.15, Wall),
            CueId::Ricochet => s(Action, 20.0, Ring, 0.9, 0.3, 0.4, Path),
            CueId::Hiss => s(Action, 20.0, Hiss, 1.6, 0.10, 0.9, Air),
            CueId::Fall => s(Action, 20.0, Percussion, 1.0, 0.25, 0.2, Floor),
            CueId::Casing => s(Action, 12.0, Percussion, 1.2, 0.10, 0.05, Floor),
            CueId::Land => s(Mood, 15.0, Percussion, 1.0, 0.4, 0.10, Floor),
            CueId::Step => s(Mood, 12.0, Percussion, 1.0, 0.15, 0.25, Floor),
            CueId::Small => s(Mood, 12.0, Percussion, 0.8, 0.12, 0.05, Floor),
            CueId::Crunch => s(Mood, 12.0, Hiss, 0.9, 0.2, 0.2, Floor),
            CueId::Liquid => s(Mood, 10.0, Ring, 1.2, 0.15, 0.45, Floor),
            CueId::Bubble => s(Mood, 9.0, Percussion, 1.2, 0.10, 0.2, Floor),
            CueId::Asleep => s(Mood, 8.0, Hiss, 0.8, 0.06, 1.2, Air),
            CueId::Wind => s(Mood, 6.0, Wind, 7.0, 0.12, 2.0, Path),
            CueId::Machine => s(Mood, 5.0, Hiss, 0.7, 0.03, 1.0, Air),
            CueId::Drip => s(Mood, 5.0, Percussion, 0.7, 0.04, 0.0, Floor),
        }
    }
}

/// How many letters the held part gets for a sound of `d` seconds (council table LETTER-2).
pub fn stretch(f: Family, d: f32) -> u32 {
    let (s, max) = law(f);
    ((1.0 + s * (1.0 + d.max(0.0) / 0.12).log2()).round() as u32).clamp(1, max)
}

fn law(f: Family) -> (f32, u32) {
    match f {
        Family::Percussion => (0.6, 3),
        Family::Ring => (1.0, 6),
        Family::Blast | Family::Hiss => (1.3, 8),
        Family::Wind => (1.5, 10),
    }
}

/// Letters of a grown word / of any word (a shouted phrase is longer).
pub const GROWN_MAX: usize = 16;
pub const LETTERS_MAX: usize = 22;

/// `BL(A)M` -> ("BL", "A", "M"). Without a bracket nothing grows.
pub fn split(skeleton: &'static str) -> (&'static str, &'static str, &'static str) {
    match (skeleton.find('('), skeleton.find(')')) {
        (Some(a), Some(b)) if a < b => (&skeleton[..a], &skeleton[a + 1..b], &skeleton[b + 1..]),
        _ => (skeleton, "", ""),
    }
}

/// Give a plain word its bracket: its longest run of one holdable letter, else its last vowel, else its last breath letter.
/// Phrases (a space or a hyphen inside) keep their shape.
pub fn split_plain(w: &'static str) -> (&'static str, &'static str, &'static str) {
    if !w.is_ascii() || w.contains([' ', '-', '(']) {
        return split(w);
    }
    let b = w.as_bytes();
    let up = |i: usize| b[i].to_ascii_uppercase();
    let vowel = |c: u8| b"AEIOU".contains(&c);
    let breath = |c: u8| b"SHFRLMNZ".contains(&c);
    let mut best = (0, 0);
    let mut i = 0;
    while i < b.len() {
        let mut j = i + 1;
        while j < b.len() && up(j) == up(i) {
            j += 1;
        }
        if j - i >= 2 && j - i > best.1 - best.0 && (vowel(up(i)) || breath(up(i))) {
            best = (i, j);
        }
        i = j;
    }
    if best.1 == 0 {
        let last = |f: &dyn Fn(u8) -> bool| (0..b.len()).rev().find(|&i| f(up(i)));
        match last(&vowel).or_else(|| last(&breath)) {
            Some(i) => best = (i, i + 1),
            None => return (w, "", ""),
        }
    }
    (&w[..best.0], &w[best.0..best.1], &w[best.1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stretch_follows_the_council_table() {
        let d = [0.05, 0.2, 0.5, 1.2, 4.0];
        for (f, want) in [(Family::Percussion, [1, 2, 2, 3, 3]), (Family::Ring, [2, 2, 3, 4, 6]), (Family::Blast, [2, 3, 4, 5, 8]), (Family::Wind, [2, 3, 5, 6, 9])] {
            assert_eq!(d.map(|d| stretch(f, d)), want, "{f:?}");
        }
    }

    #[test]
    fn todays_words_find_their_bracket() {
        assert_eq!(split("BL(A)M"), ("BL", "A", "M"));
        assert_eq!(split_plain("KA-BOOOM!"), ("KA-BOOOM!", "", ""), "a phrase keeps its shape");
        assert_eq!(split_plain("BOOOM"), ("B", "OOO", "M"));
        assert_eq!(split_plain("KRAK!"), ("KR", "A", "K!"));
        assert_eq!(split_plain("BRRRT!"), ("B", "RRR", "T!"));
        assert_eq!(split_plain("pfft"), ("p", "ff", "t"));
        assert_eq!(split_plain("tchk"), ("tc", "h", "k"));
        assert_eq!(split_plain("tk"), ("tk", "", ""));
    }
}
