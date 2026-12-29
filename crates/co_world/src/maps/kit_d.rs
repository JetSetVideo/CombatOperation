//! SETS5 helpers (wave 5b): altitude pieces (D1), layered biome dressing (D2), physical-prop placements and
//! entrance points (wave-5 contracts), and the composites of the villain's lair (M11) and the shooting range (12).
//!
//! Conventions (same as `kit.rs`): colours sRGB, `rot` = (yaw, pitch, roll), N = -Z. Altitude solids carry tags that
//! start with `alt ` (terraces, ridges, lookouts) or contain `stairs` (flights: CAMPAIGN routegen treats every
//! stairs/steps/ladder/ramp tag as a flight). Decoration added for D2 carries a `layer:<near|mid|sky>` tag word so
//! VERIFY3 can count depth layers per level.
use crate::grown::Species;
use super::kit::*;
use super::kit_b::{h01, orient, rod};
use crate::def::PropShape::*;
use crate::def::*;
use co_core::MaterialId::{self, *};
use co_core::{Aabb, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const R0: Vec3 = Vec3::ZERO;

// ---------------------------------------------------------------- wave-5 placements

/// Physical prop (PROPS simulates it). `pos` = centre of the base. Size 0 = `kind.default_size()`.
pub fn phys(k: &mut Kit, kind: PropKind, pos: Vec3, yaw: f32, tag: &str) {
    k.l.phys_props.push(PhysPropDef { kind, pos, yaw, size: Vec3::ZERO, tag: tag.into() });
}

/// Window pane in a wall gap: `c` = gap centre at the sill (x, sill y, z), `w`/`h` gap size, pane in the wall plane
/// (along X when `along_x`).
pub fn pane(k: &mut Kit, c: Vec3, w: f32, h: f32, along_x: bool, tag: &str) {
    let yaw = if along_x { 0.0 } else { FRAC_PI_2 };
    k.l.phys_props.push(PhysPropDef { kind: PropKind::WindowGlass, pos: c, yaw, size: v(w, h, 0.02), tag: tag.into() });
}

/// Scripted entrance point (TACTICS4 runs it). Ids are `mission*100 + n`.
pub fn entrance(k: &mut Kit, n: u32, kind: EntranceKind, pos: Vec3, yaw: f32, cue: EntranceCue, roles: &[&str]) {
    let id = k.l.mission_id * 100 + n;
    k.l.entrances.push(EntranceDef { id, kind, pos, yaw, cue, roles: roles.iter().map(|s| s.to_string()).collect() });
}

/// Zone cue from two corners (feet height y0..y0+3).
pub fn zone(x0: f32, z0: f32, x1: f32, z1: f32, y0: f32) -> EntranceCue {
    EntranceCue::Zone(Aabb::new(v(x0.min(x1), y0, z0.min(z1)), v(x0.max(x1), y0 + 3.0, z0.max(z1))))
}

// ---------------------------------------------------------------- D1 altitude pieces

/// Stair flight (tag `stairs <tag>`) with contrasting tread caps (SETS4 lesson: an end-on stair vanishes at 1280
/// vision). Returns the landing point.
#[allow(clippy::too_many_arguments)]
pub fn flight(k: &mut Kit, base: Vec3, dir: Dir, w: f32, rise: f32, m: MaterialId, col: [f32; 3], tread: [f32; 3], tag: &str) -> Vec3 {
    let n0 = k.l.solids.len();
    let top = k.steps(base, dir, w, rise, STEP_RISE, STEP_RUN, m, &format!("stairs {tag}"));
    for i in n0..k.l.solids.len() {
        k.tint(i, col);
        let s = k.l.solids[i].clone();
        let c = s.center + Vec3::Y * (s.size.y * 0.5 + 0.015);
        k.prop(Box, c, v(s.size.x + 0.02, 0.04, s.size.z + 0.02), R0, tread, m, "stair tread");
    }
    top
}

/// Raised walkable terrace (one solid, tag `alt <tag>`), with a darker lip band prop around its top edge.
#[allow(clippy::too_many_arguments)]
pub fn terrace(k: &mut Kit, x0: f32, z0: f32, x1: f32, z1: f32, y0: f32, top: f32, m: MaterialId, col: [f32; 3], lip: [f32; 3], tag: &str) -> usize {
    let i = k.cbx(v(x0, y0, z0), v(x1, top, z1), m, col, &format!("alt {tag}"));
    let (cx, cz) = ((x0 + x1) * 0.5, (z0 + z1) * 0.5);
    let (w, d) = ((x1 - x0).abs(), (z1 - z0).abs());
    k.prop(Box, v(cx, top - 0.12, z0.min(z1) - 0.03), v(w + 0.06, 0.24, 0.06), R0, lip, m, "terrace lip");
    k.prop(Box, v(cx, top - 0.12, z0.max(z1) + 0.03), v(w + 0.06, 0.24, 0.06), R0, lip, m, "terrace lip");
    k.prop(Box, v(x0.min(x1) - 0.03, top - 0.12, cz), v(0.06, 0.24, d + 0.06), R0, lip, m, "terrace lip");
    k.prop(Box, v(x0.max(x1) + 0.03, top - 0.12, cz), v(0.06, 0.24, d + 0.06), R0, lip, m, "terrace lip");
    i
}

/// Decorative rail (posts + top bar) along a segment at height y (no collision: keep it on edges walkers never cross).
pub fn rail_props(k: &mut Kit, a: Vec3, b: Vec3, col: [f32; 3]) {
    let n = ((b - a).length() / 1.5).ceil().max(1.0) as usize;
    for i in 0..=n {
        let p = a.lerp(b, i as f32 / n as f32);
        k.prop(Cylinder, p + Vec3::Y * 0.5, v(0.06, 1.0, 0.06), R0, col, Steel, "rail post");
    }
    rod(k, a + Vec3::Y * 1.0, b + Vec3::Y * 1.0, 0.03, col, Steel, "rail bar");
    rod(k, a + Vec3::Y * 0.5, b + Vec3::Y * 0.5, 0.02, col, Steel, "rail bar");
}

/// Stepped rock cliff (SETS lesson: build hills from stepped rotated boxes, never one ellipsoid). One solid core
/// (tag `alt cliff`) + rock props along its long axis. Used as a map edge / backdrop wall.
#[allow(clippy::too_many_arguments)]
pub fn cliff(k: &mut Kit, x0: f32, z0: f32, x1: f32, z1: f32, top: f32, col: [f32; 3], seed: u32) {
    k.cbx(v(x0, 0.0, z0), v(x1, top, z1), Concrete, col, "alt cliff");
    let (w, d) = ((x1 - x0).abs(), (z1 - z0).abs());
    let n = ((w.max(d)) / 3.0).ceil() as u32;
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32;
        let along_x = w > d;
        let (cx, cz) = if along_x { (x0.min(x1) + w * t, (z0 + z1) * 0.5) } else { ((x0 + x1) * 0.5, z0.min(z1) + d * t) };
        let hh = top * (0.75 + 0.35 * h01(seed * 31 + i));
        let s = 2.6 + 1.6 * h01(seed * 17 + i);
        let thick = if along_x { d } else { w } + 0.6;
        let c = [col[0] * (0.88 + 0.2 * h01(seed + i * 3)), col[1] * (0.88 + 0.2 * h01(seed + i * 5)), col[2] * (0.9 + 0.15 * h01(seed + i * 7))];
        let size = if along_x { v(s, hh, thick) } else { v(thick, hh, s) };
        k.prop(Box, v(cx, hh * 0.5, cz), size, v((h01(seed * 3 + i) - 0.5) * 0.3, 0.0, (h01(seed * 5 + i) - 0.5) * 0.12), c, Concrete, "cliff rock");
    }
}

