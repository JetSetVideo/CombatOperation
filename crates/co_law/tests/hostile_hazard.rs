//! VERIFY against HAZARD: random parameters (`storm`) and hostile inputs (`HOSTILE`). An `#[ignore]` names a fault that is still open.
use co_law::param::{rand01, storm, HOSTILE};
use co_law::hazard::*;
use glam::Vec3;

fn trap(kind: Kind) -> Trap { Trap { kind, pos: Vec3::ZERO, yaw: 0.0, live: true } }

#[test]
fn harm_is_bounded_and_nothing_flies_backward() {
    storm::<HazardLaw>(400, 101, |law, who| {
        for x in HOSTILE {
            for y in HOSTILE {
                assert!((0.0..=1.0).contains(&fan(x, y, law)) && (0.0..=1.0).contains(&tell(x, y, law)), "{who}: {x} {y}");
                for kind in [Kind::Claymore, Kind::Mine] {
                    let hp = blast_hp(&trap(kind), Vec3::new(x, 0.0, y), 1.0, law);
                    assert!((0.0..=320.0).contains(&hp), "{who} {kind:?}: ({x},{y}) {hp}");
                    assert!(blast_hp(&trap(kind), Vec3::new(1.0, 0.0, -1.0), x, law) <= 320.0);
                }
            }
        }
        // yaw 0 looks along -Z: +Z is behind the claymore.
        for i in 0..60 {
            let hp = blast_hp(&trap(Kind::Claymore), Vec3::new(0.0, 0.0, 0.1 * i as f32), 1.0, law);
            assert!(hp <= law.back_hp * law.k_hp + 1e-3, "{who}: {hp} hp behind it");
        }
        assert!(fan_outline(0.5, 0, law).len() >= 2);
    });
}

#[test]
fn a_trap_he_could_not_notice_never_wounds_him() {
    storm::<HazardLaw>(300, 102, |law, who| {
        let (mut n, mut s) = (Notice::default(), 3);
        for i in 0..300 {
            // The tell never reads: at most at the limit, sometimes nonsense.
            let reads = [0.0, TELL_READS, f32::NAN, -1.0][i % 4];
            let dt = if i % 6 == 0 { HOSTILE[i % 14] } else { 0.1 };
            let out = n.step(dt, reads, rand01(&mut s) < 0.5, law);
            assert!(out != Outcome::Fire || n.known(law), "{who}: fired unknown at step {i}");
        }
        let t = [trap(Kind::Mine); 5];
        let ripple = chain(&t, 0, law);
        assert!(ripple.len() <= law.chain_max.round() as usize + 1, "{who}: {ripple:?}");
        assert_eq!(chain_harm(&t, &ripple, &[false; 5], Vec3::ZERO, 1.0, law), 0.0, "{who}: unknown traps wound in a chain");
        assert!(chain_harm(&t, &ripple, &[true; 5], Vec3::ZERO, 1.0, law) <= law.chain_hp + 1e-3, "{who}");
    });
}

#[test]
fn only_crouched_with_a_knife_from_behind() {
    storm::<HazardLaw>(300, 103, |law, who| {
        let t = trap(Kind::Claymore);
        let (front, back) = (Vec3::new(0.0, 0.0, -0.5), Vec3::new(0.0, 0.0, 0.5));
        assert!(rear_zone(&t, back, true, true, law), "{who}: cannot cut from behind");
        assert!(!rear_zone(&t, front, true, true, law) && !rear_zone(&t, back, false, true, law) && !rear_zone(&t, back, true, false, law), "{who}");
        let mut d = Disarm::default();
        for x in HOSTILE {
            assert!((0.0..=1.0).contains(&d.step(x, true, law)), "{who}: dt {x}");
        }
    });
}

#[test]
fn the_leash_stays_bounded() {
    storm::<LeashLaw>(400, 104, |law, who| {
        let (mut l, mut s) = (Leash::default(), 6);
        for i in 0..300 {
            let x = HOSTILE[i % 14];
            let (scent, found) = (if i % 3 == 0 { x } else { rand01(&mut s) }, if i % 5 == 0 { x } else { rand01(&mut s) });
            assert!((0.0..=1.0).contains(&pull_want(scent, found, law)), "{who}: want({scent},{found})");
            let may = i > 150;
            let go = l.step(if i % 7 == 0 { x } else { 0.05 }, scent, found, may, law);
            assert!(may || !go, "{who}: released without leave");
            for d in [x, 0.5, 2.0] {
                let t = l.tension(d, law);
                assert!((0.0..=1.0).contains(&t), "{who}: tension({d}) {t}");
                assert!((0.0..=law.lean_deg + 1e-4).contains(&lean_deg(t, law)) && lean_deg(x, law).is_finite());
                let p = paid_out(d, t, law);
                assert!(p.is_finite() && p >= 0.0, "{who}: paid_out({d},{t}) {p}");
            }
            assert!(l.aside(law).is_finite());
        }
    });
}
