//! Wave 8, lane GUNS (rows G1, F3): the drawn guns of `co_body::guns8` and their moving parts.
//!
//! * One material for every gun, colours in the vertices. In the hands: one mesh plus one per moving part (child 0 = body,
//!   children 1..=5 = parts). On the belt, on the ground and further than `FAR_FROM_M` from the lens: one mesh.
//! * `work_guns` moves slide, bolt, pump, hammer, drum, cover and safety from `ShotFired` (every actor) and from MOTION's reload
//!   (`motion6.open01`, `motion6.rack01`, the agent). A gun without a calibre (launcher, dart pistol) is read from its rounds.
//! * Five looks per gun and level, chosen by actor id; the agent carries the clean sixth.
//! * QA with `CO_CHAR3_GUNS=1`: `CO_GUNS8_SHUFFLE=<n>` hangs the rack in another order, `CO_GUNS8_ONE=<id>` hangs one gun in
//!   its looks (left) and closed, half open, open, in one mesh, far (right), `CO_GUNS8_LOD=far` hangs far guns.
//! * Telemetry: `gear8_build_ms`, `gear8_tris_most`, `gear8_us`, `gear8_far`, `gear8_draws`, `gear8_slide01{,_max}`, `gear8_shots`.
use super::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use co_body::co_mesh::PMesh;
use co_body::guns8::{self as g8, Lod, Look, Moving, Travel, WorkIn};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// Body and moving parts apart.
    Works,
    /// One mesh, all details.
    Whole,
    /// One mesh, far away.
    Far,
}

/// Meshes of one gun in one look.
pub struct LookMeshes {
    base: Handle<Mesh>,
    parts: Vec<(Moving, Travel, Handle<Mesh>)>,
    pub whole: Handle<Mesh>,
    far: Handle<Mesh>,
    pub glow: Option<Handle<Mesh>>,
    /// Fallen magazine around its own middle, that middle, half its thickness.
    pub mag: Option<(Handle<Mesh>, Vec3, f32)>,
}

impl LookMeshes {
    pub fn slot(&self, i: usize, d: Draw) -> Option<Handle<Mesh>> {
        match (d, i) {
            (Draw::Works, 0) => Some(self.base.clone()),
            (Draw::Works, i) => self.parts.get(i - 1).map(|p| p.2.clone()),
            (Draw::Whole, 0) => Some(self.whole.clone()),
            (Draw::Far, 0) => Some(self.far.clone()),
            _ => None,
        }
    }
}

/// Grey behind the vertex colours: RENDER reads a material's heat from it, and steel is cool.
const GREY: f32 = 0.05;

pub fn paint(mats: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial { base_color: Color::linear_rgb(GREY, GREY, GREY), perceptual_roughness: 0.55, reflectance: 0.3, ..default() })
}

pub fn to_mesh(m: &PMesh) -> Mesh {
    let b = m.bake();
    let rgba: Vec<[f32; 4]> = b.rgba.iter().map(|c| [c[0] / GREY, c[1] / GREY, c[2] / GREY, 1.0]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, b.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, b.nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, rgba)
        .with_inserted_indices(Indices::U32(b.idx))
}

/// The drawn gun of a catalogue entry in one mesh, clean, as it left the armoury (codex, range table). `None` = no model, or row off.
pub fn on_show(d: &cc::WeaponDef) -> Option<PMesh> {
    if w8_off("G1") || w8_off("G82") {
        return None;
    }
    let fam = family_of(d);
    let spec = cg::gun_spec(fam, d.length_m, d.suppressed && fam != GunFamily::Crossbow, d.era_from);
    Some(g8::model(&spec, &Look::plain(d.era_from), Lod::Near).whole())
}

/// The same body `w` m thicker, seen from inside: an ink line of one width round every barrel and through every trigger guard.
/// (Scaling a gun from its middle would push the line off the parts that lie far from it.)
pub fn hull(m: &PMesh, w: f32) -> Mesh {
    let b = m.bake();
    let key = |p: &[f32; 3]| p.map(|v| (v * 2e4).round() as i32);
    let mut sum: HashMap<[i32; 3], Vec3> = HashMap::new();
    for t in b.idx.chunks_exact(3) {
        let [p, q, r] = [t[0], t[1], t[2]].map(|i| Vec3::from(b.pos[i as usize]));
        // Weighed by the corner's angle: how a flat side happens to be cut must not matter.
        for (i, u, v, c) in [(t[0], q, r, p), (t[1], r, p, q), (t[2], p, q, r)] {
            let (u, v) = ((u - c).normalize_or_zero(), (v - c).normalize_or_zero());
            *sum.entry(key(&b.pos[i as usize])).or_default() += u.cross(v).normalize_or_zero() * u.dot(v).clamp(-1.0, 1.0).acos();
        }
    }
    let pos: Vec<[f32; 3]> = b.pos.iter().map(|p| (Vec3::from(*p) + sum.get(&key(p)).copied().unwrap_or_default().normalize_or_zero() * w).to_array()).collect();
    Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, b.nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.uv)
        .with_inserted_indices(Indices::U32(b.idx))
}

