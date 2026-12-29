//! Every player action the game can bind. One action per `PlayerIntent` field
//! (move_axis = 4 directions, look_delta = 4 directions + raw mouse, weapon_slot =
//! 5 slots, weapon_cycle = next/prev, lean = left/right) plus `Help` (F1 overlay).
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Action {
    MoveForward,
    MoveBack,
    MoveLeft,
    MoveRight,
    LookUp,
    LookDown,
    LookLeft,
    LookRight,
    Fire,
    Aim,
    Sprint,
    Sneak,
    Crouch,
    Prone,
    Jump,
    Reload,
    Interact,
    Slot1,
    Slot2,
    Slot3,
    Slot4,
    Slot5,
    WeaponNext,
    WeaponPrev,
    LeanLeft,
    LeanRight,
    Thermal,
    NightVision,
    ShoulderSwap,
    Map,
    Kick,
    Pause,
    Help,
}

/// Groups for the settings screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Movement,
    Look,
    Combat,
    Weapons,
    Gear,
    System,
}

impl Action {
    pub const ALL: [Action; 33] = [
        Action::MoveForward,
        Action::MoveBack,
        Action::MoveLeft,
        Action::MoveRight,
        Action::LookUp,
        Action::LookDown,
        Action::LookLeft,
        Action::LookRight,
        Action::Fire,
        Action::Aim,
        Action::Sprint,
        Action::Sneak,
        Action::Crouch,
        Action::Prone,
        Action::Jump,
        Action::Reload,
        Action::Interact,
        Action::Slot1,
        Action::Slot2,
        Action::Slot3,
        Action::Slot4,
        Action::Slot5,
        Action::WeaponNext,
        Action::WeaponPrev,
        Action::LeanLeft,
        Action::LeanRight,
        Action::Thermal,
        Action::NightVision,
        Action::ShoulderSwap,
        Action::Map,
        Action::Kick,
        Action::Pause,
        Action::Help,
    ];

    pub fn index(self) -> usize {
        Action::ALL.iter().position(|a| *a == self).unwrap_or(0)
    }

    /// Label on the settings screen (comic caps).
    pub fn label(self) -> &'static str {
        match self {
            Action::MoveForward => "MOVE FORWARD",
            Action::MoveBack => "MOVE BACK",
            Action::MoveLeft => "STRAFE LEFT",
            Action::MoveRight => "STRAFE RIGHT",
            Action::LookUp => "LOOK UP",
            Action::LookDown => "LOOK DOWN",
            Action::LookLeft => "LOOK LEFT",
            Action::LookRight => "LOOK RIGHT",
            Action::Fire => "FIRE",
            Action::Aim => "AIM",
            Action::Sprint => "SPRINT",
            Action::Sneak => "SNEAK",
            Action::Crouch => "CROUCH",
            Action::Prone => "PRONE",
            Action::Jump => "JUMP",
            Action::Reload => "RELOAD",
            Action::Interact => "INTERACT",
            Action::Slot1 => "WEAPON 1",
            Action::Slot2 => "WEAPON 2",
            Action::Slot3 => "WEAPON 3",
            Action::Slot4 => "WEAPON 4",
            Action::Slot5 => "WEAPON 5",
            Action::WeaponNext => "NEXT WEAPON",
            Action::WeaponPrev => "PREV WEAPON",
            Action::LeanLeft => "LEAN LEFT",
            Action::LeanRight => "LEAN RIGHT",
            Action::Thermal => "THERMAL",
            Action::NightVision => "NIGHT VISION",
            Action::ShoulderSwap => "SWAP SHOULDER",
            Action::Map => "MAP",
            Action::Kick => "KICK",
            Action::Pause => "PAUSE / SETTINGS",
            Action::Help => "CONTROLS HELP",
        }
    }

    pub fn category(self) -> Category {
        use Action::*;
        match self {
            MoveForward | MoveBack | MoveLeft | MoveRight | Sprint | Sneak | Crouch | Prone | Jump => Category::Movement,
            LookUp | LookDown | LookLeft | LookRight | ShoulderSwap => Category::Look,
            Fire | Aim | Reload | Kick | LeanLeft | LeanRight => Category::Combat,
            Slot1 | Slot2 | Slot3 | Slot4 | Slot5 | WeaponNext | WeaponPrev => Category::Weapons,
            Interact | Thermal | NightVision | Map => Category::Gear,
            Pause | Help => Category::System,
        }
    }

    /// Analog actions read a 0..1 strength (sticks, triggers); the rest are digital.
    pub fn is_analog(self) -> bool {
        matches!(
            self,
            Action::MoveForward | Action::MoveBack | Action::MoveLeft | Action::MoveRight | Action::LookUp | Action::LookDown | Action::LookLeft | Action::LookRight
        )
    }

    /// Must have a gamepad binding in every preset (the game is fully playable on a pad).
    /// Direct slots / previous weapon / F1 help are keyboard conveniences: the pad cycles
    /// weapons with `WeaponNext` and reads controls from the settings screen.
    /// `NightVision` too: the pad has ONE goggles button (`Thermal`), which cycles off, night vision, thermal.
    pub fn pad_required(self) -> bool {
        !matches!(self, Action::Slot1 | Action::Slot2 | Action::Slot3 | Action::Slot4 | Action::Slot5 | Action::WeaponPrev | Action::Help | Action::NightVision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_is_complete_and_unique() {
        let mut v = Action::ALL.to_vec();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), Action::ALL.len());
        for (i, a) in Action::ALL.iter().enumerate() {
            assert_eq!(a.index(), i);
            assert!(!a.label().is_empty());
        }
    }
}
