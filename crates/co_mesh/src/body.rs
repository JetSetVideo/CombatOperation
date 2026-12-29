//! Ring tables of the three soldier bodies (SCULPT-5, corrected values of SCULPT-replies B). Data only; `figure.rs` builds.
//!
//! Lengths in centimetres, dressed, men of 1990 and later. All three tables have the same rows, so all three meshes have
//! the same faces and `blend` works between them. Posture is not here: it belongs to rank.
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum Morph {
    Lean,
    Stocky,
    Big,
    /// The player's agent, man and woman: [`HERO`].
    Hero,
}

/// Cross-section: height above the ground, half width, depth to the front, depth to the back.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Row(pub f32, pub f32, pub f32, pub f32);

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct BodyShape {
    pub morph: Morph,
    /// `co_body::Proportions` in field order: height (m), build, shoulder, leg, arm, head, muscle.
    pub props: [f32; 7],
    /// Height of the drawn eyes, metres. The AI eye stays at 1.62 m (SCULPT-replies, SCULPT-6 b).
    pub eye: f32,
    pub mass_kg: f32,
    /// Shoulder joint distance, 1 = as `Proportions` says. Women 0.85.
    pub shoulder_k: f32,
    /// 0 crotch, 1 seat, 2 hips, 3 + 4 belt, 5 waist, 6 ribs, 7..=11 armhole from bottom to top, 12 trapezius,
    /// 13 neck base, 14 collar, 15 under the jaw.
    pub torso: [Row; 16],
    /// 0 thigh .. 3 knee, 5 calf, 6 trouser end, 7 boot top, 9 ankle, 12 toe, 13 welt, 14 sole.
    pub leg: [Row; 15],
    /// The thigh is moved outward from the hip joint by this much, so the thighs do not cut each other.
    pub leg_out: f32,
    /// Radii along the arm, see `ARM_T`.
    pub arm: [f32; 11],
}

/// Place of each arm ring: 0 = shoulder, 1 = elbow, 2 = wrist.
pub const ARM_T: [f32; 11] = [0.0, 0.10, 0.32, 0.65, 0.90, 1.0, 1.14, 1.4, 1.75, 1.93, 2.0];

pub const LEAN: BodyShape = BodyShape {
    morph: Morph::Lean,
    props: [1.85, 0.05, 0.05, 0.53, 1.03, 0.93, 0.20],
    eye: 1.67,
    mass_kg: 68.0,
    shoulder_k: 1.0,
    torso: [
        Row(89.0, 15.6, 9.0, 10.4),
        Row(96.0, 15.9, 9.6, 11.6),
        Row(102.0, 15.2, 9.5, 11.0),
        Row(107.0, 13.9, 9.4, 10.0),
        Row(110.5, 13.5, 9.3, 9.7),
        Row(115.0, 13.0, 9.2, 9.6),
        Row(125.0, 14.2, 10.0, 10.2),
        Row(142.5, 16.5, 10.8, 11.2),
        Row(146.0, 16.4, 10.2, 11.2),
        Row(149.0, 15.6, 9.2, 10.7),
        Row(151.8, 13.8, 8.0, 9.8),
        Row(154.2, 11.0, 6.8, 8.8),
        Row(156.4, 7.6, 5.6, 7.2),
        Row(158.8, 5.2, 4.7, 5.4),
        Row(161.4, 4.1, 4.2, 4.4),
        Row(167.0, 4.0, 4.0, 4.0),
    ],
    leg: [
        Row(83.0, 7.5, 8.0, 8.8),
        Row(72.0, 7.1, 7.6, 8.0),
        Row(58.0, 6.1, 6.8, 6.5),
        Row(51.4, 5.7, 6.7, 5.7),
        Row(46.0, 5.5, 6.1, 5.9),
        Row(37.5, 5.6, 5.5, 7.2),
        Row(28.4, 5.6, 5.4, 6.2),
        Row(27.8, 4.8, 4.7, 5.4),
        Row(18.0, 4.2, 4.3, 5.0),
        Row(10.4, 4.1, 4.7, 5.5),
        Row(8.0, 4.4, 10.5, 6.2),
        Row(5.6, 4.8, 17.0, 6.7),
        Row(2.8, 5.0, 20.6, 7.0),
        Row(2.6, 5.4, 21.3, 7.4),
        Row(0.0, 5.3, 21.1, 7.3),
    ],
    leg_out: 0.2,
    arm: [5.6, 5.3, 4.7, 4.3, 4.0, 4.1, 4.3, 4.1, 3.6, 3.3, 3.5],
};

