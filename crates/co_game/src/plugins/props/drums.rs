//! Wave 6, lane PROPS, row E2: the drums behind the rope. Rules: `co_destruction::drums`; places: `LevelDef.drum_ramps`.
//!
//! * The rope goes by hand (`Hand::CutRope`; ARMS sets `InteractiveC.on = false`), by a round (it is a thin solid) or by a blast.
//! * A drum that meets a man: `Launched` (0.7 x its speed, 15 deg up, 120 deg/s) + one `BodyHit`; over 5 m/s a guard dies, the
//!   agent loses 60 % of his health. Fire: only `Explosion`, `Ignite` and `GameEvent::Ignited` light oil. A round never does.
//! * Burning oil lights the barrels it reaches (one owner of barrels: `PropSim`).
//! * Colliders: one solid per drum. While they roll they are moved without waking the navigation; at rest it is told once.
//!
//! Telemetry: `drums_n`, `drums_rolling`, `drums_rope` (0 taut 1 creaking 2 gone), `drums_burst`, `drums_puddles`, `drums_lit`,
//! `drums_blp`, `drums_hits`, `drums_kills`, `drums_first_foot_s`, `drums_rest_s`, `drums_far_m`, `drums_us`.
//! QA: `CO_PROPS6_CUT=<s>` cuts every rope at that second; `CO_PROPS6_FLAME=<s>` holds a flame to the first puddle then.
use super::*;
use co_core::{CueId, Ray};
use co_destruction::drums::*;
use co_input::context::{Candidate, Hand, Target};

pub const DRUM_SOURCE: EntityId = EntityId(u32::MAX - 12);
const ROPE_ID: u32 = 8960;
/// `SoundCue.hold` ids of this file: 40 + 2 k creak, 41 + 2 k roll.
const HOLD: u32 = 40;
const MAX_PUDDLES: usize = 18;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn.after(spawn_props))
        .add_systems(Update, submit.in_set(ContextSet::Submit).run_if(resource_exists::<Drums>))
        .add_systems(Update, (run, draw).chain().in_set(CoSet::Destruction).after(props_sim).run_if(resource_exists::<Drums>));
}

struct Ramp {
    pile: Pile,
    rope: [Vec3; 2],
    cut: Vec3,
    /// Indices in `WorldSolids`.
    solids: Vec<usize>,
    rope_solid: usize,
    drums: Vec<Entity>,
    /// Whole rope, then its two ends.
    ropes: [Entity; 3],
    puddles: Vec<Entity>,
    by: EntityId,
}

#[derive(Resource)]
struct Drums {
    ramps: Vec<Ramp>,
    ev: Events6,
    /// Last hit per actor, sim time.
    hit_at: HashMap<EntityId, f32>,
    burn_at: HashMap<EntityId, f32>,
    noise_cd: f32,
    clang_cd: f32,
    cut_at: Option<f32>,
    flame_at: Option<f32>,
    oil: [Handle<StandardMaterial>; 2],
    t: f32,
}

/// Counters.
#[derive(Default)]
struct Events6 {
    blp: u32,
    lit: u32,
    hits: u32,
    kills: u32,
    foot_s: f32,
    rest_s: f32,
}

#[derive(Component)]
struct RopeC;

fn env_s(k: &str) -> Option<f32> {
    std::env::var(k).ok()?.parse().ok()
}

