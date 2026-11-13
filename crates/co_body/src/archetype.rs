//! Character presets: silhouette (`Proportions`) per archetype and sex, plus
//! outfit hints per era (1950s .. 2010s). Pure data; the client rig turns the
//! hints into meshes/materials, the cloth module into coat tails / ties / hair.
use crate::Proportions;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sex {
    Male,
    Female,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Archetype {
    /// The player: lean, athletic, comic-hero proportions.
    Agent,
    Guard,
    Heavy,
    Officer,
    Sniper,
    Civilian,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Era {
    Fifties,
    Sixties,
    Seventies,
    Eighties,
    Nineties,
    TwoThousands,
    TwentyTens,
}

impl Era {
    pub fn from_year(y: u32) -> Self {
        match y {
            0..=1959 => Era::Fifties,
            1960..=1969 => Era::Sixties,
            1970..=1979 => Era::Seventies,
            1980..=1989 => Era::Eighties,
            1990..=1999 => Era::Nineties,
            2000..=2009 => Era::TwoThousands,
            _ => Era::TwentyTens,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Headgear {
    None,
    /// Steel/composite helmet with a rim.
    Helmet,
    /// Peaked cap (officers, guards).
    Cap,
    Beret,
    /// Brimmed hat (fedora/trilby).
    Fedora,
    /// Knit cap.
    Beanie,
    /// Soft wide-brim field hat.
    Boonie,
    /// Cloth cap with a short peak (1950s-70s workers).
    FlatCap,
    /// Baseball cap.
    BallCap,
    /// Round work hard hat with a full brim.
    HardHat,
    /// Hood up (robe / smock).
    Hood,
    /// Knotted head band.
    Bandana,
    /// Schirmmuetze: flat wide crown raised at the front, cloth band (accent colour), black visor
    /// (CHAR3: 1972 Volkspolizei / Transportpolizei).
    PeakedCap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Jacket {
    Suit,
    FieldJacket,
    Trenchcoat,
    Sweater,
    Leather,
    /// Plate-carrier / tactical vest over a shirt.
    TacticalVest,
    Shirt,
    /// Sleeveless cocktail-dress bodice (skirt via `Lower::Skirt`).
    Dress,
    /// One-piece work overalls (trousers in the jacket colour).
    Overalls,
    /// Hooded sweatshirt with a front pocket.
    Hoodie,
    /// Close-fitting roll neck (catsuit with matching trousers).
    Turtleneck,
    /// Hip-length hooded smock / rain jacket.
    Parka,
    /// Knit polo / softshell shirt.
    Polo,
    /// Ankle-length hooded robe (djellaba).
    Robe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HairStyle {
    Bald,
    Crew,
    Slick,
    Short,
    /// Ponytail chain (cloth sim).
    Ponytail,
    /// Long loose strands (cloth sim).
    Long,
    /// Hair gathered in a chignon at the back of the head.
    Bun,
}

/// What the rig should dress the body in. Colours are linear-ish sRGB triples.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutfitHint {
    pub headgear: Headgear,
    pub jacket: Jacket,
    pub hair: HairStyle,
    /// Long coat tails simulated as cloth chains.
    pub coat_tails: bool,
    pub tie: bool,
    pub scarf: bool,
    pub vest: bool,
    pub gloves: bool,
    pub jacket_rgb: [f32; 3],
    pub trousers_rgb: [f32; 3],
    pub boots_rgb: [f32; 3],
    pub hair_rgb: [f32; 3],
    /// Tie/scarf/beret/armband accent.
    pub accent_rgb: [f32; 3],
    pub headgear_rgb: [f32; 3],
    /// Wave 2 wardrobe (CHAR2): legs, sleeves, footwear, camouflage and small extras.
    pub lower: crate::wardrobe::Lower,
    pub sleeves: crate::wardrobe::Sleeves,
    pub feet: crate::wardrobe::Feet,
    pub camo: crate::wardrobe::Camo,
    /// Camouflage pattern colours (stripes / blotches) over `jacket_rgb`.
    pub camo_rgb: [[f32; 3]; 2],
    /// Shirt front / collar under the jacket.
    pub shirt_rgb: [f32; 3],
    pub bow_tie: bool,
    /// Hood hanging down the back (hoodie, smock, robe).
    pub hood: bool,
    pub shoulder_pads: bool,
    pub sunglasses: bool,
    pub moustache: bool,
    pub necklace: bool,
    /// Patch pockets (shirt chest pockets, cargo thigh pockets).
    pub pockets: bool,
    /// Wardrobe look code (`wardrobe::look_name`): mission * 10 + role, 900 + era for the fallback.
    pub look: u16,
}

const BLACK: [f32; 3] = [0.07, 0.065, 0.07];
const BROWN_BOOT: [f32; 3] = [0.22, 0.13, 0.07];
const HAIR: [[f32; 3]; 5] = [[0.10, 0.07, 0.05], [0.35, 0.22, 0.10], [0.62, 0.46, 0.22], [0.05, 0.05, 0.06], [0.48, 0.16, 0.08]];

impl Archetype {
    pub const ALL: [Archetype; 6] =
        [Archetype::Agent, Archetype::Guard, Archetype::Heavy, Archetype::Officer, Archetype::Sniper, Archetype::Civilian];

    /// Silhouette preset. Female variants: shorter, narrower shoulders, longer legs.
    pub fn proportions(self, sex: Sex) -> Proportions {
        let mut p = match self {
            Archetype::Agent => Proportions { height: 1.84, build: 0.45, shoulder_width: 0.75, leg_ratio: 0.52, arm_ratio: 1.02, head_scale: 1.0, muscle: 0.75 },
            Archetype::Guard => Proportions { height: 1.80, build: 0.55, shoulder_width: 0.55, leg_ratio: 0.50, arm_ratio: 1.0, head_scale: 1.03, muscle: 0.5 },
            Archetype::Heavy => Proportions { height: 1.90, build: 0.95, shoulder_width: 0.95, leg_ratio: 0.48, arm_ratio: 1.04, head_scale: 0.95, muscle: 0.85 },
            Archetype::Officer => Proportions { height: 1.78, build: 0.4, shoulder_width: 0.45, leg_ratio: 0.50, arm_ratio: 0.99, head_scale: 1.05, muscle: 0.3 },
            Archetype::Sniper => Proportions { height: 1.76, build: 0.2, shoulder_width: 0.4, leg_ratio: 0.51, arm_ratio: 1.03, head_scale: 1.0, muscle: 0.45 },
            Archetype::Civilian => Proportions { height: 1.74, build: 0.5, shoulder_width: 0.4, leg_ratio: 0.49, arm_ratio: 0.98, head_scale: 1.06, muscle: 0.2 },
        };
        if sex == Sex::Female {
            p.height *= 0.93;
            p.shoulder_width *= 0.6;
            p.build *= 0.8;
            p.leg_ratio = (p.leg_ratio + 0.015).min(0.55);
            p.muscle *= 0.8;
            p.head_scale *= 0.98;
        }
        p
    }

    /// Deterministic pick from a spawner's silhouette + a seed (spawn index).
    pub fn pick(height: f32, build: f32, seed: u32) -> (Archetype, Sex) {
        let sex = if seed % 5 == 3 { Sex::Female } else { Sex::Male };
        let a = if build >= 0.75 {
            Archetype::Heavy
        } else {
            match seed % 4 {
                0 => Archetype::Guard,
                1 => Archetype::Officer,
                2 if height < 1.78 => Archetype::Sniper,
                2 => Archetype::Guard,
                _ => {
                    if build <= 0.01 {
                        Archetype::Civilian
                    } else {
                        Archetype::Sniper
                    }
                }
            }
        };
        (a, sex)
    }

    /// Shared rule (BODY rig + MOTION) for an actor spawned with only a
    /// `NeedsRig { height, build }`: player = male Agent, bots = `pick(..)`;
    /// the archetype preset gives shoulders/legs/arms/head/muscle and the
    /// spawner's height/build are kept (females 0.95x height).
    pub fn derive(height: f32, build: f32, seed: u32, is_player: bool) -> (Archetype, Sex, Proportions) {
        let (a, sex) = if is_player { (Archetype::Agent, Sex::Male) } else { Archetype::pick(height, build, seed) };
        let mut p = a.proportions(sex);
        p.height = height * if sex == Sex::Female { 0.95 } else { 1.0 };
        p.build = build.clamp(0.0, 1.0);
        (a, sex, p)
    }

    /// `derive` that honours a spawner's casting preset (`NeedsRig.archetype`):
    /// `Some((a, sex))` -> that preset's silhouette with the spawner's height and
    /// build kept as given (the spawner already chose a height for that sex);
    /// `None` -> exactly `derive(..)`. BODY rig and MOTION must both use this.
    pub fn derive_cast(height: f32, build: f32, cast: Option<(Archetype, Sex)>, seed: u32, is_player: bool) -> (Archetype, Sex, Proportions) {
        match cast {
            Some((a, sex)) => {
                let mut p = a.proportions(sex);
                p.height = height;
                p.build = build.clamp(0.0, 1.0);
                (a, sex, p)
            }
            None => Self::derive(height, build, seed, is_player),
        }
    }

    /// Outfit for this archetype in a given year (mission era).
    pub fn outfit(self, sex: Sex, year: u32, seed: u32) -> OutfitHint {
        let era = Era::from_year(year);
        let modern = era >= Era::Nineties;
        let hair_rgb = HAIR[(seed as usize) % HAIR.len()];
        let fem_hair = if seed % 2 == 0 { HairStyle::Ponytail } else { HairStyle::Long };
        let hair = |male: HairStyle| if sex == Sex::Female { fem_hair } else { male };
        let base = OutfitHint {
            headgear: Headgear::None,
            jacket: Jacket::FieldJacket,
            hair: hair(HairStyle::Short),
            coat_tails: false,
            tie: false,
            scarf: false,
            vest: false,
            gloves: false,
            jacket_rgb: [0.30, 0.34, 0.24],
            trousers_rgb: [0.22, 0.24, 0.18],
            boots_rgb: BLACK,
            hair_rgb,
            accent_rgb: [0.70, 0.12, 0.10],
            headgear_rgb: [0.25, 0.28, 0.20],
            lower: crate::wardrobe::Lower::Trousers,
            sleeves: crate::wardrobe::Sleeves::Long,
            feet: crate::wardrobe::Feet::Boots,
            camo: crate::wardrobe::Camo::None,
            camo_rgb: [[0.0; 3]; 2],
            shirt_rgb: [0.92, 0.90, 0.84],
            bow_tie: false,
            hood: false,
            shoulder_pads: false,
            sunglasses: false,
            moustache: false,
            necklace: false,
            pockets: false,
            look: 900 + era as u16,
        };
        match self {
            Archetype::Agent => {
                // XIII-ish: suit + tie in the 50s/60s, leather/turtleneck 70s/80s, tactical later.
                let (jacket, tie, jrgb, trgb) = match era {
                    Era::Fifties | Era::Sixties => (Jacket::Suit, true, [0.20, 0.24, 0.34], [0.16, 0.17, 0.22]),
                    Era::Seventies | Era::Eighties => (Jacket::Leather, false, [0.36, 0.22, 0.12], [0.24, 0.26, 0.32]),
                    _ => (Jacket::TacticalVest, false, [0.18, 0.20, 0.24], [0.20, 0.21, 0.24]),
                };
                OutfitHint {
                    jacket,
                    tie,
                    scarf: era == Era::Seventies,
                    hair: hair(if era == Era::Fifties { HairStyle::Slick } else { HairStyle::Short }),
                    headgear: if era == Era::Fifties { Headgear::Fedora } else { Headgear::None },
                    headgear_rgb: [0.20, 0.18, 0.16],
                    vest: modern,
                    gloves: modern,
                    jacket_rgb: jrgb,
                    trousers_rgb: trgb,
                    boots_rgb: if modern { BLACK } else { BROWN_BOOT },
                    accent_rgb: [0.72, 0.10, 0.08],
                    ..base
                }
            }
            Archetype::Guard => OutfitHint {
                headgear: if modern { Headgear::Cap } else { Headgear::Helmet },
                hair: hair(HairStyle::Crew),
                jacket: Jacket::FieldJacket,
                vest: modern,
                ..base
            },
            Archetype::Heavy => OutfitHint {
                headgear: Headgear::Helmet,
                hair: hair(HairStyle::Bald),
                jacket: if modern { Jacket::TacticalVest } else { Jacket::FieldJacket },
                vest: true,
                gloves: true,
                jacket_rgb: [0.26, 0.27, 0.22],
                trousers_rgb: [0.20, 0.20, 0.17],
                ..base
            },
            Archetype::Officer => OutfitHint {
                headgear: if era <= Era::Seventies { Headgear::Cap } else { Headgear::Beret },
                hair: hair(HairStyle::Slick),
                jacket: Jacket::Trenchcoat,
                coat_tails: true,
                tie: true,
                gloves: true,
                jacket_rgb: [0.34, 0.31, 0.22],
                trousers_rgb: [0.20, 0.19, 0.16],
                accent_rgb: [0.62, 0.08, 0.10],
                headgear_rgb: [0.24, 0.22, 0.17],
                boots_rgb: BLACK,
                ..base
            },
            Archetype::Sniper => OutfitHint {
                headgear: if era >= Era::Eighties { Headgear::Boonie } else { Headgear::Beanie },
                hair: hair(HairStyle::Short),
                jacket: Jacket::FieldJacket,
                scarf: true,
                jacket_rgb: [0.36, 0.33, 0.22],
                trousers_rgb: [0.28, 0.27, 0.18],
                accent_rgb: [0.30, 0.34, 0.22],
                headgear_rgb: [0.34, 0.32, 0.22],
                boots_rgb: BROWN_BOOT,
                ..base
            },
            Archetype::Civilian => OutfitHint {
                headgear: if era <= Era::Sixties { Headgear::Fedora } else { Headgear::None },
                hair: hair(if era == Era::Seventies { HairStyle::Long } else { HairStyle::Short }),
                jacket: if era <= Era::Sixties { Jacket::Suit } else if seed % 2 == 0 { Jacket::Sweater } else { Jacket::Shirt },
                tie: era <= Era::Sixties,
                jacket_rgb: [[0.55, 0.42, 0.30], [0.62, 0.58, 0.48], [0.30, 0.38, 0.52]][(seed % 3) as usize],
                trousers_rgb: [0.25, 0.24, 0.28],
                boots_rgb: BROWN_BOOT,
                accent_rgb: [0.20, 0.30, 0.55],
                headgear_rgb: [0.30, 0.26, 0.22],
                ..base
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_valid_and_distinct() {
        for a in Archetype::ALL {
            for s in [Sex::Male, Sex::Female] {
                let p = a.proportions(s);
                assert!((1.5..2.0).contains(&p.height), "{a:?} {s:?}");
                assert!((0.0..=1.0).contains(&p.build) && (0.0..=1.0).contains(&p.shoulder_width));
                assert!((0.45..=0.55).contains(&p.leg_ratio));
            }
            let m = a.proportions(Sex::Male);
            let f = a.proportions(Sex::Female);
            assert!(f.height < m.height && f.shoulder_width < m.shoulder_width);
        }
        assert!(Archetype::Heavy.proportions(Sex::Male).build > Archetype::Sniper.proportions(Sex::Male).build + 0.5);
    }

    #[test]
    fn era_buckets_and_outfits() {
        assert_eq!(Era::from_year(1955), Era::Fifties);
        assert_eq!(Era::from_year(1989), Era::Eighties);
        assert_eq!(Era::from_year(2010), Era::TwentyTens);
        assert_eq!(Archetype::Agent.outfit(Sex::Male, 1958, 0).jacket, Jacket::Suit);
        assert_eq!(Archetype::Agent.outfit(Sex::Male, 2008, 0).jacket, Jacket::TacticalVest);
        assert!(Archetype::Officer.outfit(Sex::Male, 1970, 0).coat_tails);
        assert_eq!(Archetype::Guard.outfit(Sex::Male, 1962, 0).headgear, Headgear::Helmet);
        let fem = Archetype::Guard.outfit(Sex::Female, 1990, 2);
        assert!(matches!(fem.hair, HairStyle::Ponytail | HairStyle::Long));
    }

    #[test]
    fn derive_keeps_spawner_silhouette() {
        let (a, s, p) = Archetype::derive(1.84, 0.45, 7, true);
        assert_eq!((a, s), (Archetype::Agent, Sex::Male));
        assert!((p.height - 1.84).abs() < 1e-6 && (p.build - 0.45).abs() < 1e-6);
        let (_, s2, p2) = Archetype::derive(1.80, 0.25, 3, false);
        assert_eq!(s2, Sex::Female);
        assert!((p2.height - 1.80 * 0.95).abs() < 1e-5);
        assert_eq!(Archetype::derive(1.9, 1.0, 0, false).0, Archetype::Heavy);
    }

    #[test]
    fn pick_is_deterministic_and_varied() {
        let mut seen = std::collections::HashSet::new();
        for i in 0..20u32 {
            let h = 1.72 + (i % 4) as f32 * 0.05;
            let b = (i % 5) as f32 * 0.25;
            let a = Archetype::pick(h, b, i);
            assert_eq!(a, Archetype::pick(h, b, i));
            seen.insert(a.0);
        }
        assert!(seen.len() >= 4, "{seen:?}");
    }

    #[test]
    fn derive_cast_honours_the_preset_and_falls_back_to_derive() {
        let (a, s, p) = Archetype::derive_cast(1.70, 0.3, Some((Archetype::Sniper, Sex::Female)), 7, false);
        assert_eq!((a, s), (Archetype::Sniper, Sex::Female));
        let preset = Archetype::Sniper.proportions(Sex::Female);
        assert!((p.height - 1.70).abs() < 1e-6 && (p.build - 0.3).abs() < 1e-6);
        assert_eq!(p.shoulder_width, preset.shoulder_width);
        assert_eq!(p.leg_ratio, preset.leg_ratio);
        assert_eq!(Archetype::derive_cast(1.8, 0.5, None, 3, false), Archetype::derive(1.8, 0.5, 3, false));
    }
}
