//! The agent's three knives (MIL-12) and their sheaths, on `co_mesh`.
//! Space: origin = where the palm closes on the grip, tip toward -Z, edge down (-Y), spine up. Same hand rule as a gun.
use co_mesh::{loft, slab, Caps, PMesh, Ring, CREASE};
use glam::{Affine3A, Quat, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KnifeKind {
    /// Slim double-edged dagger, 1941 pattern: M0 M1 M3 M4.
    Dagger,
    /// Fixed clip-point utility knife, bayonet pattern: M5 M7 M11.
    Utility,
    /// Civilian folding knife: M2 M6 M9 M10. On M8 the same slim shape in brass, a letter opener from a desk.
    Folder,
}

impl KnifeKind {
    pub const ALL: [KnifeKind; 3] = [KnifeKind::Dagger, KnifeKind::Utility, KnifeKind::Folder];
    pub fn of_mission(m: u32) -> Self {
        match m {
            5 | 7 | 11 => KnifeKind::Utility,
            2 | 6 | 8 | 9 | 10 => KnifeKind::Folder,
            _ => KnifeKind::Dagger,
        }
    }
}

/// One mesh of one colour.
#[derive(Clone, Debug)]
pub struct Piece {
    pub mesh: PMesh,
    pub rgb: [f32; 3],
    /// Printed colour, no shading: the blade and the tuft, which must show at night.
    pub printed: bool,
}

#[derive(Clone, Debug)]
pub struct KnifeModel {
    pub kind: KnifeKind,
    pub knife: Vec<Piece>,
    /// Sheath (or pocket pouch) in the same space as the sheathed knife.
    pub sheath: Vec<Piece>,
    /// Tip and pommel, metres from the palm.
    pub tip: f32,
    pub pommel: f32,
}

impl KnifeModel {
    pub fn tris(&self) -> usize {
        self.knife.iter().map(|p| p.mesh.check().tris).sum()
    }
}

/// Drawn like the hands, a little over life size (`rig::HAND_K`).
pub const KNIFE_K: f32 = 1.15;

const STEEL: [f32; 3] = [0.80, 0.82, 0.84];
const DARK_STEEL: [f32; 3] = [0.30, 0.31, 0.34];
const BRASS: [f32; 3] = [0.84, 0.62, 0.24];
const LEATHER: [f32; 3] = [0.34, 0.18, 0.09];
const BLACK: [f32; 3] = [0.09, 0.09, 0.10];
const OLIVE: [f32; 3] = [0.31, 0.34, 0.19];
const HORN: [f32; 3] = [0.40, 0.21, 0.10];

/// Station along the knife: `a` metres from the palm toward the tip, half thickness, depth below (edge) and above (spine).
fn st(a: f32, half: f32, edge: f32, spine: f32) -> Ring {
    Ring::new(Vec3::new(0.0, a, 0.0), half, edge, spine)
}

/// Lofts run along +Y with their back at +Z; turn that to "tip -Z, spine +Y".
fn lay(mut m: PMesh) -> PMesh {
    m.transform(Affine3A::from_quat(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)));
    m
}

fn piece(rings: &[Ring], seg: u16, caps: Caps, rgb: [f32; 3]) -> Piece {
    let mut m = lay(loft(rings, seg, caps));
    m.soften(CREASE);
    Piece { mesh: m, rgb, printed: false }
}

fn block(size: Vec3, at: Vec3, rgb: [f32; 3]) -> Piece {
    let mut m = slab(size, [0, 0, 0]);
    m.transform(Affine3A::from_translation(at));
    m.soften(CREASE);
    Piece { mesh: m, rgb, printed: false }
}

pub fn knife(mission: u32) -> KnifeModel {
    let mut k = model(mission);
    // The first piece is the blade.
    k.knife[0].printed = true;
    k
}

