//! SETS-B composite prop helpers (rail yard, docks, jungle). Owner: SETS-B (wave 2).
//! Built on `Kit::prop` / `Kit::glow` (decoration, no collision) plus `Kit::cbx` only where a
//! thing must block (cover). Colours are sRGB like the rest of the kit.
//! Trick used for rolling stock / containers / cars: the gameplay box stays one solid, the detail
//! is "through-props" a few cm wider than the solid so they poke out on both faces (one prop =
//! the same rib/wheel/band on both sides).
use super::kit::*;
use crate::def::PropShape;
use co_core::MaterialId::{self, *};
use co_core::Vec3;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const BX: PropShape = PropShape::Box;
pub const CYL: PropShape = PropShape::Cylinder;
pub const CONE: PropShape = PropShape::Cone;
pub const SPH: PropShape = PropShape::Sphere;
pub const CAP: PropShape = PropShape::Capsule;
pub const WEDGE: PropShape = PropShape::Wedge;
pub const TORUS: PropShape = PropShape::Torus;
pub const Q: f32 = FRAC_PI_2;
pub const R0: Vec3 = Vec3::ZERO;

pub const INKY: [f32; 3] = [0.07, 0.065, 0.06];
pub const STEEL_D: [f32; 3] = [0.20, 0.20, 0.21];
pub const CHROME: [f32; 3] = [0.80, 0.82, 0.84];
pub const SODIUM: [f32; 3] = [1.0, 0.62, 0.22];
pub const GLASS_C: [f32; 3] = [0.22, 0.27, 0.32];

