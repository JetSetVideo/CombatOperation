//! MOTION7 (wave 6, rows B3 and E6): who is off his feet. `Launched` throws a living guard (`co_motion::thrown::Fall`), a dart
//! (`ConditionC` = Asleep) lays him on his side; both get up again. This system runs the clock, moves the man's `Transform` with
//! his body and tells `status.rs` through `ConditionC.pose_ready`; `animate` draws it. Corpses are thrown too. The player's own
//! flight is in `player.rs` (`Controller.flight`); here only his `pose_ready`.
use super::{DogGrip, DogHold, MotionC};
use crate::state::*;
use bevy::prelude::*;
use co_core::Aabb;
use co_motion::thrown::{choose_bed, rank_factor, Fall, Phase};

/// Walls round a loose body are looked up this often, s.
const WALLS_S: f32 = 0.1;
/// Floors this near answer for his body, m; the step of `WorldSolids::ground_height`.
const REACH_M: f32 = 2.5;
const STEP_M: f32 = 0.55;
/// Two men who get up stand at least this far apart, m.
const APART_M: f32 = 0.75;

/// Solids within reach of a body at `at` (floors he lies on come from `ground_height`).
pub fn near_walls(solids: &WorldSolids, at: Vec3, reach: f32) -> Vec<Aabb> {
    let gap = |b: &Aabb| (at - at.clamp(b.min, b.max)).with_y(0.0).length();
    let mut v: Vec<(f32, Aabb)> = solids.solids.iter().filter(|s| s.alive && s.aabb.max.y > at.y - 1.2 && s.aabb.min.y < at.y + 2.2).map(|s| (gap(&s.aabb), s.aabb)).filter(|x| x.0 < reach).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.truncate(24);
    v.into_iter().map(|x| x.1).collect()
}

/// Way to the nearest other man on this floor, m.
fn men_room(p: Vec3, others: &[Vec3]) -> f32 {
    others.iter().filter(|o| (o.y - p.y).abs() < 1.5).map(|o| (*o - p).with_y(0.0).length()).fold(9.0, f32::min)
}

/// Nobody stands up inside another man or squeezed between two drums: the nearest free place round `at` (0.75 m from everybody,
/// `tight` = a solid is nearer than his shoulders).
fn free_place(at: Vec3, others: &[Vec3], fit: impl Fn(Vec3) -> Vec3, tight: impl Fn(Vec3) -> bool) -> Vec3 {
    let room = |p: Vec3| if tight(p) { 0.0 } else { men_room(p, others) };
    let first = fit(at);
    let mut best = (room(first), first);
    for r in [0.4f32, 0.8, 1.1, 1.5] {
        for k in 0..8 {
            if best.0 >= APART_M {
                return best.1;
            }
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let p = fit(at + Vec3::new(a.cos(), 0.0, a.sin()) * r);
            // Not up a ledge.
            if (p - at).with_y(0.0).length() < r + 0.4 && (p.y - first.y).abs() < 0.6 && room(p) > best.0 + 0.05 {
                best = (room(p), p);
            }
        }
    }
    best.1
}

/// How deep the worst joint is inside a wall, m (<= 0 = none).
fn in_wall(joints: &[Vec3], walls: &[Aabb]) -> f32 {
    let depth = |p: &Vec3, b: &Aabb| (*p - b.min).min_element().min((b.max - *p).min_element());
    joints.iter().flat_map(|p| walls.iter().map(move |b| depth(p, b))).fold(0.0, f32::max)
}

type Man<'a> = (Entity, &'a Actor, &'a mut Transform, &'a mut Kinematics, &'a mut MotionC, &'a PoseC, &'a Health, Option<&'a mut ConditionC>, Option<&'a RankC>, Option<&'a Puppet>, Option<&'a super::super::player::Controller>, Has<Player>);

