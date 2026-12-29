//! VERIFY against GROUND: random parameters (`storm`) and hostile inputs (`HOSTILE`). An `#[ignore]` names a fault that is still open.
use co_law::param::{rand01, storm, HOSTILE};
use co_law::ground::*;
use glam::Vec2;

#[test]
fn relief_and_ink_are_bounded_everywhere() {
    storm::<GroundLaw>(150, 121, |law, who| {
        let mut s = 2;
        for level in 0..=13 {
            let at = place_of(level);
            for i in 0..60 {
                let (x, z) = if i < 14 { (HOSTILE[i], HOSTILE[(i * 5) % 14]) } else { (rand01(&mut s) * 400.0 - 200.0, rand01(&mut s) * 400.0 - 200.0) };
                let free = HOSTILE[i % 14];
                let h = relief(&at, x, z, free, law);
                assert!((0.0..=RELIEF_MAX_M).contains(&h), "{who} level {level}: relief({x},{z},{free}) {h}");
                let k = drawn(&at, x, z, HOSTILE[(i * 3) % 14], law);
                assert!((0.0..=1.0).contains(&k), "{who} level {level}: drawn({x},{z}) {k}");
            }
        }
    });
}

/// LANES: walkable, under 30 degrees, for every law and every ground.
#[test]
fn nobody_climbs_more_than_30_degrees() {
    let mut worst = (0.0f32, String::new());
    storm::<GroundLaw>(150, 122, |law, who| {
        let mut s = 2;
        for level in 0..=12 {
            let at = place_of(level);
            for i in 0..40 {
                let (x, z) = (rand01(&mut s) * 300.0, rand01(&mut s) * 300.0);
                // Half the places lie on the ramp beside a path, where the distance to the path changes 1 m per metre.
                let edge = rand01(&mut s) * 3.0;
                let h = |px: f32, z: f32| relief(&at, px, z, if i % 2 == 0 { 50.0 } else { (edge + px - x).max(0.0) }, law);
                let d = Vec2::new(h(x + 0.05, z) - h(x - 0.05, z), h(x, z + 0.05) - h(x, z - 0.05)) / 0.1;
                let deg = d.length().atan().to_degrees();
                assert!(deg <= law.slope_deg + 0.5, "{who} level {level}: {deg} deg, the law promises {}", law.slope_deg);
                if deg > worst.0 { worst = (deg, format!("{who} level {level} at {x},{z}")); }
            }
        }
    });
    println!("GROUND steepest {:.1} deg, {}", worst.0, worst.1);
    assert!(worst.0 < 30.0, "{worst:?}");
}

#[test]
fn flags_and_signs_survive_hostile_input() {
    storm::<FlagLaw>(200, 123, |law, who| {
        for x in HOSTILE {
            for y in HOSTILE {
                assert!((0.0..=1.0).contains(&lift(x, y, law)), "{who}: lift({x},{y}) {}", lift(x, y, law));
                let p = flag_phase(x, y, y, x, law);
                assert!((0.0..=12.6).contains(&p), "{who}: phase({x},{y}) {p}");
                let c = cloth(Vec2::new(1.5, 1.0), x, y, p, y, law);
                assert!(c.is_finite() && c.length() < 2.7, "{who}: cloth({x},{y}) {c}");
            }
        }
    });
    storm::<SignLaw>(200, 124, |law, who| {
        for x in HOSTILE {
            for y in HOSTILE {
                assert!((0.0..=1.0).contains(&quiet(x, y, false, law)), "{who}: quiet({x},{y})");
            }
            assert_eq!(quiet(x, 40.0, true, law), 1.0, "{who}: a man in front loses his shading");
        }
    });
}
