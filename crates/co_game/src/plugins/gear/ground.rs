//! Wave 6 GEAR, row E3: guns as things in the world.
//!
//! * `WeaponBox` on every armed actor = the hit box of the gun in his hands (`cg::GunBox`: model bounds + 3 cm), written in
//!   CoSet::Rig after the gun is placed. `on` = false while nothing is in the hands. Reader: ARMS (bullets test it before the body).
//! * `Disarmed` (writer ARMS) -> the gun leaves the hands, flies, bounces off walls, comes to rest as a `GroundWeapon`.
//!   A dead man's gun becomes one too. `broken` guns are bent and split open (MIL-14).
//! * A disarmed bot has an EMPTY `WeaponGrip.name` and `held` = false. Whoever arms him again writes the display name into
//!   `WeaponGrip.name` and despawns the `GroundWeapon` entity (its model is a child and goes with it).
//! * `GroundWeapon.rounds` = a full magazine; whoever knows better may write it. At most 24 lie around, oldest free one goes first.
//! * QA: `CO_GEAR6_DISARM=<s>[,broken]` shoots the gun out of the nearest bot's hands after s seconds.
//! * Telemetry: `gear6_ground`, `gear6_ground_rest`, `gear6_ground_broken`, `gear6_disarmed`, `gear6_boxes`, `gear6_ground_us`.
use super::*;

/// The gun in an actor's hands as a target.
#[derive(Component, Clone, Copy, Debug, Default)]
#[allow(dead_code)] // reader: ARMS (E3)
pub struct WeaponBox {
    pub on: bool,
    pub shape: cg::GunBox,
}

/// On an actor whose gun was taken: the hand item stays hidden until a new name appears in his `WeaponGrip`.
#[derive(Component)]
pub struct EmptyHands;

/// Flight of a `GroundWeapon`. The entity stands at the gun's CENTRE.
#[derive(Component)]
struct Falling(DropBody);

const KEEP: usize = 24;
/// Half thickness of a gun lying on its side.
const HALF: f32 = 0.025;

pub fn plugin(app: &mut App) {
    if w6_off("E3") {
        return;
    }
    app.add_systems(PostStartup, build_broken)
        .add_systems(Update, (qa_disarm, take_guns, rearm).chain().in_set(CoSet::Movement).after(super::attach_gear).before(super::write_grips))
        .add_systems(Update, (dead_mens_guns, fly, boxes).chain().in_set(CoSet::Rig).after(super::place_gear));
}

/// Bent twin of every gun mesh group, by model index.
#[derive(Resource)]
struct Broken(Vec<[Option<Handle<Mesh>>; 3]>, Vec<Handle<Mesh>>);

fn build_broken(mut commands: Commands, a: Option<Res<GearAssets>>, mut meshes: ResMut<Assets<Mesh>>) {
    let Some(a) = a else { return };
    let v = a.models.iter().map(|m| {
        let spec = cg::broken_spec(&m.spec);
        [PartMat::Metal, PartMat::Furniture, PartMat::Accent].map(|g| group_mesh(&spec, g).map(|x| meshes.add(x)))
    });
    let v = v.collect();
    // Wave 8 (G1): the drawn gun, cut through.
    let v8 = a.models.iter().filter(|m| !m.looks.is_empty()).map(|m| meshes.add(super::work::broken(&m.spec))).collect();
    commands.insert_resource(Broken(v, v8));
}

