//! Physical materials. Ballistics reads hardness/density, destruction reads the
//! thermal/electrical/elastic terms, audio reads `acoustic_absorption`.
//! Values are game-tuned approximations, not engineering references.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum MaterialId {
    Air,
    Wood,
    Plywood,
    Drywall,
    Plaster,
    Brick,
    Concrete,
    ReinforcedConcrete,
    Steel,
    SheetMetal,
    Glass,
    Sand,
    Dirt,
    Water,
    Fabric,
    Rubber,
    Flesh,
    Bone,
    Kevlar,
    Ice,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialProps {
    /// kg/m^3
    pub density: f32,
    /// Energy a projectile loses per metre of material per mm^2 of frontal area (J / (m*mm^2)).
    /// Drives penetration depth: depth = E / (resistance * area).
    pub penetration_resistance: f32,
    /// Incidence angle (deg from normal) beyond which projectiles tend to ricochet.
    pub ricochet_angle_deg: f32,
    /// 0..1 restitution for debris and ricochets.
    pub elasticity: f32,
    /// W/(m*K)
    pub thermal_conductivity: f32,
    /// 0..1 normalised electrical conductivity (1 = steel/water-ish conductor).
    pub electrical_conductivity: f32,
    /// Kelvin; f32::INFINITY = not flammable.
    pub ignition_temp: f32,
    /// J/(kg*K)
    pub specific_heat: f32,
    /// Hit points per m^3 before a chunk breaks.
    pub structural_strength: f32,
    /// 0..1 how much sound energy one layer absorbs.
    pub acoustic_absorption: f32,
    /// 0..1 how much light passes (glass, fabric).
    pub transparency: f32,
}

impl MaterialId {
    pub fn props(self) -> MaterialProps {
        use MaterialId::*;
        let p = |density, pen, rico, el, th, el_c, ign, sh, st, ac, tr| MaterialProps {
            density,
            penetration_resistance: pen,
            ricochet_angle_deg: rico,
            elasticity: el,
            thermal_conductivity: th,
            electrical_conductivity: el_c,
            ignition_temp: ign,
            specific_heat: sh,
            structural_strength: st,
            acoustic_absorption: ac,
            transparency: tr,
        };
        const INF: f32 = f32::INFINITY;
        match self {
            Air => p(1.2, 0.0, 90.0, 0.0, 0.026, 0.0, INF, 1005.0, 0.0, 0.0, 1.0),
            Wood => p(600.0, 55.0, 80.0, 0.35, 0.15, 0.02, 573.0, 1700.0, 4.0e4, 0.25, 0.0),
            Plywood => p(550.0, 45.0, 80.0, 0.3, 0.13, 0.02, 553.0, 1700.0, 2.5e4, 0.2, 0.0),
            Drywall => p(700.0, 18.0, 85.0, 0.1, 0.17, 0.01, 773.0, 1090.0, 8.0e3, 0.35, 0.0),
            Plaster => p(1100.0, 30.0, 82.0, 0.1, 0.5, 0.01, INF, 1000.0, 1.5e4, 0.3, 0.0),
            Brick => p(1900.0, 260.0, 72.0, 0.15, 0.7, 0.01, INF, 840.0, 9.0e4, 0.4, 0.0),
            Concrete => p(2400.0, 420.0, 70.0, 0.15, 1.4, 0.05, INF, 880.0, 1.6e5, 0.45, 0.0),
            ReinforcedConcrete => p(2500.0, 650.0, 68.0, 0.2, 1.7, 0.3, INF, 880.0, 3.0e5, 0.5, 0.0),
            Steel => p(7850.0, 2600.0, 60.0, 0.6, 50.0, 1.0, INF, 490.0, 2.0e6, 0.1, 0.0),
            SheetMetal => p(7850.0, 1500.0, 55.0, 0.55, 50.0, 1.0, INF, 490.0, 2.0e5, 0.05, 0.0),
            Glass => p(2500.0, 25.0, 75.0, 0.05, 1.0, 0.0, INF, 840.0, 3.0e3, 0.1, 0.9),
            Sand => p(1600.0, 380.0, 88.0, 0.05, 0.3, 0.0, INF, 830.0, 1.0e4, 0.6, 0.0),
            Dirt => p(1500.0, 300.0, 86.0, 0.05, 0.5, 0.05, INF, 800.0, 1.0e4, 0.6, 0.0),
            Water => p(1000.0, 140.0, 84.0, 0.0, 0.6, 0.6, INF, 4186.0, 0.0, 0.2, 0.7),
            Fabric => p(300.0, 6.0, 89.0, 0.2, 0.05, 0.0, 523.0, 1300.0, 2.0e3, 0.7, 0.3),
            Rubber => p(1100.0, 60.0, 85.0, 0.8, 0.16, 0.0, 623.0, 2000.0, 3.0e4, 0.5, 0.0),
            Flesh => p(1050.0, 12.0, 88.0, 0.3, 0.5, 0.4, INF, 3500.0, 0.0, 0.5, 0.0),
            Bone => p(1900.0, 90.0, 80.0, 0.2, 0.3, 0.1, INF, 1300.0, 0.0, 0.3, 0.0),
            Kevlar => p(1440.0, 900.0, 85.0, 0.4, 0.04, 0.0, 700.0, 1420.0, 0.0, 0.4, 0.0),
            Ice => p(917.0, 60.0, 78.0, 0.1, 2.2, 0.0, INF, 2100.0, 2.0e4, 0.1, 0.6),
        }
    }

    pub fn flammable(self) -> bool {
        self.props().ignition_temp.is_finite()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concrete_harder_than_wood() {
        assert!(MaterialId::Concrete.props().penetration_resistance > MaterialId::Wood.props().penetration_resistance);
        assert!(MaterialId::Wood.flammable());
        assert!(!MaterialId::Steel.flammable());
    }
}
