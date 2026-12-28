//! Mission 9 — 1997, Hong Kong (30 June, handover eve): Golden Harbour Plaza, summer dusk, rain.
//! South street (start: wet asphalt, red taxis, a tram, tenements with neon) -> the mall:
//! a 3-level atrium (0 / 5 / 10 m) under a steel-ribbed glass skylight, galleries with glass
//! railings, four escalators (0.5 m steps dressed with glass balustrades and handrails)
//! crossing levels inside the void, glass shopfronts with bilingual neon (electronics shop
//! with a CRT wall, watch shop, karaoke), the birdcage teahouse (L1 north), the security
//! office (L2 east). Handover-eve dressing: Union + SAR flags, 七一 / 1997 banners, the
//! rooftop 1997 billboard. Exit through the north loading dock (end). Harbour skyline
//! (Bank of China silhouette with lit bracing) beyond the dock (props only).
use super::kit::*;
use super::kit_c::*;
use crate::def::PropShape::*;
use crate::def::*;
use co_core::MaterialId::*;
use co_core::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

const TEAL: [f32; 3] = [0.10, 0.55, 0.55];
const ORANGE: [f32; 3] = [1.0, 0.55, 0.15];
const SHELL: [f32; 3] = [0.80, 0.80, 0.76];
const FLOOR: [f32; 3] = [0.72, 0.70, 0.66];
const N_RED: [f32; 3] = [1.0, 0.18, 0.22];
const N_PINK: [f32; 3] = [1.0, 0.30, 0.75];
const N_CYAN: [f32; 3] = [0.25, 0.95, 1.0];
const N_GOLD: [f32; 3] = [1.0, 0.80, 0.25];
const N_GREEN: [f32; 3] = [0.35, 1.0, 0.45];
const BOARD: [f32; 3] = [0.08, 0.07, 0.10];
/// Wave 4 (H9): street escalator foot x (rises east to x + 5) and the centre of the 1/F podium door.
const PODIUM_ESC_X: f32 = 4.4;
const PODIUM_DOOR_X: f32 = 10.6;
const PODIUM_X1: f32 = 14.6;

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
    let mut k = Kit::new(9, "Golden Harbour Plaza", 60.0, 70.0, 30.0);
    k.ground(Concrete, srgb(0.36, 0.36, 0.38));
    let (x0, z0, x1, z1) = (-40.0, -50.0, 40.0, 30.0);
    let (vx0, vz0, vx1, vz1) = (-12.0, -25.0, 12.0, 5.0); // atrium void
    let (l1, l2, roof) = (5.0, 10.0, 15.0);
    let shell = Some(srgb(SHELL[0], SHELL[1], SHELL[2]));

    // --- shell
    let h = roof;
    // wave 4 (H9): + the 1/F podium door (x 9.5..11.7, sill = L1) the street escalator lands at
    let pod_door = Gap { at: PODIUM_DOOR_X - x0, w: 2.2, sill: l1, top: l1 + 2.6, glass: false };
    k.wall(x0, z1 - 0.2, x1, z1 - 0.2, 0.0, h, 0.4, Concrete, shell, &[shopfront(12.0, 8.0), Gap { at: 40.0, w: 8.0, sill: 0.0, top: 4.0, glass: false }, pod_door, shopfront(68.0, 8.0)]);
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
        escalator_dress(k, v(x, y, z), Dir::N, 1.4, 5.0, 5.0);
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

    // --- wave 4 (H9, J30 "balconies are scenery, M9 vertical route not shown"): a Hong Kong podium entrance seen
    // from the street. A street escalator rises EAST along the facade from under the canopy's east end (x 4.4 -> 9.4,
    // 0 -> 5 m, side-on to the spawn walk, ~10-20 deg right of it, left of the radar disc), lands on a podium deck
    // (x 9.4..14.6, z 30..33.2, top = L1, glass railing, two columns) and the 1/F door (x 9.5..11.7) opens onto the
    // L1 gallery: a second, visible way up to the teahouse level. Nothing on the spawn -> doors line.
    let (ex0, ez) = (PODIUM_ESC_X, 32.0f32);
    k.steps(v(ex0, 0.0, ez), Dir::E, 1.4, l1, 0.5, 0.5, SheetMetal, "escalator");
    escalator_dress(&mut k, v(ex0, 0.0, ez), Dir::E, 1.4, l1, l1);
    let dx0 = ex0 + l1;
    k.cbx(v(dx0, l1 - 0.3, 30.0), v(PODIUM_X1, l1, 33.2), Concrete, FLOOR, "podium deck");
    k.railing(dx0, 33.15, PODIUM_X1, 33.15, l1, Glass);
    k.railing(PODIUM_X1 - 0.05, 30.0, PODIUM_X1 - 0.05, 33.2, l1, Glass);
    for x in [10.4f32, PODIUM_X1 - 0.4] {
        k.cbx(v(x - 0.2, 0.0, 32.7), v(x + 0.2, l1 - 0.3, 33.1), Concrete, SHELL, "podium column");
    }

    // --- shops: drywall partitions with glass shopfronts facing the atrium
    let dry = Some(srgb(0.90, 0.88, 0.84));
    for (y, x) in [(0.0, 20.0), (0.0, -20.0), (l1, 20.0), (l2, -20.0)] {
        k.wall(x, -45.0, x, 0.0, y, 4.6, 0.15, Drywall, dry, &[shopfront(8.0, 6.0), shopfront(24.0, 6.0), door(38.0)]);
    }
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
    // cover posts (TACTICS F12): stock crates in the west shop, a planter by the L2 office
    k.cbx(v(-28.8, 0.0, -4.5), v(-27.8, 1.0, -3.5), Wood, [0.62, 0.48, 0.30], "crate");
    k.cbx(v(-1.2, l2, -34.6), v(1.2, l2 + 0.9, -34.0), Concrete, [0.55, 0.40, 0.30], "planter");
    k.cbx(v(5.0, 0.0, -22.0), v(8.0, 1.1, -20.0), Wood, ORANGE, "kiosk");

    // --- street (south) + loading dock (north)
    k.car(-20.0, 0.0, 45.0, true, [0.85, 0.10, 0.10]); // taxi
    k.car(15.0, 0.0, 50.0, true, [0.85, 0.10, 0.10]);
    k.car(35.0, 0.0, 42.0, false, [0.15, 0.20, 0.30]);
    for (x, z) in [(-45.0, 36.0), (-30.0, 36.0), (30.0, 36.0), (45.0, 36.0)] {
        k.cbx(v(x, 0.0, z), v(x + 3.0, 0.9, z + 1.0), Concrete, [0.50, 0.50, 0.50], "planter");
    }
    // double-decker tram parked on the far track (cover; body is one solid)
    k.cbx(v(-34.0, 0.0, 64.6), v(-23.0, 4.2, 67.0), SheetMetal, [0.12, 0.42, 0.25], "tram");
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

    // ================================================================ set dressing (props)
    facade(&mut k, roof);
    handover(&mut k);
    street(&mut k);
    atrium(&mut k, l1, l2, roof, [vx0, vz0, vx1, vz1]);
    teahouse(&mut k, l1);
    backdrop(&mut k);
    wave5(&mut k);
    k
}

