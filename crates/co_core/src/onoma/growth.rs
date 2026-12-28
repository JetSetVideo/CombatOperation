//! A word in time (LETTER-2): the attack at once, held letters one by one, then the tail; it lasts, then leaves fast, letter by
//! letter in reading order, worn away and never made transparent.
use super::words::{split, stretch, Family, GROWN_MAX, LETTERS_MAX};

/// Pop-in of one letter.
pub const POP_S: f32 = 0.11;
/// One letter takes this long to wear away; the whole word at most `EXIT_S`.
pub const LEAVE_S: f32 = 0.09;
pub const EXIT_S: f32 = 0.25;

#[derive(Clone, Copy, Debug)]
pub struct Lettering {
    pub ch: [char; LETTERS_MAX],
    t_in: [f32; LETTERS_MAX],
    /// Stable number of each letter: its private wobble survives while others come and go.
    pub id: [u8; LETTERS_MAX],
    pub len: usize,
    next_id: u8,
    /// End of the held run (where the next held letter goes) and how many held letters stand.
    held_at: usize,
    held_n: u32,
    held_ch: char,
    held_min: u32,
    tail: &'static str,
    bang: bool,
    /// The sound still lasts: no tail yet, no end.
    pub open: bool,
    pub leave_at: f32,
    exit_s: f32,
}

impl Default for Lettering {
    fn default() -> Self {
        Self { ch: [' '; LETTERS_MAX], t_in: [0.0; LETTERS_MAX], id: [0; LETTERS_MAX], len: 0, next_id: 0, held_at: 0, held_n: 0, held_ch: ' ', held_min: 0, tail: "", bang: false, open: false, leave_at: 0.0, exit_s: EXIT_S }
    }
}

