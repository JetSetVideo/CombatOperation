//! Wave 8, C1: the arm. Walls, ground and shut doors push the lens (swept ball, `co_core::sweep`); posts, crates, props and open
//! leaves do not: the lens only never stands in one, and what is between it and him is printed as an outline (`LineMat`). Rooms shorten the arm, a fight opens it.
use super::judge::{between, obb_of, Drawns, Round};
use super::*;
use crate::plugins::render::CelMaterial;
use co_core::sweep::{NO_PICTURE_M, arm_way, free_way, is_thing_size, things, ArmLaw, Obb, SpringArm};
use bevy::render::render_resource::{AsBindGroup, ShaderRef, ShaderType};
use std::collections::HashMap;

/// How the picture changes in a room and in a fight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomLaw {
    /// Length of the arm inside, share of the one outside. 0.5..1. 2.6 m / 3.6 m.
    pub in_share: f32,
    /// Lens inside, degrees wider. 0..10.
    pub in_fov: f32,
    /// Arm in a fight, share. 1..1.4.
    pub fight_share: f32,
    /// Lens in a fight, degrees wider. 0..10.
    pub fight_fov: f32,
    /// Men closer than this make a fight, m. 3..10; it ends 1.5 m further out.
    pub fight_m: f32,
    /// Seconds to open, 0.2..2; it closes three times slower.
    pub fight_s: f32,
}

impl Default for RoomLaw {
    fn default() -> Self {
        RoomLaw { in_share: 2.6 / 3.6, in_fov: 5.0, fight_share: 1.14, fight_fov: 4.0, fight_m: 6.0, fight_s: 0.5 }
    }
}

impl RoomLaw {
    /// (factor on the arm, degrees on the lens). `room`, `fight`, `ads` 0..1. Aiming keeps its own frame.
    pub fn frame(&self, room: f32, fight: f32, ads: f32) -> (f32, f32) {
        let free = 1.0 - ads.clamp(0.0, 1.0);
        let (room, fight) = (room.clamp(0.0, 1.0) * free, fight.clamp(0.0, 1.0) * free);
        ((1.0 + (self.in_share - 1.0) * room) * (1.0 + (self.fight_share - 1.0) * fight), self.in_fov * room + self.fight_fov * fight)
    }
    /// One frame of the fight 0..1. `near` = how many men who hunt him stand within a distance.
    pub fn fight_step(&self, now: f32, near: impl Fn(f32) -> usize, dt: f32) -> f32 {
        let on = near(if now > 0.0 { self.fight_m + 1.5 } else { self.fight_m }) >= 2;
        (now + if on { dt / self.fight_s } else { -dt / (3.0 * self.fight_s) }).clamp(0.0, 1.0)
    }
}

struct Thing {
    o: Obb,
    e: Option<Entity>,
    /// A door leaf: it may swing onto him and still hide him.
    leaf: bool,
    round: bool,
}

#[derive(Default)]
pub struct Arm8 {
    pub off: bool,
    pub law: ArmLaw,
    pub room: RoomLaw,
    pub arm: SpringArm,
    walls: Vec<Obb>,
    things: Vec<Thing>,
    boxes: Vec<Obb>,
    yaw: Option<f32>,
    rate: f32,
    /// Which way the arm bends in a nook (0 = straight) and how far it is there, in his view.
    nook: usize,
    bend: Vec3,
    pub fight: f32,
    /// Extra lens (deg) of room and fight, already in `rig.fov`.
    pub fov: f32,
    /// Entities between lens and agent this frame.
    pub before_him: Vec<(Entity, Obb, bool)>,
}

pub type DoorQ<'w, 's> = Query<'w, 's, (Entity, &'static InteractiveC, &'static GlobalTransform, &'static bevy::render::primitives::Aabb, Option<&'static DoorC>)>;

/// A leaf that stands open is a thing; a shut one is a wall. A door without `DoorC` is shut unless it was opened.
pub fn shut(ic: &InteractiveC, d: Option<&DoorC>) -> bool {
    ic.hp > 0.0 && d.is_none_or(|d| d.open01 < 0.15)
}

impl Arm8 {
    pub fn new() -> Self {
        Arm8 { off: w8_off("C1"), ..default() }
    }

