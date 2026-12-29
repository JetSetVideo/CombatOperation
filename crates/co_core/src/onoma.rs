//! Drawn sound (row G1, council LETTER-1 to -14). The game has no audio: a sound is a word, and its size is what the ear would
//! get. Pure and heap-free; lanes send a `SoundCue`, lane FX turns it into letters with the laws below.
//!   * `words.rs`  voices, families, spelling: `BL(A)M`, only the bracket grows; `table.rs` the word lists by era
//!   * `growth.rs` letters in time: attack, held letters, tail, exit
//!   * `law.rs`    size from loudness, distance and quiet; the noise floor; the bomb; repeats
//!   * `budget.rs` three voices, 7 words, 96 letters
use crate::MaterialId;

pub mod budget;
pub mod growth;
pub mod law;
pub mod table;
pub mod words;
pub use budget::{admit, area_fit, Admit, Live};
pub use growth::{profile, Lettering};
pub use law::*;
pub use table::*;
pub use words::*;

/// What made the sound. A lane that needs another one asks PARENT.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CueId {
    Step,
    Land,
    Casing,
    Shot,
    Blast,
    Glass,
    Metal,
    Drum,
    Rope,
    Liquid,
    Hiss,
    Flame,
    Wind,
    Tick,
    Shout,
    Growl,
    Bark,
    Bite,
    Knife,
    Fall,
    Machine,
    // ---- gate 6.1 (FX)
    /// Finger on the lips: SHHH.
    Hush,
    /// Something big breaks up: vehicle, shelf, glass roof: CRASH.
    Crash,
    /// Torn metal or wood: SHRACK.
    Tear,
    /// A bubble bursts: BLOOP.
    Bubble,
    /// Suppressed shot, dart.
    SoftShot,
    /// A round passes close to the agent.
    Near,
    Ricochet,
    /// Bullet into wood, stone, earth.
    Thud,
    /// The agent's hit on a body / a hit on the agent.
    BodyHit,
    Hurt,
    Door,
    Kick,
    /// Robot, boss.
    Menace,
    /// Magazine, small gear.
    Small,
    /// Glass underfoot.
    Crunch,
    /// Drop of water.
    Drip,
    Asleep,
}

/// What a foot, a casing or a drum lands on (footfall data, not a `MaterialId`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Surface {
    PackedSnow,
    FreshSnow,
    Ice,
    #[default]
    Stone,
    Wood,
    Metal,
    Gravel,
    Sand,
    Mud,
    Grass,
    Leaves,
    Carpet,
    Water,
    Glass,
}

impl Surface {
    pub const ALL: [Surface; 14] = {
        use Surface::*;
        [PackedSnow, FreshSnow, Ice, Stone, Wood, Metal, Gravel, Sand, Mud, Grass, Leaves, Carpet, Water, Glass]
    };
    /// From a solid's material and tag ("snow", "carpet", "ballast"... win over the material).
    pub fn of(material: MaterialId, tag: &str) -> Surface {
        use MaterialId as M;
        let has = |w: &str| tag.contains(w);
        if has("snow") {
            return Surface::PackedSnow;
        }
        if has("carpet") || has("rug") {
            return Surface::Carpet;
        }
        if has("ballast") || has("gravel") || has("shingle") {
            return Surface::Gravel;
        }
        if has("grass") || has("lawn") {
            return Surface::Grass;
        }
        match material {
            M::Wood | M::Plywood => Surface::Wood,
            M::Steel | M::SheetMetal => Surface::Metal,
            M::Sand => Surface::Sand,
            M::Dirt => Surface::Mud,
            M::Fabric => Surface::Carpet,
            M::Water => Surface::Water,
            M::Ice => Surface::Ice,
            M::Glass => Surface::Glass,
            _ => Surface::Stone,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_win_over_material() {
        assert_eq!(Surface::of(MaterialId::Dirt, "snow bank"), Surface::PackedSnow);
        assert_eq!(Surface::of(MaterialId::Wood, "red carpet"), Surface::Carpet);
        assert_eq!((Surface::of(MaterialId::Steel, "deck"), Surface::of(MaterialId::Concrete, "")), (Surface::Metal, Surface::Stone));
    }
}
