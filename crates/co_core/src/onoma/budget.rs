//! Three voices (CRITIC-18, LETTER-9 part C): Danger 2 reserved, Action 3, Mood 2 and none in a fight.
use super::Voice;

pub const WORDS_MAX: usize = 7;
pub const LETTERS_LIVE: usize = 96;
/// Share of the frame under all word boxes: normally / for `BLAST_AREA_S` after a blast.
pub const AREA_MAX: f32 = 0.08;
pub const AREA_BLAST: f32 = 0.15;
pub const BLAST_AREA_S: f32 = 0.6;
/// A word younger than this is never thrown out.
pub const MIN_LIFE_S: f32 = 0.25;

/// Words of one voice alive at once.
pub fn voice_cap(v: Voice, fight: bool) -> usize {
    match v {
        Voice::Danger => 2,
        Voice::Action => 3,
        Voice::Mood if fight => 0,
        Voice::Mood => 2,
    }
}

/// What the budget needs to know of a word.
#[derive(Clone, Copy, Debug)]
pub struct Live {
    pub slot: usize,
    pub voice: Voice,
    pub weight: f32,
    pub age_s: f32,
    pub left_s: f32,
    pub letters: usize,
}

impl Live {
    fn worth(&self) -> f32 {
        self.weight * self.left_s.max(0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admit {
    Free,
    /// Throw this slot out, then ask again.
    Evict(usize),
    Refuse,
}

/// May `new` be written beside `live`? Inside a voice the least `weight x remaining life` leaves first; when the letters run
/// out, Mood leaves before Action, and Danger never makes room for anything but Danger.
pub fn admit(live: &[Live], new: &Live, fight: bool) -> Admit {
    let cap = voice_cap(new.voice, fight);
    if cap == 0 {
        return Admit::Refuse;
    }
    let same = live.iter().filter(|l| l.voice == new.voice).count();
    let letters: usize = live.iter().map(|l| l.letters).sum();
    let least = |v: Voice, below: f32| live.iter().filter(|l| l.voice == v && l.age_s >= MIN_LIFE_S && l.worth() <= below).min_by(|a, b| a.worth().total_cmp(&b.worth()));
    if same >= cap {
        // Danger is replaced only by a graver danger.
        let below = if new.voice == Voice::Danger { new.worth() * 0.99 } else { new.worth() };
        return least(new.voice, below).map_or(Admit::Refuse, |l| Admit::Evict(l.slot));
    }
    if letters + new.letters <= LETTERS_LIVE {
        return Admit::Free;
    }
    let order: &[Voice] = match new.voice {
        Voice::Danger | Voice::Action => &[Voice::Mood, Voice::Action],
        Voice::Mood => &[Voice::Mood],
    };
    let limit = if new.voice == Voice::Danger { f32::INFINITY } else { new.worth() };
    for v in order {
        if let Some(l) = least(*v, limit) {
            return Admit::Evict(l.slot);
        }
    }
    Admit::Refuse
}

/// Factor that brings Action and Mood boxes (`other`, share of the frame) back under the cap; Danger keeps its size.
pub fn area_fit(danger: f32, other: f32, blast: bool) -> f32 {
    let cap = if blast { AREA_BLAST } else { AREA_MAX };
    let room = (cap - danger).max(0.0);
    if other <= room { 1.0 } else { (room / other.max(1e-6)).sqrt() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(slot: usize, voice: Voice, weight: f32, age_s: f32) -> Live {
        Live { slot, voice, weight, age_s, left_s: 1.0, letters: 6 }
    }

    #[test]
    fn a_worst_case_page_never_breaks_a_cap() {
        let mut rng = crate::Rng::new(11);
        let mut live: Vec<Live> = Vec::new();
        let (mut evicted, mut refused, mut peak) = (0, 0, 0);
        for step in 0..20_000 {
            let fight = (step / 2000) % 2 == 1;
            for l in &mut live {
                l.age_s += 0.016;
                l.left_s -= 0.016;
            }
            live.retain(|l| l.left_s > 0.0);
            let voice = [Voice::Danger, Voice::Action, Voice::Action, Voice::Mood][(rng.f32() * 3.99) as usize];
            let new = Live { slot: step, voice, weight: rng.range(5.0, 100.0), age_s: 0.0, left_s: rng.range(0.6, 2.5), letters: 2 + (rng.f32() * 14.0) as usize };
            loop {
                match admit(&live, &new, fight) {
                    Admit::Free => {
                        live.push(new);
                        break;
                    }
                    Admit::Evict(s) => {
                        let i = live.iter().position(|l| l.slot == s).unwrap();
                        assert!(live[i].age_s >= MIN_LIFE_S && (live[i].voice != Voice::Danger || new.voice == Voice::Danger));
                        live.remove(i);
                        evicted += 1;
                    }
                    Admit::Refuse => {
                        refused += 1;
                        break;
                    }
                }
            }
            let n = |v| live.iter().filter(|l| l.voice == v).count();
            assert!(n(Voice::Danger) <= 2 && n(Voice::Action) <= 3 && n(Voice::Mood) <= 2 && live.len() <= WORDS_MAX);
            let letters: usize = live.iter().map(|l| l.letters).sum();
            assert!(letters <= LETTERS_LIVE);
            peak = peak.max(letters);
        }
        assert!(evicted > 100 && refused > 100 && peak > 60, "{evicted} {refused} {peak}");
    }

    #[test]
    fn danger_keeps_its_two_seats() {
        let live = [w(0, Voice::Action, 60.0, 1.0), w(1, Voice::Action, 60.0, 1.0), w(2, Voice::Action, 60.0, 1.0), w(3, Voice::Mood, 6.0, 1.0)];
        assert_eq!(admit(&live, &w(9, Voice::Danger, 100.0, 0.0), true), Admit::Free);
        assert_eq!(admit(&live, &w(9, Voice::Mood, 100.0, 0.0), true), Admit::Refuse, "no mood words in a fight");
        assert_eq!(admit(&live[..3], &w(9, Voice::Action, 25.0, 0.0), false), Admit::Refuse, "an impact does not push out a shot");
        let two = [w(0, Voice::Danger, 90.0, 1.0), w(1, Voice::Danger, 110.0, 1.0)];
        assert_eq!(admit(&two, &w(9, Voice::Danger, 90.0, 0.0), false), Admit::Refuse);
        assert_eq!(admit(&two, &w(9, Voice::Danger, 110.0, 0.0), false), Admit::Evict(0), "a tick outranks a shout");
    }

    #[test]
    fn boxes_are_shrunk_to_the_cap() {
        assert_eq!(area_fit(0.01, 0.05, false), 1.0);
        let k = area_fit(0.02, 0.24, false);
        assert!((0.02 + 0.24 * k * k - AREA_MAX).abs() < 1e-5);
        assert!(area_fit(0.02, 0.24, true) > k);
    }
}
