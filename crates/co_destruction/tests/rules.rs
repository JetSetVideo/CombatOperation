//! Rule tests for co_destruction (lane DESTRUCTION). Numbers come from code.
use co_core::{Aabb, MaterialId, Rng, Vec3};
use co_destruction::merge::{check_cover, merge_best, CellBox};
use co_destruction::*;

fn bx(min: [f32; 3], max: [f32; 3]) -> Aabb {
    Aabb::new(Vec3::from(min), Vec3::from(max))
}

/// Live pieces of solid `s` as cell boxes (for `check_cover`).
fn piece_cells(w: &DestructionWorld, s: u32) -> Vec<CellBox> {
    w.pieces
        .iter()
        .filter(|p| p.alive && p.solid == s)
        .map(|p| ([p.lo[0] as usize, p.lo[1] as usize, p.lo[2] as usize], [p.hi[0] as usize, p.hi[1] as usize, p.hi[2] as usize]))
        .collect()
}

fn cover_ok(w: &DestructionWorld, s: u32) {
    let dims = w.solids[s as usize].dims;
    let live = w.live_mask(s);
    check_cover(dims, &live, &piece_cells(w, s)).unwrap_or_else(|e| panic!("solid {s}: {e}"));
    // World-space: summed piece volume == live cell volume (no overlaps, no gaps).
    let vp: f32 = w.pieces.iter().filter(|p| p.alive && p.solid == s).map(|p| { let d = p.aabb.max - p.aabb.min; d.x * d.y * d.z }).sum();
    let vc: f32 = w.solid_cells(s as usize).filter(|&c| w.cells[c].alive).map(|c| { let d = w.cells[c].aabb.max - w.cells[c].aabb.min; d.x * d.y * d.z }).sum();
    assert!((vp - vc).abs() <= 1e-3 * vc.max(1e-3), "solid {s}: piece vol {vp} vs cell vol {vc}");
}

#[test]
fn merge_cover_exact_on_random_masks() {
    let mut rng = Rng::new(42);
    let mut total_boxes = 0;
    let mut total_live = 0;
    for trial in 0..300 {
        let dims = [1 + (rng.f32() * 9.0) as usize, 1 + (rng.f32() * 6.0) as usize, 1 + (rng.f32() * 4.0) as usize];
        let n = dims[0] * dims[1] * dims[2];
        let p_live = rng.range(0.2, 1.0);
        let live: Vec<bool> = (0..n).map(|_| rng.f32() < p_live).collect();
        let boxes = merge_best(dims, &live);
        check_cover(dims, &live, &boxes).unwrap_or_else(|e| panic!("trial {trial} dims {dims:?}: {e}"));
        let nl = live.iter().filter(|&&l| l).count();
        assert!(boxes.len() <= nl);
        total_boxes += boxes.len();
        total_live += nl;
    }
    // Full grid -> exactly one box.
    assert_eq!(merge_best([8, 4, 2], &[true; 64]).len(), 1);
    println!("merge: {total_live} live cells covered by {total_boxes} boxes over 300 masks");
    assert!(total_boxes * 3 < total_live, "greedy merge should compress at least 3x");
}