    /// What stands within reach of the arm this frame.
    pub fn gather(&mut self, solids: &WorldSolids, doors: &DoorQ, drawn: &Drawns, c: Vec3, r: f32) {
        self.walls.clear();
        self.things.clear();
        let near: Vec<&Solid> = solids.solids.iter().filter(|s| s.alive && c.clamp(s.aabb.min, s.aabb.max).distance_squared(c) <= r * r).collect();
        let boxes: Vec<Aabb> = near.iter().map(|s| s.aabb).collect();
        for (s, thing) in near.iter().zip(things(&boxes)) {
            // without an entity of its own nothing can be drawn as an outline
            if thing && s.entity.is_some() {
                self.things.push(Thing { o: s.aabb.into(), e: s.entity, leaf: false, round: false });
            } else {
                self.walls.push(s.aabb.into());
            }
        }
        for (e, ic, gt, b, d) in doors.iter() {
            if ic.kind != co_world::InteractiveKind::Door || ic.hp <= 0.0 {
                continue;
            }
            let o = obb_of(gt, b);
            if o.distance(c) > r {
                continue;
            }
            // the leaf he stands in or pushes against is no wall between him and the lens
            if shut(ic, d) && o.distance(c.with_y(o.center.y)) > 0.35 { self.walls.push(o) } else { self.things.push(Thing { o, e: Some(e), leaf: true, round: false }) }
        }
        for p in &drawn.props {
            // scraps thinner than 6 cm in two directions are neither in the way nor worth an outline
            let mut h = p.o.half.to_array();
            h.sort_by(f32::total_cmp);
            // a rock or a car body without a collider: too big for an outline, so it pushes like a wall (unless he stands in it)
            if p.round == Round::No && h[0] > 0.15 && !is_thing_size(p.o.half * 2.0) && p.o.distance(c) <= r && !p.holds(c, 0.1) {
                self.walls.push(p.o);
                continue;
            }
            if h[1] > 0.03 && is_thing_size(p.o.half * 2.0) && p.o.distance(c) <= r {
                self.things.push(Thing { o: p.o, e: Some(p.e), leaf: false, round: p.round != Round::No });
            }
        }
        self.boxes.clear();
        self.boxes.extend(self.things.iter().map(|t| t.o));
    }

    pub fn free(&self, a: Vec3, b: Vec3) -> f32 {
        free_way(&self.walls, a, b, self.law.radius_m)
    }

    /// Length of the arm this frame, never into anything. `v` = the arm he wants (from his head to the lens), `to` = the same
    /// at the end of a change of shoulder, `vel` = how he walks. Returns the arm, bent aside in a nook, and its length.
    pub fn step(&mut self, a: Vec3, v: Vec3, to: Vec3, yaw: f32, vel: Vec3, ground: &co_core::Terrain, dt: f32) -> (Vec3, f32) {
        let turn = self.yaw.map_or(0.0, |y| (yaw - y + PI).rem_euclid(TAU) - PI);
        self.yaw = Some(yaw);
        self.rate += (turn / dt.max(1e-4) - self.rate) * (dt * 25.0).min(1.0);
        let r = (self.law.radius_m, self.law.thing_m);
        // Nook: his back at a wall. Behind the middle of his back or a little higher there is often more way than over the shoulder.
        let spin = Quat::from_rotation_y(yaw);
        let l = spin.inverse() * v;
        let bends = [Vec3::ZERO, Vec3::new(-l.x * 0.7, 0.12, 0.0), Vec3::new(-l.x * 0.7, 0.45, 0.0), Vec3::new(0.0, 0.45, 0.0), Vec3::new(-l.x * 1.7, 0.12, 0.0)];
        let straight = free_way(&self.walls, a, a + v, r.0);
        // where the lens would really stand, things counted: a bend into an open door leaf is no way out
        let way = |s: &Self, b: Vec3| arm_way(&s.walls, &s.boxes, a, a + v + spin * b, r, f32::MAX).1;
        if straight > 1.8 {
            self.nook = 0;
        } else if straight < 1.4 {
            let now = way(self, bends[self.nook]);
            let (best, m) = (1..bends.len()).map(|i| (i, way(self, bends[i]))).max_by(|x, y| x.1.total_cmp(&y.1)).unwrap_or((0, now));
            if m > now + 0.35 {
                self.nook = best;
            }
        }
        self.bend += (bends[self.nook] - self.bend) * (dt * 9.0).min(1.0);
        // halfway between two bends something stands right beside his head: a cut, no glide
        if way(self, self.bend) < NO_PICTURE_M.min(way(self, bends[self.nook]) - 0.3) {
            self.bend = bends[self.nook];
        }
        let v = v + spin * self.bend;
        let (free, at) = arm_way(&self.walls, &self.boxes, a, a + v, r, self.arm.len);
        let free = free.min(over_ground(ground, a, a + v, r.0));
        self.arm.len = at.min(free);
        // where the arm will hang after the turn, the step and the change of shoulder he makes now: go in before the wall comes
        let mut soon = [(0.0, free); 4];
        let ahead = self.law.ahead(self.rate);
        let step = vel * self.law.ahead_s;
        let step = if free_way(&self.walls, a, a + step * 1.3, 0.15) >= step.length() * 1.29 { step } else { Vec3::ZERO };
        for (i, k) in [0.25, 0.5, 0.75, 1.0].into_iter().enumerate() {
            let (o, w) = (a + step * k, Quat::from_rotation_y(ahead * k) * v.lerp(to + spin * self.bend, k));
            let (f, at) = arm_way(&self.walls, &self.boxes, o, o + w, r, self.arm.len);
            soon[i] = (self.law.ahead_s * k, (if at < self.arm.len { at } else { f }).max(0.2));
        }
        (v, self.arm.step(&self.law, free, &soon, dt))
    }

