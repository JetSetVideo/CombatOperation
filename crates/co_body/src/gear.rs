//! Weapon models (pure data, GEAR lane): stylised comic guns built from boxes,
//! cylinders and spheres, the grip points two-hand IK needs, carry spots
//! (holster / sling / belt) in body-frame space, and a tiny drop simulation
//! for weapons that fall when their owner dies.
//!
//! Weapon-local space: origin = BUTT end on the bore axis, -Z toward the muzzle
//! (`muzzle = (0, 0, -length)`), +Y up (sights on top), +X = right side (bolt
//! handles stick out to +X). Grip distances are measured from the butt along
//! the bore, exactly like `state::WeaponGrip` (`grip_from_butt`, `foregrip_from_butt`).
//!
//! Body frames (`frame_rot` below) use the rig convention: columns +X right,
//! +Y up the bone, +Z back (Bevy -Z forward).
use glam::{Mat3, Quat, Vec3};

/// Silhouette family. One model per family, scaled to the catalogue length.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GunFamily {
    Pistol,
    Revolver,
    /// Stamped-steel tube SMG (1950s).
    TubeSmg,
    /// Drum-fed wooden SMG.
    DrumSmg,
    /// Compact polymer SMG with a curved magazine.
    CompactSmg,
    BattleRifle,
    /// Curved-magazine wooden assault rifle (1950s-60s).
    ClassicAssault,
    /// Black polymer rifle with a carry handle.
    ModernAssault,
    /// Short carbine: rail, red dot, collapsible stock.
    Carbine,
    PumpShotgun,
    DoubleShotgun,
    BoltSniper,
    HeavySniper,
    Crossbow,
    FragGrenade,
    FlashGrenade,
    SmokeGrenade,
    /// Break-action single-shot 40 mm grenade launcher (CHAR5, wave 5 B1; ARMS catalogue id `gl40`).
    Launcher,
    /// Break-open single-shot gas pistol for syringe darts (wave 6 E6, ARMS catalogue id `dart`). Fiction, the codex says so.
    DartGun,
}

impl GunFamily {
    /// Catalogue id (co_combat `WeaponDef::id`) -> family. `None` for unknown ids
    /// (the client then falls back to the weapon class).
    pub fn from_id(id: &str) -> Option<GunFamily> {
        use GunFamily::*;
        Some(match id {
            "p22s" | "p765" | "p9" | "p45" => Pistol,
            "r357" | "r357s" => Revolver,
            "smg9s" => TubeSmg,
            "smg45" => DrumSmg,
            "smg9c" => CompactSmg,
            "br762" => BattleRifle,
            "ar762" => ClassicAssault,
            "ar556" => ModernAssault,
            "cb556" => Carbine,
            "sg12p" => PumpShotgun,
            "sg12d" => DoubleShotgun,
            "sn762" | "sn338" => BoltSniper,
            "am50" => HeavySniper,
            "xbow" => Crossbow,
            "frag" => FragGrenade,
            "flash" => FlashGrenade,
            "smoke" => SmokeGrenade,
            // Wave 5 B1: ARMS' catalogue id (CHAR5 board) + aliases so a renamed entry still finds the model.
            "gl40" | "m79" | "gl" | "gl40mm" | "launcher" => Launcher,
            "dart" => DartGun,
            _ => return None,
        })
    }

    pub fn is_grenade(self) -> bool {
        matches!(self, GunFamily::FragGrenade | GunFamily::FlashGrenade | GunFamily::SmokeGrenade)
    }

    pub fn is_handgun(self) -> bool {
        matches!(self, GunFamily::Pistol | GunFamily::Revolver | GunFamily::DartGun)
    }
}

/// Which flat colour a part takes (RENDER cel-shades every material).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PartMat {
    /// Dark blued steel.
    Metal,
    /// Stock / grips / handguard: wood, black polymer or olive (see `Furniture`).
    Furniture,
    /// Bright steel highlights: sights, bolt, muzzle crown, crossbow string.
    Accent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Furniture {
    Wood,
    Polymer,
    Olive,
    /// All-steel guns (stamped SMG, revolver frame): furniture = gunmetal grey.
    Steel,
}

impl Furniture {
    pub fn rgb(self) -> [f32; 3] {
        match self {
            Furniture::Wood => [0.52, 0.30, 0.14],
            // Near-black so a 1980s M16 / polymer stock never grades to "wood brown" (J14 on M7).
            Furniture::Polymer => [0.085, 0.085, 0.095],
            Furniture::Olive => [0.30, 0.34, 0.18],
            Furniture::Steel => [0.34, 0.35, 0.38],
        }
    }
}

pub const METAL_RGB: [f32; 3] = [0.17, 0.18, 0.21];
/// Diameter of a pistol suppressor (slide is 32 mm tall).
pub const SUPPRESSOR_PISTOL_D: f32 = 0.045;
pub const ACCENT_RGB: [f32; 3] = [0.72, 0.72, 0.68];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    /// Unit cube scaled by `size` (full extents).
    Box,
    /// Cylinder along local Z: `size.x`/`size.y` diameters, `size.z` length.
    Cyl,
    /// Ellipsoid with diameters `size`.
    Ball,
}

/// What a part is (tests and the notes use it; the mesh builder ignores it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PartTag {
    Receiver,
    Barrel,
    Stock,
    Grip,
    Magazine,
    Handguard,
    Sight,
    Scope,
    Suppressor,
    Bolt,
    Limb,
    String,
    Body,
    Detail,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunPart {
    pub tag: PartTag,
    pub mat: PartMat,
    pub shape: Shape,
    pub center: Vec3,
    pub size: Vec3,
    pub rot: Quat,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GunSpec {
    pub family: GunFamily,
    pub furniture: Furniture,
    /// Butt-to-muzzle length, metres.
    pub length: f32,
    pub grip_from_butt: f32,
    pub foregrip_from_butt: f32,
    /// Firing-hand handle centre below the bore axis (palm point = (0, -grip_drop, -grip_from_butt)).
    pub grip_drop: f32,
    pub two_handed: bool,
    /// Carried on the back (sling) when not in the hands.
    pub long_gun: bool,
    pub parts: Vec<GunPart>,
}

impl GunSpec {
    /// Weapon-local point the firing hand's palm holds.
    pub fn grip_point(&self) -> Vec3 {
        Vec3::new(0.0, -self.grip_drop, -self.grip_from_butt)
    }
    /// Weapon-local point the support hand holds.
    pub fn foregrip_point(&self) -> Vec3 {
        let drop = if self.family.is_handgun() { self.grip_drop } else { 0.035 };
        Vec3::new(0.0, -drop, -self.foregrip_from_butt)
    }
    pub fn muzzle(&self) -> Vec3 {
        Vec3::new(0.0, 0.0, -self.length)
    }
    pub fn has(&self, tag: PartTag) -> bool {
        self.parts.iter().any(|p| p.tag == tag)
    }
    /// Axis-aligned bounds of every part (weapon-local, rotated box extents).
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for p in &self.parts {
            let h = p.size * 0.5;
            let m = Mat3::from_quat(p.rot);
            let e = m.x_axis.abs() * h.x + m.y_axis.abs() * h.y + m.z_axis.abs() * h.z;
            lo = lo.min(p.center - e);
            hi = hi.max(p.center + e);
        }
        (lo, hi)
    }

    /// CHAR5 (B4 barrel glow): the parts that heat up and glow (barrel + suppressor), each fattened radially by
    /// `grow` metres so the glow sleeve sits just proud of the steel (no z-fight). Empty for grenades / crossbow.
    pub fn glow_parts(&self, grow: f32) -> Vec<GunPart> {
        self.parts
            .iter()
            .filter(|p| matches!(p.tag, PartTag::Barrel | PartTag::Suppressor))
            .map(|p| {
                let mut q = *p;
                q.size.x += 2.0 * grow;
                q.size.y += 2.0 * grow;
                q
            })
            .collect()
    }

    /// CHAR5 (B3 dropped magazine): the detachable magazine parts that leave the gun on a reload, in weapon-local
    /// space. None for guns that reload without dropping one (revolver speed-loader, tube-fed pump, double gun,
    /// bolt rifle stripper clips, crossbow, grenades). The launcher ejects its spent 40 mm case instead.
    pub fn dropped_mag(&self) -> Option<Vec<GunPart>> {
        use GunFamily::*;
        match self.family {
            PumpShotgun | DoubleShotgun | BoltSniper | Crossbow | FragGrenade | FlashGrenade | SmokeGrenade | DartGun => None,
            // Speed-loader (dropped after the reload: MOTION6 class 2).
            Revolver => Some(vec![
                GunPart { tag: PartTag::Magazine, mat: PartMat::Accent, shape: Shape::Cyl, center: Vec3::new(0.0, -0.006, -0.056), size: Vec3::new(0.04, 0.04, 0.02), rot: Quat::IDENTITY },
                GunPart { tag: PartTag::Magazine, mat: PartMat::Metal, shape: Shape::Cyl, center: Vec3::new(0.0, -0.006, -0.042), size: Vec3::new(0.014, 0.014, 0.014), rot: Quat::IDENTITY },
            ]),
            Launcher => {
                let bz = self.parts.iter().find(|p| p.tag == PartTag::Receiver).map_or(0.3, |p| -p.center.z + p.size.z * 0.5);
                Some(vec![
                    GunPart { tag: PartTag::Magazine, mat: PartMat::Accent, shape: Shape::Cyl, center: Vec3::new(0.0, 0.008, -(bz + 0.05)), size: Vec3::new(0.042, 0.042, 0.1), rot: Quat::IDENTITY },
                    GunPart { tag: PartTag::Magazine, mat: PartMat::Metal, shape: Shape::Cyl, center: Vec3::new(0.0, 0.008, -(bz + 0.003)), size: Vec3::new(0.05, 0.05, 0.006), rot: Quat::IDENTITY },
                ])
            }
            _ => {
                let v: Vec<GunPart> = self.parts.iter().filter(|p| p.tag == PartTag::Magazine).copied().collect();
                (!v.is_empty()).then_some(v)
            }
        }
    }
}