#[test]
fn world_cover_exact_after_random_impacts() {
    let solids = vec![
        (bx([-3.0, 0.0, -6.02], [3.0, 1.8, -5.98]), MaterialId::Plywood, true),
        (bx([-4.5, 0.0, 11.5], [-3.5, 1.0, 12.5]), MaterialId::Wood, true),
        (bx([-3.5, 0.0, 11.5], [-2.5, 1.0, 12.5]), MaterialId::Wood, true),
        (bx([-4.0, 1.0, 11.5], [-3.0, 2.0, 12.5]), MaterialId::Wood, true),
        (bx([5.0, 0.0, 0.0], [13.0, 3.2, 0.3]), MaterialId::Brick, true),
    ];
    let mut w = DestructionWorld::new(&solids);
    let mut rng = Rng::new(7);
    let mut removed = 0;
    let mut added = 0;
    for _ in 0..400 {
        let s = (rng.f32() * solids.len() as f32) as usize;
        let b = solids[s].0;
        let pos = b.min + (b.max - b.min) * Vec3::new(rng.f32(), rng.f32(), rng.f32());
        let Some(piece) = w.piece_at(pos, None) else { continue };
        let before = w.pieces.len() as u32;
        let d = w.apply_impact(piece, pos, rng.range(200.0, 3500.0), Vec3::new(0.0, 0.0, -1.0));
        assert_eq!(d.first_new_piece, before);
        assert_eq!(w.pieces.len() as u32, before + d.new_boxes.len() as u32, "new pieces appended in diff order");
        removed += d.removed_solids.len();
        added += d.new_boxes.len();
        for s in 0..solids.len() as u32 {
            cover_ok(&w, s);
        }
    }
    println!("cover: {removed} pieces removed, {added} added, {} cells destroyed", w.stats.cells_destroyed);
    assert!(w.stats.cells_destroyed > 20);
}

#[test]
fn explosion_falloff_monotonic_and_occluded() {
    let e = 1.6e6;
    let mut last = f32::INFINITY;
    for k in 0..200 {
        let r = k as f32 * 0.05;
        let i = explosion_intensity(e, r, 0.6);
        assert!(i <= last + 1e-3, "intensity rose at r={r}");
        last = i;
    }
    assert!((explosion_intensity(e, 4.0, 0.6) * 4.0 - explosion_intensity(e, 2.0, 0.6)).abs() < 1.0, "1/r^2");
    // Identical brick panels at growing distance: damage strictly decreasing.
    let mut cfg = Config::default();
    cfg.explosion_damage_scale = 0.05; // keep all cells alive to measure HP loss
    let dists = [1.5f32, 2.5, 3.5, 4.5, 5.5];
    let solids: Vec<_> = dists.iter().map(|&d| (bx([d, 0.0, -0.25], [d + 0.1, 0.5, 0.25]), MaterialId::Brick, true)).collect();
    let mut w = DestructionWorld::with_config(&solids, cfg.clone());
    w.apply_explosion(Vec3::new(0.0, 0.25, 0.0), e);
    let loss: Vec<f32> = (0..dists.len()).map(|s| w.solid_cells(s).map(|c| w.cells[c].max_hp - w.cells[c].hp).sum()).collect();
    println!("damage by distance {dists:?}: {loss:?}");
    for k in 1..loss.len() {
        assert!(loss[k] < loss[k - 1], "damage not decreasing: {loss:?}");
    }
    // Same panel behind a concrete wall takes less damage.
    let open = vec![(bx([3.0, 0.0, -0.25], [3.1, 0.5, 0.25]), MaterialId::Brick, true)];
    let walled = vec![open[0], (bx([1.5, 0.0, -2.0], [1.8, 2.0, 2.0]), MaterialId::Concrete, false)];
    let mut a = DestructionWorld::with_config(&open, cfg.clone());
    let mut b = DestructionWorld::with_config(&walled, cfg);
    a.apply_explosion(Vec3::new(0.0, 0.25, 0.0), e);
    b.apply_explosion(Vec3::new(0.0, 0.25, 0.0), e);
    let la: f32 = a.solid_cells(0).map(|c| a.cells[c].max_hp - a.cells[c].hp).sum();
    let lb: f32 = b.solid_cells(0).map(|c| b.cells[c].max_hp - b.cells[c].hp).sum();
    println!("occlusion: open {la:.1} vs behind concrete {lb:.1}");
    assert!(lb < la * 0.2);
}