/// Re-tag the props added since `from` (CAMERA2 frames props whose tag contains `landmark`).
fn tag_since(k: &mut Kit, from: usize, suffix: &str) {
    for p in &mut k.l.props[from..] {
        p.tag = format!("{} {suffix}", p.tag);
    }
}

/// South facade (outer face z = 30): glass curtain over the entrance, the bilingual main
/// signs (金港 + GOLDEN HARBOUR PLAZA), flat vertical shop boards on the pilasters, canopy.
fn facade(k: &mut Kit, roof: f32) {
    let zf = 30.06;
    // glass curtain above the entrance + steel ribs
    // (wave 4: 22 -> 18.8 m wide so the L1 podium door at x 9.5..11.7 is a dark opening, not behind lit glass)
    k.glow(Box, v(0.0, 9.8, zf), v(18.8, 9.0, 0.05), Vec3::ZERO, [0.35, 0.62, 0.75], 0.45, "curtain glass");
    for i in 0..=5 {
        k.prop(Box, v(-9.4 + i as f32 * 3.76, 9.8, zf + 0.05), v(0.18, 9.0, 0.12), Vec3::ZERO, [0.75, 0.76, 0.78], Steel, "mullion");
    }
    let n0 = k.l.props.len();
    neon(k, "金港", v(0.0, 7.6, zf + 0.15), 0.0, 2.3, N_GOLD, 3.0, false, Some([0.55, 0.04, 0.06]));
    neon_frame(k, v(0.0, 7.6, zf + 0.15), 0.0, 7.2, 3.6, 0.14, N_GOLD, 3.0);
    tag_since(k, n0, "landmark");
    neon(k, "GOLDEN HARBOUR", v(0.0, 12.7, zf + 0.15), 0.0, 1.05, N_CYAN, 3.0, false, Some(BOARD));
    // entrance canopy
    k.prop(Box, v(0.0, 4.3, 31.6), v(12.0, 0.3, 3.2), Vec3::ZERO, [0.25, 0.25, 0.28], Steel, "canopy");
    k.glow(Box, v(0.0, 4.13, 32.9), v(11.6, 0.06, 0.12), Vec3::ZERO, N_PINK, 3.0, "canopy neon");
    // vertical shop boards on the facade (face the street), bilingual
    for (x, txt, col) in [(-36.0, "大三元", N_RED), (-19.0, "茶", N_GREEN), (19.0, "中日", N_PINK), (36.0, "金山", N_GOLD)] {
        neon(k, txt, v(x, 8.0, zf + 0.15), 0.0, 1.5, col, 3.0, true, Some(BOARD));
    }
    // wave 3 (G8, J19 #5): bilingual signs at EYE LEVEL on the walk from the spawn (z 58) to the doors:
    // a lit 入口 ENTRANCE box hung under the canopy (bottom 3.07 m), shop fascias over the street shopfronts
    // (bottom ~3.0 m): 中日 CAMERA (west) and 金行 GOLD (goldsmith, east)
    neon(k, "入口 ENTRANCE", v(0.0, 3.35, 33.0), 0.0, 0.3, [0.95, 0.98, 1.0], 2.2, false, Some([0.05, 0.30, 0.18]));
    for x in [-1.3f32, 1.3] {
        k.prop(Box, v(x, 3.9, 32.94), v(0.03, 0.55, 0.03), Vec3::ZERO, [0.2, 0.2, 0.22], Steel, "sign rod");
    }
    neon(k, "中日 CAMERA", v(-28.0, 3.3, zf + 0.12), 0.0, 0.36, N_PINK, 2.6, false, Some(BOARD));
    neon(k, "金行 GOLD", v(28.0, 3.3, zf + 0.12), 0.0, 0.36, N_GOLD, 2.6, false, Some([0.45, 0.04, 0.06]));
    // wave 4 (H9): the podium deck's lit fascia + a PODIUM board over the 1/F door (HK malls call the
    // raised L1 deck the podium), so the street escalator reads as the way up from the spawn
    k.glow(Box, v((PODIUM_ESC_X + 5.0 + PODIUM_X1) * 0.5, 4.82, 33.23), v(PODIUM_X1 - PODIUM_ESC_X - 5.0, 0.1, 0.04), Vec3::ZERO, N_CYAN, 2.5, "podium neon");
    neon(k, "PODIUM", v(PODIUM_DOOR_X, 8.3, zf + 0.15), 0.0, 0.45, [0.95, 0.98, 1.0], 2.4, false, Some([0.05, 0.30, 0.18]));
    // rooftop billboard: 1997 (handover year), steel legs
    neon(k, "1997", v(0.0, roof + 4.0, 26.0), 0.0, 3.6, N_RED, 3.5, false, Some([0.92, 0.88, 0.80]));
    for x in [-5.0f32, 5.0] {
        k.prop(Box, v(x, roof + 1.0, 25.6), v(0.25, 2.6, 0.25), Vec3::ZERO, [0.2, 0.2, 0.22], Steel, "billboard leg");
    }
}