/// CHAR5 (B4): glow colour of a barrel at `heat01` (0 = ambient, 1 = over-heat), linear RGB + emissive gain.
/// Dark below 0.25 (None = no glow drawn), dull cherry red -> red -> orange -> yellow-orange at over-heat.
pub fn barrel_glow(heat01: f32) -> Option<([f32; 3], f32)> {
    let h = heat01.clamp(0.0, 1.2);
    if h < 0.25 {
        return None;
    }
    // Key colours (linear) at heat 0.25 / 0.5 / 0.75 / 1.0.
    const K: [[f32; 3]; 4] = [[0.10, 0.012, 0.004], [0.55, 0.035, 0.01], [1.0, 0.22, 0.03], [1.0, 0.48, 0.10]];
    let t = ((h - 0.25) / 0.25).min(3.0);
    let i = (t.floor() as usize).min(2);
    let f = t - i as f32;
    let c = [0, 1, 2].map(|k| K[i][k] + (K[i + 1][k] - K[i][k]) * f);
    Some((c, 0.5 + 3.5 * ((h - 0.25) / 0.75).clamp(0.0, 1.0)))
}

/// Longest stock (butt -> receiver), metres: keeps the length of pull human whatever the gun length.
pub const MAX_STOCK: f32 = 0.31;

/// Builder: z measured as distance from the butt (positive), converted to -Z.
struct B {
    parts: Vec<GunPart>,
}

impl B {
    fn new() -> Self {
        B { parts: Vec::with_capacity(16) }
    }
    /// Box from butt-distance `z0` to `z1` (z1 > z0), centred at height `y`.
    fn bx(&mut self, tag: PartTag, mat: PartMat, z0: f32, z1: f32, y: f32, w: f32, h: f32) -> &mut Self {
        self.parts.push(GunPart { tag, mat, shape: Shape::Box, center: Vec3::new(0.0, y, -(z0 + z1) * 0.5), size: Vec3::new(w, h, (z1 - z0).max(0.004)), rot: Quat::IDENTITY });
        self
    }
    fn cyl(&mut self, tag: PartTag, mat: PartMat, z0: f32, z1: f32, y: f32, d: f32) -> &mut Self {
        self.parts.push(GunPart { tag, mat, shape: Shape::Cyl, center: Vec3::new(0.0, y, -(z0 + z1) * 0.5), size: Vec3::new(d, d, (z1 - z0).max(0.004)), rot: Quat::IDENTITY });
        self
    }
    fn raw(&mut self, tag: PartTag, mat: PartMat, shape: Shape, center: Vec3, size: Vec3, rot: Quat) -> &mut Self {
        self.parts.push(GunPart { tag, mat, shape, center, size, rot });
        self
    }
    /// Angled handle hanging from the bore at butt-distance `z`; `rake` > 0 = bottom toward the butt.
    fn handle(&mut self, mat: PartMat, z: f32, top: f32, len: f32, w: f32, d: f32, rake: f32) -> &mut Self {
        let rot = Quat::from_rotation_x(-rake);
        let c = Vec3::new(0.0, top, -z) + rot * Vec3::new(0.0, -len * 0.5, 0.0);
        self.raw(PartTag::Grip, mat, Shape::Box, c, Vec3::new(w, len, d), rot)
    }
    /// Box magazine below the bore; `curve` > 0 = bottom toward the muzzle.
    /// `curve` >= 0.2 rad builds a real banana arc (CHAR2, F8): 4 overlapping
    /// segments whose tilt grows from 0.25 to 1.6 x `curve`, so the magazine bends.
    fn mag(&mut self, mat: PartMat, z: f32, top: f32, len: f32, w: f32, d: f32, curve: f32) -> &mut Self {
        if curve < 0.2 {
            let rot = Quat::from_rotation_x(curve);
            let c = Vec3::new(0.0, top, -z) + rot * Vec3::new(0.0, -len * 0.5, 0.0);
            return self.raw(PartTag::Magazine, mat, Shape::Box, c, Vec3::new(w, len, d), rot);
        }
        const N: usize = 4;
        let seg = len / N as f32;
        let mut p = Vec3::new(0.0, top, -z);
        for i in 0..N {
            let a = curve * (0.25 + 1.35 * i as f32 / (N - 1) as f32);
            let rot = Quat::from_rotation_x(a);
            let c = p + rot * Vec3::new(0.0, -seg * 0.5, 0.0);
            // Front-to-back depth tapers a little toward the floor plate like the real magazine.
            let dd = d * (1.0 - 0.06 * i as f32);
            self.raw(PartTag::Magazine, mat, Shape::Box, c, Vec3::new(w, seg + 0.008, dd), rot);
            p += rot * Vec3::new(0.0, -seg, 0.0);
        }
        self
    }
    /// Post sight (accent) at butt-distance `z`, standing on height `y`.
    fn sight(&mut self, z: f32, y: f32, h: f32) -> &mut Self {
        self.bx(PartTag::Sight, PartMat::Accent, z - 0.006, z + 0.006, y + h * 0.5, 0.008, h)
    }
}

/// Era furniture: wood before 1975 (except all-steel designs), polymer after.
pub fn furniture_for(family: GunFamily, era_from: u16) -> Furniture {
    use GunFamily::*;
    match family {
        FragGrenade | SmokeGrenade => Furniture::Olive,
        FlashGrenade => Furniture::Steel,
        TubeSmg => Furniture::Steel,
        Revolver | DoubleShotgun | DrumSmg | ClassicAssault | BattleRifle | Crossbow | Launcher | DartGun => Furniture::Wood,
        ModernAssault | Carbine | CompactSmg | HeavySniper => Furniture::Polymer,
        Pistol => {
            if era_from >= 1975 {
                Furniture::Polymer
            } else {
                Furniture::Steel
            }
        }
        PumpShotgun | BoltSniper => {
            if era_from >= 1975 {
                Furniture::Polymer
            } else {
                Furniture::Wood
            }
        }
    }
}

