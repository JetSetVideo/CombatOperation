//! VERIFY against RADAR: random parameters (`storm`) and hostile inputs (`HOSTILE`). An `#[ignore]` names a fault that is still open.
use co_law::param::{rand01, storm, HOSTILE};
use co_law::alert::Level;
use co_law::radar::*;
use glam::Vec2;

#[test]
fn numbers_stay_in_their_ranges() {
    storm::<RadarLaw>(300, 81, |law, who| {
        for x in HOSTILE {
            for y in HOSTILE {
                let s = size(x, Level::Hunt, law);
                assert!(s >= 1.0 - law.shrink - 1e-6 && s <= 1.0, "{who}: size({x}) {s}");
                assert!((0.0..=1.0).contains(&disc_alpha(x, y, law)), "{who}: disc_alpha({x},{y})");
                assert!((0.0..=1.0).contains(&follow(x, y, 0.1, law)) && (0.0..=1.0).contains(&follow(0.5, x, y, law)), "{who}: follow {x} {y}");
                let (r, a) = noise_ring(x, y, law);
                assert!(r.is_finite() && r >= 0.0 && (0.0..=1.0).contains(&a), "{who}: noise_ring({x},{y}) {r} {a}");
                let d = Disc::new(x, ui_scale(y), law);
                assert!(d.r_px.is_finite() && d.r_px > 0.0 && d.range_m > 0.0 && d.px_per_m().is_finite(), "{who}: {d:?}");
                assert!(d.place(Vec2::new(x, y), x).is_finite() && d.north(x).is_finite(), "{who}: place {x} {y}");
                assert!(d.north(x).length() < d.r_px, "{who}: the N leaves the paper");
            }
            let r = reach(x);
            assert!(r.open_m.is_finite() && r.walled_m >= 0.0 && r.walled_m <= r.open_m, "{who}: reach({x}) {r:?}");
        }
        let mut last = 2.0;
        for l in Level::ALL {
            let s = size(l.band().0, l, law);
            assert!(s <= last, "{who}: the disc grows with the alert");
            last = s;
        }
    });
}

#[test]
fn a_man_never_seen_shows_no_cone_and_marks_always_fade() {
    storm::<RadarLaw>(200, 82, |law, who| {
        let (mut m, mut seed) = (Memory::default(), 4);
        for i in 0..400 {
            let bad = HOSTILE[i % 14];
            let p = Percept { visible: false, alive: true, heard: if i % 3 == 0 { bad } else { rand01(&mut seed) }, indoor: false, at: Vec2::new(bad, 3.0), yaw: bad };
            m.step(if i % 5 == 0 { bad } else { 0.1 }, &p, i as u32, law);
            assert!(m.cone_alpha(law) == 0.0 && m.know != Know::Seen && m.know != Know::LastSeen, "{who}: {m:?}");
            assert!((0.0..=1.0).contains(&m.mark_alpha(law)) && m.at.is_finite(), "{who}: {m:?}");
        }
        for _ in 0..600 {
            m.step(0.25, &Percept { alive: true, ..Default::default() }, 1, law);
        }
        assert_eq!(m.know, Know::Unknown, "{who}: a mark stays for ever");
    });
}

#[test]
fn tab_sheet_fits_three_screens_for_random_laws() {
    storm::<RadarLaw>(300, 83, |law, who| {
        for (w, h) in [(1280.0, 720.0), (1600.0, 900.0), (1920.0, 1080.0)] {
            let r = tab_layout(w, h, law);
            for (i, a) in r.iter().enumerate() {
                assert!(a.1.size().min_element() > 0.0, "{who} {w}x{h}: {} is empty", a.0);
                for b in &r[..i] {
                    assert!(!a.1.overlaps(&b.1), "{who} {w}x{h}: {} on {}", a.0, b.0);
                }
            }
        }
    });
}