/// Put gun `model` into the world. `place` = butt and rotation, as everywhere in GEAR.
#[allow(clippy::too_many_arguments)]
fn throw(commands: &mut Commands, a: &GearAssets, bent: &Broken, model: usize, look: usize, broken: bool, place: (Vec3, Quat), vel: Vec3, spin: Vec3) {
    let m = &a.models[model];
    let half = Vec3::new(0.0, 0.0, -m.spec.length * 0.5);
    let centre = place.0 + place.1 * half;
    let mags = cc::weapons::by_id(m.id).map_or(0, |d| d.mag);
    let gun = GroundWeapon { weapon: m.id.to_string(), rounds: if broken { 0 } else { mags }, at_rest: false, broken, claimed_by: None };
    let root = commands
        .spawn((Name::new("GroundWeapon"), gun, Falling(DropBody::new(centre, place.1, vel, spin)), Transform::from_translation(centre).with_rotation(place.1), Visibility::Visible))
        .id();
    if let Some(l) = m.looks.get(look) {
        let mesh = if broken { bent.1[model].clone() } else { l.whole.clone() };
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(a.paint.clone()), Transform::from_translation(-half), ChildOf(root)));
        return;
    }
    let groups = if broken { &bent.0[model] } else { &m.meshes };
    for (g, mat) in [(0, a.metal.clone()), (1, a.furn[m.furn].clone()), (2, a.accent.clone())] {
        if let Some(mesh) = &groups[g] {
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat), Transform::from_translation(-half), ChildOf(root)));
        }
    }
}

#[allow(clippy::type_complexity)]
fn take_guns(
    mut commands: Commands,
    mut ev: EventReader<Disarmed>,
    a: Option<Res<GearAssets>>,
    bent: Option<Res<Broken>>,
    mut q: Query<(Entity, &Actor, &Gear, &mut WeaponGrip), (Without<EmptyHands>, Without<Player>)>,
    items: Query<&Transform, With<GearItem>>,
    mut tel: ResMut<Telemetry>,
    mut n: Local<u32>,
) {
    let (Some(a), Some(bent)) = (a, bent) else { return };
    for d in ev.read() {
        let Some((e, _, gear, mut grip)) = q.iter_mut().find(|(_, x, ..)| x.id == d.victim) else { continue };
        if !grip.held {
            continue;
        }
        let place = items.get(gear.hand).map_or((d.pos, Quat::IDENTITY), |t| (t.translation, t.rotation));
        // 1.5 to 3 m away from the shooter, up first so that the eye can follow it (MIL-14).
        let flat = Vec3::new(d.dir.x, 0.0, d.dir.z).normalize_or(Vec3::NEG_Z);
        let side = flat.cross(Vec3::Y);
        let k = (d.victim.0 as f32 * 1.7).sin();
        throw(&mut commands, &a, &bent, gear.current, super::work::look_of(d.victim.0, false), d.broken, place, flat * 2.3 + side * 0.9 * k + Vec3::Y * 2.6, Vec3::Y * 9.0 + side * 5.0);
        grip.name.clear();
        grip.held = false;
        commands.entity(e).insert(EmptyHands);
        *n += 1;
        tel.set("gear6_disarmed", *n as f64);
    }
}

/// A name in the grip again = he has a gun again. Not for the dead: they keep the name of the gun they dropped.
fn rearm(mut commands: Commands, q: Query<(Entity, &WeaponGrip, &Health), With<EmptyHands>>) {
    for (e, g, hp) in &q {
        if hp.alive && !g.name.is_empty() {
            commands.entity(e).remove::<EmptyHands>();
        }
    }
}

/// The gun of a dead man: `place_gear` starts the fall; from then on it is a `GroundWeapon` and his hand item is hidden.
#[allow(clippy::type_complexity)]
fn dead_mens_guns(mut commands: Commands, a: Option<Res<GearAssets>>, bent: Option<Res<Broken>>, q: Query<(Entity, &Actor, &Gear, &Health), (Without<EmptyHands>, Without<Player>)>, items: Query<&Transform, With<GearItem>>) {
    let (Some(a), Some(bent)) = (a, bent) else { return };
    for (e, actor, gear, hp) in &q {
        let (false, Some(d)) = (hp.alive, &gear.drop) else { continue };
        let Ok(t) = items.get(gear.hand) else { continue };
        throw(&mut commands, &a, &bent, gear.current, super::work::look_of(actor.id.0, false), false, (t.translation, t.rotation), d.vel, d.spin);
        commands.entity(e).insert(EmptyHands);
    }
}