fn heat_bed(air: bool) -> DestructionWorld {
    let mut cfg = Config::default();
    if !air {
        cfg.air_h = 0.0;
    }
    let solids = vec![
        (bx([0.0, 0.0, 0.0], [2.0, 0.5, 0.5]), MaterialId::Wood, true),
        (bx([2.0, 0.0, 0.0], [3.0, 0.5, 0.5]), MaterialId::Steel, false),
        (bx([3.0, 0.0, 0.0], [5.0, 0.5, 0.5]), MaterialId::Concrete, true),
        (bx([0.0, 0.5, 0.0], [5.0, 0.52, 0.5]), MaterialId::SheetMetal, true),
    ];
    DestructionWorld::with_config(&solids, cfg)
}

#[test]
fn heat_diffusion_stable_for_huge_dt_and_conserves_energy() {
    for dt in [0.016f32, 1.0, 100.0, 1.0e4, 1.0e7] {
        let mut w = heat_bed(false);
        w.cells[4].temp = 1500.0; // a steel cell? index 4 = last wood cell; still a hot spot
        w.cells[0].temp = 250.0;
        let tmin = w.cells.iter().map(|c| c.temp).fold(f32::INFINITY, f32::min);
        let tmax = w.cells.iter().map(|c| c.temp).fold(f32::NEG_INFINITY, f32::max);
        let e0 = w.thermal_energy();
        for _ in 0..40 {
            w.conduct(dt);
        }
        let e1 = w.thermal_energy();
        let rel = ((e1 - e0) / e0).abs();
        for c in &w.cells {
            assert!(c.temp.is_finite() && c.temp >= tmin - 1e-2 && c.temp <= tmax + 1e-2, "dt={dt}: T={} outside [{tmin},{tmax}]", c.temp);
        }
        println!("dt={dt:>9}: energy rel err {rel:.2e}");
        assert!(rel < 1e-4, "dt={dt}: energy drift {rel}");
    }
    // Very long run converges to one temperature.
    let mut w = heat_bed(false);
    w.cells[0].temp = 900.0;
    for _ in 0..200 {
        w.conduct(1.0e7);
    }
    let spread = w.cells.iter().map(|c| c.temp).fold(f32::NEG_INFINITY, f32::max) - w.cells.iter().map(|c| c.temp).fold(f32::INFINITY, f32::min);
    assert!(spread < 0.5, "not converged, spread {spread}");
}

#[test]
fn fire_spreads_in_wood_not_concrete() {
    // Wood beam and concrete beam, 4 m long, side by side on the ground, touching.
    let solids = vec![
        (bx([0.0, 0.0, 0.0], [4.0, 0.5, 0.5]), MaterialId::Wood, true),
        (bx([0.0, 0.0, 0.5], [4.0, 0.5, 1.0]), MaterialId::Concrete, true),
        (bx([6.0, 0.0, 0.0], [10.0, 0.5, 0.5]), MaterialId::Concrete, true),
    ];
    let mut w = DestructionWorld::new(&solids);
    let mut ignited = vec![0u32; 3];
    for s in [0usize, 2] {
        let pos = w.solids[s].aabb.min + Vec3::new(0.1, 0.25, 0.25);
        let d = w.ignite_at(pos);
        for e in d.events {
            if let DEvent::Ignited { .. } = e {
                ignited[s] += 1;
            }
        }
    }
    let mut max_burning = [0usize; 3];
    let mut first_far = None;
    for f in 0..(60 * 30) {
        let d = w.step(1.0 / 60.0);
        for e in &d.events {
            if let DEvent::Ignited { pos, material } = e {
                let s = if *material == MaterialId::Wood { 0 } else if pos.x < 5.0 { 1 } else { 2 };
                ignited[s] += 1;
                if s == 0 && pos.x > 3.5 && first_far.is_none() {
                    first_far = Some(f as f32 / 60.0);
                }
            }
        }
        for s in 0..3 {
            let b = w.solid_cells(s).filter(|&c| w.cells[c].burning).count();
            max_burning[s] = max_burning[s].max(b);
        }
    }
    println!("ignitions wood/concrete/concrete2 = {ignited:?}, max burning {max_burning:?}, far end of wood lit at {first_far:?} s");
    assert!(ignited[0] >= 6, "fire should run along the wood beam");
    assert!(first_far.is_some_and(|t| t < 30.0));
    assert_eq!(ignited[1] + ignited[2], 0, "concrete never burns");
    assert_eq!(max_burning[1] + max_burning[2], 0);
    let hot = w.solid_cells(1).map(|c| w.cells[c].temp).fold(0.0, f32::max);
    assert!(hot > 300.0, "concrete next to the fire warms up ({hot} K)");
}

