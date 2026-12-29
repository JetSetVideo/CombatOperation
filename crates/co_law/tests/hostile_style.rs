//! VERIFY against STYLE: random parameters (`storm`) and hostile inputs (`HOSTILE`). An `#[ignore]` names a fault that is still open.
use co_law::param::{rand01, storm, HOSTILE};
use co_law::style::*;

#[test]
fn any_two_levels_differ_under_random_weights() {
    let mut least = (9.0f32, String::new());
    storm::<StyleLaw>(100, 161, |law, who| {
        for (i, a) in ALL.iter().enumerate() {
            for b in &ALL[..i] {
                for eye in Eye::ALL {
                    let d = distance(a, b, eye, law);
                    for v in [d.colour, d.form, d.voice, d.world, d.total] {
                        assert!((0.0..=1.0).contains(&v), "{who}: {} {} {d:?}", a.id, b.id);
                    }
                    if d.total < least.0 { least = (d.total, format!("levels {} and {} for {eye:?}, {who}", b.id, a.id)); }
                }
            }
            assert!(distance(a, a, Eye::Normal, law).total < 1e-6, "{who}: a level differs from itself");
        }
    });
    println!("STYLE least distance {:.3}: {}", least.0, least.1);
    assert!(least.0 > 0.2, "{least:?}");
}

#[test]
fn colours_survive_hostile_channels() {
    let law = StyleLaw::default();
    for x in HOSTILE {
        for y in HOSTILE {
            let (a, b) = ([x, y, 0.3], [0.9, y, x]);
            let c = contrast(a, b);
            assert!((1.0..=21.01).contains(&c), "contrast({a:?},{b:?}) {c}");
            assert!((0.0..=1.2).contains(&delta_e(a, b)), "delta_e {}", delta_e(a, b));
            for eye in Eye::ALL {
                assert!(seen(a, eye).iter().all(|v| (0.0..=1.0).contains(v)), "seen({a:?},{eye:?}) {:?}", seen(a, eye));
            }
            assert!(legible(a, b, &law).iter().all(|v| (0.0..=1.0).contains(v)), "legible({a:?},{b:?})");
        }
    }
    let mut s = 1;
    let _ = rand01(&mut s);
}