// ---------------------------------------------------------------- D2 layered biome dressing

/// One biome's dressing recipe. Every prop carries `layer:<near|mid|sky>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biome {
    /// Alpine winter (M1): snow pines, drifts, far snow massifs.
    Alpine,
    /// Riviera (M2/M4): umbrella pines, cypress, hazy headlands.
    Riviera,
    /// Tropical island (M3): palms, island hills, cumulus.
    Tropic,
    /// Industrial city (M5/M6): chimneys, block silhouettes, sheds + masts.
    Industrial,
    /// Rain forest (M7): canopy tiers, mist banks, far ridges.
    Jungle,
    /// Night metropolis (M8/M9): lit tower silhouettes, beacons.
    Metro,
    /// Dry medina (M10): flat-roof blocks, minarets, dust haze, Rif hills.
    Desert,
    /// Sub-antarctic coast (M11): bare black hills, snow streaks, basalt stacks.
    Subantarctic,
}

/// Skyline + mid layers around the playable area: `sky_n` silhouettes 35-70 % of the half-size beyond the bounds,
/// `mid_n` pieces just outside the bound edge. Non-colliding.
pub fn biome_layers(k: &mut Kit, biome: Biome, seed: u32, sky_n: u32, mid_n: u32) {
    let b = k.l.bounds;
    let (hx, hz) = ((b.max.x - b.min.x) * 0.5, (b.max.z - b.min.z) * 0.5);
    let (cx, cz) = ((b.max.x + b.min.x) * 0.5, (b.max.z + b.min.z) * 0.5);
    for i in 0..sky_n {
        let a = (i as f32 + h01(seed + i) * 0.6) / sky_n as f32 * TAU;
        let (s, c) = a.sin_cos();
        let r = 1.35 + 0.35 * h01(seed * 3 + i);
        let first = k.l.props.len();
        sky_piece(k, biome, v(cx + s * hx * r, 0.0, cz + c * hz * r), seed * 101 + i);
        k.is_sky(first);
        // towers, chimneys and houses near the level stay; hills and mist go with the far ring
        if !matches!(biome, Biome::Industrial | Biome::Metro) {
            k.gone_with_ring(first);
        }
    }
    for i in 0..mid_n {
        let a = (i as f32 + h01(seed * 7 + i)) / mid_n as f32 * TAU;
        let (s, c) = a.sin_cos();
        // put the piece just outside the rectangle edge along this ray
        let t = (hx / s.abs().max(1e-3)).min(hz / c.abs().max(1e-3)) * (1.04 + 0.1 * h01(seed * 11 + i));
        mid_piece(k, biome, v(cx + s * t, 0.0, cz + c * t), seed * 211 + i);
    }
}

