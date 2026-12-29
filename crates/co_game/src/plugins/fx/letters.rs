//! Row G1: the drawn sound engine in the game. Everything the game letters is ASKED for (`FxState::say`, `SoundCue`); this file
//! decides who gets a word, how large, for how long, and whether its ink is crisp. The laws are pure (`co_core::onoma`).
//!   * size = what you could hear: loudness, distance, noise floor (gunfire covers steps for about 3 s)
//!   * crisp ink = a living guard really heard it (`co_ai::hear`, the same call the guards use); pencil = only you know
//!   * hollow = behind a wall
//!   * three voices, 7 words, 96 letters
//! `CO_W6_OFF=G1` = the wave-5 words. QA: `CO_FX_CUE=boom@2,step@5:0.3` sends cues at the aim point (`name@seconds[:loudness]`),
//! `CO_FX_LOG=<file>` writes one JSON line per asked word (drawn or not, and why).
use super::{comic, FxState, Word};
use crate::plugins::letter_pass::LetterFrame;
use crate::state::*;
use bevy::prelude::*;
use co_core::events::NoiseKind;
use co_core::onoma::{self, admit, Admit, Family, FireNoise, Lettering, Live, Place, Voice};
use co_core::{CueId, GameEvent, MaterialId, Ray, RayHit, Surface};
use std::io::Write;

/// `WorldSolids` as the guards' ears see them.
pub struct Occ<'a>(pub &'a WorldSolids);

impl co_ai::Occluder for Occ<'_> {
    fn first_hit(&self, ray: &Ray, max_t: f32) -> Option<(MaterialId, RayHit)> {
        self.0.raycast(ray, max_t).map(|(i, h)| (self.0.solids[i].material, h))
    }
}

/// The grown side of a `Word`.
#[derive(Clone, Copy, Debug)]
pub struct Grown {
    pub l: Lettering,
    pub fam: Family,
    pub voice: Voice,
    pub place: Place,
    pub weight: f32,
    pub gain: f32,
    /// Loudness as the eye reads it (`onoma::felt`).
    pub loud: f32,
    pub q: f32,
    /// Era size x repeat size.
    pub k: f32,
    /// A living guard heard it: crisp ink. `guard` = his ear, for the mark.
    pub heard: bool,
    pub guard: Option<Vec3>,
    /// A wall stands between the reader and the sound: hollow letters.
    pub behind: bool,
    /// Age at which the lasting sound was last confirmed.
    pub kept: f32,
    /// Seconds left of a bomb and metres from it to the agent (ticks only).
    pub left_s: f32,
    pub r: f32,
    /// Cap height on screen this frame, logical px.
    pub px: f32,
    /// The same when it was born (words on the ground).
    pub px0: f32,
    /// Font size the UI text was made with.
    pub font: f32,
    /// Thrown out by the budget, wearing away.
    pub thrown: bool,
    /// Wind: the gust has arrived, the thin word fills with ink.
    pub filled: bool,
}

impl Default for Grown {
    fn default() -> Self {
        Self { l: Lettering::default(), fam: Family::Percussion, voice: Voice::Action, place: Place::Air, weight: 0.0, gain: 1.0, loud: 0.0, q: 1.0, k: 1.0, heard: true, guard: None, behind: false, kept: 0.0, left_s: 60.0, r: 25.0, px: 20.0, px0: 0.0, font: 32.0, thrown: false, filled: false }
    }
}

impl Grown {
    /// Cap height, logical px, on a screen of `rows` rows seen from `cam` (d = metres).
    pub fn cap(&self, cue: CueId, d: f32, tan_half: f32, rows: f32) -> f32 {
        if cue == CueId::Tick {
            return onoma::tick_px(self.r, self.left_s) * rows / 1080.0;
        }
        onoma::cap_px(self.gain * self.k, self.loud, self.q, d, tan_half, rows, cue == CueId::Blast)
    }
}

#[derive(Clone, Copy, Debug)]
struct Steps {
    src: u32,
    k: u32,
    last: f32,
    surface: Surface,
}

/// A bomb that ticks: its cue comes every frame, the words come at its own rhythm.
#[derive(Clone, Copy, Debug)]
struct Clock {
    hold: u32,
    next: f32,
    seen: f32,
    n: u32,
}

/// Beyond this a tick is not written.
pub const TICK_SEEN_M: f32 = 40.0;

#[derive(Resource, Default)]
pub struct LetterMind {
    clocks: Vec<Clock>,
    /// Flame words of the last 2 s: a burning puddle lights every metre, but speaks once per 3 m.
    flames: Vec<(Vec3, f32)>,
    /// NEEDS A FLAME has been shown on this level.
    flame_tag: bool,
    pub ticks: u64,
    pub fire: FireNoise,
    pub floor: f32,
    steps: Vec<Steps>,
    /// (source, time, echo seconds)
    echo: Vec<(u32, f32, f32)>,
    /// QA cues still to send: (cue, time, loudness, note).
    tests: Option<Vec<(CueId, f32, f32)>>,
    log: Option<Option<std::fs::File>>,
    pub asked: u64,
    pub drawn: u64,
    pub covered: u64,
    pub unheard: u64,
    pub refused: u64,
    pub evicted: u64,
    pub merged: u64,
    pub steps_drawn: u64,
    pub steps_covered: u64,
    pub crisp: u64,
    pub pencil: u64,
    pub fight: bool,
    pub blast_t: f32,
    pub us: f32,
    pub peak: [u32; 2],
}

/// What the engine must know of the world to judge one word.
struct Scene<'a> {
    now: f32,
    cam: Vec3,
    ear: Vec3,
    pid: Option<u32>,
    weather: f32,
    era: comic::Era,
    solids: &'a WorldSolids,
    /// Living guards who can hear: (id, ear).
    guards: &'a [(u32, Vec3)],
    /// (id, horizontal speed) of everybody who walks: a slow foot stays longer on the ground.
    speeds: &'a [(u32, f32)],
    paper: Color,
}

/// Does this kind of sound have to stand out of the wind and rain to be heard by a guard (never shots or glass)?
fn floor_counts(cue: CueId) -> bool {
    matches!(cue, CueId::Step | CueId::Land | CueId::Shout | CueId::Small | CueId::Crunch)
}

/// The guard who hears it best.
fn heard_by(s: &Scene, cue: CueId, pos: Vec3, loud: f32) -> Option<Vec3> {
    if floor_counts(cue) && !onoma::stands_out(loud, s.weather) {
        return None;
    }
    let occ = Occ(s.solids);
    let best = s.guards.iter().map(|g| (co_ai::hear(g.1, pos, loud, &occ), g.1)).max_by(|a, b| a.0.total_cmp(&b.0));
    best.filter(|b| b.0 > 0.0).map(|b| b.1)
}

