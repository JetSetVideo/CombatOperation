//! Event bus payloads. The simulation emits these; the client (HUD, comic
//! panels, audio, camera), AI hearing, scoring, telemetry and the network
//! layer all consume the same stream. Serialisable for replays and netcode.
use crate::{BodyPart, Caliber, MaterialId};
use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub struct EntityId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub struct Tick(pub u32);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum GameEvent {
    ShotFired { shooter: EntityId, origin: Vec3, dir: Vec3, caliber: Caliber, suppressed: bool },
    /// A projectile met a surface (world or body).
    Impact { projectile: u32, pos: Vec3, normal: Vec3, material: MaterialId, energy_j: f32 },
    /// The projectile went through and came out the other side.
    Penetration { projectile: u32, entry: Vec3, exit: Vec3, material: MaterialId, energy_left_j: f32 },
    Ricochet { projectile: u32, pos: Vec3, new_dir: Vec3 },
    BodyHit {
        victim: EntityId,
        shooter: EntityId,
        part: BodyPart,
        pos: Vec3,
        dir: Vec3,
        damage: f32,
        energy_j: f32,
        /// Tracked projectile id (BALLISTICS) when a bullet / pellet / fragment did it; None for blasts, fire, falls.
        #[serde(default)]
        projectile: Option<u32>,
    },
    Killed { victim: EntityId, killer: EntityId, part: BodyPart },
    /// Anything audible. AI hearing and the visual onomatopoeia read this.
    Noise { pos: Vec3, loudness: f32, kind: NoiseKind, source: EntityId },
    Destroyed { chunk: u32, pos: Vec3, material: MaterialId },
    Ignited { pos: Vec3, material: MaterialId },
    Flash { pos: Vec3, intensity: f32 },
    ObjectiveCompleted { id: u32 },
    WeaponSwitched { who: EntityId, from: u8, to: u8, seconds: f32 },
    /// A projectile passed close to an actor without hitting (suppression, whiz/crack).
    NearMiss { victim: EntityId, shooter: EntityId, distance: f32, pos: Vec3 },
    /// A bot reached an alarm interactive (AI lane). MISSIONS/HUD react.
    AlarmRaised { by: EntityId, pos: Vec3, interactive: u32 },
    /// A smoke screen starts here (radius m, seconds). COMBAT emits; FX draws, AI sight treats it as opaque.
    SmokeDeployed { pos: Vec3, radius: f32, seconds: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NoiseKind {
    Gunshot,
    SuppressedShot,
    Footstep,
    Landing,
    Impact,
    Glass,
    Explosion,
    Voice,
    Door,
    /// Supersonic bullet crack where a round passed ("shot AT me", not just "a shot").
    Crack,
}
