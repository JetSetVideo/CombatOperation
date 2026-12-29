//! The twelve hidden places. One thread runs through all of them: somebody who signs "A.V." buys what others stole, from the
//! film cut in Werfen in 1954 to the archive of Terminus in 2014.
use super::ClueKind::*;
use super::Latch::{At, Wall};
use super::Move::*;
use super::Side::{E, N, S, W};
use super::*;
use crate::def::PropShape as PropS;
use std::f32::consts::PI;

const PAPER: [f32; 3] = [0.95, 0.92, 0.82];
const INK: [f32; 3] = [0.08, 0.07, 0.09];
const IRON: [f32; 3] = [0.20, 0.21, 0.23];
const RED: [f32; 3] = [0.76, 0.13, 0.10];
const BRASS: [f32; 3] = [0.84, 0.64, 0.24];
const WARM: [f32; 3] = [1.0, 0.78, 0.45];
const COLD: [f32; 3] = [0.80, 0.92, 1.0];
const Q: f32 = FRAC_PI_2;
const O: Vec3 = Vec3::ZERO;

fn text(year: u32, title: &'static str, text: &'static str) -> Find {
    Find { at: O, year, title, text }
}

/// The hidden place of a level; None for the range.
pub fn secret(l: &LevelDef) -> Option<Secret8> {
    let f = [m0, m1, m2, m3, m4, m5, m6, m7, m8, m9, m10, m11];
    f.get(l.mission_id as usize).map(|f| f(l))
}

/// Brick house of the Proving Ground: a closet with a target that has your face.
fn m0(l: &LevelDef) -> Secret8 {
    let f = text(1965, "YOUR OWN FACE", "A target with your face, drawn from life. Eleven holes, close together. The slip says: practice copy, two sold to A.V.");
    let ply = (M::Plywood, [0.72, 0.58, 0.40]);
    let n = Nook { r: [-17.85, -25.85, -15.4, -23.6], y: 0.0, h: 3.2, walls: &[S, E], door: (S, -17.3), roof: false, how: Swing { end: 1.0, out: true }, skin: Some(ply), panel: Some((M::Plywood, [0.76, 0.62, 0.44])), latch: Wall(-17.6, 1.45), word: "RING BELL", work: Work::Pull, lamp: WARM };
    let mut d = Dress::new(l, n, f);
    let p = d.s.latch;
    d.p(PropS::Sphere, p + v(0.0, 0.05, 0.03), v(0.2, 0.2, 0.2), O, BRASS, M::Steel);
    d.wire(&[p, p - Vec3::Y * 0.2], 0.025, RED);
    // Board with a painted man: the holes in it show light, because there is a lamp behind.
    d.on_panel(PropS::Box, [0.0, 0.05, 0.01], [1.0, 1.7, 0.02], PAPER, M::Plywood);
    d.on_panel(PropS::Box, [0.0, -0.25, 0.025], [0.62, 1.0, 0.015], INK, M::Plywood);
    d.on_panel(PropS::Sphere, [0.0, 0.5, 0.025], [0.3, 0.38, 0.03], INK, M::Plywood);
    let c = d.s.panel.solid.center + d.s.panel.out * 0.13;
    for (x, y) in [(0.02, 0.05), (-0.07, -0.03), (0.09, -0.06), (0.0, -0.12), (-0.04, 0.52)] {
        d.k.glow(PropS::Sphere, c + v(x, y, 0.0), Vec3::splat(0.045), O, WARM, 3.0, "secret hole");
        d.only_before();
    }
    d.clue(Light, c, "light through the bullet holes of a target on a solid wall");
    d.arc([0.90, 0.82, 0.66], "an arc worn into the floor before the target");
    // Inside: the same man, with a face.
    let b = v(-16.6, 1.65, -25.8);
    d.b(b, v(0.9, 1.2, 0.03), PAPER, M::Plywood);
    d.p(PropS::Sphere, b + v(0.0, 0.05, 0.03), v(0.46, 0.6, 0.04), O, [0.86, 0.66, 0.52], M::Plaster);
    d.p(PropS::Sphere, b + v(0.0, 0.31, 0.035), v(0.5, 0.24, 0.05), O, INK, M::Plaster);
    for x in [-0.1, 0.1] {
        d.b(b + v(x, 0.09, 0.055), v(0.09, 0.03, 0.02), INK, M::Plaster);
    }
    d.b(b + v(0.0, -0.12, 0.055), v(0.16, 0.025, 0.02), RED, M::Plaster);
    let t = d.s.find.at;
    d.b(t, v(0.3, 0.012, 0.22), PAPER, M::Fabric);
    d.done()
}

/// Werfen: Snowdrop's room in the Pension Edelweiss.
fn m1(l: &LevelDef) -> Secret8 {
    let f = text(1954, "SNOWDROP'S SUITCASE", "Packed, never fetched. A rail ticket to Basel, 9 January. Frame 13 is cut from the film. The receipt says: sold, to A.V.");
    let n = Nook { r: [25.3, 55.5, 27.7, 57.7], y: 0.0, h: 3.1, walls: &[N, W], door: (N, 25.95), roof: false, how: Swing { end: 1.0, out: true }, skin: None, panel: None, latch: Wall(25.53, 1.6), word: "PULL HOOK", work: Work::Pull, lamp: WARM };
    let mut d = Dress::new(l, n, f);
    let dark = [0.34, 0.20, 0.11];
    // Row of coat hooks: two carry coats, the third is polished and empty.
    let p = d.s.latch;
    d.b(p + v(0.0, 0.06, 0.03), v(0.34, 0.12, 0.03), dark, M::Wood);
    d.wire(&[p, p + v(0.0, 0.0, -0.12), p + v(0.0, 0.08, -0.15)], 0.035, BRASS);
    d.on_panel(PropS::Box, [0.0, 0.56, 0.02], [1.2, 0.12, 0.03], dark, M::Wood);
    for (x, col) in [(-0.3, [0.30, 0.36, 0.30]), (0.28, [0.44, 0.26, 0.20])] {
        d.on_panel(PropS::Capsule, [x, 0.0, 0.10], [0.62, 1.05, 0.24], col, M::Fabric);
        d.on_panel(PropS::Box, [x, 0.53, 0.08], [0.05, 0.05, 0.14], BRASS, M::Steel);
    }
    d.light_line(WARM, "lamplight under a row of coats");
    d.arc([0.34, 0.22, 0.13], "the coats have worn a quarter circle into the boards");
    // A candle on a stool: its flame leans away from the wall.
    let c = v(24.75, 0.0, 54.95);
    d.b(c + Vec3::Y * 0.42, v(0.36, 0.05, 0.36), [0.50, 0.34, 0.20], M::Wood);
    for (x, z) in [(-0.13, -0.13), (0.13, -0.13), (-0.13, 0.13), (0.13, 0.13)] {
        d.b(c + v(x, 0.2, z), v(0.04, 0.4, 0.04), [0.40, 0.26, 0.15], M::Wood);
    }
    d.p(PropS::Cylinder, c + Vec3::Y * 0.54, v(0.06, 0.2, 0.06), O, PAPER, M::Plaster);
    d.k.glow(PropS::Cone, c + Vec3::Y * 0.70, v(0.05, 0.14, 0.05), v(-Q, 0.55, 0.0), [1.0, 0.72, 0.30], 4.0, "draught flame");
    d.clue(Draught, c + Vec3::Y * 0.7, "a candle flame leans, though door and windows are shut");
    // Her room.
    let t = d.s.find.at;
    d.b(t + v(0.0, 0.07, 0.06), v(0.62, 0.16, 0.36), [0.55, 0.32, 0.18], M::Wood);
    d.b(t + v(0.0, 0.155, 0.06), v(0.55, 0.02, 0.30), [0.80, 0.72, 0.60], M::Fabric);
    d.b(t + v(-0.12, 0.17, 0.02), v(0.18, 0.012, 0.10), PAPER, M::Fabric);
    d.p(PropS::Cylinder, t + v(0.16, 0.18, 0.04), v(0.09, 0.05, 0.09), O, IRON, M::Steel);
    // Map with her way over the pass.
    d.b(v(27.68, 1.5, 56.4), v(0.03, 0.5, 0.7), PAPER, M::Fabric);
    d.b(v(27.66, 1.5, 56.4), v(0.03, 0.03, 0.5), RED, M::Fabric);
    d.done()
}