fn model(mission: u32) -> KnifeModel {
    let kind = KnifeKind::of_mission(mission);
    match kind {
        KnifeKind::Dagger => {
            // 4-point rings = a diamond section: two bevels a side, a bright ridge between them.
            let blade = [st(0.058, 0.0035, 0.0115, 0.0115), st(0.130, 0.0033, 0.0110, 0.0110), st(0.195, 0.0026, 0.0078, 0.0078), st(0.236, 0.0004, 0.0008, 0.0008)];
            let grip = [st(-0.052, 0.0085, 0.0085, 0.0085), st(-0.030, 0.0105, 0.0105, 0.0105), st(0.004, 0.0125, 0.0125, 0.0125), st(0.034, 0.0105, 0.0105, 0.0105), st(0.050, 0.0090, 0.0090, 0.0090)];
            let mut knife = vec![
                piece(&blade, 4, Caps::FLAT, STEEL),
                piece(&grip, 8, Caps::FLAT, BLACK),
                piece(&[st(0.049, 0.0070, 0.0300, 0.0300), st(0.054, 0.0080, 0.0330, 0.0330), st(0.059, 0.0070, 0.0300, 0.0300)], 8, Caps::FLAT, BRASS),
                piece(&[st(-0.066, 0.0060, 0.0060, 0.0060), st(-0.060, 0.0095, 0.0095, 0.0095), st(-0.051, 0.0085, 0.0085, 0.0085)], 8, Caps::FLAT, BRASS),
            ];
            // Two rings on the grip: the chequered handle's rhythm at play distance.
            for a in [-0.018, 0.020] {
                knife.push(piece(&[st(a - 0.002, 0.0134, 0.0134, 0.0134), st(a + 0.002, 0.0134, 0.0134, 0.0134)], 8, Caps::FLAT, DARK_STEEL));
            }
            let sheath = vec![
                piece(&[st(0.062, 0.0095, 0.0180, 0.0180), st(0.150, 0.0085, 0.0165, 0.0165), st(0.215, 0.0070, 0.0110, 0.0110)], 8, Caps::FLAT, LEATHER),
                piece(&[st(0.210, 0.0080, 0.0125, 0.0125), st(0.246, 0.0050, 0.0060, 0.0060)], 8, Caps::FLAT, BRASS),
                block(Vec3::new(0.009, 0.040, 0.050), Vec3::new(0.0, 0.0, -0.085), LEATHER),
            ];
            KnifeModel { kind, knife, sheath, tip: 0.236, pommel: -0.066 }
        }
        KnifeKind::Utility => {
            // Clip point: the spine drops to the tip, the edge rises late.
            let blade = [st(0.060, 0.0034, 0.0165, 0.0135), st(0.150, 0.0034, 0.0165, 0.0135), st(0.182, 0.0028, 0.0150, 0.0050), Ring::new(Vec3::new(0.0, 0.222, -0.0030), 0.0006, 0.0010, 0.0010)];
            let b = |r: [Ring; 4]| r.map(|x| x.squared(1.6));
            let grip = [st(-0.060, 0.0125, 0.0190, 0.0160), st(-0.020, 0.0130, 0.0170, 0.0160), st(0.020, 0.0130, 0.0165, 0.0160), st(0.050, 0.0125, 0.0180, 0.0160)].map(|x| x.squared(3.2));
            let mut knife = vec![
                piece(&b(blade), 8, Caps::FLAT, STEEL),
                piece(&grip, 8, Caps::FLAT, OLIVE),
                block(Vec3::new(0.022, 0.066, 0.009), Vec3::new(0.0, 0.004, -0.0545), DARK_STEEL),
                block(Vec3::new(0.027, 0.039, 0.012), Vec3::new(0.0, -0.0015, 0.062), DARK_STEEL),
            ];
            for a in [-0.030, -0.005, 0.020] {
                knife.push(block(Vec3::new(0.0285, 0.0355, 0.004), Vec3::new(0.0, -0.0005, -a), BLACK));
            }
            let sheath = vec![
                piece(&[st(0.063, 0.0120, 0.0230, 0.0200), st(0.190, 0.0115, 0.0220, 0.0190), st(0.232, 0.0090, 0.0150, 0.0120)].map(|x| x.squared(3.2)), 8, Caps::FLAT, OLIVE),
                block(Vec3::new(0.026, 0.047, 0.014), Vec3::new(0.0, -0.0015, -0.092), BLACK),
                block(Vec3::new(0.026, 0.045, 0.010), Vec3::new(0.0, -0.0015, -0.178), BLACK),
            ];
            KnifeModel { kind, knife, sheath, tip: 0.222, pommel: -0.068 }
        }
        KnifeKind::Folder => {
            let brass = mission == 8;
            let (steel, scale, bolster) = if brass { (BRASS, BRASS, DARK_STEEL) } else { (STEEL, HORN, DARK_STEEL) };
            let blade = [st(0.052, 0.0022, 0.0110, 0.0080), st(0.100, 0.0022, 0.0110, 0.0075), st(0.128, 0.0016, 0.0070, 0.0045), st(0.150, 0.0004, 0.0008, 0.0006)].map(|x| x.squared(1.6));
            let grip = [st(-0.058, 0.0070, 0.0085, 0.0100), st(-0.030, 0.0088, 0.0135, 0.0110), st(0.010, 0.0088, 0.0120, 0.0115), st(0.040, 0.0085, 0.0125, 0.0115)].map(|x| x.squared(2.6));
            let knife = vec![
                piece(&blade, 8, Caps::FLAT, steel),
                piece(&grip, 8, Caps::FLAT, scale),
                piece(&[st(0.038, 0.0092, 0.0132, 0.0122), st(0.054, 0.0088, 0.0125, 0.0115)].map(|x| x.squared(2.6)), 8, Caps::FLAT, bolster),
            ];
            // Folded in a pouch on the belt: the pouch hides the blade.
            let sheath = vec![
                block(Vec3::new(0.022, 0.034, 0.105), Vec3::new(0.0, 0.0, 0.0), if brass { BLACK } else { LEATHER }),
                block(Vec3::new(0.026, 0.037, 0.040), Vec3::new(0.0, 0.0, 0.036), if brass { DARK_STEEL } else { BLACK }),
            ];
            KnifeModel { kind, knife, sheath, tip: 0.150, pommel: -0.058 }
        }
    }
}