    /// The lawful place nearest to `p` on the line from his head through it.
    fn on_line(&self, a: Vec3, p: Vec3, ground: &co_core::Terrain) -> Vec3 {
        let (len, d) = (a.distance(p), (p - a).normalize_or_zero());
        // a little further than wanted, so that it may leave a thing by its far end
        let end = p + d * 0.5;
        let (free, at) = arm_way(&self.walls, &self.boxes, a, end, (self.law.radius_m, self.law.thing_m), len);
        a + d * free.min(at).min(over_ground(ground, a, end, self.law.radius_m))
    }

    /// Last word on a lens that kicks, cranes and shakes have moved to `p`: on the way from his head it may not stand in anything.
    /// `stand` = where the arm had put it: on the line to a craned lens an open door leaf may leave no room at all, and then it
    /// goes from there toward `p` as far as it can.
    pub fn settle(&self, a: Vec3, p: Vec3, stand: Vec3, ground: &co_core::Terrain) -> Vec3 {
        let q = self.on_line(a, p, ground);
        if a.distance(q) >= NO_PICTURE_M {
            return q;
        }
        let s = self.on_line(a, stand, ground);
        if a.distance(s) < a.distance(q) + 0.1 {
            return q;
        }
        let (r, len) = (self.law.radius_m, s.distance(p));
        let way = free_way(&self.walls, s, p, r).min(free_way(&self.boxes, s, p, self.law.thing_m)).min(over_ground(ground, s, p, r)).min(len);
        s + (p - s).normalize_or_zero() * way
    }

    /// Who stands between the lens and three points of his body.
    pub fn look(&mut self, lens: Vec3, body: [Vec3; 3]) {
        self.before_him.clear();
        for t in &self.things {
            if let Some(e) = t.e {
                if (t.leaf || t.o.distance(body[1]) > 0.02) && body.iter().any(|q| between(&t.o, lens, *q).is_some()) {
                    self.before_him.push((e, t.o, t.round));
                }
            }
        }
    }
}

/// How far from `a` toward `b` the ball stays above plane, patches and water.
pub fn over_ground(g: &co_core::Terrain, a: Vec3, b: Vec3, r: f32) -> f32 {
    let len = a.distance(b);
    let top = |p: Vec3| g.hole_at(p.x, p.z).and_then(|i| g.holes[i].water_y).map_or(f32::MIN, |y| y).max(g.base(p.x, p.z));
    let room = (a.y - top(a) - 0.02).min(r);
    let ok = |t: f32| {
        let p = a.lerp(b, t);
        p.y - top(p) >= room
    };
    let mut last = 0.0;
    for i in 1..=12 {
        let t = i as f32 / 12.0;
        if !ok(t) {
            let (mut lo, mut hi) = (last, t);
            for _ in 0..7 {
                let m = (lo + hi) * 0.5;
                if ok(m) { lo = m } else { hi = m }
            }
            return lo * len;
        }
        last = t;
    }
    len
}

/// Edges of a box and wide pen strokes, nothing else (`assets/shaders/camera/line.wgsl`).
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
pub struct LineMat {
    #[uniform(0)]
    pub p: LineParams,
}

#[derive(ShaderType, Clone, Debug, Default)]
pub struct LineParams {
    center: Vec4,
    half: Vec4,
    turn: Vec4,
    ink: Vec4,
}

const LINE_SHADER: &str = "shaders/camera/line.wgsl";

impl Material for LineMat {
    fn fragment_shader() -> ShaderRef {
        LINE_SHADER.into()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        LINE_SHADER.into()
    }
}

