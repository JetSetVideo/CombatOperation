//! Wave 8, lane RAIN. R1: `Enclosure` (how much the agent and the camera are inside) and `DryBoxes` (volumes under a roof).
//! R2: beads at roof edges that lie open to the sky, their drops, and what they do where they land. R3: puddles that fill,
//! rings from drops, rain, feet, bullets, and the wake of a wading man. Laws: `co_core::{enclosure, water}`.
//! Everything is found once at load (`water/find.rs`). A frame reads the clock, the beads near the camera and a fixed pool:
//! no allocation. QA: `CO_RAIN_MMH=<n>` overrides the rain, `CO_RAIN_FILL=<0..1>` the start level of the puddles.
//! Off: `CO_W8_OFF=R1,R2,R3`.
use super::world::CurrentLevel;
use crate::state::*;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{AsBindGroup, BlendComponent, BlendFactor, BlendOperation, RenderPipelineDescriptor, ShaderRef, SpecializedMeshPipelineError};
use bevy::render::view::NoFrustumCulling;
use co_core::enclosure::{EnclosureLaw, Probe};
use co_core::events::NoiseKind;
use co_core::water::{self as law, hash01, Fall, WaterLaw};
use co_core::GameEvent;
use std::time::Instant;

pub mod find;
pub mod shape;
use find::{nearest_dry, rain_of, survey, tent_hit, Found, Pool};

/// Enclosure rays per place and frame.
const RAYS_A_FRAME: usize = 3;
/// Beads, falling drops and splashes on dry ground, most of each.
pub const SEATS: [usize; 3] = [110, 240, 50];
/// Rings the shader draws.
pub const RINGS: usize = 48;
/// Rings from feet and bullets kept apart, so that rain never pushes them out.
const HITS: usize = 16;
/// Beads farther than this are not drawn, m.
const NEAR_M: f32 = 24.0;
const RING_LIFE: f32 = 1.3;
const CROWN_LIFE: f32 = 0.20;
const WATER_SHADER: &str = "shaders/water/water.wgsl";

pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<WaterMaterial> { prepass_enabled: false, shadows_enabled: false, ..default() })
            .init_resource::<DryBoxes>()
            .init_resource::<Wet>()
            .add_systems(Startup, setup)
            .add_systems(Update, (enclose, hits, draw).chain().after(CoSet::Camera).before(CoSet::Hud));
    }
}

/// R1, for PAINT: the volumes under a roof that lie nearest to the camera, `(min, max)`. No rain falls in them.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct DryBoxes {
    pub n: usize,
    pub b: [(Vec3, Vec3); 6],
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct WaterMaterial {
    #[uniform(0)]
    wash: Vec4,
    #[uniform(0)]
    sheen: Vec4,
    #[uniform(0)]
    ink: Vec4,
    #[uniform(0)]
    p: Vec4,
    #[uniform(0)]
    rings: [Vec4; RINGS],
}

impl Material for WaterMaterial {
    fn fragment_shader() -> ShaderRef {
        WATER_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn specialize(_: &MaterialPipeline<Self>, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        // Colour blends, alpha is written: it is the light band (cel.wgsl) by which grade and ink colour and hatch. Water has its
        // own band, just under "lit": neither the hatching of a shadow nor the gold of a lit wall runs across a puddle.
        if let Some(b) = d.fragment.as_mut().and_then(|f| f.targets.first_mut()?.as_mut()?.blend.as_mut()) {
            b.alpha = BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::Zero, operation: BlendOperation::Add };
        }
        Ok(())
    }
}

/// A ring somebody made: place, moment, height.
#[derive(Clone, Copy, Debug, Default)]
struct Hit {
    at: Vec3,
    t: f32,
    h: f32,
}

#[derive(Resource, Default)]
pub struct Wet {
    law: WaterLaw,
    enc: EnclosureLaw,
    agent: Probe,
    camera: Probe,
    rain: f32,
    found: Found,
    /// Beads and puddles near the camera.
    near: Vec<u32>,
    near_pools: Vec<u16>,
    look_again: f32,
    hits: [Hit; HITS],
    next_hit: usize,
    /// People: (id, last ring at).
    feet: Vec<(u32, Vec3)>,
    used: [usize; 3],
    scratch: [Vec<Transform>; 3],
    mat: Handle<WaterMaterial>,
    hits_us: f32,
    rings_made: u64,
}