/// Handover eve (30 June 1997): Union flag and SAR flag on poles at the entrance, red 七一
/// and 1997 banners down the facade.
fn handover(k: &mut Kit) {
    for (x, union) in [(-9.0f32, true), (9.0, false)] {
        k.prop(Cylinder, v(x, 5.0, 33.5), v(0.14, 10.0, 0.14), Vec3::ZERO, [0.85, 0.85, 0.88], Steel, "flagpole");
        k.prop(Sphere, v(x, 10.1, 33.5), v(0.25, 0.25, 0.25), Vec3::ZERO, [0.9, 0.75, 0.3], Steel, "flagpole");
        let c = v(x + if union { 1.3 } else { -1.3 }, 9.0, 33.5);
        if union {
            union_flag(k, c, 0.0, 2.4);
        } else {
            sar_flag(k, c, 0.0, 2.4);
        }
    }
    for (x, txt) in [(-14.5f32, "七一"), (14.5, "七一"), (-24.0, "七一"), (24.0, "七一")] {
        banner(k, v(x, 8.6, 30.08), 0.0, txt, 0.9);
    }
}

/// Street: wet asphalt, puddles with neon reflections, red Crown taxis (TAXI roof signs),
/// the tram's details, umbrellas, a phone box, newspaper stand, tenements across the road.
fn street(k: &mut Kit) {
    k.prop(Box, v(0.0, 0.01, 52.0), v(120.0, 0.02, 20.0), Vec3::ZERO, [0.26, 0.27, 0.31], Concrete, "wet asphalt");
    k.prop(Box, v(0.0, 0.08, 41.8), v(120.0, 0.16, 0.3), Vec3::ZERO, [0.6, 0.6, 0.58], Concrete, "curb");
    for i in 0..6 {
        k.prop(Box, v(-50.0 + i as f32 * 20.0, 0.025, 52.0), v(4.0, 0.02, 0.18), Vec3::ZERO, [0.95, 0.95, 0.9], Concrete, "lane dash");
    }
    // tram rails
    for z in [64.9f32, 66.7] {
        k.prop(Box, v(0.0, 0.03, z), v(120.0, 0.04, 0.12), Vec3::ZERO, [0.55, 0.55, 0.6], Steel, "tram rail");
    }
    // puddles reflecting the neon above them (rain)
    for (x, z, w, col) in [(-36.0f32, 34.0f32, 3.0f32, N_RED), (36.0, 34.5, 3.0, N_GOLD), (-8.0, 38.5, 4.0, N_CYAN), (6.0, 47.0, 3.4, N_PINK), (-12.0, 54.0, 4.0, N_GOLD)] {
        k.prop(Sphere, v(x, 0.02, z), v(w, 0.02, w * 0.6), Vec3::ZERO, [0.20, 0.23, 0.30], Water, "puddle");
        k.glow(Box, v(x, 0.035, z), v(0.35, 0.01, w * 0.5), Vec3::ZERO, col, 0.8, "neon reflection");
    }
    // taxis: red body, cream roof, roof sign; the dark saloon
    for c in [v(-20.0, 0.0, 45.0), v(15.0, 0.0, 50.0)] {
        k.prop(Box, c + v(0.0, 1.46, 0.0), v(2.2, 0.04, 1.6), Vec3::ZERO, [0.92, 0.88, 0.78], SheetMetal, "taxi vehicle roof");
        k.glow(Box, c + v(0.0, 1.62, 0.0), v(0.7, 0.26, 0.3), Vec3::ZERO, [1.0, 0.92, 0.6], 2.5, "taxi sign");
        for (dx, dz) in [(-1.4f32, -0.92f32), (1.4, -0.92), (-1.4, 0.92), (1.4, 0.92)] {
            k.prop(Cylinder, c + v(dx, 0.33, dz), v(0.64, 0.22, 0.64), v(0.0, FRAC_PI_2, 0.0), [0.05, 0.05, 0.05], Rubber, "wheel");
        }
        k.glow(Box, c + v(2.12, 0.6, 0.0), v(0.04, 0.16, 1.3), Vec3::ZERO, [1.0, 0.15, 0.1], 2.5, "tail light");
    }
    // tram dressing: cream band, lit upper deck, roof, trolley pole, advert
    let t = v(-28.5, 0.0, 65.8);
    k.prop(Box, t + v(0.0, 2.15, 0.0), v(11.1, 0.35, 2.5), Vec3::ZERO, [0.92, 0.88, 0.75], SheetMetal, "tram vehicle band");
    k.glow(Box, t + v(0.0, 3.25, -1.22), v(10.4, 0.8, 0.04), Vec3::ZERO, [1.0, 0.88, 0.6], 1.4, "tram windows");
    k.glow(Box, t + v(0.0, 1.45, -1.22), v(10.4, 0.8, 0.04), Vec3::ZERO, [1.0, 0.88, 0.6], 1.2, "tram windows");
    k.prop(Box, t + v(0.0, 4.3, 0.0), v(11.0, 0.2, 2.3), Vec3::ZERO, [0.2, 0.22, 0.2], SheetMetal, "tram roof");
    k.prop(Box, t + v(1.5, 5.3, 0.0), v(4.0, 0.06, 0.06), v(0.0, 0.0, 0.45), [0.15, 0.15, 0.15], Steel, "trolley pole");
    // umbrellas (rain) along the sidewalk, phone box, newspaper stand
    for (i, (x, z)) in [(-44.0f32, 33.5f32), (-31.0, 33.2), (-5.0, 34.0), (24.0, 33.4), (42.0, 33.8)].into_iter().enumerate() {
        let col = [[0.10, 0.12, 0.15], [0.85, 0.15, 0.20], [0.20, 0.40, 0.75], [0.95, 0.80, 0.20], [0.10, 0.12, 0.15]][i];
        k.prop(Cylinder, v(x, 1.0, z), v(0.04, 2.0, 0.04), Vec3::ZERO, [0.2, 0.2, 0.2], Steel, "umbrella");
        k.prop(Cone, v(x, 2.1, z), v(1.2, 0.4, 1.2), Vec3::ZERO, col, Fabric, "umbrella");
    }
    // wave 3 (G8): Hong Kong street-name plate on a kerb post facing the spawn, Chinese over English, black on
    // white (lit by the street: unlit white plate), bottom edge 1.98 m
    let sp = v(-4.5, 0.0, 41.4);
    k.prop(Cylinder, sp + Vec3::Y * 1.3, v(0.08, 2.6, 0.08), Vec3::ZERO, [0.45, 0.45, 0.48], Steel, "sign post");
    k.glow(Box, sp + v(0.0, 2.36, 0.06), v(1.56, 0.76, 0.04), Vec3::ZERO, [0.86, 0.86, 0.82], 0.9, "street plate");
    neon(k, "金山道", sp + v(0.0, 2.52, 0.09), 0.0, 0.26, [0.04, 0.04, 0.05], 0.0, false, None);
    neon(k, "KAM SHAN RD", sp + v(0.0, 2.13, 0.09), 0.0, 0.15, [0.04, 0.04, 0.05], 0.0, false, None);
    k.prop(Box, v(-52.0, 1.15, 38.0), v(1.0, 2.3, 1.0), Vec3::ZERO, [0.85, 0.15, 0.12], SheetMetal, "phone box");
    k.glow(Box, v(-52.0, 2.15, 38.52), v(0.8, 0.2, 0.02), Vec3::ZERO, [1.0, 0.95, 0.85], 2.0, "phone sign");
    k.prop(Box, v(48.0, 0.8, 36.0), v(2.4, 1.6, 1.2), Vec3::ZERO, [0.30, 0.45, 0.30], Wood, "news stand");
    k.prop(Box, v(48.0, 1.75, 36.4), v(2.8, 0.08, 2.0), v(0.0, 0.15, 0.0), [0.15, 0.40, 0.20], Fabric, "news stand");
    // tenements across the road (outside the bounds): stacked windows, AC boxes, neon blades
    for (i, x) in [-48.0f32, -18.0, 12.0, 42.0].into_iter().enumerate() {
        let h = 28.0 + (i % 2) as f32 * 8.0;
        let col = [[0.62, 0.55, 0.50], [0.55, 0.60, 0.58], [0.66, 0.60, 0.48], [0.52, 0.52, 0.58]][i];
        k.prop(Box, v(x, h * 0.5, 76.0), v(26.0, h, 10.0), Vec3::ZERO, col, Concrete, "tenement");
        for f in 0..4 {
            let y = 5.0 + f as f32 * 6.0;
            k.glow(Box, v(x + (hash(i as u32 * 9 + f) - 0.5) * 8.0, y, 70.95), v(10.0, 1.2, 0.05), Vec3::ZERO, [1.0, 0.85, 0.55], 1.1, "lit window");
            if f == 0 && i % 2 == 0 {
                k.prop(Box, v(x - 9.0 + f as f32 * 5.0, y - 1.2, 70.7), v(0.8, 0.6, 0.5), Vec3::ZERO, [0.75, 0.75, 0.72], SheetMetal, "ac unit");
            }
        }
        let (txt, ncol) = [("王", N_RED), ("BAR", N_PINK), ("", N_CYAN), ("", N_GOLD)][i];
        if txt.is_empty() {
            continue; // behind the spawn: two blades are enough (prop budget for the eye-level signs, wave 3)
        }
        neon(k, txt, v(x + 6.0, 9.0, 70.7), PI, 1.3, ncol, 3.0, txt.chars().count() > 1 && txt.is_ascii() && txt.len() < 4, Some(BOARD));
    }
}

