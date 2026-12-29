//! Row G2: what the ground keeps and says. Prints in snow (LETTER-12), brass by floor (LETTER-13), the word of a gust (LETTER-6).
//! A print is evidence: `Prints::near` tells who made it, when, and where the toes point (offer to BRAIN, not used yet).
//! QA: `CO_FX_GUST=<s>` = a gust of 12 m/s at that time. Telemetry `prints_made`, `prints_live`, `prints_drawn`, `prints_left`, `brass_words`.
use super::page::{hash01, lin};
use super::{FxState, Word};
use crate::plugins::letter_pass::{LetterFrame, Mark, K_PRINT};
use crate::state::*;
use bevy::prelude::*;
use co_core::events::NoiseKind;
use co_core::onoma;
use co_core::{CueId, GameEvent, Ray, Surface};
use std::collections::VecDeque;

/// Prints kept: the agent's own, everybody else's.
pub const KEEP: [usize; 2] = [160, 352];
/// Falling snow closes a print in the open in this time.
pub const FILL_S: f32 = 240.0;
pub const SEEN_M: f32 = 32.0;
/// Box of the drawing round a 0.29 x 0.105 m sole.
/// drawn 1.25 x life, as an inker does with whatever the reader must find.
const BOX: Vec2 = Vec2::new(0.21, 0.425);

#[derive(Clone, Copy, Debug)]
pub struct Print {
    pub pos: Vec3,
    /// Where the toes point.
    pub toe: Vec3,
    pub right: bool,
    pub owner: u32,
    pub t: f32,
    /// 0.35 (sneak) .. 1 (landing).
    pub depth: f32,
    /// Under a roof nothing fills it.
    pub open: bool,
}

#[derive(Resource, Default)]
pub struct Prints {
    pub ring: [VecDeque<Print>; 2],
    pub made: u64,
    pub left: u64,
}

impl Prints {
    pub fn add(&mut self, own: bool, p: Print) {
        let k = !own as usize;
        if self.ring[k].len() >= KEEP[k] {
            self.ring[k].pop_front();
        }
        self.ring[k].push_back(p);
        self.made += 1;
        self.left += !p.right as u64;
    }
    /// Youngest print of somebody else than `not` within `r` metres.
    pub fn near(&self, at: Vec3, r: f32, not: u32) -> Option<&Print> {
        self.ring.iter().flatten().filter(|p| p.owner != not && p.pos.distance_squared(at) < r * r).max_by(|a, b| a.t.total_cmp(&b.t))
    }
}

pub fn is_snow(s: Surface) -> bool {
    matches!(s, Surface::PackedSnow | Surface::FreshSnow)
}

/// Depth 0..1 from the loudness of the step: a sneak leaves 12 mm, a landing 35 mm.
pub fn depth01(loud: f32) -> f32 {
    (0.35 + 0.65 * (loud / 0.42).sqrt()).clamp(0.35, 1.0)
}

/// Left or right foot, from where it stands beside the body, and the way of the toes (7 degrees out).
pub fn foot_of(foot: Vec3, body: Vec3, heading: Vec3) -> (bool, Vec3) {
    let h = heading.with_y(0.0).normalize_or(Vec3::NEG_Z);
    let right = Vec3::new(-h.z, 0.0, h.x);
    let is_right = (foot - body).dot(right) >= 0.0;
    let out = 7f32.to_radians() * if is_right { 1.0 } else { -1.0 };
    (is_right, h * out.cos() + right * out.sin())
}

type Walkers<'w, 's> = Query<'w, 's, (&'static Actor, &'static GlobalTransform, &'static Kinematics, Option<&'static Player>)>;