pub const STOCKY: BodyShape = BodyShape {
    morph: Morph::Stocky,
    props: [1.67, 0.95, 0.65, 0.465, 0.97, 1.12, 0.55],
    eye: 1.50,
    mass_kg: 86.0,
    shoulder_k: 1.0,
    torso: [
        Row(69.0, 18.9, 11.8, 12.4),
        Row(75.5, 19.6, 13.6, 13.4),
        Row(81.0, 19.4, 15.0, 12.6),
        Row(85.5, 18.8, 15.8, 11.8),
        Row(89.0, 18.4, 16.2, 11.6),
        Row(93.5, 18.0, 16.4, 11.6),
        Row(103.0, 18.3, 16.0, 12.0),
        Row(121.5, 19.1, 13.4, 12.8),
        Row(127.0, 19.1, 12.0, 12.6),
        Row(130.3, 18.4, 10.9, 12.0),
        Row(133.3, 16.6, 9.7, 11.2),
        Row(135.8, 13.8, 8.7, 10.2),
        Row(138.0, 10.8, 7.8, 9.0),
        Row(140.2, 8.4, 7.2, 7.9),
        Row(142.6, 7.2, 7.0, 7.2),
        Row(147.5, 7.0, 7.0, 7.0),
    ],
    leg: [
        Row(63.0, 9.5, 10.0, 10.6),
        Row(55.0, 9.0, 9.6, 9.8),
        Row(46.0, 7.8, 8.4, 8.2),
        Row(41.2, 7.3, 8.1, 7.2),
        Row(36.5, 7.1, 7.5, 7.4),
        Row(30.5, 7.2, 6.8, 8.7),
        Row(24.4, 7.2, 6.6, 7.6),
        Row(23.8, 6.3, 5.8, 6.7),
        Row(15.5, 5.5, 5.4, 6.0),
        Row(9.6, 5.4, 5.7, 6.3),
        Row(7.6, 5.6, 10.0, 6.8),
        Row(5.4, 6.1, 15.4, 7.2),
        Row(2.8, 6.4, 18.8, 7.6),
        Row(2.6, 6.8, 19.5, 8.0),
        Row(0.0, 6.7, 19.3, 7.9),
    ],
    leg_out: 0.9,
    arm: [6.8, 6.8, 6.4, 6.0, 5.5, 5.6, 5.9, 5.6, 4.9, 4.5, 4.7],
};

pub const BIG: BodyShape = BodyShape {
    morph: Morph::Big,
    props: [1.94, 0.70, 0.80, 0.49, 1.05, 0.94, 0.95],
    eye: 1.75,
    mass_kg: 112.0,
    shoulder_k: 1.0,
    torso: [
        Row(85.0, 21.2, 12.0, 13.4),
        Row(93.0, 21.0, 12.6, 14.6),
        Row(99.0, 19.6, 12.4, 13.6),
        Row(104.0, 18.0, 12.2, 12.8),
        Row(108.0, 17.4, 12.2, 12.6),
        Row(113.0, 17.0, 12.2, 12.8),
        Row(126.0, 19.6, 13.6, 13.8),
        Row(145.0, 22.6, 14.8, 14.6),
        Row(151.8, 22.7, 13.6, 14.6),
        Row(155.8, 21.6, 12.0, 13.9),
        Row(159.5, 19.2, 10.4, 12.8),
        Row(163.0, 15.8, 9.0, 11.4),
        Row(166.4, 12.0, 8.2, 10.0),
        Row(169.6, 9.0, 7.7, 8.6),
        Row(172.8, 7.6, 7.5, 7.6),
        Row(178.0, 7.5, 7.5, 7.5),
    ],
    leg: [
        Row(78.0, 11.0, 11.6, 12.2),
        Row(68.0, 10.4, 11.0, 11.4),
        Row(56.0, 8.8, 9.6, 9.0),
        Row(50.2, 8.0, 9.1, 7.9),
        Row(45.0, 7.8, 8.4, 8.4),
        Row(37.0, 8.2, 7.8, 10.0),
        Row(29.0, 7.8, 7.4, 8.6),
        Row(28.4, 6.9, 6.5, 7.6),
        Row(18.5, 6.0, 5.9, 6.7),
        Row(11.0, 5.9, 6.2, 7.0),
        Row(8.7, 6.1, 11.8, 7.5),
        Row(6.0, 6.6, 18.6, 8.0),
        Row(3.0, 7.0, 22.4, 8.4),
        Row(2.8, 7.4, 23.2, 8.8),
        Row(0.0, 7.3, 23.0, 8.7),
    ],
    leg_out: 1.2,
    arm: [8.0, 8.1, 7.8, 7.4, 6.4, 6.4, 6.9, 6.6, 5.5, 4.9, 5.1],
};

pub const ALL: [BodyShape; 3] = [LEAN, STOCKY, BIG];

