//! Row C1, the star: a muzzle flash is a printed sign whose outline names the weapon. Shape, size, colour and length come from
//! LIGHT's table (`co_combat::flash`), the light and the spill are `render/muzzle.rs`. Each flash is one to three parts, each
//! part three flat layers: ink, colour, cream core. A part either faces the reader (the star) or lies along an axis of the gun
//! (jets, cones, spears), so a shotgun seen from the side is a cone and from behind a ragged star.
//! QA: `CO_PAGE_STARS=1` hangs all flashes of the table in front of the agent, side view above, from behind below.
//! `CO_LIGHT_FLASH=<weapon id>` = every shot flashes like that weapon, `CO_FXHUD_MUZZLE_FRAMES=<n>` = it stays n frames.
use super::{FxInk, FxRng, FxShape, FxState, Particle};
use crate::plugins::render::air_of;
use crate::state::*;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use co_combat::flash::{flash_of, FlashAir, FlashKind, FlashShape, FlashSpec, FLASHES};
use co_core::GameEvent;
use std::f32::consts::{PI, TAU};

/// Flashes on the page at once (two bursts and a few single shots).
pub const LIVE: usize = 10;
pub const PARTS: usize = 3;
const LAYERS: usize = 3;
/// Above this size over distance a flash grows only by `SOFT` of the rest: the .50 stays the largest and does not hide the page.
const EASY_ANGLE: f32 = 0.10;
const SOFT: f32 = 0.40;
/// Rare ball of burning powder: this much larger, one per second at most.
const FIREBALL: f32 = 1.8;

type Poly = Vec<Vec2>;

/// How a part stands in the world. `along` = metres before the muzzle.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stand {
    /// Faces the reader; `up` = its +Y shows up the page, else each shot turns it.
    Face { along: f32, up: bool },
    /// +Y along the bore.
    Bore { along: f32 },
    /// +Y across the bore, to the right (1) or to the left (-1).
    Side { along: f32, sign: f32 },
}

#[derive(Clone, Debug)]
struct Part {
    stand: Stand,
    /// Outlines to choose from, never the same twice running.
    looks: Vec<Poly>,
}

fn part(stand: Stand, look: Poly) -> Part {
    Part { stand, looks: vec![look] }
}

fn wobble(k: usize, seed: usize) -> f32 {
    ((k * 7 + seed * 11 + 3) % 9) as f32 / 8.0
}

/// Star of `n` points round the origin, `d` across. `inner` = valley / point, `rag` = how uneven the points are.
fn star(n: usize, d: f32, inner: f32, rag: f32, seed: usize) -> Poly {
    (0..n * 2)
        .map(|k| {
            let odd = k % 2 == 1;
            let a = PI * 0.5 + (k as f32 + if odd { (wobble(k, seed) - 0.5) * rag } else { 0.0 }) / (n * 2) as f32 * TAU;
            let r = 0.5 * d * if odd { inner } else { 1.0 - rag * wobble(k / 2, seed) };
            Vec2::new(a.cos(), a.sin()) * r
        })
        .collect()
}

/// A tongue of flame from the origin up +Y: `len` long, `w` wide at a third of its length.
fn tongue(len: f32, w: f32) -> Poly {
    [(0.16, 0.0), (0.42, 0.14), (0.50, 0.32), (0.30, 0.52), (0.24, 0.70), (0.0, 1.0), (-0.20, 0.74), (-0.36, 0.56), (-0.50, 0.30), (-0.38, 0.12), (-0.16, 0.0)]
        .map(|(x, y)| Vec2::new(x * w, y * len))
        .to_vec()
}