/// Deterministic 0..1 hash (variety without an RNG).
pub fn h01(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Euler (yaw, pitch, 0) that turns the unit shape's +Y axis onto `d`.
pub fn orient(d: Vec3) -> Vec3 {
    let n = d.normalize_or_zero();
    Vec3::new(n.x.atan2(n.z), n.y.clamp(-1.0, 1.0).acos(), 0.0)
}

/// Append " landmark" to the tags of every prop added since index `from` (CAMERA2 intro framing).
pub fn tag_landmark(k: &mut Kit, from: usize) {
    for p in k.l.props.iter_mut().skip(from) {
        p.tag.push_str(" landmark");
    }
}

/// Axis-aligned box prop.
pub fn pb(k: &mut Kit, c: Vec3, s: Vec3, col: [f32; 3], m: MaterialId, tag: &str) -> usize {
    k.prop(BX, c, s, R0, col, m, tag)
}
/// Box prop from two corners.
pub fn pbb(k: &mut Kit, a: Vec3, b: Vec3, col: [f32; 3], m: MaterialId, tag: &str) -> usize {
    let (lo, hi) = (a.min(b), a.max(b));
    k.prop(BX, (lo + hi) * 0.5, hi - lo, R0, col, m, tag)
}
/// Cylinder of radius `r` from `a` to `b`.
pub fn rod(k: &mut Kit, a: Vec3, b: Vec3, r: f32, col: [f32; 3], m: MaterialId, tag: &str) -> usize {
    k.prop(CYL, (a + b) * 0.5, Vec3::new(2.0 * r, (b - a).length(), 2.0 * r), orient(b - a), col, m, tag)
}
/// Square-section beam from `a` to `b`.
pub fn beam(k: &mut Kit, a: Vec3, b: Vec3, w: f32, col: [f32; 3], m: MaterialId, tag: &str) -> usize {
    k.prop(BX, (a + b) * 0.5, Vec3::new(w, (b - a).length(), w), orient(b - a), col, m, tag)
}
/// Wheel / disc of radius `r`, thickness `t`, axle along X (`axle_x`) or Z.
pub fn disc(k: &mut Kit, c: Vec3, r: f32, t: f32, axle_x: bool, col: [f32; 3], tag: &str) -> usize {
    let d = if axle_x { Vec3::X } else { Vec3::Z };
    k.prop(CYL, c, Vec3::new(2.0 * r, t, 2.0 * r), orient(d), col, Rubber, tag)
}
/// Gable roof (two wedges) over [x0,x1]x[z0,z1] from eave height `y`, ridge `h` above it.
/// Ridge runs along Z when `ridge_z`, else along X.
#[allow(clippy::too_many_arguments)]
pub fn gable(k: &mut Kit, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, h: f32, ridge_z: bool, col: [f32; 3], m: MaterialId, tag: &str) {
    let (cx, cz) = ((x0 + x1) * 0.5, (z0 + z1) * 0.5);
    if ridge_z {
        let hw = (x1 - x0) * 0.5;
        // wedge: tall side at local -X (sits on the ridge), yaw PI mirrors it
        k.prop(WEDGE, Vec3::new(cx + hw * 0.5, y + h * 0.5, cz), Vec3::new(hw, h, z1 - z0), R0, col, m, tag);
        k.prop(WEDGE, Vec3::new(cx - hw * 0.5, y + h * 0.5, cz), Vec3::new(hw, h, z1 - z0), Vec3::new(PI, 0.0, 0.0), col, m, tag);
    } else {
        let hd = (z1 - z0) * 0.5;
        k.prop(WEDGE, Vec3::new(cx, y + h * 0.5, cz - hd * 0.5), Vec3::new(hd, h, x1 - x0), Vec3::new(Q, 0.0, 0.0), col, m, tag);
        k.prop(WEDGE, Vec3::new(cx, y + h * 0.5, cz + hd * 0.5), Vec3::new(hd, h, x1 - x0), Vec3::new(-Q, 0.0, 0.0), col, m, tag);
    }
}

// ------------------------------------------------------------------ rail yard (M5)

/// Box-wagon gameplay solids: a narrow underframe core (x±0.6, y 0..1.05) + the body (x±1.5, y 1.05..h).
/// The recess under the body shows the wheels and a real shadow void (ink reads "rolling stock", not "crate").
pub fn wagon_solids(k: &mut Kit, x: f32, z0: f32, z1: f32, h: f32, col: [f32; 3]) {
    k.cbx(Vec3::new(x - 0.6, 0.0, z0 + 0.4), Vec3::new(x + 0.6, 1.05, z1 - 0.4), Steel, [0.08, 0.08, 0.08], "wagon");
    k.cbx(Vec3::new(x - 1.5, 1.05, z0), Vec3::new(x + 1.5, h, z1), SheetMetal, col, "wagon");
}

/// Dress a DR two-axle box wagon whose gameplay solid is x±1.5, y 0..h, z0..z1 (along Z).
/// `hollow` = walk-in wagon (walls, not a block): ribs/door are per-side plates, no roof prop.
pub fn dr_wagon(k: &mut Kit, x: f32, z0: f32, z1: f32, h: f32, col: [f32; 3], hollow: bool) {
    let (zc, len) = ((z0 + z1) * 0.5, z1 - z0);
    let dark = [col[0] * 0.62, col[1] * 0.62, col[2] * 0.62];
    let side = |k: &mut Kit, z: f32, y0: f32, y1: f32, dz: f32, c: [f32; 3], tag: &str| {
        if hollow {
            for s in [-1.0f32, 1.0] {
                pbb(k, Vec3::new(x + s * 1.5, y0, z - dz * 0.5), Vec3::new(x + s * 1.56, y1, z + dz * 0.5), c, SheetMetal, tag);
            }
        } else {
            pb(k, Vec3::new(x, (y0 + y1) * 0.5, z), Vec3::new(3.08, y1 - y0, dz), c, SheetMetal, tag);
        }
    };
    // dark underframe band (reads as the void under the body) + 2 axles + leaf springs
    if hollow {
        pb(k, Vec3::new(x, 0.55, zc), Vec3::new(3.05, 1.0, len - 0.5), INKY, Steel, "wagon underframe");
    }
    for s in [-1.0f32, 1.0] {
        let az = zc + s * len * 0.3;
        if hollow {
            disc(k, Vec3::new(x, 0.62, az), 0.5, 3.16, true, STEEL_D, "wheelset");
        } else {
            // two wheels on the 1435 mm gauge, under the body edge
            for wx in [-0.75f32, 0.75] {
                disc(k, Vec3::new(x + wx, 0.6, az), 0.46, 0.14, true, STEEL_D, "wheel");
            }
        }
        // buffer beam (red on DR) + two buffers per end
        let ez = if s > 0.0 { z1 } else { z0 };
        pb(k, Vec3::new(x, 1.05, ez + s * 0.06), Vec3::new(2.9, 0.38, 0.14), [0.55, 0.10, 0.08], Steel, "buffer beam");
        for bx in [-0.88f32, 0.88] {
            rod(k, Vec3::new(x + bx, 1.05, ez), Vec3::new(x + bx, 1.05, ez + s * 0.55), 0.13, STEEL_D, Steel, "buffer");
        }
    }
    // vertical stanchions (skip the door bay), sliding door, door rail
    let n = (len / 2.4) as i32;
    for i in 1..n {
        let z = z0 + i as f32 * len / n as f32;
        if (z - zc).abs() < 1.4 {
            continue;
        }
        side(k, z, 1.15, h - 0.12, 0.10, dark, "wagon rib");
    }
    // a walk-in wagon shows its door slid open (the doorway itself stays clear)
    let dz = if hollow { zc + 2.15 } else { zc };
    side(k, dz, 1.15, 3.35, 2.1, [col[0] * 0.85, col[1] * 0.85, col[2] * 0.85], "sliding door");
    // DR placard (white field) near one end
    side(k, z0 + len * 0.2, 2.7, 3.1, 1.0, [0.86, 0.84, 0.78], "DR placard");
    // curved roof (flattened cylinder along Z)
    if !hollow {
        k.prop(CYL, Vec3::new(x, h, zc), Vec3::new(3.12, len + 0.1, 0.6), orient(Vec3::Z), [0.38, 0.37, 0.36], SheetMetal, "wagon roof");
    }
}

/// DR tank wagon: chassis + tank core (2 solids) dressed as a black tank with an orange band.
pub fn tank_wagon(k: &mut Kit, x: f32, z0: f32, z1: f32) {
    let (zc, len) = ((z0 + z1) * 0.5, z1 - z0);
    k.cbx(Vec3::new(x - 1.4, 0.0, z0), Vec3::new(x + 1.4, 1.25, z1), Steel, [0.10, 0.10, 0.10], "tank wagon");
    k.cbx(Vec3::new(x - 0.85, 1.25, z0 + 0.3), Vec3::new(x + 0.85, 3.05, z1 - 0.3), Steel, [0.12, 0.12, 0.12], "tank wagon");
    k.prop(CYL, Vec3::new(x, 2.2, zc), Vec3::new(2.4, len - 0.4, 2.2), orient(Vec3::Z), [0.12, 0.12, 0.13], Steel, "tank");
    for s in [-1.0f32, 1.0] {
        k.prop(SPH, Vec3::new(x, 2.2, zc + s * (len * 0.5 - 0.2)), Vec3::new(2.4, 2.2, 0.7), R0, [0.12, 0.12, 0.13], Steel, "tank end");
        disc(k, Vec3::new(x, 0.6, zc + s * len * 0.3), 0.5, 3.0, true, STEEL_D, "wheelset");
        let sz = zc + s * len * 0.22;
        k.prop(TORUS, Vec3::new(x, 2.2, sz), Vec3::new(2.95, 0.4, 2.7), orient(Vec3::Z), [0.6, 0.6, 0.6], Steel, "tank strap");
    }
    k.prop(CYL, Vec3::new(x, 3.4, zc), Vec3::new(0.9, 0.5, 0.9), R0, [0.15, 0.15, 0.15], Steel, "dome");
    pb(k, Vec3::new(x, 3.35, zc), Vec3::new(0.4, 0.05, len * 0.6), [0.30, 0.30, 0.30], Steel, "catwalk");
    k.prop(CYL, Vec3::new(x, 2.2, zc), Vec3::new(2.44, 1.2, 2.24), orient(Vec3::Z), [0.85, 0.42, 0.10], Steel, "hazard band");
    pb(k, Vec3::new(x, 0.55, zc), Vec3::new(2.85, 0.9, len - 0.6), INKY, Steel, "wagon underframe");
}

/// DR class V 100 diesel (centre cab), along Z from z0 (14 m): 2 solids (frame + hood) + props.
pub fn v100(k: &mut Kit, x: f32, z0: f32) {
    let z1 = z0 + 14.0;
    let zc = (z0 + z1) * 0.5;
    let red = [0.58, 0.10, 0.10];
    let ivory = [0.88, 0.84, 0.70];
    let roof = [0.42, 0.42, 0.42];
    k.cbx(Vec3::new(x - 1.55, 0.0, z0 + 0.3), Vec3::new(x + 1.55, 1.35, z1 - 0.3), Steel, [0.08, 0.08, 0.08], "loco frame");
    k.cbx(Vec3::new(x - 1.15, 1.35, z0 + 0.7), Vec3::new(x + 1.15, 3.25, z1 - 0.7), Steel, red, "loco hood");
    for bz in [z0 + 3.0, z1 - 3.0] {
        pb(k, Vec3::new(x, 0.75, bz), Vec3::new(3.14, 0.55, 3.0), [0.12, 0.12, 0.12], Steel, "bogie");
        for d in [-0.95f32, 0.95] {
            disc(k, Vec3::new(x, 0.55, bz + d), 0.5, 3.2, true, STEEL_D, "wheelset");
        }
        pb(k, Vec3::new(x, 1.05, bz), Vec3::new(3.18, 0.18, 0.5), [0.6, 0.55, 0.15], Steel, "axle box");
    }
    pb(k, Vec3::new(x, 1.2, zc), Vec3::new(3.16, 0.32, 13.3), red, Steel, "loco skirt");
    pb(k, Vec3::new(x, 1.38, zc), Vec3::new(3.17, 0.06, 13.3), ivory, Steel, "loco stripe");
    pb(k, Vec3::new(x, 2.35, zc), Vec3::new(2.34, 0.22, 12.5), ivory, Steel, "loco band");
    pb(k, Vec3::new(x, 3.3, zc), Vec3::new(2.2, 0.1, 12.5), roof, Steel, "hood roof");
    // centre cab (off-centre like the real one): long hood toward z0, short toward z1
    let cz = z0 + 8.6;
    pb(k, Vec3::new(x, 2.85, cz), Vec3::new(3.0, 2.95, 2.6), red, Steel, "cab");
    k.prop(CYL, Vec3::new(x, 4.32, cz), Vec3::new(3.0, 2.6, 0.5), orient(Vec3::Z), roof, Steel, "cab roof");
    pb(k, Vec3::new(x, 3.45, cz), Vec3::new(3.04, 0.2, 2.64), ivory, Steel, "cab band");
    for s in [-1.0f32, 1.0] {
        k.glow(BX, Vec3::new(x, 3.75, cz + s * 1.31), Vec3::new(2.2, 0.75, 0.04), R0, [0.95, 0.80, 0.50], 3.0, "cab window");
        k.glow(BX, Vec3::new(x + s * 1.51, 3.75, cz), Vec3::new(0.04, 0.75, 1.0), R0, [0.95, 0.80, 0.50], 3.0, "cab window");
    }
    for i in 0..4 {
        let z = z0 + 1.6 + i as f32 * 1.3;
        pb(k, Vec3::new(x, 2.85, z), Vec3::new(2.36, 0.5, 0.9), [0.30, 0.06, 0.06], Steel, "louvre");
    }
    k.prop(CYL, Vec3::new(x, 3.38, z0 + 3.0), Vec3::new(1.2, 0.18, 1.2), R0, [0.15, 0.15, 0.15], Steel, "fan");
    for (ez, s) in [(z0, -1.0f32), (z1, 1.0)] {
        pb(k, Vec3::new(x, 2.3, ez - s * 0.66), Vec3::new(1.6, 1.2, 0.1), [0.18, 0.18, 0.18], Steel, "grille");
        pb(k, Vec3::new(x, 1.05, ez - s * 0.25), Vec3::new(3.0, 0.4, 0.14), [0.55, 0.10, 0.08], Steel, "buffer beam");
        let lamp = if s > 0.0 { [1.0, 0.95, 0.8] } else { [1.0, 0.15, 0.1] };
        for bx in [-0.88f32, 0.88] {
            rod(k, Vec3::new(x + bx, 1.05, ez - s * 0.3), Vec3::new(x + bx, 1.05, ez + s * 0.3), 0.13, STEEL_D, Steel, "buffer");
            disc(k, Vec3::new(x + bx, 1.05, ez + s * 0.32), 0.21, 0.06, false, [0.3, 0.3, 0.3], "buffer head");
            k.glow(CYL, Vec3::new(x + bx * 0.75, 1.6, ez - s * 0.6), Vec3::new(0.24, 0.06, 0.24), orient(Vec3::Z), lamp, 3.0, "loco lamp");
        }
        k.glow(CYL, Vec3::new(x, 3.05, ez - s * 0.66), Vec3::new(0.24, 0.06, 0.24), orient(Vec3::Z), [1.0, 0.95, 0.8], 3.0, "loco lamp");
        let cab_edge = cz + s * 1.3;
        for hx in [-1.45f32, 1.45] {
            rod(k, Vec3::new(x + hx, 2.4, ez - s * 0.6), Vec3::new(x + hx, 2.4, cab_edge), 0.025, [0.85, 0.80, 0.30], Steel, "handrail");
        }
    }
    rod(k, Vec3::new(x + 0.4, 4.55, cz), Vec3::new(x + 0.4, 4.75, cz - 0.4), 0.05, [0.6, 0.6, 0.6], Steel, "horn");
    pb(k, Vec3::new(x, 2.9, z0 + 2.2), Vec3::new(2.37, 0.3, 0.8), ivory, Steel, "DR roundel");
}

/// Hl light signal on a post (DR): head with one lit lamp + one dark.
pub fn hl_signal(k: &mut Kit, x: f32, z: f32, h: f32, lit: [f32; 3]) {
    rod(k, Vec3::new(x, 0.0, z), Vec3::new(x, h, z), 0.08, [0.75, 0.75, 0.72], Steel, "signal post");
    pb(k, Vec3::new(x, h + 0.55, z), Vec3::new(0.55, 1.2, 0.15), INKY, Steel, "signal head");
    pb(k, Vec3::new(x, h + 0.55, z - 0.08), Vec3::new(0.62, 1.26, 0.03), [0.85, 0.85, 0.82], Steel, "signal plate");
    k.glow(SPH, Vec3::new(x, h + 0.85, z - 0.12), Vec3::splat(0.22), R0, lit, 4.0, "signal lamp");
    k.prop(SPH, Vec3::new(x, h + 0.35, z - 0.12), Vec3::splat(0.2), R0, [0.15, 0.15, 0.12], Glass, "signal lamp off");
}

/// Signal gantry (Signalbrücke) across the tracks at `z`, masts at x0 / x1, beam at `h`.
pub fn signal_gantry(k: &mut Kit, x0: f32, x1: f32, z: f32, h: f32, heads: &[(f32, [f32; 3])]) {
    let col = [0.30, 0.31, 0.30];
    for x in [x0, x1] {
        pbb(k, Vec3::new(x - 0.6, 0.0, z - 0.6), Vec3::new(x + 0.6, 0.5, z + 0.6), [0.45, 0.44, 0.42], Concrete, "gantry plinth");
        for (dx, dz) in [(-0.35f32, -0.35f32), (0.35, -0.35), (-0.35, 0.35), (0.35, 0.35)] {
            beam(k, Vec3::new(x + dx, 0.5, z + dz), Vec3::new(x + dx * 0.6, h + 1.0, z + dz * 0.6), 0.1, col, Steel, "gantry mast");
        }
        for i in 0..2 {
            let y0 = 0.6 + i as f32 * (h / 2.0);
            beam(k, Vec3::new(x - 0.3, y0, z - 0.33), Vec3::new(x + 0.27, y0 + h / 2.0, z - 0.33), 0.05, col, Steel, "gantry brace");
        }
    }
    for y in [h, h + 0.9] {
        pbb(k, Vec3::new(x0, y - 0.07, z - 0.37), Vec3::new(x1, y + 0.07, z + 0.37), col, Steel, "gantry chord");
    }
    let bays = ((x1 - x0) / 4.0).round().max(1.0) as i32;
    for i in 0..bays {
        let a = x0 + (x1 - x0) * i as f32 / bays as f32;
        let b = x0 + (x1 - x0) * (i + 1) as f32 / bays as f32;
        let (ya, yb) = if i % 2 == 0 { (h, h + 0.9) } else { (h + 0.9, h) };
        beam(k, Vec3::new(a, ya, z - 0.3), Vec3::new(b, yb, z - 0.3), 0.05, col, Steel, "gantry lattice");
    }
    pb(k, Vec3::new((x0 + x1) * 0.5, h + 0.95, z), Vec3::new(x1 - x0, 0.06, 0.9), [0.25, 0.25, 0.25], Steel, "gantry walkway");
    for &(x, lit) in heads {
        pb(k, Vec3::new(x, h - 0.7, z - 0.45), Vec3::new(0.6, 1.3, 0.15), INKY, Steel, "signal head");
        k.glow(SPH, Vec3::new(x, h - 0.4, z - 0.55), Vec3::splat(0.26), R0, lit, 4.5, "signal lamp");
    }
}

/// Sodium yard lamp: concrete pole, arm toward `arm` (unit xz), glowing orange lens.
/// Returns the lens position (for an optional real light).
pub fn sodium_lamp(k: &mut Kit, x: f32, z: f32, h: f32, arm: Vec3) -> Vec3 {
    rod(k, Vec3::new(x, 0.0, z), Vec3::new(x, h, z), 0.11, [0.55, 0.55, 0.52], Concrete, "lamp pole");
    let tip = Vec3::new(x, h, z) + arm * 1.6 + Vec3::Y * 0.25;
    rod(k, Vec3::new(x, h - 0.1, z), tip, 0.05, [0.40, 0.40, 0.40], Steel, "lamp arm");
    let yaw = Vec3::new(arm.x.atan2(arm.z), 0.0, 0.0);
    k.prop(BX, tip, Vec3::new(0.45, 0.16, 0.7), yaw, [0.30, 0.30, 0.30], Steel, "lamp head");
    let lens = tip - Vec3::Y * 0.11;
    k.glow(BX, lens, Vec3::new(0.36, 0.06, 0.55), yaw, SODIUM, 6.0, "sodium lamp");
    lens
}

/// Buffer stop (Prellbock) at a track end; traffic comes from `-dir_z`. Solid = cover (1.3 m).
pub fn buffer_stop(k: &mut Kit, x: f32, z: f32, dir_z: f32) {
    k.cbx(Vec3::new(x - 1.2, 0.0, z - 0.6), Vec3::new(x + 1.2, 1.3, z + 0.6), Steel, [0.20, 0.18, 0.16], "buffer stop");
    pb(k, Vec3::new(x, 1.05, z - dir_z * 0.65), Vec3::new(2.6, 0.45, 0.12), [0.85, 0.85, 0.82], Steel, "stop beam");
    for i in 0..2 {
        pb(k, Vec3::new(x - 0.65 + i as f32 * 1.3, 1.05, z - dir_z * 0.72), Vec3::new(0.5, 0.45, 0.03), [0.75, 0.12, 0.10], Steel, "stop stripe");
    }
    for bx in [-0.88f32, 0.88] {
        rod(k, Vec3::new(x + bx, 1.05, z - dir_z * 0.6), Vec3::new(x + bx, 1.05, z - dir_z * 1.0), 0.14, STEEL_D, Steel, "buffer");
    }
}

/// Stack of concrete sleepers (cover, solid) with spacer lines as props. Long axis X if `along_x`.
pub fn sleeper_stack(k: &mut Kit, x: f32, z: f32, along_x: bool, layers: u32) {
    let (sx, sz) = if along_x { (2.6, 1.6) } else { (1.6, 2.6) };
    let h = 0.24 * layers as f32;
    k.cbx(Vec3::new(x - sx * 0.5, 0.0, z - sz * 0.5), Vec3::new(x + sx * 0.5, h, z + sz * 0.5), Concrete, [0.62, 0.60, 0.56], "sleeper stack");
    for i in (2..layers).step_by(2) {
        let y = 0.24 * i as f32;
        pb(k, Vec3::new(x, y, z), Vec3::new(sx + 0.04, 0.04, sz + 0.04), [0.32, 0.30, 0.28], Wood, "stack spacer");
    }
}

/// Ballast bed + optional sleepers for a track centred on `x` from z0 to z1.
pub fn ballast(k: &mut Kit, x: f32, z0: f32, z1: f32, sleepers: &[(f32, f32)]) {
    pbb(k, Vec3::new(x - 1.6, 0.0, z0), Vec3::new(x + 1.6, 0.05, z1), [0.30, 0.28, 0.26], Dirt, "ballast");
    for &(a, b) in sleepers {
        let n = ((b - a) / 0.9) as i32;
        for i in 0..=n {
            pb(k, Vec3::new(x, 0.07, a + i as f32 * 0.9), Vec3::new(2.5, 0.05, 0.26), [0.26, 0.20, 0.15], Wood, "sleeper");
        }
    }
}

/// BT-11 style GDR border watchtower (silhouette, props only): shaft, cab, lit window band, searchlight.
pub fn gdr_tower(k: &mut Kit, x: f32, z: f32, h: f32) {
    let c = [0.62, 0.62, 0.58];
    pb(k, Vec3::new(x, h * 0.5, z), Vec3::new(1.4, h, 1.4), c, Concrete, "tower shaft");
    pb(k, Vec3::new(x, h + 1.1, z), Vec3::new(2.6, 2.2, 2.6), c, Concrete, "tower cab");
    k.glow(BX, Vec3::new(x, h + 1.25, z), Vec3::new(2.64, 0.75, 2.64), R0, [0.85, 0.90, 0.60], 1.4, "tower windows");
    pb(k, Vec3::new(x, h + 2.3, z), Vec3::new(3.0, 0.2, 3.0), [0.35, 0.35, 0.33], Concrete, "tower roof");
    k.prop(CYL, Vec3::new(x, h + 2.65, z), Vec3::new(0.6, 0.5, 0.6), R0, INKY, Steel, "searchlight");
    k.glow(CYL, Vec3::new(x, h + 2.65, z + 0.31), Vec3::new(0.45, 0.04, 0.45), orient(Vec3::Z), [1.0, 0.97, 0.85], 6.0, "searchlight lens");
    rod(k, Vec3::new(x + 0.9, h + 2.4, z), Vec3::new(x + 0.9, h + 4.0, z), 0.03, [0.5, 0.5, 0.5], Steel, "antenna");
}

/// Border wall run (props): slabs + pipe top (Rohrauflage) from x0 to x1 at z.
pub fn border_wall(k: &mut Kit, x0: f32, x1: f32, z: f32, h: f32) {
    let c = [0.70, 0.69, 0.64];
    pbb(k, Vec3::new(x0, 0.0, z - 0.2), Vec3::new(x1, h, z + 0.2), c, Concrete, "border wall");
    rod(k, Vec3::new(x0, h + 0.3, z), Vec3::new(x1, h + 0.3, z), 0.32, [0.80, 0.79, 0.74], Concrete, "wall pipe");
    let n = ((x1 - x0) / 7.2) as i32;
    for i in 0..=n {
        pb(k, Vec3::new(x0 + i as f32 * 7.2, h * 0.5, z), Vec3::new(0.08, h, 0.46), [0.52, 0.51, 0.48], Concrete, "wall joint");
    }
}

/// Czech hedgehog (anti-vehicle obstacle): three crossed rails (props).
pub fn hedgehog(k: &mut Kit, x: f32, z: f32, yaw: f32) {
    let c = [0.25, 0.20, 0.17];
    let o = Vec3::new(x, 0.6, z);
    let (s, cy) = yaw.sin_cos();
    for d in [Vec3::new(1.0, 0.8, 0.0), Vec3::new(-0.5, 0.8, 0.87), Vec3::new(-0.5, 0.8, -0.87)] {
        let r = Vec3::new(d.x * cy + d.z * s, d.y, -d.x * s + d.z * cy).normalize() * 0.9;
        beam(k, o - r, o + r, 0.14, c, Steel, "hedgehog");
    }
}

/// Prefab block (Plattenbau) silhouette with floor bands and a few lit windows on the +Z face.
pub fn plattenbau(k: &mut Kit, x0: f32, z0: f32, w: f32, d: f32, floors: u32, seed: u32) {
    let h = floors as f32 * 2.8;
    pbb(k, Vec3::new(x0, 0.0, z0), Vec3::new(x0 + w, h, z0 + d), [0.58, 0.57, 0.53], Concrete, "plattenbau");
    for f in 0..floors {
        let y = f as f32 * 2.8 + 1.5;
        pbb(k, Vec3::new(x0 - 0.05, y - 0.45, z0 - 0.05), Vec3::new(x0 + w + 0.05, y + 0.45, z0 + d + 0.05), [0.24, 0.24, 0.26], Concrete, "window band");
        for j in 0..(w / 2.4) as u32 {
            if h01(seed * 977 + f * 31 + j) < 0.06 {
                k.glow(BX, Vec3::new(x0 + 1.2 + j as f32 * 2.4, y, z0 + d + 0.08), Vec3::new(1.3, 0.85, 0.05), R0, [1.0, 0.82, 0.48], 2.2, "lit window");
            }
        }
    }
    pbb(k, Vec3::new(x0 - 0.1, h, z0 - 0.1), Vec3::new(x0 + w + 0.1, h + 0.3, z0 + d + 0.1), [0.40, 0.40, 0.38], Concrete, "plattenbau roof");
}

/// Low cover post (crate / sack pile) for TACTICS' bot posts: one solid, centre (x, z) on floor `y`.
/// `band` adds one darker lid-band prop.
#[allow(clippy::too_many_arguments)]
pub fn cover_crate(k: &mut Kit, x: f32, y: f32, z: f32, w: f32, d: f32, h: f32, col: [f32; 3], band: bool) {
    k.cbx(Vec3::new(x - w * 0.5, y, z - d * 0.5), Vec3::new(x + w * 0.5, y + h, z + d * 0.5), Wood, col, "post crate");
    if band {
        pb(k, Vec3::new(x, y + h - 0.12, z), Vec3::new(w + 0.04, 0.08, d + 0.04), [col[0] * 0.6, col[1] * 0.6, col[2] * 0.6], Wood, "crate band");
    }
}

// ------------------------------------------------------------------ vehicles (M5/M6)

/// Period saloon dressing over a body box of len x wid (y 0..body_h), long axis X if `along_x`, nose +.
/// Adds cabin + roof, pillars, 4 wheels, chrome bumpers, lamps. If `solid`, also adds the body solid.
#[allow(clippy::too_many_arguments)]
pub fn saloon(k: &mut Kit, x: f32, z: f32, along_x: bool, len: f32, wid: f32, body_h: f32, cab_h: f32, col: [f32; 3], solid: bool, tag: &str) {
    let ax = |a: f32, b: f32| if along_x { Vec3::new(x + a, 0.0, z + b) } else { Vec3::new(x + b, 0.0, z + a) };
    let sz = |l: f32, h: f32, w: f32| if along_x { Vec3::new(l, h, w) } else { Vec3::new(w, h, l) };
    if solid {
        let (a, b) = (ax(-len * 0.5, -wid * 0.5), ax(len * 0.5, wid * 0.5) + Vec3::Y * body_h);
        k.cbx(a, b, SheetMetal, col, tag);
    }
    let cab_len = len * 0.48;
    k.prop(BX, ax(-len * 0.04, 0.0) + Vec3::Y * (body_h + cab_h * 0.45), sz(cab_len, cab_h * 0.9, wid * 0.9), R0, GLASS_C, Glass, "car glass");
    k.prop(BX, ax(-len * 0.04, 0.0) + Vec3::Y * (body_h + cab_h * 0.95), sz(cab_len * 0.92, 0.08, wid * 0.86), R0, col, SheetMetal, "car roof");
    for s in [-1.0f32, 1.0] {
        k.prop(BX, ax(-len * 0.04 + s * cab_len * 0.47, 0.0) + Vec3::Y * (body_h + cab_h * 0.45), sz(0.08, cab_h * 0.9, wid * 0.92), R0, col, SheetMetal, "car pillar");
        k.prop(BX, ax(s * (len * 0.5 + 0.04), 0.0) + Vec3::Y * 0.42, sz(0.1, 0.12, wid * 1.02), R0, CHROME, Steel, "bumper");
        let w = ax(s * len * 0.32, 0.0) + Vec3::Y * 0.31;
        disc(k, w, 0.31, wid + 0.06, !along_x, INKY, "car wheel");
        disc(k, w, 0.17, wid + 0.08, !along_x, CHROME, "hubcap");
    }
    for t in [-1.0f32, 1.0] {
        k.prop(BX, ax(len * 0.5 + 0.01, t * wid * 0.33) + Vec3::Y * (body_h - 0.2), sz(0.04, 0.16, 0.32), R0, [0.95, 0.92, 0.75], Glass, "headlamp");
        k.prop(BX, ax(-len * 0.5 - 0.01, t * wid * 0.36) + Vec3::Y * (body_h - 0.18), sz(0.04, 0.14, 0.26), R0, [0.70, 0.08, 0.06], Glass, "tail lamp");
    }
    k.prop(BX, ax(0.0, 0.0) + Vec3::Y * (body_h - 0.05), sz(len * 0.98, 0.04, wid + 0.03), R0, CHROME, Steel, "chrome line");
}

/// Renault Estafette van (1959-80): one solid (cover) + props. Long axis X if `along_x`, nose at +.
pub fn estafette(k: &mut Kit, x: f32, z: f32, along_x: bool, col: [f32; 3], col2: [f32; 3]) {
    let (len, wid, h) = (4.3, 1.9, 1.95);
    let ax = |a: f32, b: f32| if along_x { Vec3::new(x + a, 0.0, z + b) } else { Vec3::new(x + b, 0.0, z + a) };
    let sz = |l: f32, hh: f32, w: f32| if along_x { Vec3::new(l, hh, w) } else { Vec3::new(w, hh, l) };
    let (a, b) = (ax(-len * 0.5, -wid * 0.5), ax(len * 0.5 - 0.5, wid * 0.5) + Vec3::Y * h);
    k.cbx(a, b, SheetMetal, col, "estafette");
    // sloped nose (wedge tall side toward the body) + windscreen
    let yaw = if along_x { 0.0 } else { -Q };
    k.prop(WEDGE, ax(len * 0.5 - 0.25, 0.0) + Vec3::Y * (h * 0.5), sz(0.5, h, wid), Vec3::new(yaw, 0.0, 0.0), col, SheetMetal, "estafette nose");
    k.prop(BX, ax(len * 0.5 - 0.49, 0.0) + Vec3::Y * 1.45, sz(0.04, 0.6, wid * 0.9), R0, GLASS_C, Glass, "windscreen");
    k.prop(BX, ax(-0.25, 0.0) + Vec3::Y * 0.95, sz(len * 0.85, 0.35, wid + 0.03), R0, col2, SheetMetal, "estafette band");
    k.prop(BX, ax(len * 0.3, 0.0) + Vec3::Y * 1.45, sz(0.7, 0.5, wid + 0.03), R0, GLASS_C, Glass, "cab window");
    for i in 0..4 {
        k.prop(BX, ax(-1.6 + i as f32 * 0.6, 0.0) + Vec3::Y * 1.05, sz(0.06, 1.5, wid + 0.05), R0, [col[0] * 0.8, col[1] * 0.8, col[2] * 0.8], SheetMetal, "van rib");
    }
    for s in [-1.0f32, 1.0] {
        disc(k, ax(s * 1.4, 0.0) + Vec3::Y * 0.3, 0.3, wid + 0.06, !along_x, INKY, "car wheel");
        k.prop(BX, ax(s * len * 0.5, 0.0) + Vec3::Y * 0.35, sz(0.1, 0.12, wid), R0, CHROME, Steel, "bumper");
    }
    for t in [-1.0f32, 1.0] {
        k.prop(SPH, ax(len * 0.5 - 0.05, t * 0.6) + Vec3::Y * 0.75, Vec3::splat(0.2), R0, [0.95, 0.92, 0.75], Glass, "headlamp");
    }
}

// ------------------------------------------------------------------ docks (M6)

/// Dress a 6 x 2.6 x 2.6 container solid at [x, x+6] x [y, y+2.6] x [z, z+2.6] (long axis X).
pub fn container_dress(k: &mut Kit, x: f32, y: f32, z: f32, col: [f32; 3], seed: u32) {
    let dark = [col[0] * 0.7, col[1] * 0.7, col[2] * 0.7];
    for i in 1..6 {
        pb(k, Vec3::new(x + i as f32, y + 1.3, z + 1.3), Vec3::new(0.14, 2.3, 2.66), dark, SheetMetal, "container rib");
    }
    let door_x = if seed % 2 == 0 { x - 0.03 } else { x + 6.03 };
    pb(k, Vec3::new(door_x, y + 1.3, z + 1.3), Vec3::new(0.06, 2.5, 2.5), dark, SheetMetal, "container door");
    for dz in [0.75f32, 1.85] {
        rod(k, Vec3::new(door_x, y + 0.2, z + dz), Vec3::new(door_x, y + 2.4, z + dz), 0.035, [0.55, 0.55, 0.55], Steel, "lock bar");
    }
    pb(k, Vec3::new(x + 3.0, y + 2.56, z + 1.3), Vec3::new(6.04, 0.1, 2.68), dark, SheetMetal, "container rail");
    if seed % 3 != 1 {
        pb(k, Vec3::new(x + 3.0, y + 1.7, z + 1.3), Vec3::new(2.4, 0.45, 2.64), [0.90, 0.88, 0.82], SheetMetal, "container logo");
    }
}

/// Marseille "pointu" (or small trawler) moored with its hull centred at (x, z), long axis Z.
pub fn fishing_boat(k: &mut Kit, x: f32, z: f32, len: f32, col: [f32; 3], trawler: bool, seed: u32) {
    let w = len * 0.32;
    k.prop(SPH, Vec3::new(x, 0.25, z), Vec3::new(w, 1.5, len), R0, col, Wood, "hull");
    k.prop(SPH, Vec3::new(x, 0.88, z), Vec3::new(w * 1.02, 0.14, len * 0.99), R0, [0.92, 0.90, 0.84], Wood, "gunwale");
    pb(k, Vec3::new(x, 0.9, z), Vec3::new(w * 0.7, 0.06, len * 0.7), [0.62, 0.48, 0.30], Wood, "deck");
    rod(k, Vec3::new(x, 0.6, z + len * 0.46), Vec3::new(x, 1.5, z + len * 0.52), 0.07, col, Wood, "stem post");
    if trawler {
        pb(k, Vec3::new(x, 1.75, z - len * 0.1), Vec3::new(w * 0.6, 1.6, len * 0.22), [0.92, 0.92, 0.88], Wood, "wheelhouse");
        pb(k, Vec3::new(x, 2.0, z - len * 0.1 + len * 0.112), Vec3::new(w * 0.5, 0.45, 0.04), GLASS_C, Glass, "wheelhouse window");
        rod(k, Vec3::new(x, 0.9, z + len * 0.15), Vec3::new(x, 6.0, z + len * 0.15), 0.07, [0.80, 0.78, 0.72], Wood, "mast");
        rod(k, Vec3::new(x, 4.5, z + len * 0.15), Vec3::new(x, 1.0, z - len * 0.45), 0.02, INKY, Steel, "stay");
        rod(k, Vec3::new(x, 5.5, z + len * 0.15), Vec3::new(x, 1.0, z + len * 0.48), 0.02, INKY, Steel, "stay");
        k.prop(CYL, Vec3::new(x, 1.15, z - len * 0.33), Vec3::new(0.9, 0.5, 0.9), orient(Vec3::X), [0.40, 0.40, 0.42], Steel, "net drum");
    } else {
        pb(k, Vec3::new(x, 1.75, z - len * 0.2), Vec3::new(w * 0.9, 0.05, len * 0.3), [0.85, 0.82, 0.70], Fabric, "awning");
        for s in [-1.0f32, 1.0] {
            rod(k, Vec3::new(x + s * w * 0.4, 0.9, z - len * 0.2), Vec3::new(x + s * w * 0.4, 1.75, z - len * 0.2), 0.03, [0.6, 0.6, 0.6], Steel, "awning post");
        }
    }
    let nz = if seed % 2 == 0 { 1.0 } else { -1.0 };
    k.prop(SPH, Vec3::new(x + w * 0.15, 1.05, z + len * 0.1 * nz), Vec3::new(w * 0.5, 0.4, len * 0.18), R0, [0.55, 0.30, 0.20], Fabric, "nets");
    for t in [-0.2f32, 0.2] {
        k.prop(TORUS, Vec3::new(x - w * 0.5, 0.75, z + t * len), Vec3::new(0.7, 0.9, 0.7), Vec3::new(0.0, 0.0, Q), INKY, Rubber, "fender tyre");
    }
}

/// Quay bollard (props).
pub fn bollard(k: &mut Kit, x: f32, z: f32) {
    k.prop(CYL, Vec3::new(x, 0.35, z), Vec3::new(0.45, 0.7, 0.45), R0, [0.18, 0.18, 0.20], Steel, "bollard");
    k.prop(CYL, Vec3::new(x, 0.72, z), Vec3::new(0.62, 0.1, 0.62), R0, [0.18, 0.18, 0.20], Steel, "bollard cap");
}

// ------------------------------------------------------------------ jungle (M7)

pub const LEAF_D: [f32; 3] = [0.10, 0.26, 0.12];
pub const LEAF_M: [f32; 3] = [0.24, 0.46, 0.16];
pub const LEAF_L: [f32; 3] = [0.46, 0.62, 0.22];
pub const BARK: [f32; 3] = [0.36, 0.28, 0.20];

/// Banana plant: stem + 5 drooping leaves (+ a bunch on some). Props only.
pub fn banana(k: &mut Kit, x: f32, z: f32, h: f32, seed: u32) {
    rod(k, Vec3::new(x, 0.0, z), Vec3::new(x, h, z), 0.12, [0.40, 0.50, 0.25], Wood, "banana stem");
    for i in 0..5 {
        let a = i as f32 * TAU / 5.0 + h01(seed + i) * 0.8;
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        let col = if i % 2 == 0 { LEAF_L } else { LEAF_M };
        // leaf root on the stem top, tip arching out (pitch < 0 rises, > 0 droops)
        let p = -0.25 + 0.5 * h01(seed + 7 * i);
        let dir = Vec3::new(d.x * p.cos(), -p.sin(), d.z * p.cos());
        k.prop(SPH, Vec3::new(x, h, z) + dir * 1.1, Vec3::new(0.65, 0.06, 2.3), Vec3::new(a, p, 0.0), col, Wood, "banana leaf");
    }
    if seed % 3 == 0 {
        k.prop(SPH, Vec3::new(x + 0.25, h - 0.6, z), Vec3::new(0.35, 0.6, 0.35), R0, [0.50, 0.60, 0.20], Wood, "banana bunch");
    }
}

/// Ground fern / frond fan (foreground layer): flat leaves radiating, 0.4-1.2 m tall.
pub fn fronds(k: &mut Kit, x: f32, z: f32, s: f32, seed: u32) {
    fronds_y(k, x, 0.0, z, s, seed);
}

/// `fronds` standing on a surface at height `y0` (ridge tops, roofs).
pub fn fronds_y(k: &mut Kit, x: f32, y0: f32, z: f32, s: f32, seed: u32) {
    let n = 4 + (seed % 2);
    for i in 0..n {
        let a = i as f32 * TAU / n as f32 + h01(seed * 3 + i);
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        let col = if (seed + i) % 3 == 0 { LEAF_D } else { [0.14, 0.34, 0.14] };
        // fern leaf rising 25-45 deg from the clump centre
        let p = -(0.45 + 0.35 * h01(seed + i * 5));
        let dir = Vec3::new(d.x * p.cos(), -p.sin(), d.z * p.cos());
        k.prop(SPH, Vec3::new(x, y0, z) + dir * 0.8 * s, Vec3::new(0.35 * s, 0.05, 1.6 * s), Vec3::new(a, p, 0.0), col, Wood, "frond");
    }
}

/// Mid-layer jungle tree: solid trunk (cover) when `solid`, buttress roots, 3-5 crown clumps, vines.
pub fn jungle_tree(k: &mut Kit, x: f32, z: f32, h: f32, seed: u32, solid: bool) {
    let r = 0.25 + 0.15 * h01(seed);
    if solid {
        k.cbx(Vec3::new(x - r, 0.0, z - r), Vec3::new(x + r, h * 0.7, z + r), Wood, BARK, "trunk");
    }
    rod(k, Vec3::new(x, 0.0, z), Vec3::new(x, h * 0.8, z), r * 1.15, BARK, Wood, "trunk bark");
    let a = h01(seed + 11) * TAU;
    let d = Vec3::new(a.sin(), 0.0, a.cos());
    beam(k, Vec3::new(x, 1.4, z) + d * r * 0.5, Vec3::new(x, 0.0, z) + d * (r + 1.0), 0.16, BARK, Wood, "buttress root");
    // central crown sits ON the trunk top; 2 side clumps hang lower and wider
    let c0 = 4.0 + 2.0 * h01(seed + 17);
    k.prop(SPH, Vec3::new(x, h * 0.86, z), Vec3::new(c0 * 1.3, c0 * 0.6, c0 * 1.2), Vec3::new(a, 0.0, 0.0), LEAF_M, Wood, "crown");
    for i in 0..2 {
        let a = a + 1.2 + i as f32 * 2.6;
        let d = Vec3::new(a.sin(), 0.0, a.cos()) * (1.8 + 1.0 * h01(seed + 3 * i));
        let y = h * (0.70 + 0.12 * h01(seed + 5 * i));
        let sz = 3.0 + 1.6 * h01(seed + 13 * i);
        let col = if (seed + i) % 2 == 0 { LEAF_D } else { [0.16, 0.38, 0.14] };
        k.prop(SPH, Vec3::new(x, y, z) + d, Vec3::new(sz * 1.2, sz * 0.6, sz), Vec3::new(a, 0.0, 0.0), col, Wood, "crown");
    }
}

/// Emergent canopy tree (3 props, no collision): tall thin trunk + two big crowns high up.
/// Overhangs trails so the sky closes in (the canopy layer).
pub fn canopy_tree(k: &mut Kit, x: f32, z: f32, h: f32, seed: u32) {
    rod(k, Vec3::new(x, 0.0, z), Vec3::new(x, h, z), 0.35, [0.44, 0.38, 0.30], Wood, "canopy trunk");
    let a = h01(seed) * TAU;
    let w = 8.0 + 4.0 * h01(seed + 1);
    k.prop(SPH, Vec3::new(x, h, z), Vec3::new(w, w * 0.32, w * 0.85), Vec3::new(a, 0.0, 0.0), [0.18, 0.40, 0.16], Wood, "canopy crown");
    let d = Vec3::new(a.sin(), 0.0, a.cos()) * w * 0.4;
    k.prop(SPH, Vec3::new(x, h - 1.2, z) + d, Vec3::new(w * 0.7, w * 0.26, w * 0.6), Vec3::new(a + 0.7, 0.0, 0.0), LEAF_D, Wood, "canopy crown");
}

/// Undergrowth mound (1 prop): a big low dome of shrubs, w across, h tall. Decoration only.
pub fn undergrowth(k: &mut Kit, x: f32, z: f32, w: f32, h: f32, seed: u32) {
    let cols = [[0.16, 0.36, 0.12], [0.30, 0.52, 0.14], [0.12, 0.30, 0.12], [0.42, 0.58, 0.16]];
    let a = h01(seed) * PI;
    k.prop(SPH, Vec3::new(x, h * 0.3, z), Vec3::new(w, h * 1.6, w * (0.6 + 0.3 * h01(seed + 2))), Vec3::new(a, 0.0, 0.0), cols[(seed % 4) as usize], Wood, "undergrowth");
}

/// Far canopy (background layer): two pale hazy domes rising from the ground (a forest wall).
pub fn far_canopy(k: &mut Kit, x: f32, z: f32, w: f32, h: f32, seed: u32) {
    let haze = [0.46, 0.58, 0.44];
    let haze2 = [0.40, 0.52, 0.40];
    for i in 0..2 {
        let dx = (h01(seed * 5 + i) - 0.5) * w * 0.6;
        let s = w * (0.7 + 0.3 * h01(seed + i));
        let hh = h * (0.8 + 0.4 * h01(seed * 3 + i));
        k.prop(SPH, Vec3::new(x + dx, 0.0, z + (i as f32 - 0.5) * 6.0), Vec3::new(s, 2.0 * hh, s * 0.7), R0, if i == 0 { haze } else { haze2 }, Wood, "far canopy");
    }
}

/// Thatch roof shaped as a cone (round hut / tower) at height y.
pub fn thatch_cone(k: &mut Kit, x: f32, z: f32, y: f32, r: f32, h: f32) {
    k.prop(CONE, Vec3::new(x, y + h * 0.5, z), Vec3::new(2.0 * r, h, 2.0 * r), R0, [0.62, 0.52, 0.30], Fabric, "thatch");
    k.prop(TORUS, Vec3::new(x, y + 0.05, z), Vec3::new(2.0 * r * 1.15, 0.6, 2.0 * r * 1.15), R0, [0.50, 0.40, 0.22], Fabric, "thatch fringe");
}

/// Decorative stilt hut: 1 solid body (blocks sight), stilts, floor, plank lines, thatch gable, ladder.
pub fn stilt_hut(k: &mut Kit, x: f32, z: f32, w: f32, d: f32, hy: f32, seed: u32) {
    let (x0, z0, x1, z1) = (x - w * 0.5, z - d * 0.5, x + w * 0.5, z + d * 0.5);
    let wall = [0.52, 0.40, 0.26];
    k.cbx(Vec3::new(x0 + 0.2, hy, z0 + 0.2), Vec3::new(x1 - 0.2, hy + 2.2, z1 - 0.2), Wood, wall, "hut");
    for (px, pz) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1), (x, z0), (x, z1)] {
        rod(k, Vec3::new(px, 0.0, pz), Vec3::new(px, hy + 0.1, pz), 0.11, BARK, Wood, "stilt");
    }
    pbb(k, Vec3::new(x0 - 0.3, hy - 0.2, z0 - 0.3), Vec3::new(x1 + 0.3, hy, z1 + 0.3), [0.45, 0.34, 0.22], Wood, "hut floor");
    for i in 0..3 {
        let y = hy + 0.5 + i as f32 * 0.6;
        pbb(k, Vec3::new(x0 + 0.15, y, z0 + 0.15), Vec3::new(x1 - 0.15, y + 0.05, z1 - 0.15), [0.38, 0.28, 0.18], Wood, "plank line");
    }
    k.glow(BX, Vec3::new(x, hy + 1.3, z1 - 0.17), Vec3::new(0.8, 0.6, 0.04), R0, [1.0, 0.70, 0.35], 1.2, "hut window");
    gable(k, x0 - 0.6, z0 - 0.6, x1 + 0.6, z1 + 0.6, hy + 2.2, 1.6, seed % 2 == 0, [0.62, 0.52, 0.30], Fabric, "thatch");
    let lz = z1 + 0.3;
    for s in [-0.3f32, 0.3] {
        beam(k, Vec3::new(x + s, 0.0, lz + 1.2), Vec3::new(x + s, hy, lz), 0.07, BARK, Wood, "ladder rail");
    }
    for i in 1..(hy / 0.6) as i32 {
        let t = i as f32 * 0.6 / hy;
        pb(k, Vec3::new(x, hy * t, lz + 1.2 * (1.0 - t)), Vec3::new(0.66, 0.05, 0.07), BARK, Wood, "ladder rung");
    }
}

