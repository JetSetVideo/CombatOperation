//! Gate 8.2: what a man wears stays on him.
//!
//! Guns, bands, darts and small things are world objects, placed in `CoSet::Rig`. `CoSet::Ai` moves the guards after that. The
//! body goes along (it is his child), the things did not: they trailed by one frame, 7 cm at 60 fps, 40 cm at 10.
//!
//! * `note` remembers where he stood when his things were placed, `catch_up` carries them by the way he has made since, turn
//!   included, after everything that moves a man and before the camera looks. Things marked [`WornBy`], and `muzzle_world`.
//! * A gun on its way to the ground (`Gear::drop`) belongs to nobody.
//! * Off: `CO_W8_OFF=G82`. Telemetry `gear8_palm_gap_cm`: the worst distance from a guard's firing palm to the grip of his gun, as
//!   drawn. `CO_GUNS82_LOG=<file>` writes it for every guard on the move and every frame.
//! * `gear8_hand_part_cm`: the agent's support palm to its place on the pump or on the knob of the bolt, while the part moves
//!   (`_max` = worst of the run; `H` lines in the log: time, part open 0..1, cm).
use super::*;
use bevy::transform::TransformSystem;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, note.in_set(CoSet::Rig)).add_systems(PostUpdate, measure.after(TransformSystem::TransformPropagate));
    if !w8_off("G82") {
        app.add_systems(Update, catch_up.after(CoSet::Destruction).before(CoSet::Camera));
    }
}

/// Root of a world object that a man carries on his body.
#[derive(Component)]
pub struct WornBy(pub Entity);

/// On the man: where he stood when his things were placed.
#[derive(Component)]
pub struct Stood(Vec3, Quat);