fn shade(c: [f32; 3], f: f32) -> [f32; 3] {
    [(c[0] * f).min(1.0), (c[1] * f).min(1.0), (c[2] * f).min(1.0)]
}

fn sky_piece(k: &mut Kit, biome: Biome, p: Vec3, s: u32) {
    let j = |i: u32| h01(s * 13 + i);
    let t = "layer:sky";
    match biome {
        Biome::Alpine => {
            let h = 40.0 + 40.0 * j(1);
            k.prop(Cone, v(p.x, h * 0.5 - 2.0, p.z), v(h * 1.1, h, h * 0.9), v(j(2) * 3.0, 0.0, 0.0), [0.70, 0.74, 0.82], Ice, &format!("snow massif {t}"));
            k.prop(Cone, v(p.x + 8.0, h * 0.3 - 2.0, p.z + 5.0), v(h * 0.9, h * 0.6, h * 0.8), R0, [0.24, 0.30, 0.30], Concrete, &format!("forest foot {t}"));
        }
        Biome::Riviera => {
            let h = 18.0 + 14.0 * j(1);
            // low asymmetric cones (a smooth ellipsoid reads as a "giant dome" to the jury)
            k.prop(Cone, v(p.x, h * 0.4 - 2.0, p.z), v(h * 3.2, h * 0.8, h * 2.0), v(j(2) * 3.0, 0.0, 0.06), [0.60, 0.65, 0.68], Concrete, &format!("hazy headland {t}"));
            k.prop(Cone, v(p.x + h * 0.6, h * 0.25 - 2.0, p.z + 4.0), v(h * 2.0, h * 0.5, h * 1.4), v(j(3) * 3.0, 0.0, 0.0), [0.52, 0.58, 0.56], Concrete, &format!("headland shoulder {t}"));
        }
        Biome::Tropic => {
            let h = 22.0 + 20.0 * j(1);
            k.prop(Cone, v(p.x, h * 0.4 - 2.0, p.z), v(h * 2.2, h * 0.8, h * 2.0), R0, [0.36, 0.52, 0.46], Dirt, &format!("island hill {t}"));
            k.prop(Cone, v(p.x - h * 0.7, h * 0.2 - 2.0, p.z + 3.0), v(h * 1.6, h * 0.4, h * 1.2), R0, [0.30, 0.46, 0.36], Dirt, &format!("island shoulder {t}"));
        }
        Biome::Industrial => {
            let w = 8.0 + 10.0 * j(1);
            let h = 12.0 + 22.0 * j(2);
            k.prop(Box, v(p.x, h * 0.5, p.z), v(w, h, w * 0.7), v(j(3) * PI, 0.0, 0.0), [0.36, 0.36, 0.40], Concrete, &format!("block silhouette {t}"));
            if j(4) > 0.5 {
                k.prop(Cylinder, v(p.x + w * 0.6, h * 0.9, p.z), v(1.6, h * 1.8, 1.6), R0, [0.44, 0.34, 0.30], Brick, &format!("chimney {t}"));
                k.prop(Sphere, v(p.x + w * 0.6 + 3.0, h * 1.9, p.z), v(7.0, 2.6, 4.0), R0, [0.70, 0.70, 0.70], Fabric, &format!("chimney smoke {t}"));
            }
        }
        Biome::Jungle => {
            let h = 26.0 + 22.0 * j(1);
            k.prop(Cone, v(p.x, h * 0.45 - 2.0, p.z), v(h * 2.4, h * 0.9, h * 1.8), v(j(2) * 3.0, 0.0, 0.0), [0.22, 0.36, 0.28], Dirt, &format!("far ridge {t}"));
            k.prop(Sphere, v(p.x, h * 0.35, p.z), v(h * 2.6, h * 0.12, h * 1.6), R0, [0.80, 0.84, 0.82], Fabric, &format!("mist bank {t}"));
        }
        Biome::Metro => {
            let w = 10.0 + 12.0 * j(1);
            let h = 35.0 + 70.0 * j(2);
            k.prop(Box, v(p.x, h * 0.5, p.z), v(w, h, w), v(j(3) * PI, 0.0, 0.0), [0.14, 0.16, 0.24], Concrete, &format!("tower silhouette {t}"));
            k.glow(Box, v(p.x, h * (0.3 + 0.5 * j(4)), p.z), v(w * 1.01, 0.5, w * 1.01), v(j(3) * PI, 0.0, 0.0), [1.0, 0.85, 0.55], 1.6, &format!("lit floor band {t}"));
            k.glow(Sphere, v(p.x, h + 1.0, p.z), v(0.8, 0.8, 0.8), R0, [1.0, 0.2, 0.15], 3.0, &format!("beacon {t}"));
        }
        Biome::Desert => {
            let h = 14.0 + 14.0 * j(1);
            k.prop(Cone, v(p.x, h * 0.35 - 2.0, p.z), v(h * 3.6, h * 0.7, h * 2.4), v(j(2) * 3.0, 0.0, 0.05), [0.80, 0.68, 0.52], Sand, &format!("rif hill {t}"));
            k.prop(Box, v(p.x * 0.97, 5.0, p.z * 0.97), v(9.0 + 6.0 * j(3), 10.0, 7.0), v(j(4) * PI, 0.0, 0.0), [0.94, 0.90, 0.82], Plaster, &format!("far house block {t}"));
        }
        Biome::Subantarctic => {
            let h = 30.0 + 35.0 * j(1);
            k.prop(Cone, v(p.x, h * 0.45 - 2.0, p.z), v(h * 2.2, h * 0.9, h * 1.6), v(j(2) * 3.0, 0.0, 0.0), [0.16, 0.17, 0.19], Concrete, &format!("black hill {t}"));
            k.prop(Cone, v(p.x + 3.0, h * 0.75 - 2.0, p.z), v(h * 0.7, h * 0.32, h * 0.5), v(j(2) * 3.0, 0.0, 0.0), [0.78, 0.80, 0.84], Ice, &format!("snow streak {t}"));
        }
    }
}