/// Look number of an actor; the agent's clean gun is the last one.
pub fn look_of(id: u32, player: bool) -> usize {
    if player { g8::LOOKS as usize } else { Look::of_actor(id) as usize }
}

/// One gun in one look, before it has handles: built away from the main thread.
struct Raw {
    base: Mesh,
    parts: Vec<(Moving, Travel, Mesh)>,
    whole: Mesh,
    far: Mesh,
    glow: Option<Mesh>,
    mag: Option<(Mesh, Vec3, f32)>,
    tris: usize,
}

fn raw(spec: &GunSpec, look: &Look) -> Raw {
    let g = g8::model(spec, look, Lod::Near);
    Raw {
        base: to_mesh(&g.base),
        parts: g.parts.iter().map(|p| (p.moving, p.travel, to_mesh(&p.mesh))).collect(),
        whole: to_mesh(&g.whole()),
        far: to_mesh(&g8::model(spec, look, Lod::Far).whole()),
        glow: (!g.glow.faces.is_empty()).then(|| to_mesh(&g.glow)),
        mag: g.part(Moving::Magazine).map(|p| {
            let (lo, hi) = p.mesh.bounds();
            let c = (lo + hi) * 0.5;
            (to_mesh(&p.mesh.clone().moved(-c)), c, ((hi - lo).min_element() * 0.5).max(0.012))
        }),
        tris: g.tris(),
    }
}

/// All looks of all guns, and the triangles of the heaviest. One second of work, shared by the processor's cores.
pub fn looks(specs: &[GunSpec], year: u16, meshes: &mut Assets<Mesh>) -> (Vec<Vec<LookMeshes>>, usize) {
    let n = specs.len();
    let cores = std::thread::available_parallelism().map_or(4, |c| c.get()).clamp(1, 8);
    let mut done: Vec<(usize, Vec<Raw>)> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..cores)
            .map(|c| {
                s.spawn(move || {
                    (c..n).step_by(cores).map(|m| {
                        let look = |k: u32| if k == g8::LOOKS { Look::plain(year) } else { Look::new(k + g8::LOOKS * m as u32, year) };
                        (m, (0..=g8::LOOKS).map(|k| raw(&specs[m], &look(k))).collect())
                    }).collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().expect("a gun could not be built")).collect()
    });
    done.sort_by_key(|d| d.0);
    let most = done.iter().flat_map(|d| d.1.iter().map(|r| r.tris)).max().unwrap_or(0);
    let mut add = |m: Mesh| meshes.add(m);
    let all = done.into_iter().map(|(_, v)| {
        v.into_iter().map(|r| LookMeshes {
            base: add(r.base),
            parts: r.parts.into_iter().map(|(m, t, x)| (m, t, add(x))).collect(),
            whole: add(r.whole),
            far: add(r.far),
            glow: r.glow.map(&mut add),
            mag: r.mag.map(|(m, c, h)| (add(m), c, h)),
        }).collect()
    }).collect();
    (all, most)
}

pub fn broken(spec: &GunSpec) -> Mesh {
    to_mesh(&g8::broken(&g8::model(spec, &Look::plain(1965), Lod::Near).whole(), spec))
}

/// On the rack: this gun shows its parts at `0`..`1` and nobody works it.
#[derive(Component)]
pub struct Shown(pub f32);

/// (model, look, form, parts open) in hanging order.
pub fn rack_order(a: &GearAssets) -> Vec<(usize, usize, Draw, f32)> {
    let env = |k: &str| std::env::var(k).ok();
    let n = a.models.len();
    let clean = g8::LOOKS as usize;
    if let Some(i) = env("CO_GUNS8_ONE").and_then(|id| a.id(&id)) {
        let forms = [(Draw::Works, 0.0), (Draw::Works, 0.5), (Draw::Works, 1.0), (Draw::Whole, 0.0), (Draw::Far, 0.0)];
        // Every gun twice, one below the other: the rack has room for twelve on each side.
        let left = (0..n.div_ceil(2)).map(|r| (i, r % clean, Draw::Works, 0.0));
        let right = (0..n / 2).map(|r| forms[r % forms.len()]).map(|(d, x)| (i, clean, d, x));
        return left.chain(right).collect();
    }
    let d = if env("CO_GUNS8_LOD").is_some_and(|v| v == "far") { Draw::Far } else { Draw::Works };
    let mut v: Vec<usize> = (0..n).collect();
    if let Some(seed) = env("CO_GUNS8_SHUFFLE").and_then(|s| s.parse::<u64>().ok()) {
        let mut rng = co_core::Rng::new(seed);
        for i in (1..n).rev() {
            v.swap(i, (rng.f32() * (i + 1) as f32) as usize % (i + 1));
        }
    }
    v.into_iter().map(|i| (i, i % clean, d, 0.0)).collect()
}