pub fn falls(mut commands: Commands, time: Res<Time>, solids: Res<WorldSolids>, mut thrown: EventReader<Launched>, mut q: Query<Man>, mut tele: ResMut<Telemetry>, mut walls_t: Local<f32>, mut floors: Local<Vec<Aabb>>) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return; // paused: the events wait
    }
    let dt = dt.min(0.25);
    let t0 = std::time::Instant::now();
    let asks: Vec<Launched> = thrown.read().copied().collect();
    *walls_t += dt;
    let look = *walls_t >= WALLS_S;
    if look {
        *walls_t = 0.0;
    }
    let (throws, sleeps) = (!w6_off("B3"), !w6_off("E6"));
    let mut counts = [0u32; 4];
    let mut places: Vec<(Entity, Vec3)> = q.iter().filter(|m| m.6.alive).map(|m| (m.0, m.2.translation)).collect();
    for (e, actor, mut tf, mut k, mut mc, pc, hp, mut cond, rank, puppet, ctl, is_player) in &mut q {
        let mc = &mut *mc;
        let ask = asks.iter().rfind(|l| throws && l.victim == actor.id);
        if !hp.alive {
            if let Some(l) = ask {
                mc.launch = Some((l.velocity, l.spin));
            }
            continue;
        }
        let kind = cond.as_ref().map_or(CondKind::Fine, |c| c.kind);
        if is_player {
            // He has landed when the roll takes him, and stands when it is over.
            let up = ctl.is_none_or(|c| c.flight.is_none());
            let ready = up && (kind == CondKind::Thrown || kind == CondKind::Down && ctl.is_none_or(|c| !c.rolling()));
            if let Some(c) = cond.as_mut().filter(|c| ready && !c.pose_ready) {
                c.pose_ready = true;
            }
            continue;
        }
        // The rule of `WorldSolids::ground_height` over the floors within reach: a loose body asks hundreds of times a frame.
        let here = if let Some(f) = mc.fall.as_ref().filter(|f| f.loose()) { f.rag.pos[co_body::Joint::Pelvis.index()] } else { tf.translation };
        floors.clear();
        if mc.fall.is_some() || ask.is_some() || kind == CondKind::Asleep {
            floors.extend(solids.solids.iter().filter(|s| s.alive && s.aabb.min.x < here.x + REACH_M && s.aabb.max.x > here.x - REACH_M && s.aabb.min.z < here.z + REACH_M && s.aabb.max.z > here.z - REACH_M).map(|s| s.aabb));
        }
        let ground = |x: f32, z: f32, y: f32| {
            if (x - here.x).abs() > REACH_M || (z - here.z).abs() > REACH_M {
                return solids.ground_height(x, z, y + 0.3);
            }
            floors.iter().filter(|b| b.max.y <= y + 0.3 + STEP_M && x >= b.min.x && x <= b.max.x && z >= b.min.z && z <= b.max.z).fold(solids.terrain.base(x, z), |g, b| g.max(b.max.y))
        };
        if let Some(l) = ask.filter(|l| !l.lethal) {
            let world = if pc.ragdoll { pc.pose.joints } else { co_motion::to_world(&pc.pose, tf.translation, k.body_yaw) };
            let slow = rank_factor(rank.map(|r| r.0).unwrap_or_default());
            let mut f = Fall::thrown(&world, &mc.state.props, l.velocity, l.spin, slow);
            f.rag.colliders = near_walls(&solids, tf.translation + Vec3::Y, 2.5);
            mc.fall = Some(f);
            commands.entity(e).insert(Puppet { by: PuppetBy::Thrown });
            tele.add("motion7.throws", 1.0);
            tele.set("motion7.throw_ms", l.velocity.length() as f64);
        } else if kind == CondKind::Asleep && sleeps && mc.fall.as_ref().is_none_or(|f| f.phase == Phase::Rise) {
            let y = tf.translation.y;
            let walls = near_walls(&solids, tf.translation + Vec3::Y, 1.6);
            let bed = choose_bed(tf.translation, k.body_yaw, &walls, &|x, z| ground(x, z, y));
            mc.fall = Some(Fall::asleep(&mc.state.skel, &pc.pose, tf.translation, k.body_yaw, bed));
            tele.add("motion7.sleepers", 1.0);
        }
        let Some(f) = mc.fall.as_mut() else { continue };
        let pel = if f.loose() { f.rag.pos[co_body::Joint::Pelvis.index()] } else { f.root + Vec3::Y * 0.2 };
        if look && f.loose() {
            f.rag.colliders = near_walls(&solids, pel, 1.8);
        }
        let y = pel.y;
        f.step(dt, &mc.state.skel, &|x, z| ground(x, z, y));
        k.velocity = Vec3::ZERO;
        k.gait = Gait::Idle;
        if f.loose() {
            let pel = f.rag.pos[co_body::Joint::Pelvis.index()];
            tf.translation = pel.with_y(ground(pel.x, pel.z, pel.y));
            // What threw him may still touch him in the first moment: counted from 0.3 s on.
            let deep = if f.t > 0.3 { in_wall(&f.rag.pos, &f.rag.colliders) } else { 0.0 };
            for (key, v) in [("motion7.throw_wall_cm", deep * 100.0), ("motion7.throw_bone_pct", f.rag.max_bone_error() * 100.0)] {
                let was = tele.counters.get(key).copied().unwrap_or(0.0);
                tele.set(key, was.max(v as f64));
            }
            tele.set("motion7.throw_dist_m", f.distance() as f64);
        }
        // Landed: Thrown -> Down.
        if kind == CondKind::Thrown && f.landed() {
            if let Some(c) = cond.as_mut().filter(|c| !c.pose_ready) {
                c.pose_ready = true;
                tele.add("motion7.throw_landed", 1.0);
                tele.set("motion7.throw_land_s", f.t as f64);
            }
        }
        // Up again: a thrown man when he lies still, a sleeper when he is awake.
        let wake = f.asleep && f.phase == Phase::Lie && kind != CondKind::Asleep;
        if f.ready() || wake {
            let world = if f.loose() { f.rag.joints() } else { co_motion::to_world(&pc.pose, f.root, f.yaw) };
            let stand = |p: Vec3| {
                let at = super::super::player::collide(&solids, p.with_y(ground(p.x, p.z, p.y)), super::super::player::RADIUS, super::super::player::HEIGHT);
                at.with_y(ground(at.x, at.z, p.y))
            };
            let tight = |p: Vec3| {
                let r = super::super::player::RADIUS - 0.03;
                floors.iter().any(|b| b.max.y > p.y + STEP_M && b.min.y < p.y + super::super::player::HEIGHT && (p - p.clamp(b.min, b.max)).with_y(0.0).length() < r)
            };
            let y = world[co_body::Joint::Pelvis.index()].y;
            let others: Vec<Vec3> = places.iter().filter(|p| p.0 != e).map(|p| p.1).collect();
            f.rise(&mc.state.skel, &world, &|x, z| ground(x, z, y), |p| {
                // Nor on the far side of a thin wall: at chest height the way there is open.
                let from = p.with_y(ground(p.x, p.z, p.y) + 1.0);
                let walled = |q: Vec3| {
                    let d = (q - from).with_y(0.0);
                    d.length() > 0.01 && solids.raycast(&co_core::Ray::new(from, d.normalize()), d.length()).is_some()
                };
                free_place(p, &others, stand, |q| tight(q) || walled(q))
            });
            // The next one who gets up in this frame sees him here.
            places.iter_mut().filter(|p| p.0 == e).for_each(|p| p.1 = f.root);
            (tf.translation, k.body_yaw, k.grounded) = (f.root, f.yaw, true);
            tf.rotation = Quat::from_rotation_y(f.yaw);
            k.stance = Stance::Stand;
            mc.drawn_aim = None;
            // The standing pose he rises into starts fresh here: planted feet of where he stood before are gone.
            let seed = mc.state.idle_seed;
            mc.state = co_motion::MotionState::new(mc.state.props);
            mc.state.idle_seed = seed;
            tele.add("motion7.get_ups", 1.0);
        } else if f.phase == Phase::Rise {
            // Nobody else moves him while he gets up.
            (tf.translation, k.body_yaw) = (f.root, f.yaw);
            tf.rotation = Quat::from_rotation_y(f.yaw);
        }
        counts[match f.phase {
            _ if f.asleep && f.phase == Phase::Lie => 3,
            Phase::Fly => 0,
            Phase::Lie => 1,
            Phase::Rise => 2,
        }] += 1;
        if f.done() {
            if let Some(c) = cond.as_mut().filter(|c| c.kind == CondKind::Down) {
                c.pose_ready = true;
            }
            if puppet.is_some_and(|p| p.by == PuppetBy::Thrown) {
                commands.entity(e).remove::<Puppet>();
            }
            mc.fall = None;
            tele.add("motion7.on_feet", 1.0);
        }
    }
    for (key, n) in ["motion7.men_flying", "motion7.men_down", "motion7.men_rising", "motion7.men_asleep"].into_iter().zip(counts) {
        tele.set(key, n as f64);
    }
    let us = t0.elapsed().as_secs_f64() * 1e6;
    tele.set("motion7_falls_us", us);
    if counts[0] + counts[1] > 0 {
        // Frames with a man on the loose: sum and number, for a mean.
        tele.add("motion7.loose_sum_us", us);
        tele.add("motion7.loose_n", 1.0);
    }
}

