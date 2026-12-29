//! Wave 6 contracts (gate 6.0). One writer each; types, writers, readers and test hooks are listed in
//! `docs/wave6/CONTRACT.md`. Everything has a default, so levels and scenarios from before load unchanged.
#![allow(dead_code)] // contracts land before their writers (lanes of gates 6.1 to 6.6)
use super::*;
use co_core::{gust_at, gust_eta_s, wind_at, CueId, Surface, WindParams};

/// The gate that is open: rows of later gates stay OFF until the parent raises this number.
pub const OPEN_GATE: u32 = 66;

/// First gate (61 = 6.1) of each row, from `docs/wave6/PROMPT.md` section 5. Rows not listed are always on.
pub fn row_gate(row: &str) -> u32 {
    match row.to_uppercase().as_str() {
        "D2" | "D3" | "D1" | "F2" | "G1" | "A2" => 61,
        "E1" | "B2" | "E5" | "H1" => 62,
        "E2" | "B3" | "G2" | "H2" | "C2" => 63,
        "E3" | "E4" | "E6" | "C1" | "C3" => 64,
        "E7" | "B1" | "A1" => 65,
        "F1" | "I1" | "I2" | "I3" | "I4" => 66,
        _ => 0,
    }
}

/// Is this row of the wave switched off? `CO_W6_OFF=C3,E7` (or `ALL`) wins, then `CO_W6_ON=E1` (or `ALL`) opens a row
/// before its gate, else `OPEN_GATE` decides. Read once.
pub fn w6_off(row: &str) -> bool {
    static LISTS: std::sync::OnceLock<[Vec<String>; 2]> = std::sync::OnceLock::new();
    let [off, on] = LISTS.get_or_init(|| ["CO_W6_OFF", "CO_W6_ON"].map(|k| std::env::var(k).unwrap_or_default().split(',').map(|s| s.trim().to_uppercase()).collect()));
    row_is_off(off, on, row)
}

fn row_is_off(off: &[String], on: &[String], row: &str) -> bool {
    row_listed(off, row) || (row_gate(row) > OPEN_GATE && !row_listed(on, row))
}

fn row_listed(list: &[String], row: &str) -> bool {
    list.iter().any(|r| r == &row.to_uppercase() || r == "ALL")
}

// ------------------------------------------------------------------ condition of a body

/// What a body is going through, LOWEST priority first (the derived order IS the priority). A missing weapon is not a
/// condition (`ArmClass::Unarmed`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CondKind {
    #[default]
    Fine,
    Stunned,
    /// Knocked down, then getting up.
    Down,
    Surrendered,
    /// Hostage.
    Held,
    Asleep,
    /// In the air.
    Thrown,
    Dead,
}

impl CondKind {
    pub const ALL: [CondKind; 8] = [CondKind::Fine, CondKind::Stunned, CondKind::Down, CondKind::Surrendered, CondKind::Held, CondKind::Asleep, CondKind::Thrown, CondKind::Dead];
    /// Ends by itself when the clock runs out (the others end by `ConditionRequest` or `pose_ready`).
    pub fn timed(self) -> bool {
        matches!(self, CondKind::Stunned | CondKind::Down | CondKind::Asleep)
    }
}

/// The council's `Condition` (Bevy's prelude already has a trait of that name).
/// Writer: `plugins/status.rs` (kind, times, by) and MOTION (`pose_ready` only). Readers: BRAIN MOTION FX HUD DOG WORLD.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct ConditionC {
    pub kind: CondKind,
    pub left_s: f32,
    pub total_s: f32,
    pub by: Option<EntityId>,
    /// MOTION: the body has landed (Thrown -> Down) / stands again (Down -> Fine).
    pub pose_ready: bool,
}

impl ConditionC {
    /// Apply a request. A higher kind replaces a lower one, the same kind keeps the longer clock, a lower kind is refused;
    /// `Fine` = release, which ends everything except Thrown and Dead. Returns true when something changed.
    pub fn apply(&mut self, kind: CondKind, seconds: f32, by: Option<EntityId>) -> bool {
        let release = kind == CondKind::Fine;
        if release && (self.kind == CondKind::Fine || self.kind >= CondKind::Thrown) || !release && kind < self.kind {
            return false;
        }
        if kind == self.kind {
            let longer = kind.timed() && seconds > self.left_s;
            if longer {
                (self.left_s, self.total_s, self.by) = (seconds, seconds, by);
            }
            return longer;
        }
        *self = ConditionC { kind, left_s: if release { 0.0 } else { seconds }, total_s: if release { 0.0 } else { seconds }, by, pose_ready: false };
        true
    }