/// Atrium: skylight ribs, escalator glow, electronics shop CRT wall, shop signs on the
/// shopfronts facing the void, fountain glow, hanging lanterns, kiosk pagers.
fn atrium(k: &mut Kit, l1: f32, l2: f32, roof: f32, vd: [f32; 4]) {
    let [vx0, vz0, vx1, vz1] = vd;
    for i in 0..=4 {
        let x = vx0 + i as f32 * (vx1 - vx0) / 4.0;
        k.prop(Box, v(x, roof - 0.1, (vz0 + vz1) * 0.5), v(0.18, 0.25, vz1 - vz0), Vec3::ZERO, [0.82, 0.84, 0.86], Steel, "skylight rib");
    }
    for z in [vz0 + 7.5, vz0 + 15.0, vz0 + 22.5] {
        k.prop(Box, v(0.0, roof - 0.1, z), v(vx1 - vx0, 0.25, 0.18), Vec3::ZERO, [0.82, 0.84, 0.86], Steel, "skylight rib");
    }
    k.glow(Box, v(0.0, roof + 0.2, (vz0 + vz1) * 0.5), v(vx1 - vx0, 0.05, vz1 - vz0), Vec3::ZERO, [0.70, 0.55, 0.70], 0.5, "dusk sky glass");
    // fountain glow
    k.glow(Box, v(0.0, 0.44, -10.0), v(7.2, 0.03, 7.2), Vec3::ZERO, [0.3, 0.8, 0.95], 1.0, "fountain glow");
    // electronics shop (L0 east): CRT wall seen through the shopfront at z -21
    for r in 0..2 {
        for c in 0..3 {
            let p = v(23.0, 0.9 + r as f32 * 0.75, -23.0 + c as f32 * 0.9);
            k.prop(Box, p, v(0.6, 0.62, 0.8), Vec3::ZERO, [0.18, 0.18, 0.2], Rubber, "tv");
            let col = [[0.4, 0.8, 1.0], [1.0, 0.6, 0.3], [0.5, 1.0, 0.5]][(r + c) % 3];
            k.glow(Box, p - v(0.31, 0.0, 0.0), v(0.02, 0.5, 0.66), Vec3::ZERO, col, 1.6, "tv screen");
        }
    }
    // shop signs over the shopfronts facing the void (east wall faces -x, west wall faces +x)
    for (x, y, z, yaw, txt, col) in [
        (19.9f32, 3.4f32, -21.0f32, -FRAC_PI_2, "TV", N_CYAN),
        (19.9, 3.4, -37.0, -FRAC_PI_2, "大王", N_RED),
        (-19.9, 3.4, -21.0, FRAC_PI_2, "金山", N_GOLD),
        (-19.9, 3.4, -37.0, FRAC_PI_2, "金", N_PINK),
        (19.9, l1 + 3.4, -21.0, -FRAC_PI_2, "OK", N_PINK),
        (19.9, l1 + 3.4, -37.0, -FRAC_PI_2, "日", N_GREEN),
        (-19.9, l2 + 3.4, -21.0, FRAC_PI_2, "工", N_CYAN),
        (-19.9, l2 + 3.4, -37.0, FRAC_PI_2, "中", N_GOLD),
    ] {
        neon(k, txt, v(x + frame(yaw).0.x * 0.1, y, z), yaw, 0.7, col, 3.0, false, Some(BOARD));
    }
    // red lanterns hanging in the void
    for (x, z, y) in [(-6.0f32, -2.0f32, l2 + 2.5), (6.0, -20.0, l2 + 2.6), (0.0, -11.0, l2 + 3.2)] {
        k.prop(Box, v(x, (y + roof) * 0.5, z), v(0.02, roof - y, 0.02), Vec3::ZERO, [0.2, 0.2, 0.2], Steel, "lantern cord");
        lantern(k, v(x, y, z), 0.9);
    }
    // pager / phone kiosk counters (1997: pagers, Nokia-era phones)
    for (x, col) in [(-6.5f32, N_CYAN), (6.5, N_GOLD)] {
        k.glow(Box, v(x, 1.12, -21.0), v(2.8, 0.04, 1.8), Vec3::ZERO, col, 0.8, "kiosk glass");
        for i in 0..2 {
            k.prop(Box, v(x - 0.6 + i as f32 * 1.2, 1.18, -21.0), v(0.14, 0.06, 0.24), Vec3::ZERO, [0.15, 0.15, 0.18], Rubber, "pager");
        }
    }
    // gallery edge light strips
    for y in [l1, l2] {
        k.glow(Box, v(0.0, y - 0.45, vz1 + 0.12), v(vx1 - vx0, 0.06, 0.04), Vec3::ZERO, [1.0, 0.9, 0.7], 2.0, "gallery light");
        k.glow(Box, v(0.0, y - 0.45, vz0 - 0.12), v(vx1 - vx0, 0.06, 0.04), Vec3::ZERO, [1.0, 0.9, 0.7], 2.0, "gallery light");
    }
}