impl LineMat {
    fn of(o: &Obb, round: bool, night: bool) -> Self {
        // black ink on a lit page, a pale pencil on a night page
        let ink = if night { Vec3::new(0.10, 0.12, 0.17) } else { Vec3::splat(0.012) };
        LineMat { p: LineParams { center: o.center.extend(round as u8 as f32), half: o.half.extend(2.2), turn: Vec4::from(o.rot.inverse()), ink: ink.extend(18.0) } }
    }
}

pub struct Cut {
    /// What was drawn before: the entity itself and its parts.
    parts: Vec<(Entity, Handle<CelMaterial>)>,
    line: Handle<LineMat>,
    o: Obb,
    hold: f32,
}

/// Seconds a thing stays an outline after it has stepped aside: longer than a flicker.
const HOLD_S: f32 = 0.25;

/// Draws what stands before him as an outline, and as itself again `HOLD_S` after it stands aside.
#[allow(clippy::too_many_arguments)]
pub fn outline(
    time: Res<Time>,
    level: Res<LevelInfo>,
    dir: Res<CamDirector>,
    mut commands: Commands,
    mut drawn: ResMut<Drawns>,
    mut cuts: Local<HashMap<Entity, Cut>>,
    mut mats: ResMut<Assets<LineMat>>,
    q: Query<&MeshMaterial3d<CelMaterial>>,
    kids: Query<&Children>,
    mut tel: ResMut<Telemetry>,
) {
    let dt = time.delta_secs().min(0.1);
    for (e, o, round) in &dir.arm8.before_him {
        if let Some(c) = cuts.get_mut(e) {
            c.hold = HOLD_S;
            // a leaf swings on while it is an outline
            if c.o != *o {
                c.o = *o;
                if let Some(m) = mats.get_mut(&c.line) {
                    *m = LineMat::of(o, *round, level.is_night);
                }
            }
            continue;
        }
        let parts: Vec<_> = std::iter::once(*e).chain(kids.iter_descendants(*e)).filter_map(|p| q.get(p).ok().map(|m| (p, m.0.clone()))).collect();
        if parts.is_empty() {
            continue;
        }
        let line = mats.add(LineMat::of(o, *round, level.is_night));
        for (p, _) in &parts {
            commands.entity(*p).try_remove::<MeshMaterial3d<CelMaterial>>().try_insert(MeshMaterial3d(line.clone()));
        }
        cuts.insert(*e, Cut { parts, line, o: *o, hold: HOLD_S });
    }
    cuts.retain(|_, c| {
        c.hold -= dt;
        if c.hold > 0.0 {
            return true;
        }
        for (p, m) in c.parts.drain(..) {
            // shot to pieces meanwhile: nothing to give back
            if let Ok(mut e) = commands.get_entity(p) {
                e.try_remove::<MeshMaterial3d<LineMat>>().try_insert(MeshMaterial3d(m));
            }
        }
        false
    });
    drawn.cut.clear();
    drawn.cut.extend(cuts.keys());
    tel.set("camera8_outlined", drawn.cut.len() as f64);
    tel.set("camera8_arm_m", dir.arm8.arm.len as f64);
    tel.set("camera8_fight", dir.arm8.fight as f64);
}

/// One speck for the first two seconds, so that the pipeline is not built in the middle of a door (see `fx/warm.rs`).
#[derive(Component)]
pub struct Speck;

pub fn warm(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<LineMat>>) {
    let o = Obb { center: Vec3::ZERO, half: Vec3::ONE, rot: Quat::IDENTITY };
    commands.spawn((Speck, Mesh3d(meshes.add(Cuboid::new(1.0, 1.0, 1.0))), MeshMaterial3d(mats.add(LineMat::of(&o, false, false))), Transform::from_xyz(0.0, -480.0, 0.0).with_scale(Vec3::splat(0.01)), bevy::render::view::NoFrustumCulling));
}