fn spawn(mut commands: Commands, args: Res<Args>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut solids: ResMut<WorldSolids>) {
    let defs = co_world::maps::level(args.mission).or_else(|| co_world::maps::level(0)).map(|l| l.drum_ramps).unwrap_or_default();
    if defs.is_empty() {
        return;
    }
    let cyl = meshes.add(Cylinder::new(0.5, 1.0));
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let mut mat = |r: f32, g: f32, b: f32, rough: f32| mats.add(StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: rough, ..default() });
    let (hoop, lid, hemp, bung) = (mat(0.10, 0.12, 0.13, 0.7), mat(0.86, 0.82, 0.68, 0.7), mat(0.80, 0.66, 0.40, 0.9), mat(0.80, 0.14, 0.10, 0.6));
    let oil = [mat(0.07, 0.055, 0.05, 0.08), mat(0.03, 0.03, 0.03, 1.0)];
    let mut ramps = vec![];
    for (k, d) in defs.iter().enumerate() {
        let [r, len] = d.drum;
        let skin = if d.contents == "diesel" { mat(0.16, 0.34, 0.44, 0.6) } else { mat(0.72, 0.46, 0.12, 0.6) };
        let part = |c: &mut Commands, root: Entity, mesh: &Handle<Mesh>, m: &Handle<StandardMaterial>, t: Transform| {
            let e = c.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()), t)).id();
            c.entity(root).add_child(e);
        };
        let mut drums = vec![];
        for p in &d.drums {
            // Local Y = the axis of the drum.
            let root = commands.spawn((Transform::from_translation(*p), Visibility::Inherited, PropsEnt, Name::new("OilDrum"))).id();
            part(&mut commands, root, &cyl, &skin, Transform::from_scale(Vec3::new(r * 2.0, len, r * 2.0)));
            for y in [-0.5, -0.17, 0.17, 0.5] {
                part(&mut commands, root, &cyl, &hoop, Transform::from_xyz(0.0, y * (len - 0.03), 0.0).with_scale(Vec3::new(r * 2.06, 0.035, r * 2.06)));
            }
            for s in [-1.0f32, 1.0] {
                part(&mut commands, root, &cyl, &lid, Transform::from_xyz(0.0, s * (len * 0.5 + 0.004), 0.0).with_scale(Vec3::new(r * 1.8, 0.01, r * 1.8)));
                // Off the middle: this is what the eye follows when it turns.
                part(&mut commands, root, &cyl, &bung, Transform::from_xyz(r * 0.55, s * (len * 0.5 + 0.012), 0.0).with_scale(Vec3::new(0.12, 0.03, 0.12)));
            }
            part(&mut commands, root, &cube, &lid, Transform::from_xyz(r * 0.99, 0.0, 0.0).with_scale(Vec3::new(0.02, len * 0.26, r * 0.8)));
            drums.push(root);
        }
        let ropes = std::array::from_fn(|i| {
            let v = if i == 0 { Visibility::Inherited } else { Visibility::Hidden };
            commands.spawn((Mesh3d(cyl.clone()), MeshMaterial3d(hemp.clone()), Transform::default(), v, PropsEnt, Name::new("DrumRope"))).id()
        });
        let it = InteractiveC { id: ROPE_ID + k as u32, kind: co_world::InteractiveKind::Safe, on: true, hp: 100.0, links: vec![] };
        commands.spawn((Name::new("DrumRopeCut"), RopeC, it, Transform::from_translation(d.cut), Visibility::Hidden));
        let puddles = (0..MAX_PUDDLES)
            .map(|_| commands.spawn((Mesh3d(cyl.clone()), MeshMaterial3d(oil[0].clone()), Transform::default(), Visibility::Hidden, PropsEnt, Name::new("OilPuddle"))).id())
            .collect();
        let pile = Pile::new(&d.drums, r, len, d.foot, d.roll, d.lane, 0xE2 + d.id as u64);
        let mut push = |aabb: Aabb, material: MaterialId| {
            solids.solids.push(Solid { aabb, material, chunk: PROP_CHUNK, alive: true, entity: None, surface: co_core::Surface::of(material, "") });
            solids.solids.len() - 1
        };
        let ids = (0..d.drums.len()).map(|i| push(pile.aabb(i), MaterialId::SheetMetal)).collect();
        let rope_box = Aabb::new(d.rope[0].min(d.rope[1]) - Vec3::splat(0.03), d.rope[0].max(d.rope[1]) + Vec3::splat(0.03));
        let rope_solid = push(rope_box, MaterialId::Fabric);
        ramps.push(Ramp { pile, rope: d.rope, cut: d.cut, solids: ids, rope_solid, drums, ropes, puddles, by: DRUM_SOURCE });
    }
    info!("drums: {} ramp(s), {} drums, {}", ramps.len(), ramps.iter().map(|r| r.drums.len()).sum::<usize>(), defs[0].contents);
    commands.insert_resource(Drums {
        ramps,
        ev: default(),
        hit_at: default(),
        burn_at: default(),
        noise_cd: 0.0,
        clang_cd: 0.0,
        cut_at: env_s("CO_PROPS6_CUT"),
        flame_at: env_s("CO_PROPS6_FLAME"),
        oil,
        t: 0.0,
    });
}

