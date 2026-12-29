//! Wave 6 GEAR, row D3: rank blocks. 0, 1 or 2 bands round both upper arms of every guard, in every mission.
//! Pure data and tests: `co_body::props6`.
//!
//! * Source of the rank: `RankC` when the bot has it (BRAIN), else `BotSpawnDef.rank` by actor id. Civilians: none.
//! * The bands are NOT children of the actor: `cel.wgsl` turns every enemy material into one dark mass at night, and a
//!   mark painted that way is gone. They are world objects with an UNLIT material, a printed colour (measured: a shaded band
//!   is lost at 15 m, day and night). Hidden in the thermal view, where cloth has no colour.
//! * QA: `CO_GEAR6_RANK=0|1|2|mix` forces ranks; `CO_GEAR6_LINEUP=<metres>` stands six guards (ranks 0 1 2 from the front,
//!   0 1 2 from the side) that far from a clear view point near the spawn and prints camera and target.
//! * Telemetry: `gear6_rank_{recruit,regular,veteran}`, `gear6_rank_bands`, `gear6_rank_us`.
use crate::state::*;
use bevy::prelude::*;
use co_body::{gear as cg, pose_is_valid, props6 as p6, rest_pose, wardrobe, Archetype, Joint, Pose};
use co_core::Rank;
use std::collections::HashMap;

pub fn plugin(app: &mut App) {
    if w6_off("D3") {
        return;
    }
    app.init_resource::<RankSource>()
        .add_systems(Startup, load_ranks)
        .add_systems(PostStartup, lineup)
        .add_systems(Update, lens.in_set(CoSet::Movement).run_if(resource_exists::<Lens>))
        .add_systems(Update, (attach_bands, place_bands).chain().in_set(CoSet::Rig));
}

const ARMS: [(Joint, Joint); 2] = [(Joint::ShoulderL, Joint::ElbowL), (Joint::ShoulderR, Joint::ElbowR)];

/// What the level says about bot `i` (actor id 100 + i): `None` = no rank at all (civilian).
#[derive(Resource, Default)]
struct RankSource {
    level: Vec<Option<Rank>>,
    force: Option<String>,
    mesh: Handle<Mesh>,
    mats: HashMap<u32, Handle<StandardMaterial>>,
}

/// On the actor: his bands, `[arm][block]`.
#[derive(Component)]
struct RankBands {
    bands: [[Entity; 2]; 2],
    mount: p6::ArmMount,
    rest: Pose,
}

#[derive(Component)]
struct RankBand {
    owner: Entity,
}

fn load_ranks(mut src: ResMut<RankSource>, level: Option<Res<LevelInfo>>, mut meshes: ResMut<Assets<Mesh>>) {
    let id = level.map_or(0, |l| l.mission_id);
    if let Some(d) = co_world::maps::level(id) {
        src.level = d.bots.iter().map(|b| (!matches!(b.role.as_str(), "civilian" | "dog")).then_some(b.rank)).collect();
    }
    src.force = std::env::var("CO_GEAR6_RANK").ok();
    src.mesh = meshes.add(Mesh::from(ConicalFrustum { radius_top: 0.96, radius_bottom: 1.0, height: 1.0 }));
}

