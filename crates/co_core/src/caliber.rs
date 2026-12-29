//! Calibers. Period-appropriate for missions from the 1950s to the 2010s.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Caliber {
    /// .22 LR — silenced pistols (1950s-60s spy gear).
    Lr22,
    /// 7.65 mm Browning / .32 ACP.
    Acp32,
    /// 9x19 mm Parabellum.
    Para9,
    /// .45 ACP.
    Acp45,
    /// .357 Magnum.
    Magnum357,
    /// 5.56x45 mm NATO.
    Nato556,
    /// 7.62x39 mm.
    Soviet762x39,
    /// 7.62x51 mm NATO.
    Nato762,
    /// .338 Lapua Magnum (sniper).
    Lapua338,
    /// 12.7x99 mm / .50 BMG.
    Bmg50,
    /// 12 gauge buckshot (handled as 9 pellets).
    Gauge12,
    /// Crossbow bolt (XIII homage).
    Bolt,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaliberProps {
    /// Projectile mass, kg.
    pub mass: f32,
    /// Diameter, mm.
    pub diameter_mm: f32,
    /// Typical muzzle velocity, m/s.
    pub muzzle_velocity: f32,
    /// Drag factor k in a = -k * |v| * v (1/m). Higher = slows faster.
    pub drag_k: f32,
    /// Pellets per shot.
    pub pellets: u8,
    /// Loudness at 1 m (relative 0..1+), before suppressors.
    pub loudness: f32,
}

impl CaliberProps {
    pub fn frontal_area_mm2(&self) -> f32 {
        std::f32::consts::PI * (self.diameter_mm * 0.5).powi(2)
    }
    pub fn muzzle_energy(&self) -> f32 {
        0.5 * self.mass * self.muzzle_velocity * self.muzzle_velocity
    }
}

impl Caliber {
    pub const ALL: [Caliber; 12] = {
        use Caliber::*;
        [Lr22, Acp32, Para9, Acp45, Magnum357, Nato556, Soviet762x39, Nato762, Lapua338, Bmg50, Gauge12, Bolt]
    };
    pub fn props(self) -> CaliberProps {
        use Caliber::*;
        let p = |mass_g: f32, d, v, k, pellets, loud| CaliberProps {
            mass: mass_g / 1000.0,
            diameter_mm: d,
            muzzle_velocity: v,
            drag_k: k,
            pellets,
            loudness: loud,
        };
        match self {
            Lr22 => p(2.6, 5.6, 330.0, 0.0030, 1, 0.35),
            Acp32 => p(4.6, 7.65, 300.0, 0.0028, 1, 0.5),
            Para9 => p(8.0, 9.0, 370.0, 0.0024, 1, 0.7),
            Acp45 => p(15.0, 11.5, 260.0, 0.0022, 1, 0.75),
            Magnum357 => p(10.2, 9.1, 440.0, 0.0022, 1, 0.9),
            Nato556 => p(4.0, 5.7, 940.0, 0.0011, 1, 0.95),
            Soviet762x39 => p(7.9, 7.9, 715.0, 0.0012, 1, 0.95),
            Nato762 => p(9.5, 7.8, 840.0, 0.0009, 1, 1.0),
            Lapua338 => p(16.2, 8.6, 900.0, 0.0006, 1, 1.1),
            Bmg50 => p(42.0, 12.9, 890.0, 0.0005, 1, 1.4),
            Gauge12 => p(3.5, 8.4, 400.0, 0.0040, 9, 1.0),
            Bolt => p(25.0, 9.0, 110.0, 0.0010, 1, 0.1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn energy_ordering() {
        assert!(Caliber::Bmg50.props().muzzle_energy() > Caliber::Nato762.props().muzzle_energy());
        assert!(Caliber::Nato762.props().muzzle_energy() > Caliber::Para9.props().muzzle_energy());
    }
}
