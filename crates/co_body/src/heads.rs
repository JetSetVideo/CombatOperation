//! Heads of the soldiers (wave 6, SCULPT-11): one skull mesh with brow, nose, cheeks and jaw, 54 men from one set of faces,
//! and six expressions drawn on it as ink strokes that follow the skin.
//!
//! Head frame of `face.rs` (origin at the skull base, +Y up, -Z = face), 1.8 m reference body. Above the eyes the skull is
//! exactly the old one, so hair, hats and the hit box of the head still fit. Women keep the wave 5 face.
use crate::face::SKULL;
use co_mesh::{ellipsoid, loft_rows, PMesh, CREASE};
use glam::Vec3;

/// One man. The skull belongs to the body (0 LEAN, 1 STOCKY, 2 BIG), the rest to the seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HeadLook {
    pub skull: u8,
    pub nose: u8,
    pub brow: u8,
    pub jaw: u8,
}

impl HeadLook {
    pub fn new(skull: usize, seed: u32) -> Self {
        // Neighbours in spawn order must differ, so no bits are shared.
        Self { skull: (skull % 3) as u8, nose: (seed % 3) as u8, brow: (seed / 3 % 3) as u8, jaw: ((seed + seed / 9) % 2) as u8 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mood {
    #[default]
    Calm,
    /// Narrow eyes: he has noticed something.
    Wary,
    Shout,
    Pain,
    Stunned,
    Asleep,
}

impl Mood {
    pub const ALL: [Mood; 6] = [Mood::Calm, Mood::Wary, Mood::Shout, Mood::Pain, Mood::Stunned, Mood::Asleep];
}

/// Height, half width, depth to the front, to the back, below the eyes.
const FACE: [[f32; 4]; 8] = [
    [0.002, 0.030, 0.062, 0.036],
    [0.012, 0.041, 0.082, 0.044],
    [0.028, 0.052, 0.089, 0.056],
    [0.045, 0.058, 0.088, 0.068],
    [0.062, 0.062, 0.087, 0.079],
    [0.080, 0.067, 0.087, 0.089],
    [0.100, 0.073, 0.088, 0.096],
    [0.115, 0.077, 0.088, 0.0995],
];
const ROWS: [f32; 19] = [0.002, 0.012, 0.028, 0.045, 0.054, 0.062, 0.071, 0.080, 0.090, 0.104, 0.116, 0.126, 0.138, 0.148, 0.160, 0.178, 0.196, 0.211, 0.2205];
/// Degrees from the face, one side.
const COLUMNS: [f32; 11] = [6.0, 12.0, 20.0, 29.0, 40.0, 54.0, 70.0, 90.0, 113.0, 136.0, 158.0];

/// Half width, front, back of the head at a height, without nose and brow.
fn section(l: HeadLook, y: f32) -> [f32; 3] {
    let (c, r) = SKULL[0];
    let old = |y: f32| {
        let k = (1.0 - ((y - c[1]) / r[1]).powi(2)).max(0.0).sqrt();
        [r[0] * k, r[2] * k - c[2], r[2] * k + c[2]]
    };
    let last = FACE[FACE.len() - 1][0];
    let s = if y >= 0.13 {
        old(y)
    } else if y >= last {
        let (a, b, t) = (FACE[FACE.len() - 1], old(0.13), (y - last) / (0.13 - last));
        std::array::from_fn(|k| a[k + 1] + (b[k] - a[k + 1]) * t)
    } else {
        let i = FACE.partition_point(|f| f[0] <= y).clamp(1, FACE.len() - 1);
        let (a, b) = (FACE[i - 1], FACE[i]);
        let t = ((y - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0);
        std::array::from_fn(|k| a[k + 1] + (b[k + 1] - a[k + 1]) * t)
    };
    // The jaw: how much wider below the cheekbones.
    let low = ((0.105 - y) / 0.06).clamp(0.0, 1.0);
    let wide = [0.90, 1.10, 1.14][l.skull as usize] * [1.0, 0.93][l.jaw as usize];
    let chin = ((0.05 - y) / 0.03).clamp(0.0, 1.0) * [0.0, 0.006][l.jaw as usize];
    [s[0] * (1.0 + (wide - 1.0) * low), s[1] + chin, s[2]]
}

fn square(l: HeadLook, y: f32) -> f32 {
    2.0 + [0.0, 0.1, 0.5][l.skull as usize] * ((0.11 - y) / 0.05).clamp(0.0, 1.0)
}

/// What stands out of the face at (x, y).
fn relief(l: HeadLook, x: f32, y: f32) -> f32 {
    let bump = |cx: f32, cy: f32, sx: f32, sy: f32| (-((x.abs() - cx) / sx).powi(2) - ((y - cy) / sy).powi(2)).exp();
    let (long, broad) = [(0.024, 0.0125), (0.031, 0.0115), (0.020, 0.0165)][l.nose as usize];
    // A wedge: from nothing between the eyes to the tip, then straight back to the lip.
    let ridge = if y > 0.080 { ((0.136 - y) / 0.056).clamp(0.0, 1.0) } else { ((y - 0.069) / 0.011).clamp(0.0, 1.0) };
    let nose = long * ridge * (1.0 - (x.abs() / broad / (0.55 + 0.45 * ridge)).powi(2)).max(0.0).sqrt();
    let ledge = [0.004, 0.007, 0.0055][l.brow as usize];
    let brow = ledge * bump(0.026, 0.147, 0.030, 0.008);
    let socket = -0.007 * bump(0.031, 0.123, 0.016, 0.012);
    let cheek = 0.004 * bump(0.048, 0.098, 0.016, 0.012);
    let lips = 0.003 * bump(0.0, 0.060, 0.020, 0.010);
    let chin = 0.004 * bump(0.0, 0.022, 0.016, 0.012);
    nose + brow + socket + cheek + lips + chin
}

/// Depth of the skin at (x, y) of the face, -Z = forward.
pub fn skin_z(l: HeadLook, x: f32, y: f32) -> f32 {
    let ([w, f, _], n) = (section(l, y), square(l, y));
    -f * (1.0 - (x.abs() / w).min(1.0).powf(n)).powf(1.0 / n) - relief(l, x, y)
}

pub fn head(l: HeadLook) -> PMesh {
    let mut turn: Vec<f32> = vec![0.0];
    turn.extend(COLUMNS);
    turn.push(180.0);
    turn.extend(COLUMNS.iter().rev().map(|a| 360.0 - a));
    let point = |a: f32, y: f32| {
        let ([w, f, b], n) = (section(l, y), square(l, y));
        let (s, c) = (-a).to_radians().sin_cos();
        let r = |d: f32| ((s / w).abs().powf(n) + (c / d).abs().powf(n)).powf(-1.0 / n);
        let (x, z) = if c > 0.0 { (s * r(f), -c * r(f)) } else { (s * r(b), -c * r(b)) };
        // Relief fades out at the temple.
        Vec3::new(x, y, z - relief(l, x, y) * (c / 0.35).clamp(0.0, 1.0))
    };
    let mut rows: Vec<Vec<Vec3>> = vec![vec![Vec3::new(0.0, -0.004, -0.012); turn.len()]];
    rows.extend(ROWS.iter().map(|y| turn.iter().map(|a| point(*a, *y)).collect()));
    rows.push(vec![Vec3::new(0.0, 0.225, 0.005); turn.len()]);
    let mut m = loft_rows(&rows, true);
    for (c, r) in &SKULL[3..] {
        m.append(ellipsoid(Vec3::from(*c), Vec3::from(*r), 8, 5));
    }
    m.soften_where(CREASE, |_, _| false);
    m
}

/// Ink stroke on the skin through (x, y, half height); pointed at both ends.
fn stroke(l: HeadLook, p: &[(f32, f32, f32)], out: f32) -> PMesh {
    let at = |x: f32, y: f32, up: f32| Vec3::new(x, y, skin_z(l, x, y) - up);
    let n = p.len() - 1;
    let rows: Vec<Vec<Vec3>> = p.iter().enumerate().map(|(i, (x, y, h))| {
        if i == 0 || i == n {
            return vec![at(*x, *y, 0.0); 4];
        }
        vec![at(*x, y + h, out), at(*x, y - h, out), at(*x, y - h, -0.004), at(*x, y + h, -0.004)]
    }).collect();
    let mut m = loft_rows(&rows, true);
    if m.check().volume < 0.0 {
        m = m.mirror_x();
        m.pos.iter_mut().for_each(|p| p.x = -p.x);
    }
    m
}

/// How a mood draws the face.
struct Lines {
    /// Half height of the open eye; 0 = shut.
    eye: f32,
    /// The pupil's size, 0 = none.
    pupil: f32,
    /// Lift of the brow at the nose and at the temple.
    brow: (f32, f32),
    /// Half width, half height, lift of the corners.
    mouth: (f32, f32, f32),
}

fn lines(m: Mood) -> Lines {
    let l = |eye, pupil, brow, mouth| Lines { eye, pupil, brow, mouth };
    match m {
        Mood::Calm => l(0.0085, 1.0, (0.0, 0.0), (0.022, 0.0022, 0.0)),
        Mood::Wary => l(0.0045, 1.0, (-0.007, 0.002), (0.018, 0.0022, -0.002)),
        Mood::Shout => l(0.0095, 0.9, (-0.008, 0.005), (0.021, 0.0125, -0.002)),
        Mood::Pain => l(0.0022, 0.0, (0.006, -0.005), (0.026, 0.0065, -0.004)),
        Mood::Stunned => l(0.0120, 0.45, (0.007, 0.005), (0.011, 0.0070, 0.0)),
        Mood::Asleep => l(0.0, 0.0, (0.001, -0.001), (0.016, 0.0018, -0.001)),
    }
}

/// The drawn face: ink, and white of eyes and teeth.
pub fn face(l: HeadLook, mood: Mood) -> (PMesh, PMesh) {
    let f = lines(mood);
    let (mut ink, mut white) = (PMesh::default(), PMesh::default());
    let thick = [0.0052, 0.0072, 0.0060][l.brow as usize];
    for s in [-1.0f32, 1.0] {
        let eye = 0.1235;
        let arc = |t: f32| 1.0 - t * t;
        // Along the eye, from the nose to the temple.
        let across = |t: f32| s * (0.031 + 0.018 * t);
        let steps = [-1.0f32, -0.75, -0.4, 0.0, 0.4, 0.75, 1.0];
        if f.eye > 0.003 {
            white.append(stroke(l, &steps.map(|t| (across(t), eye, f.eye * arc(t))), 0.0010));
            if f.pupil > 0.0 {
                let (w, h) = (0.0085 * f.pupil, (0.0105 * f.pupil).min(f.eye));
                ink.append(stroke(l, &[-1.0f32, -0.7, 0.0, 0.7, 1.0].map(|t| (s * 0.030 + w * t, eye, h * arc(t).sqrt())), 0.0032));
            }
        }
        // Upper lid; it hangs down when the eye is shut.
        let lid = |t: f32| if f.eye > 0.003 { eye + f.eye * arc(t) } else { eye - 0.004 * arc(t) };
        ink.append(stroke(l, &steps.map(|t| (s * (0.031 + 0.0205 * t), lid(t) + 0.0008, 0.0026)), 0.0030));
        let brow = |t: f32| 0.1445 + 0.003 * arc(t) + f.brow.0 * (1.0 - t) * 0.5 + f.brow.1 * (1.0 + t) * 0.5;
        ink.append(stroke(l, &[-1.0f32, -0.85, -0.3, 0.4, 1.0].map(|t| (s * (0.032 + 0.022 * t), brow(t), thick * (1.0 - 0.35 * (t + 1.0) * 0.5))), 0.0035));
        // Side of the nose, nostril, cheek line.
        ink.append(stroke(l, &[(s * 0.010, 0.072, 0.0), (s * 0.0135, 0.0745, 0.0026), (s * 0.0165, 0.080, 0.0030), (s * 0.0165, 0.087, 0.0)], 0.0020));
        if matches!(mood, Mood::Shout | Mood::Pain) || l.skull == 0 {
            ink.append(stroke(l, &[(s * 0.026, 0.080, 0.0), (s * 0.030, 0.074, 0.0028), (s * 0.034, 0.066, 0.0028), (s * 0.036, 0.058, 0.0)], 0.0016));
        }
    }
    let (w, h, lift) = f.mouth;
    let mouth = 0.057 - h * 0.6;
    ink.append(stroke(l, &[-1.0f32, -0.8, -0.4, 0.0, 0.4, 0.8, 1.0].map(|t| (w * t, mouth + lift * t * t, h * (1.0 - t * t * 0.6))), 0.0020));
    if h > 0.006 && mood != Mood::Stunned {
        white.append(stroke(l, &[-1.0f32, -0.7, 0.0, 0.7, 1.0].map(|t| (w * 0.72 * t, mouth + h * 0.55, h * 0.24)), 0.0034));
    }
    // Under the lip.
    ink.append(stroke(l, &[(-0.010, 0.036, 0.0), (-0.005, 0.035, 0.0014), (0.005, 0.035, 0.0014), (0.010, 0.036, 0.0)], 0.0014));
    ink.quiet();
    white.quiet();
    (ink, white)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fifty_four_men_from_one_set_of_faces() {
        let first = head(HeadLook { skull: 0, nose: 0, brow: 0, jaw: 0 });
        let mut n = 0;
        for skull in 0..3 {
            for seed in 0..18 {
                let l = HeadLook { skull, nose: seed % 3, brow: seed / 3 % 3, jaw: seed / 9 };
                let m = head(l);
                let r = m.check();
                assert!(r.solid() && r.lawful() && r.tris <= 1200, "{l:?} {r:?}");
                assert_eq!(m.faces.len(), first.faces.len());
                // Hats and the hit box: the skull may not grow above the eyes.
                assert!(m.pos.iter().filter(|p| p.y > 0.165).all(|p| ((p.x / 0.08).powi(2) + ((p.y - 0.125) / 0.1).powi(2) + ((p.z - 0.005) / 0.095).powi(2)) < 1.03), "{l:?}");
                n += 1;
                for mood in Mood::ALL {
                    let (ink, white) = face(l, mood);
                    assert!(ink.check().solid(), "{l:?} {mood:?} {:?}", ink.check());
                    assert!(white.faces.is_empty() || white.check().solid(), "{l:?} {mood:?}");
                }
            }
        }
        let (ink, white) = face(HeadLook::new(0, 0), Mood::Shout);
        println!("{n} heads of {} triangles, ink {} + white {}", first.check().tris, ink.check().tris, white.check().tris);
    }

    #[test]
    fn neighbours_differ() {
        for skull in 0..3 {
            for seed in 0..60 {
                assert_ne!(HeadLook::new(skull, seed), HeadLook::new(skull, seed + 1));
            }
        }
    }
}
