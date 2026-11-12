//! Mission 9 — 1997, Hong Kong: commercial centre, summer dusk, rain.
//! South street (start) -> mall: a 3-level atrium (0 / 5 / 10 m) under a glass
//! skylight, galleries with glass railings, four escalators (as 0.5 m steps)
//! crossing levels inside the void, glass shopfronts, the teahouse (L1 north),
//! security office (L2 east). Exit through the north loading dock (end).
use super::kit::*;
use crate::def::*;
use co_core::MaterialId::*;
use std::f32::consts::PI;

const TEAL: [f32; 3] = [0.10, 0.55, 0.55];
const ORANGE: [f32; 3] = [1.0, 0.55, 0.15];
const SHELL: [f32; 3] = [0.80, 0.80, 0.76];
const FLOOR: [f32; 3] = [0.72, 0.70, 0.66];

/// Glass railing along an axis-aligned void edge with gaps (start,end) in the running coordinate.
fn glass_rail(k: &mut Kit, along_x: bool, fixed: f32, from: f32, to: f32, y: f32, gaps: &[(f32, f32)]) {
    let mut cur = from;
    let mut cuts: Vec<(f32, f32)> = gaps.to_vec();
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
    cuts.push((to, to));
    for (g0, g1) in cuts {
        if g0 > cur + 0.1 {
            let (a, b) = if along_x { (v(cur, y, fixed - 0.04), v(g0, y + 1.1, fixed + 0.04)) } else { (v(fixed - 0.04, y, cur), v(fixed + 0.04, y + 1.1, g0)) };
            k.bx(a, b, Glass, "railing");
        }
        cur = cur.max(g1);
    }
}