impl Wet {
    /// Is there open water (river, sea, pool) at this place, up to a metre above it?
    pub fn on_sheet(&self, p: Vec3) -> bool {
        self.found.pools.iter().any(|q| q.flat && p.y < q.at.y + 0.05 && p.y > q.at.y - 1.0 && q.has(p.with_y(q.at.y), 1.0))
    }
    fn hit(&mut self, at: Vec3, t: f32, h: f32) {
        self.hits[self.next_hit] = Hit { at, t, h };
        self.next_hit = (self.next_hit + 1) % HITS;
        self.rings_made += 1;
    }
}

/// Kind 0 bead, 1 drop, 2 crown; number in its pool.
#[derive(Component)]
struct Seat(usize, usize);

/// A drop: round below, a point above. Radius 1, origin in the round part.
fn drop_mesh() -> Mesh {
    let prof = [(0.0f32, -1.0f32), (0.72, -0.70), (1.0, 0.0), (0.74, 0.72), (0.34, 1.5), (0.0, 2.3)];
    let (n, m) = (8u32, prof.len() as u32);
    let (mut pos, mut idx) = (vec![], vec![]);
    for k in 0..n {
        let (s, c) = (k as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
        pos.extend(prof.iter().map(|(r, y)| [r * s, *y, r * c]));
        for i in 0..m - 1 {
            let (a, b) = (k * m + i, (k + 1) % n * m + i);
            idx.extend_from_slice(&[a, b, b + 1, a, b + 1, a + 1]);
        }
    }
    let uv = vec![[0.0; 2]; pos.len()];
    wet_mesh(pos, idx, uv, 3.0)
}

/// Five leaves of water thrown up and out. Radius 1, height 1.
fn crown_mesh() -> Mesh {
    let (mut pos, mut idx, mut uv) = (vec![], vec![], vec![]);
    for (k, h) in [1.0f32, 0.75, 0.9, 0.7, 0.95].into_iter().enumerate() {
        let a = k as f32 / 5.0 * std::f32::consts::TAU + 0.3;
        let at = |a: f32, r: f32, y: f32| [a.sin() * r, y, a.cos() * r];
        let i = pos.len() as u32;
        pos.extend_from_slice(&[at(a - 0.34, 0.45, 0.0), at(a + 0.34, 0.45, 0.0), at(a, 1.0, h)]);
        uv.extend_from_slice(&[[-1.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
        idx.extend_from_slice(&[i, i + 1, i + 2]);
    }
    wet_mesh(pos, idx, uv, 4.0)
}

/// The same vertex layout as the flat water, so one pipeline draws both.
fn wet_mesh(pos: Vec<[f32; 3]>, idx: Vec<u32>, uv: Vec<[f32; 2]>, kind: f32) -> Mesh {
    let nrm: Vec<[f32; 3]> = pos.iter().map(|p| Vec3::from(*p).normalize_or(Vec3::Y).to_array()).collect();
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![[1.0f32; 2]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[kind, 0.0, 0.0, 0.0]; n])
        .with_inserted_indices(Indices::U32(idx))
}

/// All flat water of a level in one mesh. uv = place in metres, uv1 = half sizes, colour = kind, seed, fills, turn.
fn flat_mesh(def: &co_world::LevelDef, f: &Found) -> Mesh {
    let mut nrm: Vec<[f32; 3]> = vec![[0.0, 1.0, 0.0]; f.strips.len() * 4];
    let (mut pos, mut uv, mut ab, mut col, mut idx) = (vec![], vec![], vec![], vec![], vec![]);
    let mut quad = |p: [Vec3; 4], q: [Vec2; 4], size: Vec2, c: [f32; 4]| {
        let i = pos.len() as u32;
        for k in 0..4 {
            pos.push(p[k].to_array());
            uv.push(q[k].to_array());
            ab.push(size.to_array());
            col.push(c);
        }
        idx.extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
    };
    for (k, &(a, b, w)) in f.strips.iter().enumerate() {
        let len = a.distance(b);
        let n = (b - a).normalize_or(Vec3::X).cross(Vec3::Y) * w;
        let up = Vec3::Y * 0.007;
        quad([a - n + up, a + n + up, b + n + up, b - n + up], [Vec2::new(-w, 0.0), Vec2::new(w, 0.0), Vec2::new(w, len), Vec2::new(-w, len)], Vec2::new(w, len), [2.0, hash01(k as u32, 9), 0.0, 0.0]);
    }
    for p in &f.pools {
        let grow = if p.flat { 1.0 } else { 1.12 };
        let q = [Vec2::new(-1.0, -1.0), Vec2::new(-1.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(1.0, -1.0)].map(|c| c * p.ab * grow);
        // unlit: the normal carries the hue of a neon sign that mirrors here, straight up = none
        nrm.extend([shape::neon(def, p).to_array(); 4]);
        quad(q.map(|q| p.world(q)), q, p.ab, [p.flat as u8 as f32, p.seed, p.fills as u8 as f32, p.yaw]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, ab)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    level: Option<Res<CurrentLevel>>,
    info: Res<LevelInfo>,
    env: Res<Environment>,
    palette: Res<Palette>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<WaterMaterial>>,
    mut wet: ResMut<Wet>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = Instant::now();
    let Some(level) = level else { return };
    let def = &level.0;
    let ask = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok());
    let (mut rain, mut fed) = rain_of(def.mission_id, env.weather);
    if let Some(r) = ask("CO_RAIN_MMH") {
        (rain, fed) = (r.clamp(0.0, 200.0), 1.0);
    }
    wet.rain = rain;
    if let Some(v) = ask("CO_RAIN_FILL") {
        wet.law.fill0 = v.clamp(0.05, 1.0);
    }
    let mut f = survey(def, &wet.law, rain, fed);
    if w8_off("R1") {
        f.dry.clear();
        f.tents.clear();
    }
    if w8_off("R2") {
        f.drips.clear();
        f.in_pool.clear();
        f.strips.clear();
        f.pools.retain(|p| !p.fills);
    }
    if w8_off("R3") {
        f.pools.clear();
        f.in_pool.fill(None);
    }
    shape::tidy(&mut f);
    // ---- colours of the page: the wash is wet ground, the sheen is the sky of the level
    let dim = if info.is_night { 0.38 } else { 1.0 };
    let (fog, ground) = (Vec3::from(def.fog_color), Vec3::from(def.ground_color));
    let sheen = fog.lerp(Vec3::splat(0.9), 0.5) * dim;
    // Golden Harbour's page lifts every dark to one blue: there a puddle can only show as a lighter mirror
    let wash = if def.mission_id == 9 { sheen * Vec3::new(0.39, 0.46, 0.56) } else { ((ground * 0.26 + fog * 0.07) * dim).lerp(sheen, 0.22) };
    let ink = palette.ink.to_linear();
    let strip = if info.is_night { 0.45 } else { 0.30 };
    wet.mat = mats.add(WaterMaterial { wash: wash.extend(0.86), sheen: sheen.extend(0.95 * dim), ink: Vec4::new(ink.red, ink.green, ink.blue, strip), p: Vec4::ZERO, rings: [Vec4::ZERO; RINGS] });
    if !f.pools.is_empty() || !f.strips.is_empty() {
        commands.spawn((Mesh3d(meshes.add(flat_mesh(def, &f))), MeshMaterial3d(wet.mat.clone()), Transform::default(), NotShadowCaster, NotShadowReceiver, NoFrustumCulling, Name::new("FlatWater")));
    }
    // ---- the pool of beads, drops and crowns
    if !f.drips.is_empty() {
        let shapes = [meshes.add(drop_mesh()), meshes.add(crown_mesh())];
        for (kind, n) in SEATS.into_iter().enumerate() {
            for i in 0..n {
                commands.spawn((Mesh3d(shapes[kind / 2].clone()), MeshMaterial3d(wet.mat.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, NotShadowReceiver, Seat(kind, i), Name::new("Drip")));
            }
        }
    }
    wet.scratch = SEATS.map(Vec::with_capacity);
    wet.near = Vec::with_capacity(f.drips.len());
    wet.near_pools = Vec::with_capacity(8);
    wet.feet = Vec::with_capacity(64);
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    for (k, v) in [("water_eaves", f.eaves.len()), ("water_beads", f.drips.len()), ("water_pools", f.pools.len()), ("water_strips", f.strips.len()), ("water_dry_boxes", f.dry.len())] {
        tel.set(k, v as f64);
    }
    tel.set("water_load_ms", ms);
    info!("water: {rain} mm/h, {} beads on {} edges, {} pools, {} strips, {} dry volumes, {ms:.1} ms", f.drips.len(), f.eaves.len(), f.pools.len(), f.strips.len(), f.dry.len());
    wet.found = f;
}

/// Telemetry without a new string each frame.
fn put(tel: &mut Telemetry, k: &str, v: f64) {
    match tel.counters.get_mut(k) {
        Some(x) => *x = v,
        None => tel.set(k, v),
    }
}

#[allow(clippy::too_many_arguments)]
fn enclose(
    time: Res<Time>,
    solids: Res<WorldSolids>,
    mut wet: ResMut<Wet>,
    mut out: ResMut<Enclosure>,
    mut dry: ResMut<DryBoxes>,
    cam: Query<&Transform, With<MainCamera>>,
    player: Query<&Transform, With<Player>>,
    mut tel: ResMut<Telemetry>,
) {
    if w8_off("R1") {
        return;
    }
    let t0 = Instant::now();
    let Ok(eye) = cam.single().map(|g| g.translation) else { return };
    let man = player.single().map_or(eye, |t| t.translation + Vec3::Y * 1.2);
    let dt = time.delta_secs();
    let w = &mut *wet;
    let tents = &w.found.tents;
    let cast = |o: Vec3, d: Vec3, m: f32| {
        let solid = solids.raycast(&co_core::Ray { origin: o, dir: d }, m).map(|h| h.1.t_enter);
        [solid, tent_hit(tents, o, d, m)].into_iter().flatten().min_by(f32::total_cmp)
    };
    let agent = w.agent.step(&w.enc, man, RAYS_A_FRAME, dt, cast);
    let camera = w.camera.step(&w.enc, eye, RAYS_A_FRAME, dt, cast);
    out.set_if_neq(Enclosure { agent, camera, roof_m: w.agent.roof_m });
    // the six volumes that fill most of the view
    let mut best = [(f32::INFINITY, usize::MAX); 6];
    nearest_dry(&w.found.dry, eye, &mut best);
    dry.n = best.iter().take_while(|b| b.1 != usize::MAX).count();
    for k in 0..dry.n {
        let b = w.found.dry[best[k].1];
        dry.b[k] = (b.min, b.max);
    }
    put(&mut tel, "enclosure_us", t0.elapsed().as_secs_f64() * 1e6);
    put(&mut tel, "enclosure_agent", agent as f64);
    put(&mut tel, "enclosure_camera", camera as f64);
    put(&mut tel, "enclosure_roof_m", w.agent.roof_m as f64);
    put(&mut tel, "enclosure_dry_n", dry.n as f64);
}

/// The water surface at a place, if there is water. A wader's feet are under a sheet, a boot stands on a puddle.
fn surface(pools: &[Pool], share: f32, p: Vec3, up: f32) -> Option<Vec3> {
    let q = pools.iter().find(|q| {
        let y = p.y - q.at.y;
        let low = if q.flat { -1.6 } else { -0.1 };
        y < up && y > low && q.has(p.with_y(q.at.y), if q.fills { share * 0.95 } else { 0.9 })
    })?;
    Some(p.with_y(q.at.y))
}

/// Feet, landings and bullets in the water.
fn hits(time: Res<Time>, mut ev: EventReader<SimEvent>, mut wet: ResMut<Wet>, people: Query<(&Actor, &Transform, &Kinematics)>, cam: Query<&Transform, With<MainCamera>>) {
    if wet.found.pools.is_empty() {
        ev.clear();
        return;
    }
    let t0 = Instant::now();
    let now = time.elapsed_secs();
    let w = &mut *wet;
    let share = w.law.fill(now, w.rain > 3.0).sqrt();
    for e in ev.read() {
        let (p, h) = match &e.0 {
            GameEvent::Impact { pos, energy_j, .. } => (*pos, (0.7 + energy_j / 4000.0).min(1.0)),
            GameEvent::Noise { pos, kind: NoiseKind::Landing, .. } => (*pos, 1.0),
            _ => continue,
        };
        if let Some(p) = surface(&w.found.pools, share, p, 0.15) {
            w.hit(p, now, h);
        }
    }
    if let Ok(eye) = cam.single().map(|g| g.translation) {
        for (a, tf, kin) in &people {
            let p = tf.translation;
            if p.distance_squared(eye) > 900.0 || !kin.grounded {
                continue;
            }
            let Some(i) = w.feet.iter().position(|f| f.0 == a.id.0) else {
                if w.feet.len() < w.feet.capacity() {
                    w.feet.push((a.id.0, p));
                }
                continue;
            };
            // one ring for each half step; faster than the wave, they make the V of a wake by themselves
            if w.feet[i].1.distance_squared(p) > 0.36 * 0.36 {
                w.feet[i].1 = p;
                if let Some(at) = surface(&w.found.pools, share, p, 0.12) {
                    let speed = kin.velocity.with_y(0.0).length();
                    w.hit(at, now, (0.7 + 0.1 * speed).min(1.0));
                }
            }
        }
    }
    w.hits_us = t0.elapsed().as_secs_f32() * 1e6;
}

/// The rings of one frame, at most `RINGS`.
struct RingList {
    l: WaterLaw,
    n: usize,
    v: [Vec4; RINGS],
}

impl RingList {
    fn add(&mut self, at: Vec3, age: f32, h: f32) {
        let a = self.l.ring(age).1 * h;
        if self.n < RINGS && age >= 0.0 && a > 0.12 {
            self.v[self.n] = Vec4::new(at.x, at.z, age, a);
            self.n += 1;
        }
    }
}

/// Drawn radius: 1.9 x life, never thinner than a pen stroke, gone at the end of the range.
fn drawn_r(r: f32, dist: f32) -> f32 {
    (r * 1.9).max(dist * 0.0018) * (1.0 - ((dist - NEAR_M * 0.7) / (NEAR_M * 0.3)).clamp(0.0, 1.0))
}

/// Who is near the camera, five times a second.
fn look_round(w: &mut Wet, solids: &WorldSolids, eye: Vec3, fwd: Vec3) {
    w.near.clear();
    w.near_pools.clear();
    let f = &w.found;
    let dead = |r: usize| r < f.roof_solids && solids.solids.get(r).is_some_and(|s| !s.alive);
    for (i, d) in f.drips.iter().enumerate() {
        let to = d.at - eye;
        if to.length_squared() < NEAR_M * NEAR_M && to.dot(fwd) > -3.0 && !dead(d.roof) {
            w.near.push(i as u32);
        }
    }
    if w.near.len() > SEATS[0] {
        let far = |i: &u32| f.drips[*i as usize].at.distance_squared(eye);
        w.near.select_nth_unstable_by(SEATS[0], |a, b| far(a).total_cmp(&far(b)));
        w.near.truncate(SEATS[0]);
    }
    for (i, p) in f.pools.iter().enumerate() {
        let reach = 14.0 + p.ab.max_element();
        if !p.flat && p.open && p.at.distance_squared(eye) < reach * reach && w.near_pools.len() < 8 {
            w.near_pools.push(i as u16);
        }
    }
}

/// One bead: itself, its drops in the air, and what the landed ones do.
fn draw_bead(w: &mut Wet, i: usize, now: f32, eye: Vec3, rings: &mut RingList) {
    let (l, d) = (w.law, w.found.drips[i]);
    let strip = d.strip * (0.6 + 0.8 * d.seed);
    let Some(period) = l.drip_period(w.rain, strip) else { return };
    let pour = l.pours(w.rain, strip);
    let dist = d.at.distance(eye);
    if dist < 0.6 {
        return; // never a drop on the lens
    }
    let b = l.bead(now, period, d.seed * 7.0);
    let [beads, drops, crowns] = &mut w.scratch;
    let r = drawn_r(b.r, dist);
    let h = d.at.y - d.land_y;
    // a thread holds together for a while, then it breaks into drops
    let thread = if pour { h.min(1.1 + 0.6 * d.seed) } else { 0.0 };
    if pour && r > 1e-4 {
        let wide = drawn_r(l.drop_r() * 0.55, dist) * (1.0 + 0.2 * (now * 23.0 + d.seed * 40.0).sin());
        beads.push(Transform { translation: d.at - Vec3::Y * (thread / 3.3), scale: Vec3::new(wide, thread / -3.3, wide), ..default() });
    } else if r > 1e-4 && beads.len() < SEATS[0] {
        beads.push(Transform { translation: d.at - Vec3::Y * (r * (2.3 * b.stretch - 0.3)), scale: Vec3::new(r, r * b.stretch, r), ..default() });
    }
    let pool = w.found.in_pool[i].is_some();
    let last = law::fall_s(h) + if pool { RING_LIFE } else { CROWN_LIFE };
    let (mut age, mut shown) = (b.since, 0);
    // no drop had let go before the clock started
    while age < now && age < last {
        match l.fall(age, h) {
            Fall::Air(s, v) => {
                let p = d.at - Vec3::Y * s;
                if s >= thread && drops.len() < SEATS[1] && p.distance_squared(eye) > 0.36 {
                    let r = drawn_r(l.drop_r(), p.distance(eye));
                    drops.push(Transform { translation: p, scale: Vec3::new(r * 0.9, r * (1.0 + 0.28 * v), r * 0.9), ..default() });
                }
            }
            Fall::Down(t) if pool => {
                if shown < 2 {
                    shown += 1;
                    rings.add(d.at.with_y(d.land_y), t, 0.85);
                }
            }
            Fall::Down(t) => {
                if crowns.len() < SEATS[2] && dist < 16.0 {
                    let u = (t / CROWN_LIFE).min(1.0);
                    let (r, up) = (0.035 + 0.055 * u, 4.0 * u * (1.0 - u));
                    crowns.push(Transform { translation: d.at.with_y(d.land_y + 0.012), rotation: Quat::from_rotation_y(d.seed * 6.0), scale: Vec3::new(r, 0.01 + 0.075 * up, r) });
                }
            }
        }
        age += period;
    }
}

fn draw(
    time: Res<Time>,
    solids: Res<WorldSolids>,
    mut wet: ResMut<Wet>,
    mut mats: ResMut<Assets<WaterMaterial>>,
    cam: Query<&Transform, (With<MainCamera>, Without<Seat>)>,
    mut seats: Query<(&Seat, &mut Transform, &mut Visibility)>,
    mut tel: ResMut<Telemetry>,
) {
    let Ok(cam) = cam.single() else { return };
    let t0 = Instant::now();
    let eye = cam.translation;
    let now = time.elapsed_secs();
    let w = &mut *wet;
    let l = w.law;
    w.look_again -= time.delta_secs();
    if w.look_again <= 0.0 {
        w.look_again = 0.2;
        look_round(w, &solids, eye, cam.forward().as_vec3());
    }
    for v in &mut w.scratch {
        v.clear();
    }
    let mut rings = RingList { l, n: 0, v: [Vec4::ZERO; RINGS] };
    for h in w.hits.iter().filter(|h| h.h > 0.0) {
        rings.add(h.at, now - h.t, h.h);
    }
    for k in 0..w.near.len() {
        let i = w.near[k] as usize;
        draw_bead(w, i, now, eye, &mut rings);
    }
    // ---- rain on the open puddles: one place after the other, the same in every run
    let raining = w.rain > 3.0;
    if raining {
        for &k in &w.near_pools {
            let (p, k) = (w.found.pools[k as usize], k as u32);
            for s in 0..((p.ab.x * p.ab.y * 3.0) as u32).clamp(1, 5) {
                let c = now / 0.9 + hash01(k, s);
                let q = c.floor() as u32;
                let (a, r) = (hash01(q, s * 31 + k) * std::f32::consts::TAU, hash01(q, s * 57 + 3 + k).sqrt() * 0.75);
                rings.add(p.world(Vec2::from_angle(a) * r * p.ab), c.fract() * 0.9, 0.45);
            }
        }
    }
    // ---- rain on open water: one place at a time in each 4 m square round the lens
    for p in w.found.pools.iter().filter(|p| raining && p.flat && p.open && (eye.y - p.at.y).abs() < 12.0) {
        let c = (eye + cam.forward().as_vec3().with_y(0.0).normalize_or(Vec3::NEG_Z) * 7.0) / 4.0;
        for k in 0..25 {
            let (cx, cz) = (c.x.floor() as i32 + k % 5 - 2, c.z.floor() as i32 + k / 5 - 2);
            let key = (cx * 7919 + cz * 104_729) as u32;
            let t = now / 0.9 + hash01(key, 11);
            let q = t.floor() as u32;
            let at = Vec3::new((cx as f32 + hash01(key, q)) * 4.0, p.at.y, (cz as f32 + hash01(q, key)) * 4.0);
            if p.has(at, 0.99) {
                rings.add(at, t.fract() * 0.9, 0.5);
            }
        }
    }
    // ---- write
    let count = [0, 1, 2].map(|k| w.scratch[k].len());
    if count != [0; 3] || w.used != [0; 3] {
        for (s, mut tf, mut vis) in &mut seats {
            if let Some(t) = w.scratch[s.0].get(s.1) {
                *tf = *t;
                vis.set_if_neq(Visibility::Visible);
            } else if s.1 < w.used[s.0] {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
    w.used = count;
    if !w.found.pools.is_empty() || !w.found.strips.is_empty() {
        if let Some(m) = mats.get_mut(&w.mat) {
            m.p = Vec4::new(rings.n as f32, l.wave_v, l.echo, l.fill(now, raining).sqrt());
            m.rings = rings.v;
        }
    }
    let us = w.hits_us as f64 + t0.elapsed().as_secs_f64() * 1e6;
    for (k, v) in [("water_us", us), ("water_near", w.near.len() as f64), ("water_drops", count[1] as f64), ("water_crowns", count[2] as f64), ("water_rings", rings.n as f64), ("water_hits", w.rings_made as f64)] {
        put(&mut tel, k, v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::{IntoSystem, System};

    #[test]
    fn water_systems_have_no_conflict() {
        fn ok<M>(s: impl IntoSystem<(), (), M>) {
            IntoSystem::into_system(s).initialize(&mut World::new());
        }
        ok(setup);
        ok(enclose);
        ok(hits);
        ok(draw);
    }

    /// The real system: a bullet, a landing and three steps in a river, and the same on the bank.
    #[test]
    fn water_rings_answer_bullets_and_feet() {
        let run = |x: f32| {
            let mut w = World::new();
            w.init_resource::<Time>();
            w.init_resource::<Events<SimEvent>>();
            let river = Pool { at: Vec3::new(0.0, 0.4, 0.0), ab: Vec2::new(20.0, 7.0), yaw: 0.0, flat: true, fills: false, open: true, seed: 0.0 };
            let mut wet = Wet { feet: Vec::with_capacity(4), ..default() };
            wet.found.pools.push(river);
            w.insert_resource(wet);
            w.spawn((MainCamera, Transform::from_xyz(x, 2.0, 5.0)));
            let man = w.spawn((Actor { id: co_core::EntityId(1), team: 0 }, Transform::from_xyz(x, 0.0, 0.0), Kinematics { grounded: true, velocity: Vec3::X * 2.0, ..default() })).id();
            let mut s = Schedule::default();
            s.add_systems(hits);
            let at = Vec3::new(x, 0.4, 1.0);
            w.send_event(SimEvent(GameEvent::Impact { projectile: 1, pos: at, normal: Vec3::Y, material: co_core::MaterialId::Water, energy_j: 500.0 }));
            w.send_event(SimEvent(GameEvent::Noise { pos: at, loudness: 0.4, kind: NoiseKind::Landing, source: co_core::EntityId(1) }));
            for _ in 0..4 {
                s.run(&mut w);
                w.get_mut::<Transform>(man).unwrap().translation.x += 0.4;
            }
            w.resource::<Wet>().rings_made
        };
        assert_eq!(run(0.0), 5, "one bullet, one landing, three steps");
        assert_eq!(run(60.0), 0, "dry land");
    }

    #[test]
    fn water_knows_a_boot_from_a_bridge() {
        let river = Pool { at: Vec3::new(0.0, 0.4, 0.0), ab: Vec2::new(20.0, 7.0), yaw: 0.0, flat: true, fills: false, open: true, seed: 0.0 };
        let on = |y: f32| surface(&[river], 1.0, Vec3::new(3.0, y, 1.0), 0.12);
        assert_eq!(on(0.0), Some(Vec3::new(3.0, 0.4, 1.0)), "a wader");
        assert_eq!(on(4.0), None, "the man on the bridge");
        assert_eq!(surface(&[river], 1.0, Vec3::new(30.0, 0.0, 1.0), 0.12), None, "the bank");
    }
}