/// The model for one weapon. `length` is the catalogue length (m), `suppressed`
/// adds a can (inside that length), `era_from` picks wood vs polymer.
pub fn gun_spec(family: GunFamily, length: f32, suppressed: bool, era_from: u16) -> GunSpec {
    use GunFamily::*;
    use PartMat::*;
    use PartTag::*;
    let l = length.max(0.1);
    let furn = furniture_for(family, era_from);
    let mut b = B::new();
    let (grip, fore, drop, two, long);
    match family {
        Pistol | Revolver => {
            // Slide/frame on the bore; the hand sits under the rear of the slide.
            // CHAR3 (J14 #7): the can must read at play scale: ~45 % of the gun, 1.4x the slide height.
            let can = if suppressed { (l * 0.45).min(0.15) } else { 0.0 };
            let body = l - can;
            grip = 0.045;
            fore = grip;
            drop = 0.06;
            two = true;
            long = false;
            if family == Revolver {
                let frame_len = 0.10f32.min(body * 0.55);
                b.bx(Receiver, Metal, 0.0, frame_len, -0.004, 0.03, 0.05);
                b.cyl(Detail, Accent, 0.035, 0.035 + 0.042, -0.006, 0.044); // the cylinder
                b.cyl(Barrel, Metal, frame_len, body, 0.006, 0.02);
                b.bx(Detail, Metal, frame_len, body, 0.018, 0.008, 0.01); // top rib
                b.bx(Bolt, Accent, 0.0, 0.016, 0.02, 0.01, 0.018); // hammer
                b.handle(Furniture, 0.03, -0.02, 0.09, 0.03, 0.04, 0.45);
                b.sight(body - 0.01, 0.022, 0.012);
            } else {
                b.bx(Receiver, Metal, 0.0, body, 0.0, 0.03, 0.032); // slide
                b.bx(Detail, Furniture, 0.01, body * 0.92, -0.024, 0.026, 0.018); // frame
                b.handle(Furniture, grip, -0.024, 0.095, 0.03, 0.045, 0.28);
                // CHAR5 (B3): magazine inside the grip, floor plate 6 mm proud of its base (drops on a reload).
                let rot = Quat::from_rotation_x(-0.28);
                b.raw(Magazine, Metal, Shape::Box, Vec3::new(0.0, -0.024, -grip) + rot * Vec3::new(0.0, -0.053, 0.0), Vec3::new(0.024, 0.1, 0.036), rot);
                b.sight(0.012, 0.016, 0.008);
                b.sight(body - 0.012, 0.016, 0.008);
            }
            b.bx(Detail, Accent, grip - 0.035, grip + 0.012, -0.042, 0.006, 0.006); // trigger guard bar
            if can > 0.0 {
                b.cyl(Suppressor, Metal, body - 0.005, l, 0.0, SUPPRESSOR_PISTOL_D);
                // Bright end caps: two accent rings so the tube reads as a separate can, not a long slide.
                b.cyl(Detail, Accent, body - 0.004, body + 0.008, 0.0, SUPPRESSOR_PISTOL_D + 0.004);
                b.cyl(Detail, Accent, l - 0.01, l, 0.0, SUPPRESSOR_PISTOL_D + 0.004);
            }
        }
        DartGun => {
            // Reads as "not a firearm": a long thin barrel over a fat bright gas bottle, a big bolt knob, a target grip.
            grip = 0.055;
            fore = grip;
            drop = 0.065;
            two = true;
            long = false;
            b.bx(Receiver, Metal, 0.0, l * 0.36, 0.0, 0.034, 0.042);
            b.cyl(Barrel, Metal, l * 0.36, l, 0.010, 0.024);
            b.cyl(Detail, Accent, l - 0.016, l, 0.010, 0.032); // muzzle ring
            b.cyl(Body, Accent, l * 0.38, l * 0.80, -0.024, 0.034); // gas bottle
            b.raw(Body, Accent, Shape::Ball, Vec3::new(0.0, -0.024, -l * 0.80), Vec3::splat(0.034), Quat::IDENTITY);
            b.bx(Detail, Metal, l * 0.70, l * 0.73, -0.006, 0.040, 0.062); // clamp between bottle and barrel
            b.bx(Detail, Accent, l * 0.35, l * 0.37, 0.004, 0.038, 0.050); // the break line
            b.raw(Bolt, Accent, Shape::Ball, Vec3::new(0.0, 0.004, 0.006), Vec3::splat(0.030), Quat::IDENTITY); // cocking knob
            b.handle(Furniture, grip, -0.018, 0.110, 0.034, 0.050, 0.42);
            b.bx(Detail, Accent, grip - 0.035, grip + 0.020, -0.046, 0.006, 0.006); // trigger guard bar
            b.sight(0.03, 0.021, 0.014);
            b.sight(l - 0.03, 0.021, 0.016);
        }
        TubeSmg | DrumSmg | CompactSmg => {
            let stock = l * 0.30;
            grip = stock + l * 0.06;
            two = true;
            long = l >= 0.6;
            drop = 0.065;
            match family {
                TubeSmg => {
                    // Wire stock (two thin rods + butt plate), tube body, long mag forward.
                    b.bx(Stock, Furniture, 0.0, 0.012, -0.02, 0.012, 0.08);
                    b.bx(Stock, Furniture, 0.0, stock, 0.012, 0.008, 0.008);
                    b.bx(Stock, Furniture, 0.0, stock, -0.045, 0.008, 0.008);
                    b.cyl(Receiver, Metal, stock, l * 0.78, 0.0, 0.055);
                    b.cyl(Barrel, Metal, l * 0.78, l, 0.0, 0.02);
                    b.mag(Metal, l * 0.62, -0.02, 0.16, 0.026, 0.035, 0.0);
                    b.handle(Metal, grip, -0.02, 0.085, 0.028, 0.035, 0.3);
                    fore = l * 0.62;
                }
                DrumSmg => {
                    b.bx(Stock, Furniture, 0.0, stock, -0.03, 0.045, 0.1);
                    b.bx(Receiver, Metal, stock, l * 0.62, 0.0, 0.045, 0.06);
                    b.cyl(Barrel, Metal, l * 0.62, l, 0.006, 0.026);
                    for i in 0..4 {
                        let z = l * 0.66 + i as f32 * 0.03;
                        b.cyl(Detail, Accent, z, z + 0.012, 0.006, 0.034); // cooling fins
                    }
                    // Drum: cylinder with its axis along X.
                    b.raw(Magazine, Metal, Shape::Cyl, Vec3::new(0.0, -0.085, -(l * 0.5)), Vec3::new(0.15, 0.15, 0.05), Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
                    b.handle(Furniture, grip, -0.03, 0.085, 0.03, 0.045, 0.3);
                    b.handle(Furniture, l * 0.66, -0.03, 0.075, 0.03, 0.04, -0.15); // vertical foregrip
                    fore = l * 0.66;
                }
                _ => {
                    // Compact: retracted stock struts, short receiver, curved mag, handguard.
                    b.bx(Stock, Furniture, 0.0, 0.015, -0.02, 0.04, 0.09);
                    b.bx(Stock, Metal, 0.0, stock, 0.0, 0.01, 0.01);
                    b.bx(Stock, Metal, 0.0, stock, -0.035, 0.01, 0.01);
                    b.bx(Receiver, Metal, stock, l * 0.68, 0.005, 0.045, 0.055);
                    b.bx(Handguard, Furniture, l * 0.68, l * 0.9, 0.0, 0.05, 0.05);
                    b.cyl(Barrel, Metal, l * 0.9, l, 0.0, 0.02);
                    b.mag(Metal, l * 0.6, -0.02, 0.15, 0.025, 0.035, 0.28);
                    b.handle(Furniture, grip, -0.02, 0.085, 0.03, 0.045, 0.3);
                    fore = l * 0.8;
                }
            }
            b.sight(stock + 0.02, 0.03, 0.02);
            b.sight(l - 0.03, 0.012, 0.025);
        }
        BattleRifle | ClassicAssault | ModernAssault | Carbine => {
            let stock = (l * if family == Carbine { 0.30 } else { 0.32 }).min(MAX_STOCK);
            let recv = l * 0.27;
            let hg = l * if family == BattleRifle { 0.24 } else { 0.22 };
            grip = stock + recv * 0.22;
            fore = stock + recv + hg * 0.5;
            drop = 0.07;
            two = true;
            long = true;
            if family == Carbine {
                b.bx(Stock, Furniture, 0.0, 0.05, -0.02, 0.045, 0.11);
                b.bx(Stock, Metal, 0.03, stock, 0.0, 0.028, 0.03); // buffer tube
            } else if family == ModernAssault {
                // M16 (CHAR3, J14/J19: must not read as an AK): straight-line stock in line with the bore.
                b.bx(Stock, Furniture, 0.0, stock, -0.012, 0.045, 0.085);
            } else {
                b.bx(Stock, Furniture, 0.0, stock, -0.028, 0.045, 0.11);
            }
            b.bx(Receiver, Metal, stock, stock + recv, 0.0, 0.052, 0.07);
            if family == ModernAssault {
                // Round ribbed handguard (M16A1), slimmer than the AK / FAL box handguard.
                b.cyl(Handguard, Furniture, stock + recv, stock + recv + hg, 0.0, 0.058);
                for k in 1..4 {
                    let z = stock + recv + hg * k as f32 / 4.0;
                    b.cyl(Detail, Metal, z - 0.004, z + 0.004, 0.0, 0.061);
                }
            } else {
                b.bx(Handguard, Furniture, stock + recv, stock + recv + hg, 0.0, 0.055, 0.062);
            }
            b.cyl(Barrel, Metal, stock + recv + hg, l, 0.0, 0.022);
            b.cyl(Detail, Accent, l - 0.045, l, 0.0, if family == ModernAssault { 0.026 } else { 0.03 }); // muzzle device (M16 birdcage)
            b.handle(Furniture, grip, -0.03, 0.095, 0.034, 0.045, 0.32);
            match family {
                ClassicAssault => {
                    b.mag(Metal, stock + recv * 0.72, -0.03, 0.2, 0.03, 0.06, 0.38);
                    b.cyl(Detail, Metal, stock + recv, stock + recv + hg, 0.042, 0.018); // gas tube
                    b.sight(l - 0.05, 0.01, 0.04);
                    b.sight(stock + recv * 0.9, 0.035, 0.015);
                }
                BattleRifle => {
                    b.mag(Metal, stock + recv * 0.7, -0.03, 0.13, 0.03, 0.07, 0.08);
                    b.sight(l - 0.05, 0.01, 0.045);
                    b.sight(stock + 0.03, 0.035, 0.03);
                }
                ModernAssault => {
                    // Straight 20-round magazine (M16A1), no banana curve.
                    b.mag(Metal, stock + recv * 0.7, -0.03, 0.14, 0.028, 0.065, 0.0);
                    // Carry handle with the open window under it: rear post (rear sight), front post, top bar.
                    let (h0, h1) = (stock + recv * 0.06, stock + recv * 0.8);
                    b.bx(Sight, Metal, h0, h0 + 0.03, 0.06, 0.022, 0.05);
                    b.bx(Sight, Metal, h1 - 0.02, h1, 0.055, 0.022, 0.04);
                    b.bx(Sight, Metal, h0, h1, 0.082, 0.02, 0.014);
                    b.sight(h0 + 0.012, 0.089, 0.012); // rear aperture
                    // A-frame front sight tower over the gas block.
                    let fz = stock + recv + hg + 0.012;
                    b.raw(Sight, Metal, Shape::Box, Vec3::new(0.0, 0.035, -fz), Vec3::new(0.012, 0.07, 0.03), Quat::from_rotation_x(0.0));
                    b.raw(Sight, Metal, Shape::Box, Vec3::new(0.0, 0.03, -(fz + 0.012)), Vec3::new(0.012, 0.06, 0.012), Quat::from_rotation_x(-0.45));
                }
                _ => {
                    b.mag(Metal, stock + recv * 0.7, -0.03, 0.15, 0.028, 0.065, 0.14);
                    b.bx(Detail, Metal, stock, stock + recv + hg, 0.042, 0.022, 0.014); // top rail
                    b.bx(Sight, Metal, stock + recv * 0.4, stock + recv * 0.75, 0.065, 0.034, 0.04); // red dot
                    b.cyl(Detail, Accent, stock + recv * 0.74, stock + recv * 0.76, 0.068, 0.024); // lens rim
                }
            }
            b.bx(Bolt, Accent, stock + recv * 0.45, stock + recv * 0.6, 0.02, 0.07, 0.012);
            if suppressed {
                b.cyl(Suppressor, Metal, l - 0.17, l, 0.0, 0.042);
            }
        }
        PumpShotgun | DoubleShotgun => {
            let stock = if family == DoubleShotgun { l * 0.26 } else { (l * 0.34).min(MAX_STOCK) };
            let recv = l * 0.17;
            grip = stock * 0.8;
            drop = 0.05;
            two = true;
            // A sawn double has a stub stock: fired from the hip/chest, not shouldered.
            long = family == PumpShotgun;
            b.bx(Stock, Furniture, 0.0, stock, -0.035, 0.045, if family == DoubleShotgun { 0.06 } else { 0.11 });
            b.handle(Furniture, grip, -0.03, 0.06, 0.034, 0.05, 0.6);
            b.bx(Receiver, Metal, stock, stock + recv, 0.0, 0.05, 0.065);
            if family == DoubleShotgun {
                for x in [-0.014f32, 0.014] {
                    b.raw(Barrel, Metal, Shape::Cyl, Vec3::new(x, 0.008, -(stock + recv + l) * 0.5), Vec3::new(0.028, 0.028, l - stock - recv), Quat::IDENTITY);
                }
                b.bx(Handguard, Furniture, stock + recv, stock + recv + l * 0.2, -0.018, 0.05, 0.03);
                fore = stock + recv + l * 0.1;
                b.sight(l - 0.01, 0.022, 0.008);
            } else {
                // CHAR4 (H7, J24 hands_weapons_3 "no visible pump fore-end or tube magazine"): barrel and tube
                // magazine stacked with an 8 mm gap between them, a barrel clamp + bright tube cap at the front,
                // and a fat ribbed "corn-cob" pump (period Ithaca 37 / Remington 870) that stands proud of the
                // stack below and is flush with the barrel top: the support hand has a visible thing to hold.
                b.cyl(Barrel, Metal, stock + recv, l, 0.016, 0.028);
                b.cyl(Magazine, Metal, stock + recv, l * 0.93, -0.019, 0.026); // tube mag
                b.cyl(Detail, Accent, l * 0.93 - 0.014, l * 0.93, -0.019, 0.03); // tube cap
                b.bx(Detail, Metal, l * 0.88, l * 0.9, -0.002, 0.022, 0.044); // barrel clamp
                let (p0, p1) = (stock + recv + l * 0.08, stock + recv + l * 0.3);
                b.cyl(Handguard, Furniture, p0, p1, -0.006, 0.072); // pump
                for k in 1..5 {
                    let z = p0 + (p1 - p0) * k as f32 / 5.0;
                    b.cyl(Detail, Metal, z - 0.004, z + 0.004, -0.006, 0.075); // pump grooves
                }
                fore = stock + recv + l * 0.19;
                b.sight(l - 0.012, 0.031, 0.01);
            }
        }
        BoltSniper | HeavySniper => {
            let stock = (l * 0.30).min(MAX_STOCK);
            let recv = l * 0.24;
            grip = stock + recv * 0.12;
            // Heavy rifle: the support hand rides the magwell/front of the receiver (the fore-end is out of reach).
            fore = if family == HeavySniper { stock + recv * 0.95 } else { stock + recv + l * 0.12 };
            drop = 0.065;
            two = true;
            long = true;
            if family == HeavySniper {
                b.bx(Stock, Furniture, 0.0, stock, -0.03, 0.05, 0.12);
                b.bx(Receiver, Metal, stock, stock + recv, 0.0, 0.07, 0.08);
                b.bx(Handguard, Metal, stock + recv, stock + recv + l * 0.22, 0.0, 0.06, 0.06);
                b.cyl(Barrel, Metal, stock + recv + l * 0.22, l - 0.07, 0.0, 0.032);
                b.bx(Detail, Accent, l - 0.08, l, 0.0, 0.08, 0.035); // muzzle brake
                b.mag(Metal, stock + recv * 0.7, -0.035, 0.1, 0.04, 0.07, 0.0);
                b.handle(Furniture, grip, -0.035, 0.095, 0.036, 0.05, 0.32);
                // Folded bipod legs under the handguard.
                for x in [-0.025f32, 0.025] {
                    b.raw(Detail, Metal, Shape::Box, Vec3::new(x, -0.045, -(stock + recv + l * 0.32)), Vec3::new(0.012, 0.012, l * 0.22), Quat::IDENTITY);
                }
            } else {
                // One-piece stock running under the barrel, thumbhole-free classic.
                b.bx(Stock, Furniture, 0.0, stock, -0.03, 0.045, 0.11);
                b.bx(Handguard, Furniture, stock, stock + recv + l * 0.24, -0.012, 0.05, 0.06);
                b.bx(Receiver, Metal, stock + 0.01, stock + recv, 0.012, 0.035, 0.035);
                b.cyl(Barrel, Metal, stock + recv, l, 0.012, 0.022);
                b.handle(Furniture, grip, -0.03, 0.07, 0.034, 0.045, 0.55);
                b.mag(Metal, stock + recv * 0.6, -0.04, 0.03, 0.03, 0.06, 0.0);
            }
            // Bolt handle sticking out to the right with a ball knob.
            b.raw(Bolt, Accent, Shape::Box, Vec3::new(0.04, 0.015, -(stock + recv * 0.15)), Vec3::new(0.06, 0.01, 0.01), Quat::IDENTITY);
            b.raw(Bolt, Accent, Shape::Ball, Vec3::new(0.072, 0.012, -(stock + recv * 0.15)), Vec3::splat(0.02), Quat::IDENTITY);
            // Scope: tube + objective bell + eyepiece + two rings.
            let sy = 0.075;
            let s0 = stock - 0.02;
            let s1 = stock + recv + 0.06;
            b.cyl(Scope, Metal, s0 + 0.06, s1 - 0.06, sy, 0.032);
            b.cyl(Scope, Metal, s1 - 0.07, s1, sy, 0.05);
            b.cyl(Scope, Metal, s0, s0 + 0.07, sy, 0.042);
            b.cyl(Detail, Accent, s1 - 0.004, s1 + 0.002, sy, 0.044); // lens glint ring
            for z in [stock + recv * 0.2, stock + recv * 0.8] {
                b.bx(Detail, Metal, z - 0.01, z + 0.01, sy * 0.5, 0.02, sy - 0.02);
            }
            if suppressed {
                b.cyl(Suppressor, Metal, l - 0.2, l, 0.012, 0.045);
            }
        }
        Crossbow => {
            let stock = l * 0.36;
            grip = stock + 0.04;
            fore = l * 0.6;
            drop = 0.065;
            two = true;
            long = true;
            b.bx(Stock, Furniture, 0.0, stock, -0.03, 0.04, 0.09);
            b.bx(Receiver, Furniture, stock, l * 0.94, 0.0, 0.05, 0.05); // tiller
            b.bx(Detail, Accent, stock, l * 0.9, 0.03, 0.012, 0.008); // flight rail / bolt
            b.handle(Furniture, grip, -0.025, 0.09, 0.032, 0.045, 0.3);
            b.bx(Detail, Metal, l * 0.9, l, 0.0, 0.06, 0.07); // riser
            // Limbs swept back from the riser, string back to the nut.
            let span = l * 0.42;
            let sweep = 0.38f32;
            for s in [-1.0f32, 1.0] {
                let rot = Quat::from_rotation_y(-s * sweep);
                let c = Vec3::new(0.0, 0.01, -(l - 0.03)) + rot * Vec3::new(s * span * 0.5, 0.0, 0.0);
                b.raw(Limb, Metal, Shape::Box, c, Vec3::new(span, 0.016, 0.03), rot);
                let tip = Vec3::new(0.0, 0.01, -(l - 0.03)) + rot * Vec3::new(s * span, 0.0, 0.0);
                let nut = Vec3::new(0.0, 0.02, -(stock + 0.12));
                let d = nut - tip;
                let rot_s = Quat::from_rotation_arc(Vec3::Z, d.normalize());
                b.raw(String, Accent, Shape::Box, (tip + nut) * 0.5, Vec3::new(0.004, 0.004, d.length()), rot_s);
            }
            b.sight(l * 0.5, 0.03, 0.03);
        }
        Launcher => {
            // CHAR5 (B1): M79-style break-action 40 mm. Fat short barrel (55 mm OD, 1.3x a rifle handguard) so the
            // silhouette reads "launcher" at play scale, wooden butt with a rubber pad, wooden fore-end under the
            // barrel, flip-up ladder sight, bright hinge pin + muzzle crown, a 40 mm round visible at the breech.
            let stock = (l * 0.40).min(MAX_STOCK);
            let recv = 0.085f32.min(l * 0.13);
            let bz = stock + recv;
            grip = stock + recv * 0.25;
            fore = bz + (l - bz) * 0.38;
            drop = 0.07;
            two = true;
            long = true;
            b.bx(Stock, Furniture, 0.012, stock, -0.035, 0.048, 0.115);
            b.bx(Detail, Metal, 0.0, 0.014, -0.035, 0.05, 0.12); // butt pad
            b.handle(Furniture, grip, -0.035, 0.085, 0.034, 0.048, 0.38);
            b.bx(Receiver, Metal, stock, bz, -0.004, 0.058, 0.075);
            b.cyl(Barrel, Metal, bz, l, 0.008, 0.055);
            b.cyl(Detail, Accent, l - 0.016, l, 0.008, 0.06); // muzzle crown
            b.cyl(Detail, Accent, bz - 0.006, bz + 0.012, 0.008, 0.059); // breech ring (the break line)
            b.raw(Detail, Accent, Shape::Cyl, Vec3::new(0.0, -0.03, -(bz + 0.004)), Vec3::new(0.014, 0.014, 0.066), Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)); // hinge pin
            b.bx(Handguard, Furniture, bz + 0.03, bz + (l - bz) * 0.62, -0.03, 0.05, 0.03); // fore-end
            b.bx(Detail, Accent, grip - 0.04, grip + 0.012, -0.05, 0.006, 0.006); // trigger guard
            b.bx(Bolt, Accent, stock + 0.005, stock + 0.03, 0.04, 0.012, 0.022); // top lever (opens the action)
            // Ladder sight: base + raised leaf frame.
            let lz = bz + 0.03;
            b.bx(Sight, Metal, lz, lz + 0.03, 0.043, 0.03, 0.012);
            b.raw(Sight, Metal, Shape::Box, Vec3::new(0.0, 0.07, -(lz + 0.01)), Vec3::new(0.026, 0.05, 0.006), Quat::from_rotation_x(0.35));
            b.sight(l - 0.03, 0.035, 0.016);
        }
        FragGrenade | FlashGrenade | SmokeGrenade => {
            grip = l * 0.5;
            fore = grip;
            drop = 0.0;
            two = false;
            long = false;
            let c = Vec3::new(0.0, 0.0, -l * 0.5);
            match family {
                FragGrenade => {
                    b.raw(Body, Furniture, Shape::Ball, c, Vec3::new(0.06, 0.07, 0.06), Quat::IDENTITY);
                }
                FlashGrenade => {
                    b.raw(Body, Furniture, Shape::Cyl, c, Vec3::new(0.045, 0.045, 0.1), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
                }
                _ => {
                    b.raw(Body, Furniture, Shape::Cyl, c, Vec3::new(0.06, 0.06, 0.12), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
                }
            }
            let top = if family == FragGrenade { 0.035 } else if family == FlashGrenade { 0.05 } else { 0.06 };
            b.raw(Detail, Metal, Shape::Cyl, c + Vec3::new(0.0, top + 0.008, 0.0), Vec3::new(0.022, 0.022, 0.02), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
            b.raw(Bolt, Accent, Shape::Box, c + Vec3::new(0.018, top * 0.4, 0.0), Vec3::new(0.008, top * 1.5, 0.018), Quat::from_rotation_z(-0.12)); // spoon
            b.raw(Detail, Accent, Shape::Ball, c + Vec3::new(-0.018, top + 0.008, 0.0), Vec3::new(0.022, 0.022, 0.006), Quat::IDENTITY); // pin ring
        }
    }
    GunSpec { family, furniture: furn, length: l, grip_from_butt: grip, foregrip_from_butt: fore, grip_drop: drop, two_handed: two, long_gun: long, parts: b.parts }
}

// --- placement maths ----------------------------------------------------------

/// Rotation whose -Z looks along `dir` with +Y as close to `up` as possible.
pub fn look_rot(dir: Vec3, up: Vec3) -> Quat {
    let z = (-dir).normalize_or(Vec3::Z);
    let mut x = up.cross(z);
    if x.length_squared() < 1e-8 {
        x = Vec3::X.cross(z);
        if x.length_squared() < 1e-8 {
            x = Vec3::Y.cross(z);
        }
    }
    let x = x.normalize();
    let y = z.cross(x);
    Quat::from_mat3(&Mat3::from_cols(x, y, z)).normalize()
}

/// Weapon origin (butt) + rotation so that `palm` holds the grip and the bore
/// points along `dir`. `cant` rolls the gun around its bore (radians, + = top to the right).
pub fn held_transform(spec: &GunSpec, palm: Vec3, dir: Vec3, up: Vec3, cant: f32) -> (Vec3, Quat) {
    let rot = look_rot(dir, up) * Quat::from_rotation_z(-cant);
    (palm - rot * spec.grip_point(), rot)
}

/// Wave 6 (E3): the hit box of a gun, world space: the model's own bounds + `GUN_BOX_MARGIN`. Bullets test it BEFORE the body
/// hit boxes; a hit is never a `BodyHit`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GunBox {
    pub centre: Vec3,
    pub rot: Quat,
    pub half: Vec3,
}

pub const GUN_BOX_MARGIN: f32 = 0.03;

impl GunBox {
    /// Box of a gun whose butt stands at `place`.
    pub fn of(spec: &GunSpec, place: (Vec3, Quat)) -> Self {
        let (lo, hi) = spec.bounds();
        Self { centre: place.0 + place.1 * ((lo + hi) * 0.5), rot: place.1, half: (hi - lo) * 0.5 + Vec3::splat(GUN_BOX_MARGIN) }
    }
    /// Distance along the ray (unit `dir`) to the box, 0 when it starts inside.
    pub fn hit(&self, origin: Vec3, dir: Vec3, max_t: f32) -> Option<f32> {
        let inv = self.rot.inverse();
        let (o, d) = (inv * (origin - self.centre), inv * dir);
        let (mut t0, mut t1) = (0.0f32, max_t);
        for k in 0..3 {
            if d[k].abs() < 1e-8 {
                if o[k].abs() > self.half[k] {
                    return None;
                }
                continue;
            }
            let (a, b) = ((-self.half[k] - o[k]) / d[k], (self.half[k] - o[k]) / d[k]);
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
        }
        (t0 <= t1).then_some(t0)
    }
}

/// Bend of a gun hit by a rifle, a shotgun or a .357 (MIL-14), radians, and the split that opens at the bend.
pub const BROKEN_BEND: f32 = 0.38;
const BROKEN_SPLIT: f32 = 0.022;

/// The same gun, broken: everything ahead of the receiver's middle hangs down and stands off by an open split.
pub fn broken_spec(spec: &GunSpec) -> GunSpec {
    let z = spec.parts.iter().find(|p| matches!(p.tag, PartTag::Receiver | PartTag::Body)).map_or(-spec.length * 0.5, |p| p.center.z - p.size.z * 0.1);
    let pivot = Vec3::new(0.0, 0.0, z);
    let bend = Quat::from_rotation_x(-BROKEN_BEND);
    let mut out = spec.clone();
    out.parts.clear();
    for p in &spec.parts {
        // Extent along the bore. Straight parts that cross the break are cut in two.
        let straight = p.rot.dot(Quat::IDENTITY).abs() > 0.9999;
        let (front, back) = (p.center.z - p.size.z * 0.5, p.center.z + p.size.z * 0.5);
        let mut halves = vec![];
        if straight && p.shape != Shape::Ball && front < z - 0.01 && back > z + 0.01 {
            let cut = |a: f32, b: f32| GunPart { center: Vec3::new(p.center.x, p.center.y, (a + b) * 0.5), size: Vec3::new(p.size.x, p.size.y, b - a), ..*p };
            halves.extend([(cut(front, z), true), (cut(z, back), false)]);
        } else {
            halves.push((*p, p.center.z < z));
        }
        for (mut q, ahead) in halves {
            if ahead {
                q.center = pivot + bend * (q.center - pivot + Vec3::new(0.0, 0.0, -BROKEN_SPLIT));
                q.rot = bend * q.rot;
            }
            out.parts.push(q);
        }
    }
    out
}

/// Where a weapon rides when it is not in the hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarrySpot {
    /// Right-hip holster (pistols, revolvers): muzzle down, grip to the rear.
    HipR,
    /// Slung diagonally across the back, muzzle up over the left shoulder.
    Back,
    /// Second long gun crossed the other way.
    BackCross,
    /// Belt pouch front-left (grenades).
    Belt,
    /// Not shown: at most ONE long gun rides on the back (jury V1, F8); the others are stowed.
    Stowed,
}

pub fn carry_spot(spec: &GunSpec, nth_long: usize) -> CarrySpot {
    if spec.family.is_grenade() {
        CarrySpot::Belt
    } else if spec.long_gun || spec.length >= 0.5 {
        if nth_long == 0 {
            CarrySpot::Back
        } else {
            CarrySpot::Stowed
        }
    } else {
        CarrySpot::HipR
    }
}

/// Carry transform in BODY-FRAME-LOCAL space (`HipR`/`Belt` in the pelvis frame,
/// `Back*` in the chest frame; +X right, +Y up, +Z back). `s` = height / 1.8,
/// `half_w` = half body width at that frame (hips or chest), `depth` = half
/// depth of the torso. Returns (weapon origin, weapon rotation).
pub fn carry_local(spec: &GunSpec, spot: CarrySpot, s: f32, half_w: f32, depth: f32) -> (Vec3, Quat) {
    let l = spec.length;
    match spot {
        CarrySpot::HipR => {
            // Muzzle down; handle (-Y local) toward the back (+Z).
            let rot = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
            let grip_at = Vec3::new(half_w + 0.035 * s, -0.04 * s, 0.01 * s);
            // Put the grip/rear of the slide at the belt line, muzzle hanging down.
            (grip_at - rot * Vec3::new(0.0, 0.0, -spec.grip_from_butt * 0.3), rot)
        }
        CarrySpot::Back | CarrySpot::BackCross | CarrySpot::Stowed => {
            // CHAR4 (H7, grip_front_3): steeper (0.38 rad, was 0.62) and riding 6 cm right of the spine (clear of the
            // neck and the buttocks: max sling push 10.7 cm in the test) so a 1 m rifle stays nearly inside the torso's
            // width: from the front only the muzzle peeks over the shoulder; at 0.62 both ends stuck out sideways and the
            // ink silhouette read as "a rifle slung diagonally ACROSS the chest" (J24, VERIFY2 crop).
            let side = if spot == CarrySpot::BackCross { -1.0 } else { 1.0 };
            let tilt = if spot == CarrySpot::Back { 0.38 } else { -0.38 };
            // Muzzle up, lying flat against the back (weapon +X -> +Z back), then tilted across.
            let rot = Quat::from_rotation_z(tilt) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
            let centre = Vec3::new(side * 0.06 * s, -0.05 * s, depth + SLING_OFFSET * s + if spot == CarrySpot::BackCross { 0.035 * s } else { 0.0 });
            (centre - rot * Vec3::new(0.0, 0.0, -l * 0.5), rot)
        }
        CarrySpot::Belt => {
            // Hanging on the left side of the belt, body upright.
            let rot = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
            let at = Vec3::new(-half_w - 0.025 * s, -0.035 * s, 0.02 * s);
            (at - rot * Vec3::new(0.0, 0.0, -l * 0.5), rot)
        }
    }
}

/// Wave 6 (E1): the gun of a held man, across the front of his chest, muzzle down to his left (CHEST frame, +Z back).
pub fn chest_sling_local(spec: &GunSpec, s: f32, depth: f32) -> (Vec3, Quat) {
    // Bore down-left, flat against the chest (weapon +X faces front).
    let bore = Vec3::new(-0.62, -0.78, 0.0).normalize();
    let x = Vec3::NEG_Z;
    let z = -bore;
    let rot = Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z)).normalize();
    let centre = Vec3::new(0.0, -0.14 * s, -(depth + 0.065 * s));
    (centre - rot * Vec3::new(0.0, 0.0, -spec.length * 0.5), rot)
}