/// The agent, man and woman, on the skeleton he always had (`Archetype::Agent`, 1.80 m): joints, height and speed are untouched,
/// only the flesh is new. Broad shoulders, narrow waist. `props[6]` (muscle) says "drawn from this table", see `bodies::hero`.
pub const HERO: [BodyShape; 2] = [
    BodyShape {
        morph: Morph::Hero,
        props: [1.80, 0.5, 0.75, 0.52, 1.02, 1.0, 0.90],
        eye: 1.68,
        mass_kg: 80.0,
        shoulder_k: 1.0,
        torso: [
            Row(86.0, 17.0, 10.4, 11.6),
            Row(92.6, 17.4, 10.8, 12.6),
            Row(97.5, 16.5, 10.6, 11.8),
            Row(101.6, 15.5, 10.5, 11.0),
            Row(104.9, 15.1, 10.4, 10.8),
            Row(109.0, 14.9, 10.4, 10.8),
            Row(119.6, 16.8, 11.4, 11.6),
            Row(135.1, 20.0, 12.4, 12.6),
            Row(140.7, 20.2, 11.6, 12.6),
            Row(144.0, 19.2, 10.4, 12.0),
            Row(147.0, 17.0, 9.1, 11.0),
            Row(149.8, 13.8, 7.8, 9.8),
            Row(152.6, 10.2, 6.8, 8.4),
            Row(155.2, 7.4, 6.2, 7.0),
            Row(157.9, 6.0, 5.9, 6.0),
            Row(162.1, 5.8, 5.8, 5.8),
        ],
        leg: [
            Row(79.5, 9.0, 9.6, 10.2),
            Row(68.5, 8.6, 9.2, 9.4),
            Row(55.4, 7.3, 8.0, 7.6),
            Row(49.1, 6.7, 7.7, 6.7),
            Row(44.0, 6.5, 7.1, 7.0),
            Row(36.2, 6.8, 6.6, 8.4),
            Row(28.2, 6.5, 6.3, 7.2),
            Row(27.6, 5.7, 5.5, 6.3),
            Row(18.0, 5.0, 5.0, 5.7),
            Row(10.4, 4.9, 5.3, 6.1),
            Row(8.1, 5.1, 10.8, 6.6),
            Row(5.6, 5.6, 17.2, 7.1),
            Row(2.8, 5.9, 20.8, 7.5),
            Row(2.6, 6.3, 21.5, 7.9),
            Row(0.0, 6.2, 21.3, 7.8),
        ],
        leg_out: 0.5,
        arm: [6.9, 6.8, 6.3, 5.8, 5.2, 5.2, 5.6, 5.3, 4.5, 4.1, 4.3],
    },
    BodyShape {
        morph: Morph::Hero,
        props: [1.80, 0.5, 0.45, 0.535, 1.02, 0.98, 0.90],
        eye: 1.68,
        mass_kg: 70.0,
        shoulder_k: 1.0,
        torso: [
            Row(89.3, 16.8, 9.6, 11.6),
            Row(95.5, 17.4, 10.0, 12.8),
            Row(100.3, 16.8, 9.8, 12.0),
            Row(104.2, 14.8, 9.4, 10.8),
            Row(107.3, 13.4, 9.0, 9.9),
            Row(111.2, 12.5, 8.8, 9.4),
            Row(121.4, 14.0, 10.2, 9.8),
            Row(136.2, 17.7, 12.2, 10.8),
            Row(141.5, 18.0, 10.6, 10.9),
            Row(144.7, 17.2, 9.1, 10.4),
            Row(147.5, 15.3, 8.0, 9.6),
            Row(150.3, 12.2, 6.9, 8.6),
            Row(152.9, 8.8, 6.0, 7.4),
            Row(155.4, 6.2, 5.3, 6.0),
            Row(157.9, 5.0, 4.9, 5.0),
            Row(162.0, 4.8, 4.8, 4.8),
        ],
        leg: [
            Row(82.8, 8.8, 9.2, 10.2),
            Row(70.5, 8.3, 8.7, 9.2),
            Row(56.6, 6.9, 7.5, 7.2),
            Row(50.4, 6.1, 7.0, 6.1),
            Row(45.2, 5.9, 6.5, 6.5),
            Row(37.0, 6.2, 6.0, 7.8),
            Row(28.4, 6.0, 5.8, 6.7),
            Row(27.8, 5.2, 5.0, 5.8),
            Row(18.0, 4.5, 4.6, 5.2),
            Row(10.4, 4.4, 4.8, 5.6),
            Row(8.0, 4.7, 10.2, 6.2),
            Row(5.6, 5.1, 16.4, 6.7),
            Row(2.8, 5.4, 20.0, 7.1),
            Row(2.6, 5.8, 20.7, 7.5),
            Row(0.0, 5.7, 20.5, 7.4),
        ],
        leg_out: 0.4,
        arm: [5.9, 5.8, 5.3, 4.8, 4.3, 4.3, 4.6, 4.4, 3.7, 3.4, 3.6],
    },
];