/// CUT on the tag while the rope is whole. ARMS runs the knife.
fn submit(st: Res<Drums>, player: Query<&Transform, With<Player>>, solids: Res<WorldSolids>, mut out: ResMut<ContextCandidates>) {
    let Ok(me) = player.single() else { return };
    for (k, r) in st.ramps.iter().enumerate().filter(|(_, r)| r.pile.rope == Rope::Taut) {
        let up = r.cut.y - me.translation.y;
        let dist = (r.cut - me.translation).with_y(0.0).length();
        if dist > 1.5 || !(0.0..=2.7).contains(&up) {
            continue;
        }
        let eye = me.translation + Vec3::Y * 1.62;
        // The post the rope is tied to stands 0.4 m beside the cut: it is no obstacle.
        let d = r.cut - eye;
        let clear = !solids.raycast(&Ray::new(eye, d.normalize_or(Vec3::Y)), (d.length() - 0.75).max(0.0)).is_some_and(|(i, _)| i != r.rope_solid && solids.solids[i].material.props().transparency < 0.5);
        out.0.push(Candidate { hand: Hand::CutRope, target: Target::Interactive(ROPE_ID + k as u32), pos: r.cut, range: 1.5, dist, clear, any_angle: false, word: Hand::CutRope.word() });
    }
}

fn near_line(p: Vec3, [a, b]: [Vec3; 2]) -> f32 {
    let ab = b - a;
    p.distance(a + ab * ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0))
}

type Men<'w, 's> = Query<'w, 's, (&'static Actor, &'static GlobalTransform, &'static Health, Has<Player>)>;

#[derive(bevy::ecs::system::SystemParam)]
struct Out<'w> {
    thrown: EventWriter<'w, Launched>,
    cond: EventWriter<'w, ConditionRequest>,
    cue: EventWriter<'w, SoundCue>,
}

