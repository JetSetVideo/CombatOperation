//! VERIFY against ALERT: the frozen names `Level`, `SceneAlert`, `fall_rate`.
//! `#[ignore]` = a fault that is still open, with input and output on the lane's board. Run them with `-- --include-ignored`.
use co_law::alert::*;
use co_law::param::{rand01, storm, HOSTILE};

#[test]
fn any_history_stays_between_0_and_1() {
    storm::<AlertLaw>(300, 71, |law, who| {
        let mut s = SceneAlert::default();
        let mut seed = 5;
        for i in 0..400 {
            let bad = i % 7 == 0;
            let pick = |seed: &mut u64| HOSTILE[(rand01(seed) * HOSTILE.len() as f32) as usize];
            let dt = if bad { pick(&mut seed) } else { rand01(&mut seed) * 0.3 };
            let g = if bad { pick(&mut seed) } else if i % 90 < 45 { rand01(&mut seed) } else { 0.0 };
            let before = s.a;
            s.step(dt, g, law);
            assert!((0.0..=1.0).contains(&s.a) && s.quiet_s >= 0.0 && s.quiet_s.is_finite(), "{who}: dt {dt} g {g} -> {s:?}");
            // At most one clamped frame of rise or fall.
            assert!(s.a - before <= law.rise_per_s * 0.25 + 1e-6, "{who}: jumped {before} -> {}", s.a);
        }
    });
}

#[test]
fn levels_and_rates_at_every_edge() {
    assert_eq!(Level::of(0.0), Level::Calm);
    for l in Level::ALL {
        let (lo, hi) = l.band();
        assert!(lo < hi);
        assert_eq!(Level::of(lo), l, "a threshold belongs to the level it opens");
    }
    storm::<AlertLaw>(300, 72, |law, who| {
        for i in 0..=1000 {
            let r = fall_rate(i as f32 / 1000.0, law);
            assert!(r > 0.0 && r <= 0.2 * 4.0 * 4.0 + 1e-5, "{who}: rate {r}");
        }
    });
}

/// The same 6 s of reports and 12 s of quiet at 20 and 144 frames per second end close together, half way down.
#[test]
fn the_frame_rate_does_not_change_the_alert() {
    let run = |fps: f32| {
        let (mut s, law) = (SceneAlert::default(), AlertLaw::default());
        for i in 0..(18.0 * fps) as usize {
            s.step(1.0 / fps, if (i as f32) < 6.0 * fps { 0.95 } else { 0.0 }, &law);
        }
        s.a
    };
    println!("ALERT after 6 s seen + 12 s hidden: {:.4} at 20 fps, {:.4} at 144 fps", run(20.0), run(144.0));
    assert!((0.05..0.9).contains(&run(20.0)), "the comparison must happen while it falls");
    assert!((run(20.0) - run(144.0)).abs() < 0.02);
}

fn after_whisper(g: f32) -> f32 {
    let mut s = SceneAlert { a: 1.0, quiet_s: 0.0 };
    for _ in 0..(600 * 30) {
        s.step(1.0 / 30.0, g, &AlertLaw::default());
    }
    s.a
}

#[test]
fn a_whisper_does_not_hold_red() {
    let a = after_whisper(0.001);
    assert!(a < 0.9, "600 s at pressure 0.001: alert {a}");
}

#[test]
fn a_poisoned_state_recovers() {
    let mut s = SceneAlert { a: f32::NAN, quiet_s: f32::NAN };
    for g in [0.0; 4] {
        s.step(0.02, g, &AlertLaw::default());
    }
    assert!(s.a.is_finite() && s.quiet_s.is_finite(), "{s:?}");
    for a in HOSTILE {
        let mut s = SceneAlert { a, quiet_s: a };
        s.step(0.02, 0.0, &AlertLaw::default());
        assert!((0.0..=1.0).contains(&s.a) && s.quiet_s >= 0.0, "from {a}: {s:?}");
    }
}

#[test]
fn fall_rate_survives_hostile_input() {
    for a in HOSTILE {
        let r = fall_rate(a, &AlertLaw::default());
        assert!(r.is_finite() && r >= 0.0, "fall_rate({a}) = {r}");
    }
}

