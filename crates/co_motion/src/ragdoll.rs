//! Deterministic Verlet ragdoll: one particle per `Joint`, distance constraints from the
//! bone lengths of the pose it starts from, torso bracing, min-distance "cones" (knees,
//! elbows, neck and spine cannot fold through themselves), a knee hinge, ground + AABB
//! collision with friction, impulse at a hit point, settle detection.
//!
//! Fixed substep 1/120 s, 14 solver iterations, no RNG: same inputs -> same output.
use crate::skeleton::BONES;
use co_body::Joint;
use co_core::Aabb;
use glam::Vec3;

pub const SUBSTEP: f32 = 1.0 / 120.0;
pub const ITERATIONS: usize = 14;
const DAMP: f32 = 0.996;
const FRICTION: f32 = 0.55;
/// A living man brakes with hands and heels: he slides 1.5 m at most.
const LIVE_FRICTION: f32 = 0.8;
/// Below this slide per substep (m) contact friction is static (sticks).
const STATIC_SLIP: f32 = 0.0015;
const REST_SPEED: f32 = 0.06;
const REST_TIME: f32 = 0.6;
const SLOW_SPEED: f32 = 0.25;
const SLOW_TIME: f32 = 1.5;
/// MOTION3: a body whose pelvis hangs more than this above the floor without lying on top of a
/// box is "draped" over an edge (cover, trough, railing): it gets no static friction, a slide-off
/// push away from the edge, and is never declared at rest, so it ends on the floor.
pub const DRAPE_H: f32 = 0.4;
const DRAPE_ACCEL: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub a: u8,
    pub b: u8,
    pub rest: f32,
    /// true = bone (measured by `max_bone_error`), false = bracing.
    pub bone: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinDist {
    pub a: u8,
    pub b: u8,
    pub min: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ragdoll {
    pub pos: [Vec3; Joint::COUNT],
    pub prev: [Vec3; Joint::COUNT],
    pub radius: [f32; Joint::COUNT],
    pub inv_mass: [f32; Joint::COUNT],
    pub links: Vec<Link>,
    pub mins: Vec<MinDist>,
    pub colliders: Vec<Aabb>,
    pub rest_timer: f32,
    pub at_rest: bool,
    pub time: f32,
    /// MOTION3: pelvis draped over an edge this substep (see `DRAPE_H`).
    pub draped: bool,
    /// MOTION7 (ANIM-5): the shape he pulls himself toward (any frame; only the distances count) and how hard, 0 limp .. 1.
    /// The pull moves joints against each other and never the body as a whole.
    pub shape: Option<[Vec3; Joint::COUNT]>,
    pub pull: f32,
    /// MOTION7: a hip, the trunk, a shoulder or the skull has touched a floor since the launch.
    pub body_down: bool,
    /// MOTION7: launched and not down yet: only air slows him (`DAMP` would take a third of the way).
    pub flying: bool,
    /// Launched and down: his way over the ground only gets slower (m/s); no solver kick sends him off again.
    way_ms: f32,
    acc: f32,
}

/// Convergence of a full pull (`pull` = 1), 1/s.
const PULL_RATE: f32 = 22.0;

fn is_trunk(i: usize) -> bool {
    use Joint::*;
    [Pelvis, SpineLower, SpineMid, Chest, HipL, HipR, ShoulderL, ShoulderR, Head, HeadTop].iter().any(|j| j.index() == i)
}

/// Orientation of a body by its trunk (right, up, back as columns).
/// A floor height asked for a joint of a living body holds this far round, for one substep, m.
const FLOOR_KEEP_M: f32 = 0.02;

fn trunk_frame(j: &[Vec3; Joint::COUNT]) -> glam::Mat3 {
    use Joint::*;
    let g = |k: Joint| j[k.index()];
    let up = (g(Neck) - g(Pelvis)).normalize_or(Vec3::Y);
    let r = (g(HipR) - g(HipL)) + (g(ShoulderR) - g(ShoulderL));
    let r = (r - up * r.dot(up)).normalize_or(up.any_orthonormal_vector());
    glam::Mat3::from_cols(r, up, r.cross(up))
}

fn mass_of(j: Joint) -> f32 {
    use Joint::*;
    match j {
        Pelvis => 12.0,
        SpineLower | SpineMid => 9.0,
        Chest => 12.0,
        Neck => 2.0,
        Head => 4.0,
        HeadTop => 1.0,
        ClavicleL | ClavicleR => 1.5,
        ShoulderL | ShoulderR => 3.0,
        ElbowL | ElbowR => 1.8,
        WristL | WristR => 0.6,
        FingerTipL | FingerTipR => 0.3,
        HipL | HipR => 7.0,
        KneeL | KneeR => 4.0,
        AnkleL | AnkleR => 1.2,
        _ => 0.4,
    }
}

fn radius_of(j: Joint) -> f32 {
    // CHAR4-R1 (wave 4, H7 "fallen bodies don't clip props"): contact radius = the rig's DRAWN girth
    // (co_body::settle::drawn_radius, 1.8 m body), min 3.5 cm for hand/foot points. MOTION3's radii
    // (wrists/ankles 3.5 cm, torso 11 cm) let drawn limbs sink 3-5 cm into crate sides and walls.
    co_body::settle::drawn_radius(j).0.max(0.035)
}

impl Ragdoll {
    /// Build from WORLD-space joint positions and an initial whole-body velocity.
    pub fn from_world(joints: &[Vec3; Joint::COUNT], velocity: Vec3) -> Self {
        use Joint::*;
        let mut links = Vec::with_capacity(64);
        let d = |a: Joint, b: Joint| (joints[a.index()] - joints[b.index()]).length();
        for (a, b) in BONES {
            links.push(Link { a: a as u8, b: b as u8, rest: d(a, b), bone: true });
        }
        let brace = [
            (HipL, HipR),
            (HipL, SpineLower),
            (HipR, SpineLower),
            (HipL, SpineMid),
            (HipR, SpineMid),
            (ShoulderL, ShoulderR),
            (ClavicleL, ClavicleR),
            (ShoulderL, Chest),
            (ShoulderR, Chest),
            (ShoulderL, SpineMid),
            (ShoulderR, SpineMid),
            (ClavicleL, Chest),
            (ClavicleR, Chest),
            (ShoulderL, Neck),
            (ShoulderR, Neck),
            (Chest, Head),
            (Neck, HeadTop),
            (HeelL, BallL),
            (HeelR, BallR),
            (AnkleL, ToeTipL),
            (AnkleR, ToeTipR),
            (HeelL, ToeTipL),
            (HeelR, ToeTipR),
        ];
        for (a, b) in brace {
            links.push(Link { a: a as u8, b: b as u8, rest: d(a, b), bone: false });
        }
        // Cones as min distances across a hinge: law of cosines with the min interior angle.
        let mut mins = Vec::with_capacity(12);
        let mut cone = |a: Joint, m: Joint, b: Joint, min_angle_deg: f32| {
            let la = d(a, m);
            let lb = d(m, b);
            let c = min_angle_deg.to_radians().cos();
            let min = (la * la + lb * lb - 2.0 * la * lb * c).max(0.0).sqrt();
            mins.push(MinDist { a: a as u8, b: b as u8, min });
        };
        cone(HipL, KneeL, AnkleL, 40.0);
        cone(HipR, KneeR, AnkleR, 40.0);
        cone(ShoulderL, ElbowL, WristL, 35.0);
        cone(ShoulderR, ElbowR, WristR, 35.0);
        cone(Chest, Neck, HeadTop, 110.0);
        cone(Pelvis, SpineMid, Neck, 120.0);
        cone(KneeL, AnkleL, ToeTipL, 70.0);
        cone(KneeR, AnkleR, ToeTipR, 70.0);
        cone(Pelvis, HipL, KneeL, 50.0);
        cone(Pelvis, HipR, KneeR, 50.0);
        let mut inv_mass = [0.0; Joint::COUNT];
        let mut radius = [0.0; Joint::COUNT];
        for j in Joint::ALL {
            inv_mass[j.index()] = 1.0 / mass_of(j);
            radius[j.index()] = radius_of(j);
        }
        let prev = joints.map(|p| p - velocity * SUBSTEP);
        Self { pos: *joints, prev, radius, inv_mass, links, mins, colliders: Vec::new(), rest_timer: 0.0, at_rest: false, time: 0.0, draped: false, shape: None, pull: 0.0, body_down: false, flying: false, way_ms: f32::MAX, acc: 0.0 }
    }

    /// Contact radii of this very body (wave 6, A2). Nothing changes for the agent and civilians.
    pub fn set_girth(&mut self, body: &co_body::Proportions) {
        if co_body::bodies::index_of(body).is_some() {
            for j in Joint::ALL {
                self.radius[j.index()] = co_body::settle::girth(j, body).max(0.035);
            }
        }
    }

    /// Centre of mass and its velocity, m and m/s.
    pub fn centre(&self) -> (Vec3, Vec3) {
        let (mut c, mut v, mut m) = (Vec3::ZERO, Vec3::ZERO, 0.0);
        for i in 0..Joint::COUNT {
            let w = 1.0 / self.inv_mass[i];
            c += self.pos[i] * w;
            v += (self.pos[i] - self.prev[i]) * w;
            m += w;
        }
        (c / m, v / m / SUBSTEP)
    }

    /// MOTION7 (B3): the WHOLE body leaves with one velocity (m/s) and one spin (rad/s) about its centre; hands and feet
    /// scatter by 10 %. A velocity, never an energy (ANIM F9).
    pub fn launch(&mut self, velocity: Vec3, spin: Vec3) {
        use Joint::*;
        let (c, _) = self.centre();
        for i in 0..Joint::COUNT {
            let mut v = velocity + spin.cross(self.pos[i] - c);
            if [WristL, WristR, FingerTipL, FingerTipR, AnkleL, AnkleR, ToeTipL, ToeTipR].iter().any(|j| j.index() == i) {
                let a = i as f32 * 2.399;
                v += Vec3::new(a.cos(), (a * 1.7).sin(), a.sin()) * (0.1 * velocity.length());
            }
            self.prev[i] = self.pos[i] - v * SUBSTEP;
        }
        self.at_rest = false;
        self.rest_timer = 0.0;
        self.body_down = false;
        self.flying = true;
        self.way_ms = f32::MAX;
    }

    fn only_slower(&mut self) {
        let (_, v) = self.centre();
        let flat = v.with_y(0.0);
        let way = flat.length();
        let over = flat.normalize_or_zero() * (way - self.way_ms).max(0.0) * SUBSTEP;
        self.way_ms = self.way_ms.min(way);
        // Limbs settle too: 6 m/s against the body while he pulls, 1.5 when he has gone limp.
        let most = (1.5 + 15.0 * self.pull) * SUBSTEP;
        let v = (v * SUBSTEP) - over;
        for i in 0..Joint::COUNT {
            let own = (self.pos[i] - self.prev[i] - over - v).clamp_length_max(most);
            self.prev[i] = self.pos[i] - v - own;
        }
    }

    /// Pull toward `shape`: the rigid placement of it over the body, then every joint a little toward its place there.
    fn hold_shape(&mut self) {
        let Some(shape) = self.shape.filter(|_| self.pull > 1e-3) else { return };
        let (mut a, mut b, mut m) = (Vec3::ZERO, Vec3::ZERO, 0.0);
        for i in 0..Joint::COUNT {
            let w = 1.0 / self.inv_mass[i];
            a += self.pos[i] * w;
            b += shape[i] * w;
            m += w;
        }
        let (a, b) = (a / m, b / m);
        let q = trunk_frame(&self.pos) * trunk_frame(&shape).transpose();
        let k = 1.0 - (-self.pull * PULL_RATE * SUBSTEP).exp();
        for i in 0..Joint::COUNT {
            let d = (a + q * (shape[i] - b) - self.pos[i]) * k;
            self.pos[i] += d;
            self.prev[i] += d * 0.85; // muscles, not springs: most of it adds no speed
        }
    }

    /// A living ankle has its limits.
    fn ankles(&mut self, follow: bool) {
        // His feet stay on his ankles the right way round: they follow the shin as the shape has them.
        let k = 0.2 * (self.pull / 0.3).clamp(0.3, 1.0);
        if let Some(shape) = self.shape.filter(|_| follow) {
            use Joint::*;
            let g = |a: &[Vec3; Joint::COUNT], j: Joint| a[j.index()];
            let frame = |a: &[Vec3; Joint::COUNT], h: Joint, k: Joint, an: Joint| {
                let up = (g(a, k) - g(a, an)).normalize_or(Vec3::Y);
                let front = -trunk_frame(a).z_axis;
                let bend = g(a, k) - (g(a, h) + g(a, an)) * 0.5;
                let f = bend + front * 0.12;
                let f = (f - up * f.dot(up)).normalize_or(up.any_orthonormal_vector());
                glam::Mat3::from_cols(f.cross(up), up, -f)
            };
            for (h, kn, an, foot) in [(HipL, KneeL, AnkleL, [HeelL, BallL, ToeTipL]), (HipR, KneeR, AnkleR, [HeelR, BallR, ToeTipR])] {
                let m = frame(&self.pos, h, kn, an) * frame(&shape, h, kn, an).transpose();
                let mut push = Vec3::ZERO;
                for j in foot {
                    let i = j.index();
                    let d = (g(&self.pos, an) + m * (shape[i] - g(&shape, an)) - self.pos[i]) * k;
                    self.pos[i] += d;
                    self.prev[i] += d;
                    push += d / self.inv_mass[i];
                }
                // The leg takes the push back, or the feet would walk the body away.
                let (ki, ai) = (kn.index(), an.index());
                let back = push / (1.0 / self.inv_mass[ki] + 1.0 / self.inv_mass[ai]);
                for i in [ki, ai] {
                    self.pos[i] -= back;
                    self.prev[i] -= back;
                }
            }
        }
        let mut p = co_body::Pose { joints: self.pos, root_offset: Vec3::ZERO };
        crate::locomotion::limit_ankles(&mut p);
        for i in 0..Joint::COUNT {
            self.prev[i] += p.joints[i] - self.pos[i];
        }
        self.pos = p.joints;
    }

    /// Velocity change `dv` (m/s) at world point `at`, falling off over 0.6 m. Wakes the body.
    pub fn impulse(&mut self, at: Vec3, dv: Vec3) {
        for i in 0..Joint::COUNT {
            let w = (1.0 - (self.pos[i] - at).length() / 0.6).clamp(0.0, 1.0);
            self.prev[i] -= dv * w * SUBSTEP;
        }
        self.at_rest = false;
        self.rest_timer = 0.0;
    }

    /// Advance by `dt` using fixed substeps. `ground(x, z)` is the floor height.
    pub fn step(&mut self, dt: f32, ground: &dyn Fn(f32, f32) -> f32) {
        if self.at_rest {
            return;
        }
        self.acc += dt.clamp(0.0, 0.1);
        while self.acc >= SUBSTEP {
            self.acc -= SUBSTEP;
            self.substep(ground);
            if self.at_rest {
                self.acc = 0.0;
                break;
            }
        }
    }

    /// Pelvis draped over an edge: high above the floor and not lying on top of a collider.
    /// Returns the horizontal push direction (away from the closest collider) when draped.
    fn drape(&self, ground: &dyn Fn(f32, f32) -> f32) -> Option<Vec3> {
        let pel = self.pos[Joint::Pelvis.index()];
        if pel.y - ground(pel.x, pel.z) <= DRAPE_H {
            return None;
        }
        let mut best: Option<(f32, Vec3)> = None;
        for b in &self.colliders {
            let inside_xz = pel.x >= b.min.x && pel.x <= b.max.x && pel.z >= b.min.z && pel.z <= b.max.z;
            if inside_xz && pel.y >= b.max.y - 0.05 && pel.y - b.max.y <= DRAPE_H {
                return None; // lying on top of the box: that is its floor
            }
            let c = pel.clamp(b.min, b.max);
            let d = Vec3::new(pel.x - c.x, 0.0, pel.z - c.z);
            let dist = d.length();
            if best.is_none_or(|(bd, _)| dist < bd) {
                let dir = if dist > 1e-4 { d / dist } else { Vec3::new(pel.x - b.center().x, 0.0, pel.z - b.center().z).normalize_or(Vec3::X) };
                best = Some((dist, dir));
            }
        }
        // Hanging with no collider near (e.g. on a floor edge between two heights): push nowhere,
        // only drop static friction.
        Some(best.filter(|(d, _)| *d < 0.6).map_or(Vec3::ZERO, |(_, dir)| dir))
    }

    fn substep(&mut self, ground: &dyn Fn(f32, f32) -> f32) {
        let h = SUBSTEP;
        let g = co_core::GRAVITY * h * h;
        let drape = self.drape(ground);
        self.draped = drape.is_some();
        self.flying &= !self.body_down;
        let damp = if self.flying { 0.9997 } else if self.shape.is_some() { 0.988 } else { DAMP };
        for i in 0..Joint::COUNT {
            let p = self.pos[i];
            let v = (p - self.prev[i]) * damp;
            self.prev[i] = p;
            self.pos[i] = p + v + g;
        }
        if let Some(dir) = drape {
            use Joint::*;
            for j in [Pelvis, HipL, HipR, SpineLower, SpineMid, KneeL, KneeR] {
                self.pos[j.index()] += dir * (DRAPE_ACCEL * h * h);
            }
        }
        self.hold_shape();
        let alive = self.shape.is_some();
        let mut floor = [Vec3::NAN; Joint::COUNT];
        for it in 0..ITERATIONS + if alive { 16 } else { 0 } {
            if alive && it % 5 == 0 {
                self.ankles(it == 0);
            }
            for m in &self.mins {
                let (a, b) = (m.a as usize, m.b as usize);
                let delta = self.pos[b] - self.pos[a];
                let len = delta.length();
                if len >= m.min || len < 1e-6 {
                    continue;
                }
                let (wa, wb) = (self.inv_mass[a], self.inv_mass[b]);
                let corr = delta * ((len - m.min) / (len * (wa + wb)));
                self.pos[a] += corr * wa;
                self.pos[b] -= corr * wb;
            }
            self.knee_hinge();
            self.collide(ground, &mut floor);
            // Distance constraints last: bones win over bracing; the final 3 passes are bones only.
            let last = it + 3 >= ITERATIONS;
            for l in &self.links {
                if last && !l.bone {
                    continue;
                }
                let (a, b) = (l.a as usize, l.b as usize);
                let delta = self.pos[b] - self.pos[a];
                let len = delta.length();
                if len < 1e-6 {
                    continue;
                }
                let (wa, wb) = (self.inv_mass[a], self.inv_mass[b]);
                let k = if l.bone { 1.0 } else { 0.5 };
                let corr = delta * ((len - l.rest) / (len * (wa + wb))) * k;
                self.pos[a] += corr * wa;
                self.pos[b] -= corr * wb;
            }
            if last {
                self.collide(ground, &mut floor);
            }
        }
        if alive && self.body_down {
            self.only_slower();
        }
        // Settle detection.
        let mut vmax: f32 = 0.0;
        for i in 0..Joint::COUNT {
            vmax = vmax.max((self.pos[i] - self.prev[i]).length() / h);
        }
        self.time += h;
        // Settled = everything nearly still for REST_TIME, or only contact micro-jitter
        // (< SLOW_SPEED, e.g. a head wedged against a box edge) for SLOW_TIME.
        if vmax < SLOW_SPEED && !self.draped {
            self.rest_timer += h;
            if (vmax < REST_SPEED && self.rest_timer > REST_TIME) || self.rest_timer > SLOW_TIME {
                self.at_rest = true;
                self.prev = self.pos;
            }
        } else {
            self.rest_timer = 0.0;
        }
    }

    /// Knees only bend forward: keep each knee on the front side of its hip-ankle line.
    fn knee_hinge(&mut self) {
        use Joint::*;
        let up = self.pos[SpineLower.index()] - self.pos[Pelvis.index()];
        let right = self.pos[HipR.index()] - self.pos[HipL.index()];
        let fwd = up.cross(right).normalize_or_zero();
        if fwd == Vec3::ZERO {
            return;
        }
        for (h, k, a) in [(HipL, KneeL, AnkleL), (HipR, KneeR, AnkleR)] {
            let m = (self.pos[h.index()] + self.pos[a.index()]) * 0.5;
            let off = (self.pos[k.index()] - m).dot(fwd);
            if off < 0.0 {
                self.pos[k.index()] -= fwd * off * 0.5;
            }
        }
    }

    /// `floor` = the floor under each joint and where it was asked (x, z, height): a living body asks once a substep, not 27 times.
    fn collide(&mut self, ground: &dyn Fn(f32, f32) -> f32, floor: &mut [Vec3; Joint::COUNT]) {
        for i in 0..Joint::COUNT {
            let r = self.radius[i];
            let p = self.pos[i];
            let g = if self.shape.is_some() {
                let f = &mut floor[i];
                if !((p.x - f.x).abs() < FLOOR_KEEP_M && (p.z - f.y).abs() < FLOOR_KEEP_M) {
                    *f = Vec3::new(p.x, p.z, ground(p.x, p.z));
                }
                f.z
            } else {
                ground(p.x, p.z)
            };
            if p.y < g + r {
                self.body_down |= is_trunk(i);
                self.pos[i].y = g + r;
                // Inelastic contact (no normal velocity) + friction on the tangential motion.
                self.prev[i].y = self.pos[i].y;
                let mv = self.pos[i] - self.prev[i];
                let f = if !self.draped && mv.x * mv.x + mv.z * mv.z < STATIC_SLIP * STATIC_SLIP { 1.0 } else if self.shape.is_some() { LIVE_FRICTION } else { FRICTION };
                self.prev[i].x += mv.x * f;
                self.prev[i].z += mv.z * f;
            }
            for b in &self.colliders {
                let p = self.pos[i];
                let (mn, mx) = (b.min - Vec3::splat(r), b.max + Vec3::splat(r));
                if p.x <= mn.x || p.x >= mx.x || p.y <= mn.y || p.y >= mx.y || p.z <= mn.z || p.z >= mx.z {
                    continue;
                }
                // Push out along the axis of least penetration.
                let pens = [(p.x - mn.x, 0, -1.0), (mx.x - p.x, 0, 1.0), (p.y - mn.y, 1, -1.0), (mx.y - p.y, 1, 1.0), (p.z - mn.z, 2, -1.0), (mx.z - p.z, 2, 1.0)];
                let mut best = pens[0];
                for c in pens {
                    if c.0 < best.0 {
                        best = c;
                    }
                }
                let mut n = Vec3::ZERO;
                n[best.1] = best.2;
                self.body_down |= is_trunk(i) && best.1 == 1 && best.2 > 0.0;
                self.pos[i] += n * best.0;
                let mv = self.pos[i] - self.prev[i];
                let normal = mv.dot(n);
                let tangential = mv - n * normal;
                let f = if !self.draped && tangential.length_squared() < STATIC_SLIP * STATIC_SLIP { 1.0 } else if self.draped { 0.2 } else { FRICTION };
                self.prev[i] += n * normal + tangential * f;
            }
        }
    }

    pub fn joints(&self) -> [Vec3; Joint::COUNT] {
        self.pos
    }

    /// Largest relative bone length error over the skeleton bones.
    pub fn max_bone_error(&self) -> f32 {
        self.links
            .iter()
            .filter(|l| l.bone && l.rest > 1e-4)
            .map(|l| ((self.pos[l.b as usize] - self.pos[l.a as usize]).length() - l.rest).abs() / l.rest)
            .fold(0.0, f32::max)
    }

    /// (parent, child, relative error) of the worst bone.
    pub fn worst_bone(&self) -> (Joint, Joint, f32) {
        let mut best = (Joint::Pelvis, Joint::Pelvis, 0.0);
        for l in self.links.iter().filter(|l| l.bone && l.rest > 1e-4) {
            let e = ((self.pos[l.b as usize] - self.pos[l.a as usize]).length() - l.rest).abs() / l.rest;
            if e > best.2 {
                best = (Joint::ALL[l.a as usize], Joint::ALL[l.b as usize], e);
            }
        }
        best
    }

    pub fn max_speed(&self) -> f32 {
        (0..Joint::COUNT).map(|i| (self.pos[i] - self.prev[i]).length() / SUBSTEP).fold(0.0, f32::max)
    }

    pub fn is_finite(&self) -> bool {
        self.pos.iter().all(|p| p.is_finite())
    }
}

/// Death collapse: knees buckle forward, the pelvis drops, arms let go of the weapon, so the
/// body folds like a limp ragdoll instead of toppling like a plank. Deterministic.
pub fn go_limp(r: &mut Ragdoll, body_yaw: f32) {
    use Joint::*;
    let (fwd, right) = crate::locomotion::basis(body_yaw);
    let mut kick = |j: Joint, v: Vec3| r.prev[j.index()] -= v * SUBSTEP;
    kick(KneeL, fwd * 1.8 + right * -0.3);
    kick(KneeR, fwd * 1.6 + right * 0.3);
    kick(Pelvis, Vec3::new(0.0, -1.2, 0.0));
    kick(HipL, Vec3::new(0.0, -1.0, 0.0));
    kick(HipR, Vec3::new(0.0, -1.0, 0.0));
    for (j, side) in [(ElbowL, -1.0), (WristL, -1.0), (FingerTipL, -1.0), (ElbowR, 1.0), (WristR, 1.0), (FingerTipR, 1.0)] {
        kick(j, right * (side * 1.2) + Vec3::new(0.0, -0.8, 0.0));
    }
    kick(Head, fwd * 0.6);
}