/// What the body may show besides the weapon in the hands (G1, jury V2: "show ONLY the active
/// loadout's weapons on the body: no default slung rifle on sidearm/covert missions, never two long
/// guns"). Chosen per mission from the agent's dossier role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarryPolicy {
    /// Uniformed soldier (M0 range recruit, M1 commando, M7 jungle commando): ONE long gun slung on the
    /// back while a sidearm is in the hands, hip holster and belt grenades shown.
    Military,
    /// Plain-clothes agent / cop (M3, M5, M6, M8, M9, M10): no long gun on the body (bag / car /
    /// stashed); hip holster and belt pouch shown.
    Covert,
    /// Evening dress / catsuit (M2 cat burglar, M4 Monaco yacht): nothing but the weapon in the hands
    /// (the rest is in the clutch / thigh rig, out of sight).
    Concealed,
}

/// Carry policy of the mission agent (unknown missions = military, the era kit).
pub fn carry_policy(mission: u32) -> CarryPolicy {
    match mission {
        0 | 1 | 7 => CarryPolicy::Military,
        2 | 4 => CarryPolicy::Concealed,
        3 | 5 | 6 | 8 | 9 | 10 => CarryPolicy::Covert,
        _ => CarryPolicy::Military,
    }
}

/// Is a weapon parked at `spot` drawn on the body? `held_long` = the weapon in the hands is a long gun
/// (then nothing rides on the back: never two long guns on one body).
pub fn body_shows(policy: CarryPolicy, spot: CarrySpot, held_long: bool) -> bool {
    match spot {
        CarrySpot::Stowed => false,
        CarrySpot::Back | CarrySpot::BackCross => policy == CarryPolicy::Military && !held_long,
        CarrySpot::HipR | CarrySpot::Belt => policy != CarryPolicy::Concealed,
    }
}