pub fn cool(time: Res<Time<Real>>, mut commands: Commands, q: Query<Entity, With<Speck>>) {
    if time.elapsed_secs() > 2.0 {
        q.iter().for_each(|e| commands.entity(e).despawn());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_shortens_the_arm_and_aiming_keeps_its_frame() {
        let l = RoomLaw::default();
        assert_eq!(l.frame(0.0, 0.0, 0.0), (1.0, 0.0));
        let (k, f) = l.frame(1.0, 0.0, 0.0);
        assert!((3.6 * k - 2.6).abs() < 0.01 && f == 5.0);
        assert_eq!(l.frame(1.0, 1.0, 1.0), (1.0, 0.0));
        for i in 0..=20 {
            let (k, f) = l.frame(i as f32 / 20.0, 1.0, 0.0);
            assert!(k > 0.7 && k < 1.15 && (0.0..=9.0).contains(&f));
        }
    }

    #[test]
    fn a_fight_needs_two_men_and_does_not_flicker_at_its_edge() {
        let l = RoomLaw::default();
        let run = |d: &dyn Fn(f32) -> Vec<f32>| {
            let (mut f, mut turns, mut up) = (0.0f32, 0, true);
            for i in 0..600 {
                let men = d(i as f32 / 60.0);
                let n = l.fight_step(f, |m| men.iter().filter(|x| **x < m).count(), 1.0 / 60.0);
                if n != f && (n > f) != up {
                    turns += 1;
                    up = n > f;
                }
                f = n;
            }
            (f, turns)
        };
        assert_eq!(run(&|_| vec![2.0]).0, 0.0);
        assert_eq!(run(&|_| vec![2.0, 5.0, 30.0]), (1.0, 0));
        // one man steps over the 6 m line and back, five times a second
        assert_eq!(run(&|t| vec![2.0, 6.0 + 0.5 * (t * 31.0).sin()]), (1.0, 0));
    }

    /// Gate 8.2, M8: he stands inside the lobby door, its leaf open 7 cm beside his head, a window wall 1 m behind him, and turns.
    /// Wherever he came from: after a second of standing the lens is not in his head.
    #[test]
    fn an_open_leaf_beside_his_head_does_not_swallow_the_lens() {
        let def = co_world::maps::level(8).unwrap();
        let near: Vec<Aabb> = def.solids.iter().map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).filter(|b| b.intersects(&Aabb::from_center_half(Vec3::new(-9.0, 1.5, -6.2), Vec3::splat(6.0)))).collect();
        let mut arm = Arm8 { law: ArmLaw::default(), ..default() };
        for (b, thing) in near.iter().zip(things(&near)) {
            if thing { arm.boxes.push((*b).into()) } else { arm.walls.push((*b).into()) }
        }
        arm.boxes.push(Obb { center: Vec3::new(-8.70, 1.10, -5.74), half: Vec3::new(0.6, 1.1, 0.102), rot: Quat::from_rotation_y(1.75) });
        let (head, g) = (Vec3::new(-8.965, 1.6, -6.247), co_core::Terrain::default());
        let (mut bad, mut short) = (vec![], 0);
        for side in [1.0f32, -1.0] {
            for turn in [1.0f32, -1.0] {
                for i in 0..=48 {
                    let to = turn * i as f32 * PI / 12.0;
                    let from = turn * (i as f32 - 1.0) * PI / 12.0;
                    let mut len = 0.0;
                    for f in 0..75 {
                        let yaw = from + (to - from) * (f as f32 / 15.0).min(1.0);
                        let v = Quat::from_rotation_y(yaw) * Vec3::new(0.55 * side, 0.1, 2.55);
                        let (w, l) = arm.step(head, v, v, yaw, Vec3::ZERO, &g, 1.0 / 60.0);
                        len = l;
                        // the lens cranes up when it is near, as in `camera.rs`
                        let stand = head + w.normalize() * len;
                        let p = arm.settle(head, stand + Vec3::Y * ((1.5 - len) * 0.9).clamp(0.0, 0.95), stand, &g);
                        assert!(arm.boxes.iter().all(|o| o.distance(p) > 0.05) && arm.walls.iter().all(|o| o.distance(p) > 0.05), "side {side} turn {turn} step {i}.{f}: the lens stands in something at {p}");
                        short += (p.distance(head) < 0.35) as u32;
                    }
                    if len < 0.6 {
                        bad.push((side, turn, i, (len * 100.0).round()));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} of 196 stands with the lens in his head (side, turn, step, cm): {bad:?}", bad.len());
        assert!(short <= 30, "{short} of 14,700 frames have the lens in his head");
    }

    #[test]
    fn the_lens_stays_above_ramps_and_water() {
        let mut g = co_core::Terrain::default();
        g.patches.push(co_core::HeightPatch::ramp([-5.0, 1.0], [5.0, 5.0], [0.0, 0.0, 2.0, 2.0], co_core::MaterialId::Dirt));
        let a = Vec3::new(0.0, 1.6, 0.0);
        let b = Vec3::new(0.0, 1.0, 4.0);
        let t = over_ground(&g, a, b, 0.18);
        let p = a + (b - a).normalize() * t;
        assert!(t < 3.0 && p.y - g.base(p.x, p.z) >= 0.17, "{p} over {}", g.base(p.x, p.z));
        assert_eq!(over_ground(&co_core::Terrain::default(), a, b, 0.18), a.distance(b));
    }
}
