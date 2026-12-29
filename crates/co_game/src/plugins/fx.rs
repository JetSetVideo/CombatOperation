//! FXHUD lane (Artist #3 particles + Artist #2 lettering). Drawn-style effects:
//! ink-outlined muzzle-flash stars, ink-streak tracers (from `ProjectileView`,
//! fallback from `ShotFired` + ray), impact particles by material (splinters,
//! sparks, dust, glass shards, water), ink-star hit spatter (no gore), bouncing
//! shell casings, smoke puffs, and world-space onomatopoeia (PAN! BLAM! BRRRAP!
//! PFFT, TOK KLANG KRSSH PAF, BOOOM, TAP TAP) projected to the screen.
//!
//! Everything is POOLED: mesh/material handles are created once at Startup, the
//! particle/tracer/word entities are spawned once (hidden) and recycled. Per frame:
//! O(active) transform writes, no asset creation, no allocation in hot loops.
//! Cost is measured every frame into `Telemetry` `fx.cpu_ms` (budget 1 ms).
use crate::state::*;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use co_core::events::NoiseKind;
use co_core::{Caliber, CueId, GameEvent, MaterialId, Rng, Surface};
use std::time::Instant;

use super::letter_pass::{load_atlas, LetterFrame};

pub mod comic;
pub mod flash;
pub mod ground;
pub mod hand;
pub mod letters;
pub mod page;
pub mod stars;
pub mod warm;
pub mod world5;

pub struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(warm::WarmPlugin)
            .insert_resource(FxRng(Rng::new(7)))
            .init_resource::<FxState>()
            .init_resource::<comic::ComicFx>()
            .init_resource::<world5::FxWorld5>()
            .init_resource::<letters::LetterMind>()
            .init_resource::<ground::Prints>()
            .init_resource::<flash::Flashes>()
            .add_systems(Startup, (setup_fx, comic::setup_comic, flash::setup))
            .add_systems(
                Update,
                ((fx_events, flash::light_up, flash::draw).chain(), world5::fx_w5_events, world5::fx_conditions, ground::gust_word, letters::write_words, ground::snow_prints, stars::stun_stars, fx_particles, fx_tracers, fx_words, fx_word_ink, (comic::comic_overlay, comic::fx_hitstop, comic::comic_telemetry, hand::hand_ink, hand::overrun_corners).chain())
                    .chain()
                    .in_set(CoSet::Hud),
            );
    }
}

/// FX6: 384 -> 640 (weather, fires, fireballs and barrel smoke share the pool).
pub const MAX_PARTICLES: usize = 640;
/// The HUD's lettering family, heavy weight (Shantell Sans Informal ExtraBold, OFL).
pub const FONT_SFX: &str = "fonts/ShantellSans-InformalExtraBold.ttf";
/// Muzzle star: rendered frames it stays on screen (1-2, F6).
pub const MUZZLE_FRAMES: u8 = 2;
pub const MAX_TRACERS: usize = 64;
pub const MAX_WORDS: usize = 24;
/// Seconds a tracer streak stays inked after its projectile is gone.
pub const LINGER_S: f32 = 0.15;

#[derive(Resource)]
pub struct FxRng(pub Rng);

// ---------------------------------------------------------------- pure rules

/// G6: weapon classes for the lettering (a .357 revolver goes BLAM!, a rifle never FUMP).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WClass {
    Pistol,
    Revolver,
    Smg,
    Rifle,
    Sniper,
    Shotgun,
    Crossbow,
}

/// Weapon class from the weapon's display name (COMBAT catalogue), the caliber as fallback.
pub fn weapon_class(name: &str, caliber: Caliber) -> WClass {
    use Caliber::*;
    let n = name.to_lowercase();
    if n.contains("revolver") {
        WClass::Revolver
    } else if n.contains("crossbow") || n.contains("xbow") {
        WClass::Crossbow
    } else if n.contains("shotgun") {
        WClass::Shotgun
    } else if n.contains("sniper") || n.contains("anti-materiel") || n.contains("long-range") {
        WClass::Sniper
    } else if n.contains("smg") || n.contains("submachine") {
        WClass::Smg
    } else if n.contains("rifle") || n.contains("carbine") {
        WClass::Rifle
    } else if n.contains("pistol") {
        WClass::Pistol
    } else {
        match caliber {
            Magnum357 => WClass::Revolver,
            Nato556 | Soviet762x39 | Nato762 => WClass::Rifle,
            Lapua338 | Bmg50 => WClass::Sniper,
            Gauge12 => WClass::Shotgun,
            Bolt => WClass::Crossbow,
            Lr22 | Acp32 | Para9 | Acp45 => WClass::Pistol,
        }
    }
}

/// Onomatopoeia per weapon class (G6). `burst` = this shooter fired < 0.35 s ago.
/// FUMP is kept for smoke / launchers only.
pub fn word_for_class(class: WClass, suppressed: bool, burst: bool) -> &'static str {
    if suppressed {
        return "PFFT";
    }
    match (class, burst) {
        (WClass::Pistol, false) => "PAN!",
        (WClass::Pistol, true) => "PAN! PAN!",
        (WClass::Revolver, _) => "BLAM!",
        (WClass::Smg, false) => "TAK!",
        (WClass::Smg, true) => "BRRRT!",
        (WClass::Rifle, false) => "KRAK!",
        (WClass::Rifle, true) => "TAC-TAC-TAC!",
        (WClass::Sniper, _) => "KA-BLAM!",
        (WClass::Shotgun, _) => "BOOM!",
        (WClass::Crossbow, _) => "THWIP",
    }
}

/// Does this weapon throw a spent case per shot? Revolvers keep theirs in the cylinder,
/// crossbows have none.
pub fn ejects_brass(class: WClass) -> bool {
    !matches!(class, WClass::Revolver | WClass::Crossbow)
}

/// Onomatopoeia for a gunshot by caliber only (kept for callers without a weapon name).
#[cfg_attr(not(test), allow(dead_code))]
pub fn word_for_shot(caliber: Caliber, suppressed: bool, burst: bool) -> &'static str {
    use Caliber::*;
    if suppressed || caliber == Lr22 {
        return "PFFT";
    }
    if burst {
        return "BRRRAP!";
    }
    match caliber {
        Acp32 | Para9 | Acp45 => "PAN!",
        Magnum357 | Nato556 | Soviet762x39 | Nato762 => "BLAM!",
        Lapua338 | Bmg50 => "KA-BLAM!",
        Gauge12 => "BOOM!",
        Bolt => "THWIP",
        Lr22 => "PFFT",
    }
}

/// Onomatopoeia for a projectile meeting a surface.
pub fn word_for_material(m: MaterialId) -> &'static str {
    use MaterialId::*;
    match m {
        Wood | Plywood => "TOK",
        Steel | SheetMetal => "KLANG",
        Glass | Ice => "KRSSH",
        Concrete | ReinforcedConcrete | Brick | Plaster | Drywall => "TCHAK",
        Water => "PLOUF",
        Sand | Dirt => "THUP",
        Fabric | Rubber => "FFT",
        Flesh | Bone | Kevlar => "WHAK!",
        Air => "",
    }
}

/// Which particle family an impact on `m` throws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImpactKind {
    Splinters,
    Sparks,
    Shards,
    Dust,
    Splash,
    Soft,
}

pub fn impact_kind(m: MaterialId) -> ImpactKind {
    use MaterialId::*;
    match m {
        Wood | Plywood => ImpactKind::Splinters,
        Steel | SheetMetal | Kevlar => ImpactKind::Sparks,
        Glass | Ice => ImpactKind::Shards,
        Concrete | ReinforcedConcrete | Brick | Plaster | Drywall => ImpactKind::Dust,
        Water => ImpactKind::Splash,
        Sand | Dirt | Fabric | Rubber | Flesh | Bone | Air => ImpactKind::Soft,
    }
}

/// Particle count for an impact; grows with energy (J), capped. Shotgun pellets
/// (~300 J) throw fewer each than a rifle round (~3 kJ).
pub fn impact_count(kind: ImpactKind, energy_j: f32) -> usize {
    let base = match kind {
        ImpactKind::Splinters => 6.0,
        ImpactKind::Sparks => 8.0,
        ImpactKind::Shards => 7.0,
        ImpactKind::Dust => 5.0,
        ImpactKind::Splash => 8.0,
        ImpactKind::Soft => 4.0,
    };
    let k = (energy_j.max(1.0) / 1500.0).sqrt().clamp(0.4, 1.6);
    ((base * k).round() as usize).clamp(2, 12)
}

/// Life envelope 0..1 at normalised age `t`: fast attack, hold, linear release.
pub fn envelope(t: f32, attack: f32, release_from: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let a = if attack > 0.0 { (t / attack).min(1.0) } else { 1.0 };
    let r = if t > release_from { ((1.0 - t) / (1.0 - release_from).max(1e-4)).max(0.0) } else { 1.0 };
    a * r
}

/// Comic "pop" scale for a word: overshoot to 1.25 then settle at 1.0.
pub fn pop_scale(age: f32) -> f32 {
    if age < 0.08 {
        0.35 + (1.25 - 0.35) * (age / 0.08)
    } else if age < 0.18 {
        1.25 - 0.25 * ((age - 0.08) / 0.10)
    } else {
        1.0
    }
}

/// Screen font size (logical px) for a word of base size `base` seen at `dist` m.
pub fn word_size(base: f32, dist: f32) -> f32 {
    (base * (10.0 / dist.max(0.5)).clamp(0.4, 1.0)).clamp(12.0, 96.0)
}

/// Tracer streak (tail, head) for a projectile: at least 0.8 m, at most 12 m
/// behind the head along the velocity (longer if the frame step was longer),
/// and never closer than `near` metres to the camera (no ink slab in the face).
pub fn streak(pos: Vec3, prev: Vec3, vel: Vec3, cam: Vec3, near: f32) -> Option<(Vec3, Vec3)> {
    let dir = vel.normalize_or_zero();
    if dir == Vec3::ZERO {
        return None;
    }
    let len = (vel.length() * 0.015).clamp(0.8, 12.0).max(pos.distance(prev).min(16.0));
    clip_near(pos - dir * len, pos, cam, near)
}

/// Particles closer than this to the camera are hidden (no smoke slab in the lens).
pub const NEAR_CULL_M: f32 = 1.0;
/// ... and reach full size from this distance on (smoothstep in between).
pub const NEAR_FULL_M: f32 = 2.0;
/// Largest on-screen size of an ordinary particle, as world size / distance
/// (0.08 rad ~ 6 % of the view height at the 68 deg gameplay FOV, ~9 % at ADS 46 deg).
pub const MAX_ANGULAR: f32 = 0.08;
/// Onomatopoeia alive at once (the oldest is recycled first).
pub const WORD_CAP: usize = 6;
/// Central keep-out zone for words: half extents as a fraction of the screen
/// (0.10 => the central 20 % x 20 % box around the reticle).
pub const CENTRE_FRAC: f32 = 0.10;
/// Smoke grenade cloud lifetime (s) and puff count.
#[cfg_attr(not(test), allow(dead_code))]
pub const SMOKE_LIFE_S: f32 = 8.0;
pub const SMOKE_PUFFS: usize = 24;
/// Footstep noise needed for a TAP TAP word (run on dirt ~0.30, walk 0.15, sneak 0.04).
pub const STEP_WORD_MIN: f32 = 0.25;
/// Supersonic cracks this close to the player read as a near miss (ZIP!/TSING!).
pub const CRACK_NEAR_M: f32 = 3.5;

/// Scale multiplier for a particle of world `size` seen at `dist` m: 0 inside the
/// near-cull sphere, smooth fade-in to `NEAR_FULL_M`, and capped so it never covers
/// more than `max_ang` (size/distance) of the view.
pub fn near_scale(dist: f32, size: f32, max_ang: f32) -> f32 {
    if dist < NEAR_CULL_M {
        return 0.0;
    }
    let f = ((dist - NEAR_CULL_M) / (NEAR_FULL_M - NEAR_CULL_M)).clamp(0.0, 1.0);
    let fade = f * f * (3.0 - 2.0 * f);
    let cap = if size > 1e-6 { (dist * max_ang / size).min(1.0) } else { 1.0 };
    fade * cap
}

