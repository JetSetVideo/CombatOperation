//! VERIFY against JOINTS: random parameters (`storm`) and hostile inputs (`HOSTILE`). An `#[ignore]` names a fault that is still open.
use co_law::param::{rand01, storm, HOSTILE};
use co_law::alert::{GuardLaw, Rank, Role};
use co_law::joints::*;

fn any(s: &mut u64, k: f32) -> Angles { Angles(std::array::from_fn(|_| (rand01(s) - 0.5) * 2.0 * k)) }

#[test]
fn twice_is_once_and_the_answer_is_always_allowed() {
    let (mut s, mut worst, mut sweeps) = (3, 0.0f32, 0);
    storm::<JointLaw>(60, 141, |law, who| {
        for i in 0..12 {
            let w = Wound { arm: [rand01(&mut s), if i % 4 == 0 { HOSTILE[i] } else { 0.0 }], leg: [rand01(&mut s), HOSTILE[i]] };
            let rows = limits(law, &w);
            let mut a = any(&mut s, if i % 2 == 0 { 90.0 } else { 360.0 });
            if i % 3 == 0 { a.0[i] = HOSTILE[i]; }
            let (p, n) = project_counted(&a, &rows);
            sweeps = sweeps.max(n);
            assert!(p.0.iter().all(|v| v.is_finite()), "{who}: {p:?}");
            for r in &rows {
                assert!(r.past(&p) <= 0.05, "{who}: {} is {} deg over", r.name, r.past(&p));
            }
            let again = project(&p, &rows).distance(&p);
            worst = worst.max(again);
            assert!(again <= 0.1, "{who}: the second time moves it {again} deg");
        }
    });
    println!("JOINTS second projection moves at most {worst:.4} deg, at most {sweeps} sweeps");
}

#[test]
fn left_and_right_are_mirrors() {
    storm::<JointLaw>(100, 142, |law, who| {
        for w in [0.0, 0.5, 1.0, f32::NAN, 9.0] {
            for pitch in [-40.0, 0.0, 30.0, f32::INFINITY] {
                let (l, r) = (cheek_weld(Side::Left, w, pitch, law), cheek_weld(Side::Right, w, pitch, law));
                assert!(l.angles.mirror().distance(&r.angles) < 0.05, "{who}: w {w} pitch {pitch}, {} deg apart", l.angles.mirror().distance(&r.angles));
            }
        }
    });
}

#[test]
fn feet_tone_and_tempo_survive_hostile_input() {
    storm::<JointLaw>(200, 143, |law, who| {
        for x in HOSTILE {
            for y in HOSTILE {
                let f = foot_roll(x, y, x, law);
                assert!(f.sole.is_finite() && (0.0..=law.ball_max_deg + 1e-3).contains(&f.ball), "{who}: foot({x},{y}) {f:?}");
                let t = idle_tempo(x, y, Rank::Regular, Role::Guard, &GuardLaw::default(), law);
                assert!((0.3..=1.6).contains(&t.rate) && (0.0..=10.0).contains(&t.pause_s), "{who}: idle({x},{y}) {t:?}");
                assert!((0.0..=1.0).contains(&share(x, y)) || x < 0.0 || x.is_nan() || y.is_nan(), "{who}: share({x},{y}) {}", share(x, y));
            }
            assert!((0.3 - 1e-6..=0.65).contains(&stance_share(x)));
            for c in [Cause::Alive, Cause::Dead, Cause::DeadHead, Cause::Stun { left: x }] {
                let t = tone(c, x, law);
                assert!((0.0..=1.0).contains(&t), "{who}: tone({x}) {t}");
            }
        }
        assert_eq!(tone(Cause::Dead, 60.0, law), 0.0, "{who}: a dead man holds his pose");
    });
}

/// "Nearest" checked without trusting the solver: no single joint can move back toward the wanted pose and still be allowed.
#[test]
fn the_answer_is_the_nearest_allowed_pose() {
    let (mut s, mut tried) = (12, 0);
    storm::<JointLaw>(20, 144, |law, who| {
        let rows = limits(law, &Wound { arm: [0.0; 2], leg: [0.0; 2] });
        for _ in 0..20 {
            let a = any(&mut s, 90.0);
            let p = project(&a, &rows);
            for i in 0..N {
                let gap = a.0[i] - p.0[i];
                if gap.abs() < 0.5 { continue }
                let mut y = p;
                y.0[i] += 0.2 * gap.signum();
                tried += 1;
                assert!(rows.iter().any(|r| r.past(&y) > 0.0), "{who}: joint {i} stands {gap} deg off and could come 0.2 deg nearer");
            }
        }
    });
    assert!(tried > 1000);
}
