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
    k
}
