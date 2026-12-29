//! Wave 8, lane PAINT: what the brush of the level, the room and the colour script hand to the shaders. Laws: `co_core::brush`.
//! Rows: P1 brush, room and colour script, P2 beams. QA: `CO_PAINT8_IN=<0..1>` forces the enclosure of the camera,
//! `CO_PAINT8_DANGER=<0..1>` the alarm, `CO_PAINT8_BEAM=x,y,z,tx,ty,tz` adds a searchlight to the PICTURE only.
use super::*;
use crate::plugins::water::DryBoxes;
use co_core::brush::{follow, hand_of, script_of, tint, BeamLaw, LitTone, RoomLaw, ScriptLaw, BRUSHES};

/// Beams drawn at once, nearest first.
pub const MAX_BEAMS: usize = 4;
/// Longest drawn beam, metres.
const REACH: f32 = 90.0;

fn var(k: &str) -> Vec<f32> {
    std::env::var(k).map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect()).unwrap_or_default()
}

/// QA switches, read once.
struct Qa {
    inside: Option<f32>,
    danger: Option<f32>,
    beam: Option<Beam>,
}
fn qa() -> &'static Qa {
    static Q: std::sync::OnceLock<Qa> = std::sync::OnceLock::new();
    Q.get_or_init(|| {
        let b = var("CO_PAINT8_BEAM");
        Qa {
            inside: var("CO_PAINT8_IN").first().copied(),
            danger: var("CO_PAINT8_DANGER").first().copied(),
            beam: (b.len() == 6).then(|| {
                let pos = Vec3::new(b[0], b[1], b[2]);
                Beam { pos, dir: (Vec3::new(b[3], b[4], b[5]) - pos).normalize_or(Vec3::NEG_Y), inner: 0.075, outer: 0.125, range: 60.0, on: true, dwell: 0.0, powered_by: None, operator: None }
            }),
        }
    })
}

/// How much inside the camera is. 0 with P1 off, so nothing of the room is drawn.
pub fn inside(e: &Enclosure) -> f32 {
    if w8_off("P1") { 0.0 } else { qa().inside.unwrap_or(e.camera).clamp(0.0, 1.0) }
}
/// Fog that is left.
pub fn fog_left(e: &Enclosure) -> f32 {
    RoomLaw::default().at(inside(e))[1]
}
/// Tone period of the page, x the old one.
pub fn tone_scale(level: u32, e: &Enclosure) -> f32 {
    if w8_off("P1") { 1.0 } else { BRUSHES[hand_of(level).brush].spacing * RoomLaw::default().at(inside(e))[0] }
}
pub fn tone_code(level: u32) -> f32 {
    if w8_off("P1") {
        return 0.0;
    }
    match hand_of(level).tone {
        LitTone::Dots => 0.0,
        LitTone::Hatch => 1.0,
        LitTone::Wash => 2.0,
        LitTone::Empty => 3.0,
    }
}
/// `InkPostSettings.k` and `.l`.
pub fn brush_uniform(level: u32) -> [Vec4; 2] {
    if w8_off("P1") {
        return [Vec4::ZERO; 2];
    }
    use co_world::Weather as W;
    let q = BRUSHES[hand_of(level).brush].legal();
    let sunless = co_world::CANON.iter().any(|c| c.0 == level && matches!(c.7, W::Rain | W::Storm | W::Fog));
    [Vec4::new(q.width, q.taper, q.dryness, q.opacity), Vec4::new(q.wobble, tone_code(level), sunless as u8 as f32, 0.0)]
}

/// What the guards do to the colours: noticing lifts a little, a fight or the siren fully.
pub fn danger_of(tel: &Telemetry, alarm: bool) -> f32 {
    let t = |k: &str| tel.counters.get(k).copied().unwrap_or(0.0) as f32;
    let fight: f32 = if t("ai_states_combat") > 0.0 || alarm { 1.0 } else if t("ai_states_alerted") > 0.0 { 0.7 } else if t("ai_states_searching") > 0.0 { 0.45 } else { 0.0 };
    qa().danger.unwrap_or(fight.max(0.3 * t("ai_max_awareness").clamp(0.0, 1.0)))
}

