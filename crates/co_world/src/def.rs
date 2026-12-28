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
    /// Spot only: half-angle of the lit cone, degrees (drawn light, guards' light level and lamp cones read this one).
    #[serde(default = "default_cone_deg")]
    pub cone_deg: f32,
}

impl LightDef {
    /// (inner, outer) half-angles in radians: full light inside 60 % of the cone.
    pub fn cone_rad(&self) -> (f32, f32) {
        let outer = self.cone_deg.clamp(5.0, 85.0).to_radians();
        (outer * 0.6, outer)
    }
}

/// 0.5 rad, the fixed angle every spot had up to wave 5.
pub fn default_cone_deg() -> f32 {
    0.5f32.to_degrees()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BotSpawnDef {
    pub pos: Vec3,
    pub yaw: f32,
    pub patrol: Vec<Vec3>,
    /// "guard", "sniper", "officer", "civilian", "dog"...
    pub role: String,
    pub weapon_slot: u8,
    /// Gate 6.0: how well he does his job (`Regular` = wave 5 values).
    #[serde(default)]
    pub rank: co_core::Rank,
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
    // ------------------------------------------------------------ wave 5 (CORE contracts, all serde-default)
    /// Gate 6.0: rectangles without base ground (water, pits) and small height grids (ramps, banks). Read by the drawn
    /// ground, feet, navigation, sight and bullets (`co_core::terrain`).
    #[serde(default)]
    pub ground_holes: Vec<co_core::GroundHole>,
    #[serde(default)]
    pub height_patches: Vec<co_core::HeightPatch>,
    /// Ambient air temperature in deg C: the target of Newton barrel cooling (B4) and the cue for breath/heat-haze
    /// effects. Writer: SETS5 (per-level build; `Kit::new` seeds it from `maps::climate`). Readers: ARMS (heat.rs),
    /// FX6 (breath in the cold, haze in the heat).
    #[serde(default = "default_ambient_c")]
    pub ambient_c: f32,
    /// Target vertical relief of the map in metres (D1 altitude: the highest walkable surface SETS5 aims for).
    /// Writer: SETS5 (seeded from `maps::climate`). Readers: VERIFY3 (D1 closure check), CAMERA5 (look-up framing).
    #[serde(default)]
    pub altitude_hint: f32,
    /// Physical, gameplay props (barrels, ammo crates, fuel tanks, window panes). Unlike `props` (decoration) these
    /// are simulated. Writer: SETS5 (placements). Reader: PROPS (spawns + simulates them), TACTICS4 (cover/avoid).
    #[serde(default)]
    pub phys_props: Vec<PhysPropDef>,
    /// Scripted enemy entrance points (D5). Writer: SETS5 (placement) / TACTICS4 (which bots). Reader: TACTICS4
    /// (`plugins/entrances.rs` runs them), FX6 (panel cut-in on `EntranceTrigger`).
    #[serde(default)]
    pub entrances: Vec<EntranceDef>,
    /// Wave 6 (H1): small directed idle scenes. Writer: WORLD (`maps/scenes.rs`). Reader: BRAIN.
    #[serde(default)]
    pub scenes: Vec<SceneDef>,
    /// Wave 6 (E2): ramps with drums behind a rope. The ramp itself is a `HeightPatch` plus solids. Writer: WORLD
    /// (`maps/ramps.rs`). Reader: PROPS.
    #[serde(default)]
    pub drum_ramps: Vec<DrumRampDef>,
    /// Wave 6 (I2, I3): boats and grown plants, drawn from `Grown::mesh`, no colliders. Writer: WORLD. Reader: `plugins/world.rs`.
    #[serde(default)]
    pub grown: Vec<crate::grown::GrownDef>,
}

/// Nine 200 L drums lying behind one taut rope at the top of a ramp (E2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrumRampDef {
    /// mission * 10 + n.
    pub id: u32,
    /// Middle of the foot of the ramp, on the ground.
    pub foot: Vec3,
    /// Unit vector the drums roll along (level, from the top to the foot).
    pub roll: Vec3,
    pub width: f32,
    /// Level length and height of the slope.
    pub run: f32,
    pub rise: f32,
    /// Centres of the drums at rest. Their axis lies across `roll`; the last three rest on the six below.
    pub drums: Vec<Vec3>,
    /// Drum radius and length.
    pub drum: [f32; 2],
    /// The rope from post to post, and the point where a hand or a bullet cuts it.
    pub rope: [Vec3; 2],
    pub cut: Vec3,
    /// "diesel", "lube oil": both need a flame, a bullet does not light them.
    pub contents: String,
    /// Clear ground past the foot, metres. The run-out must stay inside it.
    pub lane: f32,
}