/// Spine offset of the slung gun's bore axis behind the back surface (jury: 4-6 cm).
pub const SLING_OFFSET: f32 = 0.05;

/// Torso parts a slung long gun must never enter (arms swing freely, they are excluded).
pub const SLING_TORSO: [co_core::BodyPart; 11] = {
    use co_core::BodyPart::*;
    [Neck, Chest, Abdomen, UpperBack, MiddleBack, LowerBack, Hips, Buttocks, ShoulderL, ShoulderR, Groin]
};

/// Sample points of a placed gun (every part's centre and 8 box corners), in the placement's space.
pub fn gun_samples(spec: &GunSpec, place: (Vec3, Quat), mut f: impl FnMut(Vec3)) {
    for p in &spec.parts {
        let h = p.size * 0.5;
        f(place.0 + place.1 * p.center);
        for sx in [-1.0f32, 1.0] {
            for sy in [-1.0f32, 1.0] {
                for sz in [-1.0f32, 1.0] {
                    f(place.0 + place.1 * (p.center + p.rot * Vec3::new(sx * h.x, sy * h.y, sz * h.z)));
                }
            }
        }
    }
}

/// Deepest penetration (m, > 0 = inside) of a placed gun into the capsules grown by `margin`.
pub fn sling_penetration(spec: &GunSpec, place: (Vec3, Quat), caps: &[co_core::Capsule], margin: f32) -> f32 {
    let mut worst = f32::MIN;
    gun_samples(spec, place, |q| {
        for c in caps {
            let d = (q - c.closest_on_segment(q)).length();
            worst = worst.max(c.radius + margin - d);
        }
    });
    worst
}

