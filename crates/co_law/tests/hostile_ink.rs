//! VERIFY against INK: random parameters (`storm`) and hostile inputs (`HOSTILE`). An `#[ignore]` names a fault that is still open.
use co_law::param::{rand01, storm, HOSTILE};
use co_law::ink::*;
use glam::{Vec2, Vec3};

const INKS: [Ink; 4] = [Ink::Brush, Ink::Dots, Ink::Engraving, Ink::Wash];
const SURFACES: [Surface; 6] = [Surface::Stone, Surface::Cloth, Surface::Snow, Surface::Metal, Surface::Wet, Surface::Glass];

#[test]
fn ink_is_0_to_1_for_any_shapes() {
    storm::<InkLaw>(60, 151, |law, who| {
        let mut s = 5;
        for n in 0..14 {
            let mut r = || if rand01(&mut s) < 0.4 { HOSTILE[(rand01(&mut s) * 14.0) as usize] } else { rand01(&mut s) * 60.0 - 30.0 };
            for surface in SURFACES {
                for ink in INKS {
                    let q = Shapes { cast: r(), form: r(), light: r(), refl: r() };
                    let (p, throw, lens, quiet) = (Vec2::new(r(), r()), r(), r(), HOSTILE[n]);
                    let v = ink_at(surface, ink, &q, p, throw, lens, quiet, law);
                    assert!((0.0..=1.0).contains(&v), "{who} {surface:?} {ink:?} {q:?} at {p} throw {throw} lens {lens}: {v}");
                    let t = tone(ink, p, HOSTILE[n], law);
                    assert!((0.0..=1.0).contains(&t), "{who} {ink:?}: tone({p},{}) {t}", HOSTILE[n]);
                    assert!((0.0..=1.0).contains(&dry_brush(r(), r(), r(), HOSTILE[n])), "{who}: dry_brush");
                    let g = outline_guard(HOSTILE[n], r(), r(), r(), law);
                    assert!((0.0..=1.0).contains(&g), "{who}: outline_guard({}) {g}", HOSTILE[n]);
                }
            }
        }
    });
}

/// Decision 5 of PROMPT: at his outline a man differs from the ground on one side at least.
#[test]
fn a_man_never_melts_into_his_background() {
    storm::<InkLaw>(100, 152, |law, who| {
        for i in 0..=20 {
            for j in 0..=20 {
                let (man, behind) = (i as f32 / 20.0, j as f32 / 20.0);
                let line = outline_guard(behind, man, behind, 0.0, law);
                assert!((line - man).abs().max((line - behind).abs()) >= 0.49, "{who}: man {man} on {behind}, line {line}");
            }
        }
    });
}

#[test]
fn a_lamp_never_lights_what_is_above_it() {
    storm::<LampLaw>(300, 153, |law, who| {
        let mut s = 8;
        for i in 0..80 {
            let bad = HOSTILE[i % 14];
            let lamp = Lamp { shade: [Shade::Dish, Shade::Box, Shade::Lantern][i % 3], mast: Vec2::new(1.0, if i % 9 == 0 { bad } else { 0.0 }), mast_r: if i % 11 == 0 { bad } else { 0.08 } };
            let at = Vec3::new(rand01(&mut s) * 20.0 - 10.0, rand01(&mut s) * 8.0, rand01(&mut s) * 20.0 - 10.0);
            assert_eq!(lamp_pool(at, &lamp, law), 0.0, "{who}: light above the bulb at {at}");
            for p in [-at, Vec3::new(bad, -4.0, 1.0), Vec3::new(1.0, bad, bad)] {
                let v = lamp_pool(p, &lamp, law);
                assert!((0.0..=1.0).contains(&v), "{who}: {lamp:?} at {p}: {v}");
            }
            assert!(wall_top(bad, law) <= 0.0, "{who}: wall_top({bad}) {}", wall_top(bad, law));
        }
    });
}

/// E4 seen from outside: along the old seam (-Z) and at two zooms the same directions carry the same stars.
#[test]
fn stars_do_not_move_with_the_lens() {
    let law = SkyLaw::default();
    let (mut both, mut one) = (0, 0);
    for i in 0..1_000_000 {
        let a = (i % 1000) as f32 / 1000.0 * 0.6 - 0.3;
        let e = 0.10 + (i / 1000) as f32 / 1000.0 * 0.4;
        let d = Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos());
        let see = |fov: f32| star_light(d, &Lens::look(Vec3::new(0.0, 0.3, -1.0).normalize(), fov, 1080.0), &law, |_| 1.0) > 0.5;
        match (see(52.0), see(26.0)) {
            (true, true) => both += 1,
            (false, true) => one += 1,
            _ => {}
        }
    }
    println!("INK sky: {both} star samples in both lenses, {one} only in the long lens");
    assert!(both > 50 && one == 0, "both {both}, only zoomed {one}");
}