/// Length along the axis until middle and rim have met something: the drawing ends where the light does.
fn reach(solids: &WorldSolids, b: &Beam) -> f32 {
    let rot = Quat::from_rotation_arc(Vec3::NEG_Z, b.dir);
    let far = b.range.min(REACH);
    let mut len = 0.5f32;
    for i in 0..5 {
        let (s, c) = (i as f32 * 0.25 * std::f32::consts::TAU).sin_cos();
        let t = if i == 4 { 0.0 } else { b.outer.tan() * 0.9 };
        let dir = (rot * Vec3::new(c * t, s * t, -1.0)).normalize();
        // start outside the lamp's own glass
        let ray = co_core::Ray::new(b.pos + dir * 0.6, dir);
        let hit = solids.raycast(&ray, far).map_or(far, |h| h.1.t_enter).min(solids.ground_ray(&ray, far).map_or(far, |h| h.1.t_enter));
        len = len.max((hit + 0.6) * dir.dot(b.dir));
    }
    len.min(far)
}

/// The searchlights nearest to the eye: `[lens + length | axis + tan outer | inner share, strength, dwell, seed]`, and how many.
pub fn beam_uniform(beams: &Beams, solids: &WorldSolids, eye: Vec3, agent: Option<Vec3>, night: bool) -> ([Vec4; MAX_BEAMS * 3], usize) {
    let mut out = [Vec4::ZERO; MAX_BEAMS * 3];
    if w8_off("P2") {
        return (out, 0);
    }
    let mut near: [Option<(f32, &Beam)>; MAX_BEAMS] = [None; MAX_BEAMS];
    for b in beams.0.iter().chain(qa().beam.iter()).filter(|b| b.on && b.range > 0.5 && b.outer > 0.005 && b.outer < 1.3 && b.dir.is_normalized()) {
        // the nearest point of the axis
        let t = (eye - b.pos).dot(b.dir).clamp(0.0, b.range);
        let mut c = Some((eye.distance(b.pos + b.dir * t), b));
        for s in &mut near {
            if s.is_none_or(|s| c.is_some_and(|c| c.0 < s.0)) {
                std::mem::swap(s, &mut c);
            }
        }
    }
    let mut n = 0;
    for (_, b) in near.iter().flatten() {
        let len = reach(solids, b);
        let air = co_core::brush::beam_air(&[eye - b.pos, agent.unwrap_or(eye) - b.pos], b.dir, b.outer.tan(), len);
        if air <= 0.0 {
            continue;
        }
        out[n * 3] = b.pos.extend(len);
        out[n * 3 + 1] = b.dir.extend(b.outer.tan());
        out[n * 3 + 2] = Vec4::new((b.inner.tan() / b.outer.tan()).clamp(0.2, 0.9), air * if night { 1.0 } else { 0.6 }, b.dwell.clamp(0.0, 1.0), n as f32 * 7.3);
        n += 1;
    }
    (out, n)
}

/// The new tail of `GradeSettings`.
pub fn fill(gs: &mut GradeSettings, level: u32, eye: Vec3, danger: f32, e: &Enclosure, dry: &DryBoxes, beams: ([Vec4; MAX_BEAMS * 3], usize)) {
    let mut b = dry.b;
    let n = co_core::brush::rooms(&mut b[..dry.n.min(6)]);
    // the room round the lens first: the shader asks the first volume that holds a place, and no other
    b[..n].sort_by_key(|b| !(eye.cmpge(b.0).all() && eye.cmple(b.1).all()));
    for k in 0..n {
        gs.dry[2 * k] = b[k].0.extend(0.0);
        gs.dry[2 * k + 1] = b[k].1.extend(0.0);
    }
    gs.dry[0].w = n as f32;
    let (room, k) = (RoomLaw::default(), inside(e));
    gs.room = Vec4::new(k, room.corner * k, room.corner_m, room.at(k)[2]);
    if !w8_off("P1") {
        let (law, s) = (ScriptLaw::default(), script_of(level));
        let hue = s.accent - co_core::brush::luma(s.accent);
        gs.mood = tint(s.calm + (s.alarm - s.calm) * danger, &law).extend(1.0);
        gs.accent = hue.normalize_or_zero().extend(danger);
        gs.script = Vec4::new(law.drain, law.lift, 0.0, 0.0);
    }
    let b = BeamLaw::default();
    gs.beam_law = Vec4::new(b.core, b.rim, b.strokes, b.dust);
    gs.beams = beams.0;
    gs.script.z = beams.1 as f32;
}