fn mid_piece(k: &mut Kit, biome: Biome, p: Vec3, s: u32) {
    let j = |i: u32| h01(s * 17 + i);
    let t = "layer:mid";
    let first = k.l.props.len();
    match biome {
        Biome::Alpine => {
            let h = 7.0 + 6.0 * j(1);
            k.prop(Cylinder, v(p.x, h * 0.15, p.z), v(0.4, h * 0.3, 0.4), R0, [0.32, 0.24, 0.18], Wood, &format!("pine trunk {t}"));
            for (f, r) in [(0.35, 0.42), (0.6, 0.32), (0.82, 0.2)] {
                k.prop(Cone, v(p.x, h * f, p.z), v(h * r, h * 0.36, h * r), R0, [0.16, 0.28, 0.24], Wood, &format!("pine tier {t}"));
            }
            k.grows(first, Species::SpruceSnow, p.with_y(0.0), h);
            k.prop(Sphere, v(p.x + 1.0, 0.1, p.z), v(4.0, 0.9, 3.0), R0, [0.92, 0.94, 0.98], Ice, &format!("snow drift {t}"));
        }
        Biome::Riviera => {
            let h = 7.0 + 5.0 * j(1);
            if j(2) > 0.5 {
                k.prop(Cylinder, v(p.x, h * 0.4, p.z), v(0.4, h * 0.8, 0.4), v(0.0, 0.08, 0.0), [0.42, 0.32, 0.24], Wood, &format!("pine trunk {t}"));
                k.prop(Sphere, v(p.x, h * 0.85, p.z), v(h * 0.9, h * 0.25, h * 0.8), R0, [0.22, 0.38, 0.22], Wood, &format!("umbrella crown {t}"));
                k.grows(first, Species::AleppoPine, p.with_y(0.0), h);
            } else {
                k.prop(Capsule, v(p.x, h * 0.45, p.z), v(1.3, h * 0.9, 1.3), R0, [0.14, 0.28, 0.18], Wood, &format!("cypress {t}"));
                k.grows(first, Species::Cypress, p.with_y(0.0), h);
            }
        }
        Biome::Tropic => {
            let h = 8.0 + 5.0 * j(1);
            k.prop(Cylinder, v(p.x, h * 0.5, p.z), v(0.35, h, 0.35), v(j(2) * TAU, 0.12, 0.0), [0.48, 0.38, 0.26], Wood, &format!("palm trunk {t}"));
            for q in 0..5 {
                let a = q as f32 / 5.0 * TAU + j(3);
                k.prop(Sphere, v(p.x + a.sin() * 1.0, h - 0.2, p.z + a.cos() * 1.0), v(0.5, 0.16, 2.3), v(a, -0.35, 0.0), [0.30, 0.55, 0.22], Wood, &format!("palm frond {t}"));
            }
            k.grows(first, Species::CoconutPalm, p.with_y(0.0), h);
        }
        Biome::Industrial => {
            let h = 6.0 + 8.0 * j(1);
            k.prop(Box, v(p.x, h * 0.5, p.z), v(6.0 + 4.0 * j(2), h, 5.0), v(j(3) * PI, 0.0, 0.0), [0.48, 0.42, 0.38], Brick, &format!("shed silhouette {t}"));
            k.prop(Cylinder, v(p.x, h + 3.0, p.z), v(0.25, 6.0, 0.25), R0, [0.30, 0.30, 0.32], Steel, &format!("mast {t}"));
        }
        Biome::Jungle => {
            let h = 12.0 + 8.0 * j(1);
            k.prop(Cylinder, v(p.x, h * 0.45, p.z), v(0.7, h * 0.9, 0.7), R0, [0.36, 0.28, 0.20], Wood, &format!("canopy trunk {t}"));
            k.prop(Sphere, v(p.x, h * 0.9, p.z), v(h * 0.8, h * 0.32, h * 0.7), v(j(2) * 3.0, 0.0, 0.0), [0.16, 0.34, 0.16], Wood, &format!("canopy crown {t}"));
            k.prop(Sphere, v(p.x + 2.0, h * 0.4, p.z - 1.0), v(h * 0.6, h * 0.25, h * 0.5), R0, [0.22, 0.42, 0.18], Wood, &format!("mid canopy {t}"));
            k.grows(first, Species::ShadeTree, p.with_y(0.0), h);
        }
        Biome::Metro => {
            let h = 14.0 + 16.0 * j(1);
            k.prop(Box, v(p.x, h * 0.5, p.z), v(8.0, h, 8.0), v(j(2) * PI, 0.0, 0.0), [0.20, 0.22, 0.30], Concrete, &format!("block {t}"));
            for f in 0..3 {
                let y = h * (0.25 + 0.25 * f as f32);
                k.glow(Box, v(p.x, y, p.z), v(8.05, 0.35, 8.05), v(j(2) * PI, 0.0, 0.0), [0.95, 0.80, 0.45], 1.3, &format!("lit windows {t}"));
            }
        }
        Biome::Desert => {
            let h = 6.0 + 6.0 * j(1);
            k.prop(Box, v(p.x, h * 0.5, p.z), v(6.0 + 3.0 * j(2), h, 6.0), v(j(3) * 0.4, 0.0, 0.0), [0.96, 0.93, 0.86], Plaster, &format!("house block {t}"));
            if j(4) > 0.7 {
                k.prop(Box, v(p.x, h + 4.0, p.z), v(2.2, 8.0, 2.2), R0, [0.90, 0.82, 0.66], Plaster, &format!("minaret {t}"));
            }
            k.prop(Sphere, v(p.x, 1.5, p.z), v(14.0, 3.0, 9.0), R0, [0.92, 0.82, 0.64], Sand, &format!("dust haze {t}"));
        }
        Biome::Subantarctic => {
            let h = 4.0 + 7.0 * j(1);
            k.prop(Box, v(p.x, h * 0.4, p.z), v(5.0 + 3.0 * j(2), h, 4.0), v(j(3) * PI, 0.2 * (j(4) - 0.5), 0.0), [0.20, 0.21, 0.23], Concrete, &format!("basalt stack {t}"));
            k.prop(Sphere, v(p.x + 1.5, 0.2, p.z), v(5.0, 0.8, 3.0), R0, [0.40, 0.44, 0.30], Dirt, &format!("azorella cushion {t}"));
        }
    }
}