/// A cone that opens up +Y and ends in `n` ragged teeth.
fn cone(len: f32, w: f32, n: usize) -> Poly {
    let mut p = vec![Vec2::new(0.09 * w, 0.0)];
    for k in 0..=n * 2 {
        let u = k as f32 / (n * 2) as f32;
        // the front bulges: the middle teeth reach furthest
        let far = 0.72 + 0.28 * (PI * u).sin();
        let r = if k % 2 == 0 { 0.70 } else { 1.0 - 0.10 * wobble(k, 1) };
        p.push(Vec2::new((0.5 - u) * w, len * far * r));
    }
    p.push(Vec2::new(-0.09 * w, 0.0));
    p
}

/// The parts of a row of the table. Nothing = no star.
fn parts_of(f: &FlashSpec) -> Vec<Part> {
    use Stand::*;
    let (d, n) = (f.star_m, f.petals as usize);
    let face = |along: f32| Face { along, up: false };
    match f.shape {
        FlashShape::None => vec![],
        FlashShape::Points => vec![part(face(0.0), star(n, d, 0.46, 0.12, 0)), part(Bore { along: 0.0 }, tongue(d * 0.85, d * 0.34))],
        FlashShape::Round => vec![part(face(0.0), star(n, d, 0.72, 0.08, 0)), part(Bore { along: 0.0 }, tongue(d * 0.7, d * 0.46))],
        FlashShape::GapJets => vec![
            part(face(0.0), star(n, d * 0.8, 0.50, 0.15, 2)),
            part(Side { along: -GAP_M, sign: 1.0 }, tongue(d * 0.5, d * 0.11)),
            part(Side { along: -GAP_M, sign: -1.0 }, tongue(d * 0.5, d * 0.11)),
        ],
        FlashShape::Flicker => {
            let looks = vec![star(n, d, 0.52, 0.30, 0), star(n + 2, d * 0.95, 0.62, 0.20, 4), star(3, d, 0.40, 0.25, 7)];
            vec![Part { stand: face(0.0), looks }, part(Bore { along: 0.0 }, tongue(d * 0.9, d * 0.36))]
        }
        FlashShape::Kicked => vec![part(face(0.0), star(n, d, 0.48, 0.42, 5)), part(Bore { along: 0.0 }, tongue(d * 0.9, d * 0.40))],
        FlashShape::Birdcage => vec![part(face(0.0), star(n, d, 0.20, 0.06, 0)), part(Bore { along: 0.0 }, tongue(d * 0.8, d * 0.16))],
        FlashShape::Ball => vec![part(face(d * 0.18), star(11, d, 0.86, 0.06, 3)), part(Bore { along: 0.0 }, tongue(d * 0.95, d * 0.55))],
        FlashShape::Cross => vec![part(Face { along: 0.0, up: true }, star(4, d, 0.19, 0.0, 0)), part(Bore { along: 0.0 }, tongue(d * 0.7, d * 0.18))],
        FlashShape::Spear => vec![part(Bore { along: 0.0 }, tongue(d, 0.20)), part(face(0.0), star(5, 0.20, 0.55, 0.2, 1))],
        FlashShape::Cone => vec![part(Bore { along: 0.0 }, cone(d, d * 0.72, n / 3 + 1)), part(face(0.05), star(n, d * 0.62, 0.55, 0.30, 6))],
        FlashShape::Brake => vec![
            part(Side { along: -0.03, sign: 1.0 }, tongue(d * 0.5, d * 0.24)),
            part(Side { along: -0.03, sign: -1.0 }, tongue(d * 0.5, d * 0.24)),
            part(Bore { along: 0.0 }, tongue(d * 0.38, d * 0.13)),
        ],
        FlashShape::Disc => vec![part(face(0.0), star(12, d, 0.94, 0.03, 0))],
    }
}

/// The gap between cylinder and barrel lies this far behind the muzzle.
const GAP_M: f32 = 0.13;