#[allow(clippy::type_complexity)]
fn rank_of(src: &RankSource, id: u32, rc: Option<&RankC>, unarmed: bool) -> Option<Rank> {
    let i = id.wrapping_sub(100) as usize;
    if unarmed || matches!(src.level.get(i), Some(None)) && rc.is_none() {
        return None;
    }
    match src.force.as_deref() {
        Some("0") => Some(Rank::Recruit),
        Some("1") => Some(Rank::Regular),
        Some("2") => Some(Rank::Elite),
        Some("mix") => Some([Rank::Recruit, Rank::Regular, Rank::Elite][i % 3]),
        _ => rc.map(|r| r.0).or_else(|| src.level.get(i).copied().flatten()).or(Some(Rank::Regular)),
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn attach_bands(
    mut commands: Commands,
    mut src: ResMut<RankSource>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    level: Option<Res<LevelInfo>>,
    new: Query<(Entity, &Actor, &NeedsRig, &ProportionsC), (With<Bot>, Without<RankBands>)>,
    changed: Query<(Entity, &Actor, &NeedsRig, &ProportionsC), (With<RankBands>, Changed<ProportionsC>)>,
    mut have: Query<&mut RankBands>,
    bands: Query<(Entity, &RankBand)>,
    alive: Query<(), With<Actor>>,
) {
    let (mission, year) = level.map_or((0, 1965), |l| (l.mission_id, l.era_year));
    let dress = |a: &Actor, n: &NeedsRig| {
        let (arch, sex, _) = Archetype::derive_cast(n.height, n.build, n.archetype, a.id.0, false);
        wardrobe::outfit_for(arch, sex, mission, year, a.id.0, false)
    };
    for (e, a, n, p) in &changed {
        if let Ok(mut b) = have.get_mut(e) {
            b.mount = p6::arm_mount(&p.0, &dress(a, n));
            b.rest = rest_pose(&p.0);
        }
    }
    for (e, a, n, p) in &new {
        let o = dress(a, n);
        let s = n.skin.to_srgba();
        // Short sleeves: the lower block lies on skin, the upper on cloth. The cloth decides, both blocks look alike.
        let arm = if o.sleeves == wardrobe::Sleeves::Bare { [s.red, s.green, s.blue] } else { o.jacket_rgb };
        let c = p6::rank_rgb(mission, arm);
        let key = c.iter().fold(0u32, |k, v| k << 8 | (v * 255.0) as u32);
        let mat = src
            .mats
            .entry(key)
            .or_insert_with(|| mats.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), unlit: true, ..default() }))
            .clone();
        let mesh = src.mesh.clone();
        let bands = [0, 1].map(|_| [0, 1].map(|_| commands.spawn((Name::new("RankBand"), Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::default(), Visibility::Hidden, RankBand { owner: e }, super::keep::WornBy(e))).id()));
        commands.entity(e).insert(RankBands { bands, mount: p6::arm_mount(&p.0, &o), rest: rest_pose(&p.0) });
    }
    for (b, band) in &bands {
        if alive.get(band.owner).is_err() {
            commands.entity(b).despawn();
        }
    }
}