/// Cap Ferrat: the cat's store behind the pump house. Its door is held by a magnet on the lamp's own wire.
fn m2(l: &LevelDef) -> Secret8 {
    let f = text(1959, "THE CAT'S TAKE", "Nine jewel boxes, all empty. The cat kept a list: which guest, which night, which stone. One buyer for all nine: A.V.");
    let n = Nook { r: [30.5, 5.4, 32.7, 7.7], y: 1.5, h: 3.1, walls: &[N, W], door: (W, 6.1), roof: false, how: Swing { end: 1.0, out: false }, skin: None, panel: None, latch: Wall(5.62, 1.3), word: "LIGHTS OFF", work: Work::Flip, lamp: WARM };
    let mut d = Dress::new(l, n, f);
    let p = d.s.latch;
    d.b(p + v(0.02, 0.0, 0.0), v(0.05, 0.22, 0.15), PAPER, M::Plaster);
    d.b(p + v(-0.02, 0.03, 0.0), v(0.04, 0.07, 0.04), INK, M::Rubber);
    // The wire: up, then along, then INTO the wall above the panel. The lamp hangs on it too.
    let lamp = v(27.4, 3.75, 6.0);
    // Red cloth cable as thick as a thumb: from the lamp over the ceiling to the switch, and a branch INTO the blank wall.
    let x = p.x - 0.03;
    d.cable(&[lamp + Vec3::Y * 0.78, v(x, 4.53, 6.0), v(x, 4.53, p.z), v(x, p.y + 0.1, p.z)], 0.08, RED);
    d.cable(&[v(x, 4.0, p.z), v(x, 4.0, 6.8), v(p.x + 0.12, 4.0, 6.8)], 0.08, RED);
    d.p(PropS::Cylinder, v(p.x + 0.04, 4.0, 6.8), v(0.30, 0.04, 0.30), v(0.0, 0.0, Q), INK, M::Rubber);
    d.clue(Wire, v(x - 0.05, 4.0, 6.5), "the cable of lamp and switch goes on into a blank wall");
    d.k.rod(lamp + Vec3::Y * 0.1, lamp + Vec3::Y * 0.85, 0.03, INK, M::Rubber, "secret cord");
    d.k.glow(PropS::Sphere, lamp, Vec3::splat(0.2), O, WARM, 4.0, "secret bulb");
    d.only_before();
    d.p(PropS::Sphere, lamp, Vec3::splat(0.19), O, [0.60, 0.58, 0.52], M::Glass);
    d.s.lamp_before = Some(Glow { pos: lamp - Vec3::Y * 0.15, color: WARM, lumens: 50_000.0, range: 7.0 });
    d.clue(Odd, lamp, "a lamp burns in a pump house nobody uses");
    let wet = [0.20, 0.28, 0.34];
    d.prints(v(25.7, 1.5, 4.0), v(28.0, 1.5, 6.8), wet);
    d.prints(v(28.0, 1.5, 6.8), v(30.25, 1.5, 6.8), wet);
    d.clue(Habit, v(30.1, 1.52, 6.8), "wet feet came from the pool and went into the wall");
    let t = d.s.find.at;
    for i in 0..9 {
        let (x, z) = ((i % 3) as f32 * 0.17 - 0.12, (i / 3) as f32 * 0.24 - 0.24);
        d.b(t + v(x, 0.03, z), v(0.12, 0.07, 0.16), [[0.42, 0.08, 0.14], [0.10, 0.20, 0.38], [0.12, 0.30, 0.22]][i % 3], M::Fabric);
    }
    d.b(t + v(-0.02, 0.01, 0.48), v(0.2, 0.012, 0.28), PAPER, M::Fabric);
    // Rope and mask on the wall.
    d.p(PropS::Torus, v(31.6, 3.1, 7.62), v(0.5, 0.5, 0.5), v(0.0, Q, 0.0), [0.80, 0.72, 0.52], M::Fabric);
    d.b(v(32.2, 3.15, 7.66), v(0.3, 0.1, 0.03), INK, M::Fabric);
    d.done()
}