impl DrumRampDef {
    /// Height of the slope `s` metres (level) down from the top edge.
    pub fn slope_y(&self, s: f32) -> f32 {
        self.rise * (1.0 - s / self.run)
    }
}

/// What a man does in a scene: ANIM's five idle acts, the lit flame as its own act (STEALTH prices it apart), hand to a
/// point, and the two acts that come last (`HatOff`, `Boot`; until they exist play `fallback()`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SceneAct {
    /// Drag on a cigarette that already burns.
    Smoke,
    /// Match or lighter, flame up. The only act that blinds.
    LightUp,
    WarmHands,
    Lean,
    /// Speaks to, or listens to, the other actor.
    Talk,
    Stretch,
    /// Palm to `SceneBeat::hand`, holding `SceneBeat::prop`.
    HandTo,
    /// The wind takes his hat and he goes after it (row H2).
    HatOff,
    /// One boot off, sand poured out.
    Boot,
}

impl SceneAct {
    /// What to play while the act itself has no pose.
    pub fn fallback(self) -> SceneAct {
        match self {
            SceneAct::HatOff => SceneAct::Talk,
            SceneAct::Boot => SceneAct::Lean,
            a => a,
        }
    }
}

/// Where the palm goes. Body points move with the man, `At` is a world point within arm's reach of his spot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum HandAt {
    Belt,
    Chest,
    Mouth,
    Crown,
    At(Vec3),
}

/// Small thing in the hand during a beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SceneProp {
    Cigarette,
    Match,
    Cigar,
    Glass,
    Teapot,
    Razor,
    Cap,
    Magazine,
    Notes,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneActor {
    /// Index into `LevelDef::bots`.
    pub bot: usize,
    /// Feet, and the way he faces (forward = (-sin, 0, -cos)).
    pub at: Vec3,
    pub yaw: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneBeat {
    /// Index into `SceneDef::actors`.
    pub actor: usize,
    /// Start and length, seconds from the moment every actor stands on his spot.
    pub t: f32,
    pub dur: f32,
    pub act: SceneAct,
    #[serde(default)]
    pub hand: Option<HandAt>,
    #[serde(default)]
    pub prop: Option<SceneProp>,
}

/// One directed idle scene (H1). It repeats while nobody is suspicious; suspicion of any actor ends it within 0.3 s.
/// An actor who is missing, dead or busy: the others play their own beats without him.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneDef {
    /// mission * 10 + n.
    pub id: u32,
    pub name: String,
    pub actors: Vec<SceneActor>,
    pub beats: Vec<SceneBeat>,
    /// Length of one round, then the patrol goes on for `gap_s`.
    pub loop_s: f32,
    pub gap_s: f32,
    /// The player's chance: seconds from..to of the round, and why.
    pub opening: [f32; 2],
    pub why: String,
    /// Drawn word at a second of the round (LETTER), e.g. the tea.
    #[serde(default)]
    pub word: Option<(f32, String)>,
}

pub fn default_ambient_c() -> f32 {
    18.0
}