/// Moves every side of a counter-clockwise outline outward by `by` metres (inward if negative). Sharp points are cut at 2.2 x.
fn offset(p: &[Vec2], by: f32) -> Poly {
    let n = p.len();
    (0..n)
        .map(|i| {
            let out = |a: Vec2, b: Vec2| { let d = (b - a).normalize_or(Vec2::X); Vec2::new(d.y, -d.x) };
            let (m, q) = (out(p[(i + n - 1) % n], p[i]), out(p[i], p[(i + 1) % n]));
            let mid = (m + q).normalize_or(m);
            p[i] + mid * by * (1.0 / mid.dot(m).max(0.01)).min(2.2)
        })
        .collect()
}

/// Width of the ink line round a flash of `d` metres.
fn line_m(d: f32) -> f32 {
    // the ink pass draws its own thin contour round this one
    0.005 + 0.020 * d
}

/// A point that sees the whole outline: the mean of its corners, or lower down its axis where ragged teeth crowd the front.
fn middle(p: &[Vec2]) -> Vec2 {
    let m = p.iter().sum::<Vec2>() / p.len() as f32;
    let sees = |c: Vec2| (0..p.len()).all(|i| (p[i] - c).perp_dot(p[(i + 1) % p.len()] - c) > -1e-7);
    (0..=20).map(|k| m * Vec2::new(1.0, 1.0 - k as f32 * 0.05)).find(|c| sees(*c)).unwrap_or(m)
}

/// Ink, colour, core of one outline. The core is the same outline drawn smaller toward its middle.
fn layers(p: &[Vec2], d: f32) -> [Poly; LAYERS] {
    let mid = middle(p);
    [offset(p, line_m(d)), p.to_vec(), p.iter().map(|q| mid + (*q - mid) * 0.46).collect()]
}

/// The outline as a fan round its middle, facing +Z.
fn mesh(p: &[Vec2]) -> Mesh {
    let mid = middle(p);
    let n = p.len() as u32;
    let pos: Vec<[f32; 3]> = std::iter::once(mid).chain(p.iter().copied()).map(|q| [q.x, q.y, 0.0]).collect();
    let uv: Vec<[f32; 2]> = pos.iter().map(|q| [q[0] + 0.5, 0.5 - q[1]]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; pos.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32((0..n).flat_map(|k| [0, 1 + k, 1 + (k + 1) % n]).collect()))
}

/// Drawn size over true size: `a` = metres / distance.
pub fn ease(a: f32) -> f32 {
    if a <= EASY_ANGLE { 1.0 } else { (EASY_ANGLE + (a - EASY_ANGLE) * SOFT) / a }
}

/// Is a flash `age` seconds old, already drawn `drawn` times, still on the page? The table counts frames of 1/60 s; a slow
/// machine shows at least two pictures, a fast one shows more of them.
pub fn burns(age: f32, drawn: u8, frames: u8) -> bool {
    drawn < 2 || age < frames as f32 / 60.0 - 0.002
}

/// Where a part stands: place and turn. `kick` = the way the gas leaves (the bore, or 20 degrees up-right of it).
fn stand(s: Stand, muzzle: Vec3, bore: Vec3, kick: Vec3, roll: f32, eye: Vec3, cam: Quat) -> (Vec3, Quat) {
    let right = bore.cross(Vec3::Y).normalize_or(Vec3::X);
    let lying = |at: Vec3, y: Vec3| {
        let x = y.cross(eye - at).normalize_or(cam * Vec3::X);
        (at, Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))))
    };
    match s {
        Stand::Face { along, up } => (muzzle + kick * along, cam * Quat::from_rotation_z(if up { 0.0 } else { roll })),
        Stand::Bore { along } => lying(muzzle + bore * along, kick),
        Stand::Side { along, sign } => lying(muzzle + bore * along, right * sign),
    }
}

/// `Kicked`: the slanted muzzle throws the gas 20 degrees up and to the right.
fn kick_of(f: &FlashSpec, bore: Vec3) -> Vec3 {
    if f.shape != FlashShape::Kicked {
        return bore;
    }
    let right = bore.cross(Vec3::Y).normalize_or(Vec3::X);
    let (sin, cos) = 20f32.to_radians().sin_cos();
    bore * cos + (right + right.cross(bore)).normalize_or(Vec3::Y) * sin
}