#[test]
fn pressure_bounds_order_and_hostile_reports() {
    storm::<PressureLaw>(400, 73, |law, who| {
        let mut seed = 9;
        let mut r = || HOSTILE[(rand01(&mut seed) * HOSTILE.len() as f32) as usize];
        for n in 0..12 {
            let mut v: Vec<Report> = (0..n).map(|i| Report { own: r(), combat: i % 5 == 4, age_s: r(), told_s: r() }).collect();
            let a = pressure(&v, law);
            assert!((0.0..=1.0).contains(&a), "{who}: {v:?} -> {a}");
            v.reverse();
            assert!((pressure(&v, law) - a).abs() < 1e-5, "{who}: the order of the guards matters");
        }
    });
}

#[test]
fn red_needs_one_man_who_is_sure() {
    for n in [1, 2, 3, 60] {
        let crowd = vec![Report { own: 0.99, combat: false, age_s: 0.0, told_s: 99.0 }; n];
        let p = pressure(&crowd, &PressureLaw::default());
        println!("ALERT {n} men at own 0.99, none in combat: pressure {p:.4} = {:?}", Level::of(p));
        assert!(p < ENTER[4], "{n} men, none in Combat: {p}");
    }
}

#[test]
fn guard_laws_hold_for_random_parameters_and_hostile_inputs() {
    storm::<GuardLaw>(200, 74, |law, who| {
        for x in HOSTILE {
            for role in Role::ALL {
                for rank in Rank::ALL {
                    let t = tempo(x, rank, role, law);
                    assert!((0.3..=1.3).contains(&t), "{who}: tempo({x}) {t}");
                    for l in Level::ALL {
                        let p = panic01(l, rank, role, u32::MAX, true, law);
                        assert!((0.0..=1.0).contains(&p), "{who}: panic {p}");
                    }
                }
                for posture in Posture::ALL {
                    let g = gaze_sweep(x, role, posture, law);
                    assert!(g.abs() <= 1.5 * law.sweep_deg + 1e-3, "{who}: gaze({x}) {g}");
                }
            }
        }
    });
    for x in HOSTILE {
        assert!((0.0..=1.0).contains(&hostage_push(x)) && (0.0..=0.9).contains(&to_scene(x)) && (0.0..=1.0).contains(&to_own(x)));
    }
}

#[test]
fn contagion_and_cones_hold_for_random_parameters_and_hostile_inputs() {
    storm::<ContagionLaw>(200, 75, |law, who| {
        for c in HOSTILE {
            for t in HOSTILE {
                for act in Act::ALL {
                    let v = contagion(Rank::Recruit, &Seen { act, by: Rank::Elite, clarity: c, seen_s: t }, law);
                    assert!((0.0..=0.86).contains(&v), "{who}: {act:?} clarity {c} seen {t} -> {v}");
                    assert!(v <= act.worth(), "{who}: a copy is stronger than its source");
                }
            }
            for radio in [false, true] {
                assert!((0.0..=60.0).contains(&word_s(c, radio, law)), "{who}: word_s({c})");
            }
        }
    });
    storm::<ConeLaw>(300, 76, |law, who| {
        for role in Role::ALL {
            for posture in Posture::ALL {
                let c = cone(role, Rank::Elite, posture, law);
                for x in HOSTILE {
                    for y in HOSTILE {
                        for (o, d, l) in [(x, y, 1.0), (x, 5.0, y), (10.0, x, y)] {
                            let v = lobe(&c, o, d, l);
                            assert!((0.0..=1.0).contains(&v), "{who} {role:?}: lobe({o},{d},{l}) {v}");
                        }
                    }
                }
                // A crowded corner of the parameter box: light and angle still only ever cost sight.
                for i in 0..24 {
                    let (o, d) = (i as f32 * 5.0, 3.0 + i as f32 * 2.0);
                    assert!(lobe(&c, o, d, 0.2) <= lobe(&c, o, d, 0.9) + 1e-6, "{who} {role:?}: darkness helps him");
                    assert!(lobe(&c, o + 1.0, d, 0.9) <= lobe(&c, o, d, 0.9) + 1e-6, "{who} {role:?}: he sees better aside");
                }
            }
        }
    });
}

#[test]
fn the_latch_survives_hostile_input_and_never_skips_down() {
    storm::<AlertLaw>(200, 77, |law, who| {
        let (mut l, mut seed) = (Latch::default(), 3);
        for i in 0..600 {
            let a = if i % 5 == 0 { HOSTILE[i % 14] } else { rand01(&mut seed) };
            let dt = if i % 11 == 0 { HOSTILE[i % 14] } else { 0.1 };
            if let Some((from, to)) = l.step(a, dt, law) {
                assert!(to > from || from as usize - to as usize == 1, "{who}: {from:?} -> {to:?}");
            }
            assert!(l.stay_s.is_finite() && l.stay_s >= 0.0);
        }
    });
}