fn power_bed() -> DestructionWorld {
    let solids = vec![
        (bx([0.0, 0.0, 0.0], [1.0, 0.8, 0.6]), MaterialId::Steel, false),        // 0 generator
        (bx([1.0, 0.95, 0.25], [4.0, 1.05, 0.35]), MaterialId::Rubber, false),  // 1 cable A
        (bx([4.0, 0.95, 0.25], [7.0, 1.05, 0.35]), MaterialId::Rubber, false),  // 2 cable B
        (bx([10.0, 0.0, 3.0], [12.0, 0.8, 4.0]), MaterialId::Water, false),      // 3 trough (far)
    ];
    let mut w = DestructionWorld::new(&solids);
    let s = |i: usize| w.solids[i].aabb;
    let (g, ca, cb) = (s(0), s(1), s(2));
    w.add_power_node(PowerNode::new(1, PowerKind::Generator, g, vec![2, 6]));
    w.add_power_node(PowerNode::new(2, PowerKind::Cable, ca, vec![3]));
    w.add_power_node(PowerNode::new(3, PowerKind::Cable, cb, vec![4]));
    w.add_power_node(PowerNode::new(4, PowerKind::Switch, bx([7.0, 0.9, 0.2], [7.2, 1.1, 0.4]), vec![5]));
    w.add_power_node(PowerNode::new(5, PowerKind::Lamp, bx([7.5, 2.8, 0.2], [7.8, 3.1, 0.5]), vec![]));
    w.add_power_node(PowerNode::new(6, PowerKind::Alarm, bx([0.0, 2.0, -1.0], [0.3, 2.3, -0.7]), vec![]));
    w.add_power_node(PowerNode::new(7, PowerKind::Lamp, bx([20.0, 3.0, 0.0], [20.3, 3.3, 0.3]), vec![])); // mains
    w
}

#[test]
fn power_cut_propagates_downstream() {
    let mut w = power_bed();
    w.step(0.016);
    assert!(w.power.is_powered(5) && w.power.is_powered(6) && w.power.is_powered(7));
    // Open the switch: lamp off, alarm on.
    w.set_switch(4, false);
    w.step(0.016);
    assert!(!w.power.is_powered(5) && w.power.is_powered(6));
    w.set_switch(4, true);
    w.step(0.016);
    assert!(w.power.is_powered(5));
    // Shoot cable B: lamp goes dark, alarm (fed upstream) stays on.
    let hit = Vec3::new(5.5, 1.0, 0.3);
    let piece = w.piece_at(hit, None).unwrap();
    w.apply_impact(piece, hit, 2000.0, Vec3::Z);
    let d = w.step(0.016);
    assert!(!w.power.get(3).unwrap().alive, "cable cut");
    assert!(d.events.contains(&DEvent::Power { node: 5, on: false }), "{:?}", d.events);
    assert!(w.power.is_powered(6) && !w.power.is_powered(4));
    // Wreck the generator: everything wired goes off, mains lamp stays on.
    w.cut_power_node(1);
    w.step(0.016);
    assert!(!w.power.is_powered(6) && !w.power.is_powered(2));
    assert!(w.power.is_powered(7), "unwired lamp on mains");
    println!("powered lamps after cut: {}", w.lamp_kind_powered());
}

