//! Wave 6 test bench on M0: three lanes side by side, one guard of each rank, a street lamp each, a pale wall to catch
//! shadows, a floor worklight that throws tall ones, an alarm button and its generator.
//!
//! It exists only with `CO_W6_BENCH=1` in the environment (or through `bench()` in tests), because M0 without it is the
//! frame-time reference and the home of older scenarios. With the bench on, M0's own five guards are gone.
//! Facts for a script: guards 100 Recruit (24, 7), 101 Regular (35, 7), 102 Veteran (46, 7), all facing the wall at z 4;
//! player spawn (35, 0, 34) facing them. Scenarios: `world6_bench*.json`. Run it through `artifacts/wave6/world/bench.sh`,
//! which also sets `CO_AI_NO_POSTS=1`: without that the guards leave their marks for a cover post.
use super::kit::*;
use crate::def::*;
use co_core::{MaterialId::*, Rank};

/// Lane centres on x: Recruit, Regular, Veteran.
pub const LANES: [f32; 3] = [24.0, 35.0, 46.0];
/// South face of the wall, where shadows land.
pub const WALL_Z: f32 = 4.15;
pub const GUARD_Z: f32 = 7.0;
pub const LAMP_Z: f32 = 12.0;
/// The floor worklight behind the Regular's lane.
pub const WORKLIGHT: [f32; 3] = [35.0, 0.5, 22.0];

/// Height of the digits, and how far beside the guard each hangs. The Recruit's is nearer: the worklight throws his tall
/// shadow to x 21.9, and to his right he would stand before it in the lane picture.
const DIGIT_Y: f32 = 1.2;
fn digit_dx(r: Rank) -> f32 {
    if r == Rank::Recruit { -1.2 } else { -1.7 }
}

/// `CO_W6_BENCH`, read once: "1" = the three rank lanes, "drums" = M0 as it is plus the drum ramp (E2).
fn choice() -> &'static str {
    static ON: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ON.get_or_init(|| std::env::var("CO_W6_BENCH").unwrap_or_default())
}

/// Is the rank bench wanted in this process?
pub fn wanted() -> bool {
    choice() == "1"
}

/// Called by `maps::level(0)`.
pub fn apply(k: &mut Kit) {
    match choice() {
        "1" => add(k),
        "drums" => add_drums(k),
        _ => {}
    }
}

/// The ramp rolls west across the beat of guard 104 (-3..3, -38).
fn add_drums(k: &mut Kit) {
    super::ramps::ramp(k, v(10.0, 0.0, -37.0), Dir::W, "diesel", 14.0, [0.60, 0.50, 0.34]);
}

/// M0 with the drum ramp, whatever the environment says.
pub fn drums() -> LevelDef {
    let mut k = super::l00_proving::build();
    super::ranks::apply(&mut k.l);
    add_drums(&mut k);
    k.finish()
}

/// M0 with the bench, whatever the environment says.
pub fn bench() -> LevelDef {
    let mut k = super::l00_proving::build();
    super::ranks::apply(&mut k.l);
    add(&mut k);
    k.finish()
}

