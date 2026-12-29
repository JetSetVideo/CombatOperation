//! Small things in the hands of idle men (row H1): cigarette, cigar, match, lighter, glass, teapot, razor, magazine, notes.
//! Space = the hand's own (`crate::hands`): +Y to the fingertips, +Z the thumb, origin where the hand holds it. Every shape is
//! the same left and right (X), so one mesh serves both hands. Thin things are drawn over life size: a mark, not a detail.
use super::knife::Piece;
use crate::hands::HandPose;
use co_mesh::{loft, slab, Caps, PMesh, Ring, CREASE};
use glam::{Affine3A, Quat, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Small {
    Cigarette,
    Cigar,
    Match,
    Lighter,
    Glass,
    Teapot,
    Razor,
    Magazine,
    Notes,
    /// A wet cloth, wrung out.
    Cloth,
}

pub const ALL: [Small; 10] = [Small::Cigarette, Small::Cigar, Small::Match, Small::Lighter, Small::Glass, Small::Teapot, Small::Razor, Small::Magazine, Small::Notes, Small::Cloth];

/// Which way a cigarette points in the hand, and how far back of the held point its filter ends.
pub const SMOKE_DIR: Vec3 = Vec3::new(0.0, 0.80, -0.60);
pub const SMOKE_END: f32 = 0.030;

const PAPER: [f32; 3] = [0.95, 0.93, 0.86];
const EMBER: [f32; 3] = [1.0, 0.36, 0.08];
const FLAME: [f32; 3] = [1.0, 0.80, 0.25];
const STEEL: [f32; 3] = [0.80, 0.82, 0.84];

/// Turned part along `dir`: (way along it, radius).
fn turned(dir: Vec3, rings: &[(f32, f32)], seg: u16) -> PMesh {
    let r: Vec<Ring> = rings.iter().map(|(a, r)| Ring::round(Vec3::Y * *a, *r)).collect();
    let mut m = loft(&r, seg, Caps::FLAT);
    m.transform(Affine3A::from_quat(Quat::from_rotation_arc(Vec3::Y, dir)));
    m.soften(CREASE);
    m
}

fn block(size: Vec3, at: Vec3, tilt: f32) -> PMesh {
    let mut m = slab(size, [0, 0, 0]);
    m.transform(Affine3A::from_rotation_translation(Quat::from_rotation_x(tilt), at));
    m
}

impl Small {
    /// How the hand closes, and the place of the thing in a RIGHT hand of a 1.8 m man (mirror X for the left).
    pub fn grip(self) -> (HandPose, Vec3) {
        match self {
            // Between the tips of thumb and index.
            Small::Cigarette | Small::Cigar | Small::Match | Small::Notes | Small::Razor => (HandPose::Pinch, Vec3::new(-0.071, 0.082, 0.041)),
            Small::Glass => (HandPose::Handguard, Vec3::new(-0.050, 0.086, 0.0)),
            Small::Lighter | Small::Magazine | Small::Teapot | Small::Cloth => (HandPose::Fist, Vec3::new(-0.034, 0.088, 0.0)),
        }
    }

    pub fn pieces(self) -> Vec<Piece> {
        let p = |mesh, rgb| Piece { mesh, rgb, printed: false };
        // Printed colour: fire shows at night.
        let lit = |mesh, rgb| Piece { mesh, rgb, printed: true };
        match self {
            // Filter back by the thumb, ember forward and down past the index ([`SMOKE_DIR`]).
            Small::Cigarette => vec![
                p(turned(SMOKE_DIR, &[(-0.006, 0.0052), (0.066, 0.0052)], 6), PAPER),
                p(turned(SMOKE_DIR, &[(-0.030, 0.0054), (-0.006, 0.0054)], 6), [0.80, 0.52, 0.24]),
                lit(turned(SMOKE_DIR, &[(0.066, 0.0058), (0.078, 0.0044)], 6), EMBER),
            ],
            Small::Cigar => vec![
                p(turned(SMOKE_DIR, &[(-0.040, 0.0060), (-0.022, 0.0100), (0.090, 0.0095)], 8), [0.36, 0.21, 0.11]),
                p(turned(SMOKE_DIR, &[(-0.004, 0.0108), (0.012, 0.0108)], 8), [0.85, 0.65, 0.20]),
                lit(turned(SMOKE_DIR, &[(0.090, 0.0098), (0.102, 0.0076)], 8), EMBER),
            ],
            Small::Match => vec![
                p(turned(Vec3::Y, &[(-0.012, 0.0028), (0.050, 0.0028)], 4), [0.80, 0.64, 0.40]),
                lit(turned(Vec3::Z, &[(-0.004, 0.004), (0.010, 0.010), (0.040, 0.0015)], 6).at(Vec3::Y * 0.050), FLAME),
            ],
            // The lid stands open behind the wick; the flame is a piece of its own (`Holding` hides it while it is out).
            Small::Lighter => vec![
                p(block(Vec3::new(0.020, 0.036, 0.095), Vec3::Z * 0.012, 0.0), STEEL),
                lit(turned(Vec3::Z, &[(0.058, 0.004), (0.074, 0.011), (0.108, 0.0015)], 6), FLAME),
            ],
            Small::Glass => vec![
                p(turned(Vec3::Z, &[(-0.045, 0.026), (0.052, 0.032)], 10), [0.78, 0.86, 0.86]),
                p(turned(Vec3::Z, &[(0.050, 0.0265), (0.0535, 0.0268)], 10), [0.74, 0.42, 0.12]),
            ],
            // Belly beyond the fingers, spout ahead, lid up.
            Small::Teapot => {
                let mut pot = turned(Vec3::Z, &[(-0.075, 0.040), (-0.050, 0.066), (-0.005, 0.070), (0.045, 0.046), (0.060, 0.034)], 12).at(Vec3::Y * 0.125);
                pot.append(turned(Vec3::new(0.0, 0.80, 0.60), &[(0.0, 0.017), (0.075, 0.011), (0.098, 0.009)], 6).at(Vec3::new(0.0, 0.175, -0.030)));
                pot.append(turned(Vec3::Z, &[(0.0, 0.034), (0.016, 0.018), (0.022, 0.008), (0.036, 0.011), (0.044, 0.006)], 8).at(Vec3::new(0.0, 0.125, 0.060)));
                pot.append(turned(Vec3::Z, &[(-0.052, 0.0085), (0.052, 0.0085)], 6));
                for z in [-0.048f32, 0.048] {
                    pot.append(block(Vec3::new(0.013, 0.085, 0.013), Vec3::new(0.0, 0.040, z), 0.0));
                }
                vec![p(pot, [0.80, 0.80, 0.76])]
            }
            // Handle folded back below the fingers, edge to the thumb.
            Small::Razor => vec![
                p(block(Vec3::new(0.007, 0.085, 0.022), Vec3::new(0.0, 0.052, 0.004), 0.0), STEEL),
                p(block(Vec3::new(0.012, 0.012, 0.115), Vec3::new(0.0, 0.004, -0.052), 0.15), [0.20, 0.12, 0.09]),
            ],
            Small::Magazine => {
                let mut m = block(Vec3::new(0.026, 0.058, 0.100), Vec3::new(0.0, 0.0, 0.045), 0.10);
                m.append(block(Vec3::new(0.025, 0.056, 0.100), Vec3::new(0.0, 0.014, -0.045), 0.32));
                vec![p(m, [0.20, 0.21, 0.23])]
            }
            // Out of the fist above and below, twisted, wider at the ends.
            Small::Cloth => {
                let rings: Vec<Ring> = [(-0.150f32, 0.034f32), (-0.095, 0.026), (-0.045, 0.014), (0.0, 0.013), (0.045, 0.014), (0.080, 0.024), (0.105, 0.028)]
                    .iter().map(|(z, r)| Ring::new(Vec3::Z * *z, r * 0.8, *r, *r).turned(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))).collect();
                vec![p(loft(&rings, 8, Caps::FLAT), [0.74, 0.70, 0.56])]
            }
            // A fan of four notes, faces to the thumb side, which is to him.
            Small::Notes => (0..4).map(|i| {
                let a = (i as f32 - 1.5) * 0.24;
                let mut m = slab(Vec3::new(0.062, 0.130, 0.0025), [0, 0, 0]);
                m.transform(Affine3A::from_rotation_translation(Quat::from_rotation_z(a), Quat::from_rotation_z(a) * Vec3::Y * 0.055 + Vec3::Z * 0.0035 * (i as f32 - 1.5)));
                p(m, if i % 2 == 0 { [0.62, 0.74, 0.55] } else { [0.72, 0.80, 0.62] })
            }).collect(),
        }
    }
}