#[test]
fn water_on_live_cable_shorts_it() {
    let mut w = power_bed();
    w.step(0.016);
    assert!(w.power.is_powered(5));
    // Flood: a water box touching cable A.
    w.power.set_wet(2, true);
    w.cut_power_node(99); // no-op id; marks graph dirty
    let d = w.step(0.016);
    let shorts = d.events.iter().filter(|e| matches!(e, DEvent::Short { node: 2, .. })).count();
    assert_eq!(shorts, 1, "{:?}", d.events);
    assert!(!w.power.is_powered(5) && !w.power.is_powered(3) && w.power.is_powered(6));
    // A dry, dead cable never shorts.
    let mut w2 = power_bed();
    w2.cut_power_node(1);
    w2.power.set_wet(2, true);
    let d2 = w2.step(0.016);
    assert!(!d2.events.iter().any(|e| matches!(e, DEvent::Short { .. })));
}

#[test]
fn unsupported_cells_collapse() {
    // Table: two wooden posts + a plank on top.
    let solids = vec![
        (bx([0.0, 0.0, 0.0], [0.5, 2.0, 0.5]), MaterialId::Wood, true),
        (bx([3.5, 0.0, 0.0], [4.0, 2.0, 0.5]), MaterialId::Wood, true),
        (bx([0.0, 2.0, 0.0], [4.0, 2.5, 0.5]), MaterialId::Wood, true),
    ];
    let mut w = DestructionWorld::new(&solids);
    let kill_row = |w: &mut DestructionWorld, s: u32, y: f32| {
        let p = w.solids[s as usize].aabb.min + Vec3::new(0.25, y, 0.25);
        let piece = w.piece_at(p, None).unwrap();
        w.apply_impact(piece, p, 4000.0, Vec3::X)
    };
    // Cut the left post at the base: its upper cells stay up (hang from the plank,
    // which rests on the right post).
    let d = kill_row(&mut w, 0, 0.25);
    assert!(!d.events.iter().any(|e| matches!(e, DEvent::Collapse { .. })), "cantilever holds: {:?}", d.events);
    let live_plank = w.solid_cells(2).filter(|&c| w.cells[c].alive).count();
    assert_eq!(live_plank, 8);
    // Cut the right post too: plank + hanging post remains fall.
    let d = kill_row(&mut w, 1, 0.25);
    let fell: u32 = d.events.iter().map(|e| if let DEvent::Collapse { cells, .. } = e { *cells } else { 0 }).sum();
    println!("collapse: {fell} cells fell, {} debris spawned", d.debris.len());
    assert_eq!(fell, 8 + 3 + 3, "plank and both post remnants fall");
    assert_eq!(w.cells.iter().filter(|c| c.alive).count(), 0);
    assert_eq!(w.solid_cells(2).filter(|&c| w.cells[c].alive).count(), 0);
    assert!(d.debris.len() >= 8);
    for s in 0..3 {
        cover_ok(&w, s);
    }
}

#[test]
fn barrel_chain_reaction_and_shed_damage() {
    let solids = vec![
        (bx([0.0, 0.0, 0.0], [0.6, 0.9, 0.6]), MaterialId::SheetMetal, false), // barrel A
        (bx([1.6, 0.0, 0.0], [2.2, 0.9, 0.6]), MaterialId::SheetMetal, false), // barrel B
        (bx([-0.5, 0.0, 2.0], [3.5, 2.4, 2.1]), MaterialId::Wood, true),       // shed wall
    ];
    let mut w = DestructionWorld::new(&solids);
    w.add_explosive(0, ExplosiveKind::Barrel);
    w.add_explosive(1, ExplosiveKind::Barrel);
    let mut booms = 0;
    let mut ignitions = 0;
    let mut first = w.apply_impact(0, Vec3::new(0.3, 0.5, 0.0), 2500.0, Vec3::Z);
    for f in 0..240 {
        for e in &first.events {
            match e {
                DEvent::Explosion { .. } => booms += 1,
                DEvent::Ignited { .. } => ignitions += 1,
                _ => {}
            }
        }
        if f == 0 {
            assert!(first.events.iter().any(|e| matches!(e, DEvent::Punctured { .. })), "one rifle hit punctures, not instant: {:?}", first.events);
        }
        first = w.step(1.0 / 60.0);
    }
    let wall_dead = w.solid_cells(2).filter(|&c| !w.cells[c].alive).count();
    println!("barrels: {booms} explosions, {ignitions} ignitions, {wall_dead} wall cells destroyed");
    assert_eq!(booms, 2, "chain reaction");
    assert!(wall_dead > 0 && ignitions > 0);
    assert!(!w.pieces[0].alive && !w.pieces[1].alive, "barrel solids removed");
}