#[allow(clippy::too_many_arguments)]
fn run(
    time: Res<Time>,
    mut st: ResMut<Drums>,
    mut rt: ResMut<PropsRt>,
    mut solids: ResMut<WorldSolids>,
    mut bus: SimBus,
    mut blasts: EventReader<Explosion>,
    mut fires: EventBus<Ignite>,
    pv: Res<ProjectileView>,
    ropes: Query<&InteractiveC, With<RopeC>>,
    men: Men,
    mut out: Out,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let (st, rt) = (&mut *st, &mut *rt);
    let dt = time.delta_secs().min(0.25);
    st.t += dt;
    st.noise_cd -= dt;
    st.clang_cd -= dt;
    if rt.grid.len != solids.solids.len() {
        rt.grid.sync(&solids);
    }
    // --- what happened to the world this frame
    let mut rounds: Vec<(Vec3, Vec3, Option<EntityId>)> = vec![];
    let mut flames: Vec<(Vec3, f32)> = vec![];
    for ev in bus.read_new() {
        match ev {
            GameEvent::Impact { projectile, pos, normal, .. } => rounds.push((pos, normal, pv.list.iter().find(|p| p.id == projectile).map(|p| p.shooter))),
            GameEvent::Penetration { projectile, entry, .. } => rounds.push((entry, Vec3::ZERO, pv.list.iter().find(|p| p.id == projectile).map(|p| p.shooter))),
            GameEvent::Ignited { pos, .. } => flames.push((pos, 0.3)),
            _ => {}
        }
    }
    flames.extend(fires.read_new().iter().map(|f| (f.pos, f.radius)));
    let blasts: Vec<_> = blasts.read().cloned().collect();
    flames.extend(blasts.iter().map(|b| (b.pos, b.radius * 0.5)));
    let me = men.iter().find(|m| m.3).map(|m| m.0.id);
    for (k, r) in st.ramps.iter_mut().enumerate() {
        let terrain = &solids.terrain;
        let grid = &rt.grid;
        let sim = &rt.sim;
        let s = &*solids;
        let rad = r.pile.r;
        // Only what lies under the drum is ground: a kerb of 25 cm at most, anything higher is a wall.
        let ground = |p: Vec3| grid.ground(s, p - Vec3::Y * (0.30 + rad)).max(terrain.base(p.x, p.z));
        let blocked = |b: &Aabb| grid.blocked(s, b) || sim.props.iter().any(|p| p.solid() && p.aabb().intersects(b));
        let yard = Yard { ground: &ground, blocked: &blocked };
        // --- rope
        if r.pile.rope == Rope::Taut {
            let hand = ropes.iter().any(|i| i.id == ROPE_ID + k as u32 && !i.on);
            let round = rounds.iter().find(|h| near_line(h.0, r.rope) < 0.08);
            let blast = blasts.iter().find(|b| near_line(b.pos, r.rope) < b.radius * 0.6);
            if hand || round.is_some() || blast.is_some() || st.cut_at.is_some_and(|t| st.t >= t) {
                r.by = blast.map(|b| b.by).or(round.and_then(|h| h.2)).or(me).unwrap_or(DRUM_SOURCE);
                r.pile.cut();
            }
        }
        // --- rounds and flames
        for (p, n, _) in &rounds {
            let hit = (0..r.pile.drums.len()).find(|&i| {
                let b = r.pile.aabb(i);
                p.clamp(b.min, b.max).distance(*p) < 0.06
            });
            match hit {
                Some(i) => r.pile.shoot_drum(i, &yard),
                None if n.y > 0.7 => {
                    r.pile.shoot_ground(*p);
                }
                None => {}
            }
        }
        for (p, rr) in &flames {
            r.pile.flame(*p, *rr);
        }
        if st.flame_at.is_some_and(|t| st.t >= t) && !r.pile.puddles.is_empty() {
            st.flame_at = None;
            let p = r.pile.puddles[0].pos;
            r.pile.flame(p, 0.1);
        }
        r.pile.step(dt, &yard);
        if st.ev.foot_s == 0.0 && r.pile.loose() && r.pile.drums.iter().any(|d| r.pile.past_foot(d.pos) > 0.0) {
            st.ev.foot_s = r.pile.t + CREAK_S;
        }
        // --- what the pile says
        let cue = |cue: CueId, pos: Vec3, vel: Vec3, loud: f32, dur_s: f32, surface: co_core::Surface, hold: Option<u32>| SoundCue { cue, pos, normal: None, vel, loud, dur_s, surface, source: DRUM_SOURCE, hold };
        use co_core::Surface::{Metal, Water, Wood};
        if matches!(r.pile.rope, Rope::Creaking(_)) {
            out.cue.write(cue(CueId::Rope, r.cut, Vec3::ZERO, 0.25, CREAK_S, Wood, Some(HOLD + 2 * k as u32)));
        }
        let moving: Vec<&Drum> = r.pile.drums.iter().filter(|d| !d.resting && d.vel.length() > 0.8).collect();
        if !moving.is_empty() {
            let n = moving.len() as f32;
            let (c, v) = moving.iter().fold((Vec3::ZERO, Vec3::ZERO), |a, d| (a.0 + d.pos / n, a.1 + d.vel / n));
            // One word for the whole pack, on the ground under it.
            out.cue.write(cue(CueId::Drum, c, v, 0.55, 1.0, Metal, Some(HOLD + 1 + 2 * k as u32)));
            if st.noise_cd <= 0.0 {
                st.noise_cd = 0.8;
                bus.emit(GameEvent::Noise { pos: c, loudness: 0.7, kind: NoiseKind::Impact, source: DRUM_SOURCE });
            }
        }
        for e in r.pile.drain() {
            match e {
                DrumEvent::Creak => {}
                DrumEvent::Snap => {
                    solids.solids[r.rope_solid].alive = false;
                    out.cue.write(cue(CueId::Rope, r.cut, Vec3::ZERO, 0.4, 0.0, Wood, None));
                }
                DrumEvent::Clang { pos, speed } if st.clang_cd <= 0.0 && speed > 1.5 => {
                    st.clang_cd = 0.35;
                    out.cue.write(cue(CueId::Metal, pos, Vec3::ZERO, (speed * 0.1).min(0.6), 0.0, Metal, None));
                }
                DrumEvent::Clang { .. } => {}
                DrumEvent::Burst { pos, .. } => {
                    out.cue.write(cue(CueId::Liquid, pos, Vec3::ZERO, 0.5, 0.0, Water, None));
                    bus.emit(GameEvent::Noise { pos, loudness: 0.8, kind: NoiseKind::Impact, source: DRUM_SOURCE });
                }
                DrumEvent::Blp { pos } => {
                    st.ev.blp += 1;
                    out.cue.write(cue(CueId::Liquid, pos, Vec3::ZERO, 0.08, 0.0, Water, None));
                }
                DrumEvent::Lit { pos } => {
                    st.ev.lit += 1;
                    // No cue here: FX writes its own word for every `Ignite`.
                    bus.emit(GameEvent::Noise { pos, loudness: 0.6, kind: NoiseKind::Impact, source: DRUM_SOURCE });
                }
                DrumEvent::Fire { pos, radius, seconds } => {
                    fires.emit(Ignite { pos, radius, seconds, jet_dir: None });
                    for i in 0..rt.sim.props.len() {
                        let b = rt.sim.props[i].aabb();
                        if rt.sim.props[i].solid() && rt.sim.props[i].burning <= 0.0 && pos.clamp(b.min, b.max).distance(pos) < radius {
                            rt.credit[i] = Some(r.by);
                            rt.sim.ignite_prop(i);
                        }
                    }
                }
                DrumEvent::AtRest => st.ev.rest_s = r.pile.t + CREAK_S,
            }
        }
        // --- men in the way
        for (a, gt, hp, is_player) in men.iter().filter(|m| m.2.alive) {
            let feet = gt.translation();
            let struck = r.pile.drums.iter().enumerate().filter(|(_, d)| !d.resting && d.vel.length() > KNOCK_MS).find(|(i, d)| {
                let b = r.pile.aabb(*i);
                let q = feet.clamp(b.min, b.max);
                (q - feet).with_y(0.0).length() < 0.32 && b.min.y < feet.y + 1.7 && b.max.y > feet.y && (feet - d.pos).dot(d.vel) > 0.0
            });
            if let Some((_, d)) = struck.filter(|_| st.hit_at.get(&a.id).is_none_or(|t| st.t - t > 1.5)) {
                st.hit_at.insert(a.id, st.t);
                let v = d.vel.with_y(0.0);
                let (speed, dir) = (v.length(), v.normalize_or(r.pile.roll));
                let lethal = !is_player && speed > KILL_MS;
                let up = 15f32.to_radians();
                let velocity = (dir * up.cos() + Vec3::Y * up.sin()) * speed * 0.7;
                let spin = Vec3::Y.cross(dir) * 120f32.to_radians();
                out.thrown.write(Launched { victim: a.id, velocity, spin, lethal });
                if !lethal {
                    out.cond.write(ConditionRequest { victim: a.id, kind: CondKind::Thrown, seconds: 0.0, by: Some(r.by) });
                }
                let damage = if lethal { hp.hp * 2.0 + 200.0 } else if is_player { hp.max * 0.6 } else { hp.max * 0.3 };
                bus.emit(GameEvent::BodyHit { victim: a.id, shooter: r.by, part: co_core::BodyPart::Abdomen, pos: feet + Vec3::Y * 0.6, dir, damage, energy_j: 0.0, projectile: None });
                st.ev.hits += 1;
                st.ev.kills += lethal as u32;
            }
            if r.pile.puddles.iter().any(|q| q.flame_at(feet)) && st.burn_at.get(&a.id).is_none_or(|t| st.t - t > 0.5) {
                st.burn_at.insert(a.id, st.t);
                bus.emit(GameEvent::BodyHit { victim: a.id, shooter: r.by, part: co_core::BodyPart::Abdomen, pos: feet + Vec3::Y * 0.4, dir: Vec3::Y, damage: 12.0, energy_j: 0.0, projectile: None });
            }
        }
        // --- colliders: silent while they roll, one real write when they lie still
        let rolling = r.pile.rolling();
        let mut late = false;
        for (i, &ws) in r.solids.iter().enumerate() {
            let b = r.pile.aabb(i);
            let quiet = solids.bypass_change_detection();
            if quiet.solids[ws].aabb != b {
                quiet.solids[ws].aabb = b;
                late = !rolling;
            }
        }
        if late {
            solids.set_changed();
        }
    }
    let sum = |f: &dyn Fn(&Ramp) -> usize| st.ramps.iter().map(f).sum::<usize>() as f64;
    tel.set("drums_n", sum(&|r| r.drums.len()));
    tel.set("drums_rolling", sum(&|r| r.pile.drums.iter().filter(|d| !d.resting).count()));
    tel.set("drums_burst", sum(&|r| r.pile.drums.iter().filter(|d| d.burst).count()));
    tel.set("drums_puddles", sum(&|r| r.pile.puddles.len()));
    tel.set("drums_burning", sum(&|r| r.pile.puddles.iter().filter(|q| q.burning()).count()));
    let r0 = &st.ramps[0].pile;
    tel.set("drums_rope", match r0.rope { Rope::Taut => 0.0, Rope::Creaking(_) => 1.0, Rope::Gone => 2.0 });
    tel.set("drums_far_m", r0.drums.iter().map(|d| r0.past_foot(d.pos)).fold(f32::MIN, f32::max) as f64);
    for (n, v) in [("drums_blp", st.ev.blp as f32), ("drums_lit", st.ev.lit as f32), ("drums_hits", st.ev.hits as f32), ("drums_kills", st.ev.kills as f32), ("drums_first_foot_s", st.ev.foot_s), ("drums_rest_s", st.ev.rest_s)] {
        tel.set(n, v as f64);
    }
    tel.set("drums_us", t0.elapsed().as_secs_f64() * 1.0e6);
}