/// Kingfisher Cay: the flooded listening post behind the seaplane.
fn m3(l: &LevelDef) -> Secret8 {
    let f = text(1963, "BEAM LOG, BOOK TWO", "Eleven rockets lost, each with its minute. The twelfth line is dated next month. Somebody was paid to know. Paid by A.V.");
    let n = Nook { r: [30.4, -74.8, 33.4, -72.0], y: 0.0, h: 3.0, walls: &[S, E], door: (E, -74.4), roof: true, how: Lift, skin: Some((M::SheetMetal, [0.56, 0.62, 0.56])), panel: Some((M::Steel, [0.46, 0.54, 0.52])), latch: Wall(-72.45, 1.2), word: "TURN WHEEL", work: Work::Crank, lamp: COLD };
    let mut d = Dress::new(l, n, f);
    // Over the wheel: a pipe runs down under it.
    d.mark_y = 0.50;
    let p = d.s.latch + v(0.08, 0.0, 0.0);
    d.p(PropS::Torus, p, v(0.5, 0.5, 0.5), v(Q, Q, 0.0), RED, M::Steel);
    d.wire(&[p + v(0.0, 0.0, -0.2), p + v(0.0, 0.0, 0.2)], 0.035, RED);
    d.wire(&[p + v(0.0, -0.2, 0.0), p + v(0.0, 0.2, 0.0)], 0.035, RED);
    d.wire(&[p - v(0.12, 0.0, 0.0), p], 0.07, IRON);
    for y in [-0.7, 0.0, 0.7] {
        d.on_panel(PropS::Box, [0.0, y, 0.02], [1.3, 0.09, 0.04], IRON, M::Steel);
    }
    for x in [-0.62, 0.62] {
        d.on_panel(PropS::Box, [x, 0.0, 0.015], [0.07, 2.1, 0.03], IRON, M::Steel);
    }
    let q = d.foot();
    d.words("DRY STORE", q + v(0.03, 2.58, 0.1), Vec3::X, 0.24, INK, [0.96, 0.80, 0.20]);
    d.clue(Odd, q + v(0.06, 2.58, 0.1), "it is called a dry store and has a flood wheel");
    // The dry store leaks.
    let wet = [0.30, 0.50, 0.58];
    d.wet(q + v(0.02, 0.0, -0.55), q + v(0.8, 0.0, 0.55), wet);
    d.wet(q + v(0.7, 0.002, -0.2), q + v(1.7, 0.002, 0.2), wet);
    d.wet(q + v(1.35, 0.004, 0.0), q + v(1.65, 0.004, 3.4), wet);
    d.p(PropS::Cylinder, q + v(1.5, 0.01, 3.7), v(0.7, 0.02, 0.7), O, IRON, M::Steel);
    d.clue(Water, q + v(0.9, 0.03, 0.0), "water runs out from under the dry store");
    // A pipe from the wheel to the drain says what the wheel is for.
    d.wire(&[p + v(-0.05, -0.25, 0.0), p + v(-0.05, -1.12, 0.0), v(p.x + 1.25, 0.08, q.z + 3.6)], 0.07, IRON);
    let t = d.s.find.at;
    d.b(t + v(0.0, 0.02, 0.0), v(0.30, 0.05, 0.42), [0.20, 0.30, 0.42], M::Fabric);
    d.b(t + v(0.0, 0.05, 0.0), v(0.26, 0.012, 0.36), PAPER, M::Fabric);
    let r = d.s.room.min;
    d.b(r + v(0.25, 1.35, 1.4), v(0.45, 0.4, 1.3), [0.34, 0.38, 0.34], M::SheetMetal);
    for z in [1.0, 1.4, 1.8] {
        d.p(PropS::Cylinder, r + v(0.48, 1.37, z), v(0.2, 0.03, 0.2), v(0.0, 0.0, Q), PAPER, M::Glass);
    }
    d.done()
}

/// Port Hercule: the harbour master's other log, upstairs.
fn m4(l: &LevelDef) -> Secret8 {
    let f = text(1968, "THE SECOND LOG", "Log one: CALYPSO NERA never left her berth. Log two: she sailed nine nights in May. Fuel and silence paid by A. Voss.");
    let n = Nook { r: [-50.55, -19.7, -46.3, -17.3], y: 4.9, h: 3.1, walls: &[S, W], door: (S, -47.95), roof: false, how: Slide(-1.0), skin: Some((M::Wood, [0.46, 0.22, 0.13])), panel: Some((M::Wood, [0.48, 0.23, 0.14])), latch: Wall(-48.4, 1.55), word: "TURN CLOCK", work: Work::Crank, lamp: WARM };
    let mut d = Dress::new(l, n, f);
    let p = d.s.latch;
    // The dial is lit like a ship's clock, and a brass lamp hangs over it: from the light on the floor the eye goes up to it.
    d.mark_y = -0.55;
    d.p(PropS::Cylinder, p, v(0.62, 0.08, 0.62), v(0.0, Q, 0.0), BRASS, M::Steel);
    d.k.glow(PropS::Cylinder, p + v(0.0, 0.0, 0.02), v(0.52, 0.08, 0.52), v(0.0, Q, 0.0), [1.0, 0.88, 0.62], 1.2, "secret dial");
    d.p(PropS::Box, p + v(0.07, 0.055, 0.07), v(0.035, 0.21, 0.012), v(0.0, 0.0, -0.9), INK, M::Steel);
    d.p(PropS::Box, p + v(-0.045, 0.045, 0.07), v(0.04, 0.15, 0.012), v(0.0, 0.0, 0.8), RED, M::Steel);
    for i in 0..12 {
        let (y, x) = (i as f32 * PI / 6.0).sin_cos();
        d.b(p + v(x * 0.215, y * 0.215, 0.066), v(0.026, 0.026, 0.012), INK, M::Steel);
    }
    d.words("TIDES", p + v(0.0, 0.50, -0.02), Vec3::Z, 0.17, PAPER, INK);
    let lamp = p + v(0.0, 0.80, 0.30);
    d.wire(&[p + v(0.0, 0.86, -0.03), lamp + v(0.0, 0.06, 0.0)], 0.035, BRASS);
    d.p(PropS::Cylinder, lamp + v(0.0, 0.03, 0.0), v(0.11, 0.34, 0.11), v(0.0, 0.0, Q), BRASS, M::Steel);
    d.s.lamp_before = Some(Glow { pos: lamp - v(0.0, 0.10, -0.15), color: WARM, lumens: 2_500.0, range: 2.4 });
    d.clue(Odd, p, "a tide clock, in a harbour that has no tide to speak of");
    // Wainscot in fields; one field of the panel is worn pale by hands.
    let field = [0.60, 0.32, 0.19];
    for x in [-0.45, 0.0, 0.45] {
        d.on_panel(PropS::Box, [x, 0.0, 0.01], [0.36, 1.7, 0.02], field, M::Wood);
    }
    d.on_panel(PropS::Sphere, [-0.45, 0.1, 0.02], [0.2, 0.3, 0.02], [0.84, 0.62, 0.44], M::Wood);
    for x in [-50.4, -49.9, -49.4, -48.9] {
        d.b(v(x, 6.0, -17.09), v(0.36, 1.7, 0.02), field, M::Wood);
    }
    d.groove([0.97, 0.93, 0.82], "a pale groove in the floor runs on past the edge of the last field");
    d.light_line(WARM, "a line of light under the wainscot");
    let t = d.s.find.at;
    for (i, c) in [[0.12, 0.24, 0.40], [0.44, 0.10, 0.12]].into_iter().enumerate() {
        let q = t + v(i as f32 * 0.42 - 0.21, 0.02, 0.0);
        d.b(q, v(0.34, 0.05, 0.26), c, M::Fabric);
        d.b(q + Vec3::Y * 0.03, v(0.30, 0.012, 0.22), PAPER, M::Fabric);
    }
    // Shelf of older years.
    d.b(v(-50.4, 6.2, -18.5), v(0.3, 0.04, 1.7), [0.36, 0.18, 0.10], M::Wood);
    for i in 0..11 {
        d.b(v(-50.42, 6.38, -19.2 + i as f32 * 0.14), v(0.22, 0.32, 0.10), [[0.12, 0.24, 0.40], [0.36, 0.14, 0.12], [0.18, 0.30, 0.22]][i % 3], M::Fabric);
    }
    d.done()
}

