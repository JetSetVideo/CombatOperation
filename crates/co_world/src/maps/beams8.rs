//! Wave 8, lane LIGHT. Where searchlights stand and what they sweep, per level. The law is `co_ai::beam`, the game side `plugins/beams.rs`.
//! They burn at night and in twilight only: by day (M0, M3 without `--night`) the head stands still and dark.
use co_core::Vec3;

/// Levels with a searchlight.
pub const LEVELS: [u32; 7] = [0, 1, 3, 5, 7, 8, 11];

#[derive(Clone, Debug, PartialEq)]
pub struct BeamDef {
    /// Lens at both ends of the rail (twice the same = it stands).
    pub rail: [Vec3; 2],
    pub rail_s: f32,
    /// Ground points in order and the seconds it hesitates there.
    pub stops: Vec<(Vec3, f32)>,
    /// Goal speed, degrees per second.
    pub speed_deg: f32,
    pub phase_s: f32,
    /// Half angle of the light, degrees; full light inside 60 %.
    pub half_deg: f32,
    pub range: f32,
    pub color: [f32; 3],
    /// Lumens of the drawn spot.
    pub lumens: f32,
    /// The level already has a light here: the searchlight takes it over with its lamp and its wire.
    pub takes: Option<Vec3>,
    /// Without `takes`: hang it on the level's light switch, so generator, cable and switch put it out.
    pub wired: bool,
    /// Index in `LevelDef::bots` of the man who turns it; None = a motor.
    pub operator: Option<usize>,
}

impl BeamDef {
    /// (direction, inner, outer half angle in radians)
    pub fn cone(&self, dir: Vec3) -> (Vec3, f32, f32) {
        let o = self.half_deg.to_radians();
        (dir, o * 0.6, o)
    }
}

fn at(p: Vec3, stops: &[([f32; 3], f32)]) -> BeamDef {
    BeamDef {
        rail: [p; 2],
        rail_s: 0.0,
        stops: stops.iter().map(|(q, s)| (Vec3::from_array(*q), *s)).collect(),
        speed_deg: 9.0,
        phase_s: 0.0,
        half_deg: 5.0,
        range: 200.0,
        // the night page keeps the HUE of a light, not its strength (cel bands): white reads as moonlight, straw as a lamp
        color: [1.0, 0.80, 0.45],
        lumens: 9.0e6,
        takes: None,
        wired: false,
        operator: None,
    }
}

pub fn beams(level: u32) -> Vec<BeamDef> {
    let v = Vec3::new;
    match level {
        // the sniper turns the lamp of the test tower
        0 => vec![BeamDef { wired: true, operator: Some(3), ..at(v(5.2, 8.1, -44.4), &[([-9.0, 0.0, -10.0], 1.0), ([2.0, 0.0, -4.0], 0.4), ([12.0, 0.0, -14.0], 1.0)]) }],
        // carbon arc on the wall-walk
        1 => vec![BeamDef { takes: Some(v(33.0, 14.5, -68.0)), ..at(v(33.0, 14.5, -68.0), &[([30.0, 6.0, -28.0], 1.5), ([15.5, 6.0, -45.0], 1.5)]) }],
        // the guard tower at the gate looks into the compound
        3 => vec![BeamDef { wired: true, operator: Some(0), ..at(v(9.4, 7.2, 12.1), &[([-14.0, 0.0, -10.0], 1.0), ([10.0, 0.0, -16.0], 0.3), ([32.0, 0.0, -12.0], 1.0)]) }],
        // border towers: the death strip, one after the other
        5 => vec![
            BeamDef { wired: true, half_deg: 3.5, speed_deg: 12.0, ..at(v(-36.0, 11.65, -94.6), &[([-30.0, 0.0, -80.0], 1.5), ([18.0, 0.0, -80.0], 0.5)]) },
            BeamDef { wired: true, half_deg: 3.5, speed_deg: 11.0, ..at(v(30.0, 11.65, -96.6), &[([26.0, 0.0, -80.0], 1.5), ([-22.0, 0.0, -80.0], 0.5)]) },
        ],
        // both watchtowers, truck battery and all, on the compound's generator
        7 => vec![
            BeamDef { takes: Some(v(-30.0, 8.2, -5.0)), operator: Some(3), half_deg: 3.5, ..at(v(-30.0, 7.4, -6.8), &[([2.0, 0.0, -24.0], 1.0), ([-22.0, 0.0, -27.0], 1.0)]) },
            BeamDef { takes: Some(v(30.0, 8.2, -60.0)), operator: Some(4), half_deg: 3.5, ..at(v(30.0, 7.4, -61.8), &[([26.0, 0.0, -78.0], 1.5), ([-1.0, 0.0, -79.0], 0.2)]) },
        ],
        // police helicopter over the back of the roof
        8 => vec![BeamDef { half_deg: 3.0, speed_deg: 13.0, ..at(v(-30.9, 32.0, -63.8), &[([-16.0, 18.0, -12.0], 1.2), ([16.0, 18.0, -39.0], 1.2)]) }],
        // LED heads on the two side walls of the proving pit, half a round apart
        11 => vec![
            BeamDef { rail: [v(-36.2, 9.0, -22.0), v(-36.2, 9.0, -54.0)], rail_s: 11.0, wired: true, color: [0.70, 0.86, 1.0], ..at(Vec3::ZERO, &[([-23.4, 0.0, -24.0], 0.8), ([-12.0, 0.0, -38.0], 0.3), ([-23.4, 0.0, -50.0], 0.8)]) },
            BeamDef { rail: [v(36.2, 9.0, -50.0), v(36.2, 9.0, -22.0)], rail_s: 11.0, wired: true, color: [0.70, 0.86, 1.0], ..at(Vec3::ZERO, &[([12.0, 0.0, -48.0], 0.8), ([-2.0, 0.0, -38.0], 0.3), ([12.0, 0.0, -26.0], 0.8)]) },
        ]
        .into_iter()
        .map(|b| BeamDef { rail_s: 11.0, ..b })
        .collect(),
        _ => vec![],
    }
}
