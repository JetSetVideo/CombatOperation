//! Level 0 — Proving Ground: the wave-0 test range from `plugins/world.rs`,
//! ported 1:1 (same solids, spawns, lamps) so every existing scenario still lines up.
use super::kit::*;
use crate::def::*;
use co_core::MaterialId::*;
use std::f32::consts::PI;

pub fn build() -> Kit {
    let mut k = Kit::new(0, "Proving Ground", 55.0, 75.0, 30.0);
    k.ground(Dirt, srgb(0.62, 0.58, 0.42));
    // Crate cluster (wood) near the start.
    for (x, z, h) in [(-4.0, 12.0, 1.0), (-3.0, 12.0, 1.0), (-3.5, 12.0, 2.0), (5.0, 9.0, 1.2), (6.2, 9.0, 1.2)] {
        k.solid(v(x, h * 0.5 + if h > 1.5 { 0.5 } else { 0.0 }, z), v(1.0, 1.0, 1.0), Wood, "crate");
    }
    // Concrete wall with a gap, the first cover line.
    k.solid(v(-7.0, 1.1, 2.0), v(10.0, 2.2, 0.3), Concrete, "wall");
    k.solid(v(8.0, 1.1, 2.0), v(10.0, 2.2, 0.3), Concrete, "wall");
    // Plywood fence, thin, shoot-through.
    k.solid(v(0.0, 0.9, -6.0), v(6.0, 1.8, 0.04), Plywood, "fence");
    // Steel plate and glass pane.
    k.solid(v(-10.0, 1.0, -8.0), v(2.0, 2.0, 0.02), SheetMetal, "plate");
    k.solid(v(10.0, 1.2, -8.0), v(3.0, 1.6, 0.02), Glass, "window");
    // Brick house with door gap and flat concrete roof.
    let (hx, hz) = (-14.0, -22.0);
    k.solid(v(hx, 1.6, hz - 4.0), v(8.0, 3.2, 0.3), Brick, "wall");
    k.solid(v(hx - 4.0, 1.6, hz), v(0.3, 3.2, 8.0), Brick, "wall");
    k.solid(v(hx + 4.0, 1.6, hz - 2.5), v(0.3, 3.2, 3.0), Brick, "wall");
    k.solid(v(hx + 4.0, 1.6, hz + 2.5), v(0.3, 3.2, 3.0), Brick, "wall");
    k.solid(v(hx, 1.6, hz + 4.0), v(8.0, 3.2, 0.3), Brick, "wall");
    k.solid(v(hx, 3.35, hz), v(8.6, 0.3, 8.6), ReinforcedConcrete, "roof");
    k.solid(v(hx + 1.5, 0.05, hz - 1.0), v(0.6, 0.1, 3.0), Fabric, "rug");
    // Raised platform with steps.
    k.solid(v(14.0, 1.0, -24.0), v(8.0, 2.0, 8.0), Concrete, "platform");
    for i in 0..4 {
        let h = 0.5 * (i + 1) as f32;
        k.solid(v(6.5 + i as f32, h * 0.5, -24.0), v(1.0, h, 2.0), Concrete, "stairs");
    }
    // Watchtower (wood legs, steel cabin) far end + ladder up to the deck.
    for (dx, dz) in [(-1.2, -1.2), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2)] {
        k.solid(v(4.0 + dx, 3.0, -46.0 + dz), v(0.25, 6.0, 0.25), Wood, "post");
    }
    k.solid(v(4.0, 6.1, -46.0), v(3.0, 0.2, 3.0), Wood, "deck");
    k.solid(v(4.0, 6.8, -47.4), v(3.0, 1.2, 0.1), SheetMetal, "cabin");
    // ladder (steep steps) from the south up to the deck edge (z = -44.5)
    k.ladder(v(4.0, 0.0, -44.5 + 13.0 * 0.4), Dir::N, 6.2);
    // Sandbag line and a water trough.
    for i in 0..6 {
        k.solid(v(-6.0 + i as f32 * 1.1, 0.35, -34.0), v(1.0, 0.7, 0.6), Sand, "sandbag");
    }
    k.solid(v(-2.0, 0.4, -14.0), v(3.0, 0.8, 1.0), Water, "trough");

    k.spawn(v(0.0, 0.0, 22.0), 0.0, v(4.0, 1.0, 4.0));
    // Set-dressing smoke test for the PropDef contract (decoration only, no collider).
    k.palm(-7.0, 18.0, 6.0, 0.6);
    k.pine(7.5, 17.0, 7.0);
    k.end(v(0.0, 0.0, -62.0), v(4.0, 1.0, 4.0));
    k.bot(v(0.0, 0.0, -12.0), PI, "guard", 1, &[v(0.0, 0.0, -12.0), v(6.0, 0.0, -12.0)]);
    k.bot(v(-14.0, 0.0, -22.0), PI, "guard", 1, &[]);
    k.bot(v(14.0, 2.0, -24.0), PI, "guard", 2, &[v(12.0, 2.0, -26.0), v(16.0, 2.0, -22.0)]);
    k.bot(v(4.0, 6.2, -46.0), PI, "sniper", 2, &[]);
    k.bot(v(-3.0, 0.0, -38.0), PI * 0.8, "guard", 1, &[v(-3.0, 0.0, -38.0), v(3.0, 0.0, -38.0)]);

    // Night lamps (wave 0 positions) + a switch/generator circuit, barrels, alarm.
    let mut lamps = vec![];
    for (i, p) in [v(-14.0, 3.0, -17.5), v(8.0, 3.5, -10.0), v(4.0, 7.6, -45.0), v(0.0, 3.0, 4.0)].into_iter().enumerate() {
        lamps.push(k.lamp(p, [1.0, 0.78, 0.45], 120_000.0, 18.0, None, i < 2, false));
    }
    k.circuit(v(18.0, 0.0, -18.0), v(-9.8, 1.4, -22.0), &lamps, Some(v(-14.0, 2.8, -25.6)));
    k.barrel(9.0, 0.0, -14.0);
    k.barrel(-8.0, 0.0, -30.0);
    k.door_leaf(v(hx + 4.0, 0.0, hz), false);
    k.objective(1, ObjectiveKind::Reach, v(14.0, 2.0, -24.0), "take the platform", false, 100);
    k.objective(2, ObjectiveKind::Retrieve, v(-14.0, 0.0, -22.0), "range log in the brick house", false, 150);
    k.objective(3, ObjectiveKind::Eliminate, v(4.0, 6.2, -46.0), "tower sniper", true, 100);
    let (p, i, a) = super::palette::era_palette(1965);
    k.l.paper = p;
    k.l.ink = i;
    k.l.accents = a;
    dress(&mut k);
    wave5(&mut k);
    k
}