/// Coffee drying shed: open sides, pitched tin roof on posts, one solid drying table (cover 0.95 m).
pub fn drying_shed(k: &mut Kit, x0: f32, z0: f32, x1: f32, z1: f32, h: f32) {
    let post = [0.40, 0.30, 0.20];
    let nx = ((x1 - x0) / 4.0) as i32;
    for i in 0..=nx {
        let x = x0 + (x1 - x0) * i as f32 / nx.max(1) as f32;
        for z in [z0, z1] {
            rod(k, Vec3::new(x, 0.0, z), Vec3::new(x, h, z), 0.1, post, Wood, "shed post");
        }
    }
    gable(k, x0 - 0.5, z0 - 0.6, x1 + 0.5, z1 + 0.6, h, 1.4, false, [0.55, 0.40, 0.32], SheetMetal, "tin roof");
    let (zc, xm) = ((z0 + z1) * 0.5, (x0 + x1) * 0.5);
    k.cbx(Vec3::new(xm - (x1 - x0) * 0.35, 0.0, zc - 0.8), Vec3::new(xm + (x1 - x0) * 0.35, 0.95, zc + 0.8), Wood, [0.45, 0.33, 0.22], "drying table");
    pbb(k, Vec3::new(xm - (x1 - x0) * 0.34, 0.95, zc - 0.75), Vec3::new(xm + (x1 - x0) * 0.34, 1.02, zc + 0.75), [0.48, 0.24, 0.14], Wood, "coffee beans");
    for i in 0..3 {
        k.prop(CAP, Vec3::new(x1 - 1.0 - i as f32 * 0.8, 0.45, z1 - 0.8), Vec3::new(0.7, 0.9, 0.55), R0, [0.70, 0.62, 0.45], Fabric, "coffee sack");
    }
}

