//! Wave 6, E2: the drum ramps of M7 and M6, and the one on the M0 bench (`CO_W6_BENCH=drums`).
//! Slope 12 m long, 2.4 m high (11.3 deg), 4 m wide. The surface is a `HeightPatch`; its skirt is drawn but not solid
//! (CONTRACT), so stepped blocks stand behind both sides and one behind the top edge.
use super::kit::*;
use crate::def::*;
use co_core::{HeightPatch, MaterialId, Vec3};

pub const RUN: f32 = 12.0;
pub const RISE: f32 = 2.4;
pub const WIDTH: f32 = 4.0;
const DRUM: [f32; 2] = [0.2925, 0.88];
const EARTH: [f32; 3] = [0.46, 0.36, 0.26];

pub fn add(k: &mut Kit) {
    match k.l.mission_id {
        // Out of the depot's east end, over the patrol's corner, into the barrel row at x 52 (CRITIC-15).
        7 => ramp(k, v(62.0, 0.0, -12.0), Dir::W, "diesel", 9.0, EARTH),
        // Across the quay patrol on z 7.
        6 => ramp(k, v(-10.0, 0.0, 16.0), Dir::N, "lube oil", 14.0, [0.52, 0.52, 0.50]),
        _ => {}
    }
}

/// `foot` = middle of the low edge, `dir` = the way the drums roll.
pub fn ramp(k: &mut Kit, foot: Vec3, dir: Dir, contents: &str, lane: f32, col: [f32; 3]) {
    let (roll, side) = (dir.vec(), dir.side());
    let top = foot - roll * RUN;
    let (a, b) = (foot - side * (WIDTH * 0.5), top + side * (WIDTH * 0.5));
    let (min, max) = ([a.x.min(b.x), a.z.min(b.z)], [a.x.max(b.x), a.z.max(b.z)]);
    let high = |x: f32, z: f32| ((v(x, 0.0, z) - foot).dot(-roll) / RUN * RISE).clamp(0.0, RISE);
    let corners = [high(min[0], min[1]), high(max[0], min[1]), high(min[0], max[1]), high(max[0], max[1])];
    let mut patch = HeightPatch::ramp(min, max, corners, if contents == "diesel" { MaterialId::Dirt } else { MaterialId::Concrete });
    patch.color = Some(srgb(col[0], col[1], col[2]));
    k.l.height_patches.push(patch);

    // Behind the drawn skirts: blocks under the slope, and the wall that holds the top edge.
    let dark = [col[0] * 0.7, col[1] * 0.7, col[2] * 0.7];
    for sd in [-1.0f32, 1.0] {
        for i in 1..6 {
            let (s0, s1) = (RUN - i as f32 * 2.0, RUN - (i + 1) as f32 * 2.0);
            let y = RISE * i as f32 / 6.0 - 0.03;
            let (p, q) = (top + roll * s0 + side * sd * (WIDTH * 0.5 - 0.02), top + roll * s1.max(0.02) + side * sd * (WIDTH * 0.5 - 0.3));
            k.cbx(p, q + Vec3::Y * y, MaterialId::Concrete, dark, "drum ramp side");
        }
    }
    k.cbx(top + roll * 0.25 - side * (WIDTH * 0.5), top + side * (WIDTH * 0.5) + Vec3::Y * (RISE - 0.03), MaterialId::Concrete, dark, "drum ramp back");

    let (r, len) = (DRUM[0], DRUM[1]);
    let y_at = |s: f32| RISE * (1.0 - s / RUN);
    // Normal lift off a slope of 11.3 deg: the centre stands r / cos above the surface under it.
    let lift = r / (RISE / RUN).atan().cos();
    let mut drums = vec![];
    // The upper row lies in the groove of the two below it, square to the slope (which leans the normal down the ramp).
    let (sin, cos) = (RISE / RUN).atan().sin_cos();
    let pitch = 2.0 * r + 0.02;
    let up = (4.0 * r * r - (pitch * 0.5 / cos).powi(2)).sqrt() + 0.005;
    for (s, n) in [(0.55, 0.0), (0.55 + pitch, 0.0), (0.55 + pitch * 0.5, up)] {
        for f in [-1.0f32, 0.0, 1.0] {
            drums.push(top + roll * (s + n * sin) + side * (f * (len + 0.14)) + Vec3::Y * (y_at(s) + lift + n * cos));
        }
    }
    let sr = 0.55 + 3.0 * r + 0.10;
    let end = |sd: f32| top + roll * sr + side * sd * (WIDTH * 0.5 - 0.15) + Vec3::Y * (y_at(sr) + 0.42);
    let rope = [end(-1.0), end(1.0)];
    for e in rope {
        k.cbx(e - v(0.07, 0.46, 0.07), e + v(0.07, 0.35, 0.07), MaterialId::Wood, [0.34, 0.25, 0.16], "drum ramp post");
    }
    let id = k.l.mission_id * 10 + 1 + k.l.drum_ramps.len() as u32;
    k.l.drum_ramps.push(DrumRampDef { id, foot, roll, width: WIDTH, run: RUN, rise: RISE, drums, drum: DRUM, rope, cut: rope[1].lerp(rope[0], 0.12), contents: contents.into(), lane });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{WalkGrid, EYE};
    use crate::maps::{bench, level, tests::run_route};

    fn check(l: &LevelDef, route: &[Vec3]) {
        let g = WalkGrid::build(l);
        let reach = g.flood(g.nearest(l.player_spawn).unwrap());
        for d in &l.drum_ramps {
            let side = v(-d.roll.z, 0.0, d.roll.x);
            let inside = |p: Vec3, from: f32, to: f32, half: f32| {
                let q = p - d.foot;
                (from..=to).contains(&q.dot(d.roll)) && q.dot(side).abs() <= half
            };
            // nothing on the slope or in the lane but the ramp's own parts and what the drums are meant to hit
            for s in l.solids.iter().filter(|s| !s.tag.starts_with("drum ramp")) {
                let h = s.size * 0.5;
                let (along, across) = ((h.x * d.roll.x).abs() + (h.z * d.roll.z).abs(), (h.x * side.x).abs() + (h.z * side.z).abs());
                let q = s.center - d.foot;
                let hit = q.dot(d.roll) + along > -d.run - 0.3 && q.dot(d.roll) - along < d.lane && q.dot(side).abs() - across < d.width * 0.5;
                assert!(!hit || s.center.y - h.y > 2.5 + d.rise, "{}: {} stands on the ramp or its lane at {:?}", l.name, s.tag, s.center);
            }
            // no scripted leg in the lane or on the slope, but a patrol crosses the lane
            for w in route.windows(2) {
                let n = (w[0].distance(w[1]) / 0.25).ceil().max(1.0) as usize;
                for i in 0..=n {
                    let p = w[0].lerp(w[1], i as f32 / n as f32);
                    assert!(p.y > 3.0 || !inside(p, -d.run - 0.5, d.lane, d.width * 0.5 + 0.4), "{}: the scripted route meets the drums at {p:?}", l.name);
                }
            }
            let crossed = l.bots.iter().filter(|b| {
                let pts: Vec<Vec3> = std::iter::once(b.pos).chain(b.patrol.iter().copied()).collect();
                pts.windows(2).any(|w| (0..=80).any(|i| inside(w[0].lerp(w[1], i as f32 / 80.0), 0.3, d.lane, d.width * 0.5)))
            });
            assert!(crossed.count() >= 1, "{}: nobody walks through the lane", l.name);
            // the hand reaches the rope from ground a player can walk to
            let stand = d.cut + d.roll * 0.45;
            let n = g.nearest(stand - Vec3::Y * 0.4).unwrap();
            assert!(reach[n as usize] && g.pos(n).distance(stand) < 1.1, "{}: rope out of reach, nearest {:?}", l.name, g.pos(n));
            let far = d.foot + d.roll * (d.lane + 4.0) + Vec3::Y * EYE;
            println!("{:<26} ramp {} foot {:?} roll {:?} rope seen from 4 m past the lane: {}", l.name, d.id, d.foot, d.roll, g.visible(far, d.cut + d.roll * 0.1));
            // drums lie on the slope and touch nobody
            for (i, a) in d.drums.iter().enumerate() {
                for b in &d.drums[..i] {
                    assert!(a.distance(*b) > 2.0 * d.drum[0], "drums overlap");
                }
                let s = (*a - (d.foot - d.roll * d.run)).dot(d.roll);
                let gap = a.y - d.slope_y(s) - d.drum[0];
                assert!((-0.001..0.6).contains(&gap), "drum {i} gap {gap}");
            }
        }
    }

    #[test]
    fn ramps_have_a_free_lane_and_a_victim() {
        for id in [6u32, 7] {
            let l = level(id).unwrap();
            assert_eq!(l.drum_ramps.len(), 1);
            check(&l, &run_route(id));
        }
        let l = bench::drums();
        assert_eq!(l.drum_ramps.len(), 1);
        check(&l, &[]);
        // rows off = the level of before the wave
        for id in 0..=11u32 {
            let (on, off) = (level(id).unwrap(), crate::maps::level_with(id, false, false, false, false, false).unwrap());
            assert!(off.drum_ramps.is_empty() && off.scenes.is_empty() && !off.props.iter().any(|p| p.tag.starts_with("scene ")), "M{id}");
            assert_eq!(on.solids.len() > off.solids.len(), id == 6 || id == 7, "M{id}: only the ramps add solids");
        }
        assert!(level(0).unwrap().height_patches.is_empty(), "plain M0 stays flat");
    }
}