    /// Advance the clock. Thrown ends on landing (-> Down for `DOWN_AFTER_THROW_S`), Down when the body stands again.
    pub fn tick(&mut self, dt: f32) {
        self.left_s = (self.left_s - dt).max(0.0);
        let next = match self.kind {
            CondKind::Thrown if self.pose_ready => Some((CondKind::Down, DOWN_AFTER_THROW_S)),
            CondKind::Down if self.left_s <= 0.0 && self.pose_ready => Some((CondKind::Fine, 0.0)),
            CondKind::Stunned | CondKind::Asleep if self.left_s <= 0.0 => Some((CondKind::Fine, 0.0)),
            _ => None,
        };
        if let Some((kind, s)) = next {
            *self = ConditionC { kind, left_s: s, total_s: s, by: self.by, pose_ready: false };
        }
    }
}

pub const DOWN_AFTER_THROW_S: f32 = 1.2;

/// Any lane -> `status.rs`, which applies the priority. `kind = Fine` releases.
#[derive(Event, Clone, Copy, Debug)]
pub struct ConditionRequest {
    pub victim: EntityId,
    pub kind: CondKind,
    pub seconds: f32,
    pub by: Option<EntityId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PuppetBy {
    Hostage,
    Thrown,
    Asleep,
    Fetch,
    Entrance,
}

/// This bot is driven by another system in its own file: `brain` skips it, `snapshot_bots` still sees it. Inserted and
/// removed by the driving system. The word FOLLOWS the driver (Held -> Asleep keeps the link for 0.4 s).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Puppet {
    pub by: PuppetBy,
}

// ------------------------------------------------------------------ hits that are not hits

/// A body leaves the ground (blast, drum). Also sent for corpses. Writer: ARMS (`launcher.rs`), PROPS (drums).
#[derive(Event, Clone, Copy, Debug)]
pub struct Launched {
    pub victim: EntityId,
    /// impulse / body mass, m/s.
    pub velocity: Vec3,
    /// rad/s.
    pub spin: Vec3,
    pub lethal: bool,
}

/// A dart went in. Never a `BodyHit` (that would wake the whole block). Writer: ARMS.
#[derive(Event, Clone, Copy, Debug)]
pub struct Sedated {
    pub victim: EntityId,
    pub by: EntityId,
    pub part: BodyPart,
    pub seconds_to_sleep: f32,
}

/// A weapon was shot out of the hands. Never a `BodyHit`. Writer: ARMS.
#[derive(Event, Clone, Debug)]
pub struct Disarmed {
    pub victim: EntityId,
    pub by: EntityId,
    pub pos: Vec3,
    pub dir: Vec3,
    /// Catalogue id.
    pub weapon: String,
    /// Rifle, shotgun or .357: the gun is broken, not only knocked away.
    pub broken: bool,
}

/// A gun on the floor. Writer: GEAR (spawns, `at_rest`), whoever walks to it sets `claimed_by`.
#[derive(Component, Clone, Debug, Default)]
pub struct GroundWeapon {
    pub weapon: String,
    pub rounds: u32,
    pub at_rest: bool,
    pub broken: bool,
    pub claimed_by: Option<EntityId>,
}

// ------------------------------------------------------------------ look of a body

/// Rank of a guard. Writer: BRAIN at spawn, from `BotSpawnDef.rank`. Readers: BRAIN, GEAR (hats), RIG (arm blocks).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RankC(pub co_core::Rank);

/// Limb rolls beside the frozen `Pose`. Writer: MOTION (with `PoseC`). Reader: RIG.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct PoseTwistC(pub co_body::PoseTwist);

/// The ink shadow a guard may notice: outline on the floor or wall. Writer: BRAIN (`co_ai::shadow`). Reader: LIGHT, which
/// draws it only where the lamp's `draws_shadow` is `Ink`.
#[derive(Component, Clone, Debug, Default)]
pub struct CastShadow {
    pub points: Vec<Vec3>,
    /// Index into `WorldLights.lights`; None = sun or moon.
    pub source: Option<usize>,
    /// 0..1.
    pub strength: f32,
}

// ------------------------------------------------------------------ weather, one for all

/// Writer: `plugins/world.rs` (at load + the clock). Readers: everybody who moves, sounds or cools with the weather.
#[derive(Resource, Clone, Debug)]
pub struct Environment {
    pub weather: co_world::Weather,
    pub temp_c: f32,
    pub wind: WindParams,
    /// Clock of the gusts, simulation seconds.
    pub now: f32,
    /// 0 = dry, 1 = soaked.
    pub wet01: f32,
    /// 0..1; used by the drawn sun and the AI sun alike.
    pub cloud_cover: f32,
    /// Weather + wind + machines, loudness units (gunshot = 1). Guards hear through it; gunfire is NOT in it.
    pub noise_floor: f32,
    /// Base ground of the level.
    pub surface: Surface,
}