/// Ejection port + launch velocity for a casing: from the weapon's right side
/// ~0.28 m behind the muzzle, thrown right/up/slightly forward and never toward the
/// camera (any velocity component toward the lens is removed and reversed a little).
pub fn casing_launch(muzzle: Vec3, dir: Vec3, cam: Vec3, side: f32, up: f32, fwd: f32) -> (Vec3, Vec3) {
    let dir = dir.normalize_or(Vec3::NEG_Z);
    let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
    let port = muzzle - dir * 0.28 + right * 0.05 + Vec3::Y * 0.03;
    let mut vel = right * side + Vec3::Y * up + dir * fwd;
    let to_cam = (cam - port).normalize_or(Vec3::Z);
    let c = vel.dot(to_cam);
    if c > -0.3 {
        vel -= to_cam * (c + 0.3);
    }
    (port, vel)
}

/// Push a word box (centre `p`, half size `half`, logical px) out of the central
/// keep-out zone of a `scr`-sized screen, along the axis needing the least travel.
/// Returns the new centre and whether it moved.
pub fn keep_out_of_centre(p: Vec2, half: Vec2, scr: Vec2) -> (Vec2, bool) {
    let c = scr * 0.5;
    let z = scr * CENTRE_FRAC;
    let d = p - c;
    let ox = z.x + half.x - d.x.abs();
    let oy = z.y + half.y - d.y.abs();
    if ox <= 0.0 || oy <= 0.0 {
        return (p, false);
    }
    let mut out = p;
    if ox <= oy {
        let s = if d.x >= 0.0 { 1.0 } else { -1.0 };
        out.x = c.x + s * (z.x + half.x + 1.0);
    } else {
        // Ties and centred words go up (away from the player's body below the reticle).
        let s = if d.y > 0.0 { 1.0 } else { -1.0 };
        out.y = c.y + s * (z.y + half.y + 1.0);
    }
    (out, true)
}

/// True if a word box (centre, half size) overlaps the central keep-out zone.
pub fn in_centre(p: Vec2, half: Vec2, scr: Vec2) -> bool {
    let d = (p - scr * 0.5).abs();
    let z = scr * CENTRE_FRAC;
    d.x < z.x + half.x - 0.5 && d.y < z.y + half.y - 0.5
}

/// Approximate half size (px) of a Bangers word of `chars` letters at `font` px.
pub fn word_half(chars: usize, font: f32, scale: f32) -> Vec2 {
    Vec2::new(0.28 * font * chars.max(1) as f32, 0.6 * font) * scale
}

/// TAP TAP for a footstep? Loud enough, and never for the player's own sneaking.
pub fn step_word(loudness: f32, own: bool, sneaking: bool) -> bool {
    loudness >= STEP_WORD_MIN && !(own && sneaking)
}

/// Near-miss word for a supersonic crack `dist` m from the player (None = too far).
pub fn word_for_crack(dist: f32) -> Option<&'static str> {
    if dist <= 1.5 {
        Some("ZIP!")
    } else if dist <= CRACK_NEAR_M {
        Some("TSING!")
    } else {
        None
    }
}