pub fn build() -> Kit {
    let mut k = Kit::new(9, "Golden Harbour Centre", 60.0, 70.0, 30.0);
    k.ground(Concrete, srgb(0.36, 0.36, 0.38));
    let (x0, z0, x1, z1) = (-40.0, -50.0, 40.0, 30.0);
    let (vx0, vz0, vx1, vz1) = (-12.0, -25.0, 12.0, 5.0); // atrium void
    let (l1, l2, roof) = (5.0, 10.0, 15.0);
    let shell = Some(srgb(SHELL[0], SHELL[1], SHELL[2]));

    // --- shell
    let h = roof;
    k.wall(x0, z1 - 0.2, x1, z1 - 0.2, 0.0, h, 0.4, Concrete, shell, &[shopfront(12.0, 8.0), Gap { at: 40.0, w: 8.0, sill: 0.0, top: 4.0, glass: false }, shopfront(68.0, 8.0)]);
    k.wall(x0, z0 + 0.2, x1, z0 + 0.2, 0.0, h, 0.4, Concrete, shell, &[Gap { at: 40.0, w: 6.0, sill: 0.0, top: 4.5, glass: false }]);
    k.wall(x0 + 0.2, z0 + 0.4, x0 + 0.2, z1 - 0.4, 0.0, h, 0.4, Concrete, shell, &[shopfront(40.0, 6.0)]);
    k.wall(x1 - 0.2, z0 + 0.4, x1 - 0.2, z1 - 0.4, 0.0, h, 0.4, Concrete, shell, &[shopfront(25.0, 6.0), shopfront(55.0, 6.0)]);
    let fc = Some(srgb(FLOOR[0], FLOOR[1], FLOOR[2]));
    k.slab_hole([x0, z0, x1, z1], [vx0, vz0, vx1, vz1], l1, 0.4, Concrete, fc, "gallery");
    k.slab_hole([x0, z0, x1, z1], [vx0, vz0, vx1, vz1], l2, 0.4, Concrete, fc, "gallery");
    k.slab_hole([x0, z0, x1, z1], [vx0, vz0, vx1, vz1], roof + 0.4, 0.4, Concrete, shell, "roof");
    k.bx(v(vx0, roof, vz0), v(vx1, roof + 0.1, vz1), Glass, "skylight");

    // --- escalators (0.5 m steps, 0.5 m run) inside the void along its east/west edges
    let esc = |k: &mut Kit, x: f32, y: f32, z: f32| {
        k.steps(v(x, y, z), Dir::N, 1.4, 5.0, 0.5, 0.5, SheetMetal, "escalator");
    };
    esc(&mut k, 11.3, 0.0, 0.0); // A: L0 -> L1 east (top at z -5)
    esc(&mut k, -11.3, 0.0, 2.0); // C: L0 -> L1 west (top at z -3)
    esc(&mut k, -11.3, l1, -10.0); // B: L1 -> L2 west (top at z -15)
    esc(&mut k, 11.3, l1, -12.0); // D: L1 -> L2 east (top at z -17)
    // landings inside the void: A/C tops connect head-on to D/B bottoms; B/D tops get a small deck
    k.slab(10.6, -12.0, 12.0, -5.0, l1, 0.3, SheetMetal, "landing");
    k.slab(-12.0, -10.0, -10.6, -3.0, l1, 0.3, SheetMetal, "landing");
    k.slab(10.6, -20.0, 12.0, -17.0, l2, 0.3, SheetMetal, "landing");
    k.slab(-12.0, -18.0, -10.6, -15.0, l2, 0.3, SheetMetal, "landing");
    for (y, east_gaps, west_gaps) in [(l1, vec![(-6.0, -3.5), (-13.0, -11.0)], vec![(-4.0, -1.5), (-11.0, -9.0)]), (l2, vec![(-18.0, -16.0)], vec![(-16.0, -13.0)])] {
        glass_rail(&mut k, true, vz0 - 0.05, vx0, vx1, y, &[]);
        glass_rail(&mut k, true, vz1 + 0.05, vx0, vx1, y, &[]);
        glass_rail(&mut k, false, vx1 + 0.05, vz0, vz1, y, &east_gaps);
        glass_rail(&mut k, false, vx0 - 0.05, vz0, vz1, y, &west_gaps);
    }

    // --- shops: drywall partitions with glass shopfronts facing the atrium
    let dry = Some(srgb(0.90, 0.88, 0.84));
    for (y, x) in [(0.0, 20.0), (0.0, -20.0), (l1, 20.0), (l2, -20.0)] {
        k.wall(x, -45.0, x, 0.0, y, 4.6, 0.15, Drywall, dry, &[shopfront(8.0, 6.0), shopfront(24.0, 6.0), door(38.0)]);
    }
    // shop dividers (east/west back rooms)
    for (y, xa, xb) in [(0.0, 20.0, 39.6), (0.0, -39.6, -20.0), (l1, 20.0, 39.6), (l2, -39.6, -20.0)] {
        k.wall(xa, -22.0, xb, -22.0, y, 4.6, 0.15, Drywall, dry, &[door(6.0)]);
    }
    // teahouse (L1 north): tables + screens
    for x in [-8.0, -2.0, 4.0] {
        k.cbx(v(x, l1, -38.0), v(x + 1.4, l1 + 0.75, -36.6), Wood, [0.55, 0.25, 0.15], "table");
    }
    k.cbx(v(-12.0, l1, -42.0), v(10.0, l1 + 2.0, -41.85), Fabric, [0.85, 0.20, 0.15], "screen");
    // security office (L2 east): monitors desk, safe, documents
    k.wall(20.0, -45.0, 20.0, -25.0, l2, 4.6, 0.15, Drywall, dry, &[window(6.0, 3.0), door(14.0)]);
    k.wall(20.0, -25.0, 39.6, -25.0, l2, 4.6, 0.15, Drywall, dry, &[]);
    k.cbx(v(26.0, l2, -44.0), v(34.0, l2 + 0.9, -43.0), Steel, [0.25, 0.25, 0.28], "monitor desk");
    k.inter(InteractiveKind::Safe, v(37.0, l2 + 0.5, -44.5), v(0.8, 1.0, 0.6), Steel, vec![]);
    k.inter(InteractiveKind::Document, v(30.0, l2 + 0.95, -43.5), v(0.4, 0.05, 0.3), Fabric, vec![]);
    k.curtain(v(-30.0, 1.2, 0.5), true, 6.0);
    k.door_leaf(v(20.0, l2, -31.0), false);
    k.door_leaf(v(-20.0, 0.0, -7.0), false);
    k.door_leaf(v(0.0, 0.0, -49.8), true);
    // atrium fountain + kiosks
    k.cbx(v(-4.0, 0.0, -14.0), v(4.0, 0.5, -6.0), Concrete, [0.75, 0.75, 0.78], "fountain");
    k.water(-3.6, -13.6, 3.6, -6.4, 0.45);
    k.cbx(v(-8.0, 0.0, -22.0), v(-5.0, 1.1, -20.0), Wood, TEAL, "kiosk");
    k.cbx(v(5.0, 0.0, -22.0), v(8.0, 1.1, -20.0), Wood, ORANGE, "kiosk");

    // --- street (south) + loading dock (north)
    k.car(-20.0, 0.0, 45.0, true, [0.85, 0.10, 0.10]); // taxi
    k.car(15.0, 0.0, 50.0, true, [0.85, 0.10, 0.10]);
    k.car(35.0, 0.0, 42.0, false, [0.15, 0.20, 0.30]);
    for (x, z) in [(-45.0, 36.0), (-30.0, 36.0), (30.0, 36.0), (45.0, 36.0)] {
        k.cbx(v(x, 0.0, z), v(x + 3.0, 0.9, z + 1.0), Concrete, [0.50, 0.50, 0.50], "planter");
    }
    k.cbx(v(-8.0, 0.0, -66.0), v(-2.0, 1.2, -56.0), Concrete, [0.50, 0.50, 0.52], "dock");
    k.inter(InteractiveKind::Vehicle, v(10.0, 1.5, -60.0), v(2.6, 3.0, 8.0), SheetMetal, vec![]);
    k.cbx(v(8.7, 0.0, -64.0), v(11.3, 3.0, -56.0), SheetMetal, [0.95, 0.95, 0.90], "van");
    for (x, z) in [(-12.0, -55.0), (-12.0, -56.0), (14.0, -52.5)] {
        k.barrel(x, 0.0, z);
    }
    k.inter(InteractiveKind::GasCanister, v(36.0, 0.3, -48.0), v(0.3, 0.6, 0.3), SheetMetal, vec![]);

    // --- lights: atrium + gallery lamps on the generator (dock), neon signs on the street
    let mut lamps = vec![];
    for (i, p) in [v(0.0, roof - 1.0, -10.0), v(-26.0, l1 - 0.6, -10.0), v(26.0, l1 - 0.6, -10.0), v(0.0, l2 - 0.6, -38.0), v(30.0, roof - 0.6, -38.0), v(-26.0, roof - 0.6, -38.0)].into_iter().enumerate() {
        lamps.push(k.lamp(p, [1.0, 0.92, 0.80], 90_000.0, 18.0, None, i == 0, false));
    }
    k.circuit(v(-20.0, 0.0, -48.0), v(39.5, l2 + 1.4, -30.0), &lamps, Some(v(0.0, 4.4, -49.6)));
    k.lamp(v(-26.0, 5.0, 31.0), TEAL, 140_000.0, 18.0, None, false, false);
    k.lamp(v(26.0, 5.0, 31.0), ORANGE, 140_000.0, 18.0, None, true, false);
    k.lamp(v(0.0, 4.5, -58.0), [1.0, 0.85, 0.6], 60_000.0, 14.0, None, false, false);

    // --- spawn, end, objectives
    k.spawn(v(0.0, 0.0, 58.0), 0.0, v(5.0, 1.0, 5.0));
    k.end(v(0.0, 0.0, -64.0), v(4.0, 1.0, 3.0));
    k.objective(1, ObjectiveKind::Reach, v(-2.0, l1, -34.0), "atrium teahouse", false, 100);
    k.objective(2, ObjectiveKind::Retrieve, v(30.0, l2, -40.0), "security office", false, 250);
    k.objective(3, ObjectiveKind::Eliminate, v(0.0, l2, -36.0), "triad lieutenant", true, 150);
    k.objective(4, ObjectiveKind::Rescue, v(-30.0, 0.0, -10.0), "hostage in the shop", true, 150);

    // --- bots
    k.bot(v(0.0, 0.0, 40.0), PI, "guard", 1, &[v(-25.0, 0.0, 40.0), v(25.0, 0.0, 40.0)]);
    k.bot(v(-8.0, 0.0, 24.0), PI, "civilian", 0, &[v(-30.0, 0.0, 24.0), v(10.0, 0.0, 24.0)]);
    k.bot(v(0.0, 0.0, -2.0), PI, "guard", 1, &[v(-8.0, 0.0, 0.0), v(8.0, 0.0, -18.0)]);
    k.bot(v(-30.0, 0.0, -14.0), PI, "guard", 2, &[v(-30.0, 0.0, -18.0), v(-30.0, 0.0, -4.0)]);
    k.bot(v(-30.0, 0.0, -10.0), 0.0, "civilian", 0, &[]);
    k.bot(v(16.0, l1, -10.0), PI, "guard", 1, &[v(16.0, l1, 0.0), v(16.0, l1, -30.0)]);
    k.bot(v(-16.0, l1, -30.0), PI, "guard", 1, &[v(-16.0, l1, -20.0), v(-16.0, l1, -45.0)]);
    k.bot(v(4.0, l1, -30.0), PI, "guard", 2, &[]);
    k.bot(v(0.0, l2, -36.0), PI, "officer", 1, &[]);
    k.bot(v(30.0, l2, -34.0), PI, "guard", 1, &[v(25.0, l2, -40.0), v(36.0, l2, -30.0)]);
    k.bot(v(-16.0, l2, -10.0), PI, "sniper", 2, &[v(-16.0, l2, 0.0), v(-16.0, l2, -20.0)]);
    k.bot(v(0.0, 0.0, -53.0), 0.0, "guard", 2, &[v(-12.0, 0.0, -53.0), v(6.0, 0.0, -53.0)]);
    k
}