/// Kind of a physical prop (wave 5 D3/D4). Not to be confused with `PropShape` (decoration) or
/// `InteractiveKind::ExplosiveBarrel` (the older interactive; PROPS may migrate those).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PropKind {
    /// Red drum: shot/kicked -> leak, ignite, explode, chain.
    ExplosiveBarrel,
    /// Wooden ammo crate: spills ammo when broken, then cooks off in a fire.
    AmmoCrate,
    /// Pressurised fuel tank: shot = leak + fire jet, then explodes.
    FuelTank,
    /// Window pane: cracks where hit, then shatters into floor shards (KRSSH).
    WindowGlass,
}

impl PropKind {
    pub const ALL: [PropKind; 4] = [PropKind::ExplosiveBarrel, PropKind::AmmoCrate, PropKind::FuelTank, PropKind::WindowGlass];
    /// Default size (m) when a placement leaves `size` at zero.
    pub fn default_size(self) -> Vec3 {
        match self {
            PropKind::ExplosiveBarrel => Vec3::new(0.6, 0.9, 0.6),
            PropKind::AmmoCrate => Vec3::new(0.9, 0.5, 0.6),
            PropKind::FuelTank => Vec3::new(1.2, 1.2, 2.6),
            PropKind::WindowGlass => Vec3::new(1.2, 1.4, 0.02),
        }
    }
}

/// One physical prop placement. Writer: SETS5. Reader: PROPS.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhysPropDef {
    pub kind: PropKind,
    /// Centre of the base (feet) of the prop, metres.
    pub pos: Vec3,
    pub yaw: f32,
    /// Zero = `kind.default_size()`.
    #[serde(default)]
    pub size: Vec3,
    #[serde(default)]
    pub tag: String,
}

impl PhysPropDef {
    pub fn size_or_default(&self) -> Vec3 {
        if self.size == Vec3::ZERO {
            self.kind.default_size()
        } else {
            self.size
        }
    }
}

/// How scripted enemies enter (D5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntranceKind {
    Rappel,
    DoorBreach,
    Van,
    Lift,
    Parachute,
}

/// What fires an entrance.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum EntranceCue {
    /// Player enters this box.
    Zone(Aabb),
    /// This objective id completes.
    Objective(u32),
    /// The alarm is raised.
    Alarm,
    /// Seconds of mission run time.
    Time(f32),
}

/// One scripted entrance point. Writer: SETS5/TACTICS4 (see `LevelDef::entrances`). Reader: TACTICS4.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EntranceDef {
    pub id: u32,
    pub kind: EntranceKind,
    /// Where the squad appears (roof edge, door, van rear, lift doors, drop zone centre).
    pub pos: Vec3,
    pub yaw: f32,
    pub cue: EntranceCue,
    /// Bots that enter here ("guard", "heavy"...), spawned when the cue fires.
    pub roles: Vec<String>,
}

/// Mission 11, the villain's lair (wave 5 finale, D7). In CANON.
pub const FINALE_MISSION_ID: u32 = 11;
/// The shooting range (D6). A level id, NOT a CANON mission (like 0 = Proving Ground).
pub const RANGE_LEVEL_ID: u32 = 12;

/// Campaign mission ids in order (CANON ids, 1..=11).
pub fn campaign_ids() -> Vec<u32> {
    CANON.iter().map(|c| c.0).collect()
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

/// The campaign (ten missions 1954-2010 + the wave-5 finale, mission 11), frozen so MAPS, MISSIONS, COMBAT and ART agree.
/// (id, year, location archetype, city, country, season, time, weather, film inspirations)
pub const CANON: [(u32, u32, &str, &str, &str, Season, TimeOfDay, Weather, &str); 11] = [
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
    (11, 2014, "villain lair", "Port-aux-Francais", "Kerguelen Islands", Season::Winter, TimeOfDay::Night, Weather::Rain, "The Spy Who Loved Me; Skyfall; Kingsman: The Secret Service"),
];

impl LevelDef {
    /// The base ground as everybody reads it.
    pub fn terrain(&self) -> co_core::Terrain {
        co_core::Terrain { holes: self.ground_holes.clone(), patches: self.height_patches.clone() }
    }
}
