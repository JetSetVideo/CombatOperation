//! co_core — the frozen contract every lane builds on.
//!
//! Pure Rust (glam + serde only), deterministic, no Bevy. Everything here is
//! shared vocabulary: geometry primitives + ray tests, body parts, materials,
//! calibers, the event bus payloads and a deterministic RNG.
//!
//! Units: metres, kilograms, seconds, joules, kelvin. +Y is up, -Z is "forward"
//! for a character facing yaw 0 (Bevy convention).

pub mod body;
pub mod caliber;
pub mod events;
pub mod geom;
pub mod material;
/// Gate 6.0 (additive): sound vocabulary, base ground, wind.
pub mod onoma;
pub mod rng;
/// Wave 5 (CORE, additive): robot boss part ids.
pub mod rank;
pub mod robot;
pub mod terrain;
pub mod wind;
// wave 8
pub mod brush;
pub mod enclosure;
pub mod gauge;
pub mod sweep;
pub mod water;

pub use body::{BodyPart, BodyRegion, Side};
pub use caliber::{Caliber, CaliberProps};
pub use events::{EntityId, GameEvent, Tick};
pub use geom::{Aabb, Capsule, Ray, RayHit, Sphere};
pub use glam::{Mat3, Quat, Vec2, Vec3};
pub use material::{MaterialId, MaterialProps};
pub use onoma::{CueId, Surface};
pub use rng::Rng;
pub use rank::Rank;
pub use robot::RobotPart;
pub use terrain::{GroundHit, GroundHole, HeightPatch, Terrain};
pub use wind::{gust_at, gust_eta_s, wind_at, WindParams};

/// Fixed simulation tick (server authoritative, multiplayer-ready).
pub const SIM_HZ: u32 = 60;
pub const SIM_DT: f32 = 1.0 / SIM_HZ as f32;
pub const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);