/// 1965 desert training annex dressing (props only: the solids above stay 1:1 with wave 0 so
/// every existing scenario still lines up): mesas, Quonset huts, water tower, range boards
/// and flags, pop-up target silhouettes, jeeps, telephone line, perimeter fence, cacti,
/// bleachers, fuel drums, the range office sign, a tower roof + searchlight.
fn dress(k: &mut Kit) {
    use super::kit_c::*;
    use crate::def::PropShape::*;
    use co_core::Vec3;
    use std::f32::consts::FRAC_PI_2;
    let tan = [0.78, 0.58, 0.40];
    let rust = [0.70, 0.42, 0.28];
    let olive = [0.36, 0.40, 0.24];
    // mesas and buttes on the horizon (outside the bounds)
    for (i, (x, z, w, h)) in [(-120.0f32, -140.0f32, 70.0f32, 38.0f32), (-30.0, -170.0, 90.0, 52.0), (70.0, -150.0, 60.0, 30.0), (140.0, -60.0, 50.0, 44.0), (-150.0, 10.0, 60.0, 34.0), (120.0, 80.0, 70.0, 26.0)].into_iter().enumerate() {
        let col = if i % 2 == 0 { tan } else { rust };
        k.prop(Box, v(x, h * 0.5, z), v(w, h, w * 0.6), v(i as f32 * 0.4, 0.0, 0.0), col, Sand, "mesa");
        k.prop(Box, v(x, h + 1.2, z), v(w * 0.9, 2.4, w * 0.5), v(i as f32 * 0.4, 0.0, 0.0), [0.62, 0.40, 0.30], Sand, "mesa cap");
        k.prop(Sphere, v(x + w * 0.4, 0.0, z + 8.0), v(w * 0.7, h * 0.9, w * 0.5), Vec3::ZERO, col, Sand, "talus");
    }
    // Quonset huts (west), half-buried corrugated half-cylinders with end walls and doors
    for (i, z) in [10.0f32, -6.0, -40.0].into_iter().enumerate() {
        let c = v(-44.0, 0.0, z);
        k.prop(Cylinder, c, v(7.0, 12.0, 7.0), v(FRAC_PI_2, FRAC_PI_2, 0.0), [0.62, 0.64, 0.60], SheetMetal, "quonset hut");
        k.prop(Box, c + v(6.02, 1.1, 0.0), v(0.1, 2.2, 1.4), Vec3::ZERO, [0.35, 0.30, 0.22], Wood, "hut door");
        neon(k, &format!("{}", i + 1), c + v(6.05, 2.75, 0.0), FRAC_PI_2, 0.6, [0.1, 0.1, 0.1], 0.0, false, Some([0.95, 0.95, 0.9]));
    }
    // water tower (north-east)
    let wt = v(40.0, 0.0, -55.0);
    for (dx, dz) in [(-2.0f32, -2.0f32), (2.0, -2.0), (-2.0, 2.0), (2.0, 2.0)] {
        k.prop(Box, wt + v(dx * 0.8, 6.0, dz * 0.8), v(0.3, 12.0, 0.3), v(0.0, dz * 0.04, -dx * 0.04), [0.45, 0.35, 0.25], Wood, "water tower leg");
    }
    k.prop(Cylinder, wt + Vec3::Y * 14.0, v(5.0, 4.0, 5.0), Vec3::ZERO, [0.55, 0.42, 0.30], Wood, "water tower");
    k.prop(Cone, wt + Vec3::Y * 16.8, v(5.6, 1.6, 5.6), Vec3::ZERO, [0.40, 0.30, 0.22], Wood, "water tower");
    // range distance boards + red range flags
    for (txt, z) in [("25", -2.0f32), ("50", -27.0), ("75", -52.0)] {
        neon(k, txt, v(-30.0, 2.4, z), FRAC_PI_2, 0.9, [0.08, 0.08, 0.08], 0.0, false, Some([0.95, 0.94, 0.88]));
        k.prop(Box, v(-30.05, 1.0, z), v(0.15, 2.0, 0.15), Vec3::ZERO, [0.4, 0.3, 0.2], Wood, "board post");
    }
    for (x, z) in [(-28.0f32, -64.0f32), (28.0, -64.0), (-28.0, 8.0), (28.0, 8.0)] {
        k.prop(Cylinder, v(x, 3.0, z), v(0.08, 6.0, 0.08), Vec3::ZERO, [0.85, 0.85, 0.85], Steel, "flagpole");
        k.prop(Box, v(x + 0.75, 5.5, z), v(1.4, 0.9, 0.03), Vec3::ZERO, [0.85, 0.12, 0.10], Fabric, "range flag");
    }
    // pop-up target silhouettes at the far line
    for i in 0..8 {
        let x = -21.0 + i as f32 * 6.0;
        let z = -58.0 - (i % 2) as f32 * 3.0;
        k.prop(Box, v(x, 0.5, z), v(1.4, 1.0, 0.3), Vec3::ZERO, [0.76, 0.66, 0.46], Sand, "target berm");
        k.prop(Box, v(x, 1.55, z), v(0.06, 1.1, 0.06), Vec3::ZERO, [0.4, 0.3, 0.2], Wood, "target post");
        k.prop(Capsule, v(x, 1.75, z - 0.05), v(1.0, 1.4, 0.06), Vec3::ZERO, [0.15, 0.20, 0.12], Plywood, "target silhouette");
        k.prop(Sphere, v(x, 2.75, z - 0.05), v(0.45, 0.5, 0.06), Vec3::ZERO, [0.15, 0.20, 0.12], Plywood, "target silhouette");
    }
    // two M151-style jeeps by the huts
    for (x, z) in [(-36.0f32, 18.0f32), (-36.0, -16.0)] {
        let c = v(x, 0.0, z);
        k.prop(Box, c + v(0.0, 0.75, 0.0), v(1.6, 0.55, 3.4), Vec3::ZERO, olive, SheetMetal, "jeep");
        k.prop(Box, c + v(0.0, 1.2, -1.0), v(1.5, 0.35, 1.3), Vec3::ZERO, olive, SheetMetal, "jeep hood");
        k.prop(Box, c + v(0.0, 1.55, -0.3), v(1.5, 0.5, 0.05), v(0.0, -0.2, 0.0), [0.55, 0.65, 0.65], Glass, "jeep windshield");
        for (dx, dz) in [(-0.8f32, -1.1f32), (0.8, -1.1), (-0.8, 1.1), (0.8, 1.1)] {
            k.prop(Cylinder, c + v(dx, 0.4, dz), v(0.8, 0.25, 0.8), v(0.0, 0.0, FRAC_PI_2), [0.1, 0.1, 0.1], Rubber, "wheel");
        }
        k.prop(Box, c + v(0.0, 1.0, 1.65), v(0.9, 0.4, 0.1), Vec3::ZERO, [0.95, 0.95, 0.9], SheetMetal, "jeep star panel");
    }
    // telephone line along the east edge
    let mut last: Option<Vec3> = None;
    for i in 0..8 {
        let p = v(50.0, 0.0, 70.0 - i as f32 * 20.0);
        k.prop(Cylinder, p + Vec3::Y * 4.0, v(0.25, 8.0, 0.25), Vec3::ZERO, [0.38, 0.28, 0.18], Wood, "telephone pole");
        k.prop(Box, p + Vec3::Y * 7.4, v(0.15, 0.15, 1.8), Vec3::ZERO, [0.38, 0.28, 0.18], Wood, "telephone pole");
        let top = p + Vec3::Y * 7.5;
        if let Some(a) = last {
            beam(k, a, top, 0.03, [0.1, 0.1, 0.1], Steel, "telephone wire");
        }
        last = Some(top);
    }
    // perimeter fence (west and east): posts + two wire strands
    for x in [-53.0f32, 53.0] {
        for j in 0..15 {
            k.prop(Box, v(x, 0.7, 70.0 - j as f32 * 10.0), v(0.1, 1.4, 0.1), Vec3::ZERO, [0.45, 0.35, 0.25], Wood, "fence post");
        }
        for y in [0.7f32, 1.25] {
            k.prop(Box, v(x, y, 0.0), v(0.02, 0.02, 140.0), Vec3::ZERO, [0.35, 0.35, 0.35], Steel, "barbed wire");
        }
    }
    // cacti, scrub, tumbleweeds
    for i in 0..10u32 {
        let x = -48.0 + hash(i * 3 + 1) * 96.0;
        let z = -70.0 + hash(i * 5 + 2) * 140.0;
        if x.abs() < 24.0 && z > -66.0 && z < 30.0 {
            continue; // keep the firing lanes clean
        }
        let h = 1.6 + hash(i) * 1.6;
        k.prop(Capsule, v(x, h * 0.5, z), v(0.5, h, 0.5), Vec3::ZERO, [0.30, 0.48, 0.28], Wood, "cactus");
        k.prop(Capsule, v(x + 0.45, h * 0.6, z), v(0.28, h * 0.4, 0.28), v(0.0, 0.0, -0.3), [0.30, 0.48, 0.28], Wood, "cactus");
        k.prop(Sphere, v(x - 2.0, 0.35, z + 1.5), v(0.9, 0.6, 0.9), Vec3::ZERO, [0.62, 0.55, 0.35], Wood, "scrub");
    }
    // observation bleachers behind the start line
    for s in 0..3 {
        k.prop(Box, v(18.0, 0.25 + s as f32 * 0.5, 30.0 + s as f32 * 0.8), v(8.0, 0.5 + s as f32 * 1.0, 0.8), Vec3::ZERO, [0.55, 0.42, 0.28], Wood, "bleachers");
    }
    k.prop(Box, v(18.0, 3.4, 31.0), v(8.6, 0.12, 3.0), v(0.0, -0.1, 0.0), [0.40, 0.42, 0.30], Fabric, "bleachers roof");
    // fuel drums by the huts
    for i in 0..8 {
        let p = v(-38.5 + (i % 4) as f32 * 0.65, 0.45, 0.5 + (i / 4) as f32 * 0.65);
        k.prop(Cylinder, p, v(0.58, 0.9, 0.58), Vec3::ZERO, if i % 3 == 0 { [0.65, 0.20, 0.15] } else { olive }, SheetMetal, "fuel drum");
    }
    // range office sign on the brick house, tower roof + searchlight
    neon(k, "RANGE", v(-14.0, 2.75, -17.8), 0.0, 0.45, [0.1, 0.1, 0.1], 0.0, false, Some([0.92, 0.88, 0.70]));
    // wave 6: 0.65 m higher, the sniper stood with his head in it
    k.prop(Wedge, v(4.0, 8.65, -46.0), v(3.4, 0.8, 3.4), v(FRAC_PI_2, 0.0, 0.0), [0.45, 0.35, 0.25], Wood, "tower roof");
    k.prop(Cylinder, v(5.2, 8.1, -45.0), v(0.5, 0.5, 0.5), v(0.0, FRAC_PI_2, 0.0), [0.25, 0.25, 0.27], Steel, "searchlight");
    for (dx, dz) in [(-1.2f32, -1.2f32), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2)] {
        k.prop(Box, v(4.0 + dx, 7.35, -46.0 + dz), v(0.12, 2.3, 0.12), Vec3::ZERO, [0.45, 0.35, 0.25], Wood, "tower roof post");
    }
    // windsock at the platform
    k.prop(Cylinder, v(18.0, 3.5, -27.5), v(0.07, 3.0, 0.07), Vec3::ZERO, [0.8, 0.8, 0.8], Steel, "windsock pole");
    k.prop(Cone, v(18.7, 4.8, -27.5), v(0.4, 1.3, 0.4), v(0.0, 0.0, FRAC_PI_2 + 0.25), [1.0, 0.45, 0.1], Fabric, "windsock");
}