trait At {
    fn at(self, p: Vec3) -> Self;
}

impl At for PMesh {
    fn at(mut self, p: Vec3) -> Self {
        self.transform(Affine3A::from_translation(p));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hands::hand;

    #[test]
    fn small_things_are_lawful_light_and_the_same_on_both_sides() {
        for s in ALL {
            let mut tris = 0;
            for p in s.pieces() {
                let r = p.mesh.check();
                assert!(r.lawful(), "{s:?} {r:?}");
                tris += r.tris;
                // The notes fan out: only the fan as a whole is even.
                let (lo, hi) = p.mesh.pos.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v.x), a.1.max(v.x)));
                assert!(s == Small::Notes || (lo + hi).abs() < 2e-3, "{s:?} {lo} {hi}");
            }
            println!("{s:?}: {tris} triangles");
            assert!(tris <= 420, "{s:?} {tris}");
        }
    }

    /// The fingers touch it: some corner of the closed hand lies within 1 cm of the held point's own thing, and what is thin is
    /// between thumb and index.
    #[test]
    fn the_hand_reaches_what_it_holds() {
        // Where thumb and index really meet.
        let m = hand(HandPose::Pinch);
        let of = |tag: u8| m.faces.iter().filter(move |f| f.tag == tag).flat_map(|f| f.ids().to_vec()).map(|i| m.pos[i as usize]).collect::<Vec<_>>();
        let (a, b) = (of(2), of(6));
        let best = a.iter().flat_map(|p| b.iter().map(move |q| (p.distance(*q), (*p + *q) * 0.5))).min_by(|x, y| x.0.total_cmp(&y.0)).unwrap();
        println!("pinch point {:.4} gap {:.1} mm", best.1, best.0 * 1e3);
        assert!(best.0 < 0.010 && best.1.distance(Small::Match.grip().1) < 0.004, "thumb and index meet at the held point");
        for s in ALL {
            let (pose, at) = s.grip();
            let m = hand(pose);
            let thing: Vec<Vec3> = s.pieces().iter().flat_map(|p| p.mesh.pos.clone()).map(|v| v + at).collect();
            let near = |tag: u8| {
                let mut ids: Vec<u32> = m.faces.iter().filter(|f| f.tag == tag).flat_map(|f| f.ids().to_vec()).collect();
                ids.sort_unstable();
                ids.dedup();
                ids.iter().flat_map(|i| thing.iter().map(move |t| (*i, *t))).map(|(i, t)| m.pos[i as usize].distance(t)).fold(f32::MAX, f32::min)
            };
            println!("{s:?} in {pose:?}: index {:.1} mm, thumb {:.1} mm", near(2) * 1e3, near(6) * 1e3);
            assert!(near(2) < 0.020 && near(6) < 0.025, "{s:?}");
        }
        assert!(best.1.distance(Small::Match.grip().1) < 0.012, "{}", best.1);
    }
}