fn blocked(solids: &WorldSolids, from: Vec3, to: Vec3) -> bool {
    let v = to - from;
    let d = v.length();
    d > 0.6 && solids.raycast(&Ray::new(from, v / d), d - 0.25).is_some()
}

/// Mean free length round a point (6 rays, one that meets nothing within 30 m counts 0): how the place answers.
fn room_mean(solids: &WorldSolids, p: Vec3) -> f32 {
    let dirs = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::new(0.7, 0.7, 0.14), Vec3::new(-0.7, 0.7, -0.14)];
    dirs.iter().map(|d| solids.raycast(&Ray::new(p, d.normalize()), 30.0).map_or(0.0, |(_, h)| h.t_enter)).sum::<f32>() / 6.0
}

/// Distance eats the attack: past 60 m the first consonant is gone, past 120 m only the vowels arrive.
fn far_form(p: (&'static str, &'static str, &'static str), d: f32) -> (&'static str, &'static str, &'static str) {
    match p {
        (_, h, _) if d > 120.0 && !h.is_empty() => ("", h, ""),
        (a, h, t) if d > 60.0 && !h.is_empty() && !a.is_empty() && a.is_ascii() => (&a[1..], h, t),
        p => p,
    }
}

impl LetterMind {
    /// Ask for one word. Returns why it was or was not written.
    fn ask(&mut self, st: &mut FxState, s: &Scene, w: Word) -> &'static str {
        let Some(cue) = w.cue else { return "no cue" };
        if cue == CueId::Tick {
            return self.tick(st, s, w);
        }
        let snd = cue.sound();
        if st.lavish > 0.0 && snd.voice == Voice::Mood {
            return "rich page";
        }
        let loud = if w.loud > 0.0 { w.loud } else { snd.loud };
        let own = w.src.is_some() && w.src == s.pid;
        let by_guard = w.src.is_some_and(|i| s.guards.iter().any(|g| g.0 == i));
        let page: usize = st.words.iter().filter(|x| x.active && !x.g.thrown).map(|x| x.g.l.len).sum();
        // ---- the same sound, still going on
        if let Some(h) = w.hold {
            if let Some(x) = st.words.iter_mut().find(|x| x.active && x.cue == w.cue && x.hold == Some(h) && x.g.l.open) {
                (x.pos, x.g.kept, x.g.left_s) = (w.pos, x.age, w.dur);
                if page < onoma::budget::LETTERS_LIVE {
                    x.g.l.sustain(x.g.fam, x.age);
                }
                return "held";
            }
        }
        if w.burst {
            if let Some(x) = st.words.iter_mut().find(|x| x.active && x.src == w.src && matches!(x.cue, Some(CueId::Shot | CueId::SoftShot)) && !x.g.l.leaving(x.age)) {
                x.rounds += 1;
                if w.auto {
                    let syl = onoma::burst_syllables(s.era.index());
                    if x.rounds == 2 {
                        x.g.l = Lettering::new((syl[0], "", ""), Family::Percussion, 0.05, false);
                    }
                    let (n, age) = (x.rounds as usize - 1, x.age);
                    x.g.l.add_syllable(syl[n % 2], age, 12);
                } else {
                    let age = x.age;
                    x.g.l.lengthen(age);
                }
                return "burst";
            }
        }
        // ---- the same event told twice, or fragments of one hit
        let near = if cue == CueId::Blast { 6.0 } else { 2.5 };
        let twin = matches!(cue, CueId::Blast | CueId::Glass | CueId::Thud | CueId::Metal | CueId::Crash | CueId::Hurt | CueId::Ricochet | CueId::Near | CueId::Flame | CueId::Tear);
        // a crate that a burst takes apart breaks many times: one word for as long as the first one stands
        let breaks = |c: Option<CueId>| matches!(c, Some(CueId::Tear | CueId::Crash));
        let same = |x: &Word| if breaks(w.cue) { breaks(x.cue) && !x.g.l.leaving(x.age) } else { x.cue == w.cue && x.age < 0.35 };
        if twin && st.words.iter().any(|x| x.active && same(x) && x.pos.distance(w.pos) < near) {
            self.merged += 1;
            return "merged";
        }
        if cue == CueId::Flame {
            self.flames.retain(|f| s.now - f.1 < 2.0);
            if self.flames.iter().any(|f| f.0.distance(w.pos) < 3.0) {
                self.merged += 1;
                return "merged";
            }
            self.flames.push((w.pos, s.now));
        }
        // ---- can the agent hear it? His own body always speaks to him; the rest must reach his head.
        let d_ear = w.pos.distance(s.ear);
        let far = !own && w.hold.is_none() && snd.voice != Voice::Danger;
        if far && co_ai::hear(s.ear, w.pos, loud, &Occ(s.solids)) <= 0.0 {
            self.unheard += 1;
            return "too far";
        }
        let covered = onoma::can_be_covered(cue);
        if covered && !onoma::stands_out(loud, self.floor) {
            self.covered += 1;
            self.steps_covered += (cue == CueId::Step) as u64;
            return "covered";
        }
        // ---- a walk wears its word out
        let mut k = comic::era_style(s.era).size;
        if cue == CueId::Step {
            let id = w.src.unwrap_or(u32::MAX);
            let i = self.steps.iter().position(|x| x.src == id).unwrap_or_else(|| {
                self.steps.push(Steps { src: id, k: 0, last: -99.0, surface: w.surface });
                self.steps.len() - 1
            });
            let x = &mut self.steps[i];
            let rest = s.now - x.last;
            x.k = if rest > 4.0 || x.surface != w.surface { 1 } else if rest <= onoma::REPEAT_GAP_S { x.k + 1 } else { x.k.max(1) };
            (x.last, x.surface) = (s.now, w.surface);
            if !onoma::repeat_written(x.k) {
                return "worn out";
            }
            k *= onoma::repeat_scale(x.k);
        }
        let behind = blocked(s.solids, s.cam, w.pos);
        if behind && snd.voice != Voice::Danger && st.words.iter().filter(|x| x.active && x.g.behind).count() >= 2 {
            return "walls";
        }
        let guard = if by_guard { None } else { heard_by(s, cue, w.pos, loud) };
        // ---- spelling and length
        let mut dur = if cue == CueId::Tick { 0.0 } else if w.dur > 0.0 { w.dur } else { snd.dur_s };
        if cue == CueId::Step && w.dur <= 0.0 {
            dur = s.speeds.iter().find(|x| Some(x.0) == w.src).map_or(dur, |x| onoma::foot_contact_s(x.1));
        }
        if loud > 0.6 && w.hold.is_none() {
            dur += self.echo(s, w.src.unwrap_or(u32::MAX), w.pos);
        }
        let fam = w.fam.unwrap_or(snd.family);
        let parts = if w.text.contains('(') { onoma::split(w.text) } else { onoma::split_plain(w.text) };
        let bang = match s.era.index() {
            0 => matches!(cue, CueId::Shot | CueId::Blast),
            3 => false,
            _ => snd.voice == Voice::Action && loud >= 0.25,
        };
        let l = Lettering::banged(far_form(parts, d_ear), fam, dur, w.hold.is_some(), bang);
        let weight = snd.weight * if cue == CueId::Step && !own { 1.5 } else if cue == CueId::Shot && !own { 0.67 } else { 1.0 };
        // ---- the budget
        let new = Live { slot: usize::MAX, voice: snd.voice, weight, age_s: 0.0, left_s: l.left_s(0.0), letters: l.len + if l.open { 6 } else { 0 } };
        loop {
            let live: Vec<Live> = st.words.iter().enumerate().filter(|(_, x)| x.active && !x.g.thrown).map(|(slot, x)| Live { slot, voice: x.g.voice, weight: x.g.weight, age_s: x.age, left_s: x.g.l.left_s(x.age), letters: x.g.l.len }).collect();
            match admit(&live, &new, self.fight) {
                Admit::Free => break,
                Admit::Evict(i) => {
                    let x = &mut st.words[i];
                    let age = x.age;
                    x.g.l.throw_out(age);
                    x.g.thrown = true;
                    self.evicted += 1;
                }
                Admit::Refuse => {
                    self.refused += 1;
                    return "no room";
                }
            }
        }
        let Some(slot) = st.words.iter().position(|x| !x.active) else { return "no slot" };
        // Steps and drips are read against the din; a shot or an impact only against the weather.
        let n = if covered { self.floor } else { s.weather };
        let (q, felt) = (onoma::quiet_gain(n), if covered { onoma::felt(loud, n) } else { loud });
        let heard = by_guard || guard.is_some();
        *(if heard { &mut self.crisp } else { &mut self.pencil }) += 1;
        self.steps_drawn += (cue == CueId::Step) as u64;
        if cue == CueId::Blast {
            self.blast_t = s.now;
        }
        let g = Grown { l, fam, voice: snd.voice, place: snd.place, weight, gain: snd.gain * (1.0 + 0.2 * st.lavish), loud: felt, q, k, heard, guard, behind, left_s: w.dur, ..default() };
        let tilt = w.tilt * comic::era_style(s.era).tilt;
        let (color, shadow) = comic::era_colors(s.era, w.color, w.shadow);
        st.words[slot] = Word { active: true, age: 0.0, dirty: true, rounds: 1, tilt, color, shadow, g, ..w };
        self.drawn += 1;
        "drawn"
    }

    /// LETTER-14: TIC on one side of the bomb, TOC on the other. Size = how near and how long, rhythm = how long alone.
    fn tick(&mut self, st: &mut FxState, s: &Scene, w: Word) -> &'static str {
        let (hold, left, r) = (w.hold.unwrap_or(0), w.dur, w.pos.distance(s.ear));
        let i = self.clocks.iter().position(|c| c.hold == hold).unwrap_or_else(|| {
            self.clocks.push(Clock { hold, next: s.now, seen: s.now, n: 0 });
            self.clocks.len() - 1
        });
        let c = &mut self.clocks[i];
        if s.now - c.seen > 1.5 {
            c.next = s.now;
        }
        c.seen = s.now;
        for x in st.words.iter_mut().filter(|x| x.active && x.cue == Some(CueId::Tick) && x.hold == w.hold) {
            (x.g.left_s, x.g.r) = (left, r);
        }
        if s.now < c.next {
            return "held";
        }
        c.next = (c.next + onoma::tick_period(left)).max(s.now + 0.2);
        c.n += 1;
        let second = c.n % 2 == 0;
        if r > TICK_SEEN_M {
            return "too far";
        }
        // the last tick makes room; in the last ten seconds it stays as a ghost and wears away behind the new one
        if left > 10.0 {
            for x in st.words.iter_mut().filter(|x| x.active && x.cue == Some(CueId::Tick) && x.hold == w.hold) {
                let age = x.age;
                x.g.l.throw_out(age);
                x.g.thrown = true;
            }
        }
        let Some(slot) = st.words.iter().position(|x| !x.active) else { return "no slot" };
        let (era, snd) = (s.era.index(), CueId::Tick.sound());
        let side = Vec3::Y.cross(w.normal.unwrap_or(s.cam - w.pos)).normalize_or(Vec3::X) * if second { 0.22 } else { -0.22 };
        let l = Lettering::new(onoma::split_plain(onoma::tick_word(era, second)), Family::Percussion, 0.05, false);
        let g = Grown { l, voice: snd.voice, place: snd.place, weight: snd.weight, heard: true, left_s: left, r, ..default() };
        // `color` = ink, `shadow` = accent red when it is asked for (see `word_of_cue`): red below 30 s
        let color = if left < 30.0 { w.shadow } else { w.color };
        st.words[slot] = Word { active: true, age: 0.0, dirty: true, rounds: 1, pos: w.pos + side + Vec3::Y * 0.12, color, shadow: s.paper, tilt: if second { 0.08 } else { -0.08 }, g, ..w };
        self.ticks += 1;
        "drawn"
    }

    fn echo(&mut self, s: &Scene, src: u32, p: Vec3) -> f32 {
        if let Some(e) = self.echo.iter().find(|e| e.0 == src && s.now - e.1 < 0.5) {
            return e.2;
        }
        let v = onoma::echo_s(room_mean(s.solids, p));
        self.echo.retain(|e| e.0 != src && s.now - e.1 < 0.5);
        self.echo.push((src, s.now, v));
        v
    }
}