#[derive(Clone, Copy, Debug)]
struct Burn {
    row: usize,
    who: co_core::EntityId,
    at: Vec3,
    bore: Vec3,
    age: f32,
    drawn: u8,
    frames: u8,
    roll: f32,
    look: usize,
    size: f32,
    /// This shot is a fireball: larger and all cream in its first picture.
    ball: bool,
    held: bool,
}

#[derive(Resource, Default)]
pub struct Flashes {
    on: bool,
    air: Option<FlashAir>,
    burn: Vec<Burn>,
    /// meshes[row][part][look][layer]
    meshes: Vec<Vec<Vec<[Handle<Mesh>; LAYERS]>>>,
    parts: Vec<Vec<Part>>,
    colours: Vec<Handle<StandardMaterial>>,
    core: Handle<StandardMaterial>,
    ink: Handle<StandardMaterial>,
    last_look: Vec<(u32, usize)>,
    ball_t: f32,
    pub drawn: u64,
    pub balls: u64,
}

/// (which flash, which part, which layer)
#[derive(Component)]
pub struct FlashLayer(usize, usize, usize);

fn all_wanted() -> bool {
    std::env::var("CO_PAGE_STARS").is_ok_and(|v| v == "1")
}

pub fn setup(mut commands: Commands, mut f: ResMut<Flashes>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    f.on = !w6_off("C1");
    if !f.on {
        return;
    }
    let mut flat = |c: Color| mats.add(StandardMaterial { base_color: c, unlit: true, cull_mode: None, fog_enabled: false, ..default() });
    f.ink = flat(super::ink_color(FxInk::Ink));
    f.core = flat(Color::srgb(1.0, 0.98, 0.90));
    f.colours = FLASHES.iter().map(|s| flat(Color::srgb_from_array(s.hue))).collect();
    f.parts = FLASHES.iter().map(parts_of).collect();
    f.meshes = f.parts.iter().zip(&FLASHES).map(|(ps, s)| ps.iter().map(|p| p.looks.iter().map(|l| layers(l, s.star_m).map(|q| meshes.add(mesh(&q)))).collect()).collect()).collect();
    let n = if all_wanted() { FLASHES.len() * 2 } else { LIVE };
    for i in 0..n * PARTS * LAYERS {
        commands.spawn((
            Mesh3d(Handle::default()),
            MeshMaterial3d(f.ink.clone()),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
            FlashLayer(i / (PARTS * LAYERS), i / LAYERS % PARTS, i % LAYERS),
            Name::new("MuzzleStar"),
        ));
    }
}

