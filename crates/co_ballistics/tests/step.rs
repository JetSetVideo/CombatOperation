//! Integration tests of the full integrator against the mock world.
use co_ballistics::mock::MockWorld;
use co_ballistics::{step, BallisticEvent, Projectile};
use co_core::{BodyPart, Caliber, EntityId, MaterialId, Rng, Vec3, SIM_DT};

const SHOOTER: EntityId = EntityId(1);

fn fire(c: Caliber, origin: Vec3, dir: Vec3, id: u32) -> Projectile {
    Projectile::new(id, SHOOTER, c, origin, dir, 42)
}

/// Runs to completion (or `max_frames`), returning every event.
fn run(p: &mut Projectile, w: &MockWorld, max_frames: usize) -> Vec<BallisticEvent> {
    let mut rng = Rng::new(p.id as u64);
    let mut all = Vec::new();
    for _ in 0..max_frames {
        if !p.alive {
            break;
        }
        all.extend(step(p, SIM_DT, w, &mut rng));
    }
    all
}

#[test]
fn free_flight_drops_and_slows() {
    let w = MockWorld::default();
    let mut p = fire(Caliber::Nato762, Vec3::new(0.0, 1.5, 0.0), -Vec3::Z, 1);
    let e0 = p.energy();
    let mut rng = Rng::new(1);
    let mut last = e0;
    for _ in 0..30 {
        step(&mut p, SIM_DT, &w, &mut rng);
        assert!(p.energy() <= last + 1e-3, "energy grew in level flight");
        last = p.energy();
    }
    assert!(p.pos.y < 1.5, "gravity drop");
    assert!(p.energy() < e0 * 0.9, "drag bleeds energy: {} vs {e0}", p.energy());
    assert!(p.travelled > 300.0, "flew {} m in 0.5 s", p.travelled);
}

#[test]
fn substeps_do_not_tunnel_thin_plates() {
    // 2 mm sheet metal, 7 m away: one 60 Hz frame covers 15 m.
    let w = MockWorld::default().solid(Vec3::new(0.0, 1.5, -7.0), Vec3::new(2.0, 2.0, 0.002), MaterialId::SheetMetal);
    let mut p = fire(Caliber::Nato762, Vec3::new(0.0, 1.5, 0.0), -Vec3::Z, 2);
    let ev = run(&mut p, &w, 2);
    assert!(ev.iter().any(|e| matches!(e, BallisticEvent::Impact { material: MaterialId::SheetMetal, .. })), "{ev:?}");
}

#[test]
fn wall_person_wall_multi_layer() {
    // plywood fence -> person -> plywood fence with a rifle round.
    let w = MockWorld::default()
        .solid(Vec3::new(0.0, 1.0, -5.0), Vec3::new(4.0, 2.0, 0.04), MaterialId::Plywood)
        .actor(EntityId(7), Vec3::new(0.05, 0.0, -8.0), false, false)
        .solid(Vec3::new(0.0, 1.0, -11.0), Vec3::new(4.0, 2.0, 0.04), MaterialId::Plywood);
    let mut p = fire(Caliber::Nato762, Vec3::new(0.0, 1.32, 0.0), -Vec3::Z, 3);
    let ev = run(&mut p, &w, 60);
    let pens: Vec<_> = ev.iter().filter(|e| matches!(e, BallisticEvent::Penetration { .. })).collect();
    let hits: Vec<_> = ev.iter().filter_map(|e| if let BallisticEvent::BodyHit { part, exit, .. } = e { Some((*part, *exit)) } else { None }).collect();
    assert_eq!(pens.len(), 2, "both fences: {ev:#?}");
    assert_eq!(hits.len(), 1, "one body hit (same actor never twice)");
    assert!(matches!(hits[0].0, BodyPart::Chest | BodyPart::Heart));
    assert!(hits[0].1.is_some(), "rifle over-penetrates the torso");
    // Order: fence, body, fence.
    let order: Vec<u8> = ev
        .iter()
        .filter_map(|e| match e {
            BallisticEvent::Penetration { .. } => Some(0),
            BallisticEvent::BodyHit { .. } => Some(1),
            _ => None,
        })
        .collect();
    assert_eq!(order, vec![0, 1, 0]);
}