#[allow(clippy::too_many_arguments)]
pub fn snow_prints(
    st: Res<FxState>,
    mut prints: ResMut<Prints>,
    mut sim: EventReader<SimEvent>,
    walkers: Walkers,
    solids: Res<WorldSolids>,
    env: Res<Environment>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    suns: Query<&GlobalTransform, With<DirectionalLight>>,
    res: (Res<Palette>, Res<LevelInfo>),
    mut frame: ResMut<LetterFrame>,
    mut tel: ResMut<Telemetry>,
) {
    if !st.g2 {
        sim.clear();
        return;
    }
    let now = st.clock;
    for e in sim.read() {
        let GameEvent::Noise { pos, loudness, kind: NoiseKind::Footstep | NoiseKind::Landing, source } = &e.0 else { continue };
        if !is_snow(solids.surface_at(pos.x, pos.z, pos.y + 0.1)) {
            continue;
        }
        let Some((_, gt, k, player)) = walkers.iter().find(|w| w.0.id == *source) else { continue };
        let v = k.velocity.with_y(0.0);
        let heading = if v.length() > 0.3 { v } else { gt.forward().as_vec3() };
        let (right, toe) = foot_of(*pos, gt.translation(), heading);
        let open = solids.raycast(&Ray::new(*pos + Vec3::Y * 0.3, Vec3::Y), 25.0).is_none();
        prints.add(player.is_some(), Print { pos: *pos, toe, right, owner: source.0, t: now, depth: depth01(*loudness), open });
    }
    let mut drawn = 0;
    if let (Ok(c), true) = (cam.single(), st.pass) {
        let (eye, fwd) = (c.translation(), c.forward().as_vec3());
        let sun = suns.iter().next().map_or(Vec3::new(0.5, 0.7, 0.5), |s| -s.forward().as_vec3());
        let (p, level) = (&res.0, &res.1);
        let mut snow = lin(p.paper);
        if level.is_night {
            // the page of a night is blue: snow is never brighter than the moon makes it
            snow = [snow[0] * 0.34, snow[1] * 0.42, snow[2] * 0.60, 1.0];
        }
        let fills = matches!(env.weather, co_world::Weather::Snow | co_world::Weather::Storm);
        for q in prints.ring.iter().flatten() {
            let to = q.pos - eye;
            if to.dot(fwd) < 0.2 || to.length_squared() > SEEN_M * SEEN_M {
                continue;
            }
            let filled = if fills && q.open { ((now - q.t) / FILL_S).clamp(0.0, 1.0) } else { 0.0 };
            if filled >= 1.0 {
                continue;
            }
            let side = Vec3::new(-q.toe.z, 0.0, q.toe.x);
            let light = sun.dot(q.toe).atan2(sun.dot(side));
            // at night a print is 1.2 x larger again: the dots of the snow are as large as its heel
            let grow = if level.is_night { 1.2 } else { 1.0 };
            let seed = hash01(q.owner, (q.t * 100.0) as u32);
            frame.marks.push(Mark {
                fill: snow,
                line: lin(p.ink),
                a: [q.depth, filled, 0.0, K_PRINT],
                b: [seed, 0.10, level.is_night as u8 as f32, light],
                ..Mark::flat(q.pos.with_y(q.pos.y + 0.012), side * BOX.x * 0.5 * grow, q.toe * BOX.y * 0.5 * grow)
            });
            drawn += 1;
        }
    }
    for (k, v) in [("prints_made", prints.made as f64), ("prints_left", prints.left as f64), ("prints_live", (prints.ring[0].len() + prints.ring[1].len()) as f64), ("prints_drawn", drawn as f64)] {
        tel.set(k, v);
    }
}

/// A shell touched the floor: (place, floor, which contact 0.., shooter).
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub pos: Vec3,
    pub floor: Surface,
    pub k: u8,
    pub src: u32,
}

/// The contacts of this frame as words: one ring of small words per half second, each contact smaller than the last.
pub fn brass_words(st: &mut FxState, p: &Palette) {
    let now = st.clock;
    for c in std::mem::take(&mut st.contacts) {
        let k = (c.k as usize).min(2);
        let text = onoma::casing_word(c.floor, k as u32);
        if text.is_empty() || now - st.brass_t[k] < 0.5 {
            continue;
        }
        st.brass_t[k] = now;
        st.brass_words += 1;
        let loud = onoma::casing_loudness(c.floor) * 0.6f32.powi(k as i32);
        st.say(Word { text, cue: Some(CueId::Casing), loud, src: Some(c.src), surface: c.floor, pos: c.pos + Vec3::Y * 0.06, color: p.accents[1], shadow: p.ink, tilt: 0.12, shooter: u32::MAX, ..default() });
    }
}

/// One word per gust, strung on the wind: it is written thin when the front is on its way, fills when it reaches the reader,
/// and its vowels grow while it blows.
#[derive(Default)]
pub struct Gust {
    id: Option<i64>,
    pos: Vec3,
    last: f32,
}

pub const GUST_MIN: f32 = 6.0;