/// Birdcage teahouse (L1 north): cages hanging over the tables, round tables with
/// teapots and bamboo steamers, the 茶 / TEA sign, lanterns.
fn teahouse(k: &mut Kit, l1: f32) {
    for (i, x) in [-7.3f32, -1.3, 4.7].into_iter().enumerate() {
        birdcage(k, v(x, l1 + 3.4, -37.3), [0.70, 0.50, 0.25]);
        k.prop(Sphere, v(x + 0.3, l1 + 0.86, -37.0), v(0.26, 0.2, 0.26), Vec3::ZERO, [0.92, 0.92, 0.88], Plaster, "teapot");
        for s in 0..2 {
            k.prop(Cylinder, v(x - 0.3, l1 + 0.82 + s as f32 * 0.1, -37.5), v(0.3, 0.1, 0.3), Vec3::ZERO, [0.80, 0.68, 0.42], Wood, "steamer");
        }
        let _ = i;
    }
    for x in [-10.5f32, 8.0] {
        k.prop(Cylinder, v(x, l1 + 0.74, -34.5), v(1.4, 0.06, 1.4), Vec3::ZERO, [0.55, 0.25, 0.15], Wood, "round table");
        k.prop(Cylinder, v(x, l1 + 0.37, -34.5), v(0.12, 0.74, 0.12), Vec3::ZERO, [0.3, 0.2, 0.1], Wood, "round table");
    }
    neon(k, "茶", v(-6.0, l1 + 3.0, -41.7), 0.0, 1.0, N_GREEN, 3.0, false, Some([0.45, 0.05, 0.05]));
    neon(k, "TEA", v(-3.2, l1 + 3.0, -41.7), 0.0, 0.7, N_GOLD, 3.0, false, Some([0.45, 0.05, 0.05]));
    for x in [-11.0f32, 9.0] {
        lantern(k, v(x, l1 + 2.6, -40.5), 0.7);
    }
}

