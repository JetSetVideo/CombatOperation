//! co_ballistics — every projectile tracked: flight, penetration, ricochet,
//! deformation, spall, layered body tissue + armour, lag-compensation history.
//! Owner: lane BALLISTICS. See docs/wave1/BRIEF.md and docs/wave1/BALLISTICS-NOTES.md.
//!
//! Pure Rust, deterministic, no Bevy. The client drives it through
//! [`step_into`] with a [`BallisticWorld`] adapter; tests use [`mock::MockWorld`].
//!
//! All numbers are game-tuned (not engineering data):
//! * flight: semi-implicit Euler, sub-steps of at most [`MAX_SUB_DT`], gravity +
//!   quadratic drag `a = g - k_eff |v| v`, exact segment tests per sub-step;
//! * solid cost: `E_cost = L_path * R_material * A_0 * deform_factor * exit_factor`
//!   (see [`solid::penetrate`]);
//! * body cost: the same law layer by layer (armour, skin/flesh, skull/ribs, long
//!   bone), damage `= f(delivered) * part.damage_multiplier()` (see [`body`]).

pub mod blast;
pub mod body;
pub mod dart;
pub mod grenade;
pub mod history;
pub mod mock;
pub mod projectile;
pub mod solid;
pub mod step;
pub mod table;
pub mod tracer;
pub mod world;

pub use grenade::{preview, step_grenade, DetonateCause, GrenadeEvent, GrenadeParams, GrenadeRound, Preview};
pub use tracer::{is_tracer, tracer_every};
pub use body::{wound_damage, Armour, BodyResult};
pub use history::HitboxHistory;
pub use projectile::{Construction, Projectile, ProjectileKind};
pub use solid::{penetrate, ricochet_chance, Outcome, SolidInteraction};
pub use step::{step, step_into, BallisticEvent};
pub use world::{BallisticWorld, BodyCandidate, NearCandidate, SolidRef};

/// Longest integration sub-step (s). A 900 m/s round moves 7.5 m per sub-step;
/// every sub-step segment is ray-tested exactly, so nothing tunnels.
pub const MAX_SUB_DT: f32 = 1.0 / 120.0;
/// Speed of sound (m/s): above it a passing round makes a supersonic crack.
pub const SPEED_OF_SOUND: f32 = 343.0;
/// Below this kinetic energy (J) a projectile is considered spent.
pub const MIN_ENERGY_J: f32 = 1.0;
/// Radius (m) around an actor inside which a passing round is a near miss.
pub const NEAR_MISS_RADIUS: f32 = 1.5;
/// Max interactions (surfaces/bodies) handled per sub-step (runaway guard).
pub const MAX_INTERACTIONS_PER_SUBSTEP: usize = 8;