/// New flashes from the shots of this frame.
#[allow(clippy::too_many_arguments)]
pub fn light_up(
    real: Res<Time<Real>>,
    mut f: ResMut<Flashes>,
    mut st: ResMut<FxState>,
    mut rng: ResMut<FxRng>,
    mut sim: EventReader<SimEvent>,
    env: Res<Environment>,
    mut budget: ResMut<FlashBudget>,
    grips: Query<(&Actor, &WeaponGrip)>,
    solids: Res<WorldSolids>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut wish: Local<Option<Option<usize>>>,
) {
    let f = &mut *f;
    if !f.on {
        sim.clear();
        return;
    }
    let air = FlashAir::of(air_of(env.weather), env.temp_c);
    if f.air != Some(air) {
        f.air = Some(air);
        for (s, h) in FLASHES.iter().zip(&f.colours) {
            if let Some(m) = mats.get_mut(h) {
                m.base_color = Color::srgb_from_array(air.colours(s).0);
            }
        }
    }
    let wish = *wish.get_or_insert_with(|| std::env::var("CO_LIGHT_FLASH").ok().and_then(|v| FLASHES.iter().position(|s| s.id == v)));
    let eye = cam.single().map_or(Vec3::ZERO, |c| c.translation());
    let (rng, now) = (&mut rng.0, real.elapsed_secs());
    for e in sim.read() {
        let GameEvent::ShotFired { shooter, origin, dir, suppressed, .. } = &e.0 else { continue };
        let grip = grips.iter().find(|g| g.0.id == *shooter).map(|g| g.1);
        let spec = flash_of(grip.and_then(|g| co_combat::weapons::by_name(&g.name)).map_or("p9", |d| d.id));
        let row = wish.unwrap_or_else(|| FLASHES.iter().position(|s| s.id == spec.id).unwrap_or(0));
        let s = &FLASHES[row];
        if *suppressed && wish.is_none() || s.shape == FlashShape::None {
            continue;
        }
        let bore = dir.normalize_or(Vec3::NEG_Z);
        let at = grip.map(|g| g.muzzle_world).filter(|m| *m != Vec3::ZERO && m.distance(*origin) < 1.5).unwrap_or(*origin + bore * 0.12);
        // never the same outline twice running from one gun
        let looks = f.parts[row][0].looks.len();
        let last = f.last_look.iter().position(|l| l.0 == shooter.0).unwrap_or_else(|| {
            f.last_look.push((shooter.0, 0));
            f.last_look.len() - 1
        });
        let look = if looks > 1 { (f.last_look[last].1 + 1 + (rng.f32() * (looks - 1) as f32) as usize) % looks } else { 0 };
        f.last_look[last].1 = look;
        let share = (s.star_m * FIREBALL / at.distance(eye).max(0.5)).powi(2);
        let ball = rng.f32() < s.fireball_p && now - f.ball_t >= 1.0 && budget.ask(FlashKind::Blast, share, now) > 0.0;
        if ball {
            (f.ball_t, f.balls) = (now, f.balls + 1);
        }
        let b = Burn { row, who: *shooter, at, bore, age: 0.0, drawn: 0, frames: if st.muzzle_frames > 0 { st.muzzle_frames } else { s.frames }, roll: rng.range(-0.45, 0.45), look, size: air.star * rng.range(0.92, 1.08), ball, held: false };
        // one flash per gun: the next round replaces the last one's
        match f.burn.iter().position(|x| x.who == *shooter) {
            Some(i) => f.burn[i] = b,
            None if f.burn.len() < LIVE => f.burn.push(b),
            None => {
                let oldest = (0..f.burn.len()).max_by(|a, c| f.burn[*a].age.total_cmp(&f.burn[*c].age)).unwrap_or(0);
                f.burn[oldest] = b;
            }
        }
        f.drawn += 1;
        // burning grains out of a smooth barrel; dust off the ground under a large gun fired low
        if s.shape == FlashShape::Cone {
            for _ in 0..s.petals {
                let v = (bore + super::rand_dir(rng) * 0.32).normalize() * rng.range(9.0, 16.0);
                st.emit(Particle { shape: FxShape::Quad, ink: FxInk::Spark, pos: at + bore * 0.2, vel: v, grav: 0.4, drag: 4.0, life: rng.range(0.10, 0.18), size: 0.016, stretch: 6.0, roll: super::roll_along(v.normalize(), cam.single().map_or(Quat::IDENTITY, |c| c.rotation())), grow: 0.4, ..default() });
            }
        }
        if s.shape == FlashShape::Brake {
            let floor = solids.ground_height(at.x, at.z, at.y);
            if at.y - floor < 0.6 {
                for k in 0..10 {
                    let a = k as f32 / 10.0 * TAU;
                    let out = Vec3::new(a.cos(), 0.0, a.sin());
                    st.emit(Particle { shape: FxShape::Disc, ink: FxInk::Dust, pos: Vec3::new(at.x, floor + 0.05, at.z) + out * 0.2, vel: out * 2.6 + Vec3::Y * 0.4, drag: 3.5, life: 0.6, size: 0.12, grow: 2.4, ..default() });
                }
            }
        }
    }
}

