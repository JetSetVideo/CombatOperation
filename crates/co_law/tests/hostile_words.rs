//! VERIFY against WORDS: random parameters (`storm`) and hostile inputs (`HOSTILE`). An `#[ignore]` names a fault that is still open.
use co_law::param::{rand01, storm, HOSTILE};
use co_law::words::*;
use glam::Vec3;

fn v(s: &mut u64, k: f32) -> Vec3 { Vec3::new(rand01(s) - 0.5, rand01(s) - 0.5, rand01(s) - 0.5) * 2.0 * k }

/// Walls, floors and ceilings: what the maps are made of. Camera pitch up to 45 degrees.
#[test]
fn a_word_on_a_wall_or_floor_is_readable() {
    readable(|s| if rand01(s) < 0.5 { v(s, 1.0).with_y(0.0) } else { Vec3::new(0.0, 1.0, 0.0) * (rand01(s) - 0.5) }, 0.707);
}

#[test]
fn a_laid_word_is_readable_from_anywhere() {
    readable(|s| v(s, 1.0), 1.0);
}

fn readable(normal: impl Fn(&mut u64) -> Vec3, steep: f32) {
    let (mut seed, mut seen) = (9, 0);
    storm::<WordsLaw>(4000, 111, |law, who| {
        for _ in 0..40 {
            let s = &mut seed;
            let cam = Cam::look(v(s, 20.0), v(s, 20.0), 40.0 + 40.0 * rand01(s), 16.0 / 9.0);
            let lie = if rand01(s) < 0.3 { Lie::Air } else { Lie::On(normal(s)) };
            if cam.fwd.y.abs() > steep { continue }
            let (src, wide): (Vec3, f32) = (v(s, 40.0), 1.0 + 10.0 * rand01(s));
            // Sources off the page draw nothing; perspective may turn them round there.
            if !cam.page(src).is_some_and(|p| p.x.abs() < 0.89 && p.y.abs() < 0.5) { continue }
            seen += 1;
            let Some(w) = lay(src, lie, 0.02 + 0.1 * rand01(s), wide, &cam, law) else { continue };
            let d: Vec<f32> = w.at.iter().map(|p| cam.depth(*p)).collect();
            let (near, far) = d.iter().fold((f32::MAX, 0.0f32), |a, x| (a.0.min(*x), a.1.max(*x)));
            assert!(w.at.iter().all(|p| p.is_finite()) && near > 0.0, "{who}: {src} {lie:?} {w:?}");
            assert!(far <= near * law.depth_ratio * 1.02, "{who}: corner depths {near}..{far}, {src} {lie:?}");
            let q = w.at.map(|p| cam.page(p));
            if let [Some(a), Some(b), ..] = q {
                assert!(b.x > a.x, "{who}: reads backward, {src} {lie:?} {a} {b}");
            }
        }
    });
    println!("WORDS {seen} words laid on the page");
    assert!(seen > 5000);
}

#[test]
fn hostile_places_give_no_word_or_a_finite_one() {
    let law = WordsLaw::default();
    let cam = Cam::look(Vec3::ZERO, Vec3::NEG_Z, 52.0, 16.0 / 9.0);
    for x in HOSTILE {
        for y in HOSTILE {
            for (src, n) in [(Vec3::new(x, y, -5.0), Vec3::Z), (Vec3::new(0.0, 0.0, -5.0), Vec3::new(x, y, 1.0)), (Vec3::new(0.0, 0.0, y), Vec3::new(0.0, x, 0.0))] {
                for (cap, wide) in [(0.05, 4.0), (x, y)] {
                    if let Some(w) = lay(src, Lie::On(n), cap, wide, &cam, &law) {
                        assert!(w.at.iter().all(|p| p.is_finite()) && w.cap > 0.0, "{src} {n} cap {cap} wide {wide}: {w:?}");
                    }
                }
            }
            for i in 0..5 {
                if let Some(b) = boom(Vec3::new(0.0, y, -8.0), x, i, 4, &cam, &law) {
                    assert!(b.iter().all(|p| p.is_finite()), "boom r {x}: {b:?}");
                }
            }
            let v = importance(x, y, x, true, &law);
            assert!((0.5..=1.0).contains(&v) && (0.0..=1.0).contains(&importance(x, y, y, false, &law)), "{x} {y}");
        }
        assert!((law.crouch_noise..=1.0).contains(&step_noise(x, &law)));
    }
}

#[test]
fn seven_seats_and_no_spelling_twice_in_a_row() {
    storm::<WordsLaw>(200, 112, |law, who| {
        let (mut d, mut s) = (Director::default(), 8);
        let mut last: Option<&str> = None;
        for i in 0..400 {
            let now = if i % 50 == 49 { HOSTILE[(i / 50) % 14] } else { i as f32 * 0.05 };
            let a = Ask { family: 1, cause: Cause::Click, pos: v(&mut s, 30.0), danger: rand01(&mut s) < 0.3, imp: rand01(&mut s), now, life_s: HOSTILE[i % 14], chain: 0 };
            if let Verdict::Written(t) = d.ask(a, law) {
                assert!(last != Some(t), "{who}: {t} twice in a row");
                last = Some(t);
            }
            assert!(d.live.len() <= SEATS, "{who}: {} words", d.live.len());
        }
    });
}

#[test]
fn brass_touches_come_to_rest() {
    storm::<WordsLaw>(300, 113, |law, who| {
        for g in [Ground::Stone, Ground::Metal, Ground::Water, Ground::FreshSnow] {
            for x in HOSTILE.into_iter().chain([1.4]) {
                let t = touches(x, 1.0, g, law);
                assert!(t.len() < 64, "{who} {g:?}: {} touches from {x} m", t.len());
            }
        }
    });
}
