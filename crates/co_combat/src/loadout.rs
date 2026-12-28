//! Loadout: carried weapons + kit -> mass, bulk -> movement modifiers (MOTION reads
//! them through `LoadoutView`).
//!
//! ```text
//! total_mass = KIT_KG + sum(weapon mass) + sum(ammo mass)      (ammo: 0.012 kg/round, throwables count once)
//! bulk       = clamp(0.6 * active.bulk + 0.25 * sum(other long-gun bulk), 0, 1)
//! load       = max(0, total_mass - FREE_KG) / LOAD_SPAN_KG    (0 = light kit, 1 = very heavy)
//! speed  = clamp(1 - 0.35*load - 0.12*bulk, 0.55, 1)
//! accel  = clamp(1 - 0.45*load - 0.20*bulk, 0.45, 1)
//! jump   = clamp(1 - 0.40*load - 0.10*bulk, 0.50, 1)
//! stride = clamp(1 - 0.15*load - 0.08*bulk, 0.75, 1)          (shorter steps under load)
//! sway   = 1 + 0.60*load + 0.50*bulk                           (body sway amplitude multiplier)
//! ```
use crate::weapons::WeaponDef;
use serde::{Deserialize, Serialize};

pub const KIT_KG: f32 = 6.0;
pub const FREE_KG: f32 = 9.0;
pub const LOAD_SPAN_KG: f32 = 30.0;
pub const AMMO_KG_PER_ROUND: f32 = 0.012;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MovementModifiers {
    pub speed: f32,
    pub accel: f32,
    pub jump: f32,
    pub stride: f32,
    pub sway: f32,
}

impl Default for MovementModifiers {
    fn default() -> Self {
        Self { speed: 1.0, accel: 1.0, jump: 1.0, stride: 1.0, sway: 1.0 }
    }
}

/// Pure mass/bulk -> modifiers (callable by MOTION directly from `LoadoutView`).
pub fn movement_modifiers(total_mass: f32, bulk: f32) -> MovementModifiers {
    let load = ((total_mass - FREE_KG).max(0.0) / LOAD_SPAN_KG).min(1.5);
    let bulk = bulk.clamp(0.0, 1.0);
    MovementModifiers {
        speed: (1.0 - 0.35 * load - 0.12 * bulk).clamp(0.55, 1.0),
        accel: (1.0 - 0.45 * load - 0.20 * bulk).clamp(0.45, 1.0),
        jump: (1.0 - 0.40 * load - 0.10 * bulk).clamp(0.50, 1.0),
        stride: (1.0 - 0.15 * load - 0.08 * bulk).clamp(0.75, 1.0),
        sway: 1.0 + 0.60 * load + 0.50 * bulk,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loadout {
    pub slots: Vec<WeaponDef>,
    pub active: usize,
    /// Reserve rounds per slot (magazine contents are tracked by the client).
    pub reserve: Vec<u32>,
}

impl Loadout {
    pub fn new(slots: Vec<WeaponDef>) -> Self {
        let reserve = slots.iter().map(|d| if d.throwable.is_some() { 2 } else { d.mag * 3 }).collect();
        Self { slots, active: 0, reserve }
    }

    /// Put the dart pistol in the place of `out` with `darts` in all (one loaded). False when `out` is not carried.
    pub fn issue_darts(&mut self, out: &str, darts: u32) -> bool {
        let Some(i) = self.slots.iter().position(|d| d.id == out) else { return false };
        self.slots[i] = crate::weapons::dart_pistol();
        self.reserve[i] = darts.saturating_sub(1);
        true
    }

    pub fn from_ids(ids: &[&str]) -> Self {
        Self::new(ids.iter().filter_map(|id| crate::weapons::by_id(id)).collect())
    }

    pub fn active_def(&self) -> &WeaponDef {
        &self.slots[self.active]
    }

    pub fn total_mass(&self) -> f32 {
        let mut m = KIT_KG;
        for (d, r) in self.slots.iter().zip(&self.reserve) {
            m += d.mass_kg;
            if d.throwable.is_some() {
                m += d.mass_kg * *r as f32;
            } else {
                m += AMMO_KG_PER_ROUND * (*r + d.mag) as f32 * d.caliber.map(|c| (c.props().mass * 80.0).clamp(0.4, 4.0)).unwrap_or(1.0);
            }
        }
        m
    }

    pub fn bulk(&self) -> f32 {
        let a = self.active_def().bulk;
        let others: f32 = self.slots.iter().enumerate().filter(|(i, d)| *i != self.active && d.is_long_gun()).map(|(_, d)| d.bulk).sum();
        (0.6 * a + 0.25 * others).clamp(0.0, 1.0)
    }

    pub fn modifiers(&self) -> MovementModifiers {
        movement_modifiers(self.total_mass(), self.bulk())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavier_is_slower_on_every_axis() {
        let light = movement_modifiers(10.0, 0.1);
        let heavy = movement_modifiers(30.0, 0.6);
        assert!(heavy.speed < light.speed);
        assert!(heavy.accel < light.accel);
        assert!(heavy.jump < light.jump);
        assert!(heavy.stride < light.stride);
        assert!(heavy.sway > light.sway);
        let floor = movement_modifiers(500.0, 1.0);
        assert!(floor.speed >= 0.55 && floor.accel >= 0.45 && floor.jump >= 0.5);
    }

    #[test]
    fn sniper_kit_heavier_than_pistol_kit() {
        let spy = Loadout::from_ids(&["p22s", "flash"]);
        let heavy = Loadout::from_ids(&["p9", "am50", "br762", "frag"]);
        assert!(heavy.total_mass() > spy.total_mass());
        assert!(heavy.modifiers().speed < spy.modifiers().speed);
        let mut h = heavy.clone();
        h.active = 1; // .50 in hands
        assert!(h.bulk() > heavy.bulk());
    }
}
