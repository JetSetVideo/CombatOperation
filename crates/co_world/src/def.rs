//! Frozen level/mission contract (PARENT). Ask before changing a field.
use co_core::{Aabb, MaterialId};
use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TimeOfDay {
    Dawn,
    Day,
    Dusk,
    Night,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Weather {
    Clear,
    Overcast,
    Rain,
    Snow,
    Fog,
    Storm,
}

/// One block of level geometry. Everything solid is a box (AABB) so ballistics,
/// LOS, sound occlusion and destruction share one representation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SolidDef {
    pub center: Vec3,
    pub size: Vec3,
    pub material: MaterialId,
    /// Optional linear sRGB override of the material's comic flat colour.
    pub color: Option<[f32; 3]>,
    /// Free tag ("wall", "roof", "crate", "deck", "railing"...), used by analysis and art.
    pub tag: String,
    /// Can be destroyed by `co_destruction`.
    pub destructible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InteractiveKind {
    Door,
    Window,
    Lamp,
    LightSwitch,
    Generator,
    ExplosiveBarrel,
    GasCanister,
    Alarm,
    Ladder,
    Zipline,
    Water,
    ElectricCable,
    Radio,
    Document,
    Safe,
    Vehicle,
    Curtain,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InteractiveDef {
    pub id: u32,
    pub kind: InteractiveKind,
    pub center: Vec3,
    pub size: Vec3,
    pub material: MaterialId,
    /// Ids of linked interactives (switch -> lamps, generator -> cables/alarm).
    pub links: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LightDef {
    pub pos: Vec3,
    pub color: [f32; 3],
    /// Lumens-ish intensity for Bevy point/spot lights.
    pub intensity: f32,
    pub range: f32,
    /// Some(dir) = spot light pointing that way.
    pub spot_dir: Option<Vec3>,
    pub shadows: bool,
    /// Interactive that powers it (shoot the lamp / cut the generator = dark).
    pub powered_by: Option<u32>,
    /// Volumetric shafts through fog.
    pub volumetric: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BotSpawnDef {
    pub pos: Vec3,
    pub yaw: f32,
    pub patrol: Vec<Vec3>,
    /// "guard", "sniper", "officer", "civilian", "dog"...
    pub role: String,
    pub weapon_slot: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ObjectiveKind {
    /// Reach a point.
    Reach,
    /// Pick up / photograph / steal an item.
    Retrieve,
    /// Neutralise a named target.
    Eliminate,
    /// Plant / sabotage at a point.
    Sabotage,
    /// Do not trigger the alarm.
    StayUndetected,
    /// Rescue / escort.
    Rescue,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectiveDef {
    pub id: u32,
    pub kind: ObjectiveKind,
    pub pos: Vec3,
    pub radius: f32,
    pub label: String,
    pub optional: bool,
    pub score: u32,
}

/// Shape of a decorative prop. Unit shapes scaled by `PropDef::size` (so a Sphere with a
/// non-uniform size is an ellipsoid, a Cylinder can be an oval column, etc.).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PropShape {
    Box,
    Cylinder,
    Cone,
    Sphere,
    Capsule,
    /// Right-angle ramp: full height at -X, zero at +X, extruded along Z (roofs, ramps, gables).
    Wedge,
    /// Ring in the XZ plane (lifebuoys, wheels, arches when rotated).
    Torus,
}

/// Decoration only: NOT in ballistics / LOS / collision. Pair it with a `SolidDef` when it
/// must block (a box approximation). Rendered by WORLD (`plugins/world.rs`), cel-shaded and
/// inked like everything else.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PropDef {
    pub shape: PropShape,
    pub center: Vec3,
    /// Size of the unrotated shape (x, y, z), metres.
    pub size: Vec3,
    /// Euler angles in radians, applied as yaw (Y), then pitch (X), then roll (Z).
    pub rot: Vec3,
    /// Linear RGB flat colour.
    pub color: [f32; 3],
    /// 0 = lit normally; > 0 = glows (neon, lit windows, lanterns), unlit.
    pub emissive: f32,
    /// What it is made of (thermal look, future destruction).
    pub material: MaterialId,
    pub tag: String,
}

/// Everything the client needs to build and run a level.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelDef {
    pub mission_id: u32,
    pub name: String,
    /// Playable bounds (outside = out of map).
    pub bounds: Aabb,
    /// Base ground material (the y = 0 plane).
    pub ground: MaterialId,
    pub ground_color: [f32; 3],
    pub solids: Vec<SolidDef>,
    /// Decorative, non-colliding set dressing (see `PropDef`).
    #[serde(default)]
    pub props: Vec<PropDef>,
    pub interactives: Vec<InteractiveDef>,
    pub lights: Vec<LightDef>,
    pub player_spawn: Vec3,
    pub player_yaw: f32,
    pub bots: Vec<BotSpawnDef>,
    pub start_zone: Aabb,
    pub end_zone: Aabb,
    pub objectives: Vec<ObjectiveDef>,
    /// Sun direction (pointing FROM the sun), illuminance (lux) and colour.
    pub sun_dir: Vec3,
    pub sun_lux: f32,
    pub sun_color: [f32; 3],
    pub ambient: f32,
    pub ambient_color: [f32; 3],
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    /// Comic palette: paper colour + ink colour + 3 accent colours.
    pub paper: [f32; 3],
    pub ink: [f32; 3],
    pub accents: [[f32; 3]; 3],
}

/// Narrative + rules side of a mission.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MissionDef {
    pub id: u32,
    pub codename: String,
    pub title: String,
    pub year: u32,
    pub city: String,
    pub country: String,
    /// Location archetype, frozen in `CANON` below.
    pub location: String,
    pub season: Season,
    pub time_of_day: TimeOfDay,
    pub weather: Weather,
    pub agent_name: String,
    /// Agent matricule, format `CO-<year>-<2 digits>-<letter>` e.g. `CO-1954-07-K`.
    pub agent_matricule: String,
    /// Briefing paragraphs (typewriter dossier style).
    pub briefing: Vec<String>,
    /// Films whose action language inspires this mission.
    pub film_inspirations: Vec<String>,
    /// Era-correct loadout (weapon names the COMBAT lane's catalogue knows).
    pub loadout: Vec<String>,
    /// Target time in seconds for the speed score.
    pub par_time_s: f32,
}

/// The ten missions, frozen so MAPS, MISSIONS, COMBAT and ART agree.
/// (id, year, location archetype, city, country, season, time, weather, film inspirations)
pub const CANON: [(u32, u32, &str, &str, &str, Season, TimeOfDay, Weather, &str); 10] = [
    (1, 1954, "castle", "Werfen", "Austria", Season::Winter, TimeOfDay::Night, Weather::Snow, "Where Eagles Dare; The Great Escape"),
    (2, 1959, "villa", "Cap Ferrat", "France", Season::Summer, TimeOfDay::Dusk, Weather::Clear, "To Catch a Thief; North by Northwest"),
    (3, 1963, "secret base", "Kingfisher Cay", "Jamaica", Season::Spring, TimeOfDay::Day, Weather::Clear, "Dr. No; You Only Live Twice"),
    (4, 1968, "yacht", "Monaco", "Monaco", Season::Summer, TimeOfDay::Night, Weather::Clear, "Thunderball; The Thomas Crown Affair"),
    (5, 1972, "rail yard", "Berlin", "East Germany", Season::Autumn, TimeOfDay::Night, Weather::Fog, "The Spy Who Came in from the Cold; Funeral in Berlin"),
    (6, 1977, "docks", "Marseille", "France", Season::Autumn, TimeOfDay::Day, Weather::Overcast, "The French Connection; Ronin"),
    (7, 1985, "jungle compound", "Costa Sombra", "Central America", Season::Summer, TimeOfDay::Dawn, Weather::Rain, "Commando; Predator"),
    (8, 1988, "skyscraper", "Los Angeles", "USA", Season::Winter, TimeOfDay::Night, Weather::Clear, "Die Hard; Heat"),
    (9, 1997, "commercial center", "Hong Kong", "Hong Kong", Season::Summer, TimeOfDay::Dusk, Weather::Rain, "Police Story; Hard Boiled; Face/Off"),
    (10, 2010, "medina rooftops", "Tangier", "Morocco", Season::Spring, TimeOfDay::Day, Weather::Clear, "The Bourne Ultimatum; Inception"),
];