/// East Berlin: lever 7 upstairs opens the lamp hut below.
fn m5(l: &LevelDef) -> Secret8 {
    let f = text(1972, "DEAD DROP 7", "Western coffee, a child's drawing, forty names. The courier stopped coming in 1969. Somebody still dusts it. Bill to A.V.");
    let n = Nook { r: [47.0, -6.1, 49.4, -3.9], y: 0.0, h: 2.5, walls: &[N, S, E], door: (E, -5.7), roof: true, how: Swing { end: 1.0, out: true }, skin: Some((M::Brick, [0.46, 0.30, 0.24])), panel: Some((M::Steel, [0.34, 0.40, 0.40])), latch: At(v(46.15, 4.62, -8.72), Vec3::Z), word: "PULL LEVER 7", work: Work::Pull, lamp: WARM };
    let mut d = Dress::new(l, n, f);
    // Seven levers in the frame: six rusty with a red cap, the seventh polished.
    for i in 0..7 {
        let (x, seven) = (43.35 + i as f32 * 0.4667, i == 6);
        let (foot, top) = (v(x, 4.15, -8.86), v(x, 4.66, if seven { -8.72 } else { -8.98 }));
        d.wire(&[foot, top], 0.045, if seven { [0.92, 0.92, 0.88] } else { [0.42, 0.24, 0.16] });
        d.p(PropS::Sphere, top, Vec3::splat(0.085), O, if seven { BRASS } else { RED }, M::Rubber);
        if seven {
            break;
        }
        d.b(v(x, 4.0, -8.785), v(0.16, 0.13, 0.02), PAPER, M::Plaster);
        for k in 0..=i {
            d.b(v(x - 0.055 + k as f32 * 0.018, 4.0, -8.77), v(0.008, 0.08, 0.012), INK, M::Plaster);
        }
    }
    d.clue(Odd, v(46.0, 4.3, -8.74), "seven levers, six of them rusty: the seventh is polished by use");
    // The same black 7 on white enamel three times: under the polished lever, on the wall beside it, on the mast of the hut.
    d.mark_y = -1.17;
    let seven = v(46.15, 3.96, -8.78);
    d.k.prop(PropS::Box, seven, v(0.38, 0.46, 0.03), O, PAPER, M::Plaster, "secret plate");
    d.figure("7", seven, Vec3::Z, 0.34, INK);
    let behind = v(46.12, 5.10, -9.67);
    d.k.prop(PropS::Box, behind, v(0.72, 0.84, 0.04), O, PAPER, M::Plaster, "secret plate");
    d.figure("7", behind, Vec3::Z, 0.62, INK);
    // Its wire goes from the foot of the lever out of the window, over to the mast and down to the door. The six others go to the rails.
    let mast = v(48.6, 4.35, -6.42);
    let pale = [0.96, 0.94, 0.86];
    d.cable(&[v(46.15, 4.24, -8.76), v(46.62, 4.24, -8.72), v(46.62, 4.36, -8.2), mast - v(0.0, 0.0, 0.08), v(48.6, 2.42, -6.42), v(49.66, 2.42, -6.42), v(49.66, 2.42, -5.62), v(49.66, 1.9, -5.62)], 0.07, pale);
    d.p(PropS::Cylinder, v(46.85, 4.36, -7.99), v(0.18, 0.05, 0.18), v(0.0, 0.0, Q), IRON, M::Steel);
    d.clue(Wire, v(47.8, 4.40, -7.1), "the wire of lever 7 leaves the rails and ends at a hut");
    d.wire(&[v(48.6, 0.0, -6.5), v(48.6, 5.45, -6.5)], 0.09, IRON);
    // Two boards on the mast: one to the window by the lever, one to the yard.
    for o in [-Vec3::X, -Vec3::Z] {
        let c = v(48.6, 5.02, -6.5) + o * 0.09;
        d.k.prop(PropS::Box, c, v(0.72, 0.84, 0.04), v(o.x.atan2(o.z), 0.0, 0.0), PAPER, M::Plaster, "secret plate");
        d.figure("7", c, o, 0.62, INK);
    }
    d.figure("7", v(47.75, 1.35, -6.3), -Vec3::Z, 1.2, PAPER);
    // Door without a handle.
    for y in [-0.75, 0.75] {
        d.on_panel(PropS::Box, [0.0, y, 0.015], [1.3, 0.1, 0.03], IRON, M::Steel);
    }
    d.figure("7", d.s.panel.solid.center + Vec3::X * 0.08, Vec3::X, 1.1, PAPER);
    for mut x in d.k.l.props.split_off(d.k.l.props.len() - 2) {
        x.center -= d.s.panel.solid.center;
        d.s.panel.look.push(x);
    }
    let q = d.foot();
    d.words("LAMPEN", q + v(0.03, 2.35, 0.0), Vec3::X, 0.13, INK, PAPER);
    d.light_line(WARM, "lamplight under a steel door that has no handle");
    d.arc([0.66, 0.60, 0.50], "the door has swept the gravel");
    // The lamp on an arm of the mast lights boards, wire and wall; when the lever is pulled it goes green. Seen from the window by the lever.
    let sig = v(48.6, 3.45, -7.30);
    d.wire(&[v(48.6, 3.66, -6.5), sig + Vec3::Y * 0.21], 0.05, IRON);
    d.p(PropS::Cone, sig + Vec3::Y * 0.16, v(0.42, 0.14, 0.42), O, IRON, M::Steel);
    d.k.glow(PropS::Sphere, sig, Vec3::splat(0.2), O, WARM, 3.0, "secret signal");
    d.only_before();
    d.k.glow(PropS::Sphere, sig, Vec3::splat(0.22), O, [0.35, 1.0, 0.55], 4.0, "secret signal");
    d.only_after();
    d.s.lamp_before = Some(Glow { pos: sig - Vec3::Z * 0.15, color: WARM, lumens: 20_000.0, range: 7.0 });
    let t = d.s.find.at;
    d.p(PropS::Cylinder, t + v(0.0, 0.08, -0.3), v(0.16, 0.22, 0.16), O, RED, M::SheetMetal);
    d.b(t + v(0.02, 0.0, 0.05), v(0.24, 0.012, 0.32), PAPER, M::Fabric);
    d.b(t + v(0.02, 0.01, 0.4), v(0.2, 0.012, 0.26), [0.86, 0.88, 0.70], M::Fabric);
    // The child's drawing on the wall: a house, a sun.
    let b = v(48.2, 1.5, -6.08);
    d.b(b, v(0.6, 0.45, 0.02), PAPER, M::Fabric);
    d.b(b + v(-0.08, -0.08, 0.015), v(0.2, 0.16, 0.012), RED, M::Fabric);
    d.p(PropS::Sphere, b + v(0.18, 0.12, 0.015), v(0.1, 0.1, 0.015), O, [0.98, 0.80, 0.16], M::Fabric);
    d.done()
}

