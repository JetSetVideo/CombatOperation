//! Robot boss part ids (wave 5, D7 — GOLIATH in mission 11). Pure vocabulary, additive to the frozen core.
//!
//! Writers of robot state: CHAR5 (`plugins/robot.rs`: model, plate/limb loss from damage), TACTICS4 (boss AI and
//! phases read the parts). Damage reaches the robot through the normal ballistics path: the robot wears a
//! `HitboxSet` of ordinary `BodyPart`s and `RobotPart::from_body_part` maps a hit to the part it struck
//! (plates are checked first by CHAR5: a plate covers its limb until it falls off).
use crate::BodyPart;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RobotPart {
    /// Sensor head (weak point once its plate is gone).
    Head,
    Torso,
    /// Reactor core in the chest: destroying it ends the fight.
    Core,
    Pelvis,
    ArmL,
    ArmR,
    LegL,
    LegR,
    // Armour plates: absorb damage, fall off at 0 hp, then expose the part beneath.
    PlateHead,
    PlateChest,
    PlateBack,
    PlateShoulderL,
    PlateShoulderR,
    PlateThighL,
    PlateThighR,
}

impl RobotPart {
    pub const COUNT: usize = 15;
    pub const ALL: [RobotPart; Self::COUNT] = {
        use RobotPart::*;
        [Head, Torso, Core, Pelvis, ArmL, ArmR, LegL, LegR, PlateHead, PlateChest, PlateBack, PlateShoulderL, PlateShoulderR, PlateThighL, PlateThighR]
    };

    pub fn is_plate(self) -> bool {
        use RobotPart::*;
        matches!(self, PlateHead | PlateChest | PlateBack | PlateShoulderL | PlateShoulderR | PlateThighL | PlateThighR)
    }

    /// Limbs can be shot off: arm off = that weapon is lost, leg off = the robot crawls.
    pub fn is_limb(self) -> bool {
        matches!(self, RobotPart::ArmL | RobotPart::ArmR | RobotPart::LegL | RobotPart::LegR)
    }

    /// The part a plate protects (None for non-plates).
    pub fn covers(self) -> Option<RobotPart> {
        use RobotPart::*;
        Some(match self {
            PlateHead => Head,
            PlateChest => Core,
            PlateBack => Torso,
            PlateShoulderL => ArmL,
            PlateShoulderR => ArmR,
            PlateThighL => LegL,
            PlateThighR => LegR,
            _ => return None,
        })
    }

    /// Default hit points (CHAR5/TACTICS4 tune; documented here so the HUD boss bar can sum them).
    pub fn base_hp(self) -> f32 {
        use RobotPart::*;
        match self {
            Head => 120.0,
            Torso => 600.0,
            Core => 300.0,
            Pelvis => 400.0,
            ArmL | ArmR => 220.0,
            LegL | LegR => 280.0,
            PlateHead => 80.0,
            PlateChest | PlateBack => 200.0,
            PlateShoulderL | PlateShoulderR | PlateThighL | PlateThighR => 120.0,
        }
    }

    /// Structural part struck by a ballistic hit on this human-layout hit box (plates resolved by CHAR5).
    pub fn from_body_part(p: BodyPart) -> RobotPart {
        use BodyPart as B;
        match p {
            B::Head | B::Neck => RobotPart::Head,
            B::Heart | B::Chest => RobotPart::Core,
            B::Abdomen | B::UpperBack | B::MiddleBack | B::LowerBack => RobotPart::Torso,
            B::Hips | B::Groin | B::Buttocks => RobotPart::Pelvis,
            B::ShoulderL | B::UpperArmL | B::ElbowL | B::LowerArmL | B::HandL | B::FingersL => RobotPart::ArmL,
            B::ShoulderR | B::UpperArmR | B::ElbowR | B::LowerArmR | B::HandR | B::FingersR => RobotPart::ArmR,
            B::UpperLegFrontL | B::UpperLegBackL | B::KneeL | B::LowerLegFrontL | B::LowerLegBackL | B::AnkleL | B::FootL | B::ToesL => RobotPart::LegL,
            B::UpperLegFrontR | B::UpperLegBackR | B::KneeR | B::LowerLegFrontR | B::LowerLegBackR | B::AnkleR | B::FootR | B::ToesR => RobotPart::LegR,
        }
    }

    /// The plate that covers this structural part, if any.
    pub fn plate(self) -> Option<RobotPart> {
        RobotPart::ALL.into_iter().find(|p| p.covers() == Some(self))
    }

    pub fn index(self) -> usize {
        RobotPart::ALL.iter().position(|&p| p == self).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_body_part_maps_and_every_plate_covers_one_structure() {
        for p in BodyPart::ALL {
            assert!(!RobotPart::from_body_part(p).is_plate());
        }
        let plates: Vec<_> = RobotPart::ALL.into_iter().filter(|p| p.is_plate()).collect();
        assert_eq!(plates.len(), 7);
        for p in plates {
            let c = p.covers().unwrap();
            assert!(!c.is_plate());
            assert_eq!(c.plate(), Some(p));
        }
        assert_eq!(RobotPart::ALL.iter().filter(|p| p.is_limb()).count(), 4);
        for (i, p) in RobotPart::ALL.iter().enumerate() {
            assert_eq!(p.index(), i);
            assert!(p.base_hp() > 0.0);
        }
    }
}