/// Row E7: `DogGrip` -> `DogHold` on the man. QA `CO_MOTION7_DOG=<line|strain|release|bitten>@<s>`: a dog that is not there, on
/// the guard nearest the agent (`bitten`: on the agent, shaken off after 1.5 s).
#[allow(clippy::type_complexity)]
pub fn dog_grips(mut commands: Commands, time: Res<Time>, mut grips: EventReader<DogGrip>, mut qa: Local<Option<Option<(String, f32)>>>, mut men: Query<(Entity, &Actor, &Transform, Option<&mut DogHold>, Has<Player>)>) {
    use co_motion::dogfolk::{Hold, SHAKE_S};
    let mut now: Vec<DogGrip> = grips.read().copied().collect();
    let qa = qa.get_or_insert_with(|| {
        let v = std::env::var("CO_MOTION7_DOG").ok()?;
        let (what, t) = v.split_once('@')?;
        Some((what.to_string(), t.parse().ok()?))
    });
    if let Some((what, t0)) = qa.as_ref().filter(|q| time.elapsed_secs() > q.1) {
        let t = time.elapsed_secs() - t0;
        let me = men.iter().find(|m| m.4).map(|m| (m.1.id, *m.2));
        let guard = me.and_then(|(_, at)| men.iter().filter(|m| !m.4).min_by(|a, b| a.2.translation.distance(at.translation).total_cmp(&b.2.translation.distance(at.translation))).map(|m| (m.1.id, *m.2)));
        let hold = match what.as_str() {
            "line" => Some(Hold::Line { strain: 0.0 }),
            "strain" => Some(Hold::Line { strain: t }),
            "release" => (t < co_motion::dogfolk::RELEASE_S).then_some(Hold::Release { t }),
            _ => (t < 1.5 + SHAKE_S).then_some(Hold::Bitten { t, shake: (t > 1.5).then_some(t - 1.5) }),
        };
        if let (Some(hold), Some((man, at))) = (hold, if matches!(hold, Some(Hold::Bitten { .. })) { me } else { guard }) {
            let dog = match hold {
                Hold::Line { strain } => Vec3::new(-0.42, 0.55, -0.10).lerp(Vec3::new(-0.35, 0.60, -1.45), strain.min(1.0)),
                Hold::Release { .. } => Vec3::new(-0.42, 0.55, -0.10),
                Hold::Bitten { .. } => Vec3::new(-0.2, 0.9, -0.7),
            };
            now.push(DogGrip { man, hold, at: at.transform_point(dog) });
        }
    }
    for g in now {
        let Some((e, _, _, old, _)) = men.iter_mut().find(|m| m.1.id == g.man) else { continue };
        match old {
            Some(mut h) => (h.hold, h.at, h.age) = (g.hold, g.at, 0.0),
            None => {
                commands.entity(e).insert(DogHold { hold: g.hold, at: g.at, w: 0.0, age: 0.0 });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_men_never_rise_in_one_place() {
        let free = |p: Vec3| p;
        let at = Vec3::new(3.0, 0.0, -2.0);
        assert_eq!(free_place(at, &[], free, |_| false), at, "alone he stands where he lay");
        for others in [vec![at], vec![at + Vec3::X * 0.2, at - Vec3::Z * 0.5]] {
            let p = free_place(at, &others, free, |_| false);
            let gap = others.iter().map(|o| o.distance(p)).fold(9.0, f32::min);
            assert!(gap >= APART_M && p.distance(at) <= 1.2, "{gap} {p}");
        }
        // A wall at x > 3.1: he goes to the other side.
        let wall = |p: Vec3| Vec3::new(p.x.min(3.1), p.y, p.z);
        let p = free_place(at, &[at], wall, |_| false);
        assert!(p.x <= 3.1 && p.distance(at) >= APART_M, "{p}");
        // Somebody a floor higher is not in his way.
        assert_eq!(free_place(at, &[at + Vec3::Y * 3.0], free, |_| false), at);
    }

    /// The real system with the real clock of `ConditionC`; rows B3 and E6 must be open (`CO_W6_ON=B3,E6` or `ALL`).
    struct Yard {
        w: World,
        run: Schedule,
    }

    impl Yard {
        fn new() -> Self {
            let mut w = World::new();
            w.insert_resource(Time::<()>::default());
            w.insert_resource(WorldSolids::default());
            w.insert_resource(Telemetry::default());
            w.init_resource::<Events<Launched>>();
            let mut run = Schedule::default();
            run.add_systems(falls);
            Self { w, run }
        }
        fn man(&mut self, id: u32, at: Vec3) -> Entity {
            let state = co_motion::MotionState::new(co_body::Proportions::default());
            let pose = PoseC { pose: state.skel.rest_pose(), ragdoll: false };
            let mc = MotionC { state, ragdoll: None, last_hit: None, windup: 0.0, footfall_buf: vec![], rag_ground_t: 0.0, rag_age: 0.0, hit_clock: None, drawn_aim: None, last_aim: None, fall: None, launch: None, since_shot: 99.0 };
            self.w.spawn((Bot, Actor { id: co_core::EntityId(id), team: 1 }, Transform::from_translation(at), Kinematics { grounded: true, ..default() }, mc, pose, Health::default(), ConditionC::default())).id()
        }
        fn throw(&mut self, e: Entity, velocity: Vec3) {
            let victim = self.w.get::<Actor>(e).unwrap().id;
            self.w.get_mut::<ConditionC>(e).unwrap().apply(CondKind::Thrown, 0.0, None);
            self.w.send_event(Launched { victim, velocity, spin: Vec3::X, lethal: false });
        }
        fn tick(&mut self) {
            let dt = 1.0 / 60.0;
            self.w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(dt));
            let mut q = self.w.query::<&mut ConditionC>();
            q.iter_mut(&mut self.w).for_each(|mut c| c.tick(dt));
            self.run.run(&mut self.w);
            self.w.resource_mut::<Events<Launched>>().update();
        }
    }

    #[test]
    fn a_thrown_guard_lands_rises_and_is_his_own_master_again() {
        if w6_off("B3") {
            return;
        }
        let mut y = Yard::new();
        // A wall 1.5 m behind them; both are blown at it and would end in one place.
        let wall = Aabb::new(Vec3::new(-6.0, 0.0, -1.8), Vec3::new(6.0, 4.0, -1.5));
        y.w.resource_mut::<WorldSolids>().solids.push(Solid { aabb: wall, material: co_core::MaterialId::Concrete, chunk: 0, alive: true, entity: None, surface: co_core::Surface::of(co_core::MaterialId::Concrete, "") });
        let men = [y.man(100, Vec3::new(0.0, 0.0, 0.0)), y.man(101, Vec3::new(0.3, 0.0, 0.0))];
        men.iter().for_each(|e| y.throw(*e, Vec3::new(0.0, 2.2, -4.0)));
        let mut seen = vec![];
        for n in 0..400 {
            y.tick();
            let kind = y.w.get::<ConditionC>(men[0]).unwrap().kind;
            if seen.last() != Some(&kind) {
                seen.push(kind);
            }
            if n == 5 {
                assert!(men.iter().all(|e| y.w.get::<Puppet>(*e).is_some_and(|p| p.by == PuppetBy::Thrown)));
            }
        }
        assert_eq!(seen, [CondKind::Thrown, CondKind::Down, CondKind::Fine]);
        let at = men.map(|e| y.w.get::<Transform>(e).unwrap().translation);
        for (e, p) in men.iter().zip(at) {
            assert!(y.w.get::<Puppet>(*e).is_none() && y.w.get::<MotionC>(*e).unwrap().fall.is_none());
            assert!(p.z > -1.5 + 0.34 && p.z < -0.3 && p.y.abs() < 0.01, "{p}");
        }
        assert!(at[0].distance(at[1]) >= APART_M - 0.01, "{at:?}");
        assert!(y.w.resource::<Telemetry>().counters["motion7.throw_wall_cm"] < 0.5);
    }

    /// Four men thrown at a wall 12 cm thick: enough of a crowd that the places before it run short; nobody rises behind it.
    #[test]
    fn nobody_rises_on_the_far_side_of_a_thin_wall() {
        if w6_off("B3") {
            return;
        }
        let mut y = Yard::new();
        let wall = Aabb::new(Vec3::new(-6.0, 0.0, -1.12), Vec3::new(6.0, 3.0, -1.0));
        y.w.resource_mut::<WorldSolids>().solids.push(Solid { aabb: wall, material: co_core::MaterialId::Wood, chunk: 0, alive: true, entity: None, surface: co_core::Surface::of(co_core::MaterialId::Wood, "") });
        let men: Vec<Entity> = (0..4).map(|i| y.man(100 + i, Vec3::new(i as f32 * 0.25, 0.0, 0.0))).collect();
        men.iter().for_each(|e| y.throw(*e, Vec3::new(0.0, 1.5, -3.5)));
        (0..500).for_each(|_| y.tick());
        let at: Vec<Vec3> = men.iter().map(|e| y.w.get::<Transform>(*e).unwrap().translation).collect();
        println!("thin wall: {at:.2?}");
        assert!(at.iter().all(|p| p.z > -1.0 + 0.3), "{at:?}");
        for (i, a) in at.iter().enumerate() {
            assert!(at[i + 1..].iter().all(|b| a.distance(*b) >= APART_M - 0.01), "{at:?}");
        }
    }

    /// Drums as `drums.rs` keeps them: boxes of 0.6 x 0.6 x 0.9 m lying round him and one on his legs. He comes up beside them.
    #[test]
    fn a_guard_thrown_among_drums_stands_up_clear_of_them() {
        if w6_off("B3") {
            return;
        }
        for (n, dir) in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].into_iter().enumerate() {
            let mut y = Yard::new();
            let mut boxes = vec![];
            for (x, z) in [(0.55, 0.0), (-0.9, 0.3), (0.2, 1.1), (0.9, -0.9), (-0.4, -1.2), (1.6, 0.2), (-1.7, -0.4)] {
                let c = Vec3::new(x, 0.3, z);
                let b = Aabb::new(c - Vec3::new(0.3, 0.3, 0.45), c + Vec3::new(0.3, 0.3, 0.45));
                boxes.push(b);
                y.w.resource_mut::<WorldSolids>().solids.push(Solid { aabb: b, material: co_core::MaterialId::SheetMetal, chunk: 0, alive: true, entity: None, surface: co_core::Surface::of(co_core::MaterialId::SheetMetal, "") });
            }
            let e = y.man(100, Vec3::ZERO);
            y.throw(e, dir * 2.0 + Vec3::Y * 0.6);
            let mut on_feet = 0;
            for t in 0..600 {
                y.tick();
                if y.w.get::<MotionC>(e).unwrap().fall.is_none() {
                    on_feet = t;
                    break;
                }
            }
            let p = y.w.get::<Transform>(e).unwrap().translation;
            let deep = y.w.resource::<Telemetry>().counters["motion7.throw_wall_cm"];
            println!("drums {n}: up after {:.1} s at {p:.2}, deepest joint {deep:.1} cm in a drum", on_feet as f32 / 60.0);
            assert!(on_feet > 0 && deep < 6.0, "{n}: {on_feet} {deep}");
            for b in &boxes {
                let near = p.clamp(b.min, b.max);
                assert!((p - near).with_y(0.0).length() > super::super::super::player::RADIUS - 0.03 || p.y >= b.max.y - 0.01, "{n}: stands in a drum at {p}, {b:?}");
            }
        }
    }

    #[test]
    fn a_sleeper_lies_until_he_wakes_and_a_dead_man_is_thrown_too() {
        if w6_off("B3") || w6_off("E6") {
            return;
        }
        let mut y = Yard::new();
        let e = y.man(100, Vec3::ZERO);
        y.w.get_mut::<ConditionC>(e).unwrap().apply(CondKind::Asleep, 3.0, None);
        (0..120).for_each(|_| y.tick());
        assert_eq!(y.w.get::<MotionC>(e).unwrap().fall_phase(), Some(Phase::Lie));
        (0..360).for_each(|_| y.tick());
        assert!(y.w.get::<MotionC>(e).unwrap().fall.is_none(), "awake and up");
        let dead = y.man(101, Vec3::new(9.0, 0.0, 0.0));
        y.w.get_mut::<Health>(dead).unwrap().alive = false;
        y.w.send_event(Launched { victim: co_core::EntityId(101), velocity: Vec3::Y, spin: Vec3::ZERO, lethal: true });
        y.tick();
        assert_eq!(y.w.get::<MotionC>(dead).unwrap().launch, Some((Vec3::Y, Vec3::ZERO)));
    }
}