/// La Joliette: the press behind the ventilator of warehouse 12.
fn m6(l: &LevelDef) -> Secret8 {
    let f = text(1977, "PROOF SHEET", "The plates are perfect. The numbers run on past the issue: somebody ordered a second set. Order form: Voss Maritime.");
    let n = Nook { r: [-74.7, -49.7, -70.3, -45.3], y: 0.0, h: 3.2, walls: &[S, E], door: (E, -48.6), roof: true, how: Fall, skin: None, panel: Some((M::SheetMetal, [0.50, 0.53, 0.52])), latch: Wall(-46.75, 1.35), word: "PULL GRILLE", work: Work::Pull, lamp: COLD };
    let mut d = Dress::new(l, n, f);
    let p = d.s.latch;
    d.b(p, v(0.05, 0.26, 0.12), IRON, M::Steel);
    d.wire(&[p + v(0.06, -0.09, 0.0), p + v(0.06, 0.12, 0.0)], 0.045, RED);
    d.wire(&[p + v(0.02, 0.0, 0.0), v(p.x + 0.02, p.y, -47.2)], 0.03, IRON);
    for i in 0..11 {
        d.on_panel(PropS::Box, [0.0, -0.95 + i as f32 * 0.19, 0.02], [1.22, 0.10, 0.04], if i % 2 == 0 { [0.62, 0.66, 0.64] } else { [0.30, 0.33, 0.33] }, M::SheetMetal);
    }
    // Paper strips on the slats: they blow OUT, into a warehouse with no fan.
    let c = d.s.panel.solid.center + d.s.panel.out * 0.14;
    for i in 0..5 {
        let q = c + v(0.10, 0.55 - (i % 2) as f32 * 0.35, -0.5 + i as f32 * 0.25);
        d.k.prop(PropS::Box, q, v(0.012, 0.34, 0.05), v(0.0, 0.0, 0.7), [[0.90, 0.24, 0.18], PAPER][i % 2], M::Fabric, "draught strip");
        d.only_before();
    }
    d.clue(Draught, c + v(0.1, 0.4, 0.0), "paper strips blow outwards from a ventilator in a dead warehouse");
    // Ink: wet soles, and spoiled sheets that slid under.
    let (a, b) = (d.floor(0.1, 0.3), d.floor(0.6, 4.6));
    d.prints(a, b, [0.10, 0.22, 0.36]);
    for (a, o, yaw) in [(-0.6, 0.7, 0.3), (0.5, 0.5, -0.5), (-0.2, 1.5, 0.9), (0.9, 1.9, 0.1)] {
        let q = d.floor(a, o) + Vec3::Y * 0.02;
        d.p(PropS::Box, q, v(0.42, 0.008, 0.28), v(yaw, 0.0, 0.0), [0.88, 0.92, 0.82], M::Fabric);
        d.p(PropS::Box, q + Vec3::Y * 0.006, v(0.34, 0.006, 0.18), v(yaw, 0.0, 0.0), [0.26, 0.46, 0.40], M::Fabric);
    }
    let q = d.floor(-0.2, 1.5) + Vec3::Y * 0.04;
    d.clue(Habit, q, "blue shoe prints and spoiled bond sheets on the floor of an empty warehouse");
    // The press: bed, three cylinders, flywheel.
    let r = d.s.room.min;
    d.k.cbx(r + v(1.0, 0.0, 3.3), r + v(3.6, 0.9, 4.3), M::Steel, [0.16, 0.28, 0.26], "secret press");
    for (x, y) in [(1.7, 1.15), (2.5, 1.22), (2.1, 1.55)] {
        d.p(PropS::Cylinder, r + v(x, y, 3.8), v(0.44, 0.9, 0.44), v(0.0, Q, 0.0), if y > 1.5 { [0.62, 0.66, 0.66] } else { INK }, M::Steel);
    }
    d.p(PropS::Torus, r + v(3.2, 1.2, 3.22), v(1.0, 1.0, 1.0), v(0.0, Q, 0.0), RED, M::Steel);
    let t = d.s.find.at;
    d.b(t, v(0.36, 0.012, 0.5), [0.88, 0.92, 0.82], M::Fabric);
    for z in [-0.14, 0.02, 0.18] {
        d.b(t + v(0.0, 0.012, z), v(0.28, 0.01, 0.1), [0.26, 0.46, 0.40], M::Fabric);
    }
    d.done()
}