fn fly(mut commands: Commands, time: Res<Time>, solids: Res<WorldSolids>, mut q: Query<(Entity, &mut GroundWeapon, &mut Falling, &mut Transform)>, mut tel: ResMut<Telemetry>) {
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs().min(0.1);
    let (mut rest, mut broken, mut n) = (0, 0, 0);
    let mut oldest: Option<(f32, Entity)> = None;
    for (e, mut g, mut f, mut t) in &mut q {
        n += 1;
        broken += g.broken as u32;
        let d = &mut f.0;
        if !d.resting {
            // Walls: ahead of the centre by the step plus a hand; what is hit throws it back, weakly.
            let flat = Vec3::new(d.vel.x, 0.0, d.vel.z);
            let sp = flat.length();
            if sp > 0.05 {
                if let Some((_, h)) = solids.raycast(&co_core::Ray::new(d.pos, flat / sp), sp * dt + 0.12) {
                    let nrm = Vec3::new(h.normal_enter.x, 0.0, h.normal_enter.z).normalize_or(-flat / sp);
                    d.vel -= nrm * d.vel.dot(nrm).min(0.0) * 1.3;
                }
            }
            let ground = solids.ground_height(d.pos.x, d.pos.z, d.pos.y + 0.05);
            d.step(dt, ground, HALF);
            (t.translation, t.rotation) = (d.pos, d.rot);
        } else {
            d.age += dt;
        }
        if d.resting != g.at_rest {
            g.at_rest = d.resting;
        }
        rest += d.resting as u32;
        if g.claimed_by.is_none() && oldest.is_none_or(|(a, _)| d.age > a) {
            oldest = Some((d.age, e));
        }
    }
    if let (true, Some((_, e))) = (n > KEEP, oldest) {
        commands.entity(e).despawn();
    }
    tel.set("gear6_ground", n as f64);
    tel.set("gear6_ground_rest", rest as f64);
    tel.set("gear6_ground_broken", broken as f64);
    tel.set("gear6_ground_us", t0.elapsed().as_secs_f64() * 1e6);
}

#[allow(clippy::type_complexity)]
fn boxes(mut commands: Commands, a: Option<Res<GearAssets>>, mut q: Query<(Entity, &Gear, &WeaponGrip, Option<&mut WeaponBox>, Has<EmptyHands>)>, items: Query<&Transform, With<GearItem>>, mut tel: ResMut<Telemetry>) {
    let Some(a) = a else { return };
    let mut n = 0;
    for (e, gear, grip, wb, empty) in &mut q {
        let on = grip.held && !empty;
        let shape = items.get(gear.hand).map_or(cg::GunBox::default(), |t| cg::GunBox::of(&a.models[gear.current].spec, (t.translation, t.rotation)));
        n += on as u32;
        match wb {
            Some(mut w) => *w = WeaponBox { on, shape },
            None => {
                commands.entity(e).insert(WeaponBox { on, shape });
            }
        }
    }
    tel.set("gear6_boxes", n as f64);
}