/// What wave 8 costs in grade and flash, measured inside ONE run so that the drift of the machine cancels: `CO_GRADE_AB=<file>` takes the
/// new tail of the uniforms away for every second half second. One line per half: `on median_ms frames`. The first 0.1 s of each
/// half do not count (frames still under way). Read it with a still camera and nothing else on the GPU.
#[derive(Default)]
pub struct Ab {
    file: Option<Option<std::fs::File>>,
    half: u32,
    ms: Vec<f32>,
}

impl Ab {
    pub fn step(&mut self, now: f32, dt: f32, gs: &mut GradeSettings) {
        use std::io::Write as _;
        let f = self.file.get_or_insert_with(|| std::env::var("CO_GRADE_AB").ok().and_then(|f| std::fs::File::create(f).ok()));
        let Some(f) = f else { return };
        let half = (now * 2.0) as u32;
        if half != self.half {
            self.ms.sort_by(f32::total_cmp);
            if let Some(m) = self.ms.get(self.ms.len() / 2) {
                let _ = writeln!(f, "{} {m:.3} {}", 1 - self.half % 2, self.ms.len());
            }
            self.ms.clear();
            self.half = half;
        } else if (now * 2.0).fract() > 0.2 {
            self.ms.push(dt * 1000.0);
        }
        if half % 2 == 1 {
            let z = Vec4::ZERO;
            (gs.dry, gs.beams, gs.room, gs.mood, gs.accent, gs.script) = ([z; 12], [z; 12], z, z, z, z);
        }
    }
}

