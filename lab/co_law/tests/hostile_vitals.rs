//! VERIFY against VITALS: random parameters (`storm`) and hostile inputs (`HOSTILE`). An `#[ignore]` names a fault that is still open.
use co_law::param::{rand01, storm, HOSTILE};
use co_law::ammo::*;
use co_law::vitals::*;

#[test]
fn a_long_fight_never_gives_a_segment_back() {
    storm::<VitalsLaw>(400, 91, |law, who| {
        let (mut b, mut s) = (Body::default(), 7);
        let mut lost = 0;
        for i in 0..500 {
            let part = Part::ALL[(rand01(&mut s) * 12.0) as usize];
            let hit = i % 9 == 0;
            if hit {
                let d = if i % 45 == 0 { HOSTILE[i % 14].min(3.0) } else { rand01(&mut s) * 12.0 };
                b.hit(part, d, law);
            }
            let before = b.hp;
            b.step(if i % 7 == 0 { HOSTILE[i % 14] } else { 0.2 }, law);
            assert!(b.hp.is_finite() && (0.0..=b.max).contains(&b.hp), "{who}: {b:?}");
            assert!(b.lost(law) >= lost, "{who}: a segment came back, {before} -> {}", b.hp);
            lost = b.lost(law);
            let e = effects(&b, law);
            assert!((1.0..=2.0).contains(&e.sway) && (law.speed_floor - 1e-6..=1.0).contains(&e.speed), "{who}: {e:?}");
            assert!((1.0..=2.5).contains(&e.breath) && (0.0..=0.45).contains(&e.pause_s) && (0.0..=0.4).contains(&e.page), "{who}: {e:?}");
            assert!(e.limp.iter().chain(&e.numb).all(|v| (0.0..=1.0).contains(v)), "{who}: {e:?}");
        }
    });
}

#[test]
fn torso_and_head_hits_never_return() {
    storm::<VitalsLaw>(200, 92, |law, who| {
        for part in [Part::Head, Part::Neck, Part::Torso, Part::Gut] {
            let mut b = Body::default();
            b.hit(part, 3.0, law);
            let hp = b.hp;
            (0..2000).for_each(|_| b.step(0.1, law));
            assert_eq!(b.hp, hp, "{who}: {part:?} healed");
        }
    });
}

#[test]
fn the_arc_and_the_guard_survive_hostile_input() {
    storm::<VitalsLaw>(200, 93, |law, who| {
        for x in HOSTILE {
            for y in HOSTILE {
                let (f, n) = segment_fill(x, y, law);
                assert!(n >= 3 && n <= MAX_SEGMENTS && f.iter().all(|v| (0.0..=1.0).contains(v)), "{who}: fill({x},{y}) {f:?}");
                assert!(segments_lost(x, y, law) <= n);
            }
            let mut g = GuardLimbs::default();
            for part in Part::ALL {
                g.hit(part, x, Some(true), law);
                g.step(x, law);
                let (speed, spread) = g.effects(law);
                assert!((0.4..=1.0).contains(&speed) && (1.0..=2.5).contains(&spread), "{who}: {x} {speed} {spread}");
            }
        }
    });
}

#[test]
fn every_magazine_is_drawn_inside_its_box() {
    storm::<AmmoLaw>(200, 94, |law, who| {
        for c in &CARTRIDGES {
            for mag in [0, 1, 5, 6, 15, 16, 20, 30, 45, 71, 100, u32::MAX] {
                for (w, h) in [(220.0, 40.0), (120.0, 18.0), (f32::NAN, 40.0), (0.0, 0.0), (f32::INFINITY, -1.0)] {
                    let r = row_layout(mag, w, h, c, law);
                    let (w, h) = (if w.is_finite() { w.max(8.0) } else { 8.0 }, if h.is_finite() { h.max(4.0) } else { 4.0 });
                    assert!(r.icon.is_finite() && r.icon.min_element() > 0.0, "{who} {} {mag}: {r:?}", c.id);
                    for i in 0..r.n {
                        let q = r.at(i) + r.icon;
                        assert!(q.x <= w + 0.01 && q.y <= h + 0.01, "{who} {} {mag} in {w}x{h}: icon {i} ends at {q}", c.id);
                    }
                }
            }
        }
    });
}

#[test]
fn rounds_are_never_made_or_lost() {
    let mut s = 95;
    for _ in 0..3000 {
        let mut n = |m: f32| (rand01(&mut s) * m) as u32;
        let mut g = Gun::new(1 + n(100.0), n(120.0), n(400.0), n(2.0) == 0);
        for _ in 0..12 {
            g.loaded -= n(1.0 + g.loaded as f32).min(g.loaded);
            let before = g.total();
            g.reload();
            assert!(g.total() == before && g.loaded <= g.cap, "{g:?} from {before}");
            let (give, room) = (n(60.0), n(8.0));
            let left = g.take(give, room);
            assert_eq!(g.total() + left, before + give, "{g:?}");
        }
    }
}