pub fn note(mut commands: Commands, mut men: Query<(Entity, &Transform, Option<&mut Stood>), With<Gear>>) {
    for (e, t, s) in &mut men {
        match s {
            Some(mut s) => *s = Stood(t.translation, t.rotation),
            None => {
                commands.entity(e).insert(Stood(t.translation, t.rotation));
            }
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn catch_up(mut men: Query<(&Transform, &Stood, &Gear, &mut WeaponGrip), Without<WornBy>>, mut things: Query<(Entity, &WornBy, &mut Transform)>) {
    let way = |t: &Transform, s: &Stood| (t.rotation * s.1.inverse()).normalize();
    for (t, s, _, mut grip) in &mut men {
        if (t.translation, t.rotation) != (s.0, s.1) {
            grip.muzzle_world = t.translation + way(t, s) * (grip.muzzle_world - s.0);
        }
    }
    for (e, by, mut x) in &mut things {
        let Ok((t, s, gear, _)) = men.get(by.0) else { continue };
        if (t.translation, t.rotation) == (s.0, s.1) || gear.drop.is_some() && e == gear.hand {
            continue;
        }
        let q = way(t, s);
        x.translation = t.translation + q * (x.translation - s.0);
        x.rotation = (q * x.rotation).normalize();
    }
}

type Man<'a> = (&'a Actor, &'a GlobalTransform, &'a Gear, &'a WeaponGrip, &'a PoseC, Option<&'a Kinematics>);

/// Distance from the drawn firing palm to the drawn grip, m.
pub fn palm_gap(at: &GlobalTransform, pose: &PoseC, gun: &GlobalTransform, spec: &GunSpec) -> f32 {
    let (w, t) = (pose.pose.get(Joint::WristR), pose.pose.get(Joint::FingerTipR));
    at.transform_point(w + (t - w) * 0.42).distance(gun.transform_point(spec.grip_point()))
}

fn measure(time: Res<Time>, assets: Option<Res<GearAssets>>, men: Query<Man, With<Bot>>, me: Query<(&GlobalTransform, &Gear, &PoseC), With<Player>>, guns: Query<(&GlobalTransform, &GearItem)>, mut tel: ResMut<Telemetry>, mut out: Local<Option<Option<std::fs::File>>>) {
    use std::io::Write;
    let Some(a) = assets else { return };
    let out = out.get_or_insert_with(|| std::env::var("CO_GUNS82_LOG").ok().and_then(|p| std::fs::File::create(p).ok()));
    let mut worst = 0.0f32;
    for (actor, at, gear, grip, pose, kin) in &men {
        if !grip.held || pose.ragdoll || !pose_is_valid(&pose.pose) {
            continue;
        }
        let Ok((gun, _)) = guns.get(gear.hand) else { continue };
        let gap = palm_gap(at, pose, gun, &a.models[gear.current].spec);
        worst = worst.max(gap);
        let v = kin.map_or(0.0, |k| k.velocity.with_y(0.0).length());
        if let (Some(f), true) = (out.as_mut(), v > 0.5) {
            let p = at.translation();
            let _ = writeln!(f, "{:.4} {:.4} {} {v:.2} {:.2} {:.2} {:.2} {:.2}", time.elapsed_secs(), time.delta_secs(), actor.id.0, gap * 100.0, p.x, p.z, p.y);
        }
    }
    tel.set("gear8_palm_gap_cm", worst as f64 * 100.0);
    let Ok((at, gear, pose)) = me.single() else { return };
    let (Ok((gun, item)), Some((m, on, way))) = (guns.get(gear.hand), a.models[gear.current].hand) else { return };
    let x = item.work.t(m, co_body::guns8::action_of(a.models[item.model].spec.family));
    if x < 0.02 || pose.ragdoll || item.model != gear.current {
        return;
    }
    let (o, q) = way.at(x);
    let (w, t) = (pose.pose.get(Joint::WristL), pose.pose.get(Joint::FingerTipL));
    let d = at.transform_point(w + (t - w) * 0.42).distance(gun.transform_point(o + q * on)) as f64 * 100.0;
    tel.set("gear8_hand_part_cm", d);
    let most = tel.counters.get("gear8_hand_part_max_cm").copied().unwrap_or(0.0);
    tel.set("gear8_hand_part_max_cm", most.max(d));
    if let Some(f) = out.as_mut() {
        let _ = writeln!(f, "H {:.4} {x:.3} {d:.2}", time.elapsed_secs());
    }
}

#[cfg(test)]
mod tests {
    use super::super::work::tests::stage;
    use super::*;

    fn gap(w: &World, man: Entity) -> f32 {
        let g = w.get::<Gear>(man).unwrap();
        let at = |e: Entity| GlobalTransform::from(*w.get::<Transform>(e).unwrap());
        palm_gap(&at(man), w.get::<PoseC>(man).unwrap(), &at(g.hand), &w.resource::<GearAssets>().models[g.current].spec)
    }

    /// A guard runs 40 cm a frame and turns while his things are already placed. Without the repair the same gun is 40 cm behind.
    #[test]
    fn the_gun_of_a_running_guard_stays_in_his_hand() {
        for kept in [false, true] {
            let (mut w, _, _, man) = stage(-4.0);
            w.entity_mut(man).insert(PoseC { pose: rest_pose(&Proportions::default()), ragdoll: false });
            let run = move |mut t: Query<&mut Transform, With<Bot>>| {
                for mut t in &mut t {
                    t.translation += Vec3::new(0.24, 0.05, -0.32);
                    t.rotation = Quat::from_rotation_y(0.3) * t.rotation;
                }
            };
            let mut s = Schedule::default();
            s.add_systems((attach_gear, write_grips, place_gear, note, run).chain());
            if kept {
                s.add_systems(catch_up.after(run));
            }
            let mut worst = 0.0f32;
            for i in 0..20 {
                w.resource_mut::<Time>().advance_by(std::time::Duration::from_millis(100));
                s.run(&mut w);
                if i > 1 {
                    worst = worst.max(gap(&w, man));
                    let g = w.get::<Gear>(man).unwrap();
                    let gun = *w.get::<Transform>(g.hand).unwrap();
                    let muzzle = gun.transform_point(w.resource::<GearAssets>().models[g.current].spec.muzzle());
                    assert!(muzzle.distance(w.get::<WeaponGrip>(man).unwrap().muzzle_world) < 1e-3, "the flash is elsewhere");
                }
            }
            println!("kept {kept}: worst {:.2} cm", worst * 100.0);
            assert!(if kept { worst < 0.001 } else { worst > 0.35 }, "kept {kept}: {worst}");
        }
    }

    /// Shot while he runs: the gun falls by its own law and does not jump along with him.
    #[test]
    fn a_falling_gun_is_let_go() {
        let (mut w, _, _, man) = stage(-4.0);
        w.entity_mut(man).insert(PoseC { pose: rest_pose(&Proportions::default()), ragdoll: false });
        let mut s = Schedule::default();
        s.add_systems((attach_gear, write_grips, place_gear, note).chain());
        s.run(&mut w);
        w.get_mut::<Health>(man).unwrap().alive = false;
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_millis(16));
        s.run(&mut w);
        let hand = w.get::<Gear>(man).unwrap().hand;
        let was = *w.get::<Transform>(hand).unwrap();
        w.get_mut::<Transform>(man).unwrap().translation.x += 1.0;
        let mut c = Schedule::default();
        c.add_systems(catch_up);
        c.run(&mut w);
        assert_eq!(was, *w.get::<Transform>(hand).unwrap());
    }

    #[test]
    fn systems_do_not_conflict() {
        use bevy::ecs::system::{IntoSystem, System};
        let mut w = World::new();
        IntoSystem::into_system(note).initialize(&mut w);
        IntoSystem::into_system(catch_up).initialize(&mut w);
        IntoSystem::into_system(measure).initialize(&mut w);
    }
}