/// Wave 5 (SETS5): D1 altitude piece, D2 biome layers (sky / mid / near, weather tie-in), PhysPropDef placements.
fn wave5(k: &mut Kit) {
    use super::kit_d as kd;
    // D1 target relief = the highest walkable surface built (test sets5_d1_altitude)
    k.l.altitude_hint = 7.2;
    use crate::def::PropKind;
    kd::stepped_hill(k, -45.0, -65.0, 14.0, 3, 2.4, Dir::S, co_core::MaterialId::Concrete, [0.62, 0.62, 0.58], [0.36, 0.36, 0.34], Some([0.42, 0.52, 0.30]), "training bastion");
    kd::biome_layers(k, kd::Biome::Riviera, 671, 8, 10);
    // near layer on the reel line: right of the spawn's first 20 m
    let (s, yaw) = (k.l.player_spawn, k.l.player_yaw);
    let fwd = v(-yaw.sin(), 0.0, -yaw.cos());
    kd::near_strip(k, s + fwd * 4.0, s + fwd * 22.0, 3.0, 8, kd::Biome::Riviera, crate::def::Weather::Clear, 191);
    kd::phys(k, PropKind::ExplosiveBarrel, v(7.0, 0.0, -43.0), 1.30, "w5 explosivebarrel");
    kd::phys(k, PropKind::ExplosiveBarrel, v(7.0, 0.0, -21.0), 1.70, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(15.0, 0.0, 1.0), 1.50, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(1.0, 0.0, -45.0), 2.70, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(3.0, 0.0, 7.0), 1.10, "w5 ammocrate");
}