/// The rack shows its guns at their given opening, once.
#[allow(clippy::type_complexity)]
pub fn hang(a: Option<Res<GearAssets>>, items: Query<(&GearItem, &Shown), Added<Shown>>, mut kids: Query<&mut Transform, (With<GearMesh>, Without<GearItem>)>) {
    let Some(a) = a else { return };
    for (item, Shown(x)) in &items {
        let Some(l) = a.models[item.model].looks.get(item.look).filter(|_| item.draw == Draw::Works) else { continue };
        for (i, (_, travel, _)) in l.parts.iter().enumerate() {
            if let Ok(mut t) = kids.get_mut(item.parts[i + 1]) {
                (t.translation, t.rotation) = travel.at(*x);
            }
        }
    }
}

type Hands<'a> = (&'a Actor, &'a Gear, Option<&'a LoadoutView>, Option<&'a AimState>, Has<Player>);
type Kids<'a> = (&'a mut Mesh3d, &'a mut Visibility, &'a mut Transform);

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn work_guns(
    time: Res<Time>,
    assets: Option<Res<GearAssets>>,
    mut shots: EventReader<SimEvent>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    actors: Query<Hands>,
    mut items: Query<(&Transform, &mut GearItem), Without<GearMesh>>,
    mut kids: Query<Kids, (With<GearMesh>, Without<GearItem>)>,
    mut tel: ResMut<Telemetry>,
    mut fired: Local<Vec<co_core::EntityId>>,
    mut total: Local<u32>,
) {
    let t0 = std::time::Instant::now();
    fired.clear();
    fired.extend(shots.read().filter_map(|e| if let co_core::GameEvent::ShotFired { shooter, .. } = &e.0 { Some(*shooter) } else { None }));
    let Some(a) = assets.filter(|a| a.models.iter().any(|m| !m.looks.is_empty())) else { return };
    let eye = cam.iter().next().map(|c| c.translation());
    let (mut far_n, mut draws, mut slide) = (0u32, 0usize, 0.0f32);
    for (actor, gear, lo, aim, is_player) in &actors {
        let Ok((at, mut item)) = items.get_mut(gear.hand) else { continue };
        let m = &a.models[item.model];
        let Some(l) = m.looks.get(item.look) else { continue };
        // Far away one mesh is enough. 10 % between coming and going, so nothing flickers at the border.
        let d = eye.map_or(0.0, |e| e.distance(at.translation));
        let far = !is_player && d > g8::FAR_FROM_M * if item.draw == Draw::Far { 0.9 } else { 1.0 };
        let want = if far { Draw::Far } else { Draw::Works };
        if want != item.draw {
            item.draw = want;
            for i in 0..N_PARTS {
                let Ok((mut mesh, mut vis, mut t)) = kids.get_mut(item.parts[i]) else { continue };
                *t = Transform::IDENTITY;
                match l.slot(i, want) {
                    Some(h) => (mesh.0, *vis) = (h, Visibility::Inherited),
                    None => *vis = Visibility::Hidden,
                }
            }
        }
        far_n += far as u32;
        let ammo = lo.map_or(1, |l| l.ammo_in_mag);
        let shot = fired.contains(&actor.id) || m.silent && lo.is_some_and(|l| l.switch_phase == 0) && ammo + 1 == item.ammo;
        item.ammo = ammo;
        *total += shot as u32;
        let reload = |k: &str| if is_player { tel.counters.get(k).copied().unwrap_or(0.0) as f32 } else { 0.0 };
        item.work.step(WorkIn {
            dt: time.delta_secs(),
            shot,
            empty: ammo == 0 && m.spec.family == GunFamily::Pistol,
            cycle_s: m.cycle_s,
            open01: reload("motion6.open01"),
            rack01: reload("motion6.rack01"),
            aiming: aim.is_some_and(|x| x.ads > 0.3),
        });
        if far {
            draws += 1;
            continue;
        }
        draws += 1 + l.parts.len();
        let action = g8::action_of(m.spec.family);
        for (i, (moving, travel, _)) in l.parts.iter().enumerate() {
            let Ok((_, mut vis, mut t)) = kids.get_mut(item.parts[i + 1]) else { continue };
            let x = item.work.t(*moving, action);
            let (o, q) = travel.at(x);
            let swing = if *moving == Moving::Cylinder { item.work.swing() } else { Vec3::ZERO };
            t.set_if_neq(Transform { translation: o + swing, rotation: q, ..default() });
            if *moving == Moving::Magazine {
                vis.set_if_neq(if item.mag_hidden { Visibility::Hidden } else { Visibility::Inherited });
            }
            if is_player && matches!(moving, Moving::Slide | Moving::Pump | Moving::BoltHandle | Moving::Break) {
                slide = slide.max(x);
            }
        }
    }
    let most = tel.counters.get("gear8_slide01_max").copied().unwrap_or(0.0);
    tel.set("gear8_slide01_max", most.max(slide as f64));
    tel.set("gear8_slide01", slide as f64);
    tel.set("gear8_shots", *total as f64);
    tel.set("gear8_far", far_n as f64);
    tel.set("gear8_draws", draws as f64);
    tel.set("gear8_us", t0.elapsed().as_secs_f64() * 1e6);
}

#[cfg(test)]
pub mod tests;
