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
use co_core::{Caliber, GameEvent, MaterialId, Rng};
use std::time::Instant;

pub struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(FxRng(Rng::new(7)))
            .init_resource::<FxState>()
            .add_systems(Startup, setup_fx)
            .add_systems(Update, (fx_events, fx_particles, fx_tracers, fx_words).chain().in_set(CoSet::Hud));
    }
}

pub const MAX_PARTICLES: usize = 384;
pub const MAX_TRACERS: usize = 64;
pub const MAX_WORDS: usize = 24;
/// Seconds a tracer streak stays inked after its projectile is gone.
pub const LINGER_S: f32 = 0.15;

#[derive(Resource)]
pub struct FxRng(pub Rng);

// ---------------------------------------------------------------- pure rules

/// Onomatopoeia for a gunshot. `burst` = this shooter fired < 0.35 s ago.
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
        Concrete | ReinforcedConcrete | Brick | Plaster | Drywall => "PAF",
        Water => "PLOUF",
        Sand | Dirt => "FUMP",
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
}

const INKS: [FxInk; 12] =
    [FxInk::Ink, FxInk::Flash, FxInk::Core, FxInk::Spark, FxInk::Wood, FxInk::Dust, FxInk::Chip, FxInk::Glass, FxInk::Water, FxInk::Smoke, FxInk::Brass, FxInk::Star];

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
}

impl FxState {
    /// Take a free particle slot (round-robin, steals the oldest when full).
    pub fn emit(&mut self, p: Particle) {
        if self.particles.is_empty() {
            return;
        }
        let n = self.particles.len();
        let mut slot = self.p_cursor % n;
        for k in 0..n {
            let i = (self.p_cursor + k) % n;
            if !self.particles[i].active {
                slot = i;
                break;
            }
        }
        self.particles[slot] = Particle { active: true, age: 0.0, ..p };
        self.p_cursor = (slot + 1) % n;
        self.spawned_total += 1;
    }

    pub fn active_particles(&self) -> usize {
        self.particles.iter().filter(|p| p.active).count()
    }

