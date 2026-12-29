//! VERIFY against FIRE: random parameters (`storm`) and hostile inputs (`HOSTILE`). An `#[ignore]` names a fault that is still open.
use co_law::param::{storm, HOSTILE};
use co_law::fire::*;

#[test]
fn a_leak_loses_what_it_had_and_no_more() {
    storm::<OilLaw>(300, 131, |law, who| {
        for level in HOSTILE.into_iter().chain([0.7]) {
            for hole in HOSTILE.into_iter().chain([12.0]) {
                let q = leak_rate(level, hole, law);
                assert!((0.0..=2000.0).contains(&q), "{who}: leak_rate({level},{hole}) {q}");
                let k = Leak::new(level, hole, law);
                for t in HOSTILE.into_iter().chain([20.0]) {
                    let s = k.spilled(t);
                    assert!(s.is_finite() && s >= 0.0 && s <= k.litres + 1e-3, "{who}: {k:?} spilled({t}) {s}");
                    assert!(k.flow(t) >= 0.0 && k.flow(t) <= k.q0 && (0.0..=3.0).contains(&k.thread_len(t, law)), "{who}: {k:?} t {t}");
                    assert!((0.0..=0.12).contains(&k.drop_radius(t, law)) && k.drops(t, law).is_finite(), "{who}: {k:?} drops({t}) {}", k.drops(t, law));
                    assert!((0.0..=1.0).contains(&k.thin(t, level)) && k.arc(t, hole).is_finite(), "{who}: {k:?}");
                }
            }
            assert!((0.0..=2500.0).contains(&pool_area(level * 100.0, law)), "{who}: pool_area {level}");
        }
        for a in HOSTILE {
            for b in HOSTILE {
                let r = ripple(a, b, b, a, law);
                assert!((-1.0..=1.0).contains(&r), "{who}: ripple({a},{b}) {r}");
            }
        }
    });
}

#[test]
fn fire_and_smoke_stay_in_range() {
    storm::<FlameLaw>(300, 132, |law, who| {
        for a in HOSTILE {
            assert!((0.0..=1.0).contains(&burn_share(a, law)) && (0.0..=1.0).contains(&fireball_heat(a, law)), "{who}: {a}");
            for r in HOSTILE {
                let (b, l) = (fireball_radius(a, r, law), fireball_lift(a, r, law));
                assert!(b.is_finite() && b >= 0.0 && l.is_finite() && l >= 0.0, "{who}: fireball({a},{r}) {b} lift {l}");
                assert!(!(r.is_finite() && r >= 0.0) || b <= r * law.ball_share * 1.0001, "{who}: fireball({a},{r}) {b}");
            }
        }
    });
    storm::<AirLaw>(300, 133, |law, who| {
        for c in HOSTILE {
            assert!((0.0..=1.0).contains(&cold01(c, law)) && (1.0..=1.0 + law.cold_more + 1e-5).contains(&amount(c, law)), "{who}: {c}");
            assert!((0.0..=1.0).contains(&breath_visible(c, 1.0, law)) && (0.0..=1.0).contains(&breath_visible(5.0, c, law)), "{who}: breath {c}");
        }
        assert_eq!(breath_visible(30.0, 0.0, law), 0.0, "{who}: breath in summer");
        let mut last = 0.0;
        for i in 0..80 {
            let c = cold01(40.0 - i as f32, law);
            assert!(c >= last, "{who}: colder air is less cold");
            last = c;
        }
    });
}

/// F2: a pool never claims depth outside itself, and more oil never makes it smaller.
#[test]
fn pools_grow_with_the_oil() {
    storm::<OilLaw>(60, 134, |law, who| {
        let mut last = 0.0;
        for l in [0.0, 0.5, 5.0, 50.0, 200.0] {
            let a = pool_area(l, law);
            assert!(a >= last, "{who}: {l} litres cover {a} m2, less than {last}");
            last = a;
        }
    });
}