/// Push a slung gun along `out` (the back normal) until no sample is within
/// `margin` of a torso capsule. Returns the cleared placement and the push (m).
pub fn sling_clear(spec: &GunSpec, place: (Vec3, Quat), caps: &[co_core::Capsule], out: Vec3, margin: f32) -> ((Vec3, Quat), f32) {
    let out = out.normalize_or(Vec3::Z);
    let mut p = place;
    let mut pushed = 0.0;
    for _ in 0..8 {
        let pen = sling_penetration(spec, p, caps, margin);
        if pen <= 0.0 {
            break;
        }
        // The contact normal is rarely the back normal: overshoot a little so it converges.
        let step = pen * 1.25 + 0.002;
        p.0 += out * step;
        pushed += step;
    }
    (p, pushed)
}

/// Sling swivels of a gun, weapon-local: (front = under the handguard, rear = under the butt).
pub fn sling_swivels(spec: &GunSpec) -> (Vec3, Vec3) {
    let front = Vec3::new(0.0, -0.035, -(spec.foregrip_from_butt.max(spec.grip_from_butt + 0.1)).min(spec.length * 0.85));
    let rear = Vec3::new(0.0, -0.05, -0.04);
    (front, rear)
}

/// Smoothstep ease used for every holster/draw blend.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Blend two (origin, rotation) placements; `t` is eased. A small lift arc
/// (`arc` metres along `up`) keeps the weapon from cutting through the body.
pub fn blend_placement(a: (Vec3, Quat), b: (Vec3, Quat), t: f32, up: Vec3, arc: f32) -> (Vec3, Quat) {
    let e = ease(t);
    let lift = arc * (std::f32::consts::PI * e).sin();
    (a.0.lerp(b.0, e) + up * lift, a.1.slerp(b.1, e).normalize())
}

/// Holster/draw transit that keeps the gun OUT of the torso: the gun's centre
/// follows a quadratic Bezier from `a` to `b` through the control point `via`
/// (outside the body: over the right shoulder for slings, beside the hip for
/// holsters) while the rotation slerps; `half_len` = half the gun length (the
/// origin is the butt, the centre is `half_len` along -Z).
pub fn blend_via(a: (Vec3, Quat), b: (Vec3, Quat), t: f32, via: Vec3, half_len: f32) -> (Vec3, Quat) {
    let e = ease(t);
    let mid = Vec3::new(0.0, 0.0, -half_len);
    let (ca, cb) = (a.0 + a.1 * mid, b.0 + b.1 * mid);
    let c = ca * (1.0 - e) * (1.0 - e) + via * (2.0 * e * (1.0 - e)) + cb * (e * e);
    let r = a.1.slerp(b.1, e).normalize();
    (c - r * mid, r)
}

/// `held` flag from COMBAT's switch phase (0 none, 1 holster, 2 draw) and progress.
pub fn held_in_switch(phase: u8, progress: f32) -> bool {
    match phase {
        1 => progress < 0.5,
        2 => progress >= 0.5,
        _ => true,
    }
}

// --- dropped weapon ---------------------------------------------------------------

/// A weapon falling out of a dead actor's hands: point mass + spin, bounces
/// on the ground, then settles lying on its side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropBody {
    pub pos: Vec3,
    pub vel: Vec3,
    pub rot: Quat,
    pub spin: Vec3,
    pub resting: bool,
    pub age: f32,
}

pub const DROP_GRAVITY: f32 = 9.81;

impl DropBody {
    pub fn new(pos: Vec3, rot: Quat, vel: Vec3, spin: Vec3) -> Self {
        DropBody { pos, vel, rot, spin, resting: false, age: 0.0 }
    }