    /// Place a word; returns its slot.
    pub fn say(&mut self, w: Word) -> usize {
        let n = self.words.len().max(1);
        let mut slot = self.w_cursor % n;
        for k in 0..n {
            let i = (self.w_cursor + k) % n;
            if self.words.get(i).is_some_and(|w| !w.active) {
                slot = i;
                break;
            }
        }
        if let Some(s) = self.words.get_mut(slot) {
            *s = Word { active: true, age: 0.0, dirty: true, ..w };
        }
        self.w_cursor = (slot + 1) % n;
        slot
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
) {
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
    let font = asset_server.load("fonts/Bangers-Regular.ttf");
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
    st.particles = vec![Particle::default(); MAX_PARTICLES];
    st.fakes = vec![FakeTracer::default(); MAX_TRACERS];
    st.words = vec![Word::default(); MAX_WORDS];
    commands.insert_resource(FxAssets { shapes, inks, streak_mesh, font });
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
        match kind {
            ImpactKind::Dust | ImpactKind::Splash | ImpactKind::Shards | ImpactKind::Soft => emit_outlined(st, p, 1.25),
            _ => st.emit(p),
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

fn ink_star(st: &mut FxState, pos: Vec3, size: f32, life: f32, fill: FxInk) {
    // Ink outline star + fill star + white-hot core.
    let p = Particle { shape: FxShape::Star, ink: fill, pos, life, size, roll: (pos.x * 13.1 + pos.z * 7.7).sin() * 3.0, ..default() };
    emit_outlined(st, p, 1.35);
    st.emit(Particle { ink: FxInk::Core, size: size * 0.42, lift: 0.04, ..p });
}

#[allow(clippy::too_many_arguments)]
fn fx_events(
    time: Res<Time>,
    mut ev: EventReader<SimEvent>,
    mut st: ResMut<FxState>,
    mut rng: ResMut<FxRng>,
    solids: Res<WorldSolids>,
    view: Res<ProjectileView>,
    palette: Res<Palette>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
) {
    let t0 = Instant::now();
    let st = &mut *st;
    let rng = &mut rng.0;
    st.cpu_ms = 0.0;
    st.clock += time.delta_secs();
    let now = st.clock;
    if !view.list.is_empty() {
        st.view_seen = now;
    }
    let fallback = now - st.view_seen > 0.5;
    let cam_pos = cam.single().map(|g| g.translation()).unwrap_or(Vec3::ZERO);
    let ink = palette.ink;
    let paper = palette.paper;
    let yellow = palette.accents[1];
    let red = palette.accents[0];
    for e in ev.read() {
        match &e.0 {
            GameEvent::ShotFired { shooter, origin, dir, caliber, suppressed } => {
                let props = caliber.props();
                let dir = dir.normalize_or(Vec3::NEG_Z);
                let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
                let muzzle = *origin + dir * 0.12;
                if *suppressed {
                    ink_star(st, muzzle, 0.09, 0.05, FxInk::Smoke);
                    smoke_puff(st, rng, muzzle, dir * 0.8, 0.06, 0.6);
                } else {
                    ink_star(st, muzzle, 0.2 + props.loudness * 0.22, 0.07, FxInk::Flash);
                    smoke_puff(st, rng, muzzle, dir * 1.2, 0.09, 0.9);
                }
                if *caliber != Caliber::Bolt {
                    let back = *origin - dir * 0.35;
                    let floor = solids.ground_height(back.x, back.z, back.y);
                    st.emit(Particle {
                        shape: FxShape::Casing, ink: FxInk::Brass, pos: back,
                        vel: right * rng.range(1.6, 2.6) + Vec3::Y * rng.range(1.4, 2.2) - dir * 0.3, grav: 1.0, drag: 0.2,
                        life: 1.6, size: 1.0, roll: rng.range(0.0, 6.3), spin: rng.range(14.0, 22.0), floor, bounce: 0.35, ..default()
                    });
                }
                // Word: one per burst; an automatic burst becomes BRRRAP!
                let sid = shooter.0;
                let prev = st.last_shot.iter().position(|(s, _, _)| *s == sid);
                let burst = prev.is_some_and(|i| now - st.last_shot[i].1 < 0.35);
                // The player's own shots: lift the word off the reticle and shrink it.
                let own = origin.distance(cam_pos) < 4.0;
                let at = if own { *origin + Vec3::Y * 0.55 + right * 0.8 } else { *origin + Vec3::Y * 0.35 + right * 0.25 };
                let shrink = if own { 0.6 } else { 1.0 };
                let text = word_for_shot(*caliber, *suppressed, burst);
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
                    _ => st.say(Word {
                        text, pos: at, life: 0.55, base: shrink * if *suppressed { 26.0 } else { 34.0 + 30.0 * props.loudness.min(1.4) },
                        color: if *suppressed { paper } else { yellow }, shadow: ink, tilt: rng.range(-0.2, 0.2), shooter: sid, ..default()
                    }),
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
                if !text.is_empty() && pos.distance(cam_pos) < 70.0 && !st.recent_word_near(text, *pos, 1.5, 0.25) {
                    st.say(Word { text, pos: *pos + *normal * 0.2, life: 0.6, base: 30.0, color: paper, shadow: ink, tilt: rng.range(-0.3, 0.3), shooter: u32::MAX, ..default() });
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
                if !st.recent_word_near("PIOUU", *pos, 2.0, 0.3) {
                    st.say(Word { text: "PIOUU", pos: *pos + Vec3::Y * 0.2, life: 0.5, base: 24.0, color: paper, shadow: ink, tilt: 0.25, shooter: u32::MAX, ..default() });
                }
            }
            GameEvent::BodyHit { pos, dir, part, .. } => {
                let d = dir.normalize_or(Vec3::NEG_Z);
                ink_star(st, *pos - d * 0.06, if part.is_headshot() { 0.34 } else { 0.26 }, 0.2, FxInk::Star);
                for _ in 0..5 {
                    let r = rand_dir(rng);
                    st.emit(Particle {
                        shape: FxShape::Star, ink: FxInk::Ink, pos: *pos, vel: -d * 1.2 + r * 2.4 + Vec3::Y, grav: 0.6, drag: 1.0,
                        life: rng.range(0.25, 0.4), size: rng.range(0.04, 0.07), grow: 0.3, roll: rng.range(0.0, 6.3), spin: 8.0, ..default()
                    });
                }
                if !part.is_headshot() && !st.recent_word_near("WHAK!", *pos, 1.0, 0.2) {
                    st.say(Word { text: "WHAK!", pos: *pos + Vec3::Y * 0.3, life: 0.5, base: 28.0, color: paper, shadow: ink, tilt: -0.2, shooter: u32::MAX, ..default() });
                }
            }
            GameEvent::Noise { pos, loudness, kind, source } => match kind {
                NoiseKind::Footstep if *loudness > 0.45 => {
                    let i = st.last_step.iter().position(|(s, _)| *s == source.0);
                    if i.is_none_or(|i| now - st.last_step[i].1 > 0.5) {
                        match i {
                            Some(i) => st.last_step[i].1 = now,
                            None => st.last_step.push((source.0, now)),
                        }
                        st.say(Word { text: "TAP TAP", pos: *pos + Vec3::Y * 0.15, life: 0.5, base: 20.0, color: ink, shadow: paper, tilt: 0.1, shooter: u32::MAX, ..default() });
                    }
                }
                NoiseKind::Landing if *loudness > 0.4 => {
                    for _ in 0..3 {
                        let r = rand_dir(rng);
                        emit_outlined(st, Particle { shape: FxShape::Disc, ink: FxInk::Dust, pos: *pos, vel: Vec3::new(r.x, 0.2, r.z) * 1.5, drag: 3.0, life: 0.6, size: 0.1, grow: 2.5, ..default() }, 1.2);
                    }
                    st.say(Word { text: "THUMP", pos: *pos + Vec3::Y * 0.2, life: 0.5, base: 26.0, color: ink, shadow: paper, tilt: -0.1, shooter: u32::MAX, ..default() });
                }
                NoiseKind::Explosion => {
                    ink_star(st, *pos + Vec3::Y * 0.5, 1.6 * loudness.clamp(0.6, 2.0), 0.25, FxInk::Flash);
                    for _ in 0..6 {
                        let d = rand_dir(rng);
                        smoke_puff(st, rng, *pos + Vec3::Y * 0.4, d * 2.0, 0.35, 1.6);
                    }
                    spawn_impact(st, rng, *pos, Vec3::Y, ImpactKind::Sparks, 10, f32::NAN);
                    st.say(Word { text: "BOOOM", pos: *pos + Vec3::Y * 1.2, life: 1.2, base: 84.0, color: red, shadow: ink, tilt: rng.range(-0.15, 0.15), shooter: u32::MAX, ..default() });
                }
                NoiseKind::Door => {
                    st.say(Word { text: "KLAK", pos: *pos + Vec3::Y * 0.3, life: 0.5, base: 24.0, color: paper, shadow: ink, tilt: 0.0, shooter: u32::MAX, ..default() });
                }
                _ => {}
            },
            GameEvent::Destroyed { pos, material, .. } => {
                let kind = impact_kind(*material);
                let floor = solids.ground_height(pos.x, pos.z, pos.y + 0.1);
                spawn_impact(st, rng, *pos, Vec3::Y, kind, 8, floor);
                if !st.recent_word_near("KRAKK!", *pos, 3.0, 0.4) {
                    st.say(Word { text: "KRAKK!", pos: *pos + Vec3::Y * 0.5, life: 0.7, base: 40.0, color: yellow, shadow: ink, tilt: -0.15, shooter: u32::MAX, ..default() });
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
    for (slot, mut tf, mut vis, mut mesh, mut mat) in &mut slots {
        let Some(p) = st.particles.get_mut(slot.0) else { continue };
        if !p.active {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        }
        p.age += dt;
        if p.age >= p.life {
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
        if p.shape == FxShape::Casing {
            tf.translation = p.pos;
            tf.rotation = Quat::from_euler(EulerRot::XYZ, p.roll, p.roll * 0.7, 1.2);
            // Comic exaggeration: casings read at 2x size.
            tf.scale = Vec3::splat(2.0 * envelope(t, 0.0, 0.85));
        } else {
            let to_cam = (cam_pos - p.pos).normalize_or(Vec3::Y);
            let env = match p.shape {
                FxShape::Star => envelope(t, 0.0, 0.45),
                _ => envelope(t, 0.08, 0.65),
            };
            let s = p.size * (1.0 + (p.grow - 1.0) * t) * env;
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
) {
    let t0 = Instant::now();
    let dt = time.delta_secs().min(0.05);
    let cam = cam.single().ok();
    let st = &mut *st;
    let mut shown = 0;
    for (slot, mut node, mut text, mut font, mut color, mut shadow, mut vis, mut tf) in &mut words {
        let Some(w) = st.words.get_mut(slot.0) else { continue };
        if w.active {
            w.age += dt;
            if w.age >= w.life {
                w.active = false;
            }
        }
        let screen = match (w.active, cam) {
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
        node.left = Val::Px(s.x - 250.0);
        node.top = Val::Px(s.y - font.font_size * 0.6);
        tf.scale = Vec3::splat(pop_scale(w.age));
        tf.rotation = Quat::from_rotation_z(w.tilt);
        if *vis != Visibility::Visible {
            *vis = Visibility::Visible;
        }
    }
    st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    tel.set("fx_cpu_ms", st.cpu_ms as f64);
    tel.set("fx_particles_active", st.active_particles() as f64);
    tel.set("fx_words_active", shown as f64);
    tel.set("fx_tracers_fake", st.fakes.iter().filter(|f| f.active).count() as f64);
    tel.set("fx_spawned_total", st.spawned_total as f64);
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(word_for_material(MaterialId::Concrete), "PAF");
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
    fn star_mesh_is_closed_fan() {
        let m = star_mesh(8, 0.4);
        assert_eq!(m.count_vertices(), 17);
        assert_eq!(m.indices().unwrap().len(), 16 * 3);
    }
}