impl Default for Environment {
    fn default() -> Self {
        Self { weather: co_world::Weather::Clear, temp_c: 18.0, wind: WindParams::default(), now: 0.0, wet01: 0.0, cloud_cover: 0.0, noise_floor: 0.02, surface: Surface::Stone }
    }
}

impl Environment {
    /// Wind velocity at a place, m/s.
    pub fn wind_at(&self, pos: Vec3) -> Vec3 {
        wind_at(&self.wind, pos, self.now)
    }
    /// 0..1 strength of the gust at a place, and its id.
    pub fn gust(&self, pos: Vec3) -> (f32, i64) {
        gust_at(&self.wind, pos, self.now)
    }
    pub fn gust_eta_s(&self, pos: Vec3) -> f32 {
        gust_eta_s(&self.wind, pos, self.now)
    }
    /// Weather of a level. Mean and peak follow the canon weather; the seed is the mission.
    pub fn of_level(def: &co_world::LevelDef, weather: co_world::Weather, night: bool) -> Self {
        use co_world::Weather as W;
        let (mean, peak, wet01, cloud_cover, quiet) = match weather {
            W::Clear => (2.0, 5.0, 0.0, 0.1, if night { 0.015 } else { 0.020 }),
            W::Overcast => (3.0, 7.0, 0.1, 0.9, 0.020),
            W::Rain => (4.0, 9.0, 1.0, 1.0, 0.060),
            W::Snow => (3.0, 7.0, 0.3, 0.8, 0.010),
            W::Fog => (1.0, 2.0, 0.4, 0.7, 0.020),
            W::Storm => (12.0, 22.0, 1.0, 1.0, 0.150),
        };
        // WORLD H2: mean and 2 s gust peak of each place, m/s; the weather decides only where the table is silent. With the row off the
        // wind stays what it was: smoke, plants and page words read it too.
        let (mean, peak) = if w6_off("H2") { (mean, peak) } else { wind_of_place(def.mission_id).unwrap_or((mean, peak)) };
        let a = def.mission_id as f32 * 2.399;
        let snowy = weather == W::Snow;
        Self {
            weather,
            temp_c: def.ambient_c,
            wind: WindParams { dir: Vec3::new(a.cos(), 0.0, a.sin()), mean, peak, seed: def.mission_id + 1, ..Default::default() },
            now: 0.0,
            wet01,
            cloud_cover,
            noise_floor: quiet,
            surface: if snowy { Surface::PackedSnow } else { Surface::of(def.ground, "") },
        }
    }
}

/// WORLD's H2 table (council/WORLD.md): (mean, gust peak), m/s. A hat lifts at 11 (peaked cap) or 17 (beret).
pub fn wind_of_place(mission: u32) -> Option<(f32, f32)> {
    Some(match mission {
        1 => (4.0, 8.0),
        2 => (3.0, 6.0),
        3 => (6.0, 10.0),
        4 => (2.0, 4.0),
        5 => (1.0, 2.0),
        6 => (9.0, 19.0),
        7 => (3.0, 9.0),
        8 => (7.0, 14.0),
        9 => (4.0, 8.0),
        10 => (8.0, 15.0),
        11 => (10.0, 20.0),
        _ => return None,
    })
}

// ------------------------------------------------------------------ drawn sound

/// Please draw this sound. Any lane -> FX only. Guards never read it: they hear `GameEvent::Noise`, and a cue with a
/// matching `Noise` carries the SAME loudness.
#[derive(Event, Clone, Copy, Debug)]
pub struct SoundCue {
    pub cue: CueId,
    pub pos: Vec3,
    /// Surface it is written on (None = in the air).
    pub normal: Option<Vec3>,
    pub vel: Vec3,
    /// Gunshot = 1.
    pub loud: f32,
    /// 0 = impulse.
    pub dur_s: f32,
    pub surface: Surface,
    pub source: EntityId,
    /// Lasting sound: the same id every frame while it lasts.
    pub hold: Option<u32>,
}

// ------------------------------------------------------------------ flash, context

/// The one flash limiter. Writer of the setting: LIGHT / settings; anyone who brightens the page calls `ask`.
#[derive(Resource, Clone, Copy, Debug, Default, Deref, DerefMut)]
pub struct FlashBudget(pub co_combat::flash::FlashBudget);