/// Costa Sombra: where the two lost patrols went.
fn m7(l: &LevelDef) -> Secret8 {
    let f = text(1985, "LOST PATROL'S KIT", "Eight packs, dry, in a row. Rifles cleaned, rations left behind. Nobody took these men. Somebody hired them: Voss Hydro.");
    let n = Nook { r: [-51.5, -69.7, -48.5, -67.3], y: 0.0, h: 3.1, walls: &[S, W, E], door: (S, -51.2), roof: false, how: Lift, skin: Some((M::Wood, [0.60, 0.50, 0.28])), panel: Some((M::Fabric, [0.36, 0.40, 0.24])), latch: Wall(-49.1, 1.45), word: "PULL ROPE", work: Work::Pull, lamp: WARM };
    let mut d = Dress::new(l, n, f);
    let p = d.s.latch + v(0.0, 0.0, 0.04);
    let hemp = [0.82, 0.74, 0.52];
    d.wire(&[p + v(0.0, 1.3, 0.0), p - v(0.0, 0.15, 0.0)], 0.04, hemp);
    d.p(PropS::Sphere, p - v(0.0, 0.15, 0.0), Vec3::splat(0.11), O, hemp, M::Fabric);
    for (i, x) in [-51.6, -51.35, -49.65, -49.4, -48.75, -48.5].into_iter().enumerate() {
        d.p(PropS::Cylinder, v(x, 1.5, -67.08), v(0.09, 3.0, 0.09), O, if i % 2 == 0 { [0.70, 0.60, 0.32] } else { [0.62, 0.52, 0.28] }, M::Wood);
    }
    for (x, y, c) in [(-0.35, 0.3, [0.24, 0.30, 0.16]), (0.25, -0.2, [0.50, 0.50, 0.30]), (0.1, 0.7, [0.24, 0.30, 0.16]), (-0.2, -0.7, [0.50, 0.50, 0.30])] {
        d.on_panel(PropS::Sphere, [x, y, 0.01], [0.6, 0.34, 0.03], c, M::Fabric);
    }
    // One corner of the hem hangs folded up: behind it is dark, and the toe of a boot.
    let (q, low) = (d.foot(), -d.s.panel.solid.size.y * 0.5);
    d.on_panel(PropS::Wedge, [-0.27, low + 0.43, 0.012], [0.86, 0.86, 0.03], INK, M::Fabric);
    d.on_panel(PropS::Wedge, [-0.25, low + 0.47, 0.045], [0.80, 0.78, 0.03], [0.80, 0.76, 0.52], M::Fabric);
    d.s.panel.look.last_mut().unwrap().rot = v(0.0, 0.0, PI);
    let tan = [0.74, 0.42, 0.20];
    // One boot stands, of the other only the toe comes out.
    d.b(q + v(-0.55, 0.23, 0.04), v(0.15, 0.36, 0.05), tan, M::Rubber);
    for x in [-0.55, -0.30] {
        d.p(PropS::Sphere, q + v(x, 0.075, 0.14), v(0.16, 0.15, 0.36), O, tan, M::Rubber);
        d.b(q + v(x, 0.015, 0.14), v(0.15, 0.03, 0.34), INK, M::Rubber);
    }
    d.clue(Odd, q + v(-0.5, 0.2, 0.12), "a corner of the cloth is folded up: a dark gap and a boot");
    // The rest of the hem moves in the wind of a gap in the roof behind it.
    for i in 0..3 {
        d.k.prop(PropS::Box, q + v(0.15 + i as f32 * 0.21, 0.16, 0.05), v(0.20, 0.32, 0.02), O, [0.44, 0.48, 0.28], M::Fabric, "draught hem");
        d.only_before();
    }
    d.clue(Draught, q + v(0.36, 0.2, 0.08), "the hem of a cloth on a wall moves in still air");
    let mud = [0.20, 0.12, 0.07];
    d.prints(v(-41.0, 0.0, -63.9), v(-50.6, 0.0, -65.2), mud);
    d.prints(v(-50.6, 0.0, -65.2), v(-50.95, 0.0, -66.85), mud);
    d.clue(Habit, v(-50.9, 0.03, -66.6), "muddy boots go up to the cloth and none come back");
    let r = d.s.room.min;
    for i in 0..4 {
        for (row, y) in [(0, 0.34f32), (1, 1.5)] {
            let c = if (i + row) % 2 == 0 { [0.34, 0.38, 0.22] } else { [0.44, 0.42, 0.26] };
            d.p(PropS::Capsule, r + v(0.26, y, 0.6 + i as f32 * 0.42), v(0.6, 0.62, 0.6), O, c, M::Fabric);
        }
    }
    let t = d.s.find.at;
    d.b(t + v(0.0, 0.1, -0.02), v(0.44, 0.24, 0.22), [0.30, 0.34, 0.22], M::SheetMetal);
    d.wire(&[t + v(0.18, 0.2, -0.02), t + v(0.24, 0.85, -0.05)], 0.02, INK);
    d.b(t + v(-0.42, 0.0, 0.05), v(0.24, 0.012, 0.3), PAPER, M::Fabric);
    d.done()
}

/// Halcyon Tower: the tape room behind the plant room, shut by a mirror.
fn m8(l: &LevelDef) -> Secret8 {
    let f = text(1988, "TAPE ROOM", "Every call in the tower since June. That is how Kessel knew the vault by heart. The rent is paid by a tenant: Voss Pacific.");
    let n = Nook { r: [16.0, -14.4, 18.6, -12.0], y: 18.0, h: 2.6, walls: &[N, S, E], door: (S, 16.6), roof: true, how: Swing { end: -1.0, out: true }, skin: Some((M::SheetMetal, [0.58, 0.62, 0.66])), panel: Some((M::Steel, [0.62, 0.76, 0.84])), latch: Wall(18.4, 1.4), word: "PULL FUSE", work: Work::Pull, lamp: COLD };
    let mut d = Dress::new(l, n, f);
    let p = d.s.latch;
    d.b(p, v(0.26, 0.34, 0.08), [0.44, 0.50, 0.50], M::Steel);
    d.b(p + v(0.0, 0.1, 0.045), v(0.18, 0.05, 0.012), [0.98, 0.80, 0.12], M::Plaster);
    d.b(p + v(0.0, -0.03, 0.06), v(0.16, 0.05, 0.05), RED, M::Rubber);
    // Mirror glass: two slanted lights.
    let shine = [0.92, 0.97, 1.0];
    d.on_panel(PropS::Box, [-0.25, 0.35, 0.008], [0.08, 1.0, 0.012], shine, M::Glass);
    d.on_panel(PropS::Box, [-0.08, 0.25, 0.008], [0.03, 0.8, 0.012], shine, M::Glass);
    let q = d.foot();
    d.words("COOLING 4", q + v(0.0, 2.4, 0.03), Vec3::Z, 0.13, INK, PAPER);
    // It cools nothing: one yellow telephone cable, thick as an arm, comes over the parapet, crosses the roof and ends in the fuse box.
    d.mark_y = 0.50;
    let (a, b) = (v(14.6, 18.07, -6.3), v(p.x, 18.07, -8.9));
    let way = [v(14.6, 18.96, -5.02), v(14.6, 18.96, -5.32), v(14.6, 18.07, -5.32), a, b, v(p.x, 18.07, -11.72), v(p.x, p.y - 0.12, -11.72)];
    // It lies on a black rubber mat, so it stands out from the roof by night and by day.
    for (i, on) in [Vec3::Y, -Vec3::Z, Vec3::Y, Vec3::Y, Vec3::Y, Vec3::Z].into_iter().enumerate() {
        d.k.span(PropS::Box, way[i] - on * 0.06, way[i + 1] - on * 0.06, 0.34, 0.02, INK, M::Rubber, "secret mat");
    }
    let from = d.k.l.props.len();
    d.cable(&way, 0.12, [1.0, 0.80, 0.10]);
    // Paint that keeps its own colour in the blue of the roof.
    d.k.l.props[from..].iter_mut().for_each(|x| x.emissive = 1.0);
    d.clue(Wire, a.lerp(b, 0.6) + Vec3::Y * 0.07, "a telephone cable runs across the roof into the fuse box of a cooling unit");
    d.light_line(COLD, "light under a machine that makes no sound");
    d.arc([1.0, 1.0, 0.98], "the roof felt is scraped in a quarter circle");
    let r = d.s.room.min;
    for i in 0..3 {
        let c = r + v(0.22, 0.95, 0.75 + i as f32 * 0.64);
        d.b(c, v(0.42, 1.9, 0.6), [0.24, 0.26, 0.30], M::SheetMetal);
        for y in [0.55, -0.05] {
            d.p(PropS::Cylinder, c + v(0.22, y, 0.0), v(0.36, 0.03, 0.36), v(0.0, 0.0, Q), PAPER, M::Glass);
            d.p(PropS::Cylinder, c + v(0.235, y, 0.0), v(0.12, 0.03, 0.12), v(0.0, 0.0, Q), INK, M::Glass);
        }
        d.k.glow(PropS::Box, c + v(0.22, -0.42, 0.1), v(0.02, 0.05, 0.05), O, [1.0, 0.25, 0.15], 3.0, "secret led");
    }
    let t = d.s.find.at;
    d.p(PropS::Cylinder, t + v(0.0, 0.0, 0.05), v(0.28, 0.03, 0.28), O, [0.36, 0.20, 0.14], M::Glass);
    d.b(t + v(0.3, 0.0, 0.05), v(0.24, 0.012, 0.3), PAPER, M::Fabric);
    d.done()
}