#[test]
fn debris_bounces_with_restitution_and_sleeps() {
    let mut d = Debris::new(Vec3::new(0.0, 2.1, 0.0), Vec3::ZERO, Vec3::splat(0.1), MaterialId::Wood);
    d.restitution = 0.5;
    d.friction = 0.3;
    let dt = 1.0 / 240.0;
    let (mut bounced, mut apex, mut prev_vy) = (false, 0.0f32, 0.0f32);
    for _ in 0..(240 * 6) {
        d.step(dt, 0.0, &[]);
        if !bounced && d.vel.y > 0.0 {
            bounced = true;
        }
        if bounced && prev_vy > 0.0 && d.vel.y <= 0.0 && apex == 0.0 {
            apex = d.pos.y - 0.1;
        }
        prev_vy = d.vel.y;
    }
    println!("drop 2.0 m, e=0.5 -> first apex {apex:.3} m (ideal 0.5), sleeping={}", d.sleeping);
    assert!((apex - 0.5).abs() < 0.08, "apex {apex}");
    assert!(d.sleeping && (d.pos.y - 0.1).abs() < 0.02);
    // Lands and rests on a crate top.
    let crate_box = bx([-0.5, 0.0, -0.5], [0.5, 1.0, 0.5]);
    let mut c = Debris::new(Vec3::new(0.1, 3.0, 0.0), Vec3::new(0.5, 0.0, 0.0), Vec3::splat(0.08), MaterialId::Brick);
    for _ in 0..(240 * 5) {
        c.step(dt, 0.0, &[crate_box]);
    }
    assert!(c.sleeping && (c.pos.y - 1.08).abs() < 0.03, "rest on crate: {:?}", c.pos);
}

#[test]
fn concrete_impact_gives_chips_only() {
    let mut w = DestructionWorld::new(&[(bx([0.0, 0.0, 0.0], [4.0, 2.0, 0.3]), MaterialId::Concrete, false)]);
    let d = w.apply_impact(0, Vec3::new(2.0, 1.0, 0.0), 2000.0, Vec3::Z);
    assert!(d.removed_solids.is_empty() && d.new_boxes.is_empty());
    assert_eq!(d.debris.len(), 2);
    assert!(d.debris.iter().all(|x| x.half.x < 0.05));
}

#[test]
fn plywood_fence_breaks_under_rifle_fire() {
    let mut w = DestructionWorld::new(&[(bx([-3.0, 0.0, -6.02], [3.0, 1.8, -5.98]), MaterialId::Plywood, true)]);
    let mut shots = 0;
    let rifle_j = 0.5 * 0.0079 * 715.0 * 715.0;
    while w.stats.cells_destroyed == 0 && shots < 50 {
        let p = Vec3::new(0.1, 1.0, -6.02);
        if let Some(piece) = w.piece_at(p, None) {
            w.apply_impact(piece, p, rifle_j, -Vec3::Z);
        }
        shots += 1;
    }
    println!("plywood: first cell broke after {shots} rifle hits ({rifle_j:.0} J)");
    assert!(shots <= 2);
}