pub fn add(k: &mut Kit) {
    k.l.name = "Proving Ground, wave 6 bench".into();
    k.l.bots.clear();
    k.l.scenes.clear();
    // The tower sniper is gone; without this his target marker hangs over the Recruit and throws a shadow.
    k.l.objectives.retain(|o| o.kind != ObjectiveKind::Eliminate);
    // Free the yard: no cactus, flag or crate between a lamp and its wall.
    let clear = |x: f32, z: f32| x > 20.0 && x < 52.0 && z > 0.0 && z < 40.0;
    k.l.props.retain(|p| !clear(p.center.x, p.center.z) || p.tag.contains("telephone"));
    k.l.phys_props.retain(|p| !clear(p.pos.x, p.pos.z));

    k.cbx(v(19.0, 0.0, 3.85), v(51.0, 3.2, WALL_Z), Concrete, [0.86, 0.83, 0.74], "bench wall");
    let mut lamps = vec![];
    for (x, rank) in LANES.into_iter().zip([Rank::Recruit, Rank::Regular, Rank::Elite]) {
        // Post beside the lane, arm over it, so the post never stands between lamp and guard.
        k.cbx(v(x + 2.4, 0.0, LAMP_Z - 0.1), v(x + 2.6, 5.4, LAMP_Z + 0.1), Steel, [0.16, 0.18, 0.18], "lamp post");
        k.pbx(v(x - 0.1, 5.3, LAMP_Z - 0.05), v(x + 2.5, 5.4, LAMP_Z + 0.05), [0.16, 0.18, 0.18], Steel, "lamp arm");
        let id = k.lamp(v(x, 5.05, LAMP_Z), [1.0, 0.80, 0.50], 800_000.0, 16.0, Some(v(0.0, -1.0, -0.35)), true, true);
        k.l.lights.last_mut().unwrap().cone_deg = 48.0;
        lamps.push(id);
        k.bot(v(x, 0.0, GUARD_Z), 0.0, "guard", 1, &[]);
        k.l.bots.last_mut().unwrap().rank = rank;
        let n = match rank {
            Rank::Recruit => "0",
            Rank::Regular => "1",
            Rank::Elite => "2",
        };
        // Light on a dark board, inside the cone of its own lamp (the old place, 3.4 m to the left and 2.3 m up, lay outside
        // it: the 0 at the end of the wall got no light at all) and beside the tall shadow from the worklight.
        let c = v(x + digit_dx(rank), DIGIT_Y, WALL_Z);
        k.pbx(c - v(0.65, 0.6, 0.0), c + v(0.65, 0.6, 0.04), [0.10, 0.12, 0.16], Wood, "bench rank board");
        k.letters(n, c + v(0.0, 0.0, 0.06), 0.0, 0.8, [1.0, 0.96, 0.82], 1.3, "bench rank");
    }
    let w = v(WORKLIGHT[0], WORKLIGHT[1], WORKLIGHT[2]);
    k.pbx(w - v(0.25, 0.5, 0.05), w + v(0.25, -0.2, 0.25), [0.75, 0.55, 0.10], Steel, "worklight stand");
    lamps.push(k.lamp(w, [1.0, 0.95, 0.85], 500_000.0, 26.0, Some(v(0.0, 0.06, -1.0)), true, false));
    k.l.lights.last_mut().unwrap().cone_deg = 38.0;
    // Alarm on the wall at the Veteran's end: path 4 m for him, 15 m for the Regular, 26 m for the Recruit.
    k.circuit(v(50.0, 0.0, 28.0), v(50.0, 1.4, 4.25), &lamps, Some(v(49.0, 1.4, 4.25)));

    k.spawn(v(35.0, 0.0, 34.0), 0.0, v(4.0, 1.0, 4.0));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::WalkGrid;

    #[test]
    fn bench_is_clean_and_off_by_default() {
        let plain = crate::maps::level(0).unwrap();
        assert!(!plain.solids.iter().any(|s| s.tag.contains("bench")), "M0 without the switch is untouched");
        let l = bench();
        assert_eq!(l.bots.iter().map(|b| b.rank).collect::<Vec<_>>(), [Rank::Recruit, Rank::Regular, Rank::Elite]);
        let g = WalkGrid::build(&l);
        let reach = g.flood(g.nearest(l.player_spawn).unwrap());
        for b in &l.bots {
            let n = g.nearest(b.pos).unwrap();
            assert!(reach[n as usize] && (g.pos(n) - b.pos).length() < 0.6, "{:?}", b.pos);
            // his own lamp sees him and the wall in front of him
            let lamp = l.lights.iter().filter(|x| x.pos.y > 4.0 && x.pos.x > 20.0).min_by(|a, c| (a.pos.x - b.pos.x).abs().total_cmp(&(c.pos.x - b.pos.x).abs())).unwrap();
            for p in [b.pos + v(0.0, 1.6, 0.0), v(b.pos.x + 1.0, 1.0, WALL_Z + 0.05), v(b.pos.x + digit_dx(b.rank), DIGIT_Y, WALL_Z + 0.07)] {
                assert!(g.visible(lamp.pos - v(0.0, 0.1, 0.0), p), "lamp {:?} does not reach {p:?}", lamp.pos);
                let cos = (p - lamp.pos).normalize().dot(lamp.spot_dir.unwrap().normalize());
                assert!(cos.acos().to_degrees() < lamp.cone_deg, "outside the cone: {p:?}");
            }
        }
        for (a, b) in [(l.bots[1].pos, l.bots[2].pos), (l.bots[0].pos, l.bots[1].pos)] {
            assert!(g.visible(a + v(0.0, 1.6, 0.0), b + v(0.0, 1.6, 0.0)), "neighbours can see each other");
        }
    }
}
