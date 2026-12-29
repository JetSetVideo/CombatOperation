//! Wave 8, C1: the judge. Counts, frame by frame and without asking the camera, what must not happen: lens in a solid, a prop, a
//! leaf or the ground; the agent hidden; a jump. The same for the old camera (`CO_W8_OFF=C1`) and the new one.
//! `CO_CAM8_LOG=<file>`: one JSON line per frame (read by `tools/qa/cam8.py`).
use super::*;
use co_core::sweep::Obb;
use std::io::Write as _;

/// A drawn thing without a collider, or a door leaf.
#[derive(Clone, Copy)]
pub struct Drawn {
    pub e: Entity,
    pub o: Obb,
    pub round: Round,
}

/// The true shape inside the bounds.
#[derive(Clone, Copy, PartialEq)]
pub enum Round {
    No,
    Ball,
    /// Cylinders, cones, capsules: round about their own Y.
    Post,
}

impl Drawn {
    /// Is the point in the drawn shape grown by `r`?
    pub fn holds(&self, p: Vec3, r: f32) -> bool {
        let l = self.o.local(p) / (self.o.half + r);
        match self.round {
            Round::No => l.abs().max_element() < 1.0,
            Round::Ball => l.length_squared() < 1.0,
            Round::Post => l.y.abs() < 1.0 && l.x * l.x + l.z * l.z < 1.0,
        }
    }
}

/// Props of the level, read once after the meshes have their bounds.
#[derive(Resource, Default)]
pub struct Drawns {
    pub props: Vec<Drawn>,
    /// Printed as an outline now, because they stand before him (writer: `arm::outline`).
    pub cut: Vec<Entity>,
    ready: bool,
}

pub fn obb_of(gt: &GlobalTransform, b: &bevy::render::primitives::Aabb) -> Obb {
    let (scale, rot, _) = gt.to_scale_rotation_translation();
    Obb { center: gt.transform_point(b.center.into()), half: (Vec3::from(b.half_extents) * scale).abs(), rot }
}

pub fn collect(time: Res<Time<Real>>, mut d: ResMut<Drawns>, q: Query<(Entity, &Name, &GlobalTransform, &bevy::render::primitives::Aabb)>) {
    if d.ready || time.elapsed_secs() < 0.5 {
        return;
    }
    d.props = q.iter().filter(|(_, n, ..)| n.as_str().starts_with("Prop ")).map(|(e, n, gt, b)| {
        let shape = n.as_str().split(' ').nth(1).unwrap_or("");
        Drawn { e, o: obb_of(gt, b), round: match shape { "Sphere" => Round::Ball, "Cylinder" | "Cone" | "Capsule" => Round::Post, _ => Round::No } }
    }).filter(|p| p.o.half.min_element() > 0.004).collect();
    d.ready = !d.props.is_empty();
}

/// Metres to the first point of the box on the way a -> b, if it lies between them (a start inside does not count).
pub fn between(o: &Obb, a: Vec3, b: Vec3) -> Option<f32> {
    let (p, q) = (o.local(a), o.local(b));
    let len = p.distance(q);
    Aabb::new(-o.half, o.half).ray(&Ray::new(p, q - p), len).filter(|h| h.t_enter > 0.0).map(|h| h.t_enter)
}