/// Mud patch + puddle at ground level (props).
pub fn mud(k: &mut Kit, x: f32, z: f32, rx: f32, rz: f32, seed: u32) {
    let yaw = h01(seed) * PI;
    k.prop(CYL, Vec3::new(x, 0.012, z), Vec3::new(2.0 * rx, 0.02, 2.0 * rz), Vec3::new(yaw, 0.0, 0.0), [0.30, 0.22, 0.14], Dirt, "mud");
    k.prop(CYL, Vec3::new(x + rx * 0.2, 0.026, z - rz * 0.1), Vec3::new(1.1 * rx, 0.02, 1.0 * rz), Vec3::new(yaw + 0.4, 0.0, 0.0), [0.50, 0.55, 0.56], Water, "puddle");
}

/// Bell UH-1 "Huey" (props) on its skids at (x, y, z); nose toward local +Z turned by `yaw`.
pub fn huey(k: &mut Kit, x: f32, y: f32, z: f32, yaw: f32) {
    let od = [0.27, 0.30, 0.20];
    let (s, c) = yaw.sin_cos();
    let at = |lx: f32, ly: f32, lz: f32| Vec3::new(x + lx * c + lz * s, y + ly, z - lx * s + lz * c);
    let r = Vec3::new(yaw, 0.0, 0.0);
    k.prop(CAP, at(0.0, 1.55, 0.3), Vec3::new(2.5, 3.0, 2.4), Vec3::new(yaw, Q, 0.0), od, SheetMetal, "huey cabin");
    k.prop(BX, at(0.0, 1.5, 0.0), Vec3::new(2.4, 1.8, 3.2), r, od, SheetMetal, "huey body");
    k.prop(SPH, at(0.0, 1.5, 1.8), Vec3::new(2.2, 1.8, 1.6), r, [0.20, 0.26, 0.28], Glass, "huey nose");
    k.prop(BX, at(0.0, 1.45, 0.0), Vec3::new(2.44, 1.1, 1.5), r, INKY, SheetMetal, "huey door");
    k.prop(CONE, at(0.0, 2.1, -4.2), Vec3::new(0.9, 6.0, 0.7), Vec3::new(yaw, -Q, 0.0), od, SheetMetal, "tail boom");
    k.prop(BX, at(0.0, 2.9, -7.0), Vec3::new(0.12, 1.6, 0.9), r, od, SheetMetal, "tail fin");
    k.prop(BX, at(0.0, 2.0, -5.4), Vec3::new(1.8, 0.06, 0.4), r, od, SheetMetal, "stabiliser");
    k.prop(BX, at(0.15, 3.2, -7.0), Vec3::new(0.03, 1.5, 0.12), Vec3::new(yaw, 0.0, 0.4), INKY, Steel, "tail rotor");
    k.prop(CYL, at(0.0, 3.2, 0.0), Vec3::new(0.3, 0.7, 0.3), R0, INKY, Steel, "rotor mast");
    k.prop(BX, at(0.0, 2.75, -0.4), Vec3::new(1.2, 0.5, 2.2), r, od, SheetMetal, "engine cowl");
    for a in [0.35f32, 0.35 + PI] {
        let (sa, ca) = (yaw + a).sin_cos();
        k.prop(BX, at(0.0, 3.55, 0.0) + Vec3::new(sa, 0.0, ca) * 3.6, Vec3::new(0.5, 0.05, 7.2), Vec3::new(yaw + a, 0.0, 0.0), INKY, Steel, "rotor blade");
    }
    for side in [-1.0f32, 1.0] {
        rod(k, at(side * 1.25, 0.1, -1.6), at(side * 1.25, 0.1, 2.0), 0.06, INKY, Steel, "skid");
        for lz in [-0.8f32, 1.0] {
            rod(k, at(side * 1.25, 0.1, lz), at(side * 0.9, 0.7, lz), 0.05, INKY, Steel, "skid strut");
        }
    }
    k.prop(BX, at(1.23, 1.7, 1.0), Vec3::new(0.03, 0.5, 0.5), r, [0.92, 0.92, 0.88], SheetMetal, "star insignia");
}

