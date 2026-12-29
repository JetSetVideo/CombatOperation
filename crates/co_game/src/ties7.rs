//! Wave 8 ported two laws of wave 7 into `co_core`, which may not depend on `co_law`. A change on either side fails here.
use bevy::math::{Vec2, Vec3};
use co_core::{brush, gauge};
use co_law::{ink, radar};

#[test]
fn the_ported_ring_is_the_radars_own() {
    let law = radar::RadarLaw::default();
    for (w, h) in [(1280.0, 720.0), (1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
        let ui = radar::ui_scale(h);
        assert_eq!(ui, gauge::ui_scale(h));
        for i in 0..=10 {
            let size = 0.58 + 0.042 * i as f32;
            let (disc, screen) = (radar::Disc::new(size, ui, &law), Vec2::new(w, h));
            let arcs = radar::arcs(&disc, size, ui, &law);
            let port = gauge::Ring::wave7(screen, size);
            let near = |a: f32, b: f32, what| assert!((a - b).abs() < 0.01, "{what} at {w}x{h}, size {size}: {a} in co_law, {b} in the port");
            near(disc.r_px, port.r_disc, "map radius");
            near(arcs.alert.r_out, port.r_out, "outer radius");
            near(disc.range_m, port.range_m, "range");
            let c = arcs.centre(screen, 20.0);
            near(c.x, port.c.x, "middle x");
            near(c.y, port.c.y, "middle y");
            for (x, z, yaw) in [(3.0, -9.0, 0.0), (-14.0, 6.0, 1.3), (20.0, 20.0, -2.9)] {
                let (a, b) = (disc.place(Vec2::new(x, z), yaw), port.place(Vec3::new(x, 1.0, z), yaw));
                near(a.x, b.x, "man x");
                near(a.y, b.y, "man y");
            }
        }
    }
}

#[test]
fn the_ported_shape_operators_agree() {
    let ops = [(ink::Op::Or, brush::Op::Or), (ink::Op::And, brush::Op::And), (ink::Op::Not, brush::Op::Not), (ink::Op::Xor, brush::Op::Xor), (ink::Op::Nor, brush::Op::Nor)];
    let d = [-9.0, -1.0, -0.2, 0.0, 0.3, 2.0, 40.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for (a, b) in d.iter().flat_map(|a| d.iter().map(move |b| (*a, *b))) {
        for k in [0.0, 0.5, 4.0, f32::NAN] {
            for (law, port) in ops {
                assert_eq!(ink::combine(law, a, b, k), brush::combine(port, a, b, k), "{law:?} {a} {b} k {k}");
            }
        }
    }
}
