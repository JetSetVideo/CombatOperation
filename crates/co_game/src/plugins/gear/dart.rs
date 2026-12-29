//! Wave 6 GEAR, row E6: the syringe that stays in a man (MIL-15: whoever finds it starts to search). Model:
//! `co_body::props6::dart`. On `Sedated` it is planted on the part that was hit, on the side the shot came from, and follows
//! that part, through sleep and fall. The red tuft is a printed colour: the page shows who has been hit.
//! QA: `CO_GEAR6_DART=<s>` plants one in the nearest bot's left thigh (the gun hides the chest). Telemetry: `gear6_darts`.
use super::*;
use co_body::props6::dart::dart;

pub fn plugin(app: &mut App) {
    if w6_off("E6") {
        return;
    }
    app.add_systems(Update, (qa, plant.after(qa), follow.after(plant)).in_set(CoSet::Rig).after(super::place_gear));
}

#[derive(Component)]
struct Stuck {
    victim: Entity,
    part: usize,
    /// Direction out of the body, world. Carried along: with the man's turn, then with the small tilt of the limb since the
    /// last frame. (A frame built from the capsule's axis alone flips on every sway of a limb that points down.)
    out: Vec3,
    limb: Vec3,
    man: Quat,
}

const KEEP: usize = 8;

/// Direction along a hit capsule.
fn axis(c: &co_core::Capsule) -> Vec3 {
    (c.b - c.a).normalize_or(Vec3::Y)
}

#[allow(clippy::type_complexity)]
fn plant(
    mut commands: Commands,
    mut ev: EventReader<Sedated>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    actors: Query<(Entity, &Actor, &Transform, Option<&HitboxSet>)>,
    old: Query<Entity, With<Stuck>>,
    lens: Option<Res<super::rank::Lens>>,
) {
    for s in ev.read() {
        let Some((e, _, tf, Some(hb))) = actors.iter().find(|(_, a, ..)| a.id == s.victim) else { continue };
        let Some((_, c)) = hb.parts.get(s.part.index()) else { continue };
        let from = actors.iter().find(|(_, a, ..)| a.id == s.by).map_or(c.a + Vec3::Z, |(_, _, t, _)| t.translation + Vec3::Y * 1.45);
        // QA line-up: the shot comes from the lens, or nobody would see the dart.
        let from = lens.as_ref().map_or(from, |l| l.0);
        let limb = axis(c);
        // Square to the limb, so the needle stands in the cloth and not along it.
        let d = from - (c.a + c.b) * 0.5;
        let flat = (d - limb * d.dot(limb)).normalize_or(limb.any_orthonormal_vector());
        // Tail a little up: it came down the end of its arc.
        let out = (flat + Vec3::Y * 0.15).normalize();
        if let (true, Some(first)) = (old.iter().count() >= KEEP, old.iter().next()) {
            commands.entity(first).despawn();
        }
        let root = commands.spawn((Name::new("GearItem"), Stuck { victim: e, part: s.part.index(), out, limb, man: tf.rotation }, super::keep::WornBy(e), Transform::default(), Visibility::Hidden)).id();
        for (i, p) in dart().iter().enumerate() {
            let mat = mats.add(StandardMaterial { base_color: Color::srgb(p.rgb[0], p.rgb[1], p.rgb[2]), unlit: i == 2, ..default() });
            commands.spawn((Mesh3d(meshes.add(super::knife::to_mesh(p))), MeshMaterial3d(mat), Transform::default(), ChildOf(root)));
        }
    }
}

fn follow(mut commands: Commands, men: Query<(&HitboxSet, &Transform), Without<Stuck>>, mut q: Query<(Entity, &mut Stuck, &mut Transform, &mut Visibility)>, mut tel: ResMut<Telemetry>) {
    let mut n = 0;
    for (e, mut s, mut t, mut v) in &mut q {
        let Ok((hb, man)) = men.get(s.victim) else {
            commands.entity(e).despawn();
            continue;
        };
        let Some((_, c)) = hb.parts.get(s.part) else { continue };
        let turn = man.rotation * s.man.inverse();
        let limb = axis(c);
        let out = (Quat::from_rotation_arc((turn * s.limb).normalize(), limb) * turn * s.out).normalize_or(Vec3::Y);
        (s.out, s.limb, s.man) = (out, limb, man.rotation);
        let mid = (c.a + c.b) * 0.5;
        // Tail (+Z) out of the body.
        *t = Transform { translation: mid + out * c.radius, rotation: cg::look_rot(-out, Vec3::Y), scale: Vec3::splat(1.0) };
        v.set_if_neq(Visibility::Visible);
        n += 1;
    }
    tel.set("gear6_darts", n as f64);
}