/// Helipad dressing on a pad top at `y`: H, circle, edge lights.
pub fn helipad_marks(k: &mut Kit, x: f32, y: f32, z: f32) {
    let w = [0.92, 0.92, 0.88];
    k.prop(TORUS, Vec3::new(x, y + 0.005, z), Vec3::new(17.0, 0.2, 15.0), R0, [0.95, 0.80, 0.20], Concrete, "pad circle");
    pb(k, Vec3::new(x - 1.6, y + 0.01, z), Vec3::new(0.6, 0.02, 4.4), w, Concrete, "pad H");
    pb(k, Vec3::new(x + 1.6, y + 0.01, z), Vec3::new(0.6, 0.02, 4.4), w, Concrete, "pad H");
    pb(k, Vec3::new(x, y + 0.01, z), Vec3::new(2.6, 0.02, 0.6), w, Concrete, "pad H");
    for i in 0..8 {
        let a = i as f32 * TAU / 8.0;
        k.glow(SPH, Vec3::new(x + a.sin() * 9.4, y + 0.1, z + a.cos() * 7.6), Vec3::splat(0.2), R0, [0.40, 0.70, 1.0], 3.0, "pad light");
    }
}

/// Windsock on a pole.
pub fn windsock(k: &mut Kit, x: f32, z: f32) {
    rod(k, Vec3::new(x, 0.0, z), Vec3::new(x, 5.0, z), 0.05, [0.85, 0.85, 0.82], Steel, "sock pole");
    k.prop(CONE, Vec3::new(x + 0.9, 4.8, z), Vec3::new(0.45, 1.8, 0.45), Vec3::new(Q, Q + 0.25, 0.0), [0.95, 0.45, 0.12], Fabric, "windsock");
}

