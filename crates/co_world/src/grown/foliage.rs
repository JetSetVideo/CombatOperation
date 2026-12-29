//! Which drawn plants of a level can hide a man, as ellipsoids (wave 6, row S3). The guards' eyes read them
//! (`co_ai::senses::foliage`), so a bush hides both ways. Follows what is DRAWN: primitive plants with row I3 off, grown ones with it on.
use super::{Grown, Species};
use crate::{LevelDef, PropShape};
use co_core::{Quat, Vec3};

/// (middle, half axes, turn). Never larger than the drawn plant.
pub type Leafy = (Vec3, Vec3, Quat);

/// Share of a cone's height at which the largest ellipsoid inside it has its middle, and that ellipsoid's half axes (share of the size).
const IN_CONE: f32 = 0.309;

/// Leaves of a grown plant at its nominal height: (middle height, half across, half up).
fn leaves(s: Species) -> Option<(f32, f32, f32)> {
    match s {
        Species::Shrub => Some((0.62, 0.80, 0.55)),
        Species::Cypress => Some((4.7, 0.60, 4.0)),
        // The skirt; the boughs above it are over everybody's head.
        Species::Spruce | Species::SpruceSnow => Some((2.9, 2.0, 2.2)),
        _ => None,
    }
}

pub fn foliage(l: &LevelDef) -> Vec<Leafy> {
    let leafy = |t: &str| t == "undergrowth" || t == "bush" || t == "cypress" || t == "pine crown" || t == "reeds" || t.starts_with("azorella cushion");
    let props = l.props.iter().filter(|p| leafy(&p.tag)).filter_map(|p| {
        let rot = Quat::from_euler(glam::EulerRot::YXZ, p.rot.x, p.rot.y, p.rot.z);
        match p.shape {
            PropShape::Sphere => Some((p.center, p.size * 0.5, rot)),
            PropShape::Cone => Some((p.center + rot * Vec3::Y * p.size.y * (IN_CONE - 0.5), p.size * IN_CONE, rot)),
            _ => None,
        }
    });
    let grown = l.grown.iter().filter_map(|g| {
        let Grown::Plant(s, _) = g.what else { return None };
        let (y, r, h) = leaves(s)?;
        Some((g.pos + g.quat() * Vec3::Y * y * g.scale, Vec3::new(r, h, r) * g.scale, g.quat()))
    });
    // The far landscape hides nobody.
    let near = |c: &Leafy| {
        let r = c.1.x.max(c.1.z);
        c.0.x > l.bounds.min.x - r && c.0.x < l.bounds.max.x + r && c.0.z > l.bounds.min.z - r && c.0.z < l.bounds.max.z + r
    };
    props.chain(grown).filter(near).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grown::{plant, VARIANTS};

    fn level(id: u32, plants: bool) -> LevelDef {
        crate::maps::level_with(id, true, true, plants, true, true).unwrap()
    }

    #[test]
    fn m7_has_its_undergrowth_and_a_house_level_has_none() {
        for plants in [false, true] {
            let n = [1, 2, 7].map(|id| foliage(&level(id, plants)).len());
            println!("LEAVES plants {plants}: M1 {} M2 {} M7 {}", n[0], n[1], n[2]);
            assert!(n[0] >= 10 && n[1] >= 14 && (60..=110).contains(&n[2]), "plants {plants}: {n:?}");
            assert!(foliage(&level(8, plants)).is_empty() && foliage(&level(9, plants)).is_empty());
        }
    }

    /// Whoever is hidden by a clump must have something drawn in front of him: lines through its middle part meet a leaf.
    #[test]
    fn a_clump_is_never_larger_than_its_drawing() {
        for s in Species::ALL {
            let Some((y, r, h)) = leaves(s) else { continue };
            for v in 0..VARIANTS {
                let m = plant(s, v);
                let tri = |i: usize| [0, 1, 2].map(|k| Vec3::from_array(m.pos[m.idx[i * 3 + k] as usize]));
                let (mut n, mut hit) = (0, 0);
                for a in 0..12 {
                    let d = Vec3::new((a as f32 * 0.55).sin(), 0.0, (a as f32 * 0.55).cos());
                    let side = d.cross(Vec3::Y);
                    for (u, w) in [(0.0, 0.0), (0.6, 0.0), (-0.6, 0.0), (0.0, 0.6), (0.0, -0.6), (0.5, -0.5), (-0.5, 0.5)] {
                        let o = Vec3::Y * (y + h * w) + side * r * u - d * 20.0;
                        n += 1;
                        hit += (0..m.tris()).any(|i| meets(o, d, tri(i))) as u32;
                    }
                }
                assert!(hit * 100 >= n * 95, "{s:?} {v}: {hit} of {n} lines meet a leaf");
            }
        }
    }

    fn meets(o: Vec3, d: Vec3, [a, b, c]: [Vec3; 3]) -> bool {
        let (e, f) = (b - a, c - a);
        let p = d.cross(f);
        let det = e.dot(p);
        if det.abs() < 1e-9 {
            return false;
        }
        let t = o - a;
        let u = t.dot(p) / det;
        let q = t.cross(e);
        let v = d.dot(q) / det;
        u >= 0.0 && v >= 0.0 && u + v <= 1.0 && f.dot(q) / det > 0.0
    }
}