/// Is the knife itself seen while it rides on the belt? (The folder disappears in its pouch.)
pub fn handle_shows(kind: KnifeKind) -> bool {
    kind != KnifeKind::Folder
}

/// Place on the belt in the PELVIS frame (+X right, +Y up, +Z back): behind the left hip, handle up, tip down and a little
/// forward, so the lens behind the shoulder sees it. `half_w`, `depth` = half width and depth of the hips.
pub fn belt_local(m: &KnifeModel, s: f32, half_w: f32, depth: f32) -> (Vec3, Quat) {
    // On the hip ellipse, 40 deg behind the side.
    let a = 40f32.to_radians();
    let out = Vec3::new(-a.cos() / half_w, 0.0, a.sin() / depth).normalize();
    let at = Vec3::new(-half_w * a.cos(), 0.0, depth * a.sin()) + out * 0.016 * s;
    // Columns: thin side outward, spine to the back, tip (-Z) down.
    let x = out;
    let z = Vec3::Y;
    let rot = Quat::from_mat3(&glam::Mat3::from_cols(x, z.cross(x), z)) * Quat::from_rotation_x(0.12);
    let drop = if m.kind == KnifeKind::Folder { 0.03 } else { 0.0 };
    (at - Vec3::Y * drop * s, rot.normalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_lawful_models_for_twelve_missions() {
        let mut kinds = std::collections::HashSet::new();
        for m in 0..=11 {
            let k = knife(m);
            kinds.insert(k.kind);
            for p in k.knife.iter().chain(&k.sheath) {
                let r = p.mesh.check();
                assert!(r.solid() && r.lawful(), "M{m} {:?}: {r:?}", k.kind);
            }
            assert!(k.tris() <= 400, "M{m}: {} triangles", k.tris());
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for v in k.knife.iter().flat_map(|p| p.mesh.pos.iter()) {
                (lo, hi) = (lo.min(-v.z), hi.max(-v.z));
            }
            assert!((hi - k.tip).abs() < 2e-3 && (lo - k.pommel).abs() < 2e-3, "M{m}: {lo} {hi}");
        }
        assert_eq!(kinds.len(), 3);
        println!("{:?}", KnifeKind::ALL.map(|k| (k, knife(match k { KnifeKind::Dagger => 1, KnifeKind::Utility => 5, _ => 6 }).tris())));
    }

    /// Black outlines from the side: no two kinds may be mistaken for each other.
    #[test]
    fn outlines_differ() {
        let at = |m: u32, a: f32| {
            // Height of the outline `a` metres ahead of the palm.
            let (mut lo, mut hi) = (0.0f32, 0.0f32);
            for p in knife(m).knife {
                let (z0, z1) = p.mesh.pos.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(-v.z), h.max(-v.z)));
                if (z0..=z1).contains(&a) {
                    for v in &p.mesh.pos {
                        (lo, hi) = (lo.min(v.y), hi.max(v.y));
                    }
                }
            }
            hi - lo
        };
        // Cross-guard: wide on dagger and utility, none on the folder. Length: folder at least 6 cm shorter.
        assert!(at(1, 0.054) > 0.06 && at(5, 0.054) > 0.06 && at(6, 0.046) < 0.03);
        assert!(knife(1).tip - knife(6).tip > 0.06 && at(5, 0.12) > at(1, 0.12) * 1.25);
    }

    #[test]
    fn the_belt_place_is_behind_the_left_hip_and_tip_down() {
        for m in [1, 5, 6] {
            let k = knife(m);
            let (o, r) = belt_local(&k, 1.0, 0.16, 0.12);
            let tip = o + r * Vec3::new(0.0, 0.0, -k.tip);
            assert!(o.x < -0.1 && o.z > 0.05 && tip.y < o.y - 0.1, "M{m} {o} {tip}");
            // Outside the hip ellipse.
            assert!((o.x / 0.16).powi(2) + (o.z / 0.12).powi(2) > 1.1);
        }
    }
}