/// Inside `CoSet::Script`, after the harness: lanes submit candidates, then `context.rs` picks. Actors on the tag run later.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ContextSet {
    Submit,
    Pick,
}

/// Things HAND could act on this frame, submitted by their lanes in `ContextSet::Submit`, cleared by `context.rs` after picking.
#[derive(Resource, Clone, Debug, Default)]
pub struct ContextCandidates(pub Vec<co_input::context::Candidate>);

/// The one tag of this frame and what was pressed on it. Writer: `plugins/context.rs`. Readers: mission, player, range,
/// HUD, later ARMS / PROPS / DOG. Nobody but `net.rs` reads the raw interact key.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct ContextAction {
    pub tag: Option<co_input::context::Tag>,
    pub hand_pressed: bool,
    pub strike_pressed: bool,
}

impl ContextAction {
    /// HAND was pressed this frame on exactly this target.
    pub fn hand_on(&self, target: co_input::context::Target) -> bool {
        self.hand_pressed && self.tag.is_some_and(|t| t.target == target)
    }
    /// STRIKE was pressed and means a kick here.
    pub fn kick(&self) -> bool {
        self.strike_pressed && self.tag.is_none_or(|t| t.strike == co_input::context::Strike::Kick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn condition_priority_over_all_64_pairs() {
        use CondKind::*;
        for a in CondKind::ALL {
            for b in CondKind::ALL {
                let mut c = ConditionC { kind: a, left_s: 5.0, total_s: 5.0, ..Default::default() };
                let changed = c.apply(b, 2.0, None);
                let want = if b == Fine { if a >= Thrown { a } else { Fine } } else { a.max(b) };
                assert_eq!((c.kind, changed), (want, want != a), "{a:?} + {b:?}");
            }
        }
        assert!(Dead > Thrown && Thrown > Asleep && Asleep > Held && Held > Surrendered && Surrendered > Down && Down > Stunned && Stunned > Fine);
    }

    #[test]
    fn a_thrown_man_lands_lies_and_stands_up() {
        let mut c = ConditionC::default();
        assert!(c.apply(CondKind::Thrown, 0.0, Some(EntityId(1))));
        c.tick(5.0);
        assert_eq!(c.kind, CondKind::Thrown, "the clock never lands him, his body does");
        c.pose_ready = true;
        c.tick(0.1);
        assert_eq!((c.kind, c.pose_ready), (CondKind::Down, false));
        c.tick(DOWN_AFTER_THROW_S + 0.1);
        assert_eq!(c.kind, CondKind::Down, "still getting up");
        c.pose_ready = true;
        c.tick(0.1);
        assert_eq!(c.kind, CondKind::Fine);
        c.apply(CondKind::Asleep, 2.0, None);
        assert!(!c.apply(CondKind::Asleep, 1.0, None) && c.apply(CondKind::Asleep, 3.0, None));
        c.tick(3.1);
        assert_eq!(c.kind, CondKind::Fine);
    }

    /// H2: without the table M6 blew at 7 m/s and no hat could ever fly there.
    #[test]
    fn every_mission_has_its_wind() {
        for m in 1..=11 {
            let (mean, peak) = wind_of_place(m).unwrap();
            assert!(mean > 0.0 && peak >= mean && peak <= 22.0, "M{m}");
            let def = co_world::maps::level(m).unwrap();
            let e = Environment::of_level(&def, co_world::Weather::Overcast, false);
            assert_eq!((e.wind.mean, e.wind.peak), if w6_off("H2") { (3.0, 7.0) } else { (mean, peak) });
        }
        assert!(wind_of_place(6).unwrap().1 > 17.0 && wind_of_place(0).is_none());
    }

    #[test]
    fn switch_list() {
        let l: Vec<String> = ["C3", "E7"].map(String::from).to_vec();
        assert!(row_listed(&l, "c3") && row_listed(&l, "E7") && !row_listed(&l, "E") && row_listed(&["ALL".into()], "H2"));
    }

    #[test]
    fn later_gates_stay_closed_until_opened() {
        let l = |s: &str| s.split(',').map(str::to_string).collect::<Vec<_>>();
        for r in ["D2", "E1", "E2", "E6", "E7", "I4"] {
            assert_eq!(row_is_off(&l(""), &l(""), r), row_gate(r) > OPEN_GATE, "{r}");
        }
        assert!(!row_is_off(&l(""), &l("F1"), "f1"));
        assert!(row_is_off(&l("F1"), &l("ALL"), "F1"), "off wins");
        assert!(row_is_off(&l("ALL"), &l(""), "D2"));
    }
}
