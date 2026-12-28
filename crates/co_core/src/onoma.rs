//! Drawn sound: the vocabulary shared by the lanes that ASK for a word (gate 6.0). Lanes send a `SoundCue`; only lane FX
//! turns it into letters (gate 6.1: `grow(cue, era, env, seed) -> Word` goes here).
use crate::MaterialId;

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