/// Golden Harbour: the counting room behind the red screen.
fn m9(l: &LevelDef) -> Secret8 {
    let f = text(1997, "THE BRUSH LEDGER", "The disk is a copy. This is the book: brush, ink, forty years. Last line, 30 June: all accounts closed, paid to A. Voss.");
    let n = Nook { r: [-3.4, -49.6, 0.8, -46.8], y: 5.0, h: 3.0, walls: &[S, W, E], door: (S, -1.9), roof: true, how: Slide(-1.0), skin: Some((M::Wood, [0.50, 0.12, 0.10])), panel: Some((M::Wood, [0.54, 0.13, 0.11])), latch: Wall(0.2, 1.6), word: "PULL LANTERN", work: Work::Pull, lamp: WARM };
    let mut d = Dress::new(l, n, f);
    let p = d.s.latch + v(0.0, 0.0, 0.12);
    d.k.glow(PropS::Sphere, p + v(0.0, 0.2, 0.0), v(0.3, 0.26, 0.3), O, [1.0, 0.30, 0.16], 2.4, "secret lantern");
    d.wire(&[p + v(0.0, 0.33, 0.0), p + v(0.0, 0.7, -0.1)], 0.02, INK);
    d.wire(&[p + v(0.0, 0.07, 0.0), p - v(0.0, 0.14, 0.0)], 0.03, BRASS);
    for x in [-0.4, 0.0, 0.4] {
        d.on_panel(PropS::Box, [x, 0.0, 0.01], [0.05, 2.0, 0.02], BRASS, M::Wood);
    }
    d.on_panel(PropS::Torus, [0.0, 0.2, 0.012], [0.6, 0.6, 0.2], BRASS, M::Wood);
    d.groove([0.92, 0.86, 0.70], "the floor is grooved behind a screen that never moves");
    d.light_line(WARM, "light under the lacquer");
    // Shoes: three pairs, taken off before a wall.
    for i in 0..3 {
        for s in [-0.07, 0.07] {
            let q = d.floor(0.95 + i as f32 * 0.36 + s, 0.35) + Vec3::Y * 0.04;
            d.p(PropS::Capsule, q, v(0.2, 0.28, 0.16), v(0.0, Q, 0.0), [INK, [0.36, 0.20, 0.12], [0.14, 0.18, 0.30]][i], M::Rubber);
        }
    }
    let q = d.floor(1.3, 0.35) + Vec3::Y * 0.1;
    d.clue(Habit, q, "three pairs of shoes, left before a wall");
    let t = d.s.find.at;
    d.b(t + v(0.0, 0.03, 0.02), v(0.34, 0.07, 0.42), [0.14, 0.22, 0.40], M::Fabric);
    d.b(t + v(0.0, 0.07, 0.02), v(0.3, 0.012, 0.36), PAPER, M::Fabric);
    for i in 0..3 {
        d.b(t + v(-0.09 + i as f32 * 0.09, 0.08, 0.02), v(0.02, 0.008, 0.28), INK, M::Fabric);
    }
    let r = d.s.room.min;
    for i in 0..5 {
        d.b(r + v(0.3, 0.07 + i as f32 * 0.13, 1.2), v(0.5, 0.12, 0.8), if i % 2 == 0 { [0.62, 0.74, 0.60] } else { [0.80, 0.62, 0.58] }, M::Fabric);
    }
    d.done()
}

/// Tangier: the forger's garden room in the walled court.
fn m10(l: &LevelDef) -> Secret8 {
    let f = text(2010, "NINE PASSPORTS", "One man at nine ages, nine names, nine countries. The forger kept a set for himself. First name in the first one: Alaric.");
    let n = Nook { r: [-39.3, -19.7, -36.5, -17.0], y: 0.0, h: 2.7, walls: &[N, S, W], door: (W, -19.45), roof: true, how: Swing { end: -1.0, out: true }, skin: Some((M::Plaster, [0.93, 0.90, 0.84])), panel: Some((M::Plaster, [0.91, 0.88, 0.81])), latch: Wall(-17.35, 0.95), word: "TURN TAP", work: Work::Crank, lamp: WARM };
    let mut d = Dress::new(l, n, f);
    let p = d.s.latch;
    d.wire(&[p + v(0.03, 0.0, 0.0), p + v(-0.14, 0.0, 0.0), p + v(-0.16, -0.08, 0.0)], 0.05, BRASS);
    d.wire(&[p + v(-0.07, 0.06, -0.09), p + v(-0.07, 0.06, 0.09)], 0.035, BRASS);
    // Tiles: a band of blue across wall and panel. One joint is open.
    let blue = [[0.12, 0.34, 0.62], [0.20, 0.56, 0.58]];
    for i in 0..5 {
        d.on_panel(PropS::Box, [-0.54 + i as f32 * 0.27, 0.2, 0.008], [0.24, 0.24, 0.012], blue[i % 2], M::Plaster);
    }
    for i in 0..4 {
        d.b(v(-39.505, 1.3, -17.92 + i as f32 * 0.27), v(0.014, 0.24, 0.24), blue[i % 2], M::Plaster);
    }
    // A channel brings water across a dry court, and the wall drinks it.
    let q = d.foot();
    d.b(q + v(-2.6, 0.01, -0.35), v(5.2, 0.02, 0.44), [0.80, 0.74, 0.62], M::Concrete);
    d.wet(q + v(-5.1, 0.02, -0.5), q + v(-0.02, 0.02, -0.2), [0.22, 0.52, 0.66]);
    d.clue(Water, q + v(-1.6, 0.05, -0.35), "a full channel runs into a wall and does not come out");
    d.arc([0.62, 0.52, 0.38], "the paving is scraped in a quarter circle");
    // Two glasses of mint tea on a tray before a blank wall.
    let c = q + v(-0.55, 0.0, 2.6);
    d.p(PropS::Cylinder, c + Vec3::Y * 0.3, v(0.5, 0.03, 0.5), O, BRASS, M::Steel);
    d.p(PropS::Cylinder, c + Vec3::Y * 0.14, v(0.12, 0.28, 0.12), O, [0.44, 0.28, 0.16], M::Wood);
    for x in [-0.1, 0.1] {
        d.p(PropS::Cylinder, c + v(x, 0.37, 0.0), v(0.07, 0.11, 0.07), O, [0.52, 0.66, 0.26], M::Glass);
    }
    d.clue(Habit, c + Vec3::Y * 0.35, "tea for two, set down before a blank wall");
    let t = d.s.find.at;
    for i in 0..9 {
        let (x, z) = ((i % 3) as f32 * 0.16 - 0.14, (i / 3) as f32 * 0.24 - 0.24);
        d.p(PropS::Box, t + v(x, 0.0, z), v(0.11, 0.02, 0.15), v(i as f32 * 0.3, 0.0, 0.0), [[0.42, 0.08, 0.12], [0.10, 0.18, 0.36], [0.12, 0.34, 0.22]][i % 3], M::Fabric);
    }
    let r = d.s.room.min;
    for x in [1.0, 1.6, 2.2] {
        d.p(PropS::Cylinder, r + v(x, 0.18, 2.45), v(0.36, 0.36, 0.36), O, [0.72, 0.36, 0.22], M::Brick);
        d.p(PropS::Sphere, r + v(x, 0.58, 2.45), v(0.52, 0.56, 0.45), O, [0.30, 0.54, 0.24], M::Wood);
    }
    d.done()
}

