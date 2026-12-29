//! Wave 6, lane GEAR, row H2: hats, worn and blown off. Rules, flight and lining: `co_body::props6::hat`.
//!
//! * The hat on a head is a piece of the rig. When the wind at the hat (`Environment`, x 0.4 behind a solid within 4 m
//!   upwind) passes its lift speed, that same piece (mesh, paint, night shading) moves from the man to a `LooseHat` entity.
//! * One loose hat at a time, three per mission. A bare head means nothing (CRITIC-12): the rank stays on the arm.
//! * Contract for BRAIN: `LooseHat { owner, at_rest }` with its `Transform` on the floor. Insert `WearHat` on the hat entity and
//!   it goes back on its owner's head.
//! * QA: `CO_GEAR6_GUST=<s>[,m/s]` = a 3 s gust at that time, everywhere, from the player's back (default 19 m/s).
//! * Telemetry: `gear6_hats_worn`, `gear6_hats_off`, `gear6_hats_back`, `gear6_hat_rest`, `gear6_hat_trip_m`, `gear6_hat_wind`.
use super::rig::RigAssets;
use crate::state::*;
use bevy::prelude::*;
use co_body::props6::hat::{brim, lift_ms, lining, opening, HatBody, SHELTER_K, SHELTER_M};
use co_body::{wardrobe, Archetype, Headgear};

pub struct HatsPlugin;

impl Plugin for HatsPlugin {
    fn build(&self, app: &mut App) {
        if w6_off("H2") {
            return;
        }
        app.init_resource::<HatCount>().add_systems(Update, (know_hats, blow, fly, put_back).chain().in_set(CoSet::Rig));
    }
}

pub const PER_MISSION: u32 = 3;

/// A hat away from its head. Writer: GEAR.
#[derive(Component, Clone, Copy, Debug)]
#[allow(dead_code)] // `owner` and `at_rest` are for BRAIN
pub struct LooseHat {
    pub owner: Entity,
    pub at_rest: bool,
}

/// BRAIN: put this `LooseHat` back on.
#[derive(Component)]
pub struct WearHat;

/// On a bot whose hat can fly.
#[derive(Component)]
pub struct Hat {
    pub kind: Headgear,
    lift: f32,
    pub pieces: Vec<Entity>,
    pub on: bool,
}

/// On a bot already looked at.
#[derive(Component)]
struct HatKnown;

#[derive(Component)]
struct Flight(HatBody);

#[derive(Component)]
struct Lining;

#[derive(Resource, Default)]
struct HatCount {
    off: u32,
    back: u32,
}

#[allow(clippy::type_complexity)]
fn know_hats(
    mut commands: Commands,
    assets: Option<Res<RigAssets>>,
    level: Option<Res<LevelInfo>>,
    q: Query<(Entity, &Actor, &NeedsRig, &Children), (With<Bot>, Without<HatKnown>)>,
    meshes: Query<&Mesh3d>,
) {
    let Some(a) = assets else { return };
    let (mission, year) = level.map_or((0, 1965), |l| (l.mission_id, l.era_year));
    for (e, actor, n, kids) in &q {
        let (arch, sex, _) = Archetype::derive_cast(n.height, n.build, n.archetype, actor.id.0, false);
        let kind = wardrobe::outfit_for(arch, sex, mission, year, actor.id.0, false).headgear;
        commands.entity(e).insert(HatKnown);
        let (Some(lift), Some(want)) = (lift_ms(kind), a.headgear.get(&kind)) else { continue };
        let pieces: Vec<Entity> = kids.iter().filter(|k| meshes.get(*k).is_ok_and(|m| m.0 == *want || m.0 == a.cap_band)).collect();
        if !pieces.is_empty() {
            commands.entity(e).insert(Hat { kind, lift, pieces, on: true });
        }
    }
}

/// (start, speed) of the QA gust.
fn qa_gust() -> Option<(f32, f32)> {
    static G: std::sync::OnceLock<Option<(f32, f32)>> = std::sync::OnceLock::new();
    *G.get_or_init(|| {
        let v = std::env::var("CO_GEAR6_GUST").ok()?;
        let mut it = v.split(',').map(|x| x.parse::<f32>().ok());
        Some((it.next()??, it.next().flatten().unwrap_or(19.0)))
    })
}