// ---------------------------------------------------------------- data

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxShape {
    Quad,
    Star,
    Disc,
    Tri,
    Casing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxInk {
    Ink,
    Flash,
    Core,
    Spark,
    Wood,
    Dust,
    Chip,
    Glass,
    Water,
    Smoke,
    Brass,
    Star,
    /// Shaded underside of a smoke-grenade cloud.
    SmokeShade,
    /// FX6: flame tongues / fireball body.
    Fire,
    /// FX6: robot oil.
    Oil,
    /// FX6: fire / explosion smoke.
    SmokeDark,
    /// FX6: rain splash crowns.
    Rain,
}

const INKS: [FxInk; 17] = [
    FxInk::Ink,
    FxInk::Flash,
    FxInk::Core,
    FxInk::Spark,
    FxInk::Wood,
    FxInk::Dust,
    FxInk::Chip,
    FxInk::Glass,
    FxInk::Water,
    FxInk::Smoke,
    FxInk::Brass,
    FxInk::Star,
    FxInk::SmokeShade,
    FxInk::Fire,
    FxInk::Oil,
    FxInk::SmokeDark,
    FxInk::Rain,
];

fn ink_color(i: FxInk) -> Color {
    match i {
        FxInk::Ink => Color::srgb(0.06, 0.05, 0.08),
        FxInk::Flash => Color::srgb(1.0, 0.78, 0.18),
        FxInk::Core => Color::srgb(1.0, 0.98, 0.85),
        FxInk::Spark => Color::srgb(1.0, 0.62, 0.12),
        FxInk::Wood => Color::srgb(0.55, 0.36, 0.18),
        FxInk::Dust => Color::srgb(0.78, 0.74, 0.66),
        FxInk::Chip => Color::srgb(0.52, 0.50, 0.48),
        FxInk::Glass => Color::srgb(0.70, 0.92, 1.0),
        FxInk::Water => Color::srgb(0.35, 0.62, 0.95),
        FxInk::Smoke => Color::srgb(0.86, 0.85, 0.82),
        FxInk::Brass => Color::srgb(0.85, 0.65, 0.22),
        FxInk::Star => Color::srgb(1.0, 0.92, 0.30),
        FxInk::SmokeShade => Color::srgb(0.70, 0.71, 0.72),
        FxInk::Fire => Color::srgb(0.98, 0.36, 0.06),
        FxInk::Oil => Color::srgb(0.10, 0.08, 0.05),
        FxInk::SmokeDark => Color::srgb(0.30, 0.29, 0.29),
        FxInk::Rain => Color::srgb(0.80, 0.90, 1.0),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub active: bool,
    pub shape: FxShape,
    pub ink: FxInk,
    pub pos: Vec3,
    pub vel: Vec3,
    pub grav: f32,
    pub drag: f32,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    /// Size multiplier reached at end of life (smoke grows, sparks shrink).
    pub grow: f32,
    /// Height/width ratio (splinters, sparks are streaks).
    pub stretch: f32,
    pub roll: f32,
    pub spin: f32,
    /// Ground height for bouncing (NaN = no ground test).
    pub floor: f32,
    pub bounce: f32,
    /// Pushed toward the camera by this many metres (draw order for outlines).
    pub lift: f32,
    /// Max on-screen size (size/distance), see `near_scale`. Smoke clouds are uncapped.
    pub max_ang: f32,
    /// Long soft smoke-grenade puff (slow bloom envelope, never stolen by the pool).
    pub cloud: bool,
    /// Rendered-frame budget (0 = time only): the muzzle star lives exactly 1-2 frames
    /// whatever the frame rate.
    pub frames: u8,
    /// Brass (row G2): contacts so far, the floor it falls on, whose gun.
    pub hits: u8,
    pub surface: Surface,
    pub src: u32,
}

impl Default for Particle {
    fn default() -> Self {
        Self {
            active: false,
            shape: FxShape::Quad,
            ink: FxInk::Ink,
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            grav: 0.0,
            drag: 0.0,
            age: 0.0,
            life: 1.0,
            size: 0.1,
            grow: 1.0,
            stretch: 1.0,
            roll: 0.0,
            spin: 0.0,
            floor: f32::NAN,
            bounce: 0.0,
            lift: 0.0,
            max_ang: MAX_ANGULAR,
            cloud: false,
            frames: 0,
            hits: 0,
            surface: Surface::Stone,
            src: u32::MAX,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FakeTracer {
    pub active: bool,
    pub origin: Vec3,
    pub dir: Vec3,
    pub end_t: f32,
    pub speed: f32,
    pub t: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Word {
    pub active: bool,
    pub text: &'static str,
    pub pos: Vec3,
    pub age: f32,
    pub life: f32,
    pub base: f32,
    pub color: Color,
    pub shadow: Color,
    pub tilt: f32,
    pub shooter: u32,
    pub dirty: bool,
    /// A shot word (counts toward "one word per burst") and whether it was ever on screen.
    pub shot: bool,
    pub seen: bool,
    // ---- row G1: what the drawn sound engine needs to judge the word (`fx/letters.rs`); ignored while the row is off
    pub cue: Option<CueId>,
    /// The SAME loudness as the matching `Noise`; 0 = the cue's own.
    pub loud: f32,
    /// Length of the sound, s (0 = the cue's own; a bomb: seconds left).
    pub dur: f32,
    /// Who made it (None = nobody in particular).
    pub src: Option<u32>,
    pub surface: Surface,
    pub normal: Option<Vec3>,
    /// Direction or velocity the word follows.
    pub dir: Vec3,
    pub hold: Option<u32>,
    pub fam: Option<co_core::onoma::Family>,
    /// Next round of a burst / of an automatic gun.
    pub burst: bool,
    pub auto: bool,
    pub rounds: u32,
    pub g: letters::Grown,
}

/// Pool bookkeeping (pure data; the ECS side mirrors it).
#[derive(Resource, Default)]
pub struct FxState {
    pub particles: Vec<Particle>,
    pub p_cursor: usize,
    pub fakes: Vec<FakeTracer>,
    pub words: Vec<Word>,
    pub w_cursor: usize,
    /// (shooter id, time of last shot, word slot)
    pub last_shot: Vec<(u32, f32, usize)>,
    /// (source id, time) for footstep words.
    pub last_step: Vec<(u32, f32)>,
    pub clock: f32,
    /// Last time ProjectileView had entries (fallback tracers stop once BALLISTICS fills it).
    pub view_seen: f32,
    pub cpu_ms: f32,
    pub spawned_total: u64,
    /// Per-frame counters (telemetry): particles hidden / shrunk by the near rule.
    pub near_hidden: u32,
    pub near_capped: u32,
    pub words_pushed: u32,
    pub words_in_centre: u32,
    pub words_recycled: u64,
    /// G6 closure: player bursts, bursts whose word reached the screen, hit/miss words,
    /// revolver casings (must stay 0).
    pub bursts: u32,
    pub bursts_worded: u32,
    pub hit_words: u32,
    pub miss_words: u32,
    pub revolver_brass: u32,
    pub smoke_clouds: u32,
    pub muzzle_grip: u64,
    pub cracks: u64,
    pub steps_words: u64,
    pub muzzle_stars: u64,
    /// Puffs this file drew at a muzzle (0 while row C2 draws them).
    pub shot_puffs: u64,
    /// QA override of `MUZZLE_FRAMES` (`CO_FXHUD_MUZZLE_FRAMES=<n>`, review captures only; 0 = default).
    pub muzzle_frames: u8,
    pub smoke_events: u64,
    /// Words hidden by the settings (onomatopoeia off) or a cinematic shot this frame.
    pub words_muted: bool,
    /// FX6 E1: lettering era of the level (None = FX6 off: wave-4 words and style).
    pub era: Option<comic::Era>,
    pub era_words: u64,
    /// Row G1 is on: words are asked for here and judged by `letters::write_words`.
    pub g1: bool,
    /// Row G2: steps by ground, prints, brass, tick.
    pub g2: bool,
    /// Share 0..1 of a rich page (row I4, `hand.rs`): words a little larger, moods silent.
    pub lavish: f32,
    /// Words are drawn by the `LetterPass` (row E5, gate 6.2; `CO_LETTERS=ui|pass` decides by hand), else by UI text.
    pub pass: bool,
    pub asks: Vec<Word>,
    /// Row G2: brass that touched the floor this frame, time of the last word per contact, words so far.
    pub contacts: Vec<ground::Contact>,
    pub brass_t: [f32; 3],
    pub brass_words: u64,
}

impl FxState {
    /// Take a free particle slot (round-robin, steals the oldest when full).
    pub fn emit(&mut self, p: Particle) {
        if self.particles.is_empty() {
            return;
        }
        let n = self.particles.len();
        // Free slot first, else steal the next short-lived one (smoke clouds stay).
        let free = (0..n).map(|k| (self.p_cursor + k) % n).find(|&i| !self.particles[i].active);
        let slot = free
            .or_else(|| (0..n).map(|k| (self.p_cursor + k) % n).find(|&i| !self.particles[i].cloud))
            .unwrap_or(self.p_cursor % n);
        self.particles[slot] = Particle { active: true, age: 0.0, ..p };
        self.p_cursor = (slot + 1) % n;
        self.spawned_total += 1;
    }

    pub fn active_particles(&self) -> usize {
        self.particles.iter().filter(|p| p.active).count()
    }

    /// Place a word; returns its slot.
    /// At most `WORD_CAP` words live at once: past the cap the oldest one is recycled.
    /// Row G1: the word is only asked for (usize::MAX comes back), the engine decides later in the frame.
    pub fn say(&mut self, w: Word) -> usize {
        if self.g1 {
            self.asks.push(w);
            return usize::MAX;
        }
        let n = self.words.len().max(1);
        let live = self.words.iter().filter(|w| w.active).count();
        let mut slot = self.w_cursor % n;
        if live >= WORD_CAP.min(n) {
            // Recycle the oldest word, but never a player's shot word before it was seen (G6:
            // one lettered word per burst), unless every live word is one.
            let unseen_shot = |w: &Word| w.shot && !w.seen;
            let pick = self.words.iter().enumerate().filter(|(_, w)| w.active && !unseen_shot(w)).max_by(|a, b| a.1.age.total_cmp(&b.1.age));
            let pick = pick.or_else(|| self.words.iter().enumerate().filter(|(_, w)| w.active).max_by(|a, b| a.1.age.total_cmp(&b.1.age)));
            if let Some((i, _)) = pick {
                slot = i;
                self.words_recycled += 1;
            }
        } else {
            for k in 0..n {
                let i = (self.w_cursor + k) % n;
                if self.words.get(i).is_some_and(|w| !w.active) {
                    slot = i;
                    break;
                }
            }
        }
        // FX6 E1: the era letters the word (size, tilt, manga ink-on-paper / noir muted fills).
        let w = match self.era {
            Some(era) => {
                let es = comic::era_style(era);
                let (color, shadow) = comic::era_colors(era, w.color, w.shadow);
                Word { base: w.base * es.size, tilt: w.tilt * es.tilt, color, shadow, ..w }
            }
            None => w,
        };
        if let Some(s) = self.words.get_mut(slot) {
            *s = Word { active: true, age: 0.0, dirty: true, ..w };
        }
        self.w_cursor = (slot + 1) % n;
        slot
    }

    /// FX6 E1: the era's word for `ev` (wave-4 `old` word when FX6 is off).
    pub fn sfx(&mut self, ev: comic::Sfx, old: &'static str, seed: u32) -> &'static str {
        match self.era {
            Some(era) => {
                self.era_words += 1;
                comic::era_word(era, ev, seed)
            }
            None => old,
        }
    }

    /// True if an active word with the same text sits within `r` m and is younger than `age`.
    pub fn recent_word_near(&self, text: &str, pos: Vec3, r: f32, age: f32) -> bool {
        self.words.iter().any(|w| w.active && w.text == text && w.age < age && w.pos.distance(pos) < r)
    }
}

/// Clip a segment so its tail stays `near` m away from the camera.
pub fn clip_near(tail: Vec3, head: Vec3, cam: Vec3, near: f32) -> Option<(Vec3, Vec3)> {
    let seg = head - tail;
    let len = seg.length();
    if len < 1e-4 {
        return None;
    }
    let dir = seg / len;
    // Sphere |tail + dir*s - cam| = near: roots s_in <= s_out.
    let to_tail = tail - cam;
    let b = to_tail.dot(dir);
    let disc = b * b - (to_tail.length_squared() - near * near);
    if disc <= 0.0 {
        return Some((tail, head));
    }
    let r = disc.sqrt();
    let (s_in, s_out) = (-b - r, -b + r);
    if s_out <= 0.0 || s_in >= len {
        // The segment misses the near sphere.
        return Some((tail, head));
    }
    if s_out >= len - 0.05 {
        return None;
    }
    Some((tail + dir * s_out, head))
}

// ---------------------------------------------------------------- ECS side

/// Cached handles (kept for reuse by later effects; never re-created).
#[derive(Resource)]
#[allow(dead_code)]
pub struct FxAssets {
    pub shapes: [Handle<Mesh>; 5],
    pub inks: Vec<Handle<StandardMaterial>>,
    pub streak_mesh: Handle<Mesh>,
    pub font: Handle<Font>,
}

#[derive(Component)]
pub struct FxSlot(pub usize);
#[derive(Component)]
pub struct FxTracer(pub usize);
#[derive(Component)]
pub struct FxWordSlot(pub usize);
/// G6: ink outline copy of word slot `.0`, offset by `.1` x the stroke width (every SFX word
/// is lettered with a real contour, never a bare grey fill).
#[derive(Component)]
pub struct FxWordInk(pub usize, pub Vec2);

fn shape_index(s: FxShape) -> usize {
    match s {
        FxShape::Quad => 0,
        FxShape::Star => 1,
        FxShape::Disc => 2,
        FxShape::Tri => 3,
        FxShape::Casing => 4,
    }
}

fn ink_index(i: FxInk) -> usize {
    INKS.iter().position(|x| *x == i).unwrap_or(0)
}

/// Flat comic burst star in the XY plane (faces +Z), `points` spikes.
pub fn star_mesh(points: usize, inner: f32) -> Mesh {
    let mut pos = vec![[0.0f32, 0.0, 0.0]];
    let n = points * 2;
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU + std::f32::consts::FRAC_PI_2;
        // Uneven spikes read as hand-drawn.
        let r = if k % 2 == 0 { 0.5 * (0.82 + 0.18 * ((k * 7 % 5) as f32 / 4.0)) } else { 0.5 * inner };
        pos.push([a.cos() * r, a.sin() * r, 0.0]);
    }
    let mut idx = Vec::with_capacity(n * 3);
    for k in 0..n as u32 {
        idx.extend_from_slice(&[0, 1 + k, 1 + (k + 1) % n as u32]);
    }
    let normals = vec![[0.0, 0.0, 1.0]; pos.len()];
    let uvs: Vec<[f32; 2]> = pos.iter().map(|p| [p[0] + 0.5, 0.5 - p[1]]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(idx))
}

fn setup_fx(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
    mut st: ResMut<FxState>,
    level: Res<LevelInfo>,
    mut frame: ResMut<LetterFrame>,
) {
    // FX6 E1: the level's lettering era picks the SFX font and word library.
    st.era = (!comic::fx6_off()).then(|| comic::era_for_year(level.era_year));
    st.g1 = st.era.is_some() && !w6_off("G1");
    st.g2 = st.g1 && !w6_off("G2");
    st.pass = st.g1 && std::env::var("CO_LETTERS").map_or(!w6_off("E5"), |v| v == "pass");
    frame.atlas = load_atlas(&asset_server, st.era.map_or(0, comic::Era::index));
    let shapes = [
        meshes.add(Rectangle::new(1.0, 1.0)),
        meshes.add(star_mesh(8, 0.42)),
        meshes.add(Circle::new(0.5).mesh().resolution(14)),
        meshes.add(Triangle2d::new(Vec2::new(0.0, 0.6), Vec2::new(-0.35, -0.4), Vec2::new(0.4, -0.25))),
        meshes.add(Cylinder::new(0.014, 0.05)),
    ];
    let inks: Vec<Handle<StandardMaterial>> = INKS
        .iter()
        .map(|i| mats.add(StandardMaterial { base_color: ink_color(*i), unlit: true, cull_mode: None, fog_enabled: false, ..default() }))
        .collect();
    let streak_mesh = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    // SFX in the HUD's one lettering family (heavy weight).
    let font = asset_server.load(st.era.map_or(FONT_SFX, comic::era_font));
    for i in 0..MAX_PARTICLES {
        commands.spawn((
            Mesh3d(shapes[0].clone()),
            MeshMaterial3d(inks[0].clone()),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
            FxSlot(i),
        ));
    }
    for i in 0..MAX_TRACERS {
        commands.spawn((Mesh3d(streak_mesh.clone()), MeshMaterial3d(inks[0].clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, FxTracer(i)));
    }
    for i in 0..MAX_WORDS {
        commands.spawn((
            Node { position_type: PositionType::Absolute, width: Val::Px(500.0), ..default() },
            Text::new(""),
            TextFont { font: font.clone(), font_size: 32.0, ..default() },
            TextColor(Color::WHITE),
            TextShadow { offset: Vec2::new(3.0, 3.0), color: Color::BLACK },
            TextLayout::new_with_justify(JustifyText::Center),
            GlobalZIndex(5),
            Visibility::Hidden,
            FxWordSlot(i),
        ));
    }
    for i in 0..MAX_WORDS {
        for d in [Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, -1.0), Vec2::new(1.4, 0.0), Vec2::new(-1.4, 0.0)] {
            commands.spawn((
                Node { position_type: PositionType::Absolute, width: Val::Px(500.0), ..default() },
                Text::new(""),
                TextFont { font: font.clone(), font_size: 32.0, ..default() },
                TextColor(Color::BLACK),
                TextLayout::new_with_justify(JustifyText::Center),
                GlobalZIndex(4),
                Visibility::Hidden,
                FxWordInk(i, d),
            ));
        }
    }
    st.particles = vec![Particle::default(); MAX_PARTICLES];
    st.muzzle_frames = std::env::var("CO_FXHUD_MUZZLE_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    st.fakes = vec![FakeTracer::default(); MAX_TRACERS];
    st.words = vec![Word::default(); MAX_WORDS];
    commands.insert_resource(FxAssets { shapes, inks, streak_mesh, font });
}

/// Age a live particle by one rendered frame; false = it dies this frame (time or frame
/// budget spent). A particle emitted with `frames = n + 1` is drawn on exactly n frames.
pub fn tick_life(p: &mut Particle, dt: f32) -> bool {
    p.age += dt;
    let out_of_frames = p.frames == 1;
    if p.frames > 1 {
        p.frames -= 1;
    }
    !(p.age >= p.life || out_of_frames)
}

fn rand_dir(rng: &mut Rng) -> Vec3 {
    Vec3::new(rng.gauss(), rng.gauss(), rng.gauss()).normalize_or(Vec3::Y)
}

/// Emit `p` plus an ink outline behind it (same motion, bigger, no lift).
fn emit_outlined(st: &mut FxState, p: Particle, ratio: f32) {
    st.emit(Particle { ink: FxInk::Ink, size: p.size * ratio, lift: p.lift, ..p });
    st.emit(Particle { lift: p.lift + 0.02, ..p });
}

fn spawn_impact(st: &mut FxState, rng: &mut Rng, pos: Vec3, normal: Vec3, kind: ImpactKind, count: usize, floor: f32) {
    let n = normal.normalize_or(Vec3::Y);
    let base = pos + n * 0.03;
    // Hard hits flash a tiny inked star for 2 frames (metal hot, stone/wood paper-white).
    let star = match kind {
        ImpactKind::Sparks => Some(FxInk::Flash),
        ImpactKind::Dust | ImpactKind::Splinters => Some(FxInk::Core),
        _ => None,
    };
    if let Some(fill) = star {
        emit_outlined(st, Particle { shape: FxShape::Star, ink: fill, pos: base, life: 0.2, size: 0.12, roll: rng.range(0.0, 6.3), frames: 3, ..default() }, 1.4);
    }
    for _ in 0..count {
        let r = rand_dir(rng);
        let p = match kind {
            ImpactKind::Splinters => Particle {
                shape: FxShape::Quad, ink: FxInk::Wood, pos: base, vel: n * rng.range(2.0, 5.0) + r * 2.0, grav: 1.0, drag: 0.5,
                life: rng.range(0.5, 0.9), size: rng.range(0.025, 0.045), stretch: rng.range(3.0, 5.0), roll: rng.range(0.0, 6.3),
                spin: rng.range(-15.0, 15.0), floor, bounce: 0.2, grow: 1.0, ..default()
            },
            ImpactKind::Sparks => Particle {
                shape: FxShape::Quad, ink: if rng.f32() < 0.5 { FxInk::Spark } else { FxInk::Flash }, pos: base,
                vel: n * rng.range(2.0, 4.0) + r * rng.range(2.0, 5.0), grav: 0.6, drag: 1.0, life: rng.range(0.15, 0.3),
                size: 0.022, stretch: 5.0, roll: rng.range(0.0, 6.3), grow: 0.3, floor, bounce: 0.4, ..default()
            },
            ImpactKind::Shards => Particle {
                shape: FxShape::Tri, ink: FxInk::Glass, pos: base, vel: n * rng.range(1.0, 3.0) + r * 1.5, grav: 1.0, drag: 0.3,
                life: rng.range(0.6, 1.0), size: rng.range(0.05, 0.09), roll: rng.range(0.0, 6.3), spin: rng.range(-20.0, 20.0),
                floor, bounce: 0.15, ..default()
            },
            ImpactKind::Dust => Particle {
                shape: FxShape::Disc, ink: FxInk::Dust, pos: base, vel: n * rng.range(0.6, 1.6) + r * 0.5 + Vec3::Y * 0.3, grav: 0.0,
                drag: 3.0, life: rng.range(0.6, 1.0), size: rng.range(0.07, 0.11), grow: 3.0, ..default()
            },
            ImpactKind::Splash => Particle {
                shape: FxShape::Disc, ink: FxInk::Water, pos: base, vel: Vec3::Y * rng.range(2.0, 4.0) + r * 1.2, grav: 1.0, drag: 0.2,
                life: rng.range(0.5, 0.8), size: rng.range(0.04, 0.07), grow: 0.6, floor, ..default()
            },
            ImpactKind::Soft => Particle {
                shape: FxShape::Disc, ink: FxInk::Dust, pos: base, vel: n * rng.range(0.4, 1.2) + r * 0.4 + Vec3::Y * 0.4, drag: 3.0,
                life: rng.range(0.5, 0.8), size: 0.07, grow: 2.5, ..default()
            },
        };
        // Every chip, splinter and spark carries an ink contour (drawn, not glowing dots).
        match kind {
            ImpactKind::Dust | ImpactKind::Splash | ImpactKind::Shards | ImpactKind::Soft => emit_outlined(st, p, 1.25),
            ImpactKind::Sparks => emit_outlined(st, p, 1.7),
            ImpactKind::Splinters => emit_outlined(st, p, 1.45),
        }
    }
    // Concrete throws hard chips as well as dust; wood a little dust.
    let extra = match kind {
        ImpactKind::Dust => 3,
        ImpactKind::Splinters => 1,
        _ => 0,
    };
    for _ in 0..extra {
        let r = rand_dir(rng);
        if kind == ImpactKind::Dust {
            st.emit(Particle {
                shape: FxShape::Quad, ink: FxInk::Chip, pos: base, vel: n * rng.range(2.0, 4.0) + r * 1.5, grav: 1.0, life: 0.6,
                size: 0.03, roll: rng.range(0.0, 6.3), spin: 12.0, floor, bounce: 0.3, ..default()
            });
        } else {
            emit_outlined(st, Particle { shape: FxShape::Disc, ink: FxInk::Dust, pos: base, vel: n * 0.8 + r * 0.3, drag: 3.0, life: 0.7, size: 0.08, grow: 2.5, ..default() }, 1.25);
        }
    }
}

fn smoke_puff(st: &mut FxState, rng: &mut Rng, pos: Vec3, vel: Vec3, size: f32, life: f32) {
    let p = Particle {
        shape: FxShape::Disc, ink: FxInk::Smoke, pos, vel: vel + rand_dir(rng) * 0.2 + Vec3::Y * 0.35, drag: 2.0, life,
        size, grow: 3.2, ..default()
    };
    emit_outlined(st, p, 1.18);
}

/// Billboard roll that lays a particle's local +Y along world direction `dir` as seen
/// by a camera with rotation `cam_rot` (y-up roll about the view axis).
pub fn roll_along(dir: Vec3, cam_rot: Quat) -> f32 {
    let (r, u) = (cam_rot * Vec3::X, cam_rot * Vec3::Y);
    let (dr, du) = (dir.dot(r), dir.dot(u));
    if dr.abs() + du.abs() < 1e-4 { 0.0 } else { (-dr).atan2(du) }
}

/// Inked star muzzle flash (F6): an outlined burst star + a forward flame petal along the
/// bore + a white-hot core, all living `MUZZLE_FRAMES` rendered frames.
pub fn muzzle_star(st: &mut FxState, pos: Vec3, dir: Vec3, cam_rot: Quat, size: f32, fill: FxInk) {
    let roll = roll_along(dir, cam_rot);
    let frames = if st.muzzle_frames > 0 { st.muzzle_frames } else { MUZZLE_FRAMES };
    let base = Particle { shape: FxShape::Star, ink: fill, pos, life: 1.0, size, roll: roll + 0.2, frames: frames + 1, max_ang: MAX_ANGULAR * 1.2, ..default() };
    emit_outlined(st, base, 1.35);
    // Forward petal: a stretched star pushed half its length down the bore.
    let petal = Particle { pos: pos + dir * size * 0.55, size: size * 0.55, stretch: 2.4, roll, ..base };
    emit_outlined(st, petal, 1.3);
    st.emit(Particle { ink: FxInk::Core, size: size * 0.4, lift: 0.04, ..base });
    st.muzzle_stars += 1;
}

fn ink_star(st: &mut FxState, pos: Vec3, size: f32, life: f32, fill: FxInk) {
    // Ink outline star + fill star + white-hot core.
    let p = Particle { shape: FxShape::Star, ink: fill, pos, life, size, roll: (pos.x * 13.1 + pos.z * 7.7).sin() * 3.0, ..default() };
    emit_outlined(st, p, 1.35);
    st.emit(Particle { ink: FxInk::Core, size: size * 0.42, lift: 0.04, ..p });
}

/// Smoke-grenade cloud: `SMOKE_PUFFS` big billboarded puffs heaped into a mound
/// (big ones in the middle and high, shaded grey ones low and outside) that bloom in
/// ~0.5 s, drift outward, and thin out over `SMOKE_LIFE_S`. Opaque unlit discs, so
/// they really occlude; RENDER's depth-edge ink draws the curly cumulus outline (no
/// second rim of our own: that read as donuts).
#[cfg_attr(not(test), allow(dead_code))]
pub fn smoke_cloud(st: &mut FxState, rng: &mut Rng, pos: Vec3, floor: f32) {
    smoke_cloud_sized(st, rng, pos, floor, 2.4, SMOKE_LIFE_S);
}

/// `smoke_cloud` for a `GameEvent::SmokeDeployed { radius, seconds }`: the mound covers
/// the radius TACTICS uses for sight blocking and stands ~1.1 x radius tall.
pub fn smoke_cloud_sized(st: &mut FxState, rng: &mut Rng, pos: Vec3, floor: f32, radius: f32, seconds: f32) {
    // The canister lands and smokes from the ground under it (COMBAT's fuse often pops mid-air).
    let base = Vec3::new(pos.x, if floor.is_finite() { floor } else { pos.y }, pos.z);
    let k_r = (radius / 2.4).clamp(0.5, 2.0);
    for k in 0..SMOKE_PUFFS {
        let a = k as f32 * 2.399 + rng.range(-0.3, 0.3); // golden-angle spread, no clumps
        let r = 2.2 * k_r * ((k as f32 + 0.5) / SMOKE_PUFFS as f32).sqrt() * rng.range(0.8, 1.05);
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let mound = 1.0 - r / (2.4 * k_r);
        let h = (0.5 + 1.5 * mound + rng.range(0.0, 0.35)) * k_r;
        let p = Particle {
            shape: FxShape::Disc,
            ink: if h < 1.0 { FxInk::SmokeShade } else { FxInk::Smoke },
            pos: base + out * r + Vec3::Y * h,
            vel: out * rng.range(0.12, 0.35) + Vec3::Y * 0.03,
            drag: 0.35,
            life: seconds * rng.range(0.85, 1.05),
            size: (1.5 + 1.1 * mound + rng.range(0.0, 0.3)) * k_r,
            grow: 1.3,
            roll: rng.range(0.0, 6.3),
            spin: rng.range(-0.08, 0.08),
            max_ang: 100.0,
            cloud: true,
            ..default()
        };
        st.emit(p);
    }
    st.smoke_clouds += 1;
}

#[allow(clippy::too_many_arguments)]
fn fx_events(
    time: Res<Time>,
    mut bus: SimBus,
    mut st: ResMut<FxState>,
    mut rng: ResMut<FxRng>,
    solids: Res<WorldSolids>,
    view: Res<ProjectileView>,
    palette: Res<Palette>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    grips: Query<(&Actor, &WeaponGrip)>,
    player: Query<(&Actor, &Kinematics, &AimState, &GlobalTransform), With<Player>>,
    mut smoke_at: Local<Option<Option<f32>>>,
) {
    let t0 = Instant::now();
    let st = &mut *st;
    let rng = &mut rng.0;
    st.cpu_ms = 0.0;
    let pl = player.single().ok();
    let pid = pl.map(|p| p.0.id);
    let sneaking = pl.is_some_and(|p| p.1.gait == Gait::Sneak);
    let me = pl.map(|p| p.3.translation()).unwrap_or(Vec3::ZERO);
    // QA hook: `CO_FXHUD_TEST_SMOKE=<s>` deploys a smoke cloud on the aim point at app time s,
    // as a real `GameEvent::SmokeDeployed` on the sim bus (so the HUD and TACTICS see it too).
    let when = *smoke_at.get_or_insert_with(|| std::env::var("CO_FXHUD_TEST_SMOKE").ok().and_then(|v| v.parse::<f32>().ok()));
    if let (Some(at), Some(p)) = (when, pl) {
        if time.elapsed_secs() >= at {
            *smoke_at = Some(None);
            let eye = me + Vec3::Y * 1.5;
            let to = p.2.target_point - eye;
            let at = eye + to.normalize_or(Vec3::NEG_Z) * to.length().clamp(6.0, 14.0);
            let floor = solids.ground_height(at.x, at.z, at.y + 1.0);
            bus.emit(GameEvent::SmokeDeployed { pos: Vec3::new(at.x, floor, at.z), radius: 3.0, seconds: 8.0 });
        }
    }
    st.clock += time.delta_secs();
    let now = st.clock;
    if !view.list.is_empty() {
        st.view_seen = now;
    }
    let fallback = now - st.view_seen > 0.5;
    let (cam_pos, cam_rot) = cam.single().map(|g| (g.translation(), g.compute_transform().rotation)).unwrap_or((Vec3::ZERO, Quat::IDENTITY));
    let ink = palette.ink;
    let paper = palette.paper;
    let yellow = palette.accents[1];
    let red = palette.accents[0];
    for e in bus.read_new() {
        match &e {
            GameEvent::SmokeDeployed { pos, radius, seconds } => {
                st.smoke_events += 1;
                let floor = solids.ground_height(pos.x, pos.z, pos.y + 0.5);
                smoke_cloud_sized(st, rng, *pos, floor, *radius, *seconds);
                // FUMP is the smoke / launcher word (never a gunshot).
                let text = st.sfx(comic::Sfx::Smoke, "FUMP!", st.smoke_events as u32);
                st.say(Word { text, cue: Some(CueId::Flame), loud: 0.4, dur: 0.3, pos: Vec3::new(pos.x, floor + radius * 0.9, pos.z), life: 0.9, base: 40.0, color: paper, shadow: ink, tilt: -0.12, shooter: u32::MAX, ..default() });
            }
            GameEvent::ShotFired { shooter, origin, dir, caliber, suppressed } => {
                let props = caliber.props();
                let dir = dir.normalize_or(Vec3::NEG_Z);
                let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
                // Real muzzle from GEAR's weapon model when it is held near the shot origin.
                let grip = grips.iter().find(|(a, g)| a.id == *shooter && g.held && g.muzzle_world != Vec3::ZERO && g.muzzle_world.distance(*origin) < 1.5);
                let muzzle = match grip {
                    Some((_, g)) => {
                        st.muzzle_grip += 1;
                        g.muzzle_world + dir * 0.04
                    }
                    None => *origin + dir * 0.12,
                };
                // C1: the star is drawn from the weapon table (`flash.rs`), C2: the puff is RENDER's (`render/smoke.rs`)
                let (star, puff) = (w6_off("C1"), w6_off("C2"));
                let (size, fill, v, r, life) = if *suppressed { (0.09, FxInk::Smoke, 0.8, 0.06, 0.6) } else { (0.2 + props.loudness * 0.22, FxInk::Flash, 1.2, 0.09, 0.9) };
                if star {
                    muzzle_star(st, muzzle, dir, cam_rot, size, fill);
                }
                if puff {
                    st.shot_puffs += 1;
                    smoke_puff(st, rng, muzzle, dir * v, r, life);
                }
                let wname = grips.iter().find(|(a, _)| a.id == *shooter).map(|(_, g)| g.name.as_str()).unwrap_or("");
                let class = weapon_class(wname, *caliber);
                if ejects_brass(class) {
                    if class == WClass::Revolver {
                        st.revolver_brass += 1;
                    }
                    // Short flick (~1 m to the side), not a stream across the whole frame.
                    let (port, vel) = casing_launch(muzzle, dir, cam_pos, rng.range(1.0, 1.6), rng.range(1.1, 1.7), rng.range(0.1, 0.4));
                    let floor = solids.ground_height(port.x, port.z, port.y);
                    st.emit(Particle {
                        shape: FxShape::Casing, ink: FxInk::Brass, pos: port, vel, grav: 1.0, drag: 0.6,
                        life: 1.1, size: 0.1, roll: rng.range(0.0, 6.3), spin: rng.range(14.0, 22.0), floor, bounce: 0.35,
                        surface: solids.surface_at(port.x, port.z, floor + 0.1), src: shooter.0, ..default()
                    });
                }
                // Word: one per burst; an automatic burst becomes BRRRAP!
                let sid = shooter.0;
                let prev = st.last_shot.iter().position(|(s, _, _)| *s == sid);
                let burst = prev.is_some_and(|i| now - st.last_shot[i].1 < 0.35);
                // The player's own shots: lift the word off the reticle and shrink it.
                let own = Some(*shooter) == pid || origin.distance(cam_pos) < 4.0;
                let at = if own { *origin + Vec3::Y * 0.55 + right * 0.8 } else { *origin + Vec3::Y * 0.35 + right * 0.25 };
                let shrink = if own { 0.6 } else { 1.0 };
                let text = match st.era {
                    Some(era) if wname.to_lowercase().contains("launcher") => comic::era_word(era, comic::Sfx::Launcher, 0),
                    Some(era) => comic::era_shot_word(era, class, *suppressed, burst),
                    None => word_for_class(class, *suppressed, burst),
                };
                let slot = match prev {
                    Some(i) if burst && st.words.get(st.last_shot[i].2).is_some_and(|w| w.active && w.shooter == sid) => {
                        let ws = st.last_shot[i].2;
                        let w = &mut st.words[ws];
                        if w.text != text {
                            w.text = text;
                            w.dirty = true;
                        }
                        w.life = (w.age + 0.4).max(w.life);
                        ws
                    }
                    _ => {
                        // G6: every burst of the player's gets its word (counted until it is seen).
                        st.bursts += (own && !(st.g1 && burst)) as u32;
                        // Other shooters' words are smaller and paper-coloured so they never read
                        // as the player's hit feedback (yellow = own shot, red = own hit).
                        let (base, color) = if own {
                            (shrink * if *suppressed { 26.0 } else { 34.0 + 30.0 * props.loudness.min(1.4) }, if *suppressed { paper } else { yellow })
                        } else {
                            (if *suppressed { 20.0 } else { 22.0 + 14.0 * props.loudness.min(1.4) }, paper)
                        };
                        let g1 = letters::ShotWord::new(st, class, wname, *suppressed, props.loudness, sid);
                        st.say(Word { text: g1.text.unwrap_or(text), cue: Some(g1.cue), loud: g1.loud, src: Some(sid), dir, burst, auto: matches!(class, WClass::Smg | WClass::Rifle), pos: at, life: 0.6, base, color, shadow: ink, tilt: rng.range(-0.2, 0.2), shooter: sid, shot: own, ..default() })
                    }
                };
                match prev {
                    Some(i) => st.last_shot[i] = (sid, now, slot),
                    None => st.last_shot.push((sid, now, slot)),
                }
                if fallback {
                    let pellets = (props.pellets as usize).clamp(1, 4);
                    for k in 0..pellets {
                        let d = if k == 0 { dir } else { (dir + rand_dir(rng) * 0.05).normalize() };
                        let ray = co_core::Ray::new(*origin, d);
                        let end_t = solids.raycast(&ray, 150.0).map(|(_, h)| h.t_enter).unwrap_or(150.0);
                        if let Some(f) = st.fakes.iter_mut().find(|f| !f.active) {
                            *f = FakeTracer { active: true, origin: *origin, dir: d, end_t, speed: props.muzzle_velocity.min(320.0), t: 0.0 };
                        }
                    }
                }
            }
            GameEvent::Impact { pos, normal, material, energy_j, .. } => {
                if matches!(material, MaterialId::Flesh | MaterialId::Bone | MaterialId::Air) {
                    continue;
                }
                let kind = impact_kind(*material);
                let floor = solids.ground_height(pos.x, pos.z, pos.y + 0.1);
                spawn_impact(st, rng, *pos, *normal, kind, impact_count(kind, *energy_j), floor);
                let text = word_for_material(*material);
                let text = if text.is_empty() { text } else { st.sfx(comic::Sfx::Impact(kind), text, (pos.x * 7.3 + pos.z * 3.1) as i32 as u32) };
                // Misses: a dust/debris puff + a small paper material word (never the red hit word).
                // PROPS review: blast fragments spammed overlapping miss words -> one miss word per 2.5 m per 0.35 s, any text
                let crowded = st.words.iter().any(|w| w.active && w.age < 0.35 && w.pos.distance(*pos) < 2.5);
                if !text.is_empty() && pos.distance(cam_pos) < 70.0 && !crowded && !st.recent_word_near(text, *pos, 1.5, 0.25) {
                    st.miss_words += 1;
                    let (cue, text) = letters::impact_word(st, *material, text, (pos.x * 7.3 + pos.z * 3.1) as i32 as u32);
                    st.say(Word { text, cue: Some(cue), loud: letters::impact_loudness(cue, *energy_j), src: Some(u32::MAX), normal: Some(*normal), pos: *pos + *normal * 0.2, life: 0.6, base: 24.0, color: paper, shadow: ink, tilt: rng.range(-0.3, 0.3), shooter: u32::MAX, ..default() });
                }
            }
            GameEvent::Penetration { entry, exit, material, energy_left_j, .. } => {
                let kind = impact_kind(*material);
                let n = (*exit - *entry).normalize_or(Vec3::Y);
                let floor = solids.ground_height(exit.x, exit.z, exit.y + 0.1);
                spawn_impact(st, rng, *exit, n, kind, impact_count(kind, *energy_left_j) / 2 + 1, floor);
            }
            GameEvent::Ricochet { pos, new_dir, .. } => {
                spawn_impact(st, rng, *pos, *new_dir, ImpactKind::Sparks, 4, f32::NAN);
                let text = st.sfx(comic::Sfx::Ricochet, "PIOUU", (pos.x * 5.0) as i32 as u32);
                if !st.recent_word_near(text, *pos, 2.0, 0.3) {
                    st.say(Word { text, cue: Some(CueId::Ricochet), dir: *new_dir, pos: *pos + Vec3::Y * 0.2, life: 0.5, base: 24.0, color: paper, shadow: ink, tilt: 0.25, shooter: u32::MAX, ..default() });
                }
            }
            GameEvent::BodyHit { pos, dir, part, shooter, victim, .. } => {
                let d = dir.normalize_or(Vec3::NEG_Z);
                ink_star(st, *pos - d * 0.06, if part.is_headshot() { 0.34 } else { 0.26 }, 0.2, FxInk::Star);
                for _ in 0..5 {
                    let r = rand_dir(rng);
                    st.emit(Particle {
                        shape: FxShape::Star, ink: FxInk::Ink, pos: *pos, vel: -d * 1.2 + r * 2.4 + Vec3::Y, grav: 0.6, drag: 1.0,
                        life: rng.range(0.25, 0.4), size: rng.range(0.04, 0.07), grow: 0.3, roll: rng.range(0.0, 6.3), spin: 8.0, ..default()
                    });
                }
                // G6 hit vs miss: the player's confirmed hits letter a big RED word on the body
                // (a headshot gets the HUD's HEADSHOT! + strip instead); a hit on the player a
                // small red "UNH!" beside them (the HUD adds the edge vignette + direction tick).
                let whak = st.sfx(comic::Sfx::BodyHit, "WHAK!", st.hit_words);
                let unh = st.sfx(comic::Sfx::Hurt, "UNH!", st.hit_words);
                if Some(*shooter) == pid && !part.is_headshot() && !st.recent_word_near(whak, *pos, 1.0, 0.2) {
                    st.hit_words += 1;
                    st.say(Word { text: whak, cue: Some(CueId::BodyHit), pos: *pos + Vec3::Y * 0.3, life: 0.6, base: 36.0, color: red, shadow: ink, tilt: -0.2, shooter: u32::MAX, ..default() });
                } else if Some(*victim) == pid && !st.recent_word_near(unh, *pos, 2.0, 0.4) {
                    let side = Vec3::new(dir.z, 0.0, -dir.x).normalize_or(Vec3::X);
                    st.say(Word { text: unh, cue: Some(CueId::Hurt), src: pid.map(|p| p.0), pos: me + Vec3::Y * 1.9 + side * 0.6, life: 0.5, base: 24.0, color: red, shadow: ink, tilt: 0.15, shooter: u32::MAX, ..default() });
                }
            }
            GameEvent::Noise { pos, loudness, kind, source } => match kind {
                NoiseKind::Footstep if st.g1 => letters::ask_step(st, &solids, *pos, *loudness, source.0, ink, paper),
                NoiseKind::Footstep if step_word(*loudness, Some(*source) == pid, sneaking) => {
                    let i = st.last_step.iter().position(|(s, _)| *s == source.0);
                    if i.is_none_or(|i| now - st.last_step[i].1 > 0.5) && pos.distance(cam_pos) < 40.0 {
                        match i {
                            Some(i) => st.last_step[i].1 = now,
                            None => st.last_step.push((source.0, now)),
                        }
                        st.steps_words += 1;
                        let base = 16.0 + 10.0 * loudness.min(1.0);
                        let text = st.sfx(comic::Sfx::Footstep, "TAP TAP", st.steps_words as u32);
                        st.say(Word { text, pos: *pos + Vec3::Y * 0.15, life: 0.5, base, color: ink, shadow: paper, tilt: 0.1, shooter: u32::MAX, ..default() });
                    }
                }
                NoiseKind::Crack if Some(*source) != pid => {
                    // Near miss on the player: small word beside the player, never on the reticle.
                    let d = pos.distance(me + Vec3::Y * 1.4);
                    if let Some(text) = word_for_crack(d) {
                        if pl.is_some() && !st.recent_word_near(text, me, 3.0, 0.3) {
                            st.cracks += 1;
                            let side = Vec3::new(pos.x - me.x, 0.0, pos.z - me.z).normalize_or(Vec3::X);
                            st.say(Word { text, cue: Some(CueId::Near), dir: side, pos: me + Vec3::Y * 1.75 + side * 0.7, life: 0.45, base: 22.0, color: paper, shadow: ink, tilt: rng.range(-0.25, 0.25), shooter: u32::MAX, ..default() });
                        }
                    }
                }
                NoiseKind::Landing if *loudness > 0.4 => {
                    for _ in 0..3 {
                        let r = rand_dir(rng);
                        emit_outlined(st, Particle { shape: FxShape::Disc, ink: FxInk::Dust, pos: *pos, vel: Vec3::new(r.x, 0.2, r.z) * 1.5, drag: 3.0, life: 0.6, size: 0.1, grow: 2.5, ..default() }, 1.2);
                    }
                    let text = st.sfx(comic::Sfx::Landing, "THUMP", 0);
                    st.say(Word { text, cue: Some(CueId::Land), loud: *loudness, src: Some(source.0), pos: *pos + Vec3::Y * 0.2, life: 0.5, base: 26.0, color: ink, shadow: paper, tilt: -0.1, shooter: u32::MAX, ..default() });
                }
                NoiseKind::Explosion => {
                    ink_star(st, *pos + Vec3::Y * 0.5, 1.6 * loudness.clamp(0.6, 2.0), 0.25, FxInk::Flash);
                    for _ in 0..6 {
                        let d = rand_dir(rng);
                        smoke_puff(st, rng, *pos + Vec3::Y * 0.4, d * 2.0, 0.35, 1.6);
                    }
                    spawn_impact(st, rng, *pos, Vec3::Y, ImpactKind::Sparks, 10, f32::NAN);
                    let text = st.sfx(comic::Sfx::Explosion, "BOOOM", (pos.x * 3.0) as i32 as u32);
                    let text = letters::blast_word(st, text, (pos.x * 3.0) as i32 as u32);
                    st.say(Word { text, cue: Some(CueId::Blast), loud: *loudness, pos: *pos + Vec3::Y * 1.2, life: 1.2, base: 84.0, color: red, shadow: ink, tilt: rng.range(-0.15, 0.15), shooter: u32::MAX, ..default() });
                }
                NoiseKind::Door => {
                    let text = st.sfx(comic::Sfx::Door, "KLAK", 0);
                    st.say(Word { text, cue: Some(CueId::Door), loud: *loudness, src: Some(source.0), pos: *pos + Vec3::Y * 0.3, life: 0.5, base: 24.0, color: paper, shadow: ink, tilt: 0.0, shooter: u32::MAX, ..default() });
                }
                _ => {}
            },
            GameEvent::Destroyed { pos, material, .. } => {
                let kind = impact_kind(*material);
                let floor = solids.ground_height(pos.x, pos.z, pos.y + 0.1);
                spawn_impact(st, rng, *pos, Vec3::Y, kind, 8, floor);
                let text = st.sfx(comic::Sfx::Destroyed, "KRAKK!", (pos.x * 3.0) as i32 as u32);
                if !st.recent_word_near(text, *pos, 3.0, 0.4) {
                    let (cue, text) = letters::broken_word(st, *material, text, (pos.x * 3.0) as i32 as u32);
                    st.say(Word { text, cue: Some(cue), pos: *pos + Vec3::Y * 0.5, life: 0.7, base: 40.0, color: yellow, shadow: ink, tilt: -0.15, shooter: u32::MAX, ..default() });
                }
            }
            GameEvent::Flash { pos, intensity } => {
                st.emit(Particle { shape: FxShape::Star, ink: FxInk::Core, pos: *pos, life: 0.08, size: 0.6 * intensity.clamp(0.2, 3.0), ..default() });
            }
            _ => {}
        }
    }
    st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
}


type SlotQ<'w, 's> = Query<'w, 's, (&'static FxSlot, &'static mut Transform, &'static mut Visibility, &'static mut Mesh3d, &'static mut MeshMaterial3d<StandardMaterial>), Without<FxTracer>>;

fn fx_particles(
    time: Res<Time>,
    mut st: ResMut<FxState>,
    assets: Option<Res<FxAssets>>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    mut slots: SlotQ,
) {
    let t0 = Instant::now();
    let Some(assets) = assets else { return };
    let dt = time.delta_secs().min(0.05);
    let (cam_rot, cam_pos) = cam.single().map(|g| (g.compute_transform().rotation, g.translation())).unwrap_or((Quat::IDENTITY, Vec3::ZERO));
    let st = &mut *st;
    st.near_hidden = 0;
    st.near_capped = 0;
    for (slot, mut tf, mut vis, mut mesh, mut mat) in &mut slots {
        let Some(p) = st.particles.get_mut(slot.0) else { continue };
        if !p.active {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        }
        if !tick_life(p, dt) {
            p.active = false;
            *vis = Visibility::Hidden;
            continue;
        }
        p.vel += co_core::GRAVITY * p.grav * dt;
        p.vel /= 1.0 + p.drag * dt;
        p.pos += p.vel * dt;
        p.roll += p.spin * dt;
        if !p.floor.is_nan() && p.pos.y < p.floor + 0.01 && p.vel.y < 0.0 {
            p.pos.y = p.floor + 0.01;
            p.vel.y = -p.vel.y * p.bounce;
            p.vel.x *= 0.6;
            p.vel.z *= 0.6;
            p.spin *= 0.6;
            if p.shape == FxShape::Casing && st.g2 && p.hits < 3 {
                st.contacts.push(ground::Contact { pos: p.pos, floor: p.surface, k: p.hits, src: p.src });
                p.hits += 1;
            }
        }
        let t = p.age / p.life;
        let want_mesh = &assets.shapes[shape_index(p.shape)];
        if mesh.0.id() != want_mesh.id() {
            mesh.0 = want_mesh.clone();
        }
        let want_mat = &assets.inks[ink_index(p.ink)];
        if mat.0.id() != want_mat.id() {
            mat.0 = want_mat.clone();
        }
        // Near-camera rule: hidden inside 1 m, fades in to 2 m, angular size capped.
        let dist = p.pos.distance(cam_pos);
        let world = if p.shape == FxShape::Casing { p.size } else { p.size * (1.0 + (p.grow - 1.0) * t) * p.stretch.max(1.0) };
        let near = near_scale(dist, world, p.max_ang);
        if near <= 0.0 {
            st.near_hidden += 1;
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        }
        if near < 0.999 {
            st.near_capped += 1;
        }
        if p.shape == FxShape::Casing {
            tf.translation = p.pos;
            tf.rotation = Quat::from_euler(EulerRot::XYZ, p.roll, p.roll * 0.7, 1.2);
            // Slight comic exaggeration: casings read at 1.1x size.
            tf.scale = Vec3::splat(1.1 * envelope(t, 0.0, 0.8) * near);
        } else {
            let to_cam = (cam_pos - p.pos).normalize_or(Vec3::Y);
            let env = match p.shape {
                _ if p.cloud => envelope(t, 0.06, 0.7),
                FxShape::Star => envelope(t, 0.0, 0.45),
                _ => envelope(t, 0.08, 0.65),
            };
            let s = p.size * (1.0 + (p.grow - 1.0) * t) * env * near;
            tf.translation = p.pos + to_cam * p.lift;
            tf.rotation = cam_rot * Quat::from_rotation_z(p.roll);
            tf.scale = Vec3::new(s, s * p.stretch, s);
        }
        if *vis != Visibility::Visible {
            *vis = Visibility::Visible;
        }
    }
    st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
}

fn fx_tracers(
    time: Res<Time>,
    mut st: ResMut<FxState>,
    view: Res<ProjectileView>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    mut tracers: Query<(&FxTracer, &mut Transform, &mut Visibility), Without<FxSlot>>,
    mut segs: Local<Vec<(Vec3, Vec3, f32)>>,
    mut linger: Local<Vec<(u32, Vec3, Vec3, f32)>>,
) {
    let t0 = Instant::now();
    let dt = time.delta_secs().min(0.05);
    let cam_pos = cam.single().map(|g| g.translation()).unwrap_or(Vec3::ZERO);
    let st = &mut *st;
    segs.clear();
    // Ink lingers 0.15 s after a projectile leaves the view (fast rounds live 1-2 frames).
    for l in linger.iter_mut() {
        l.3 += dt;
    }
    for p in &view.list {
        let fade = if p.alive { 1.0 } else { 1.0 - p.age / 0.12 };
        if fade <= 0.0 {
            continue;
        }
        if let Some((a, b)) = streak(p.pos, p.prev, p.vel, cam_pos, 1.6) {
            segs.push((a, b, fade));
            match linger.iter_mut().find(|l| l.0 == p.id) {
                Some(l) => *l = (p.id, a, b, 0.0),
                None => linger.push((p.id, a, b, 0.0)),
            }
        }
    }
    linger.retain(|l| l.3 < LINGER_S);
    for l in linger.iter().filter(|l| l.3 > 0.0) {
        segs.push((l.1, l.2, 1.0 - l.3 / LINGER_S));
    }
    let fallback = st.clock - st.view_seen > 0.5;
    for f in st.fakes.iter_mut().filter(|f| f.active) {
        f.t += dt;
        let head_t = (f.t * f.speed).min(f.end_t);
        let linger = f.t * f.speed - f.end_t;
        if linger > f.speed * 0.12 || !fallback {
            f.active = false;
            continue;
        }
        let tail_t = (f.t * f.speed - 4.0).clamp(0.0, f.end_t);
        let fade = if linger > 0.0 { 1.0 - linger / (f.speed * 0.12) } else { 1.0 };
        if let Some((a, b)) = clip_near(f.origin + f.dir * tail_t, f.origin + f.dir * head_t, cam_pos, 1.6) {
            segs.push((a, b, fade));
        }
    }
    for (tr, mut tf, mut vis) in &mut tracers {
        match segs.get(tr.0) {
            Some(&(a, b, fade)) => {
                let mid = (a + b) * 0.5;
                let len = a.distance(b).max(0.01);
                // Constant-ish screen width: thicker with distance.
                let w = (0.012 + mid.distance(cam_pos) * 0.0022) * fade.clamp(0.1, 1.0);
                tf.translation = mid;
                tf.rotation = Quat::from_rotation_arc(Vec3::Z, (b - a) / len);
                tf.scale = Vec3::new(w, w, len);
                if *vis != Visibility::Visible {
                    *vis = Visibility::Visible;
                }
            }
            None => {
                if *vis != Visibility::Hidden {
                    *vis = Visibility::Hidden;
                }
            }
        }
    }
    st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
}

type WordQ<'w, 's> = Query<
    'w,
    's,
    (&'static FxWordSlot, &'static mut Node, &'static mut Text, &'static mut TextFont, &'static mut TextColor, &'static mut TextShadow, &'static mut Visibility, &'static mut Transform),
    (Without<FxSlot>, Without<FxTracer>),
>;

fn fx_words(
    time: Res<Time>,
    mut st: ResMut<FxState>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut words: WordQ,
    mut tel: ResMut<Telemetry>,
    virt: Res<Time<Virtual>>,
    settings: Res<SettingsView>,
    camfx: Res<CameraFx>,
    palette: Res<Palette>,
    proj: Query<&Projection, With<MainCamera>>,
    mut mind: ResMut<letters::LetterMind>,
    mut frame: ResMut<LetterFrame>,
    level: Res<LevelInfo>,
    env: Res<Environment>,
) {
    let t0 = Instant::now();
    let dt = time.delta_secs().min(0.05);
    // Pause menu (CAMPAIGN stops Time<Virtual>): words would freeze on screen, hide them.
    // Also hidden when the player turned onomatopoeia off, and during cinematic shots.
    let muted = !settings.onomatopoeia || camfx.cinematic > 0.5;
    let paused = virt.is_paused() || muted;
    let cam = cam.single().ok();
    let scr = cam.and_then(|(c, _)| c.logical_viewport_size()).unwrap_or(Vec2::new(1600.0, 900.0));
    let ry = tel.counters.get("camera_reticle_y").copied().unwrap_or(0.5).clamp(0.2, 0.8) as f32;
    let st = &mut *st;
    st.words_muted = muted;
    st.words_pushed = 0;
    st.words_in_centre = 0;
    let mut shown = 0;
    if st.g1 {
        let still = camfx.cinematic > 0.5 || virt.is_paused();
        let tan = match proj.single() {
            Ok(Projection::Perspective(p)) => (p.fov * 0.5).tan(),
            _ => 0.4877,
        };
        let eye = cam.map_or(Vec3::ZERO, |c| c.1.translation());
        let (danger, area, fit) = letters::age_words(st, &mind, time.delta_secs(), still, tan, eye, scr);
        let on_page = if st.pass { cam } else { None };
        let mut out = letters::ui_words(st, fit, still || st.pass, muted, cam, scr, ry, &mut words, &palette);
        if let (Some((c, g)), false) = (on_page, still) {
            let rd = page::Reader { cam: c, at: g, tan, scr, ry, night: level.is_night };
            out = page::page_words(st, &rd, fit, muted, env.wind_at(eye), &palette, &mut frame);
        }
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
        letters::publish(st, &mut mind, (danger + area * fit * fit) * 100.0, out, &mut tel);
        tel.set("letter_marks", frame.marks.len() as f64);
        tel.set("letter_pass_on", st.pass as u8 as f64);
        publish_fx(st, &mut tel, st.words.iter().filter(|w| w.active).count());
        return;
    }
    for (slot, mut node, mut text, mut font, mut color, mut shadow, mut vis, mut tf) in &mut words {
        let Some(w) = st.words.get_mut(slot.0) else { continue };
        if w.active {
            w.age += dt;
            if w.age >= w.life {
                w.active = false;
            }
        }
        let screen = match (w.active && !paused, cam) {
            (true, Some((c, g))) => {
                let p = w.pos + Vec3::Y * 0.35 * w.age;
                let in_front = (p - g.translation()).dot(g.forward().as_vec3()) > 0.3;
                if in_front { c.world_to_viewport(g, p).ok().map(|s| (s, p.distance(g.translation()))) } else { None }
            }
            _ => None,
        };
        let Some((s, dist)) = screen else {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        };
        shown += 1;
        if w.shot && !w.seen {
            w.seen = true;
            st.bursts_worded += 1;
        }
        if w.dirty {
            w.dirty = false;
            text.0.clear();
            text.0.push_str(w.text);
            font.font_size = word_size(w.base, dist);
            shadow.offset = Vec2::splat((font.font_size * 0.08).max(2.0));
        }
        let a = envelope(w.age / w.life, 0.0, 0.65);
        color.0 = w.color.with_alpha(a);
        shadow.color = w.shadow.with_alpha(a);
        // Layout rule: the central 20 % (reticle area) stays free of words.
        let pop = pop_scale(w.age);
        let half = word_half(w.text.len(), font.font_size, pop.max(1.0));
        // The keep-out zone follows CAMERA2's reticle row (`camera_reticle_y`): work in a
        // frame where the reticle is at the centre, then shift back.
        let shift = Vec2::Y * scr.y * (0.5 - ry);
        let (sc, moved) = keep_out_of_centre(s + shift, half, scr);
        if moved {
            st.words_pushed += 1;
        }
        if in_centre(sc, half, scr) {
            st.words_in_centre += 1;
        }
        let s = sc - shift;
        node.left = Val::Px(s.x - 250.0);
        node.top = Val::Px(s.y - font.font_size * 0.6);
        tf.scale = Vec3::splat(pop);
        tf.rotation = Quat::from_rotation_z(w.tilt);
        if *vis != Visibility::Visible {
            *vis = Visibility::Visible;
        }
    }
    st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    publish_fx(st, &mut tel, shown);
}

fn publish_fx(st: &FxState, tel: &mut Telemetry, shown: usize) {
    tel.set("fx_cpu_ms", st.cpu_ms as f64);
    tel.set("fx_particles_active", st.active_particles() as f64);
    tel.set("fx_words_active", shown as f64);
    tel.set("fx_tracers_fake", st.fakes.iter().filter(|f| f.active).count() as f64);
    tel.set("fx_spawned_total", st.spawned_total as f64);
    tel.set("fx_near_hidden", st.near_hidden as f64);
    tel.set("fx_near_capped", st.near_capped as f64);
    tel.set("fx_words_pushed", st.words_pushed as f64);
    tel.set("fx_words_in_centre", st.words_in_centre as f64);
    tel.set("fx_words_recycled", st.words_recycled as f64);
    tel.set("fx_smoke_clouds", st.smoke_clouds as f64);
    tel.set("fx_smoke_puffs", st.particles.iter().filter(|p| p.active && p.cloud).count() as f64);
    tel.set("fx_muzzle_grip", st.muzzle_grip as f64);
    tel.set("fx_muzzle_stars", st.muzzle_stars as f64);
    tel.set("fx_shot_puffs", st.shot_puffs as f64);
    tel.set("fx_smoke_events", st.smoke_events as f64);
    tel.set("fx_words_muted", st.words_muted as u8 as f64);
    tel.set("fx_us", st.cpu_ms as f64 * 1000.0);
    tel.set("fx_crack_words", st.cracks as f64);
    tel.set("fx_step_words", st.steps_words as f64);
    tel.set("fx_bursts", st.bursts as f64);
    tel.set("fx_bursts_worded", st.bursts_worded as f64);
    tel.set("fx_hit_words", st.hit_words as f64);
    tel.set("fx_miss_words", st.miss_words as f64);
    tel.set("fx_revolver_brass", st.revolver_brass as f64);
    tel.set("fx_era_lib_words", st.era_words as f64);
}

/// Stroke width (px) of a word's ink outline at font size `fs`.
pub fn outline_px(fs: f32) -> f32 {
    (fs * 0.06).clamp(1.5, 4.0)
}

type WordInkQ<'w, 's> = Query<
    'w,
    's,
    (&'static FxWordInk, &'static mut Node, &'static mut Text, &'static mut TextFont, &'static mut TextColor, &'static mut Visibility, &'static mut Transform),
    (Without<FxWordSlot>, Without<FxSlot>, Without<FxTracer>),
>;

/// Mirror every visible word into its 6 ink copies (outline in the word's contour colour).
fn fx_word_ink(
    st: Res<FxState>,
    main: Query<(&FxWordSlot, &Node, &Text, &TextFont, &TextColor, &Visibility, &Transform), Without<FxWordInk>>,
    mut ink: WordInkQ,
) {
    let mut by: Vec<Option<(&Node, &Text, &TextFont, &TextColor, &Visibility, &Transform)>> = vec![None; MAX_WORDS];
    for (slot, n, t, f, c, v, tf) in &main {
        if slot.0 < by.len() {
            by[slot.0] = Some((n, t, f, c, v, tf));
        }
    }
    for (wi, mut node, mut text, mut font, mut color, mut vis, mut tf) in &mut ink {
        let Some(Some((n, t, f, c, v, mtf))) = by.get(wi.0).copied() else { continue };
        if *v == Visibility::Hidden {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        }
        if text.0 != t.0 {
            text.0.clone_from(&t.0);
        }
        if font.font_size != f.font_size {
            font.font_size = f.font_size;
        }
        let (thick, contour) = st.words.get(wi.0).map_or((1.0, Color::BLACK), |w| if st.g1 { letters::contour(w) } else { (1.0, w.shadow) });
        let o = wi.1 * outline_px(f.font_size) * thick;
        let (Val::Px(l), Val::Px(tp)) = (n.left, n.top) else { continue };
        node.left = Val::Px(l + o.x);
        node.top = Val::Px(tp + o.y);
        if node.width != n.width {
            node.width = n.width;
        }
        let want = contour.with_alpha(c.0.alpha());
        if color.0 != want {
            color.0 = want;
        }
        *tf = *mtf;
        if *vis != Visibility::Visible {
            *vis = Visibility::Visible;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_follow_the_weapon_class() {
        // G6 (J13): a .357 goes BLAM!, a 5.56 rifle never FUMP, SMG bursts BRRRT, .22 PFFT.
        let cases = [
            (".357 six-shot revolver", Caliber::Magnum357, false, false, "BLAM!"),
            ("5.56 assault rifle", Caliber::Nato556, false, false, "KRAK!"),
            ("5.56 assault rifle", Caliber::Nato556, false, true, "TAC-TAC-TAC!"),
            ("9mm compact SMG", Caliber::Para9, false, true, "BRRRT!"),
            ("9mm compact SMG", Caliber::Para9, false, false, "TAK!"),
            ("9mm service pistol", Caliber::Para9, false, false, "PAN!"),
            ("Silenced .22 spy pistol", Caliber::Lr22, true, false, "PFFT"),
            ("12ga pump shotgun", Caliber::Gauge12, false, false, "BOOM!"),
            ("7.62 bolt sniper rifle", Caliber::Nato762, false, false, "KA-BLAM!"),
            ("Pistol-grip crossbow", Caliber::Bolt, false, false, "THWIP"),
        ];
        for (name, cal, sup, burst, want) in cases {
            assert_eq!(word_for_class(weapon_class(name, cal), sup, burst), want, "{name}");
        }
        for name in [".357 six-shot revolver", "5.56 assault rifle", "9mm compact SMG", "7.62x39 assault rifle", ".45 service pistol"] {
            for burst in [false, true] {
                assert_ne!(word_for_class(weapon_class(name, Caliber::Nato556), false, burst), "FUMP");
            }
        }
        // Revolvers (and crossbows) throw no brass; everything else does.
        assert!(!ejects_brass(weapon_class(".357 snub revolver", Caliber::Magnum357)));
        assert!(!ejects_brass(weapon_class("", Caliber::Magnum357)));
        assert!(ejects_brass(weapon_class("9mm service pistol", Caliber::Para9)));
        assert!(ejects_brass(weapon_class("5.56 assault rifle", Caliber::Nato556)));
    }

    #[test]
    fn unseen_player_shot_words_are_not_recycled() {
        let mut st = FxState { words: vec![Word::default(); MAX_WORDS], ..default() };
        let mine = st.say(Word { text: "KRAK!", life: 5.0, shot: true, ..default() });
        st.words[mine].age = 4.0;
        for _ in 0..40 {
            st.say(Word { text: "TCHAK", life: 5.0, ..default() });
        }
        assert!(st.words[mine].active && st.words[mine].text == "KRAK!", "the oldest word is the player's unseen shot word: kept");
        assert!(outline_px(12.0) >= 1.5 && outline_px(80.0) <= 4.0);
    }

    #[test]
    fn shot_words_by_caliber() {
        assert_eq!(word_for_shot(Caliber::Para9, false, false), "PAN!");
        assert_eq!(word_for_shot(Caliber::Nato762, false, false), "BLAM!");
        assert_eq!(word_for_shot(Caliber::Nato762, false, true), "BRRRAP!");
        assert_eq!(word_for_shot(Caliber::Para9, true, true), "PFFT");
        assert_eq!(word_for_shot(Caliber::Lr22, false, false), "PFFT");
        assert_eq!(word_for_shot(Caliber::Lapua338, false, false), "KA-BLAM!");
    }

    #[test]
    fn impact_words_by_material() {
        assert_eq!(word_for_material(MaterialId::Wood), "TOK");
        assert_eq!(word_for_material(MaterialId::SheetMetal), "KLANG");
        assert_eq!(word_for_material(MaterialId::Glass), "KRSSH");
        assert_eq!(word_for_material(MaterialId::Concrete), "TCHAK");
        assert_ne!(word_for_material(MaterialId::Dirt), "FUMP", "FUMP is the smoke word");
        assert_eq!(impact_kind(MaterialId::Water), ImpactKind::Splash);
        assert_eq!(impact_kind(MaterialId::Brick), ImpactKind::Dust);
    }

    #[test]
    fn impact_count_scales_and_caps() {
        let pellet = impact_count(ImpactKind::Sparks, 280.0);
        let rifle = impact_count(ImpactKind::Sparks, 3300.0);
        assert!(pellet < rifle, "{pellet} {rifle}");
        assert!(impact_count(ImpactKind::Dust, 1e9) <= 12);
        assert!(impact_count(ImpactKind::Dust, 0.0) >= 2);
    }

    #[test]
    fn envelope_shape() {
        assert_eq!(envelope(0.0, 0.1, 0.6), 0.0);
        assert!((envelope(0.3, 0.1, 0.6) - 1.0).abs() < 1e-6);
        assert!((envelope(0.8, 0.1, 0.6) - 0.5).abs() < 1e-5);
        assert_eq!(envelope(1.0, 0.1, 0.6), 0.0);
        assert!((pop_scale(0.08) - 1.25).abs() < 1e-5 && pop_scale(1.0) == 1.0);
    }

    #[test]
    fn words_shrink_with_distance() {
        assert!(word_size(40.0, 5.0) > word_size(40.0, 30.0));
        assert_eq!(word_size(40.0, 5.0), 40.0);
        assert!(word_size(40.0, 500.0) >= 12.0);
    }

    #[test]
    fn streak_keeps_out_of_camera() {
        let cam = Vec3::ZERO;
        // Bullet just left the muzzle next to the camera: tail pushed out to 1.6 m.
        let (tail, head) = streak(Vec3::new(0.0, 0.0, -3.0), Vec3::new(0.0, 0.0, -0.5), Vec3::new(0.0, 0.0, -800.0), cam, 1.6).unwrap();
        assert!((tail.length() - 1.6).abs() < 1e-3, "{tail}");
        assert_eq!(head, Vec3::new(0.0, 0.0, -3.0));
        // Tail far behind the camera (long streak): still clipped to the near sphere.
        let (tail, _) = streak(Vec3::new(0.0, 0.0, -3.0), Vec3::new(0.0, 0.0, -2.9), Vec3::new(0.0, 0.0, -900.0), cam, 1.6).unwrap();
        assert!((tail.z + 1.6).abs() < 1e-3, "{tail}");
        // Fully inside the near sphere: nothing drawn.
        assert!(streak(Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.0, 0.0, -0.9), Vec3::new(0.0, 0.0, -100.0), cam, 1.6).is_none());
        // Far away: streak length = clamp(speed*0.015) = 12 m for 800 m/s.
        let (t, h) = streak(Vec3::new(0.0, 0.0, -50.0), Vec3::new(0.0, 0.0, -49.0), Vec3::new(0.0, 0.0, -800.0), cam, 1.6).unwrap();
        assert!((t.distance(h) - 12.0).abs() < 1e-3, "{}", t.distance(h));
    }

    #[test]
    fn pool_recycles_without_growing() {
        let mut st = FxState { particles: vec![Particle::default(); 8], words: vec![Word::default(); 2], ..default() };
        for _ in 0..20 {
            st.emit(Particle { life: 1.0, ..default() });
        }
        assert_eq!(st.particles.len(), 8);
        assert_eq!(st.active_particles(), 8);
        let a = st.say(Word { text: "TOK", life: 1.0, ..default() });
        let b = st.say(Word { text: "PAF", life: 1.0, ..default() });
        assert_ne!(a, b);
        assert!(st.recent_word_near("TOK", Vec3::ZERO, 1.0, 0.5));
        assert!(!st.recent_word_near("KLANG", Vec3::ZERO, 1.0, 0.5));
    }

    #[test]
    fn particles_near_camera_are_culled_and_capped() {
        // Inside 1 m: hidden. 1.5 m: half-faded. Far: full size.
        assert_eq!(near_scale(0.5, 0.1, MAX_ANGULAR), 0.0);
        assert_eq!(near_scale(0.99, 0.1, MAX_ANGULAR), 0.0);
        assert!((near_scale(1.5, 0.01, MAX_ANGULAR) - 0.5).abs() < 1e-5);
        assert_eq!(near_scale(30.0, 0.3, MAX_ANGULAR), 1.0);
        // A grown 0.29 m smoke puff at 1.8 m is capped to 0.12 rad of view.
        let k = near_scale(1.8, 0.29, MAX_ANGULAR);
        assert!(0.29 * k / 1.8 <= MAX_ANGULAR + 1e-5, "{k}");
        // Every particle, any distance: screen size never exceeds the cap.
        for i in 0..200 {
            let d = 0.2 + i as f32 * 0.1;
            for size in [0.02, 0.1, 0.3, 0.9] {
                assert!(size * near_scale(d, size, MAX_ANGULAR) / d <= MAX_ANGULAR + 1e-5);
            }
        }
        // Smoke-grenade puffs are not capped (they must occlude) but still near-culled.
        assert_eq!(near_scale(6.0, 2.4, 100.0), 1.0);
        assert_eq!(near_scale(0.8, 2.4, 100.0), 0.0);
    }

    #[test]
    fn casings_never_fly_into_the_lens() {
        // Camera over the right shoulder, 2.4 m behind the muzzle.
        let cam = Vec3::new(0.6, 1.8, 2.4);
        let muzzle = Vec3::new(0.25, 1.42, -0.55);
        for (side, up, fwd) in [(1.6, 1.2, 0.1), (2.6, 2.0, 0.4), (2.0, 1.5, 0.0)] {
            let (port, vel) = casing_launch(muzzle, Vec3::NEG_Z, cam, side, up, fwd);
            assert!(vel.dot((cam - port).normalize()) <= -0.29, "{vel}");
            assert!(port.z < muzzle.z + 0.3 && port.distance(cam) > 2.0, "{port}");
            assert!(vel.x > 0.0 && vel.y > 0.0, "ejects right/up {vel}");
        }
    }

    #[test]
    fn no_word_inside_the_central_zone() {
        let scr = Vec2::new(1600.0, 900.0);
        let mut moved = 0;
        for gx in 0..33 {
            for gy in 0..19 {
                let p = Vec2::new(gx as f32 * 50.0, gy as f32 * 50.0);
                for (chars, font) in [(3, 30.0), (7, 34.0), (6, 84.0), (7, 20.0)] {
                    let half = word_half(chars, font, 1.25);
                    let (q, m) = keep_out_of_centre(p, half, scr);
                    assert!(!in_centre(q, half, scr), "{p} -> {q}");
                    moved += m as u32;
                    if !m {
                        assert_eq!(p, q);
                    }
                }
            }
        }
        assert!(moved > 0);
        // A word dead on the reticle goes up, not down onto the player.
        let (q, _) = keep_out_of_centre(scr * 0.5, word_half(3, 30.0, 1.0), scr);
        assert!(q.y < 450.0 - 90.0 && q.x == 800.0, "{q}");
    }

    #[test]
    fn simultaneous_words_are_capped() {
        let mut st = FxState { words: vec![Word::default(); MAX_WORDS], ..default() };
        for k in 0..40 {
            st.say(Word { text: "PAF", life: 5.0, ..default() });
            for w in st.words.iter_mut().filter(|w| w.active) {
                w.age += 0.01 * (k + 1) as f32;
            }
        }
        assert_eq!(st.words.iter().filter(|w| w.active).count(), WORD_CAP);
        assert!(st.words_recycled >= 34);
    }

    #[test]
    fn footsteps_cracks_and_smoke() {
        assert!(step_word(0.30, false, false), "a running bot is heard");
        assert!(!step_word(0.15, false, false), "walking is too soft for a word");
        assert!(!step_word(0.9, true, true), "never the player's own sneaking");
        assert!(step_word(0.42, true, false), "the player's own sprint");
        assert_eq!(word_for_crack(0.8), Some("ZIP!"));
        assert_eq!(word_for_crack(2.5), Some("TSING!"));
        assert_eq!(word_for_crack(9.0), None);
        let mut st = FxState { particles: vec![Particle::default(); 64], ..default() };
        let mut rng = Rng::new(3);
        smoke_cloud(&mut st, &mut rng, Vec3::new(0.0, 0.0, -10.0), 0.0);
        let puffs: Vec<_> = st.particles.iter().filter(|p| p.active && p.cloud).collect();
        assert_eq!(puffs.len(), SMOKE_PUFFS);
        assert!(puffs.iter().all(|p| p.life >= 6.5 && p.size >= 1.5 && p.pos.y >= 0.4));
        // A mound: the centre puffs are bigger and higher than the rim ones.
        let (c, o) = (puffs[0], puffs[SMOKE_PUFFS - 1]);
        assert!(c.size > o.size && c.pos.y > o.pos.y, "{} {}", c.pos, o.pos);
        // Sustained fire cannot steal the cloud from the pool.
        for _ in 0..500 {
            st.emit(Particle { life: 1.0, ..default() });
        }
        assert_eq!(st.particles.iter().filter(|p| p.active && p.cloud).count(), SMOKE_PUFFS);
    }

    #[test]
    fn star_mesh_is_closed_fan() {
        let m = star_mesh(8, 0.4);
        assert_eq!(m.count_vertices(), 17);
        assert_eq!(m.indices().unwrap().len(), 16 * 3);
    }

    #[test]
    fn muzzle_star_lives_two_frames_at_any_frame_rate() {
        for dt in [1.0 / 240.0, 1.0 / 60.0, 0.2] {
            let mut st = FxState { particles: vec![Particle::default(); 32], ..default() };
            muzzle_star(&mut st, Vec3::ZERO, Vec3::NEG_Z, Quat::IDENTITY, 0.3, FxInk::Flash);
            assert_eq!(st.active_particles(), 5, "outlined star + outlined petal + core");
            let mut drawn = 0;
            for _ in 0..10 {
                let mut any = false;
                for p in st.particles.iter_mut().filter(|p| p.active) {
                    if tick_life(p, dt) { any = true; } else { p.active = false; }
                }
                drawn += any as u32;
            }
            assert_eq!(drawn, MUZZLE_FRAMES as u32, "dt {dt}");
        }
        // The petal lies along the bore as projected on screen.
        let r = roll_along(Vec3::X, Quat::IDENTITY);
        assert!((r + std::f32::consts::FRAC_PI_2).abs() < 1e-5, "{r}");
        assert!(roll_along(Vec3::Y, Quat::IDENTITY).abs() < 1e-6);
    }

    #[test]
    fn impacts_are_drawn_by_material() {
        let inks = |m: MaterialId| {
            let mut st = FxState { particles: vec![Particle::default(); 128], ..default() };
            let mut rng = Rng::new(7);
            let k = impact_kind(m);
            spawn_impact(&mut st, &mut rng, Vec3::ZERO, Vec3::Y, k, impact_count(k, 3000.0), 0.0);
            st.particles.iter().filter(|p| p.active).map(|p| p.ink).collect::<Vec<_>>()
        };
        let wood = inks(MaterialId::Wood);
        let steel = inks(MaterialId::Steel);
        let stone = inks(MaterialId::Concrete);
        let glass = inks(MaterialId::Glass);
        assert!(wood.contains(&FxInk::Wood) && !wood.contains(&FxInk::Spark), "splinters");
        assert!(steel.contains(&FxInk::Spark) && !steel.contains(&FxInk::Wood), "sparks");
        assert!(stone.contains(&FxInk::Dust) && stone.contains(&FxInk::Chip), "dust + chips");
        assert!(glass.contains(&FxInk::Glass), "shards");
        // Every material's debris is inked (an Ink-coloured contour copy is emitted).
        for v in [&wood, &steel, &stone, &glass] {
            assert!(v.contains(&FxInk::Ink));
        }
    }

    #[test]
    fn smoke_cloud_covers_the_deployed_radius() {
        let mut st = FxState { particles: vec![Particle::default(); 64], ..default() };
        let mut rng = Rng::new(3);
        smoke_cloud_sized(&mut st, &mut rng, Vec3::new(5.0, 0.0, 5.0), 0.0, 3.0, 8.0);
        let puffs: Vec<_> = st.particles.iter().filter(|p| p.active && p.cloud).collect();
        assert_eq!(puffs.len(), SMOKE_PUFFS);
        let reach = puffs.iter().map(|p| Vec2::new(p.pos.x - 5.0, p.pos.z - 5.0).length() + p.size * 0.5).fold(0.0f32, f32::max);
        let top = puffs.iter().map(|p| p.pos.y + p.size * 0.5).fold(0.0f32, f32::max);
        assert!(reach >= 2.6 && top >= 3.0, "reach {reach} top {top}");
        assert!(puffs.iter().all(|p| p.life <= 8.0 * 1.05 + 1e-3));
    }
}