/// Colours of a cue that comes from another lane: danger red, action yellow, mood paper.
fn cue_colors(v: Voice, p: &Palette) -> (Color, Color) {
    match v {
        Voice::Danger => (p.accents[0], p.ink),
        Voice::Action => (p.accents[1], p.ink),
        Voice::Mood => (p.paper, p.ink),
    }
}

/// PROPS sends this and nothing else below 0.1 for a bullet that lands in an oil puddle.
fn is_oil_shot(c: &SoundCue) -> bool {
    c.cue == CueId::Liquid && c.loud > 0.0 && c.loud < 0.1 && c.hold.is_none()
}

/// The word of a cue, drawn from the list of the era.
pub fn word_of_cue(c: &SoundCue, era: comic::Era, mission: u32, seed: u32, p: &Palette) -> Word {
    let (color, shadow) = if c.cue == CueId::Tick { (p.ink, p.accents[0]) } else { cue_colors(c.cue.sound().voice, p) };
    let e = era.index();
    let (text, fam) = match c.cue {
        CueId::Step => {
            let (t, f) = onoma::step_word(c.surface, e, seed % 2 == 1, seed / 2);
            (t, Some(f))
        }
        CueId::Casing => (onoma::casing_word(c.surface, 0), None),
        CueId::Shout => (onoma::challenge(mission), None),
        // a round into oil: too small a sound for a GLOO (PROPS)
        CueId::Liquid if is_oil_shot(c) => ("BLP", None),
        CueId::Metal if c.surface == Surface::Metal && c.loud > 0.6 => ("B(O)NG", None),
        cue => (onoma::canon(cue, e, seed).unwrap_or(""), None),
    };
    let src = (c.source.0 != u32::MAX).then_some(c.source.0);
    Word { text, pos: c.pos, cue: Some(c.cue), loud: c.loud, dur: c.dur_s, src, surface: c.surface, normal: c.normal, dir: c.vel, hold: c.hold, fam, color, shadow, shooter: u32::MAX, ..default() }
}