#[allow(clippy::type_complexity)]
fn place_bands(
    src: Res<RankSource>,
    solids: Res<WorldSolids>,
    fx: Res<CameraFx>,
    time: Res<Time>,
    mut told: Local<bool>,
    actors: Query<(&Actor, &Transform, &RankBands, &ProportionsC, Option<&PoseC>, Option<&RankC>, &InheritedVisibility, Option<&WeaponGrip>), Without<RankBand>>,
    mut bands: Query<(&mut Transform, &mut Visibility), With<RankBand>>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let mut count = [0u32; 3];
    let mut drawn = 0u32;
    let tell = !*told && time.elapsed_secs() > 3.0 && std::env::var_os("CO_GEAR6_LINEUP").is_some();
    *told |= tell;
    for (a, tf, rb, props, pose, rc, vis, grip) in &actors {
        // An unarmed civilian: empty weapon name that was never held.
        let unarmed = rc.is_none() && grip.is_some_and(|g| g.name.is_empty());
        let rank = rank_of(&src, a.id.0, rc, unarmed);
        let n = rank.map_or(0, p6::rank_count);
        if let Some(r) = rank {
            count[r as usize] += 1;
        }
        let (p, world) = match pose {
            Some(pc) if pose_is_valid(&pc.pose) => (&pc.pose, pc.ragdoll),
            _ => (&rb.rest, false),
        };
        let k = props.0.height / 1.8;
        for (arm, (sh, el)) in ARMS.into_iter().enumerate() {
            let (mut s, mut e) = (p.get(sh), p.get(el));
            if world {
                // Same lift as the drawn body (`co_body::settle`), so a fallen man keeps his marks on his sleeve.
                for (q, j) in [(&mut s, sh), (&mut e, el)] {
                    let r = co_body::settle::drawn_radius(j).0 * k;
                    q.y += (solids.ground_height(q.x, q.z, q.y + 0.12) + r - q.y).clamp(0.0, 0.08);
                }
            } else {
                (s, e) = (tf.transform_point(s), tf.transform_point(e));
            }
            let dir = (e - s).normalize_or(Vec3::NEG_Y);
            for (i, (t0, t1)) in p6::RANK_BLOCKS.into_iter().enumerate() {
                let Ok((mut t, mut v)) = bands.get_mut(rb.bands[arm][i]) else { continue };
                let show = i < n && vis.get() && !fx.thermal;
                if tell && a.id.0 >= 700 {
                    let c = s.lerp(e, (t0 + t1) * 0.5);
                    eprintln!("[gear6] slot man {} rank {n} arm {arm} block {i} at {:.3},{:.3},{:.3}", a.id.0 - 700, c.x, c.y, c.z);
                }
                v.set_if_neq(if show { Visibility::Visible } else { Visibility::Hidden });
                if show {
                    drawn += 1;
                    let r = rb.mount.radius(t0) + p6::RANK_PROUD * k;
                    *t = Transform { translation: s.lerp(e, (t0 + t1) * 0.5), rotation: Quat::from_rotation_arc(Vec3::Y, dir), scale: Vec3::new(r, (e - s).length() * (t1 - t0), r) };
                }
            }
        }
    }
    for (k, v) in ["recruit", "regular", "veteran"].iter().zip(count) {
        tel.set(&format!("gear6_rank_{k}"), v as f64);
    }
    tel.set("gear6_rank_bands", drawn as f64);
    tel.set("gear6_rank_us", t0.elapsed().as_secs_f64() * 1e6);
}

/// QA hooks act on the line-up first, then on the nearest bot.
pub fn qa_key(a: &Actor, t: &Transform, p: &Transform) -> f32 {
    t.translation.distance(p.translation) + if (700..710).contains(&a.id.0) { 0.0 } else { 1e4 }
}

/// QA: the line-up's own camera (position, target), seen from `CO_GEAR6_NEAR=<m>` in front of the men or from where the search stood.
#[derive(Resource)]
pub struct Lens(pub Vec3, pub Vec3);

fn lens(l: Res<Lens>, mut cam: ResMut<CameraOverride>) {
    cam.0 = Some(CameraShot { pos: l.0, look_at: l.1, fov_deg: 52.0 });
}

