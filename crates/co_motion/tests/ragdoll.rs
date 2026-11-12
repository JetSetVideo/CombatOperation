//! Ragdoll tests: stability, bone lengths, collisions, rest, determinism.
use co_body::{Joint, Proportions};
use co_core::Aabb;
use co_motion::*;
use glam::Vec3;

fn flat(_: f32, _: f32) -> f32 {
    0.0
}

fn standing_ragdoll() -> Ragdoll {
    let sk = Skeleton::new(&Proportions::default());
    let pose = sk.rest_pose();
    let world = to_world(&pose, Vec3::new(0.0, 0.0, 0.0), 0.3);
    let mut r = Ragdoll::from_world(&world, Vec3::new(0.0, 0.0, -1.0));
    r.colliders.push(Aabb::new(Vec3::new(-1.0, 0.0, 0.6), Vec3::new(1.0, 0.45, 1.6)));
    let chest = world[Joint::Chest.index()];
    r.impulse(chest, ragdoll_dv(Vec3::new(0.2, 0.0, 1.0), 1800.0));
    co_motion::ragdoll::go_limp(&mut r, 0.3);
    r
}

fn simulate(secs: f32) -> (Ragdoll, f32, f32, Option<f32>) {
    let mut r = standing_ragdoll();
    let mut worst: f32 = 0.0;
    let mut min_y = f32::MAX;
    let mut rest_at = None;
    let n = (secs * 60.0) as usize;
    for f in 0..n {
        r.step(1.0 / 60.0, &flat);
        assert!(r.is_finite(), "NaN at frame {f}");
        if f > 30 {
            let wb = r.worst_bone();
            if wb.2 > worst && wb.2 > 0.03 {
                println!("frame {f}: worst bone {:?}-{:?} {:.3}", wb.0, wb.1, wb.2);
            }
            worst = worst.max(wb.2);
        }
        for (i, p) in r.pos.iter().enumerate() {
            min_y = min_y.min(p.y - r.radius[i]);
        }
        if r.at_rest && rest_at.is_none() {
            rest_at = Some(f as f32 / 60.0);
        }
    }
    (r, worst, min_y, rest_at)
}

#[test]
fn ten_seconds_no_nan_bones_hold_comes_to_rest() {
    let (r, worst, min_y, rest_at) = simulate(10.0);
    let fastest = (0..Joint::COUNT).max_by(|&a, &b| (r.pos[a] - r.prev[a]).length().partial_cmp(&(r.pos[b] - r.prev[b]).length()).unwrap()).unwrap();
    println!("fastest joint at end: {:?} at {:?}", Joint::ALL[fastest], r.pos[fastest]);
    println!(
        "ragdoll 10 s: max bone error {:.4} ({:.2}%), final bone error {:.4}, min particle-surface y {:.4} m, rest at {:?} s, final max speed {:.4} m/s, pelvis {:?}",
        worst,
        worst * 100.0,
        r.max_bone_error(),
        min_y,
        rest_at,
        r.max_speed(),
        r.pos[Joint::Pelvis.index()]
    );
    assert!(worst < 0.03, "bone length error {worst}");
    assert!(r.at_rest, "ragdoll must settle within 10 s");
    assert!(min_y > -0.02, "particles below ground {min_y}");
    // It fell: the head is near the ground.
    assert!(r.pos[Joint::Head.index()].y < 0.7);
}

#[test]
fn deterministic() {
    let (a, ..) = simulate(4.0);
    let (b, ..) = simulate(4.0);
    assert_eq!(a.pos, b.pos);
}

#[test]
fn box_collider_is_respected() {
    let (r, ..) = simulate(6.0);
    let b = r.colliders[0];
    for (i, p) in r.pos.iter().enumerate() {
        let inside = p.x > b.min.x + 0.01 && p.x < b.max.x - 0.01 && p.y > b.min.y + 0.01 && p.y < b.max.y - 0.01 && p.z > b.min.z + 0.01 && p.z < b.max.z - 0.01;
        assert!(!inside, "joint {i} inside the box at {p:?}");
    }
}

#[test]
fn impulse_wakes_and_pushes() {
    let sk = Skeleton::new(&Proportions::default());
    let world = to_world(&sk.rest_pose(), Vec3::ZERO, 0.0);
    let mut r = Ragdoll::from_world(&world, Vec3::ZERO);
    let head0 = r.pos[Joint::Head.index()];
    r.impulse(head0, Vec3::new(0.0, 0.0, 3.0));
    for _ in 0..20 {
        r.step(1.0 / 60.0, &flat);
    }
    let dz = r.pos[Joint::Head.index()].z - head0.z;
    println!("head moved {dz:.3} m along the impulse after 0.33 s");
    assert!(dz > 0.2);
}