/// Victoria Harbour skyline beyond the dock (north, outside the bounds): the Bank of China
/// tower (stacked prisms, lit X bracing), Central Plaza (gold top, spire), others.
fn backdrop(k: &mut Kit) {
    let body = [0.22, 0.24, 0.30];
    let c = v(18.0, 0.0, -112.0);
    k.prop(Box, c + v(0.0, 35.0, 0.0), v(22.0, 70.0, 22.0), Vec3::ZERO, body, Glass, "bank tower");
    k.prop(Wedge, c + v(0.0, 80.0, 0.0), v(22.0, 20.0, 22.0), v(-FRAC_PI_2, 0.0, 0.0), body, Glass, "bank tower");
    k.prop(Box, c + v(-5.5, 95.0, 5.5), v(11.0, 30.0, 11.0), Vec3::ZERO, body, Glass, "bank tower");
    k.prop(Wedge, c + v(-5.5, 116.0, 5.5), v(11.0, 12.0, 11.0), v(0.0, 0.0, 0.0), body, Glass, "bank tower");
    k.prop(Cylinder, c + v(-8.0, 130.0, 8.0), v(0.4, 16.0, 0.4), Vec3::ZERO, [0.8, 0.8, 0.8], Steel, "mast");
    for i in 0..3 {
        let y0 = 8.0 + i as f32 * 22.0;
        let a = c + v(-11.0, y0, 11.05);
        let b = c + v(11.0, y0 + 22.0, 11.05);
        bar(k, a, b, 0.0, 0.5, 0.1, [0.95, 0.97, 1.0], 2.2, "lit bracing");
        bar(k, v(a.x, b.y, a.z), v(b.x, a.y, a.z), 0.0, 0.5, 0.1, [0.95, 0.97, 1.0], 2.2, "lit bracing");
    }
    let p = v(-34.0, 0.0, -104.0);
    k.prop(Box, p + v(0.0, 40.0, 0.0), v(16.0, 80.0, 16.0), v(PI * 0.25, 0.0, 0.0), [0.30, 0.28, 0.25], Concrete, "plaza tower");
    k.prop(Cone, p + v(0.0, 86.0, 0.0), v(14.0, 12.0, 14.0), v(PI * 0.25, 0.0, 0.0), [0.30, 0.28, 0.25], Concrete, "plaza tower");
    k.prop(Cylinder, p + v(0.0, 100.0, 0.0), v(0.5, 18.0, 0.5), Vec3::ZERO, [0.9, 0.85, 0.6], Steel, "spire");
    for i in 0..4 {
        k.glow(Box, p + v(0.0, 60.0 + i as f32 * 6.0, 0.0), v(16.6, 1.0, 16.6), v(PI * 0.25, 0.0, 0.0), [1.0, 0.75, 0.3], 1.8, "gold band");
    }
    let mut seed = 40;
    for (x, z, w, h) in [(-70.0, -96.0, 18.0, 55.0), (52.0, -100.0, 16.0, 62.0), (80.0, -90.0, 18.0, 44.0), (-6.0, -128.0, 16.0, 50.0)] {
        skyscraper(k, x, z, w, h, v(0.0, 0.0, 1.0), [0.18, 0.19, 0.24], [1.0, 0.86, 0.6], seed);
        seed += 1;
    }
    // the Peak ridge (dark hills behind the skyline)
    for (x, s) in [(-60.0f32, 120.0f32), (40.0, 150.0)] {
        k.prop(Sphere, v(x, 0.0, -170.0), v(s, 110.0, 60.0), Vec3::ZERO, [0.16, 0.20, 0.20], Dirt, "peak");
    }
}