#[allow(clippy::type_complexity)]
fn qa_disarm(time: Res<Time>, mut done: Local<bool>, mut out: EventWriter<Disarmed>, player: Query<&Transform, With<Player>>, bots: Query<(&Actor, &Transform, &WeaponGrip, &Health), (With<Bot>, Without<Player>)>) {
    if *done {
        return;
    }
    let Ok(v) = std::env::var("CO_GEAR6_DISARM") else {
        *done = true;
        return;
    };
    let mut it = v.split(',');
    let at = it.next().and_then(|x| x.parse::<f32>().ok()).unwrap_or(3.0);
    let (true, Ok(p)) = (time.elapsed_secs() >= at, player.single()) else { return };
    let near = bots.iter().filter(|(_, _, g, h)| g.held && h.alive).min_by(|a, b| super::rank::qa_key(a.0, a.1, p).total_cmp(&super::rank::qa_key(b.0, b.1, p)));
    if let Some((a, t, g, _)) = near {
        *done = true;
        eprintln!("[gear6] disarm {} ({}) at {:.2},{:.2},{:.2}", a.id.0, g.name, t.translation.x, t.translation.y, t.translation.z);
        out.write(Disarmed { victim: a.id, by: co_core::EntityId(1), pos: t.translation + Vec3::Y * 1.2, dir: (t.translation - p.translation).normalize_or(Vec3::NEG_Z), weapon: String::new(), broken: it.next() == Some("broken") });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// The real systems in their real order, without a window.
    fn stage() -> (World, Schedule, Entity) {
        let mut w = World::new();
        w.init_resource::<Assets<Mesh>>();
        w.init_resource::<Assets<StandardMaterial>>();
        w.init_resource::<Telemetry>();
        w.init_resource::<WorldSolids>();
        w.init_resource::<Time>();
        w.init_resource::<GearCost>();
        w.init_resource::<Events<Disarmed>>();
        let mut start = Schedule::default();
        start.add_systems((init_gear_assets, build_broken).chain());
        start.run(&mut w);
        let man = w
            .spawn((
                Actor { id: co_core::EntityId(100), team: 1 },
                Bot,
                Transform::from_xyz(0.0, 0.0, -6.0),
                Health::default(),
                ProportionsC(Proportions::default()),
                WeaponGrip { held: true, name: cc::by_id("ar762").unwrap().name.to_string(), ..default() },
            ))
            .id();
        let mut s = Schedule::default();
        s.add_systems((attach_gear, take_guns, rearm, write_grips, place_gear, dead_mens_guns, fly, boxes).chain());
        (w, s, man)
    }

    fn run(w: &mut World, s: &mut Schedule, n: usize) {
        for _ in 0..n {
            w.resource_mut::<Time>().advance_by(Duration::from_millis(16));
            s.run(w);
            w.resource_mut::<Events<Disarmed>>().update();
        }
    }

    #[test]
    fn a_gun_shot_out_of_a_hand_lands_and_he_can_be_armed_again() {
        let (mut w, mut s, man) = stage();
        run(&mut w, &mut s, 3);
        let b = *w.get::<WeaponBox>(man).unwrap();
        assert!(b.on && b.shape.half.z > 0.4, "{b:?}");
        // A shot along +Z's opposite, through the middle of the gun, finds it.
        assert!(b.shape.hit(b.shape.centre + Vec3::Z * 8.0, Vec3::NEG_Z, 20.0).is_some());
        w.send_event(Disarmed { victim: co_core::EntityId(100), by: co_core::EntityId(1), pos: Vec3::ZERO, dir: Vec3::NEG_Z, weapon: "ar762".into(), broken: true });
        run(&mut w, &mut s, 2);
        let grip = w.get::<WeaponGrip>(man).unwrap();
        assert!(!grip.held && grip.name.is_empty() && !w.get::<WeaponBox>(man).unwrap().on);
        run(&mut w, &mut s, 200);
        let (e, g, t) = w.query::<(Entity, &GroundWeapon, &Transform)>().single(&w).map(|(e, g, t)| (e, g.clone(), *t)).unwrap();
        assert!(g.at_rest && g.broken && g.rounds == 0 && g.weapon == "ar762", "{g:?}");
        let trip = Vec3::new(t.translation.x, 0.0, t.translation.z + 6.0).length();
        assert!((1.0..=3.5).contains(&trip) && t.translation.y < 0.05, "flew {trip} m, lies at {}", t.translation);
        println!("flew {trip:.2} m");
        // Somebody hands him a pistol.
        w.despawn(e);
        w.get_mut::<WeaponGrip>(man).unwrap().name = cc::by_id("p9").unwrap().name.to_string();
        run(&mut w, &mut s, 2);
        assert!(w.get::<WeaponGrip>(man).unwrap().held && w.get::<WeaponBox>(man).unwrap().on);
        assert!(w.get::<WeaponGrip>(man).unwrap().length_m < 0.3, "the model in his hands is the pistol");
    }

    #[test]
    fn a_dead_man_leaves_exactly_one_gun() {
        let (mut w, mut s, man) = stage();
        run(&mut w, &mut s, 3);
        w.get_mut::<Health>(man).unwrap().alive = false;
        run(&mut w, &mut s, 250);
        let guns: Vec<GroundWeapon> = w.query::<&GroundWeapon>().iter(&w).cloned().collect();
        assert_eq!(guns.len(), 1);
        assert!(guns[0].at_rest && !guns[0].broken && guns[0].rounds > 0, "{:?}", guns[0]);
    }
}