    /// Resting orientation: same heading as now, lying on its right side
    /// (weapon +X up), bore horizontal.
    pub fn rest_rot(&self) -> Quat {
        let fwd = self.rot * Vec3::NEG_Z;
        let flat = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or(Vec3::NEG_Z);
        look_rot(flat, Vec3::Y) * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)
    }

    /// Step `dt` seconds (sub-stepped at 1/120 s). `ground` = ground height under
    /// the weapon, `half` = half thickness of the gun lying down.
    pub fn step(&mut self, dt: f32, ground: f32, half: f32) {
        if self.resting {
            return;
        }
        let mut left = dt.clamp(0.0, 0.25);
        while left > 1e-6 {
            let h = left.min(1.0 / 120.0);
            left -= h;
            self.age += h;
            self.vel.y -= DROP_GRAVITY * h;
            self.pos += self.vel * h;
            let w = self.spin.length();
            if w > 1e-5 {
                self.rot = (Quat::from_axis_angle(self.spin / w, w * h) * self.rot).normalize();
            }
            let floor = ground + half;
            if self.pos.y <= floor {
                self.pos.y = floor;
                if self.vel.y < 0.0 {
                    self.vel.y = -self.vel.y * 0.25;
                }
                self.vel.x *= 0.55;
                self.vel.z *= 0.55;
                self.spin *= 0.45;
                let target = self.rest_rot();
                self.rot = self.rot.slerp(target, 0.35).normalize();
                if self.vel.length() < 0.35 && self.spin.length() < 0.6 {
                    self.rot = target;
                    self.vel = Vec3::ZERO;
                    self.spin = Vec3::ZERO;
                    self.resting = true;
                    return;
                }
            }
            if !(self.pos.is_finite() && self.rot.is_finite()) {
                self.pos = Vec3::new(self.pos.x.max(0.0) * 0.0, floor, 0.0);
                self.rot = Quat::IDENTITY;
                self.resting = true;
                return;
            }
        }
        if self.age > 6.0 {
            self.pos.y = self.pos.y.max(ground + half);
            self.rot = self.rest_rot();
            self.resting = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: [(&str, f32, bool, u16); 23] = [
        ("dart", 0.34, true, 1960),
        ("p22s", 0.30, true, 1950),
        ("p765", 0.17, false, 1950),
        ("p9", 0.20, false, 1950),
        ("p45", 0.22, false, 1950),
        ("r357", 0.28, false, 1955),
        ("r357s", 0.18, false, 1960),
        ("smg9s", 0.62, false, 1950),
        ("smg45", 0.85, false, 1950),
        ("smg9c", 0.55, false, 1965),
        ("br762", 1.05, false, 1950),
        ("ar762", 0.88, false, 1955),
        ("ar556", 0.99, false, 1965),
        ("cb556", 0.80, false, 1995),
        ("sg12p", 1.0, false, 1950),
        ("sg12d", 0.65, false, 1950),
        ("sn762", 1.12, false, 1955),
        ("sn338", 1.25, false, 1990),
        ("am50", 1.45, false, 1985),
        ("xbow", 0.80, true, 1950),
        ("frag", 0.12, false, 1950),
        ("flash", 0.12, false, 1950),
        ("smoke", 0.12, false, 1950),
    ];

    fn all() -> Vec<GunSpec> {
        IDS.iter().map(|(id, l, s, y)| gun_spec(GunFamily::from_id(id).expect(id), *l, *s, *y)).collect()
    }

    #[test]
    fn every_catalogue_id_has_a_model_with_sane_grips() {
        for (spec, (id, l, _, _)) in all().iter().zip(IDS.iter()) {
            assert!(spec.parts.len() >= 3, "{id}: {} parts", spec.parts.len());
            assert!((spec.length - l).abs() < 1e-6, "{id}");
            assert!(spec.grip_from_butt > 0.0 && spec.grip_from_butt < spec.length, "{id} grip {}", spec.grip_from_butt);
            assert!(spec.foregrip_from_butt >= spec.grip_from_butt && spec.foregrip_from_butt < spec.length, "{id} fore {}", spec.foregrip_from_butt);
            if spec.long_gun {
                // Shouldered guns: pull length 0.2..0.5 m, support hand at least 0.12 m ahead.
                assert!(spec.grip_from_butt > 0.18 && spec.grip_from_butt < 0.40, "{id} pull {}", spec.grip_from_butt);
                // Support hand within a forearm-ish 0.55 m of the firing hand (arm reach in a bladed stance).
                assert!(spec.foregrip_from_butt - spec.grip_from_butt < 0.55, "{id} fore-grip {}", spec.foregrip_from_butt - spec.grip_from_butt);
                assert!(spec.foregrip_from_butt - spec.grip_from_butt > 0.12, "{id}");
            }
            // Parts stay inside the gun's length (a little slack for rounded ends / string).
            let (lo, hi) = spec.bounds();
            assert!(hi.z <= 0.03 && lo.z >= -spec.length - 0.03, "{id} z {lo} {hi}");
            assert!(spec.parts.iter().all(|p| p.center.is_finite() && p.size.min_element() > 0.0), "{id}");
        }
    }

    #[test]
    fn silhouettes_carry_their_signature_parts() {
        let s = all();
        let by = |id: &str| s[IDS.iter().position(|x| x.0 == id).unwrap()].clone();
        for id in ["sn762", "sn338", "am50"] {
            assert!(by(id).has(PartTag::Scope) && by(id).has(PartTag::Bolt), "{id}");
        }
        assert!(by("p22s").has(PartTag::Suppressor));
        // CHAR3: the .22 can reads at play scale: >= 40 % of the gun and >= 1.3x the slide height.
        let can = by("p22s").parts.iter().find(|p| p.tag == PartTag::Suppressor).copied().unwrap();
        let slide = by("p22s").parts.iter().find(|p| p.tag == PartTag::Receiver).copied().unwrap();
        assert!(can.size.z >= 0.4 * 0.30 && can.size.y >= 1.3 * slide.size.y, "can {:?} slide {:?}", can.size, slide.size);
        // M16 vs AK silhouettes: the AK has wood + a banana magazine + gas tube; the M16 a black straight-line
        // stock, a carry handle above the receiver, a straight magazine and a round handguard.
        let (ak, m16) = (by("ar762"), by("ar556"));
        assert_eq!(ak.furniture, Furniture::Wood);
        assert_eq!(m16.furniture, Furniture::Polymer);
        let top = |g: &GunSpec| g.parts.iter().filter(|p| p.tag == PartTag::Sight).map(|p| p.center.y + p.size.y * 0.5).fold(f32::MIN, f32::max);
        assert!(top(&m16) > 0.085 && top(&ak) < 0.06, "carry handle {} vs AK {}", top(&m16), top(&ak));
        assert_eq!(m16.parts.iter().filter(|p| p.tag == PartTag::Magazine).count(), 1);
        assert!(m16.parts.iter().any(|p| p.tag == PartTag::Handguard && p.shape == Shape::Cyl));
        let stock_y = |g: &GunSpec| g.parts.iter().filter(|p| p.tag == PartTag::Stock).map(|p| p.center.y).fold(f32::MIN, f32::max);
        assert!(stock_y(&m16) > stock_y(&ak) + 0.01, "M16 stock in line with the bore: {} vs AK {}", stock_y(&m16), stock_y(&ak));
        assert!(!by("p9").has(PartTag::Suppressor));
        assert!(by("xbow").parts.iter().filter(|p| p.tag == PartTag::Limb).count() == 2);
        assert!(by("xbow").has(PartTag::String));
        for id in ["br762", "ar762", "ar556", "cb556", "smg9c", "smg45"] {
            let g = by(id);
            assert!(g.has(PartTag::Magazine) && g.has(PartTag::Stock) && g.has(PartTag::Grip) && g.has(PartTag::Barrel), "{id}");
        }
        assert!(by("frag").has(PartTag::Body) && !by("frag").two_handed);
        // Era furniture: 1950s battle rifle wood, 1995 carbine polymer.
        assert_eq!(by("br762").furniture, Furniture::Wood);
        assert_eq!(by("cb556").furniture, Furniture::Polymer);
        assert_eq!(by("sn762").furniture, Furniture::Wood);
        assert_eq!(by("sn338").furniture, Furniture::Polymer);
        // CHAR4 (H7): the pump gun shows a pump fore-end proud of the barrel+tube stack and a separate tube
        // magazine under the barrel (visible gap), and the fore-grip sits on the pump.
        let sg = by("sg12p");
        let one = |t: PartTag| sg.parts.iter().find(|p| p.tag == t).copied().unwrap();
        let (barrel, tube, pump) = (one(PartTag::Barrel), one(PartTag::Magazine), one(PartTag::Handguard));
        let gap = (barrel.center.y - barrel.size.y * 0.5) - (tube.center.y + tube.size.y * 0.5);
        assert!(gap >= 0.006, "barrel/tube gap {gap}");
        let stack_lo = tube.center.y - tube.size.y * 0.5;
        assert!(pump.center.y - pump.size.y * 0.5 < stack_lo - 0.008, "pump proud below the tube");
        assert!(pump.size.y >= 2.4 * tube.size.y, "pump {} vs tube {}", pump.size.y, tube.size.y);
        let (pz0, pz1) = (-pump.center.z - pump.size.z * 0.5, -pump.center.z + pump.size.z * 0.5);
        assert!(sg.foregrip_from_butt > pz0 && sg.foregrip_from_butt < pz1, "fore-grip on the pump");
        assert!(-tube.center.z + tube.size.z * 0.5 > pz1 + 0.1, "tube runs on past the pump");
    }

    #[test]
    fn held_transform_puts_the_grip_in_the_palm_and_the_bore_on_the_aim() {
        let g = gun_spec(GunFamily::ModernAssault, 0.99, false, 1965);
        let palm = Vec3::new(0.2, 1.3, -0.3);
        for dir in [Vec3::NEG_Z, Vec3::new(0.5, 0.3, -0.8).normalize(), Vec3::new(-1.0, -0.4, 0.2).normalize()] {
            let (o, r) = held_transform(&g, palm, dir, Vec3::Y, 0.0);
            assert!((o + r * g.grip_point() - palm).length() < 1e-4);
            let bore = (r * g.muzzle() - r * Vec3::ZERO).normalize();
            assert!(bore.dot(dir) > 0.9999, "{bore} {dir}");
            // Sights up: weapon +Y has a positive world-up component.
            assert!((r * Vec3::Y).y > 0.0);
        }
        let (_, r) = held_transform(&g, palm, Vec3::NEG_Z, Vec3::Y, 0.3);
        assert!((r * Vec3::Y).x > 0.2, "cant rolls the top to the right");
    }

    #[test]
    fn carry_spots_sit_where_the_brief_says() {
        let s = 1.0;
        let pistol = gun_spec(GunFamily::Pistol, 0.2, false, 1950);
        let rifle = gun_spec(GunFamily::BattleRifle, 1.05, false, 1950);
        let nade = gun_spec(GunFamily::FragGrenade, 0.12, false, 1950);
        assert_eq!(carry_spot(&pistol, 0), CarrySpot::HipR);
        assert_eq!(carry_spot(&rifle, 0), CarrySpot::Back);
        assert_eq!(carry_spot(&rifle, 1), CarrySpot::Stowed, "at most one long gun on the back");
        assert_eq!(carry_spot(&nade, 0), CarrySpot::Belt);
        // Pistol: right of the hip, muzzle pointing down.
        let (o, r) = carry_local(&pistol, CarrySpot::HipR, s, 0.16, 0.12);
        let m = o + r * pistol.muzzle();
        assert!(o.x > 0.16 && m.y < o.y - 0.15, "{o} {m}");
        // Rifle: behind the back, muzzle above the butt and toward the left shoulder.
        let (o, r) = carry_local(&rifle, CarrySpot::Back, s, 0.2, 0.12);
        let m = o + r * rifle.muzzle();
        assert!(o.z > 0.12 && m.z > 0.12, "{o} {m}");
        assert!(m.y > o.y + 0.6 && m.x < o.x, "{o} {m}");
        // Lies flat: its side (+X) faces backward.
        assert!((r * Vec3::X).z.abs() > 0.9, "{}", r * Vec3::X);
        let (o2, r2) = carry_local(&rifle, CarrySpot::BackCross, s, 0.2, 0.12);
        assert!((o2 + r2 * rifle.muzzle()).x > o2.x);
    }

    /// MIL-14: a ray through the gun's centre always finds the box; 3 cm beyond the margin never does.
    #[test]
    fn the_gun_box_catches_the_gun_and_nothing_else() {
        let mut rng = co_core::Rng::new(7);
        for g in all() {
            for _ in 0..200 {
                let mut r = || rng.f32() * 2.0 - 1.0;
                let rot = Quat::from_euler(glam::EulerRot::YXZ, r() * 3.1, r(), r());
                let place = (Vec3::new(r(), 1.2, r()), rot);
                let b = GunBox::of(&g, place);
                let from = b.centre + Vec3::new(r(), r() * 0.3, r()).normalize_or(Vec3::X) * 10.0;
                let d = (b.centre - from).normalize();
                assert!(b.hit(from, d, 20.0).is_some_and(|t| t < 10.0), "{:?}", g.family);
                assert!(b.hit(from, d, 5.0).is_none() && b.hit(from, -d, 20.0).is_none());
                // Past the top of the box, parallel to the bore's side.
                let top = b.centre + rot * Vec3::new(0.0, b.half.y + 0.03, 0.0);
                assert!(b.hit(top + rot * Vec3::X * 5.0, rot * Vec3::NEG_X, 20.0).is_none());
            }
        }
    }

    #[test]
    fn a_broken_gun_is_bent_and_keeps_its_parts() {
        for g in all().iter().filter(|g| !g.family.is_grenade()) {
            let b = broken_spec(g);
            assert!(b.parts.len() >= g.parts.len());
            // Lowest point of the front half drops by a hand's width on long guns: readable at 5 m.
            let muzzle = b.parts.iter().map(|p| p.center + p.rot * Vec3::new(0.0, 0.0, -p.size.z * 0.5)).min_by(|a, c| a.z.total_cmp(&c.z)).unwrap();
            let drop = -muzzle.y;
            assert!(drop > if g.long_gun { 0.09 } else { 0.01 }, "{:?} drops {drop}", g.family);
        }
    }

    /// Nobody may take the sleeping gun for a pistol: twice as long, a bright bottle under the barrel.
    #[test]
    fn the_dart_gun_does_not_look_like_a_firearm() {
        let g = gun_spec(GunFamily::DartGun, 0.34, true, 1960);
        let bottle = g.parts.iter().find(|p| p.tag == PartTag::Body && p.shape == Shape::Cyl).unwrap();
        assert!(bottle.mat == PartMat::Accent && bottle.size.z > 0.13 && bottle.center.y < -0.015);
        assert_eq!(carry_spot(&g, 0), CarrySpot::HipR);
        assert!(g.dropped_mag().is_none() && !g.long_gun && g.two_handed);
    }

    #[test]
    fn a_held_mans_gun_hangs_in_front_muzzle_down() {
        for id in ["p9", "smg9c", "ar762", "sg12p"] {
            let g = gun_spec(GunFamily::from_id(id).unwrap(), if id == "p9" { 0.2 } else { 0.9 }, false, 1965);
            let (o, r) = chest_sling_local(&g, 1.0, 0.13);
            let m = o + r * g.muzzle();
            assert!(m.y < o.y && m.x < o.x && o.z < -0.15 && m.z < -0.15, "{id} {o} {m}");
            assert!((r * Vec3::X).z < -0.99, "flat against the chest");
        }
    }

    #[test]
    fn ak_magazine_is_a_curved_banana() {
        let ak = gun_spec(GunFamily::ClassicAssault, 0.88, false, 1955);
        let mags: Vec<&GunPart> = ak.parts.iter().filter(|p| p.tag == PartTag::Magazine).collect();
        assert!(mags.len() >= 4, "segments {}", mags.len());
        let tilt = |p: &GunPart| (p.rot * Vec3::NEG_Y).z.atan2(-(p.rot * Vec3::NEG_Y).y).abs();
        let bend = tilt(mags[mags.len() - 1]) - tilt(mags[0]);
        assert!(bend > 0.35, "AK magazine bends only {bend} rad");
        // The floor plate sits forward of the magazine catch (toward the muzzle, -Z).
        assert!(mags[mags.len() - 1].center.z < mags[0].center.z - 0.04);
        // Straight-ish M16 magazine stays one box.
        let m16 = gun_spec(GunFamily::ModernAssault, 0.99, false, 1970);
        assert_eq!(m16.parts.iter().filter(|p| p.tag == PartTag::Magazine).count(), 1);
    }

    /// F8 closure: a back-slung long gun never intersects the torso capsules (+1 cm skin), for every
    /// archetype x sex, standing and with the chest leaned forward/back and twisted, and it rides
    /// 4-6 cm off the back before clearance.
    #[test]
    fn slung_long_guns_never_enter_the_torso() {
        use crate::{hitboxes, rest_pose, Archetype, BodyFrame, Girth, Joint, Sex};
        let longs = [
            gun_spec(GunFamily::ClassicAssault, 0.88, false, 1955),
            gun_spec(GunFamily::BattleRifle, 1.09, false, 1954),
            gun_spec(GunFamily::ModernAssault, 0.99, false, 1970),
            gun_spec(GunFamily::PumpShotgun, 1.0, false, 1960),
            gun_spec(GunFamily::BoltSniper, 1.12, false, 1960),
            gun_spec(GunFamily::HeavySniper, 1.45, false, 1990),
            gun_spec(GunFamily::CompactSmg, 0.68, false, 1966),
        ];
        let lean = |pose: &mut crate::Pose, ax: Vec3, ang: f32| {
            let pivot = pose.get(Joint::SpineMid);
            let q = Quat::from_axis_angle(ax, ang);
            for j in [Joint::Chest, Joint::Neck, Joint::Head, Joint::HeadTop, Joint::ClavicleL, Joint::ClavicleR, Joint::ShoulderL, Joint::ShoulderR, Joint::ElbowL, Joint::ElbowR, Joint::WristL, Joint::WristR, Joint::FingerTipL, Joint::FingerTipR] {
                pose.set(j, pivot + q * (pose.get(j) - pivot));
            }
        };
        let (mut worst_before, mut worst_after, mut max_push) = (f32::MIN, f32::MIN, 0.0f32);
        for a in Archetype::ALL {
            for sex in [Sex::Male, Sex::Female] {
                let props = a.proportions(sex);
                let s = props.height / 1.8;
                let depth = 0.122 * s * Girth::from(&props).torso;
                for (ax, ang) in [(Vec3::X, 0.0), (Vec3::X, -0.35), (Vec3::X, 0.25), (Vec3::Y, 0.5), (Vec3::Y, -0.5), (Vec3::Z, 0.25)] {
                    let mut pose = rest_pose(&props);
                    lean(&mut pose, ax, ang);
                    let caps: Vec<co_core::Capsule> = hitboxes(&pose, &props).into_iter().filter(|(bp, _)| SLING_TORSO.contains(bp)).map(|(_, c)| c).collect();
                    let cf = BodyFrame::chest(&pose);
                    let rot = Quat::from_mat3(&glam::Mat3::from_cols(cf.right, cf.up, -cf.fwd)).normalize();
                    for g in &longs {
                        assert_eq!(carry_spot(g, 0), CarrySpot::Back);
                        let (o, r) = carry_local(g, CarrySpot::Back, s, 0.2, depth);
                        // Spine offset before any clearance: bore 4-6 cm behind the back surface.
                        let spine = o.z + (r * Vec3::new(0.0, 0.0, -g.length * 0.5)).z - depth;
                        assert!((0.04 * s - 1e-4..=0.06 * s + 1e-4).contains(&spine), "{a:?} offset {spine}");
                        let place = (pose.get(Joint::Chest) + rot * o, rot * r);
                        worst_before = worst_before.max(sling_penetration(g, place, &caps, 0.01));
                        let (cleared, push) = sling_clear(g, place, &caps, -cf.fwd, 0.01);
                        let after = sling_penetration(g, cleared, &caps, 0.01);
                        worst_after = worst_after.max(after);
                        max_push = max_push.max(push);
                        assert!(after <= 1e-4, "{a:?} {sex:?} {:?} lean {ax}/{ang}: still {after} m inside", g.family);
                    }
                }
            }
        }
        // The clearance stays a nudge, not a gun floating off the back.
        assert!(max_push < 0.12, "push {max_push}");
        println!("sling: worst penetration before {:.1} cm, after {:.2} cm, max push {:.1} cm", worst_before * 100.0, worst_after * 100.0, max_push * 100.0);
    }

    /// G1 (jury V2): the body shows only the active loadout: no slung long gun on covert / dress
    /// missions, never two long guns, nothing but the hands' weapon under a cocktail dress or catsuit.
    #[test]
    fn carry_policy_shows_only_the_active_loadout() {
        for m in [2u32, 4] {
            assert_eq!(carry_policy(m), CarryPolicy::Concealed, "M{m}");
        }
        for m in [3u32, 5, 6, 8, 9, 10] {
            assert_eq!(carry_policy(m), CarryPolicy::Covert, "M{m}");
        }
        for m in [0u32, 1, 7] {
            assert_eq!(carry_policy(m), CarryPolicy::Military, "M{m}");
        }
        for m in 0..=10u32 {
            let p = carry_policy(m);
            for held_long in [false, true] {
                // Never two long guns: with a long gun in the hands nothing rides on the back.
                if held_long {
                    assert!(!body_shows(p, CarrySpot::Back, true) && !body_shows(p, CarrySpot::BackCross, true), "M{m}");
                }
                assert!(!body_shows(p, CarrySpot::Stowed, held_long));
                // A slung long gun only on uniformed missions.
                assert_eq!(body_shows(p, CarrySpot::Back, held_long), p == CarryPolicy::Military && !held_long, "M{m}");
                // Holster / belt pouch hidden only under a dress or catsuit.
                assert_eq!(body_shows(p, CarrySpot::HipR, held_long), p != CarryPolicy::Concealed, "M{m}");
            }
        }
    }

    #[test]
    fn switch_blend_is_continuous_and_held_flag_flips_mid_phase() {
        let a = (Vec3::ZERO, Quat::IDENTITY);
        let b = (Vec3::new(1.0, 0.0, 0.0), Quat::from_rotation_y(1.0));
        let mut prev = blend_placement(a, b, 0.0, Vec3::Y, 0.1).0;
        assert!(prev.length() < 1e-6);
        for i in 1..=50 {
            let p = blend_placement(a, b, i as f32 / 50.0, Vec3::Y, 0.1).0;
            assert!((p - prev).length() < 0.06, "jump at {i}");
            prev = p;
        }
        assert!((prev - b.0).length() < 1e-5);
        // Bezier transit: exact endpoints, the midpoint bends toward the control point.
        let via = Vec3::new(0.5, 1.0, 0.0);
        let s0 = blend_via(a, b, 0.0, via, 0.4);
        let s1 = blend_via(a, b, 1.0, via, 0.4);
        assert!((s0.0 - a.0).length() < 1e-5 && (s1.0 - b.0).length() < 1e-4);
        let m = blend_via(a, b, 0.5, via, 0.4);
        let centre = m.0 + m.1 * Vec3::new(0.0, 0.0, -0.4);
        assert!(centre.y > 0.45, "{centre}");
        assert!(held_in_switch(0, 0.0));
        assert!(held_in_switch(1, 0.3) && !held_in_switch(1, 0.7));
        assert!(!held_in_switch(2, 0.2) && held_in_switch(2, 0.8));
    }

    #[test]
    fn dropped_weapon_falls_and_rests_on_the_ground() {
        let mut d = DropBody::new(Vec3::new(0.0, 1.3, 0.0), Quat::from_rotation_x(0.4), Vec3::new(0.8, 0.5, -0.3), Vec3::new(3.0, 1.0, 0.5));
        let mut t = 0.0;
        while !d.resting && t < 10.0 {
            d.step(1.0 / 60.0, 0.2, 0.025);
            t += 1.0 / 60.0;
            assert!(d.pos.is_finite() && d.pos.y >= 0.2 + 0.025 - 1e-5);
        }
        assert!(d.resting && t < 3.0, "rested after {t}s");
        assert!((d.pos.y - 0.225).abs() < 1e-4);
        // Lying on its side with the bore horizontal.
        assert!((d.rot * Vec3::NEG_Z).y.abs() < 1e-3);
        assert!((d.rot * Vec3::X).y > 0.99);
        // Big frame-time hitches stay stable.
        let mut d2 = DropBody::new(Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO);
        for _ in 0..40 {
            d2.step(0.3, 0.0, 0.02);
        }
        assert!(d2.resting && d2.pos.is_finite());
    }

    #[test]
    fn char5_launcher_glow_and_dropped_mags() {
        // Launcher: fat barrel (>= 50 mm, ~2x a rifle barrel), wood, long gun, two hands, grip behind the fore-end.
        assert_eq!(GunFamily::from_id("gl40"), Some(GunFamily::Launcher));
        let s = gun_spec(GunFamily::Launcher, 0.73, false, 1961);
        assert_eq!(s.furniture, Furniture::Wood);
        assert!(s.long_gun && s.two_handed && s.grip_from_butt < s.foregrip_from_butt && s.foregrip_from_butt < s.length);
        let barrel = s.parts.iter().find(|p| p.tag == PartTag::Barrel).unwrap();
        let rifle = gun_spec(GunFamily::ClassicAssault, 0.88, false, 1955);
        let rb = rifle.parts.iter().find(|p| p.tag == PartTag::Barrel).unwrap();
        assert!(barrel.size.x >= 0.05 && barrel.size.x >= 2.0 * rb.size.x, "launcher barrel {} vs rifle {}", barrel.size.x, rb.size.x);
        // At the jury scale (~467 px/m) the barrel is >= 23 px thick.
        assert!(barrel.size.x * 467.0 >= 23.0);
        // Glow: sleeve slightly fatter than the barrel; ramp dark -> red -> orange.
        let g = s.glow_parts(0.0025);
        assert_eq!(g.len(), 1);
        assert!(g[0].size.x > barrel.size.x);
        assert!(barrel_glow(0.1).is_none());
        let (r1, _) = barrel_glow(0.4).unwrap();
        let (r2, _) = barrel_glow(0.75).unwrap();
        let (r3, e3) = barrel_glow(1.0).unwrap();
        assert!(r1[0] > 5.0 * r1[1], "red at 0.4: {r1:?}");
        assert!(r2[1] > r1[1] && r3[1] > r2[1], "greener (orange) as it heats");
        assert!(e3 > barrel_glow(0.4).unwrap().1);
        // Dropped mags: rifle yes (its banana segments), revolver / pump / bolt no, launcher drops its case.
        assert!(rifle.dropped_mag().is_some_and(|v| v.len() >= 4));
        assert!(gun_spec(GunFamily::Revolver, 0.28, false, 1955).dropped_mag().is_some(), "speed-loader");
        assert!(gun_spec(GunFamily::Pistol, 0.17, false, 1950).dropped_mag().is_some(), "pistol mag in the grip");
        assert!(gun_spec(GunFamily::PumpShotgun, 1.0, false, 1950).dropped_mag().is_none());
        assert!(gun_spec(GunFamily::BoltSniper, 1.12, false, 1955).dropped_mag().is_none());
        assert!(s.dropped_mag().is_some());
        for fam in [GunFamily::FragGrenade, GunFamily::Crossbow] {
            assert!(gun_spec(fam, 0.8, false, 1960).glow_parts(0.0).is_empty() || fam == GunFamily::Crossbow);
        }
    }
}