#[derive(Default)]
pub struct Memo {
    file: Option<Option<std::fs::File>>,
    last: Option<(Vec3, Vec3)>,
    n: [u32; 6],
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn judge(
    time: Res<Time<Real>>,
    mut m: Local<Memo>,
    solids: Res<WorldSolids>,
    over: Res<CameraOverride>,
    drawn: Res<Drawns>,
    doors: Query<(Entity, &InteractiveC, &GlobalTransform, &bevy::render::primitives::Aabb, Option<&DoorC>)>,
    player: Query<(&Transform, &AimState, Option<&HitboxSet>), (With<Player>, Without<MainCamera>)>,
    cam: Query<(&Transform, &CamRig, &Projection), With<MainCamera>>,
    room: Res<Enclosure>,
    names: Query<&Name>,
    mut tel: ResMut<Telemetry>,
) {
    let (Ok((ctf, rig, lens)), Ok((ptf, aim, hb))) = (cam.single(), player.single()) else { return };
    if over.0.is_some() || !rig.gameplay {
        m.last = None;
        return;
    }
    let p = ctf.translation;
    let r = NEAR_PLANE;
    let leaves: Vec<(Entity, Obb)> = doors.iter().filter(|(_, ic, ..)| ic.kind == co_world::InteractiveKind::Door && ic.hp > 0.0).map(|(e, _, gt, b, _)| (e, obb_of(gt, b))).collect();
    let cut = |e: Entity| drawn.cut.contains(&e);
    let in_solid = solids.solids.iter().any(|s| s.alive && p.cmpgt(s.aabb.min - r).all() && p.cmplt(s.aabb.max + r).all());
    let in_leaf = leaves.iter().any(|(_, o)| o.distance(p) < r);
    // a shell round both of them (a tower drum round its room) is no obstacle
    let me = ptf.translation + Vec3::Y * 1.2;
    let in_prop = drawn.props.iter().any(|d| d.holds(p, r) && !d.holds(me, 0.0));
    let under = p.y < solids.terrain.base(p.x, p.z) + r * 0.5;
    let at = |want: co_core::BodyPart, h: f32| hb.and_then(|h| h.parts.iter().find(|(b, _)| *b == want)).map_or(ptf.translation + Vec3::Y * h, |(_, c)| (c.a + c.b) * 0.5);
    let pts = [at(co_core::BodyPart::Head, 1.6), at(co_core::BodyPart::Chest, 1.2), at(co_core::BodyPart::Abdomen, 1.0)];
    // hidden by something solid, by a prop, and what would hide him if it were not an outline
    let (mut hid, mut hid_prop, mut lined) = (0, 0, 0);
    let mut who = String::new();
    for q in pts {
        let d = p.distance(q);
        let ray = Ray::new(p, q - p);
        let stops = |s: &&Solid| s.alive && s.material.props().transparency < 0.5 && s.aabb.ray(&ray, d - 0.05).is_some_and(|h| h.t_enter > 0.0);
        let wall = solids.solids.iter().find(|s| stops(s) && !s.entity.is_some_and(cut));
        let leaf = leaves.iter().any(|(e, o)| !cut(*e) && between(o, p, q).is_some());
        if solids.solids.iter().any(|s| stops(&s) && s.entity.is_some_and(cut)) || leaves.iter().any(|(e, o)| cut(*e) && between(o, p, q).is_some()) {
            lined += 1;
        }
        if wall.is_some() || leaf {
            hid += 1;
            if who.is_empty() {
                who = match wall {
                    Some(s) => s.entity.and_then(|e| names.get(e).ok()).map_or(format!("nameless {:.1} at {:.1}", s.aabb.half() * 2.0, s.aabb.center()), |n| n.as_str().chars().take(40).collect()),
                    None => {
                        let (e, o) = leaves.iter().find(|(e, o)| !cut(*e) && between(o, p, q).is_some()).unwrap();
                        format!("leaf {e} {:.1} m from him, open {:?}", o.distance(me), doors.get(*e).ok().and_then(|d| d.4).map(|d| (d.open01 * 100.0).round()))
                    }
                };
            }
        } else if let Some(x) = drawn.props.iter().find(|x| !cut(x.e) && !x.holds(me, 0.0) && between(&x.o, p, q).is_some_and(|t| t < d - 0.05) && (1..20).any(|k| x.holds(p.lerp(q, k as f32 / 20.0), 0.0))) {
            hid_prop += 1;
            if who.is_empty() {
                who = names.get(x.e).map_or(String::new(), |n| n.as_str().chars().take(40).collect());
            }
        }
    }
    // out of the picture: neither head nor chest inside the frame
    let shown = |q: Vec3| match lens {
        Projection::Perspective(l) => project(p, ctf.rotation, l.fov.to_degrees(), l.aspect_ratio, q).is_some_and(|s| s.min_element() > 0.0 && s.max_element() < 1.0),
        _ => true,
    };
    let off = !shown(pts[0]) && !shown(pts[1]);
    // the lens moves beyond what the agent moves
    let jump = m.last.map_or(0.0, |(c, a)| ((p - c) - (ptf.translation - a)).length());
    m.last = Some((p, ptf.translation));
    let flags = [in_solid, in_leaf || under, in_prop, hid >= 2, hid + hid_prop >= 2, jump > 0.4];
    for (n, f) in m.n.iter_mut().zip(flags) {
        *n += f as u32;
    }
    for (k, n) in ["cam8_in_solid", "cam8_in_leaf_or_ground", "cam8_in_prop", "cam8_hidden_solid", "cam8_hidden", "cam8_jumps"].into_iter().zip(m.n) {
        tel.set(k, n as f64);
    }
    let f = m.file.get_or_insert_with(|| std::env::var("CO_CAM8_LOG").ok().and_then(|f| std::fs::File::create(f).ok()));
    if let Some(f) = f {
        let v = |v: Vec3| [v.x, v.y, v.z].map(|x| (x * 1000.0).round() / 1000.0);
        let line = serde_json::json!({
            "t": time.elapsed_secs(), "dt": time.delta_secs(), "cam": v(p), "me": v(ptf.translation), "yaw": aim.yaw, "ads": aim.ads, "side": rig.side,
            "solid": in_solid, "leaf": in_leaf, "prop": in_prop, "under": under, "hid": hid, "hidp": hid_prop, "who": who, "jump": jump, "lined": lined, "off": off,
            "fade": rig.fade, "dist": rig.dist, "fov": rig.fov, "room": room.agent,
        });
        let _ = writeln!(f, "{line}");
    }
}