impl Lettering {
    /// Write `parts` for a sound of `d` seconds (`open`: length unknown, call `sustain` every frame, then `close`).
    pub fn new(parts: (&'static str, &'static str, &'static str), f: Family, d: f32, open: bool) -> Self {
        Self::banged(parts, f, d, open, false)
    }

    /// The same with the era's exclamation mark after the tail.
    pub fn banged(parts: (&'static str, &'static str, &'static str), f: Family, d: f32, open: bool, bang: bool) -> Self {
        let mut w = Self { tail: parts.2, open, bang: bang && !(parts.0.ends_with('!') || parts.2.ends_with('!')), ..Self::default() };
        for c in parts.0.chars() {
            w.put(w.len, c, 0.0);
        }
        w.held_at = w.len;
        let n = if open { 1 } else { stretch(f, d) };
        let tau = if parts.1.is_empty() { 0.0 } else { (d / n as f32).clamp(0.033, 0.10) };
        // The bracket as spelled comes fast, what the length adds comes at the pace of the sound.
        let mut t = 0.0;
        for c in parts.1.chars() {
            t += 0.033;
            w.hold(c, t);
            w.held_min += 1;
        }
        let room = GROWN_MAX.saturating_sub(w.len + parts.2.chars().count()) as u32;
        for _ in 1..n.min(room + 1) {
            t += tau;
            w.hold(w.held_ch, t);
        }
        if !open {
            w.write_tail(t + tau.min(0.05), d);
        }
        w
    }

    /// From a skeleton such as `BL(A)M`.
    pub fn of(skeleton: &'static str, f: Family, d: f32) -> Self {
        Self::new(split(skeleton), f, d, false)
    }

    fn put(&mut self, at: usize, c: char, t: f32) {
        if self.len >= LETTERS_MAX || at > self.len {
            return;
        }
        for i in (at..self.len).rev() {
            (self.ch[i + 1], self.t_in[i + 1], self.id[i + 1]) = (self.ch[i], self.t_in[i], self.id[i]);
        }
        (self.ch[at], self.t_in[at], self.id[at]) = (c, t, self.next_id);
        self.next_id = self.next_id.wrapping_add(1);
        self.len += 1;
    }

    fn hold(&mut self, c: char, t: f32) {
        self.put(self.held_at, c, t);
        self.held_at += 1;
        self.held_n += 1;
        self.held_ch = c;
    }

    fn write_tail(&mut self, t: f32, d: f32) {
        for c in self.tail.chars() {
            self.put(self.len, c, t);
        }
        if self.bang {
            self.put(self.len, '!', t);
        }
        self.settle(d);
    }

    /// Reading time: 0.5 s + 0.06 s a letter, never less than the sound, never before the last letter has been seen.
    fn settle(&mut self, d: f32) {
        let last = self.t_in[..self.len].iter().fold(0.0f32, |a, b| a.max(*b));
        self.leave_at = (0.5 + 0.06 * self.len as f32).max(d).max(last + 0.2);
        self.exit_s = EXIT_S.min(self.leave_at / 3.0);
    }

    /// The sound goes on at `age`: one more letter whenever its length has earned it.
    pub fn sustain(&mut self, f: Family, age: f32) {
        let room = GROWN_MAX.saturating_sub(self.len + self.tail.chars().count());
        if self.open && self.held_n > 0 && self.held_n - self.held_min + 1 < stretch(f, age) && room > 0 {
            self.hold(self.held_ch, age);
        }
    }

    /// The sound stops at `age`: write the tail (or `cut` it off, a bomb that is defused) and start the clock to leave.
    pub fn close(&mut self, age: f32, cut: bool) {
        if self.open {
            self.open = false;
            if cut {
                (self.tail, self.bang) = ("-", false);
            }
            self.write_tail(age + 0.03, 0.0);
            self.leave_at = self.leave_at.max(age + 0.35);
        }
    }

    /// One more round of a burst: add a syllable, drop the oldest once `max` letters stand (the word crawls).
    pub fn add_syllable(&mut self, syl: &str, age: f32, max: usize) {
        for c in syl.chars() {
            self.put(self.len, c, age);
        }
        while self.len > max.min(LETTERS_MAX - syl.len()) {
            for i in 1..self.len {
                (self.ch[i - 1], self.t_in[i - 1], self.id[i - 1]) = (self.ch[i], self.t_in[i], self.id[i]);
            }
            self.len -= 1;
        }
        self.leave_at = self.leave_at.max(age + 0.4);
    }

    /// A second shot of a slow gun: the same word, one vowel longer.
    pub fn lengthen(&mut self, age: f32) {
        if self.held_n > 0 && self.held_n < 6 && self.len < GROWN_MAX {
            self.hold(self.held_ch, age);
        }
        self.leave_at = self.leave_at.max(age + 0.5);
    }

    /// Letter `i` has been written by `age` (it may be leaving).
    pub fn written(&self, i: usize, age: f32) -> bool {
        i < self.len && age >= self.t_in[i]
    }
    /// 0 = stands, 1 = gone: the exit of the whole word.
    pub fn exit01(&self, age: f32) -> f32 {
        if self.open { 0.0 } else { ((age - self.leave_at) / self.exit_s).clamp(0.0, 1.0) }
    }

    /// Thrown out by the budget: wears away in 0.08 s, never pops.
    pub fn throw_out(&mut self, age: f32) {
        (self.open, self.leave_at, self.exit_s) = (false, self.leave_at.min(age), 0.08);
    }
    pub fn leaving(&self, age: f32) -> bool {
        !self.open && age >= self.leave_at
    }
    pub fn dead(&self, age: f32) -> bool {
        !self.open && age >= self.leave_at + self.exit_s
    }
    pub fn left_s(&self, age: f32) -> f32 {
        if self.open { 2.0 } else { (self.leave_at + self.exit_s - age).max(0.0) }
    }
    pub fn end_s(&self) -> f32 {
        self.leave_at + self.exit_s
    }

    /// Letter `i` at `age`: (size factor, worn 0..1). None = not written yet or gone.
    pub fn letter(&self, i: usize, age: f32) -> Option<(f32, f32)> {
        let since = age - self.t_in[i];
        if i >= self.len || since < 0.0 {
            return None;
        }
        let u = since / POP_S;
        let pop = if u < 0.5 { 0.6 + 1.1 * u } else { (1.30 - 0.30 * u).max(1.0) };
        if self.open {
            return Some((pop, 0.0));
        }
        let one = LEAVE_S.min(self.exit_s);
        let step = if self.len > 1 { (self.exit_s - one) / (self.len - 1) as f32 } else { 0.0 };
        let worn = ((age - self.leave_at - i as f32 * step) / one).clamp(0.0, 1.0);
        (worn < 1.0).then_some((pop, worn))
    }
    /// Letters on the page at `age`.
    pub fn count(&self, age: f32) -> usize {
        (0..self.len).filter(|&i| self.letter(i, age).is_some()).count()
    }
    pub fn text(&self) -> String {
        self.ch[..self.len].iter().collect()
    }
}

/// Size along a word: how the loudness runs while it is read.
pub fn profile(f: Family, i: usize, len: usize) -> f32 {
    let u = if len > 1 { i as f32 / (len - 1) as f32 } else { 0.5 };
    match f {
        Family::Percussion => 1.06 - 0.12 * u,
        Family::Blast => 1.15 - 0.40 * u,
        Family::Hiss => 1.08 - 0.20 * u,
        Family::Wind => 0.75 + 0.45 * u,
        Family::Ring => 1.0 + 0.2 * (std::f32::consts::PI * u).sin(),
    }
}