/// Wave 5 (SETS5): D1 altitude piece, D2 biome layers (sky / mid / near, weather tie-in), PhysPropDef placements.
fn wave5(k: &mut Kit) {
    use super::kit_d as kd;
    // D1 target relief = the highest walkable surface built (test sets5_d1_altitude)
    // CORE seed was 18: the plaza has no free 12 m strip on any floor off the routes; 14.4 is the built relief
    k.l.altitude_hint = 14.4;
    kd::stepped_hill(k, -46.0, 50.0, 22.0, 3, 2.4, Dir::N, co_core::MaterialId::Concrete, [0.72, 0.68, 0.62], [0.85, 0.20, 0.15], Some([0.20, 0.40, 0.22]), "pier terraces");
    kd::belvedere(k, v(-46.0, 7.2, 44.9), Dir::S, 7.2, co_core::MaterialId::Steel, [0.40, 0.42, 0.46], [0.85, 0.20, 0.15], "pier signal mast");
    use crate::def::PropKind;
    kd::stepped_hill(k, -49.0, -59.0, 16.0, 3, 2.4, Dir::S, co_core::MaterialId::Concrete, [0.70, 0.66, 0.60], [0.85, 0.20, 0.15], Some([0.20, 0.40, 0.22]), "harbour steps");
    kd::biome_layers(k, kd::Biome::Metro, 902, 12, 12);
    // near layer on the reel line: right of the spawn's first 20 m
    let (s, yaw) = (k.l.player_spawn, k.l.player_yaw);
    let fwd = v(-yaw.sin(), 0.0, -yaw.cos());
    kd::near_strip(k, s + fwd * 4.0, s + fwd * 22.0, 3.0, 8, kd::Biome::Metro, crate::def::Weather::Rain, 992);
    kd::phys(k, PropKind::ExplosiveBarrel, v(42.0, 0.0, -10.0), 1.60, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(38.0, 0.0, 40.0), 1.40, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(-6.0, 0.0, 32.0), 2.30, "w5 explosivebarrel");
    kd::phys(k, PropKind::ExplosiveBarrel, v(42.0, 0.0, -42.0), 1.30, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(-16.0, 0.0, 44.0), 2.00, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(10.0, 0.0, -54.0), 0.10, "w5 explosivebarrel");
    kd::phys(k, PropKind::FuelTank, v(-46.0, 0.0, -48.0), 0.0, "w5 fueltank");
}