#[cfg(test)]
mod sets_b_tests {
    use crate::maps::level;
    use co_core::Vec3;

    /// Solids SETS-B added in wave 2 as cover / set pieces (must never sit on a mission route).
    const NEW: [&str; 23] = [
        "buffer stop", "sleeper stack", "loco frame", "loco hood", "trabant", "wartburg", "tank wagon", "peugeot 504",
        "estafette", "fallen log", "boulder", "sandbags", "drum stack", "ammo crates", "firewood", "drying table", "huey",
        "trunk", "hut", "car", "truck", "post crate", "wagon",
    ];

    fn route(id: u32) -> Vec<Vec3> {
        let p = format!("{}/../co_game/scenarios/mission_{id}_run.json", env!("CARGO_MANIFEST_DIR"));
        let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
        let mut pts = vec![level(id).unwrap().player_spawn];
        for k in j["keys"].as_array().unwrap() {
            if let Some(g) = k.get("goto").and_then(|g| g.as_array()) {
                let f = |i: usize| g[i].as_f64().unwrap() as f32;
                pts.push(Vec3::new(f(0), f(1), f(2)));
            }
        }
        pts
    }

    fn near_box(p: Vec3, c: Vec3, s: Vec3, r: f32) -> bool {
        let dx = ((p.x - c.x).abs() - s.x * 0.5).max(0.0);
        let dz = ((p.z - c.z).abs() - s.z * 0.5).max(0.0);
        dx * dx + dz * dz < r * r
    }