#[allow(clippy::type_complexity)]
fn qa(time: Res<Time>, mut done: Local<bool>, mut out: EventWriter<Sedated>, player: Query<(&Actor, &Transform), With<Player>>, bots: Query<(&Actor, &Transform, &Health), (With<Bot>, Without<Player>)>) {
    if *done {
        return;
    }
    let Some(at) = std::env::var("CO_GEAR6_DART").ok().and_then(|v| v.parse::<f32>().ok()) else {
        *done = true;
        return;
    };
    let (true, Ok((pa, p))) = (time.elapsed_secs() >= at, player.single()) else { return };
    let near = bots.iter().filter(|b| b.2.alive).min_by(|a, b| super::rank::qa_key(a.0, a.1, p).total_cmp(&super::rank::qa_key(b.0, b.1, p)));
    if let Some((a, ..)) = near {
        *done = true;
        out.write(Sedated { victim: a.id, by: pa.id, part: co_core::BodyPart::UpperLegFrontL, seconds_to_sleep: f32::INFINITY });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A leg's capsule points DOWN. It sways, the man turns, falls: the tuft must stay on the side that was hit.
    #[test]
    fn a_dart_in_a_thigh_stays_on_its_side() {
        let mut w = World::new();
        w.init_resource::<Assets<Mesh>>();
        w.init_resource::<Assets<StandardMaterial>>();
        w.init_resource::<Telemetry>();
        w.init_resource::<Events<Sedated>>();
        w.spawn((Actor { id: co_core::EntityId(1), team: 0 }, Transform::from_xyz(0.0, 0.0, 9.0)));
        let part = co_core::BodyPart::UpperLegFrontL;
        let at = |rot: Quat| {
            let c = co_core::Capsule { a: rot * Vec3::new(-0.1, 0.9, 0.0), b: rot * Vec3::new(-0.1, 0.5, 0.0), radius: 0.08 };
            HitboxSet { parts: co_core::BodyPart::ALL.iter().map(|p| (*p, c)).collect() }
        };
        let man = w.spawn((Actor { id: co_core::EntityId(100), team: 1 }, Transform::default(), at(Quat::IDENTITY))).id();
        let mut s = Schedule::default();
        s.add_systems((plant, follow).chain());
        w.send_event(Sedated { victim: co_core::EntityId(100), by: co_core::EntityId(1), part, seconds_to_sleep: 8.0 });
        s.run(&mut w);
        let mut tuft = |w: &mut World| w.query::<(&Stuck, &Transform)>().single(w).map(|(_, t)| t.rotation * Vec3::Z).unwrap();
        assert!(tuft(&mut w).z > 0.9);
        for k in 0..60 {
            let t = k as f32 * 0.4;
            *w.get_mut::<HitboxSet>(man).unwrap() = at(Quat::from_euler(EulerRot::XYZ, 0.04 * t.sin(), 0.0, 0.04 * (t * 1.7).cos()));
            s.run(&mut w);
            assert!(tuft(&mut w).z > 0.9, "sway step {k}: {}", tuft(&mut w));
        }
        // A quarter turn to his left takes the front of the thigh from +Z to +X.
        for k in 0..=30 {
            let q = Quat::from_rotation_y(k as f32 / 30.0 * std::f32::consts::FRAC_PI_2);
            w.get_mut::<Transform>(man).unwrap().rotation = q;
            *w.get_mut::<HitboxSet>(man).unwrap() = at(q);
            s.run(&mut w);
        }
        assert!(tuft(&mut w).x > 0.9, "turned: {}", tuft(&mut w));
        // He falls on his back, face (now +X) up.
        let q = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        for k in 0..=30 {
            *w.get_mut::<HitboxSet>(man).unwrap() = at(Quat::from_rotation_z(k as f32 / 30.0 * std::f32::consts::FRAC_PI_2) * q);
            s.run(&mut w);
        }
        assert!(tuft(&mut w).y > 0.9, "on his back: {}", tuft(&mut w));
    }

    #[test]
    fn the_syringe_stands_in_the_chest_on_the_shooters_side_and_goes_with_the_man() {
        let mut w = World::new();
        w.init_resource::<Assets<Mesh>>();
        w.init_resource::<Assets<StandardMaterial>>();
        w.init_resource::<Telemetry>();
        w.init_resource::<Events<Sedated>>();
        w.spawn((Actor { id: co_core::EntityId(1), team: 0 }, Transform::from_xyz(0.0, 0.0, 9.0)));
        let mut hb = HitboxSet::default();
        let chest = co_core::BodyPart::Chest;
        while hb.parts.len() < co_core::BodyPart::ALL.len() {
            let p = co_core::BodyPart::ALL[hb.parts.len()];
            hb.parts.push((p, co_core::Capsule { a: Vec3::new(0.0, 1.2, 0.0), b: Vec3::new(0.0, 1.45, 0.0), radius: 0.16 }));
        }
        let man = w.spawn((Actor { id: co_core::EntityId(100), team: 1 }, Transform::default(), hb)).id();
        let mut s = Schedule::default();
        s.add_systems((plant, follow).chain());
        w.send_event(Sedated { victim: co_core::EntityId(100), by: co_core::EntityId(1), part: chest, seconds_to_sleep: 8.0 });
        s.run(&mut w);
        let t = w.query::<(&Stuck, &Transform)>().single(&w).map(|(_, t)| *t).unwrap();
        assert!((t.translation - Vec3::new(0.0, 1.35, 0.16)).length() < 0.05, "{}", t.translation);
        assert!((t.rotation * Vec3::Z).z > 0.9, "tuft toward the shooter");
        w.get_mut::<HitboxSet>(man).unwrap().parts.iter_mut().for_each(|p| {
            p.1.a.x += 2.0;
            p.1.b.x += 2.0;
        });
        w.resource_mut::<Events<Sedated>>().update();
        s.run(&mut w);
        let u = w.query::<(&Stuck, &Transform)>().single(&w).map(|(_, t)| *t).unwrap();
        assert!((u.translation.x - t.translation.x - 2.0).abs() < 1e-3);
        w.despawn(man);
        s.run(&mut w);
        assert_eq!(w.query::<&Stuck>().iter(&w).count(), 0, "no dart without a man");
    }
}
