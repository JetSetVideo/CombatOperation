//! Body parts with their own hit box. The skeleton/capsule placement lives in
//! `co_body`; this file only names the parts and their gameplay meaning.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    Center,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BodyRegion {
    Head,
    Torso,
    Pelvis,
    Arm,
    Leg,
}

/// Every hit-boxed part. Paired parts carry their side in the variant so the
/// enum stays `Copy` + table-indexable (`as usize`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum BodyPart {
    Head,
    Neck,
    Chest,
    Heart,
    Abdomen,
    UpperBack,
    MiddleBack,
    LowerBack,
    Hips,
    Groin,
    Buttocks,
    ShoulderL,
    ShoulderR,
    UpperArmL,
    UpperArmR,
    ElbowL,
    ElbowR,
    LowerArmL,
    LowerArmR,
    HandL,
    HandR,
    FingersL,
    FingersR,
    UpperLegFrontL,
    UpperLegFrontR,
    UpperLegBackL,
    UpperLegBackR,
    KneeL,
    KneeR,
    LowerLegFrontL,
    LowerLegFrontR,
    LowerLegBackL,
    LowerLegBackR,
    AnkleL,
    AnkleR,
    FootL,
    FootR,
    ToesL,
    ToesR,
}

impl BodyPart {
    pub const COUNT: usize = 39;
    pub const ALL: [BodyPart; Self::COUNT] = {
        use BodyPart::*;
        [
            Head, Neck, Chest, Heart, Abdomen, UpperBack, MiddleBack, LowerBack, Hips, Groin, Buttocks,
            ShoulderL, ShoulderR, UpperArmL, UpperArmR, ElbowL, ElbowR, LowerArmL, LowerArmR, HandL,
            HandR, FingersL, FingersR, UpperLegFrontL, UpperLegFrontR, UpperLegBackL, UpperLegBackR,
            KneeL, KneeR, LowerLegFrontL, LowerLegFrontR, LowerLegBackL, LowerLegBackR, AnkleL, AnkleR,
            FootL, FootR, ToesL, ToesR,
        ]
    };

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn side(self) -> Side {
        let n = format!("{self:?}");
        if n.ends_with('L') && n != "Heart" {
            Side::Left
        } else if n.ends_with('R') {
            Side::Right
        } else {
            Side::Center
        }
    }

    pub fn region(self) -> BodyRegion {
        use BodyPart::*;
        match self {
            Head | Neck => BodyRegion::Head,
            Chest | Heart | Abdomen | UpperBack | MiddleBack | LowerBack => BodyRegion::Torso,
            Hips | Groin | Buttocks => BodyRegion::Pelvis,
            ShoulderL | ShoulderR | UpperArmL | UpperArmR | ElbowL | ElbowR | LowerArmL | LowerArmR
            | HandL | HandR | FingersL | FingersR => BodyRegion::Arm,
            _ => BodyRegion::Leg,
        }
    }

    /// Damage multiplier applied to a projectile's delivered damage.
    /// Tunable by the combat lane through `co_combat`, this is the default table.
    pub fn damage_multiplier(self) -> f32 {
        use BodyPart::*;
        match self {
            Head => 4.0,
            Neck => 2.5,
            Heart => 3.0,
            Chest | UpperBack => 1.25,
            Abdomen | MiddleBack | LowerBack => 1.1,
            Groin => 1.6,
            Hips | Buttocks => 0.9,
            ShoulderL | ShoulderR => 0.8,
            UpperArmL | UpperArmR | LowerArmL | LowerArmR | ElbowL | ElbowR => 0.6,
            HandL | HandR | FingersL | FingersR => 0.4,
            UpperLegFrontL | UpperLegFrontR | UpperLegBackL | UpperLegBackR => 0.75,
            KneeL | KneeR => 0.7,
            LowerLegFrontL | LowerLegFrontR | LowerLegBackL | LowerLegBackR => 0.55,
            AnkleL | AnkleR | FootL | FootR | ToesL | ToesR => 0.4,
        }
    }

    /// True for hits that trigger the comic "headshot" panel sequence.
    pub fn is_headshot(self) -> bool {
        matches!(self, BodyPart::Head)
    }

    pub fn label(self) -> String {
        format!("{self:?}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_indexed_in_order() {
        for (i, p) in BodyPart::ALL.iter().enumerate() {
            assert_eq!(p.index(), i);
        }
    }
    #[test]
    fn sides() {
        assert_eq!(BodyPart::Heart.side(), Side::Center);
        assert_eq!(BodyPart::HandL.side(), Side::Left);
        assert_eq!(BodyPart::KneeR.side(), Side::Right);
        assert_eq!(BodyPart::Head.region(), BodyRegion::Head);
        assert_eq!(BodyPart::ToesL.region(), BodyRegion::Leg);
    }
}