#[test]
fn wood_crate_breaks_in_a_few_rifle_hits_and_blast_spares_far_lamp() {
    let mut w = DestructionWorld::new(&[(bx([5.0, 0.1, 8.5], [6.0, 1.1, 9.5]), MaterialId::Wood, true)]);
    let rifle_j = 0.5 * 0.0079 * 715.0 * 715.0;
    let mut shots = 0;
    while w.stats.cells_destroyed == 0 && shots < 20 {
        let p = Vec3::new(5.5, 0.6, 9.5);
        if let Some(piece) = w.piece_at(p, None) {
            w.apply_impact(piece, p, rifle_j, -Vec3::Z);
        }
        shots += 1;
    }
    println!("crate: first cell broke after {shots} rifle hits");
    assert!(shots <= 3);
    // Barrel blast: near cable cut, generator 3.6 m away and lamp 6.9 m away survive.
    let solids = vec![(bx([-0.3, 0.7, 15.7], [0.3, 1.6, 16.3]), MaterialId::SheetMetal, false)];
    let mut w = DestructionWorld::new(&solids);
    w.add_explosive(0, ExplosiveKind::Barrel);
    w.add_power_node(PowerNode::new(1, PowerKind::Generator, bx([-4.1, 0.0, 14.7], [-3.1, 0.8, 15.3]), vec![2, 3]));
    w.add_power_node(PowerNode::new(2, PowerKind::Cable, bx([-3.1, 0.97, 14.97], [-0.6, 1.03, 15.03]), vec![4]));
    w.add_power_node(PowerNode::new(3, PowerKind::Cable, bx([-6.6, 0.97, 14.97], [-4.1, 1.03, 15.03]), vec![5]));
    w.add_power_node(PowerNode::new(4, PowerKind::Lamp, bx([-0.75, 3.0, 10.75], [-0.45, 3.2, 11.05]), vec![]));
    w.add_power_node(PowerNode::new(5, PowerKind::Lamp, bx([-6.85, 3.0, 14.85], [-6.55, 3.2, 15.15]), vec![]));
    w.step(0.016);
    assert!(w.power.is_powered(4) && w.power.is_powered(5));
    w.apply_explosion(Vec3::new(0.0, 1.15, 16.0), 1.6e6);
    w.step(0.016);
    let alive: Vec<(u32, bool, f32)> = w.power.nodes.iter().map(|n| (n.id, n.alive, n.hp)).collect();
    println!("after blast (id, alive, hp): {alive:?}");
    assert!(!w.power.get(2).unwrap().alive, "cable next to the barrel is cut");
    assert!(w.power.get(1).unwrap().alive && w.power.get(3).unwrap().alive && w.power.get(5).unwrap().alive);
    assert!(!w.power.is_powered(4) && w.power.is_powered(5), "lamp A dark, lamp B lit");
}

/// A grenade beside a barrel: the walls answer it, the barrel's own blast is reported, the grenade's is not said twice.
#[test]
fn a_foreign_blast_is_not_echoed() {
    let build = || {
        let solids = vec![(bx([-0.3, 0.7, 15.7], [0.3, 1.6, 16.3]), MaterialId::SheetMetal, false), (bx([-2.0, 0.0, 14.0], [-1.8, 2.0, 18.0]), MaterialId::Drywall, true)];
        let mut w = DestructionWorld::new(&solids);
        w.add_explosive(0, ExplosiveKind::Barrel);
        w
    };
    let at = Vec3::new(1.0, 0.3, 16.0);
    let booms = |d: &co_destruction::Diff| d.events.iter().filter_map(|e| if let DEvent::Explosion { pos, .. } = e { Some(*pos) } else { None }).collect::<Vec<_>>();
    let (mut a, mut b) = (build(), build());
    let (old, new) = (a.apply_explosion(at, 9.0e5), b.apply_foreign_explosion(at, 9.0e5));
    assert_eq!((booms(&old).len(), booms(&new).len()), (1, 0));
    assert_eq!(a.stats.cells_destroyed, b.stats.cells_destroyed);
    assert!(b.stats.cells_destroyed > 0, "the wall still answers");
    // The barrel goes up a beat later, once, and is told once.
    let mut chain = vec![];
    for _ in 0..240 {
        chain.extend(booms(&b.step(1.0 / 60.0)));
    }
    assert!(chain.len() == 1 && chain[0].distance(at) > 0.5, "{chain:?}");
}
