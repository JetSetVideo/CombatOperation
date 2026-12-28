//! Era wardrobe (wave 2, CHAR2 — Historian): one costume per mission agent
//! (the dossier agent, women agents in missions 2, 4, 8, 9, 10) and one
//! uniform per enemy faction and role, so no single "blue coat" serves
//! 1954 -> 2010. Pure data; the client rig turns an `OutfitHint` into pieces.
//!
//! Sources (dossiers in `co_world::missions`, juror J9's list):
//! M0 1965 training range, M1 1954 Werfen (Grey Hand, ex-officers, winter),
//! M2 1959 Riviera garden party (Syndicat Opale), M3 1963 Kingfisher Cay
//! (Obsidian Foundation, "white overalls"), M4 1968 Monaco yacht (Varga's crew),
//! M5 1972 East Berlin (railway police "Section Grey"), M6 1977 Marseille docks
//! (Carlotti syndicate), M7 1985 Costa Sombra (Frente Sombra mercenaries,
//! tiger stripe), M8 1988 Los Angeles tower (Kessel's crew), M9 1997 Kowloon
//! (Jade Lantern), M10 2010 Tangier (contractor HOLLIS, medina civilians).
use crate::archetype::{Archetype, Era, HairStyle, Headgear, Jacket, OutfitHint, Sex};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lower {
    Trousers,
    /// Bell-bottoms (1970s).
    Flares,
    /// Trousers with thigh patch pockets.
    Cargo,
    /// Knee-length skirt (cocktail dress).
    Skirt,
    /// Ankle-length robe skirt.
    Robe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sleeves {
    Long,
    /// Rolled to the elbow: bare forearms.
    Rolled,
    /// Short sleeves (upper arm half covered).
    Short,
    /// Sleeveless.
    Bare,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Feet {
    Boots,
    /// Low leather shoes.
    Shoes,
    /// Evening pumps with a heel.
    Heels,
    Sneakers,
    /// Barefoot (M8: "no shoes").
    Bare,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Camo {
    None,
    /// Horizontal black/brown stripes (mercenaries, 1985).
    TigerStripe,
    /// ERDL leaf blotches (US-made jungle fatigues).
    Erdl,
}

const BLACK: [f32; 3] = [0.07, 0.065, 0.07];
const BROWN: [f32; 3] = [0.24, 0.14, 0.07];
const WHITE: [f32; 3] = [0.92, 0.91, 0.87];
const HAIR_DARK: [f32; 3] = [0.06, 0.05, 0.05];

/// Shared starting point for every table entry.
fn base(sex: Sex, seed: u32, look: u16) -> OutfitHint {
    let mut o = Archetype::Guard.outfit(sex, 1965, seed);
    o.headgear = Headgear::None;
    o.vest = false;
    o.gloves = false;
    o.tie = false;
    o.scarf = false;
    o.coat_tails = false;
    o.look = look;
    o
}

fn hair_for(sex: Sex, male: HairStyle, female: HairStyle) -> HairStyle {
    if sex == Sex::Female {
        female
    } else {
        male
    }
}

/// Human name of a look code (notes, telemetry decoding, tests).
pub fn look_name(look: u16) -> &'static str {
    match look {
        0 => "1965 recruit: olive commando sweater, khaki, maroon beret",
        10 => "1954 Hugo Valcourt: white snow smock, grey wool, knit cap",
        20 => "1959 Celeste Marchand: wine-red cocktail dress, pearls, heels",
        30 => "1963 Nathaniel Crane: khaki bush shirt, sleeves rolled, olive trousers",
        40 => "1968 Vittoria Lanza: aubergine roll-neck catsuit, soft shoes, gloves",
        50 => "1972 Konrad Feld: quilted work jacket, corduroy, flat cap, scarf",
        60 => "1977 Antoine Mercadier: tan leather jacket, denim flares",
        70 => "1985 Ray Calderon: ERDL jungle fatigues, boonie",
        80 => "1988 Dana Whitlock: cranberry power suit, shoulder pads, barefoot",
        90 => "1997 Kit Lau Wing-kei: khaki hooded rain jacket, jeans, sneakers",
        100 => "2010 Nour Benali: terracotta hoodie, cargo pants, sneakers",
        1..=9 => "1965 range OPFOR: grey tunic, green helmet",
        11..=19 => "1954 Grey Hand: field-grey mountain uniform / black leather greatcoat",
        21..=29 => "1959 Syndicat Opale: white dinner jackets, black tuxedos",
        31..=39 => "1963 Obsidian Foundation: white overalls, hard hats",
        41..=49 => "1968 Varga's crew: sailor whites, dark suits",
        51..=59 => "1972 Section Grey: stone-grey railway police",
        61..=69 => "1977 Carlotti syndicate: leather, flares, docker overalls",
        71..=79 => "1985 Frente Sombra: tiger-stripe fatigues",
        81..=89 => "1988 Kessel's crew: charcoal assault kit, grey suit",
        91..=99 => "1997 Jade Lantern: black suits, sunglasses, floral shirts",
        110 => "2014 Idris Valcourt: petrol storm parka, grey cargo trousers, knit cap",
        101..=109 => "2010 HOLLIS contractors: coyote softshell, plate carrier; medina djellabas",
        111..=119 => "2014 Voss security: slate storm shell, plate carrier, orange tabs; white-overall technicians",
        _ => "era fallback",
    }
}

/// The mission agent's costume. Unknown missions fall back to the era rule.
pub fn agent_outfit(mission: u32, year: u32, sex: Sex, seed: u32) -> OutfitHint {
    let look = (mission * 10) as u16;
    let mut o = base(sex, seed, look);
    o.boots_rgb = BLACK;
    match mission {
        0 => {
            o.jacket = Jacket::Sweater;
            o.jacket_rgb = [0.30, 0.33, 0.21];
            o.trousers_rgb = [0.46, 0.40, 0.27];
            o.headgear = Headgear::Beret;
            o.accent_rgb = [0.46, 0.08, 0.10];
            o.hair = hair_for(sex, HairStyle::Crew, HairStyle::Bun);
            o.pockets = true;
        }
        1 => {
            o.jacket = Jacket::Parka;
            o.jacket_rgb = [0.84, 0.85, 0.82];
            o.trousers_rgb = [0.52, 0.53, 0.51];
            o.headgear = Headgear::Beanie;
            o.headgear_rgb = [0.18, 0.18, 0.20];
            o.scarf = true;
            o.accent_rgb = [0.34, 0.34, 0.36];
            o.gloves = true;
            o.hood = true;
            o.boots_rgb = BROWN;
            o.hair = hair_for(sex, HairStyle::Slick, HairStyle::Bun);
        }
        2 => {
            if sex == Sex::Female {
                o.jacket = Jacket::Dress;
                o.jacket_rgb = [0.50, 0.07, 0.12];
                o.trousers_rgb = [0.50, 0.07, 0.12];
                o.lower = Lower::Skirt;
                o.sleeves = Sleeves::Bare;
                o.feet = Feet::Heels;
                o.necklace = true;
                // Short white evening gloves (1959 cocktail etiquette, J19).
                o.gloves = true;
                o.hair = HairStyle::Bun;
                o.hair_rgb = [0.55, 0.36, 0.14];
            } else {
                o.jacket = Jacket::Suit;
                o.jacket_rgb = [0.90, 0.88, 0.80];
                o.trousers_rgb = BLACK;
                o.bow_tie = true;
                o.feet = Feet::Shoes;
                o.hair = HairStyle::Slick;
            }
            o.accent_rgb = BLACK;
        }
        3 => {
            o.jacket = Jacket::Shirt;
            o.jacket_rgb = [0.66, 0.58, 0.40];
            o.trousers_rgb = [0.31, 0.32, 0.21];
            o.sleeves = Sleeves::Rolled;
            o.pockets = true;
            o.boots_rgb = BROWN;
            o.hair = hair_for(sex, HairStyle::Short, HairStyle::Ponytail);
        }
        4 => {
            o.jacket = Jacket::Turtleneck;
            o.jacket_rgb = [0.20, 0.12, 0.22];
            o.trousers_rgb = [0.17, 0.10, 0.19];
            o.feet = Feet::Shoes;
            o.gloves = true;
            o.accent_rgb = [0.70, 0.68, 0.62];
            o.hair = hair_for(sex, HairStyle::Slick, HairStyle::Bun);
            o.hair_rgb = HAIR_DARK;
        }
        5 => {
            o.jacket = Jacket::FieldJacket;
            o.jacket_rgb = [0.38, 0.31, 0.19];
            o.trousers_rgb = [0.29, 0.25, 0.19];
            o.headgear = Headgear::FlatCap;
            o.headgear_rgb = [0.30, 0.30, 0.29];
            o.scarf = true;
            o.accent_rgb = [0.44, 0.12, 0.10];
            o.hair = hair_for(sex, HairStyle::Short, HairStyle::Bun);
        }
        6 => {
            o.jacket = Jacket::Leather;
            o.jacket_rgb = [0.44, 0.23, 0.10];
            o.trousers_rgb = [0.22, 0.29, 0.44];
            o.lower = Lower::Flares;
            o.shirt_rgb = [0.86, 0.80, 0.64];
            o.feet = Feet::Shoes;
            o.boots_rgb = BROWN;
            o.hair = hair_for(sex, HairStyle::Short, HairStyle::Long);
        }
        7 => {
            o.jacket = Jacket::FieldJacket;
            o.jacket_rgb = [0.36, 0.42, 0.24];
            o.trousers_rgb = [0.36, 0.42, 0.24];
            o.camo = Camo::Erdl;
            o.camo_rgb = [[0.30, 0.21, 0.11], [0.13, 0.19, 0.09]];
            o.sleeves = Sleeves::Rolled;
            o.headgear = Headgear::Boonie;
            o.headgear_rgb = [0.34, 0.40, 0.23];
            o.pockets = true;
            o.hair = hair_for(sex, HairStyle::Short, HairStyle::Ponytail);
        }
        8 => {
            // CHAR4 (H7, J29 #3 / J24): the burgundy suit graded to black under the M8 night and read as
            // a "2010s tactical bodysuit with neon trim + gloves". 1988 office power dressing instead: an
            // ivory blazer with big shoulder pads, sleeves pushed up to the elbow (bare forearms + hands),
            // white blouse front between dark lapels, charcoal slacks, bare feet (the Die Hard nod).
            o.jacket = Jacket::Suit;
            o.jacket_rgb = [0.84, 0.79, 0.66];
            o.trousers_rgb = [0.17, 0.17, 0.19];
            o.shirt_rgb = [0.96, 0.95, 0.92];
            o.sleeves = Sleeves::Rolled;
            o.shoulder_pads = true;
            o.gloves = false;
            o.feet = Feet::Bare;
            o.hair = hair_for(sex, HairStyle::Short, HairStyle::Long);
        }
        9 => {
            o.jacket = Jacket::Parka;
            o.jacket_rgb = [0.62, 0.52, 0.30];
            o.trousers_rgb = [0.10, 0.10, 0.12];
            o.hood = true;
            o.feet = Feet::Sneakers;
            o.boots_rgb = [0.86, 0.86, 0.84];
            o.hair = hair_for(sex, HairStyle::Short, HairStyle::Ponytail);
            o.hair_rgb = HAIR_DARK;
        }
        10 => {
            o.jacket = Jacket::Hoodie;
            o.jacket_rgb = [0.60, 0.25, 0.14];
            o.trousers_rgb = [0.43, 0.41, 0.28];
            o.lower = Lower::Cargo;
            o.pockets = true;
            o.hood = true;
            o.feet = Feet::Sneakers;
            o.boots_rgb = [0.74, 0.74, 0.71];
            o.hair = hair_for(sex, HairStyle::Short, HairStyle::Ponytail);
            o.hair_rgb = HAIR_DARK;
        }
        11 => {
            // Kerguelen, July = winter rain: Hugo's grandson wears the 2014 heir of the 1954 smock.
            o.jacket = Jacket::Parka;
            o.jacket_rgb = [0.16, 0.42, 0.40];
            o.trousers_rgb = [0.36, 0.37, 0.38];
            o.lower = Lower::Cargo;
            o.pockets = true;
            o.hood = true;
            o.gloves = true;
            o.headgear = Headgear::Beanie;
            o.headgear_rgb = [0.20, 0.21, 0.23];
            o.accent_rgb = [0.80, 0.42, 0.10];
            o.hair = hair_for(sex, HairStyle::Short, HairStyle::Ponytail);
        }
        _ => return Archetype::Agent.outfit(sex, year, seed),
    }
    o
}

fn role_code(a: Archetype) -> u16 {
    match a {
        Archetype::Agent => 0,
        Archetype::Guard => 1,
        Archetype::Heavy => 2,
        Archetype::Officer => 3,
        Archetype::Sniper => 4,
        Archetype::Civilian => 5,
    }
}

/// Faction uniform for a bot of role `a` in `mission` (seed = spawn index).
pub fn bot_outfit(mission: u32, year: u32, a: Archetype, sex: Sex, seed: u32) -> OutfitHint {
    use Archetype as A;
    if a == A::Agent {
        return agent_outfit(mission, year, sex, seed);
    }
    let look = (mission * 10) as u16 + role_code(a);
    let mut o = base(sex, seed, look);
    let civ_dress = |o: &mut OutfitHint, rgb: [f32; 3]| {
        if sex == Sex::Female {
            o.jacket = Jacket::Dress;
            o.lower = Lower::Skirt;
            o.sleeves = Sleeves::Bare;
            o.feet = Feet::Heels;
            o.coat_tails = true;
            o.jacket_rgb = rgb;
            o.trousers_rgb = rgb;
            o.hair = HairStyle::Bun;
        } else {
            o.jacket = Jacket::Suit;
            o.jacket_rgb = [0.10, 0.10, 0.12];
            o.trousers_rgb = [0.10, 0.10, 0.12];
            o.bow_tie = true;
            o.feet = Feet::Shoes;
            o.hair = HairStyle::Slick;
        }
    };
    let party = [[0.10, 0.30, 0.26], [0.62, 0.52, 0.30], [0.12, 0.10, 0.14], [0.55, 0.12, 0.20]][(seed % 4) as usize];
    o.moustache = sex == Sex::Male && seed % 3 == 1;
    match mission {
        1 => {
            // Loden-green mountain kit with the ski cap, unlike the 1965 range tunic.
            o.jacket_rgb = [0.23, 0.28, 0.21];
            o.trousers_rgb = [0.30, 0.31, 0.28];
            o.headgear = Headgear::Cap;
            o.headgear_rgb = [0.22, 0.26, 0.20];
            o.gloves = true;
            match a {
                A::Officer => {
                    o.jacket = Jacket::Trenchcoat;
                    o.coat_tails = true;
                    o.jacket_rgb = [0.10, 0.09, 0.09];
                    o.headgear_rgb = [0.30, 0.31, 0.28];
                }
                A::Heavy => {
                    o.jacket = Jacket::Trenchcoat;
                    o.coat_tails = true;
                    o.headgear = Headgear::Helmet;
                }
                A::Sniper => {
                    o.jacket = Jacket::Parka;
                    o.jacket_rgb = [0.84, 0.85, 0.82];
                    o.trousers_rgb = [0.78, 0.79, 0.76];
                    o.headgear = Headgear::Hood;
                    o.headgear_rgb = [0.84, 0.85, 0.82];
                }
                A::Civilian => {
                    o.jacket = Jacket::Sweater;
                    o.jacket_rgb = [0.42, 0.30, 0.20];
                    o.headgear = Headgear::FlatCap;
                }
                _ => o.jacket = Jacket::FieldJacket,
            }
        }
        2 => {
            o.feet = Feet::Shoes;
            o.hair = hair_for(sex, HairStyle::Slick, HairStyle::Bun);
            match a {
                A::Guard => {
                    o.jacket = Jacket::Suit;
                    o.jacket_rgb = [0.90, 0.88, 0.80];
                    o.trousers_rgb = BLACK;
                    o.bow_tie = true;
                }
                A::Civilian => civ_dress(&mut o, party),
                A::Sniper => {
                    o.jacket = Jacket::Suit;
                    o.jacket_rgb = [0.16, 0.16, 0.18];
                    o.trousers_rgb = [0.16, 0.16, 0.18];
                    o.headgear = Headgear::Fedora;
                    o.headgear_rgb = [0.24, 0.22, 0.20];
                    o.tie = true;
                    o.accent_rgb = [0.40, 0.08, 0.10];
                }
                _ => {
                    o.jacket = Jacket::Suit;
                    o.jacket_rgb = [0.10, 0.10, 0.12];
                    o.trousers_rgb = [0.10, 0.10, 0.12];
                    o.bow_tie = true;
                    o.sunglasses = a == A::Heavy;
                }
            }
            o.accent_rgb = if o.bow_tie { BLACK } else { o.accent_rgb };
        }
        3 => {
            o.jacket = Jacket::Overalls;
            o.jacket_rgb = [0.88, 0.88, 0.85];
            o.trousers_rgb = [0.88, 0.88, 0.85];
            o.headgear = Headgear::HardHat;
            o.headgear_rgb = [0.86, 0.84, 0.74];
            o.accent_rgb = BLACK;
            match a {
                A::Officer => {
                    o.headgear = Headgear::Beret;
                    o.accent_rgb = [0.08, 0.08, 0.09];
                    o.sunglasses = true;
                }
                A::Heavy => o.vest = true,
                A::Sniper => {
                    o.headgear = Headgear::Boonie;
                    o.headgear_rgb = [0.64, 0.58, 0.42];
                }
                A::Civilian => {
                    o.jacket = Jacket::Shirt;
                    o.jacket_rgb = [0.70, 0.66, 0.54];
                    o.trousers_rgb = [0.40, 0.36, 0.28];
                    o.sleeves = Sleeves::Rolled;
                    o.headgear = Headgear::None;
                }
                _ => {}
            }
        }
        4 => {
            o.feet = Feet::Shoes;
            match a {
                A::Guard => {
                    o.jacket = Jacket::Shirt;
                    o.jacket_rgb = WHITE;
                    o.trousers_rgb = [0.88, 0.88, 0.85];
                    o.sleeves = Sleeves::Short;
                    o.headgear = Headgear::Cap;
                    o.headgear_rgb = WHITE;
                    o.accent_rgb = [0.10, 0.12, 0.20];
                    o.scarf = true;
                }
                A::Heavy => {
                    o.jacket = Jacket::Suit;
                    o.jacket_rgb = [0.12, 0.12, 0.13];
                    o.trousers_rgb = [0.12, 0.12, 0.13];
                    o.tie = true;
                    o.accent_rgb = BLACK;
                    o.sunglasses = true;
                }
                A::Officer => {
                    o.jacket = Jacket::Suit;
                    o.jacket_rgb = [0.80, 0.76, 0.64];
                    o.trousers_rgb = [0.80, 0.76, 0.64];
                    o.shirt_rgb = BLACK;
                    o.hair = hair_for(sex, HairStyle::Slick, HairStyle::Bun);
                }
                A::Sniper => {
                    o.jacket = Jacket::Turtleneck;
                    o.jacket_rgb = [0.10, 0.10, 0.11];
                    o.trousers_rgb = [0.14, 0.14, 0.15];
                    o.headgear = Headgear::Beanie;
                    o.headgear_rgb = [0.10, 0.10, 0.11];
                }
                _ => civ_dress(&mut o, party),
            }
        }
        5 => {
            // CHAR3 (J19 #3): 1972 East Berlin = Volkspolizei greatcoats in stone grey with the dark-green
            // collar/cap band, and Transportpolizei (railway police) in dark blue; peaked caps on the guards.
            o.jacket = Jacket::Trenchcoat;
            o.coat_tails = true;
            o.jacket_rgb = [0.42, 0.455, 0.41];
            o.trousers_rgb = [0.33, 0.34, 0.32];
            o.headgear = Headgear::PeakedCap;
            o.headgear_rgb = [0.40, 0.43, 0.39];
            o.accent_rgb = [0.12, 0.27, 0.16];
            o.boots_rgb = BLACK;
            match a {
                A::Officer => {
                    o.jacket_rgb = [0.34, 0.37, 0.33];
                    o.headgear_rgb = [0.34, 0.37, 0.33];
                    o.gloves = true;
                }
                A::Heavy => {
                    // Trapo: dark-blue greatcoat and cap, black band.
                    o.jacket_rgb = [0.13, 0.16, 0.27];
                    o.trousers_rgb = [0.12, 0.14, 0.22];
                    o.headgear_rgb = [0.13, 0.16, 0.27];
                    o.accent_rgb = [0.06, 0.06, 0.07];
                }
                A::Sniper => {
                    o.jacket = Jacket::Parka;
                    o.coat_tails = false;
                    o.headgear = Headgear::Beanie;
                    o.headgear_rgb = [0.30, 0.31, 0.29];
                }
                A::Civilian => {
                    o.jacket = Jacket::Overalls;
                    o.coat_tails = false;
                    o.jacket_rgb = [0.36, 0.28, 0.18];
                    o.trousers_rgb = [0.36, 0.28, 0.18];
                    o.headgear = Headgear::FlatCap;
                    o.headgear_rgb = [0.24, 0.22, 0.20];
                }
                _ => {}
            }
        }
        6 => {
            let leather = [[0.10, 0.09, 0.09], [0.36, 0.20, 0.10], [0.30, 0.26, 0.18]][(seed % 3) as usize];
            o.feet = Feet::Shoes;
            o.boots_rgb = BROWN;
            match a {
                A::Heavy | A::Civilian => {
                    o.jacket = Jacket::Overalls;
                    o.jacket_rgb = [0.56, 0.34, 0.14];
                    o.trousers_rgb = [0.56, 0.34, 0.14];
                    o.headgear = Headgear::Beanie;
                    o.headgear_rgb = [0.16, 0.16, 0.18];
                    o.feet = Feet::Boots;
                }
                A::Officer => {
                    o.jacket = Jacket::Suit;
                    o.jacket_rgb = [0.62, 0.50, 0.32];
                    o.trousers_rgb = [0.62, 0.50, 0.32];
                    o.lower = Lower::Flares;
                    o.shirt_rgb = [0.40, 0.18, 0.12];
                    o.sunglasses = true;
                }
                A::Sniper => {
                    o.jacket = Jacket::Turtleneck;
                    o.jacket_rgb = [0.12, 0.12, 0.13];
                    o.trousers_rgb = [0.22, 0.29, 0.44];
                    o.lower = Lower::Flares;
                    o.headgear = Headgear::Beanie;
                    o.headgear_rgb = [0.12, 0.12, 0.13];
                }
                _ => {
                    o.jacket = Jacket::Leather;
                    o.jacket_rgb = leather;
                    o.trousers_rgb = [0.22, 0.29, 0.44];
                    o.lower = Lower::Flares;
                    o.headgear = if seed % 2 == 0 { Headgear::FlatCap } else { Headgear::None };
                    o.headgear_rgb = [0.28, 0.26, 0.22];
                    o.hair = hair_for(sex, HairStyle::Short, HairStyle::Long);
                }
            }
        }
        7 => {
            o.jacket = Jacket::FieldJacket;
            o.jacket_rgb = [0.42, 0.42, 0.24];
            o.trousers_rgb = [0.42, 0.42, 0.24];
            o.camo = Camo::TigerStripe;
            o.camo_rgb = [[0.07, 0.08, 0.05], [0.30, 0.24, 0.12]];
            o.sleeves = Sleeves::Rolled;
            o.headgear = if seed % 2 == 0 { Headgear::Boonie } else { Headgear::Bandana };
            o.headgear_rgb = [0.40, 0.40, 0.23];
            o.accent_rgb = [0.55, 0.10, 0.08];
            match a {
                A::Officer => {
                    o.camo = Camo::None;
                    o.jacket_rgb = [0.32, 0.34, 0.21];
                    o.trousers_rgb = [0.32, 0.34, 0.21];
                    o.sleeves = Sleeves::Long;
                    o.headgear = Headgear::Beret;
                    o.sunglasses = true;
                    o.moustache = sex == Sex::Male;
                }
                A::Heavy => {
                    o.vest = true;
                    o.headgear = Headgear::Helmet;
                    o.headgear_rgb = [0.30, 0.32, 0.20];
                }
                A::Civilian => {
                    o.camo = Camo::None;
                    o.jacket = Jacket::Shirt;
                    o.jacket_rgb = [0.80, 0.76, 0.66];
                    o.trousers_rgb = [0.30, 0.26, 0.20];
                    o.headgear = Headgear::None;
                }
                _ => {}
            }
        }
        8 => {
            o.jacket = Jacket::FieldJacket;
            o.jacket_rgb = [0.21, 0.21, 0.23];
            o.trousers_rgb = [0.16, 0.16, 0.18];
            o.vest = true;
            o.gloves = true;
            o.hair = hair_for(sex, HairStyle::Short, HairStyle::Long);
            match a {
                A::Officer => {
                    o.jacket = Jacket::Suit;
                    o.jacket_rgb = [0.42, 0.42, 0.44];
                    o.trousers_rgb = [0.42, 0.42, 0.44];
                    o.vest = false;
                    o.gloves = false;
                    o.tie = true;
                    o.accent_rgb = [0.16, 0.16, 0.30];
                    o.feet = Feet::Shoes;
                }
                A::Sniper => {
                    o.jacket = Jacket::Turtleneck;
                    o.jacket_rgb = [0.10, 0.10, 0.11];
                    o.vest = false;
                }
                A::Civilian => {
                    civ_dress(&mut o, party);
                    o.vest = false;
                    o.gloves = false;
                }
                A::Heavy => o.headgear = Headgear::Beanie,
                _ => {}
            }
        }
        9 => {
            o.feet = Feet::Shoes;
            o.hair = hair_for(sex, HairStyle::Short, HairStyle::Ponytail);
            o.hair_rgb = HAIR_DARK;
            match a {
                A::Officer => {
                    o.jacket = Jacket::Suit;
                    o.jacket_rgb = [0.90, 0.88, 0.82];
                    o.trousers_rgb = [0.90, 0.88, 0.82];
                    o.shirt_rgb = BLACK;
                    o.sunglasses = true;
                    o.hair = HairStyle::Slick;
                }
                A::Heavy => {
                    o.jacket = Jacket::Leather;
                    o.jacket_rgb = [0.09, 0.08, 0.08];
                    o.trousers_rgb = [0.16, 0.18, 0.22];
                }
                A::Sniper => {
                    o.jacket = Jacket::Parka;
                    o.jacket_rgb = [0.14, 0.15, 0.14];
                    o.trousers_rgb = [0.12, 0.12, 0.13];
                    o.headgear = Headgear::BallCap;
                    o.headgear_rgb = [0.12, 0.12, 0.13];
                }
                A::Civilian => {
                    o.jacket = Jacket::Polo;
                    o.jacket_rgb = [[0.80, 0.30, 0.16], [0.86, 0.76, 0.30], [0.30, 0.50, 0.40]][(seed % 3) as usize];
                    o.trousers_rgb = [0.20, 0.20, 0.24];
                    o.sleeves = Sleeves::Short;
                }
                _ => {
                    if seed % 3 == 2 {
                        // Collector in a loud short-sleeved print shirt.
                        o.jacket = Jacket::Shirt;
                        o.jacket_rgb = [0.78, 0.36, 0.18];
                        o.camo = Camo::Erdl;
                        o.camo_rgb = [[0.92, 0.80, 0.30], [0.20, 0.40, 0.30]];
                        o.sleeves = Sleeves::Short;
                        o.trousers_rgb = [0.18, 0.18, 0.20];
                    } else {
                        o.jacket = Jacket::Suit;
                        o.jacket_rgb = [0.08, 0.08, 0.09];
                        o.trousers_rgb = [0.08, 0.08, 0.09];
                        o.sunglasses = seed % 2 == 0;
                    }
                }
            }
        }
        10 => {
            o.jacket = Jacket::Polo;
            o.jacket_rgb = [0.56, 0.47, 0.33];
            o.trousers_rgb = [0.48, 0.44, 0.32];
            o.lower = Lower::Cargo;
            o.pockets = true;
            o.vest = true;
            o.gloves = true;
            o.headgear = Headgear::BallCap;
            o.headgear_rgb = [0.30, 0.28, 0.22];
            o.sunglasses = seed % 2 == 0;
            o.feet = Feet::Boots;
            o.boots_rgb = [0.40, 0.32, 0.22];
            o.sleeves = Sleeves::Short;
            match a {
                A::Officer => {
                    o.jacket_rgb = [0.10, 0.10, 0.11];
                    o.vest = false;
                    o.sunglasses = true;
                }
                A::Heavy => {
                    o.headgear = Headgear::Helmet;
                    o.headgear_rgb = [0.46, 0.40, 0.30];
                    o.sleeves = Sleeves::Long;
                }
                A::Civilian => {
                    o.jacket = Jacket::Robe;
                    o.jacket_rgb = [[0.80, 0.74, 0.62], [0.42, 0.30, 0.20], [0.55, 0.55, 0.52]][(seed % 3) as usize];
                    o.trousers_rgb = o.jacket_rgb;
                    o.lower = Lower::Robe;
                    o.coat_tails = true;
                    o.hood = true;
                    o.vest = false;
                    o.gloves = false;
                    o.pockets = false;
                    o.sunglasses = false;
                    o.headgear = if seed % 2 == 0 { Headgear::Hood } else { Headgear::None };
                    o.headgear_rgb = o.jacket_rgb;
                    o.feet = Feet::Shoes;
                    o.boots_rgb = [0.70, 0.56, 0.30];
                    o.sleeves = Sleeves::Long;
                }
                _ => {}
            }
        }
        11 => {
            // Voss's private security, 2014: one corporate uniform, slate shell + plate carrier, orange collar tabs.
            o.jacket = Jacket::FieldJacket;
            o.jacket_rgb = [0.33, 0.37, 0.43];
            o.trousers_rgb = [0.20, 0.21, 0.24];
            o.lower = Lower::Cargo;
            o.pockets = true;
            o.vest = true;
            o.gloves = true;
            o.headgear = Headgear::BallCap;
            o.headgear_rgb = [0.16, 0.17, 0.20];
            o.accent_rgb = [0.85, 0.42, 0.08];
            o.moustache = false;
            match a {
                A::Officer => {
                    o.jacket = Jacket::Parka;
                    o.jacket_rgb = [0.13, 0.14, 0.17];
                    o.vest = false;
                }
                A::Heavy => o.headgear = Headgear::Helmet,
                A::Sniper => {
                    o.jacket = Jacket::Parka;
                    o.vest = false;
                    o.headgear = Headgear::Hood;
                    o.headgear_rgb = o.jacket_rgb;
                }
                A::Civilian => {
                    o.jacket = Jacket::Overalls;
                    o.jacket_rgb = [0.86, 0.87, 0.86];
                    o.trousers_rgb = o.jacket_rgb;
                    o.lower = Lower::Trousers;
                    o.vest = false;
                    o.headgear = Headgear::HardHat;
                    o.headgear_rgb = [0.85, 0.42, 0.08];
                }
                _ => {}
            }
        }
        0 => {
            // Training range OPFOR (1965): grey tunic, green helmet (J9: plausible for 1965).
            o.jacket = Jacket::FieldJacket;
            o.jacket_rgb = [0.45, 0.44, 0.38];
            o.trousers_rgb = [0.22, 0.26, 0.18];
            o.headgear = Headgear::Helmet;
            o.headgear_rgb = [0.25, 0.30, 0.20];
            match a {
                A::Officer => o.headgear = Headgear::Cap,
                A::Heavy => o.vest = true,
                A::Sniper => o.headgear = Headgear::Beanie,
                A::Civilian => {
                    o.jacket = Jacket::Shirt;
                    o.jacket_rgb = [0.70, 0.64, 0.50];
                    o.headgear = Headgear::BallCap;
                    o.sleeves = Sleeves::Rolled;
                }
                _ => {}
            }
        }
        _ => {
            let mut e = a.outfit(sex, year, seed);
            e.look = 900 + Era::from_year(year) as u16;
            return e;
        }
    }
    o
}

/// Rig entry point: the player wears the mission agent's costume, bots their
/// faction's uniform for their role.
pub fn outfit_for(a: Archetype, sex: Sex, mission: u32, year: u32, seed: u32, is_player: bool) -> OutfitHint {
    if is_player {
        agent_outfit(mission, year, sex, seed)
    } else {
        bot_outfit(mission, year, a, sex, seed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AGENT_FEMALE: [u32; 5] = [2, 4, 8, 9, 10];

    fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    fn sex_of(m: u32) -> Sex {
        if AGENT_FEMALE.contains(&m) {
            Sex::Female
        } else {
            Sex::Male
        }
    }

    #[test]
    fn every_mission_agent_has_its_own_costume() {
        let years = [1965, 1954, 1959, 1963, 1968, 1972, 1977, 1985, 1988, 1997, 2010, 2014];
        let outfits: Vec<OutfitHint> = (0..=11u32).map(|m| agent_outfit(m, years[m as usize], sex_of(m), 1)).collect();
        for (i, a) in outfits.iter().enumerate() {
            assert_eq!(a.look, (i * 10) as u16);
            assert_ne!(look_name(a.look), "era fallback");
            for (j, b) in outfits.iter().enumerate().skip(i + 1) {
                // Different garment OR clearly different main colour.
                let differs = a.jacket != b.jacket || a.lower != b.lower || a.camo != b.camo || dist(a.jacket_rgb, b.jacket_rgb) > 0.15;
                assert!(differs, "agents of missions {i} and {j} look alike");
            }
            // The wave-1 universal blue coat (player NeedsRig colour) never comes back.
            assert!(dist(a.jacket_rgb, [0.18, 0.26, 0.42]) > 0.12, "mission {i} agent wears the old blue coat");
        }
    }

    #[test]
    fn dossier_specific_costumes() {
        let celeste = agent_outfit(2, 1959, Sex::Female, 0);
        assert_eq!((celeste.jacket, celeste.lower, celeste.feet), (Jacket::Dress, Lower::Skirt, Feet::Heels));
        assert_eq!(agent_outfit(8, 1988, Sex::Female, 0).feet, Feet::Bare, "Dana Whitlock has no shoes");
        // H7 (J29 #3): M8 = 1988 civilian office look that survives the night grade (light blazer, bare
        // forearms and hands), never a dark gloved bodysuit.
        for sex in [Sex::Female, Sex::Male] {
            let m8 = agent_outfit(8, 1988, sex, 0);
            let luma = 0.2126 * m8.jacket_rgb[0] + 0.7152 * m8.jacket_rgb[1] + 0.0722 * m8.jacket_rgb[2];
            assert!(luma > 0.6 && !m8.gloves && m8.sleeves == Sleeves::Rolled && m8.jacket == Jacket::Suit, "M8 {sex:?}: {m8:?}");
        }
        let nour = agent_outfit(10, 2010, Sex::Female, 0);
        assert_eq!((nour.jacket, nour.lower), (Jacket::Hoodie, Lower::Cargo));
        assert_eq!(agent_outfit(6, 1977, Sex::Male, 0).lower, Lower::Flares);
        assert_eq!(agent_outfit(7, 1985, Sex::Male, 0).camo, Camo::Erdl);
        // Women agents never get a male-only hair cut.
        for m in AGENT_FEMALE {
            let o = agent_outfit(m, 2000, Sex::Female, 3);
            assert!(matches!(o.hair, HairStyle::Bun | HairStyle::Ponytail | HairStyle::Long), "mission {m}: {:?}", o.hair);
        }
    }

    #[test]
    fn faction_uniforms_follow_the_dossiers() {
        let g = |m: u32| bot_outfit(m, 0, Archetype::Guard, Sex::Male, 0);
        // M3 Obsidian Foundation: white overalls.
        let m3 = g(3);
        assert_eq!(m3.jacket, Jacket::Overalls);
        assert!(m3.jacket_rgb.iter().all(|&c| c > 0.8));
        // M5 Section Grey: low-saturation grey.
        let m5 = g(5);
        let (mx, mn) = (m5.jacket_rgb.iter().cloned().fold(0.0, f32::max), m5.jacket_rgb.iter().cloned().fold(1.0, f32::min));
        assert!(mx - mn < 0.05 && (0.35..0.6).contains(&mx));
        // M7 Frente Sombra: tiger stripe.
        assert_eq!(g(7).camo, Camo::TigerStripe);
        // M2 garden party: dinner jackets; M10 contractors: vest + cap.
        assert!(g(2).bow_tie);
        assert!(g(10).vest && g(10).headgear == Headgear::BallCap);
        // Guards of consecutive missions never share a uniform.
        for m in 0..11u32 {
            let (a, b) = (g(m), g(m + 1));
            assert!(a.jacket != b.jacket || a.camo != b.camo || dist(a.jacket_rgb, b.jacket_rgb) > 0.15, "M{m} vs M{}", m + 1);
        }
    }

    #[test]
    fn every_role_in_every_mission_is_covered_and_deterministic() {
        let roles = [Archetype::Guard, Archetype::Heavy, Archetype::Officer, Archetype::Sniper, Archetype::Civilian];
        for m in 0..=11u32 {
            for a in roles {
                for sex in [Sex::Male, Sex::Female] {
                    for seed in 0..6 {
                        let o = bot_outfit(m, 1965, a, sex, seed);
                        assert_eq!(o, bot_outfit(m, 1965, a, sex, seed));
                        assert_eq!(o.look, (m * 10) as u16 + role_code(a), "M{m} {a:?}");
                        assert_ne!(look_name(o.look), "era fallback");
                        for c in [o.jacket_rgb, o.trousers_rgb, o.boots_rgb, o.headgear_rgb] {
                            assert!(c.iter().all(|v| (0.0..=1.0).contains(v)));
                        }
                    }
                }
            }
        }
        // Unknown missions: the era fallback, flagged as such.
        assert_eq!(look_name(bot_outfit(42, 1980, Archetype::Guard, Sex::Male, 0).look), "era fallback");
    }
}
