//! VERIFY against MISSION: random parameters (`storm`) and hostile inputs (`HOSTILE`). An `#[ignore]` names a fault that is still open.
use co_law::param::{rand01, storm, HOSTILE};
use co_law::mission::*;

#[test]
fn the_hostage_always_gets_three_warnings_in_order() {
    let (mut least, mut shot) = (f32::MAX, 0);
    storm::<HostageLaw>(400, 171, |law, who| {
        let (mut h, mut s) = (Hostage::default(), 4);
        let mut seen = vec![];
        let (mut t, mut warned) = (0.0f32, None);
        for i in 0..4000 {
            let x = HOSTILE[i % 14];
            let sc = Scene { alert: if i % 5 == 0 { x } else { 1.0 }, clock01: if i % 7 == 0 { x } else { 1.0 }, shocks: if rand01(&mut s) < 0.5 { u32::MAX } else { 0 }, captor: true, freed: false };
            let dt = if i % 9 == 0 { x } else { 0.25 };
            t += if dt.is_finite() { dt.clamp(0.0, 0.25) } else { 0.0 };
            let left = h.least_s(law);
            assert!(left.is_finite() && left >= 0.0, "{who}: least_s {left}");
            if let Some(st) = h.step(dt, &sc, law) {
                if st == Stage::Warn1 { warned = Some(t) }
                seen.push(st);
            }
            assert!((0.0..=1.0).contains(&h.danger) && (0.0..=1.0).contains(&h.fright), "{who}: {h:?}");
            if h.stage == Stage::Executed { break }
        }
        // Slow laws may not get to the shot in this time; whatever came, came in this order and none was skipped.
        let order = [Stage::Warn1, Stage::Warn2, Stage::Warn3, Stage::Executed];
        assert!(seen.len() <= 4 && seen[..] == order[..seen.len()], "{who}: {seen:?}");
        if seen.len() == 4 {
            shot += 1;
            least = least.min(t - warned.unwrap());
        }
    });
    println!("MISSION worst case: {least:.2} s from the first warning to the shot");
    assert!(least > 1.0 && shot > 300, "{shot} of 401 laws got to the shot");
}

#[test]
fn clocks_and_marks_stay_bounded() {
    storm::<ClockLaw>(300, 172, |law, who| {
        for x in HOSTILE {
            let f = fair_total_s(x, x, true, law);
            assert!(f.is_finite() && f > 0.0, "{who}: fair_total_s({x}) {f}");
            let mut c = Clock::new(x);
            for y in HOSTILE {
                c.step(y, true, false);
                assert!((0.0..=1.0).contains(&c.left01()) && c.beat(law) <= 4, "{who}: Clock::new({x}) step {y}: {c:?}");
            }
        }
        for s in &STAKES {
            assert!(s.total_s(law).is_finite() && s.total_s(law) > 0.0, "{who}: level {}", s.level);
        }
    });
    storm::<IntelLaw>(300, 173, |law, who| {
        let mut m = Mark::new([1.0, 0.0, 2.0], [9.0, 0.0, 2.0], f32::NAN);
        for i in 0..200 {
            let x = HOSTILE[i % 14];
            m.step(if i % 3 == 0 { x } else { 0.1 }, (x, i % 2 == 0), (HOSTILE[(i * 5) % 14], i % 4 == 0), false, law);
            assert!((0.0..=1.0).contains(&m.certainty()), "{who}: {m:?}");
            let (shake, gap, _) = m.pencil(law);
            assert!(shake.is_finite() && shake >= 0.0 && (0.0..=0.5).contains(&gap), "{who}: {m:?} {shake} {gap}");
        }
    });
    storm::<SecretLaw>(300, 174, |law, who| {
        for x in HOSTILE {
            assert!((0.0..=1.0).contains(&chalk(x, true, law)) && chalk(x, false, law) == 0.0, "{who}: chalk({x})");
        }
    });
}

/// H1: a miss or a death never locks the exit, on any level, in any order.
#[test]
fn every_level_can_still_be_finished() {
    for s in &STAKES {
        let mut o: Vec<Obj> = s.asks.iter().map(|&(id, required)| Obj { id, required, done: false, lost: false }).collect();
        assert!(completable(&o), "level {} starts locked", s.level);
        apply(&mut o, s.timed.objective, &s.timed.miss);
        if let Change::Promotes { objective, .. } = &s.timed.miss {
            assert!(o.iter().any(|x| x.id == *objective && x.required), "level {}: nothing took the lost objective's place", s.level);
        }
        assert!(completable(&o), "level {}: locked after the clock, {o:?}", s.level);
        if let Some(c) = &s.captive {
            apply(&mut o, c.objective, &c.dies);
            assert!(completable(&o), "level {}: locked after the death, {o:?}", s.level);
            let mut o: Vec<Obj> = s.asks.iter().map(|&(id, required)| Obj { id, required, done: false, lost: false }).collect();
            apply(&mut o, c.objective, &c.dies);
            assert!(completable(&o), "level {}: locked after the death alone, {o:?}", s.level);
            apply(&mut o, s.timed.objective, &s.timed.miss);
            assert!(completable(&o), "level {}: locked after the death, then the clock, {o:?}", s.level);
        }
    }
}