pub fn gust_word(time: Res<Time>, mut g: Local<Gust>, mut st: ResMut<FxState>, env: Res<Environment>, cam: Query<&GlobalTransform, With<MainCamera>>, solids: Res<WorldSolids>, p: Res<Palette>, mut qa: Local<Option<f32>>) {
    if !st.g2 {
        return;
    }
    let Ok(c) = cam.single() else { return };
    let test = *qa.get_or_insert_with(|| std::env::var("CO_FX_GUST").ok().and_then(|v| v.parse().ok()).unwrap_or(-1.0));
    let app = time.elapsed_secs();
    let forced = test > 0.0 && (test..test + 3.0).contains(&app);
    let (eye, now) = (c.translation(), st.clock);
    let dir = if env.wind.dir.length_squared() > 0.1 { env.wind.dir.with_y(0.0).normalize_or(Vec3::X) } else { Vec3::X };
    let ahead = c.forward().as_vec3().with_y(0.0).normalize_or(Vec3::NEG_Z);
    let place = if g.id.is_some() { g.pos } else { eye + ahead * 13.0 - dir * 4.0 + Vec3::Y * 1.6 };
    let (s, id) = if forced { (((app - test) / 3.0 * std::f32::consts::PI).sin(), i64::MAX) } else { env.gust(place) };
    let speed = if forced { 12.0 } else { env.wind.peak };
    let blows = s > 0.12 && speed > GUST_MIN;
    match g.id {
        None if blows && (g.last == 0.0 || now - g.last > 6.0) => {
            // never inside a wall
            let v = place - eye;
            let d = solids.raycast(&Ray::new(eye, v.normalize_or(ahead)), v.length()).map_or(v.length(), |(_, h)| (h.t_enter - 0.6).max(3.0));
            (g.id, g.pos, g.last) = (Some(id), eye + v.normalize_or(ahead) * d, now);
        }
        Some(_) if !blows => {
            (g.id, g.last) = (None, now);
            return;
        }
        Some(_) => {
            g.pos += dir * 0.35 * speed * s * time.delta_secs();
        }
        _ => return,
    }
    let here = forced && s > 0.6 || env.gust(eye).0 > 0.12;
    let era = st.era.unwrap_or_default().index();
    let text = onoma::canon(CueId::Wind, era, 0).unwrap_or("W(OO)");
    let hold = Some(0x5749_0000 | (id as u32 & 0xFFFF));
    for w in st.words.iter_mut().filter(|w| w.active && w.cue == Some(CueId::Wind)) {
        w.g.filled |= here;
    }
    let pos = g.pos;
    st.say(Word { text, cue: Some(CueId::Wind), pos, hold, dir, color: p.paper, shadow: p.ink, shooter: u32::MAX, ..default() });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_leaves_left_and_right_in_turn() {
        for heading in [Vec3::NEG_Z, Vec3::X, Vec3::new(1.0, 0.0, 1.0)] {
            let h = heading.normalize();
            let r = Vec3::new(-h.z, 0.0, h.x);
            let mut p = Prints::default();
            for i in 0..28 {
                let body = h * (i as f32 * 0.72);
                let side = if i % 2 == 0 { -0.09 } else { 0.09 };
                let (right, toe) = foot_of(body + r * side, body, h);
                assert_eq!(right, i % 2 == 1);
                assert!((toe.angle_between(h).to_degrees() - 7.0).abs() < 0.1 && toe.dot(r).signum() == side.signum(), "toes point out");
                p.add(true, Print { pos: body, toe, right, owner: 1, t: i as f32, depth: 0.5, open: true });
            }
            assert_eq!((p.made, p.left), (28, 14));
        }
    }

    #[test]
    fn the_ring_forgets_the_oldest_and_never_the_agents_for_a_guards() {
        let mut p = Prints::default();
        let one = |owner: u32, t: f32| Print { pos: Vec3::X * t, toe: Vec3::X, right: true, owner, t, depth: 0.5, open: true };
        for i in 0..500 {
            p.add(false, one(7, i as f32));
        }
        p.add(true, one(1, 3.0));
        assert_eq!((p.ring[0].len(), p.ring[1].len()), (1, KEEP[1]));
        assert_eq!(p.near(Vec3::X * 3.0, 1.0, 7).map(|q| q.owner), Some(1), "a guard finds the agent's print, not his own");
        assert!(p.near(Vec3::X * 3.0, 1.0, 1).is_none(), "the old ones are gone");
        assert!(depth01(0.03) < depth01(0.3) && depth01(2.0) == 1.0);
    }
}