    #[test]
    fn sets_b_budgets() {
        for id in [5u32, 6, 7] {
            let l = level(id).unwrap();
            println!("M{id}: solids {} props {} (glow {}) lights {}", l.solids.len(), l.props.len(), l.props.iter().filter(|p| p.emissive > 0.0).count(), l.lights.len());
            assert!(l.solids.len() <= 400, "M{id} solids {}", l.solids.len());
            assert!((150..=600).contains(&l.props.len()), "M{id} props {}", l.props.len());
            assert!(l.lights.iter().filter(|x| x.shadows).count() <= 3);
            assert!(l.props.iter().any(|p| p.tag.contains("landmark")), "M{id} has no landmark-tagged prop");
        }
    }

    #[test]
    fn sets_b_new_solids_keep_mission_routes_clear() {
        let mut bad = vec![];
        for id in [5u32, 6, 7] {
            let l = level(id).unwrap();
            let r = route(id);
            for w in r.windows(2) {
                if (w[0].y - w[1].y).abs() > 0.01 {
                    continue;
                }
                let n = ((w[1] - w[0]).length() / 0.1).ceil().max(1.0) as usize;
                for k in 0..=n {
                    let p = w[0].lerp(w[1], k as f32 / n as f32);
                    for s in l.solids.iter().filter(|s| NEW.contains(&s.tag.as_str())) {
                        let lo = s.center.y - s.size.y * 0.5;
                        let hi = s.center.y + s.size.y * 0.5;
                        if hi > p.y + 0.45 && lo < p.y + 1.7 && near_box(p, s.center, s.size, 0.3) {
                            bad.push(format!("M{id}: {} at {:?} on the route at {:?}", s.tag, s.center, p));
                        }
                    }
                }
            }
        }
        bad.dedup();
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// F12 closure: along each mission run route (ground legs), a cover solid (base on the ground and
    /// >= 0.8 m tall, or a wagon body whose base is under 1.1 m; >= 0.9 m long) within 7.5 m at least every 15 m.
    #[test]
    fn sets_b_cover_at_least_every_15m() {
        let mut fails = vec![];
        for id in [5u32, 6, 7] {
            let l = level(id).unwrap();
            let covers: Vec<_> = l
                .solids
                .iter()
                .filter(|s| {
                    // ground cover >= 0.8 m, or an overhanging body (rolling stock on a narrow underframe core)
                    // that starts below the crouch line and blocks standing sight lines
                    let base = s.center.y - s.size.y * 0.5;
                    let top = base + s.size.y;
                    let ground = base < 0.3 && s.size.y >= 0.8;
                    let body = base < 1.1 && top >= 1.6;
                    (ground || body) && s.size.x.max(s.size.z) >= 0.9 && s.size.x.min(s.size.z) >= 0.15
                })
                .collect();
            let (mut gap, mut worst, mut n, mut ok) = (0.0f32, 0.0f32, 0, 0);
            for w in route(id).windows(2) {
                if w[0].y > 0.4 || w[1].y > 0.4 {
                    continue;
                }
                let steps = (w[1] - w[0]).length().ceil().max(1.0) as usize;
                for k in 0..steps {
                    let p = w[0].lerp(w[1], k as f32 / steps as f32);
                    n += 1;
                    if covers.iter().any(|s| near_box(p, s.center, s.size, 7.5)) {
                        ok += 1;
                        gap = 0.0;
                    } else {
                        gap += 1.0;
                        worst = worst.max(gap);
                    }
                }
            }
            println!("M{id}: cover within 7.5 m on {:.1}% of {n} route metres, longest bare stretch {worst} m", 100.0 * ok as f32 / n.max(1) as f32);
            if worst > 15.0 {
                fails.push(format!("M{id}: {worst} m without cover"));
            }
        }
        assert!(fails.is_empty(), "{}", fails.join("\n"));
    }
}