fn draw(st: Res<Drums>, solids: Res<WorldSolids>, mut q: PartQuery, mut mats: Query<&mut MeshMaterial3d<StandardMaterial>, With<PropsEnt>>) {
    let line = |a: Vec3, b: Vec3, w: f32| {
        let d = b - a;
        Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y))).with_scale(Vec3::new(w, d.length(), w))
    };
    for r in &st.ramps {
        for (d, &e) in r.pile.drums.iter().zip(&r.drums) {
            // Axis of the cylinder across the heading, turned by the distance rolled.
            let axis = Vec3::new(-d.head.z, 0.0, d.head.x);
            let lay = Quat::from_mat3(&Mat3::from_cols(d.head, axis, d.head.cross(axis)));
            show(&mut q, e, Some(Transform::from_translation(d.pos).with_rotation(Quat::from_axis_angle(axis, -d.turn) * lay)));
        }
        let [a, b] = r.rope;
        let hang = |p: Vec3, to: Vec3| line(p, p - Vec3::Y * 0.62 + (to - p).normalize() * 0.16, 0.045);
        match r.pile.rope {
            Rope::Gone => {
                show(&mut q, r.ropes[0], None);
                show(&mut q, r.ropes[1], Some(hang(a, b)));
                show(&mut q, r.ropes[2], Some(hang(b, a)));
            }
            Rope::Creaking(left) => {
                // It thins and shakes before it goes.
                let u = 1.0 - left / CREAK_S;
                show(&mut q, r.ropes[0], Some(line(a, b + Vec3::Y * (left * 90.0).sin() * 0.02, 0.05 - 0.03 * u)));
            }
            Rope::Taut => show(&mut q, r.ropes[0], Some(line(a, b, 0.05))),
        }
        for (k, &e) in r.puddles.iter().enumerate() {
            let Some(p) = r.pile.puddles.get(k) else {
                show(&mut q, e, None);
                continue;
            };
            let g = |x: f32, z: f32| solids.terrain.base(p.pos.x + x, p.pos.z + z);
            let n = Vec3::new(g(-0.4, 0.0) - g(0.4, 0.0), 0.8, g(0.0, -0.4) - g(0.0, 0.4)).normalize();
            let t = Transform::from_translation(p.pos + n * (0.012 + 0.002 * k as f32)).with_rotation(Quat::from_rotation_arc(Vec3::Y, n)).with_scale(Vec3::new(p.r * 2.0, 0.02, p.r * 2.0));
            show(&mut q, e, Some(t));
            if p.burn_left <= 0.0 {
                if let Ok(mut m) = mats.get_mut(e) {
                    if m.0 != st.oil[1] {
                        m.0 = st.oil[1].clone();
                    }
                }
            }
        }
    }
}