/// QA line-up, see the file header. The guards are real `Bot` actors without a brain: they get weapon, pose and night shading
/// like any other guard.
fn lineup(mut commands: Commands, spawns: Option<Res<SpawnPoints>>, solids: Res<WorldSolids>, level: Option<Res<LevelInfo>>) {
    let Some(dist) = std::env::var("CO_GEAR6_LINEUP").ok().and_then(|v| v.parse::<f32>().ok()) else { return };
    let Some(sp) = spawns else { return };
    let mission = level.map_or(0, |l| l.mission_id);
    // Set dressing has no collider but hides a man all the same.
    let props: Vec<cg::GunBox> = co_world::maps::level(mission)
        .map(|d| d.props.iter().map(|p| cg::GunBox { centre: p.center, rot: Quat::from_euler(EulerRot::YXZ, p.rot.x, p.rot.y, p.rot.z), half: p.size * 0.5 }).collect())
        .unwrap_or_default();
    let free = |a: Vec3, b: Vec3| {
        let (d, len) = ((b - a).normalize(), (b - a).length());
        solids.raycast(&co_core::Ray::new(a, d), len).is_none() && !props.iter().any(|p| p.hit(a, d, len).is_some())
    };
    // Places of the six men seen from `eye` along `dir`; None = something is in the way.
    let place = |eye: Vec3, dir: Vec3| -> Option<[Vec3; 6]> {
        let side = dir.cross(Vec3::Y);
        let mut out = [Vec3::ZERO; 6];
        for (i, o) in out.iter_mut().enumerate() {
            let mut p = eye + dir * dist + side * (i as f32 - 2.5) * 1.05;
            p.y = solids.ground_height(p.x, p.z, eye.y);
            if (eye.y - 1.6 - p.y).abs() > 0.3 || [0.3, 1.0, 1.75].iter().any(|h| !free(eye, p + Vec3::Y * *h)) || !free(p + Vec3::Y * 1.0 - side * 0.5, p + Vec3::Y * 1.0 + side * 0.5) {
                return None;
            }
            *o = p;
        }
        Some(out)
    };
    let mut found = None;
    // Around the spawn first, then around every guard's post.
    let posts = co_world::maps::level(mission).map(|d| d.bots.iter().map(|b| b.pos).collect::<Vec<_>>()).unwrap_or_default();
    let centres = std::iter::once((sp.player, 14)).chain(posts.into_iter().map(|p| (p, 5)));
    'search: for (ring, centre) in centres.flat_map(|(c, n)| (0..n).map(move |r| (r, c))) {
        for k in 0..(1 + ring * 6) {
            let a = k as f32 / (1 + ring * 6) as f32 * std::f32::consts::TAU;
            let mut eye = centre + Vec3::new(a.cos(), 0.0, a.sin()) * ring as f32 * 2.0;
            eye.y = solids.ground_height(eye.x, eye.z, centre.y + 1.0) + 1.6;
            for d in 0..24 {
                // Into the level first, then to either side of it.
                let b = sp.player_yaw + ((d + 1) / 2) as f32 * if d % 2 == 0 { 1.0 } else { -1.0 } * std::f32::consts::TAU / 24.0;
                let dir = Quat::from_rotation_y(b) * Vec3::NEG_Z;
                if let Some(p) = place(eye, dir) {
                    found = Some((eye, dir, p));
                    break 'search;
                }
            }
        }
    }
    let Some((eye, dir, places)) = found else {
        eprintln!("[gear6] lineup M{mission}: NO clear {dist} m view near the spawn");
        return;
    };
    let look = eye + dir * dist - Vec3::Y * 0.55;
    eprintln!("[gear6] lineup M{mission} cam {:.2},{:.2},{:.2} look {:.2},{:.2},{:.2}", eye.x, eye.y, eye.z, look.x, look.y, look.z);
    let near = std::env::var("CO_GEAR6_NEAR").ok().and_then(|v| v.parse::<f32>().ok());
    commands.insert_resource(Lens(near.map_or(eye, |n| look - dir * n + Vec3::Y * 0.75), look));
    // `CO_GEAR6_SHUFFLE=<n>`: ranks in an order the reader of the picture does not know (key: the `slot man` lines).
    let shuffle = std::env::var("CO_GEAR6_SHUFFLE").ok().and_then(|v| v.parse::<u32>().ok());
    let weapon = co_combat::by_id("ar762").map_or("", |d| d.name);
    for (i, pos) in places.into_iter().enumerate() {
        // Front: facing the lens. Side: a quarter turn.
        let to = if i < 3 { -dir } else { dir.cross(Vec3::Y) };
        let yaw = (-to.x).atan2(-to.z);
        commands.spawn((
            Name::new(format!("Gear6Lineup{i}")),
            Bot,
            Actor { id: co_core::EntityId(700 + i as u32), team: 1 },
            RankC([Rank::Recruit, Rank::Regular, Rank::Elite][shuffle.map_or(i, |n| (co_core::Rng::new(((n * 97 + mission) * 7 + i as u32) as _).f32() * 2.999) as usize) % 3]),
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
            Kinematics { body_yaw: yaw, grounded: true, foot_contact: 1.0, balance: 1.0, ..default() },
            AimState { yaw, ..default() },
            Health::default(),
            Stress::default(),
            WeaponGrip { held: true, name: weapon.to_string(), ..default() },
            NeedsRig { height: 1.78, build: 0.5, archetype: Some((Archetype::Guard, co_body::Sex::Male)), ..default() },
        ));
    }
}