type Layers<'w, 's> = Query<'w, 's, (&'static FlashLayer, &'static mut Transform, &'static mut Visibility, &'static mut Mesh3d, &'static mut MeshMaterial3d<StandardMaterial>)>;

pub fn draw(time: Res<Time>, mut f: ResMut<Flashes>, mut layers: Layers, grips: Query<(&Actor, &WeaponGrip)>, player: Query<&GlobalTransform, With<Player>>, cam: Query<&GlobalTransform, With<MainCamera>>, mut tel: ResMut<Telemetry>) {
    let f = &mut *f;
    if !f.on {
        return;
    }
    let Ok(c) = cam.single() else { return };
    let (eye, rot) = (c.translation(), c.rotation());
    if all_wanted() && f.burn.is_empty() {
        if let Ok(p) = player.single() {
            hang_all(f, p.translation());
        }
    }
    f.burn.retain(|b| b.held || burns(b.age, b.drawn, b.frames));
    for b in f.burn.iter_mut() {
        if let Some(m) = grips.iter().find(|g| g.0.id == b.who).map(|g| g.1.muzzle_world).filter(|m| m.distance(b.at) < 1.0) {
            b.at = m;
        }
    }
    for (l, mut tf, mut vis, mut mesh, mut mat) in &mut layers {
        let found = f.burn.get(l.0).and_then(|b| Some((b, f.parts[b.row].get(l.1)?, f.meshes[b.row].get(l.1)?)));
        let Some((b, part, looks)) = found else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let s = &FLASHES[b.row];
        let ball = b.ball && b.drawn == 0;
        let d = b.at.distance(eye).max(0.3);
        let k = b.size * if ball { FIREBALL } else { 1.0 } * ease(s.star_m * b.size / d) * super::near_scale(d, 1e-6, 1.0);
        let (at, turn) = stand(part.stand, b.at, b.bore, kick_of(s, b.bore), b.roll, eye, rot);
        let up = (eye - at).normalize_or(Vec3::Y);
        *tf = Transform { translation: at + up * (0.012 * l.2 as f32), rotation: turn, scale: Vec3::splat(k.max(1e-4)) };
        let want = &looks[b.look.min(looks.len() - 1)][l.2];
        if mesh.0.id() != want.id() {
            mesh.0 = want.clone();
        }
        let want = match l.2 {
            0 => &f.ink,
            1 if !ball => &f.colours[b.row],
            _ => &f.core,
        };
        if mat.0.id() != want.id() {
            mat.0 = want.clone();
        }
        vis.set_if_neq(if k > 0.0 { Visibility::Visible } else { Visibility::Hidden });
    }
    for b in f.burn.iter_mut() {
        b.age += time.delta_secs();
        b.drawn = b.drawn.saturating_add(1);
    }
    tel.set("page_stars", f.drawn as f64);
    tel.set("page_stars_live", f.burn.len() as f64);
    tel.set("page_fireballs", f.balls as f64);
}

/// The whole table in front of the agent (he looks along -Z): side view above, from behind below.
fn hang_all(f: &mut Flashes, me: Vec3) {
    let rows: Vec<usize> = (0..FLASHES.len()).filter(|r| !f.parts[*r].is_empty()).collect();
    for (k, &row) in rows.iter().enumerate() {
        for (y, bore) in [(0.75, Vec3::X), (0.0, Vec3::new(0.25, 0.05, -1.0).normalize())] {
            let at = me + Vec3::new((k % 9) as f32 * 1.25 - 5.0, 3.9 + y - (k / 9) as f32 * 1.9, -7.0);
            f.burn.push(Burn { row, who: co_core::EntityId(u32::MAX), at, bore, age: 0.0, drawn: 1, frames: 1, roll: 0.0, look: 0, size: 1.0, ball: false, held: true });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(p: &[Vec2]) -> f32 {
        (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() * 0.5
    }
    fn inside(p: &[Vec2], q: Vec2) -> bool {
        let mut c = false;
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
                c = !c;
            }
        }
        c
    }

    #[test]
    fn every_flash_is_as_large_as_its_row_says() {
        for f in FLASHES.iter().filter(|f| f.shape != FlashShape::None) {
            let parts = parts_of(f);
            assert!((1..=PARTS).contains(&parts.len()), "{}", f.id);
            // widest extent, the two side jets together
            let mut wide = 0.0f32;
            for p in &parts {
                for l in &p.looks {
                    let far = l.iter().flat_map(|a| l.iter().map(move |b| a.distance(*b))).fold(0.0, f32::max);
                    wide = wide.max(if matches!(p.stand, Stand::Side { .. }) { far * 2.0 } else { far });
                }
            }
            assert!((wide / f.star_m - 1.0).abs() < 0.12, "{}: {wide} m, table {}", f.id, f.star_m);
        }
    }

    #[test]
    fn ink_runs_all_round_the_colour_and_the_core_lies_inside() {
        for f in FLASHES.iter() {
            for p in parts_of(f) {
                for l in &p.looks {
                    let [ink, col, core] = layers(l, f.star_m);
                    assert!(area(&col) > 0.0, "{}: outline runs the wrong way", f.id);
                    assert!(col.iter().all(|q| inside(&ink, *q)), "{}: colour outside the ink", f.id);
                    // the fan has no folded triangle
                    for q in [&ink, &col, &core] {
                        let mid = middle(q);
                        assert!((0..q.len()).all(|i| (q[i] - mid).perp_dot(q[(i + 1) % q.len()] - mid) > -1e-6), "{}: folded", f.id);
                    }
                    assert!(core.iter().filter(|q| inside(&col, **q)).count() * 10 >= core.len() * 9, "{}: core sticks out", f.id);
                }
            }
        }
    }

    #[test]
    fn a_flash_is_seen_twice_and_leaves_on_time() {
        for f in FLASHES.iter().filter(|f| f.frames > 0) {
            for fps in [12.0f32, 30.0, 60.0, 144.0, 240.0] {
                let (mut age, mut n) = (0.0, 0u8);
                while burns(age, n, f.frames) {
                    age += 1.0 / fps;
                    n += 1;
                }
                assert!(n >= 2, "{} at {fps}: {n}", f.id);
                assert!(age <= (f.frames as f32 / 60.0 + 1.0 / fps).max(2.0 / fps) + 1e-3, "{} at {fps}: {age} s", f.id);
            }
        }
    }

    #[test]
    fn the_largest_gun_keeps_the_page_readable() {
        // 4 m from the lens: the .50 covers under 12 degrees, and a larger flash is always drawn larger
        assert!(1.2 / 4.0 * ease(1.2 / 4.0) < 12f32.to_radians());
        let mut last = 0.0;
        for i in 1..200 {
            let a = i as f32 * 0.005;
            assert!(a * ease(a) > last);
            last = a * ease(a);
        }
    }

    #[test]
    fn jets_lie_across_the_bore_and_the_slant_kicks_up_right() {
        let (eye, cam) = (Vec3::new(0.5, 1.7, 3.0), Quat::IDENTITY);
        let (_, t) = stand(Stand::Side { along: 0.0, sign: 1.0 }, Vec3::Y, Vec3::NEG_Z, Vec3::NEG_Z, 0.0, eye, cam);
        assert!((t * Vec3::Y).distance(Vec3::X) < 1e-5);
        let k = kick_of(flash_of("ar762"), Vec3::NEG_Z);
        assert!((k.angle_between(Vec3::NEG_Z).to_degrees() - 20.0).abs() < 0.1 && k.x > 0.2 && k.y > 0.2, "{k}");
        assert_eq!(kick_of(flash_of("p9"), Vec3::NEG_Z), Vec3::NEG_Z);
    }
}