/// Near layer: ground clutter strip along a->b, `off` metres to the right of the walk line (stones / tussocks)
/// plus a weather tie-in (puddles in rain, drifts in snow, sand drifts on the desert level). Non-colliding.
#[allow(clippy::too_many_arguments)]
pub fn near_strip(k: &mut Kit, a: Vec3, b: Vec3, off: f32, n: u32, biome: Biome, weather: Weather, seed: u32) {
    let d = (b - a).with_y(0.0);
    let side = v(-d.z, 0.0, d.x).normalize_or_zero();
    let t = "layer:near";
    for i in 0..n {
        let j = |q: u32| h01(seed * 41 + i * 7 + q);
        let p = a.lerp(b, (i as f32 + j(0)) / n as f32) + side * (off + j(1) * 1.2);
        let col = match biome {
            Biome::Alpine | Biome::Subantarctic => [0.30, 0.31, 0.33],
            Biome::Desert => [0.78, 0.66, 0.50],
            Biome::Jungle | Biome::Tropic => [0.26, 0.40, 0.20],
            _ => [0.46, 0.44, 0.40],
        };
        k.prop(Sphere, p + Vec3::Y * 0.08, v(0.5 + 0.6 * j(2), 0.22 + 0.2 * j(3), 0.4 + 0.5 * j(4)), v(j(5) * TAU, 0.0, 0.0), col, Concrete, &format!("ground clutter {t}"));
        match weather {
            Weather::Rain | Weather::Storm => {
                k.prop(Cylinder, p + side * 0.9 + Vec3::Y * 0.012, v(1.4 + j(6), 0.01, 0.9 + j(7) * 0.8), v(j(8) * TAU, 0.0, 0.0), [0.30, 0.36, 0.44], Water, &format!("puddle {t}"));
            }
            Weather::Snow => {
                k.prop(Sphere, p + side * 0.8, v(1.6 + j(6), 0.35, 1.0 + j(7)), v(j(8) * TAU, 0.0, 0.0), [0.93, 0.95, 0.99], Ice, &format!("snow drift {t}"));
            }
            _ if biome == Biome::Desert => {
                k.prop(Sphere, p + side * 0.8 + Vec3::Y * 0.02, v(1.8 + j(6), 0.12, 1.2 + j(7)), v(j(8) * TAU, 0.0, 0.0), [0.86, 0.74, 0.56], Sand, &format!("sand drift {t}"));
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------- M11 lair composites

/// Satellite dish on a lattice mast (decoration), facing `yaw`, dish diameter `d`, base at `p`.
pub fn sat_dish(k: &mut Kit, p: Vec3, yaw: f32, d: f32, tag: &str) {
    let steel = [0.62, 0.64, 0.66];
    let h = d * 0.7;
    for (dx, dz) in [(-0.4, -0.4), (0.4, -0.4), (-0.4, 0.4), (0.4, 0.4)] {
        rod(k, p + v(dx * d * 0.4, 0.0, dz * d * 0.4), p + v(0.0, h, 0.0), 0.05, steel, Steel, &format!("{tag} mast"));
    }
    let n = v(yaw.sin(), 0.55, yaw.cos()).normalize();
    k.prop(Cylinder, p + v(0.0, h, 0.0) + n * 0.2, v(d, 0.12, d), orient(n), [0.86, 0.87, 0.88], SheetMetal, &format!("{tag} dish"));
    k.prop(Cylinder, p + v(0.0, h, 0.0) + n * 0.32, v(d * 0.9, 0.06, d * 0.9), orient(n), [0.70, 0.72, 0.74], SheetMetal, &format!("{tag} dish rim"));
    rod(k, p + v(0.0, h, 0.0) + n * 0.25, p + v(0.0, h, 0.0) + n * (d * 0.55), 0.04, steel, Steel, &format!("{tag} feed"));
    k.glow(Sphere, p + v(0.0, h, 0.0) + n * (d * 0.57), v(0.18, 0.18, 0.18), R0, [1.0, 0.2, 0.15], 2.5, &format!("{tag} feed light"));
}

/// Rusted whaling oil tank (decoration), radius r, height h.
pub fn oil_tank(k: &mut Kit, x: f32, y: f32, z: f32, r: f32, h: f32, seed: u32) {
    let rust = [0.52 + 0.1 * h01(seed), 0.30, 0.20];
    k.prop(Cylinder, v(x, y + h * 0.5, z), v(2.0 * r, h, 2.0 * r), R0, rust, SheetMetal, "whaling tank");
    k.prop(Cone, v(x, y + h + 0.5, z), v(2.0 * r + 0.1, 1.0, 2.0 * r + 0.1), R0, shade(rust, 0.8), SheetMetal, "whaling tank roof");
    for i in 0..3 {
        let yy = y + h * (0.25 + 0.25 * i as f32);
        k.prop(Cylinder, v(x, yy, z), v(2.0 * r + 0.06, 0.12, 2.0 * r + 0.06), R0, shade(rust, 0.7), SheetMetal, "tank band");
    }
}

/// Whale-bone arch (two ribs meeting overhead) at `p`, spanning `w` across the yaw axis — the station's old gate.
pub fn whale_arch(k: &mut Kit, p: Vec3, yaw: f32, w: f32) {
    let r = v(yaw.cos(), 0.0, -yaw.sin());
    let bone = [0.90, 0.86, 0.74];
    for sgn in [-1.0f32, 1.0] {
        let foot = p + r * (sgn * w * 0.5);
        let mid = p + r * (sgn * w * 0.32) + Vec3::Y * 3.4;
        let top = p + Vec3::Y * 4.6;
        rod(k, foot, mid, 0.22, bone, Wood, "whale bone landmark");
        rod(k, mid, top, 0.18, bone, Wood, "whale bone landmark");
    }
}

/// Robot-arena floor markings: hazard ring + chevrons around (cx, cz), radius r, at floor y; the centre disc is
/// tagged `boss_spot` (CHAR5/TACTICS4 may read it; objective 113 sits on the same point).
pub fn arena_marks(k: &mut Kit, cx: f32, y: f32, cz: f32, r: f32) {
    let yellow = [0.96, 0.78, 0.12];
    k.prop(Torus, v(cx, y + 0.02, cz), v(2.0 * r, 0.03, 2.0 * r), R0, yellow, Concrete, "arena ring landmark");
    k.prop(Torus, v(cx, y + 0.02, cz), v(2.0 * r - 1.2, 0.03, 2.0 * r - 1.2), R0, [0.12, 0.12, 0.12], Concrete, "arena ring");
    for i in 0..12 {
        let a = i as f32 / 12.0 * TAU;
        let p = v(cx + a.sin() * (r - 0.3), y + 0.025, cz + a.cos() * (r - 0.3));
        k.prop(Box, p, v(0.25, 0.02, 0.9), v(a + 0.6, 0.0, 0.0), if i % 2 == 0 { yellow } else { [0.1, 0.1, 0.1] }, Concrete, "arena chevron");
    }
    k.glow(Cylinder, v(cx, y + 0.03, cz), v(3.0, 0.03, 3.0), R0, [0.9, 0.15, 0.10], 1.2, "arena boss mark landmark boss_spot");
}

// ---------------------------------------------------------------- range composites

/// Target stand frame (two legs + cross bar), decoration; the scoring target is a range-plugin entity on top.
/// `c` = base centre.
pub fn target_stand(k: &mut Kit, c: Vec3, w: f32, h: f32, tag: &str) {
    let wood = [0.52, 0.40, 0.26];
    for s in [-1.0f32, 1.0] {
        k.prop(Box, c + v(s * w * 0.5, h * 0.5, 0.0), v(0.08, h, 0.08), R0, wood, Wood, &format!("{tag} leg"));
    }
    k.prop(Box, c + v(0.0, h * 0.35, 0.0), v(w + 0.1, 0.08, 0.08), R0, wood, Wood, &format!("{tag} bar"));
}

/// Distance marker on a post, facing the firing line (+Z), numerals `h` tall.
pub fn distance_board(k: &mut Kit, c: Vec3, text: &str, h: f32) {
    k.prop(Box, c + v(0.0, 0.8, 0.0), v(0.1, 1.6, 0.1), R0, [0.3, 0.3, 0.3], Steel, "distance post");
    k.sign(text, c + v(0.0, 1.6 + h, 0.08), 0.0, h, [0.08, 0.07, 0.10], [0.96, 0.92, 0.80], Some([0.85, 0.15, 0.10]), "range distance");
}

// ---------------------------------------------------------------- range layout (shared by l12_range + range.rs)

/// Firing line z (shooters stand at z > FIRING_Z and face -Z). Distances are measured from here.
pub const FIRING_Z: f32 = 48.0;
/// Weapon table: centre z, top height, slot pitch along X.
pub const TABLE_Z: f32 = 46.6;
pub const TABLE_TOP: f32 = 0.9;
pub const TABLE_PITCH: f32 = 1.45;
/// Slot mats laid on the table (= `co_combat::weapons::catalogue().len()` at wave 5; range.rs uses the live count).
pub const RANGE_SLOTS: usize = 22;
/// Timer-course start mat (step on it to start; all pop-ups reset, GO after 1 s).
pub const COURSE_START: [f32; 4] = [17.0, 50.0, 22.0, 54.0];

/// How a range target behaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetKind {
    /// Always up.
    Static,
    /// Drops when hit, rises again (or on the timer course).
    Popup,
    /// Slides left/right on a rail (sinusoid of amplitude `amp`, period `period`).
    Mover,
}

/// One range target. `base` = bottom centre of the face board (the face spans base.y .. base.y + size.y), board
/// faces +Z (the firing line).
#[derive(Clone, Copy, Debug)]
pub struct RangeTarget {
    pub kind: TargetKind,
    pub dist: f32,
    pub base: Vec3,
    pub size: Vec3,
    pub amp: f32,
    pub period: f32,
}

/// The range's targets in a fixed order (index i <-> solid tag `range target <i>`).
pub fn range_targets() -> Vec<RangeTarget> {
    use TargetKind::*;
    let mut v = vec![];
    let mut add = |kind: TargetKind, dist: f32, x: f32, amp: f32| {
        let s = if dist >= 100.0 { Vec3::new(1.0, 1.6, 0.06) } else if dist >= 50.0 { Vec3::new(0.8, 1.3, 0.06) } else { Vec3::new(0.6, 1.0, 0.06) };
        v.push(RangeTarget { kind, dist, base: Vec3::new(x, 0.6, FIRING_Z - dist), size: s, amp, period: 4.0 + dist * 0.04 });
    };
    for d in [10.0f32, 25.0] {
        add(Static, d, -12.0, 0.0);
        add(Popup, d, -4.0, 0.0);
        add(Popup, d, 4.0, 0.0);
        add(Mover, d, 12.0, 3.0);
    }
    add(Static, 50.0, -12.0, 0.0);
    add(Popup, 50.0, -2.0, 0.0);
    add(Popup, 50.0, 4.0, 0.0);
    add(Mover, 50.0, 12.0, 4.0);
    add(Static, 100.0, -10.0, 0.0);
    add(Popup, 100.0, 8.0, 0.0);
    add(Mover, 100.0, 0.0, 6.0);
    v
}

/// Weapon slot `i` of `n` on the long table (centre of the slot mat, on the table top).
pub fn range_table_slot(i: usize, n: usize) -> Vec3 {
    let x0 = -(n.saturating_sub(1) as f32) * TABLE_PITCH * 0.5;
    Vec3::new(x0 + i as f32 * TABLE_PITCH, TABLE_TOP, TABLE_Z)
}

// ---------------------------------------------------------------- D1 stepped hill / ziggurat

fn opposite(d: Dir) -> Dir {
    match d {
        Dir::N => Dir::S,
        Dir::S => Dir::N,
        Dir::E => Dir::W,
        Dir::W => Dir::E,
    }
}

/// D1 altitude piece: a square stepped hill / ruin / bastion of `tiers` stacked terraces (each `rise` high, shrinking by
/// `rise + 0.4` per side so the next flight fits on the ledge), every flight on the `face` side (a straight climb from the
/// ground to the top). Solids tagged `alt <tag>` / `stairs d1 <tag>`; 7 solids per tier (1 block + 6 steps at rise 2.4).
/// `edge` colours the tier lips; `dress` adds rock / tussock props on the corners. Returns the top centre (walkable).
#[allow(clippy::too_many_arguments)]
pub fn stepped_hill(k: &mut Kit, cx: f32, cz: f32, w: f32, tiers: u32, rise: f32, face: Dir, m: MaterialId, col: [f32; 3], edge: [f32; 3], dress: Option<[f32; 3]>, tag: &str) -> Vec3 {
    let s = rise + 0.4;
    let n = face.vec();
    let mut top = v(cx, 0.0, cz);
    for i in 0..tiers {
        let half = w * 0.5 - i as f32 * s;
        let (y0, y1) = (i as f32 * rise, (i + 1) as f32 * rise);
        let tint = 1.0 - 0.05 * i as f32;
        terrace(k, cx - half, cz - half, cx + half, cz + half, y0, y1, m, [col[0] * tint, col[1] * tint, col[2] * tint], edge, tag);
        let face_pt = v(cx, y0, cz) + n * half;
        let run = (rise / STEP_RISE).ceil() * STEP_RUN;
        flight(k, face_pt + n * run, opposite(face), 1.6, rise, m, [col[0] * 0.8, col[1] * 0.8, col[2] * 0.8], edge, &format!("d1 {tag}"));
        if let Some(dc) = dress {
            for (j, (sx, sz)) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
                let p = v(cx + sx * (half - 0.6), y1, cz + sz * (half - 0.6));
                if (p - face_pt).with_y(0.0).dot(n) > half - 1.5 && (p - face_pt).with_y(0.0).length() < 2.5 {
                    continue;
                }
                let r = 0.9 + 0.7 * h01(j as u32 + i * 4 + (cx * 3.0) as u32);
                k.prop(Sphere, p + Vec3::Y * 0.15, v(r * 1.6, r * 0.7, r * 1.3), v(h01(j as u32 * 7 + i) * TAU, 0.0, 0.0), dc, Dirt, "hill tussock");
            }
        }
        top = v(cx, y1, cz);
    }
    top
}

/// D1 top-up: from a walkable roof point `p` (feet), a 1.6 m flight of `rise` along `dir` (tag `stairs d1 <tag>`) onto a
/// 3 x 3 m lookout block (tag `alt <tag>`, from the roof to `p.y + rise`) with rails and a flag pole. Spots come from the
/// `SETS5_BELV="<id> <rise>"` probe in tests.rs (free volume, one floor, off routes). Returns the lookout top centre.
#[allow(clippy::too_many_arguments)]
pub fn belvedere(k: &mut Kit, p: Vec3, dir: Dir, rise: f32, m: MaterialId, col: [f32; 3], tread: [f32; 3], tag: &str) -> Vec3 {
    let d = dir.vec();
    let run = (rise / STEP_RISE).ceil() * STEP_RUN;
    let top = flight(k, p, dir, 1.6, rise, m, [col[0] * 0.85, col[1] * 0.85, col[2] * 0.85], tread, &format!("d1 {tag}"));
    let c = p + d * (run + 1.5);
    terrace(k, c.x - 1.5, c.z - 1.5, c.x + 1.5, c.z + 1.5, p.y, p.y + rise, m, col, tread, tag);
    let y = p.y + rise;
    let side = v(-d.z, 0.0, d.x);
    let far = c + d * 1.45;
    rail_props(k, (far - side * 1.45).with_y(y), (far + side * 1.45).with_y(y), [0.2, 0.2, 0.22]);
    rod(k, (far + side * 1.3).with_y(y), (far + side * 1.3).with_y(y + 4.0), 0.05, [0.85, 0.85, 0.85], Steel, &format!("{tag} flag pole landmark"));
    k.prop(Box, (far + side * 1.3 + side * 0.55).with_y(y + 3.6), v(0.9, 0.6, 0.03), v(dir.yaw() + FRAC_PI_2, 0.0, 0.0), tread, Fabric, &format!("{tag} pennant"));
    let _ = top;
    v(c.x, y, c.z)
}