#[test]
fn energy_never_increases_through_interactions() {
    let w = MockWorld::default()
        .solid(Vec3::new(0.0, 1.0, -4.0), Vec3::new(6.0, 3.0, 0.02), MaterialId::Glass)
        .solid(Vec3::new(0.0, 1.0, -9.0), Vec3::new(6.0, 3.0, 0.3), MaterialId::Wood)
        .solid(Vec3::new(0.0, -0.5, -10.0), Vec3::new(40.0, 1.0, 40.0), MaterialId::Concrete)
        .actor(EntityId(4), Vec3::new(0.3, 0.0, -6.0), true, true)
        .solid(Vec3::new(0.0, 1.0, -15.0), Vec3::new(6.0, 3.0, 0.3), MaterialId::Concrete);
    let mut rng = Rng::new(99);
    for i in 0..300u32 {
        let c = co_ballistics::table::CALIBERS[i as usize % 11];
        let dir = Vec3::new(rng.range(-0.3, 0.3), rng.range(-0.25, 0.08), -1.0).normalize();
        let mut p = fire(c, Vec3::new(0.0, 1.4, 0.0), dir, 100 + i);
        let mut r2 = Rng::new(i as u64);
        for _ in 0..60 {
            if !p.alive {
                break;
            }
            for e in step(&mut p, SIM_DT, &w, &mut r2) {
                match e {
                    BallisticEvent::Penetration { energy_in_j, energy_left_j, .. } => assert!(energy_left_j <= energy_in_j),
                    BallisticEvent::BodyHit { energy_j, armour_j, .. } => assert!(energy_j >= 0.0 && armour_j >= 0.0),
                    BallisticEvent::Spall { fragment } => assert!(fragment.energy() < p.energy().max(1.0) * 50.0),
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn interaction_energy_is_monotone_per_round() {
    // Impact energies along one round's life never go up.
    let w = MockWorld::default()
        .solid(Vec3::new(0.0, 1.0, -3.0), Vec3::new(4.0, 3.0, 0.02), MaterialId::Glass)
        .solid(Vec3::new(0.0, 1.0, -6.0), Vec3::new(4.0, 3.0, 0.04), MaterialId::Plywood)
        .solid(Vec3::new(0.0, 1.0, -9.0), Vec3::new(4.0, 3.0, 0.002), MaterialId::SheetMetal)
        .solid(Vec3::new(0.0, 1.0, -12.0), Vec3::new(4.0, 3.0, 0.3), MaterialId::Brick);
    let mut p = fire(Caliber::Bmg50, Vec3::new(0.0, 1.0, 0.0), -Vec3::Z, 5);
    let ev = run(&mut p, &w, 30);
    let es: Vec<f32> = ev.iter().filter_map(|e| if let BallisticEvent::Impact { energy_j, .. } = e { Some(*energy_j) } else { None }).collect();
    assert!(es.len() >= 4, "{es:?}");
    for w2 in es.windows(2) {
        assert!(w2[1] <= w2[0], "{es:?}");
    }
}

#[test]
fn determinism_same_seed_same_events() {
    let w = MockWorld::default()
        .solid(Vec3::new(0.0, 0.0, -10.0), Vec3::new(20.0, 0.2, 40.0), MaterialId::Concrete)
        .solid(Vec3::new(0.0, 1.0, -6.0), Vec3::new(4.0, 2.0, 0.02), MaterialId::Glass)
        .actor(EntityId(3), Vec3::new(0.2, 0.0, -9.0), false, false);
    let go = || {
        let mut out = Vec::new();
        for i in 0..40u32 {
            let a = i as f32 * 0.02;
            let mut p = fire(Caliber::Gauge12, Vec3::new(0.0, 1.4, 0.0), Vec3::new(a.sin() * 0.2, -0.05 - a * 0.1, -1.0), i);
            out.extend(run(&mut p, &w, 40));
            out.push(BallisticEvent::Expired { pos: p.pos });
        }
        format!("{out:?}")
    };
    assert_eq!(go(), go());
}

#[test]
fn grazing_ricochets_more_than_square() {
    let ground = MockWorld::default().solid(Vec3::new(0.0, -0.5, 0.0), Vec3::new(400.0, 1.0, 400.0), MaterialId::Concrete);
    let rate = |angle_from_normal: f32| {
        let a = angle_from_normal.to_radians();
        let mut n = 0;
        for i in 0..400u32 {
            let mut p = fire(Caliber::Nato556, Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, -a.cos(), -a.sin()), 1000 + i);
            let ev = run(&mut p, &ground, 20);
            if ev.iter().any(|e| matches!(e, BallisticEvent::Ricochet { .. })) {
                n += 1;
            }
        }
        n as f32 / 400.0
    };
    let (r30, r75, r86) = (rate(30.0), rate(75.0), rate(86.0));
    assert_eq!(r30, 0.0);
    assert!(r75 > r30 && r86 > r75, "{r30} {r75} {r86}");
}

#[test]
fn near_miss_and_supersonic_crack() {
    let w = MockWorld::default().actor(EntityId(8), Vec3::new(0.6, 0.0, -10.0), false, false);
    let mut p = fire(Caliber::Nato556, Vec3::new(0.0, 1.69, 0.0), -Vec3::Z, 6);
    let ev = run(&mut p, &w, 20);
    let nm: Vec<_> = ev.iter().filter_map(|e| if let BallisticEvent::NearMiss { distance, supersonic, .. } = e { Some((*distance, *supersonic)) } else { None }).collect();
    assert_eq!(nm.len(), 1, "{ev:?}");
    assert!((nm[0].0 - 0.6).abs() < 0.05 && nm[0].1);
    assert!(ev.iter().any(|e| matches!(e, BallisticEvent::Crack { .. })));
    // Subsonic pistol: whiz but no crack.
    let mut q = fire(Caliber::Acp45, Vec3::new(0.0, 1.69, 0.0), -Vec3::Z, 7);
    let ev = run(&mut q, &w, 20);
    assert!(ev.iter().any(|e| matches!(e, BallisticEvent::NearMiss { supersonic: false, .. })));
    assert!(!ev.iter().any(|e| matches!(e, BallisticEvent::Crack { .. })));
}

#[test]
fn glass_spalls_low_energy_fragments() {
    let w = MockWorld::default().solid(Vec3::new(0.0, 1.0, -4.0), Vec3::new(4.0, 3.0, 0.02), MaterialId::Glass);
    let mut p = fire(Caliber::Nato762, Vec3::new(0.0, 1.0, 0.0), -Vec3::Z, 8);
    let e0 = p.energy();
    let ev = run(&mut p, &w, 5);
    let frags: Vec<&Projectile> = ev.iter().filter_map(|e| if let BallisticEvent::Spall { fragment } = e { Some(fragment) } else { None }).collect();
    assert_eq!(frags.len(), 4);
    let total: f32 = frags.iter().map(|f| f.energy()).sum();
    assert!(total < 0.05 * e0, "fragments {total} J vs round {e0} J");
    assert!(frags.iter().all(|f| f.vel.z < 0.0), "thrown out the exit side");
}

#[test]
fn bigger_calibers_go_deeper_in_stacked_concrete() {
    // Ten 5 cm concrete slabs: count how many each caliber passes.
    let mut w = MockWorld::default();
    for k in 0..10 {
        w = w.solid(Vec3::new(0.0, 1.0, -3.0 - k as f32 * 0.5), Vec3::new(4.0, 3.0, 0.05), MaterialId::Concrete);
    }
    let passes = |c: Caliber| {
        let mut p = fire(c, Vec3::new(0.0, 1.0, 0.0), -Vec3::Z, 9);
        run(&mut p, &w, 30).iter().filter(|e| matches!(e, BallisticEvent::Penetration { .. })).count()
    };
    let (a, b, c) = (passes(Caliber::Para9), passes(Caliber::Nato762), passes(Caliber::Bmg50));
    assert!(a <= b && b < c, "{a} {b} {c}");
}

#[test]
fn headshot_through_helmet_by_rifle_only() {
    let w = MockWorld::default().actor(EntityId(2), Vec3::new(0.0, 0.0, -10.0), true, true);
    let head = |c: Caliber| {
        let mut p = fire(c, Vec3::new(0.0, 1.69, 0.0), -Vec3::Z, 10);
        run(&mut p, &w, 10)
            .into_iter()
            .find_map(|e| if let BallisticEvent::BodyHit { part, armour_stopped, damage, .. } = e { Some((part, armour_stopped, damage)) } else { None })
            .expect("hit")
    };
    let pistol = head(Caliber::Acp32);
    let rifle = head(Caliber::Nato762);
    assert_eq!(pistol.0, BodyPart::Head);
    assert!(pistol.1, "helmet stops .32");
    assert!(!rifle.1 && rifle.2 > 100.0, "rifle headshot lethal: {rifle:?}");
}

#[test]
fn abutting_boxes_cost_the_same_as_one_solid() {
    // DESTRUCTION re-covers broken solids with touching boxes: 1 m of wood split in two
    // 0.5 m boxes must not let the round skip the second box.
    let one = MockWorld::default().solid(Vec3::new(0.0, 1.0, -5.0), Vec3::new(2.0, 2.0, 0.6), MaterialId::Wood);
    let two = MockWorld::default()
        .solid(Vec3::new(0.0, 1.0, -4.85), Vec3::new(2.0, 2.0, 0.3), MaterialId::Wood)
        .solid(Vec3::new(0.0, 1.0, -5.15), Vec3::new(2.0, 2.0, 0.3), MaterialId::Wood);
    let left = |w: &MockWorld| {
        let mut p = fire(Caliber::Nato762, Vec3::new(0.0, 1.0, 0.0), -Vec3::Z, 11);
        run(&mut p, w, 3)
            .iter()
            .filter_map(|e| if let BallisticEvent::Penetration { energy_left_j, .. } = e { Some(*energy_left_j) } else { None })
            .last()
            .expect("passes")
    };
    let (a, b) = (left(&one), left(&two));
    assert!((a - b).abs() < 0.03 * a, "one solid {a} J vs two boxes {b} J");
}