type Guards<'w, 's> = Query<'w, 's, (&'static Actor, &'static GlobalTransform, &'static Kinematics, &'static Health, Option<&'static ConditionC>), (With<Bot>, Without<Player>)>;

/// Judge every word asked for this frame (`FxState::say` of the FX files, `SoundCue` of the other lanes, QA cues).
#[allow(clippy::too_many_arguments)]
pub fn write_words(
    time: Res<Time>,
    mut st: ResMut<FxState>,
    mut m: ResMut<LetterMind>,
    res: (Res<WorldSolids>, Res<Environment>, Res<Palette>, Res<LevelInfo>, Res<Telemetry>),
    cam: Query<&GlobalTransform, With<MainCamera>>,
    player: Query<(&Actor, &GlobalTransform, &AimState, &Kinematics), With<Player>>,
    guards: Guards,
    mut cues: EventReader<SoundCue>,
    mut sim: EventReader<SimEvent>,
    mut ears: Local<(Vec<(u32, Vec3)>, Vec<(u32, f32)>)>,
    mut frame: ResMut<LetterFrame>,
) {
    let t0 = std::time::Instant::now();
    frame.marks.clear();
    let (st, m) = (&mut *st, &mut *m);
    if !st.g1 {
        cues.clear();
        sim.clear();
        return;
    }
    let (solids, env, palette, level, tel) = res;
    let now = st.clock;
    let cam_pos = cam.single().map(|g| g.translation()).unwrap_or(Vec3::ZERO);
    let pl = player.single().ok();
    let up = |k: &Kinematics| Vec3::Y * match k.stance { Stance::Stand => 1.62, Stance::Crouch => 1.05, Stance::Prone => 0.35 };
    let ear = pl.map_or(cam_pos, |p| p.1.translation() + up(p.3));
    let (ears, speeds) = &mut *ears;
    ears.clear();
    speeds.clear();
    speeds.extend(pl.iter().map(|p| (p.0.id.0, p.3.velocity.with_y(0.0).length())).chain(guards.iter().map(|g| (g.0.id.0, g.2.velocity.with_y(0.0).length()))));
    let deaf = |c: Option<&ConditionC>| c.is_some_and(|c| c.kind >= CondKind::Asleep);
    ears.extend(guards.iter().filter(|g| g.3.alive && !deaf(g.4)).map(|g| (g.0.id.0, g.1.translation() + up(g.2))));
    let pid = pl.map(|p| p.0.id.0);
    // ---- the din: gunfire that reached the agent's ears, fading in 2.5 s
    m.fire.tick(time.delta_secs());
    for e in sim.read() {
        if let GameEvent::Noise { pos, loudness, kind: NoiseKind::Gunshot | NoiseKind::SuppressedShot | NoiseKind::Explosion, .. } = &e.0 {
            m.fire.add(*loudness, 1.0 - pos.distance(ear) / co_ai::audible_radius(*loudness).max(0.1));
        }
    }
    m.floor = m.fire.floor(env.noise_floor);
    m.fight = tel.counters.get("ai_states_combat").copied().unwrap_or(0.0) > 0.5;
    let era = st.era.unwrap_or_default();
    super::ground::brass_words(st, &palette);
    let mut asks = std::mem::take(&mut st.asks);
    let mut asks_tag: Option<Word> = None;
    let mut from_cue = |c: &SoundCue| {
        asks.push(word_of_cue(c, era, level.mission_id, (now * 7.0) as u32, &palette));
        if is_oil_shot(c) && !m.flame_tag {
            // the player learns the rule once per level: bullets do not light oil
            m.flame_tag = true;
            let tag = SoundCue { cue: CueId::Shout, pos: c.pos + Vec3::Y * 0.4, loud: 0.5, dur_s: 1.8, source: co_core::EntityId(u32::MAX), ..*c };
            asks_tag = Some(Word { text: "NEEDS A FLAME", ..word_of_cue(&tag, era, level.mission_id, 0, &palette) });
        }
    };
    for c in cues.read() {
        from_cue(c);
    }
    // ---- QA: `CO_FX_CUE=boom@2,step@5:0.3`
    let tests = m.tests.get_or_insert_with(|| std::env::var("CO_FX_CUE").map(|v| parse_cues(&v)).unwrap_or_default());
    if let Some((_, pt, aim, _)) = pl {
        let eye = pt.translation() + Vec3::Y * 1.5;
        let to = aim.target_point - eye;
        let app = time.elapsed_secs();
        for &(cue, _, loud) in tests.iter().filter(|t| app >= t.1) {
            let mut pos = eye + to.normalize_or(Vec3::NEG_Z) * to.length().clamp(1.0, 5.0) + Vec3::Y * 0.3;
            let floor = cue.sound().place == Place::Floor;
            if floor {
                let side = pt.rotation() * Vec3::new(0.8, 0.0, -1.0);
                pos = pt.translation() + side;
                pos.y = solids.ground_height(pos.x, pos.z, pos.y + 0.4);
            }
            let surface = solids.surface_at(pos.x, pos.z, pos.y + 0.1);
            from_cue(&SoundCue { cue, pos, normal: None, vel: Vec3::ZERO, loud, dur_s: 0.0, surface, source: if cue == CueId::Step { co_core::EntityId(4_000_000) } else { pl.map_or(co_core::EntityId(u32::MAX), |p| p.0.id) }, hold: None });
        }
        tests.retain(|t| app < t.1);
    }
    let log = m.log.get_or_insert_with(|| std::env::var("CO_FX_LOG").ok().and_then(|p| std::fs::File::create(p).ok())).take();
    let mut log = log;
    let scene = Scene { now, cam: cam_pos, ear, pid, weather: env.noise_floor, era, solids: &solids, guards: ears, speeds, paper: palette.paper };
    for w in asks.drain(..) {
        m.asked += 1;
        let (cue, text, loud, pos, src, surface) = (w.cue, w.text, w.loud, w.pos, w.src, w.surface);
        let why = m.ask(st, &scene, w);
        if let (Some(f), true) = (log.as_mut(), why != "held") {
            let new = st.words.iter().filter(|x| x.active && x.pos == pos && x.cue == cue && x.age == 0.0).last();
            let d = pos.distance(cam_pos);
            // The cap height at 1080 rows and 52 degrees, so that runs compare whatever the window or the aim zoom.
            let px = if why == "drawn" { new.map_or(0.0, |x| x.g.cap(cue.unwrap_or(CueId::Small), d, 0.4877, 1080.0)) } else { 0.0 };
            let (n, q, heard, k) = (m.floor, new.map_or(0.0, |x| x.g.q), new.is_some_and(|x| x.g.heard), new.map_or(0.0, |x| x.g.k));
            let own = src.is_some() && src == pid;
            let _ = writeln!(f, "{{\"t\":{:.3},\"cue\":\"{cue:?}\",\"text\":\"{}\",\"own\":{own},\"src\":{},\"surface\":\"{surface:?}\",\"loud\":{:.4},\"floor\":{n:.4},\"q\":{q:.3},\"k\":{k:.3},\"d\":{d:.2},\"cap1080\":{px:.1},\"heard\":{heard},\"why\":\"{why}\"}}", now, new.map_or(text.to_string(), |x| x.g.l.text()), src.map_or(-1, |v| v as i64), if loud > 0.0 { loud } else { cue.map_or(0.0, |c| c.sound().loud) });
        }
    }
    m.log = Some(log);
    st.asks = asks;
    // asked for next frame, after the word of the round itself
    st.asks.extend(asks_tag);
    // ---- a voice stays with its mouth
    for x in st.words.iter_mut().filter(|x| x.active && matches!(x.cue, Some(CueId::Shout | CueId::Growl))) {
        if let Some(g) = ears.iter().find(|g| Some(g.0) == x.src) {
            x.pos = g.1;
        }
    }
    // ---- a lasting sound nobody confirms any more has stopped
    for x in st.words.iter_mut().filter(|x| x.active && x.g.l.open && x.age - x.g.kept > 0.12f32.max(2.5 * time.delta_secs())) {
        let (age, cut) = (x.age, x.cue == Some(CueId::Tick) && x.g.left_s > 0.2);
        x.g.l.close(age, cut);
    }
    m.us = t0.elapsed().as_secs_f32() * 1e6;
}

/// `boom@2,step@5:0.3`: names are the owner's words or `CueId` names.
fn parse_cues(v: &str) -> Vec<(CueId, f32, f32)> {
    let one = |it: &str| {
        let (name, rest) = it.trim().split_once('@')?;
        let (t, l) = rest.split_once(':').unwrap_or((rest, "0"));
        let cue = onoma::OWNER.iter().find(|o| o.0 == name).map(|o| o.1).or(match name {
            "step" => Some(CueId::Step),
            "shout" => Some(CueId::Shout),
            "growl" => Some(CueId::Growl),
            "door" => Some(CueId::Door),
            "oil" => Some(CueId::Liquid),
            "flame" => Some(CueId::Flame),
            _ => None,
        })?;
        Some((cue, t.parse().ok()?, l.parse().ok()?))
    };
    v.split(',').filter_map(one).collect()
}

// ---------------------------------------------------------------- which word, which cue (today's words stay the second variant)

/// Every second time the owner's word, else today's; today's only while the row is off.
fn or_canon(st: &FxState, cue: CueId, today: &'static str, seed: u32) -> &'static str {
    match st.era {
        Some(e) if st.g1 && seed % 2 == 0 => onoma::canon(cue, e.index(), 0).unwrap_or(today),
        _ => today,
    }
}

/// Gunshot: big slow guns say BLAM, the rest keep their era word; a silencer says PFFFT.
pub struct ShotWord {
    pub text: Option<&'static str>,
    pub cue: CueId,
    pub loud: f32,
}

impl ShotWord {
    pub fn new(st: &FxState, class: super::WClass, name: &str, suppressed: bool, loudness: f32, seed: u32) -> Self {
        use super::WClass::*;
        let era = st.era.map_or(0, |e| e.index());
        let quiet = suppressed || class == Crossbow;
        let launcher = name.to_lowercase().contains("launcher");
        let text = match class {
            _ if !st.g1 || launcher => None,
            _ if suppressed => onoma::canon(CueId::SoftShot, era, seed),
            Revolver | Shotgun => onoma::canon(CueId::Shot, era, 0),
            _ => None,
        };
        // The numbers of `WeaponDef::loudness`, which its `Noise` carries.
        Self { text, cue: if quiet { CueId::SoftShot } else { CueId::Shot }, loud: match (suppressed, class) {
            (true, Crossbow) => loudness * 0.15,
            (true, _) => loudness.min(co_combat::weapons::SILENCED_LOUDNESS),
            _ => loudness,
        } }
    }
}

/// Bullet on a surface: thin steel rings TING, thick steel BONG, water BLOOP, small glass TINK, the rest today's word.
pub fn impact_word(st: &FxState, m: MaterialId, today: &'static str, seed: u32) -> (CueId, &'static str) {
    use MaterialId as M;
    let own = st.g1 && seed % 2 == 0;
    match m {
        M::SheetMetal => (CueId::Metal, or_canon(st, CueId::Metal, today, seed)),
        M::Steel => (CueId::Metal, or_canon(st, CueId::Drum, today, seed)),
        M::Glass | M::Ice => (CueId::Glass, if own { "T(I)NK" } else { today }),
        M::Water => (CueId::Thud, or_canon(st, CueId::Bubble, today, seed)),
        _ => (CueId::Thud, today),
    }
}

/// Loudness of a bullet strike: 0.35 for a pistol round, 0.8 for a rifle.
pub fn impact_loudness(_cue: CueId, energy_j: f32) -> f32 {
    (0.35 * (energy_j.max(1.0) / 500.0).sqrt()).clamp(0.25, 0.8)
}

pub fn blast_word(st: &FxState, today: &'static str, seed: u32) -> &'static str {
    or_canon(st, CueId::Blast, today, seed)
}

/// A piece of the set breaks: SHRACK for wood and metal, CRASH for the rest.
pub fn broken_word(st: &FxState, m: MaterialId, today: &'static str, seed: u32) -> (CueId, &'static str) {
    use MaterialId as M;
    let cue = if matches!(m, M::Wood | M::Plywood | M::Steel | M::SheetMetal) { CueId::Tear } else { CueId::Crash };
    (cue, or_canon(st, cue, today, seed))
}

/// Cue and word of a wave-5 event.
pub fn cue_of_sfx(st: &FxState, ev: comic::Sfx, today: &'static str, seed: u32) -> (CueId, &'static str) {
    use comic::Sfx as S;
    let cue = match ev {
        S::Explosion => CueId::Blast,
        S::Kick => CueId::Kick,
        S::GlassBreak => CueId::Glass,
        S::GlassCrunch => CueId::Crunch,
        S::Fire | S::Smoke => CueId::Flame,
        S::RobotPart => CueId::Tear,
        S::Hiss => CueId::Hiss,
        S::Menace | S::Windup => CueId::Menace,
        S::MagDrop => CueId::Small,
        _ => CueId::Thud,
    };
    let word = match ev {
        S::GlassBreak => CueId::Crash,
        _ => cue,
    };
    (cue, or_canon(st, word, today, seed))
}

/// One foot on the ground: today's word (row G2 brings the word of the ground).
pub fn ask_step(st: &mut FxState, solids: &WorldSolids, pos: Vec3, loud: f32, src: u32, ink: Color, paper: Color) {
    let i = st.last_step.iter().position(|(s, _)| *s == src).unwrap_or_else(|| {
        st.last_step.push((src, 0.0));
        st.last_step.len() - 1
    });
    // With G1 on the second field only tells left (0) from right (1).
    st.last_step[i].1 = 1.0 - st.last_step[i].1;
    let right = st.last_step[i].1 > 0.5;
    let surface = solids.surface_at(pos.x, pos.z, pos.y + 0.1);
    st.steps_words += 1;
    let (n, era) = (st.steps_words as u32, st.era.unwrap_or_default());
    let (text, fam) = if st.g2 {
        let (t, f) = onoma::step_word(surface, era.index(), right, n / 8);
        (t, Some(f))
    } else {
        (comic::era_word(era, comic::Sfx::Footstep, n / 8), None)
    };
    st.say(Word { text, cue: Some(CueId::Step), loud, src: Some(src), surface, fam, pos: pos + Vec3::Y * 0.12, color: ink, shadow: paper, tilt: 0.1, shooter: u32::MAX, ..default() });
}

// ---------------------------------------------------------------- the UI-text renderer (fallback of `LetterPass`)

/// Cap height of our lettering fonts as a share of the font size.
pub const CAP_OF_FONT: f32 = 0.70;
/// Width of the text node: a word never wraps.
pub const UI_W: f32 = 2400.0;

/// The colour of a word nobody but the reader knows of: soft pencil.
pub fn pencil() -> Color {
    Color::srgb(0.36, 0.40, 0.48)
}

/// Age the words and size them for this frame. Returns the share of the page under (danger, the rest) and the factor that
/// keeps the rest inside the cap. While the game is paused (`still`) a word waits; under load it still leaves on time.
pub fn age_words(st: &mut FxState, m: &LetterMind, dt: f32, still: bool, tan: f32, eye: Vec3, scr: Vec2) -> (f32, f32, f32) {
    let (mut area, mut danger) = (0.0, 0.0);
    for w in st.words.iter_mut().filter(|w| w.active) {
        w.age += if still { 0.0 } else { dt.min(0.25) };
        if w.g.l.dead(w.age) {
            w.active = false;
            continue;
        }
        let px = w.g.cap(w.cue.unwrap_or(CueId::Small), w.pos.distance(eye), tan, scr.y);
        // a word on the ground never swells because the camera runs over it: the sound did not get louder
        if w.g.place == Place::Floor && w.g.px0 <= 0.0 {
            w.g.px0 = px;
        }
        w.g.px = if w.g.place == Place::Floor { px.min(w.g.px0) } else { px };
        let half = half_box(w, w.g.px);
        *(if w.g.voice == Voice::Danger { &mut danger } else { &mut area }) += 4.0 * half.x * half.y / (scr.x * scr.y);
    }
    let blast = m.blast_t > 0.0 && st.clock - m.blast_t < onoma::budget::BLAST_AREA_S;
    (danger, area, onoma::area_fit(danger, area, blast))
}

/// Write the living words into the pooled text nodes. Returns (shown, crisp).
#[allow(clippy::too_many_arguments)]
pub fn ui_words(st: &mut FxState, fit: f32, hidden: bool, muted: bool, cam: Option<(&Camera, &GlobalTransform)>, scr: Vec2, ry: f32, nodes: &mut super::WordQ, p: &Palette) -> (u32, u32) {
    (st.words_pushed, st.words_in_centre) = (0, 0);
    let cam_pos = cam.map_or(Vec3::ZERO, |c| c.1.translation());
    let mut shown = (0u32, 0u32);
    for (slot, mut node, mut text, mut font, mut color, mut shadow, mut vis, mut tf) in nodes.iter_mut() {
        let Some(w) = st.words.get_mut(slot.0) else { continue };
        let on_screen = match (w.active && !hidden && !(muted && w.g.voice != Voice::Danger), cam) {
            (true, Some((c, g))) => {
                let at = w.pos + if w.g.place == Place::Air { Vec3::Y * 0.25 * w.age.min(1.0) } else { Vec3::ZERO };
                let front = (at - g.translation()).dot(g.forward().as_vec3()) > 0.3;
                if front { c.world_to_viewport(g, at).ok() } else { None }
            }
            _ => None,
        };
        let Some(s) = on_screen else {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        };
        if w.shot && !w.seen {
            w.seen = true;
            st.bursts_worded += 1;
        }
        let k = if w.g.voice == Voice::Danger { 1.0 } else { fit };
        let want = w.g.px * k / CAP_OF_FONT;
        if w.dirty {
            w.dirty = false;
            w.g.font = want.clamp(10.0, 420.0).round();
            font.font_size = w.g.font;
            shadow.offset = Vec2::ZERO;
            node.width = Val::Px(UI_W);
        }
        // The letters written so far (a danger word becomes a plain sign with its distance when lettering is off).
        let lower = st.era == Some(comic::Era::GraphicNovel);
        let mut t = String::with_capacity(24);
        if muted {
            t = format!("! {:.0} m", w.pos.distance(cam_pos));
        } else {
            t.extend((0..w.g.l.len).filter(|&i| w.g.l.written(i, w.age)).map(|i| if lower { w.g.l.ch[i].to_lowercase().next().unwrap_or(' ') } else { w.g.l.ch[i] }));
        }
        if text.0 != t {
            text.0 = t;
        }
        // Crisp ink when a guard heard it, pencil otherwise; behind a wall the page shows through the letters.
        let crisp = w.g.heard || w.g.voice == Voice::Danger;
        let fill = if w.g.behind { p.paper } else { w.color };
        if color.0 != fill {
            color.0 = fill;
        }
        if shadow.color.alpha() > 0.0 {
            shadow.color = Color::NONE;
        }
        let pop = w.g.l.letter(w.g.l.len.saturating_sub(1), w.age).map_or(1.0, |l| l.0).max(1.0) * (1.0 - w.g.l.exit01(w.age));
        let scale = want / w.g.font * pop;
        let half = half_box(w, w.g.px * k);
        let shift = Vec2::Y * scr.y * (0.5 - ry);
        // A word whose sound is on the page stays on the page.
        let edge = scr * 0.012 + half;
        let s = s.clamp(edge.min(scr * 0.5), (scr - edge).max(scr * 0.5));
        let (sc, moved) = super::keep_out_of_centre(s + shift, half, scr);
        st.words_pushed += moved as u32;
        st.words_in_centre += super::in_centre(sc, half, scr) as u32;
        let s = sc - shift;
        node.left = Val::Px(s.x - UI_W * 0.5);
        node.top = Val::Px(s.y - w.g.font * 0.6);
        tf.scale = Vec3::splat(scale.max(0.001));
        tf.rotation = Quat::from_rotation_z(w.tilt);
        shown.0 += 1;
        shown.1 += crisp as u32;
        if *vis != Visibility::Visible {
            *vis = Visibility::Visible;
        }
    }
    shown
}

/// Half size of the word box for a cap height, logical px.
pub fn half_box(w: &Word, cap: f32) -> Vec2 {
    Vec2::new(0.40 * cap * w.g.l.len.max(1) as f32, 0.62 * cap)
}

/// Contour of a word: (width factor, colour). Heavy ink = heard, thin pencil = nobody but you.
pub fn contour(w: &Word) -> (f32, Color) {
    if w.g.heard || w.g.voice == Voice::Danger { (1.0, w.shadow) } else { (0.45, pencil()) }
}

pub fn publish(st: &FxState, m: &mut LetterMind, area_pct: f32, shown: (u32, u32), tel: &mut Telemetry) {
    let live = || st.words.iter().filter(|w| w.active && !w.g.thrown);
    let n = |v: Voice| live().filter(|w| w.g.voice == v).count() as f64;
    let letters: usize = live().map(|w| w.g.l.len).sum();
    m.peak = [m.peak[0].max(live().count() as u32), m.peak[1].max(letters as u32)];
    for (k, v) in [
        ("words_danger", n(Voice::Danger)),
        ("words_action", n(Voice::Action)),
        ("words_mood", n(Voice::Mood)),
        ("words_live", live().count() as f64),
        ("words_live_max", m.peak[0] as f64),
        ("glyphs_live", letters as f64),
        ("fx_glyph_pool_peak", m.peak[1] as f64),
        ("words_area_pct", area_pct as f64),
        ("words_shown", shown.0 as f64),
        ("words_shown_crisp", shown.1 as f64),
        ("words_asked", m.asked as f64),
        ("words_drawn", m.drawn as f64),
        ("words_covered", m.covered as f64),
        ("words_unheard", m.unheard as f64),
        ("words_refused", m.refused as f64),
        ("words_evicted", m.evicted as f64),
        ("words_merged", m.merged as f64),
        ("words_steps_drawn", m.steps_drawn as f64),
        ("words_steps_covered", m.steps_covered as f64),
        ("words_crisp", m.crisp as f64),
        ("words_pencil", m.pencil as f64),
        ("words_ticks", m.ticks as f64),
        ("brass_words", st.brass_words as f64),
        ("fx_noise_floor", m.floor as f64),
        ("fx_letters_us", m.us as f64),
    ] {
        tel.set(k, v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use co_core::Aabb;

    fn wall() -> WorldSolids {
        let mut w = WorldSolids::default();
        w.solids.push(Solid { aabb: Aabb::new(Vec3::new(-20.0, 0.0, -5.2), Vec3::new(20.0, 4.0, -5.0)), material: MaterialId::Concrete, chunk: u32::MAX, alive: true, entity: None, surface: Surface::Stone });
        w
    }

    fn scene<'a>(solids: &'a WorldSolids, guards: &'a [(u32, Vec3)]) -> Scene<'a> {
        Scene { now: 1.0, cam: Vec3::new(0.0, 1.8, 3.5), ear: Vec3::new(0.0, 1.6, 0.0), pid: Some(1), weather: 0.02, era: comic::Era::Pulp, solids, guards, speeds: &[(1, 3.0)], paper: Color::WHITE }
    }

    fn page() -> (FxState, LetterMind) {
        let st = FxState { words: vec![Word::default(); super::super::MAX_WORDS], g1: true, era: Some(comic::Era::Pulp), ..default() };
        (st, LetterMind { floor: 0.02, ..default() })
    }

    fn step(loud: f32) -> Word {
        Word { text: "TAP", cue: Some(CueId::Step), loud, src: Some(1), ..default() }
    }

    #[test]
    fn ink_is_crisp_only_if_a_guard_heard_it() {
        let open = WorldSolids::default();
        let r = co_ai::audible_radius(0.30);
        for (d, want) in [(r * 0.5, true), (r * 0.95, true), (r * 1.2, false)] {
            let guards = [(7, Vec3::new(d, 1.6, 0.0))];
            let (mut st, mut m) = page();
            assert_eq!(m.ask(&mut st, &scene(&open, &guards), step(0.30)), "drawn");
            assert_eq!(st.words[0].g.heard, want, "guard at {d:.1} of {r:.1} m");
            assert_eq!((m.crisp, m.pencil), (want as u64, !want as u64));
        }
        // the wall between them counts as it does for the guard
        let (w, guards) = (wall(), [(7, Vec3::new(0.0, 1.6, -r * 0.7))]);
        let (mut st, mut m) = page();
        m.ask(&mut st, &scene(&w, &guards), step(0.30));
        assert!(!st.words[0].g.heard && contour(&st.words[0]).0 < 0.5);
        // nobody there: pencil, even for a shot
        let (mut st, mut m) = page();
        m.ask(&mut st, &scene(&open, &[]), Word { text: "BL(A)M", cue: Some(CueId::Shot), loud: 0.9, src: Some(1), ..default() });
        assert!(!st.words[0].g.heard);
    }

    #[test]
    fn gunfire_covers_steps_but_never_shots_or_impacts() {
        let open = WorldSolids::default();
        let (mut st, mut m) = page();
        m.fire.add(0.7, 1.0);
        m.floor = m.fire.floor(0.02);
        let s = scene(&open, &[]);
        assert_eq!(m.ask(&mut st, &s, step(0.30)), "covered");
        assert_eq!(m.ask(&mut st, &s, Word { text: "BL(A)M", cue: Some(CueId::Shot), loud: 0.7, src: Some(1), ..default() }), "drawn");
        assert_eq!(m.ask(&mut st, &s, Word { text: "POC", cue: Some(CueId::Thud), loud: 0.35, src: Some(u32::MAX), pos: Vec3::X * 6.0, ..default() }), "drawn");
        // in a fight the page has no room for mood at all
        m.floor = 0.02;
        m.fight = true;
        assert_eq!(m.ask(&mut st, &s, step(0.30)), "no room");
    }

    #[test]
    fn a_burst_is_one_word_and_a_blast_told_twice_is_one_blast() {
        let open = WorldSolids::default();
        let s = scene(&open, &[]);
        let (mut st, mut m) = page();
        let shot = |burst| Word { text: "BUDDA!", cue: Some(CueId::Shot), loud: 0.7, src: Some(1), burst, auto: true, ..default() };
        m.ask(&mut st, &s, shot(false));
        for k in 1..30 {
            st.words[0].age = k as f32 * 0.07;
            assert_eq!(m.ask(&mut st, &s, shot(true)), "burst");
        }
        assert_eq!((st.words.iter().filter(|w| w.active).count(), st.words[0].g.l.len), (1, 12));
        let blast = Word { text: "B(OO)M", cue: Some(CueId::Blast), loud: 1.5, pos: Vec3::X * 9.0, ..default() };
        assert_eq!((m.ask(&mut st, &s, blast.clone()), m.ask(&mut st, &s, blast)), ("drawn", "merged"));
        // one crate tells its end twice (the crate, then what it is made of): one word, also with another spelling
        let torn = |text, x: f32| Word { text, cue: Some(CueId::Tear), pos: Vec3::X * x, ..default() };
        assert_eq!((m.ask(&mut st, &s, torn("SHR(A)CK", 4.0)), m.ask(&mut st, &s, torn("KRAKK!", 4.3))), ("drawn", "merged"));
        // the burst goes on into the same crate: still the first word. Another crate has its own
        if let Some(x) = st.words.iter_mut().find(|x| x.active && x.cue == Some(CueId::Tear)) {
            x.age = 0.4;
        }
        assert_eq!((m.ask(&mut st, &s, torn("SHR(A)CK", 4.5)), m.ask(&mut st, &s, torn("SHR(A)CK", 9.0))), ("merged", "drawn"));
    }

    #[test]
    fn a_wall_hollows_the_letters_of_what_is_behind_it() {
        let w = wall();
        let s = scene(&w, &[]);
        let (mut st, mut m) = page();
        let door = |x: f32| Word { text: "KLAK", cue: Some(CueId::Door), loud: 0.6, pos: Vec3::new(x, 1.0, -8.0), ..default() };
        assert_eq!(m.ask(&mut st, &s, door(0.0)), "drawn");
        assert!(st.words[0].g.behind);
        assert_eq!((m.ask(&mut st, &s, door(3.0)), m.ask(&mut st, &s, door(6.0))), ("drawn", "walls"), "two at most");
    }

    #[test]
    fn the_bomb_says_tic_toc_faster_and_larger() {
        let open = WorldSolids::default();
        let run = |left: f32, r: f32| {
            let (mut st, mut m) = page();
            let (mut said, mut size, mut t) = (vec![], 0.0f32, 0.0);
            while t < 6.0 {
                let mut s = scene(&open, &[]);
                s.now = 1.0 + t;
                let w = Word { text: "TIC", cue: Some(CueId::Tick), dur: left, hold: Some(9), pos: s.ear + Vec3::NEG_Z * r, ..default() };
                if m.ask(&mut st, &s, w) == "drawn" {
                    let x = st.words.iter().find(|x| x.active && !x.g.thrown && x.age == 0.0).unwrap();
                    said.push(x.g.l.text());
                    size = x.g.cap(CueId::Tick, 99.0, 0.4877, 1080.0);
                }
                for x in st.words.iter_mut().filter(|x| x.active) {
                    x.age += 1.0 / 60.0;
                    x.active = !x.g.l.dead(x.age);
                }
                t += 1.0 / 60.0;
            }
            (said, size)
        };
        let (far, near, late) = (run(60.0, 25.0), run(60.0, 1.5), run(5.0, 1.5));
        assert_eq!(&far.0[..4], ["TIC", "TOC", "TIC", "TOC"]);
        assert!((6..=7).contains(&far.0.len()) && late.0.len() > 11, "{} {}", far.0.len(), late.0.len());
        assert!((far.1 - 18.0).abs() < 0.5 && near.1 > far.1 * 3.0 && late.1 > near.1 * 1.5, "{} {} {}", far.1, near.1, late.1);
        assert!(run(60.0, 50.0).0.is_empty());
    }

    #[test]
    fn a_burning_puddle_speaks_once_per_three_metres_and_two_seconds() {
        let open = WorldSolids::default();
        let (mut st, mut m) = page();
        let mut said = 0;
        for k in 0..18 {
            let mut s = scene(&open, &[]);
            s.now = 1.0 + k as f32 * 0.1;
            let w = Word { text: "FW(OO)SH", cue: Some(CueId::Flame), loud: 0.4, pos: Vec3::X * (k as f32 * 1.1), ..default() };
            said += (m.ask(&mut st, &s, w) != "merged") as u32;
        }
        assert_eq!(said, 6, "19 m of fire in 1.8 s");
        let mut s = scene(&open, &[]);
        s.now = 9.0;
        // seven seconds later the old words have long left the page
        st.words.iter_mut().for_each(|w| w.active = false);
        assert_ne!(m.ask(&mut st, &s, Word { text: "FW(OO)SH", cue: Some(CueId::Flame), loud: 0.4, ..default() }), "merged");
    }

    #[test]
    fn qa_cues_parse() {
        assert_eq!(parse_cues("boom@2, step@5:0.3,nope@1"), vec![(CueId::Blast, 2.0, 0.0), (CueId::Step, 5.0, 0.3)]);
    }
}