fn wind(env: &Environment, now: f32, back: Vec3, pos: Vec3) -> Vec3 {
    if let Some((t, sp)) = qa_gust() {
        let u = (now - t) / 3.0;
        if (0.0..=1.0).contains(&u) {
            return back * (sp * 0.5 * (1.0 - (std::f32::consts::TAU * u).cos()));
        }
    }
    env.wind_at(pos)
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn blow(
    mut commands: Commands,
    time: Res<Time>,
    env: Res<Environment>,
    solids: Res<WorldSolids>,
    mut count: ResMut<HatCount>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    player: Query<&Transform, With<Player>>,
    mut men: Query<(Entity, &Actor, &mut Hat, &Health), Without<Player>>,
    loose: Query<(), With<LooseHat>>,
    at: Query<(&GlobalTransform, &Transform), Without<Player>>,
    mut tel: ResMut<Telemetry>,
) {
    let now = time.elapsed_secs();
    let back = player.single().map_or(Vec3::NEG_Z, |t| t.rotation * Vec3::NEG_Z);
    let (mut worn, mut top) = (0u32, 0.0f32);
    let mut free = loose.is_empty() && count.off < PER_MISSION;
    for (e, actor, mut hat, hp) in &mut men {
        worn += hat.on as u32;
        // QA: with a line-up on stage, only its men lose hats.
        if qa_gust().is_some() && actor.id.0 < 700 && std::env::var_os("CO_GEAR6_LINEUP").is_some() {
            continue;
        }
        if !hat.on || !free || !hp.alive {
            continue;
        }
        let Ok((g, _)) = at.get(hat.pieces[0]) else { continue };
        let (scale, rot, head) = g.to_scale_rotation_translation();
        let (y, _) = opening(hat.kind);
        let pos = head + rot * Vec3::new(0.0, y, 0.0) * scale;
        let mut w = wind(&env, now, back, pos);
        let speed = w.length();
        top = top.max(speed);
        // The ray for shelter only when the wind could do it.
        if speed < hat.lift {
            continue;
        }
        if solids.raycast(&co_core::Ray::new(pos, -w / speed), SHELTER_M).is_some() {
            w *= SHELTER_K;
        }
        if w.length() < hat.lift {
            continue;
        }
        let body = HatBody::new(pos, rot, brim(hat.kind), w, actor.id.0);
        let root = commands
            .spawn((Name::new("LooseHat"), LooseHat { owner: e, at_rest: false }, Flight(body), Transform::from_translation(pos).with_rotation(rot), Visibility::Visible))
            .id();
        let seat = Transform { translation: Vec3::new(0.0, -y, 0.0) * scale, scale, ..default() };
        for p in &hat.pieces {
            commands.entity(*p).insert((ChildOf(root), seat));
        }
        for p in lining(hat.kind) {
            let mat = mats.add(StandardMaterial { base_color: Color::srgb(p.rgb[0], p.rgb[1], p.rgb[2]), perceptual_roughness: 0.95, ..default() });
            commands.spawn((Mesh3d(meshes.add(super::gear::knife::to_mesh(&p))), MeshMaterial3d(mat), seat, Lining, ChildOf(root)));
        }
        hat.on = false;
        count.off += 1;
        free = false;
    }
    tel.set("gear6_hats_worn", worn as f64);
    tel.set("gear6_hats_off", count.off as f64);
    tel.set("gear6_hat_wind", top as f64);
}

#[allow(clippy::type_complexity)]
fn fly(time: Res<Time>, env: Res<Environment>, solids: Res<WorldSolids>, player: Query<&Transform, (With<Player>, Without<LooseHat>)>, mut q: Query<(&mut LooseHat, &mut Flight, &mut Transform)>, mut tel: ResMut<Telemetry>) {
    let back = player.single().map_or(Vec3::NEG_Z, |t| t.rotation * Vec3::NEG_Z);
    for (mut hat, mut f, mut t) in &mut q {
        let b = &mut f.0;
        if b.resting {
            continue;
        }
        let w = wind(&env, time.elapsed_secs(), back, b.pos);
        let ground = solids.ground_height(b.pos.x, b.pos.z, b.pos.y + 0.05);
        b.step(time.delta_secs(), w, ground, |p, d, r| solids.raycast(&co_core::Ray::new(p, d), r).map(|h| h.1.normal_enter));
        (t.translation, t.rotation) = (b.pos, b.rot);
        hat.at_rest = b.resting;
        tel.set("gear6_hat_trip_m", (b.pos - b.from).with_y(0.0).length() as f64);
        tel.set("gear6_hat_rest", b.resting as u8 as f64);
        for (k, v) in [("gear6_hat_x", b.pos.x), ("gear6_hat_y", b.pos.y), ("gear6_hat_z", b.pos.z)] {
            tel.set(k, v as f64);
        }
    }
}

#[allow(clippy::type_complexity)]
fn put_back(mut commands: Commands, mut count: ResMut<HatCount>, q: Query<(Entity, &LooseHat), With<WearHat>>, mut men: Query<&mut Hat>, mut tel: ResMut<Telemetry>) {
    for (e, l) in &q {
        if let Ok(mut hat) = men.get_mut(l.owner) {
            for p in &hat.pieces {
                commands.entity(*p).insert(ChildOf(l.owner));
            }
            hat.on = true;
            count.back += 1;
            tel.set("gear6_hats_back", count.back as f64);
        }
        // The lining goes with the entity; the rig's pieces have left it.
        commands.entity(e).despawn();
    }
}