pub fn follow_danger(now: f32, want: f32, dt: f32) -> f32 {
    follow(now, want, dt, &ScriptLaw::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beam(x: f32) -> Beam {
        Beam { pos: Vec3::new(x, 6.0, 0.0), dir: Vec3::NEG_Y, inner: 0.1, outer: 0.2, range: 40.0, on: true, dwell: 0.0, powered_by: None, operator: None }
    }

    #[test]
    fn paint8_draws_the_nearest_four_lit_beams_and_no_dead_one() {
        let (solids, eye) = (WorldSolids::default(), Vec3::ZERO);
        let mut all = Beams((0..7).map(|i| beam(70.0 - i as f32 * 10.0)).collect());
        all.0[6].on = false;
        let (u, n) = beam_uniform(&all, &solids, eye, None, true);
        assert_eq!(n, MAX_BEAMS);
        assert_eq!((0..n).map(|i| u[i * 3].x).collect::<Vec<_>>(), [20.0, 30.0, 40.0, 50.0]);
        assert!(u.iter().all(|v| v.is_finite()));
        // rubbish in, nothing out
        let bad = Beams(vec![Beam { dir: Vec3::ZERO, ..beam(1.0) }, Beam { range: f32::NAN, ..beam(1.0) }, Beam { outer: 2.0, ..beam(1.0) }]);
        assert_eq!(beam_uniform(&bad, &solids, eye, None, true).1, 0);
        assert_eq!(beam_uniform(&Beams::default(), &solids, eye, None, true).1, 0);
    }

    /// Gate 8.2: a lens in the light sees the lit pool, no page in the lamp's colour. Walking out of it nothing jumps.
    #[test]
    fn paint8_a_lens_in_the_beam_draws_no_air() {
        let b = Beam { range: 30.0, ..beam(0.0) }; // lens at y 6, straight down, 10 deg and more wide
        let (all, solids) = (Beams(vec![b]), WorldSolids::default());
        let at = |eye: Vec3| {
            let (u, n) = beam_uniform(&all, &solids, eye, None, true);
            if n == 0 { 0.0 } else { u[2].y }
        };
        assert_eq!(at(Vec3::new(0.0, 2.0, 0.0)), 0.0, "on the axis");
        assert_eq!(at(Vec3::new(1.0, 1.0, 0.0)), 0.0, "just inside the edge");
        assert_eq!(at(Vec3::new(8.0, 1.0, 0.0)), 1.0, "from outside the wedge is whole");
        assert_eq!(at(Vec3::new(0.0, 12.0, 0.0)), 1.0, "behind the lamp");
        // he stands in the light, the lens hangs four metres behind him outside of it; and he is far away
        let him = |p: Vec3| beam_uniform(&all, &solids, Vec3::new(5.0, 1.8, 0.0), Some(p), true).1;
        assert_eq!((him(Vec3::new(1.0, 1.0, 0.0)), him(Vec3::new(9.0, 1.0, 0.0))), (0, 1));
        let mut last = 0.0;
        for i in 0..=800 {
            let k = at(Vec3::new(i as f32 * 0.01, 1.0, 0.0));
            assert!(k >= last && k - last < 0.02, "{i} cm: {last} to {k}");
            last = k;
        }
    }

    /// The real houses, through RAIN's volumes: one room round the lens, no false corner across its ceiling.
    #[test]
    fn paint8_a_house_is_one_room() {
        use crate::plugins::water::find;
        for (id, eye) in [(1, Vec3::new(-21.2, 1.7, 48.8)), (5, Vec3::new(46.0, 1.7, -9.0)), (7, Vec3::new(8.8, 1.7, -49.0)), (10, Vec3::new(-26.6, 1.7, 27.0))] {
            let mut def = co_world::maps::level(id).unwrap();
            let trim = co_world::maps::kit_f::trim(&def, co_world::maps::kit_f::ALL_ROWS);
            def.props.extend(trim.into_iter().map(|t| t.prop));
            let f = find::survey(&def, &Default::default(), 0.0, 0.0);
            let mut all: Vec<_> = f.dry.iter().map(|b| (b.min, b.max)).collect();
            let n = co_core::brush::rooms(&mut all);
            let mut near: Vec<_> = all[..n].iter().map(|b| (eye.distance_squared(eye.clamp(b.0, b.1)), *b)).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut b: Vec<_> = near.iter().take(6).map(|x| x.1).collect();
            println!("M{id} raw {b:.1?}");
            let n = co_core::brush::rooms(&mut b);
            println!("M{id} rooms {:.1?}", &b[..n]);
            let room = b[..n].iter().find(|r| eye.cmpge(r.0).all() && eye.cmple(r.1).all()).expect("the lens stands in a room");
            let size = room.1 - room.0;
            assert!(size.x > 7.0 && size.z > 7.0, "M{id}: the house is cut into pieces, {size}");
        }
    }

    /// Gate 8.2, M1's inn: from wherever the lens stands in the room, the six volumes it is handed hold the whole room.
    #[test]
    fn paint8_no_flake_falls_in_the_inn() {
        use crate::plugins::water::find;
        let mut def = co_world::maps::level(1).unwrap();
        let trim = co_world::maps::kit_f::trim(&def, co_world::maps::kit_f::ALL_ROWS);
        def.props.extend(trim.into_iter().map(|t| t.prop));
        let dry = find::survey(&def, &Default::default(), 0.0, 0.0).dry;
        let spot = |i: usize, y: f32| Vec3::new(-29.0 + 9.0 * (i % 10) as f32 / 9.0, y, 41.0 + 9.0 * (i / 10) as f32 / 9.0);
        let (mut open, mut all) = (0, 0);
        for eye in (0..100).map(|i| spot(i, 1.7)) {
            let mut six = [(f32::INFINITY, usize::MAX); 6];
            find::nearest_dry(&dry, eye, &mut six);
            for p in (0..100).flat_map(|i| [spot(i, 0.3), spot(i, 2.4)]) {
                all += 1;
                open += !six.iter().any(|s| s.1 != usize::MAX && dry[s.1].contains(p)) as u32;
            }
        }
        assert_eq!(open, 0, "of {all} places are open to the snow, {} volumes", dry.len());
    }

    #[test]
    fn paint8_danger_follows_the_worst_guard() {
        let mut t = Telemetry::default();
        assert_eq!(danger_of(&t, false), 0.0);
        t.set("ai_max_awareness", 1.0);
        let seen = danger_of(&t, false);
        t.set("ai_states_searching", 2.0);
        let hunt = danger_of(&t, false);
        assert!(0.0 < seen && seen < hunt && hunt < danger_of(&t, true));
    }
}