/// Terminus: the oldest file. The safe is the handle, the wall beside it is the safe.
fn m11(l: &LevelDef) -> Secret8 {
    let f = text(2014, "FRAME 13", "Cut from Snowdrop's film, January 1954. A young man in a borrowed coat pays for his first secret with a rail ticket: Voss.");
    let n = Nook { r: [-19.1, -2.9, -16.5, -0.2], y: 0.0, h: 3.0, walls: &[N, W, E], door: (N, -18.7), roof: true, how: Lift, skin: Some((M::Concrete, [0.42, 0.46, 0.48])), panel: Some((M::Steel, [0.36, 0.42, 0.46])), latch: At(v(-20.84, 0.62, -2.5), Vec3::X), word: "TURN DIAL", work: Work::Crank, lamp: COLD };
    let mut d = Dress::new(l, n, f);
    let p = d.s.latch;
    d.p(PropS::Cylinder, p, v(0.32, 0.07, 0.32), v(0.0, 0.0, Q), [0.86, 0.88, 0.88], M::Steel);
    d.p(PropS::Cylinder, p + v(0.04, 0.0, 0.0), v(0.1, 0.05, 0.1), v(0.0, 0.0, Q), INK, M::Steel);
    d.b(p + v(0.045, 0.11, 0.0), v(0.02, 0.07, 0.03), RED, M::Steel);
    d.mark_y = -0.37;
    // A small lamp on the safe, bent over the dial. High enough that its printed halo leaves dial and mark free.
    let lamp = p + v(0.26, 0.86, 0.0);
    d.wire(&[p + v(-0.25, 0.38, 0.0), p + v(-0.25, 0.96, 0.0), lamp + v(0.0, 0.07, 0.0)], 0.035, IRON);
    d.p(PropS::Cone, lamp + Vec3::Y * 0.06, v(0.24, 0.12, 0.24), O, [0.86, 0.88, 0.88], M::Steel);
    d.k.glow(PropS::Sphere, lamp, Vec3::splat(0.09), O, WARM, 3.0, "secret bulb");
    d.only_before();
    d.s.lamp_before = Some(Glow { pos: lamp + v(0.12, 0.0, 0.0), color: WARM, lumens: 2_500.0, range: 2.4 });
    // Two hydraulic hoses leave the safe, cross the floor, climb the corner and end in the ram over the panel.
    let ram = d.s.panel.solid.center.with_y(2.62) - Vec3::Z * 0.17;
    for (o, c) in [(0.0, [1.0, 0.62, 0.10]), (0.13, [0.92, 0.92, 0.88])] {
        let (z, x) = (-2.24 + o, -19.08 + o);
        d.cable(&[v(-20.88, 0.16, z), v(-20.55, 0.05, z), v(-19.46 - o, 0.05, -3.17 - o), v(x, 0.05, -3.17), v(x, 2.70 - o, -3.17), v(ram.x, 2.70 - o, -3.17)], 0.09, c);
    }
    d.wire(&[ram - Vec3::Y * 0.30, ram + Vec3::Y * 0.30], 0.18, [0.62, 0.68, 0.70]);
    d.on_panel(PropS::Box, [0.0, 1.0, 0.05], [0.10, 0.36, 0.08], [0.86, 0.88, 0.88], M::Steel);
    d.clue(Wire, v(-20.0, 0.12, -2.75), "two hydraulic hoses come out of a safe and go up to a wall");
    for x in [-0.45, 0.45] {
        for y in [-0.8, 0.0, 0.8] {
            d.on_panel(PropS::Sphere, [x, y, 0.01], [0.09, 0.09, 0.05], [0.70, 0.74, 0.76], M::Steel);
        }
    }
    for i in 0..5 {
        d.on_panel(PropS::Box, [-0.56 + i as f32 * 0.28, -1.0, 0.01], [0.14, 0.12, 0.02], if i % 2 == 0 { [0.96, 0.78, 0.14] } else { INK }, M::Steel);
    }
    d.light_line(COLD, "light under bare concrete, two metres from the archive");
    let t = d.s.find.at;
    let lean = v(0.0, 0.25, 0.0);
    d.p(PropS::Box, t + v(0.0, 0.14, 0.04), v(0.42, 0.32, 0.03), lean, INK, M::Wood);
    d.k.glow(PropS::Box, t + v(0.0, 0.145, 0.02), v(0.34, 0.24, 0.03), lean, [0.92, 0.88, 0.74], 1.3, "secret frame");
    d.p(PropS::Capsule, t + v(0.02, 0.11, 0.0), v(0.18, 0.2, 0.03), lean, INK, M::Wood);
    d.p(PropS::Sphere, t + v(0.02, 0.215, 0.02), v(0.07, 0.08, 0.03), O, INK, M::Wood);
    // What he bought since: a shelf of small cases.
    for i in 0..8 {
        d.b(v(-18.94, 1.2 + (i / 4) as f32 * 0.5, -2.35 + (i % 4) as f32 * 0.42), v(0.3, 0.32, 0.3), [[0.40, 0.10, 0.10], [0.12, 0.22, 0.40], [0.70, 0.56, 0.24], [0.16, 0.32, 0.26]][i % 4], M::Wood);
    }
    d.done()
}
