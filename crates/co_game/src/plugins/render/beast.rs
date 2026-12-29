//! The guard dog at night (wave 6, round three): a low dark animal on dark ground was seen at 3 m, not at 12. He keeps the
//! guards' rim; his eyes throw the light back and his collar is a pale band. Nothing here lights the level. Eyes and collar are
//! printed things of their own (unlit): painted on the fur they are 3 to 4 pixels at 12 m, and the ink takes them.
//!
//! Tried and dropped: filling him with the rim hue in the cel shader. The ink pass draws its light contour round DARK figures
//! only, so the fill took the contour away (green share of his box 14 % -> 5 % at 12 m).
//!
//! The dog's own file stays untouched: the drawn mesh says where eyes and collar are (their vertex colours).
//! `CO_BEAST=0` = without it.
use super::*;
use bevy::render::mesh::VertexAttributeValues;

/// Vertex colours of `co_body::dog::mesh`, sRGB.
const EYE: [u8; 3] = [226, 168, 60];
const LEATHER: [u8; 3] = [150, 40, 34];

pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CO_BEAST").map_or(true, |v| v != "0"))
}

pub fn is_beast(name: &str) -> bool {
    name == "DogSkin"
}

/// Vertices of one level of detail.
#[derive(Default, Clone, Debug)]
pub struct Marks {
    eyes: [Vec<usize>; 2],
    collar: Vec<usize>,
    /// Two places of the collar a quarter turn apart, each over its whole height (one corner alone tilts the band).
    turn: [Vec<usize>; 2],
}

#[derive(Component)]
pub struct BeastMarks {
    eyes: [Entity; 2],
    collar: Entity,
}

#[derive(Resource, Default)]
pub struct Known(HashMap<AssetId<Mesh>, Marks>);

fn points(m: &Mesh) -> Option<&Vec<[f32; 3]>> {
    match m.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(p)) => Some(p),
        _ => None,
    }
}

fn mean(p: &[[f32; 3]], ids: &[usize]) -> Vec3 {
    ids.iter().map(|i| Vec3::from(p[*i])).sum::<Vec3>() / ids.len().max(1) as f32
}

/// Finds eyes and collar by their colour. The left eye is written before the right one.
pub fn read(m: &Mesh) -> Option<Marks> {
    let p = points(m)?;
    let Some(VertexAttributeValues::Float32x4(c)) = m.attribute(Mesh::ATTRIBUTE_COLOR) else { return None };
    let of = |rgb: [u8; 3]| -> Vec<usize> {
        let w = Color::srgb_u8(rgb[0], rgb[1], rgb[2]).to_linear();
        (0..c.len()).filter(|i| (c[*i][0] - w.red).abs() + (c[*i][1] - w.green).abs() + (c[*i][2] - w.blue).abs() < 0.01).collect()
    };
    let (eyes, collar) = (of(EYE), of(LEATHER));
    let mut out = Marks { eyes: [eyes[..eyes.len() / 2].to_vec(), eyes[eyes.len() / 2..].to_vec()], collar, turn: default() };
    if !out.collar.is_empty() {
        let o = mean(p, &out.collar);
        let dir = |i: usize| (Vec3::from(p[i]) - o).normalize_or_zero();
        let side = |v: Vec3| out.collar.iter().copied().filter(|i| dir(*i).dot(v) > 0.85).collect::<Vec<_>>();
        // The dog stands straight at rest: his right side is +X, his throat the lowest place in front.
        out.turn = [side(Vec3::X), side(Vec3::new(0.0, -0.5, -1.0).normalize())];
    }
    Some(out)
}

/// Radius of a shining eye and height of the collar at a distance, metres: grown so that they keep about 8 and 10 of 1800 lines.
fn sizes(far: f32) -> (f32, f32) {
    ((0.012 + 0.0018 * far).clamp(0.014, 0.045), (0.034 + 0.0025 * far).clamp(0.036, 0.075))
}

/// The two places are means over 60 degrees of a rounded box (0.93 of its half width); the band lies 1 cm outside the fur.
const OUT: f32 = 1.2;

/// Unit cylinder -> collar: centre, axis, half widths from two of its points.
fn band(o: Vec3, a: Vec3, b: Vec3, h: f32) -> Transform {
    let (x, up) = ((a - o).normalize_or(Vec3::X), (b - o).cross(a - o).normalize_or(Vec3::Y));
    let z = x.cross(up);
    Transform { translation: o, rotation: Quat::from_mat3(&Mat3::from_cols(x, up, z)).normalize(), scale: Vec3::new((a - o).length() * OUT, h, (b - o).dot(z).abs() * OUT) }
}

pub fn attach(mut commands: Commands, new: Query<(Entity, &Name), (With<Mesh3d>, Without<BeastMarks>)>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut done: Local<bool>) {
    if *done || !on() {
        return;
    }
    for (e, _) in new.iter().filter(|(_, n)| is_beast(n.as_str())) {
        // Dogs come with the level; nothing is searched again after the first pack.
        *done = true;
        let print = |c: Color| StandardMaterial { base_color: c, unlit: true, fog_enabled: false, ..default() };
        let (glint, pale) = (mats.add(print(Color::srgb(1.0, 0.94, 0.56))), mats.add(print(Color::srgb(0.95, 0.92, 0.82))));
        let (ball, drum) = (meshes.add(Sphere::new(1.0).mesh().uv(10, 6)), meshes.add(Cylinder::new(1.0, 1.0)));
        let mut put = |name: &'static str, m: &Handle<Mesh>, c: &Handle<StandardMaterial>| {
            commands.spawn((Name::new(name), Mesh3d(m.clone()), MeshMaterial3d(c.clone()), Transform::default(), Visibility::Hidden, bevy::pbr::NotShadowCaster, ChildOf(e))).id()
        };
        let marks = BeastMarks { eyes: [put("DogEye", &ball, &glint), put("DogEye", &ball, &glint)], collar: put("DogCollar", &drum, &pale) };
        commands.entity(e).insert(marks);
    }
}

#[allow(clippy::type_complexity)]
pub fn place(
    dogs: Query<(&BeastMarks, &Mesh3d, &GlobalTransform, &ChildOf)>,
    conds: Query<&ConditionC>,
    meshes: Res<Assets<Mesh>>,
    mut known: ResMut<Known>,
    mut marks: Query<(&mut Transform, &mut Visibility), Without<BeastMarks>>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    look: Res<RenderLook>,
    fx: Res<CameraFx>,
    mut tel: ResMut<Telemetry>,
) {
    if dogs.is_empty() {
        return;
    }
    let t0 = std::time::Instant::now();
    let Some(eye) = cam.iter().next().map(|c| c.translation()) else { return };
    let (mut shining, mut near) = (0, f32::MAX);
    for (b, mesh, at, of) in &dogs {
        let mut set = |e: Entity, t: Option<Transform>| {
            let Ok((mut tf, mut v)) = marks.get_mut(e) else { return };
            v.set_if_neq(if t.is_some() { Visibility::Inherited } else { Visibility::Hidden });
            if let Some(t) = t {
                *tf = t;
            }
        };
        let far = eye.distance(at.translation());
        near = near.min(far);
        let p = meshes.get(&mesh.0).and_then(points);
        let shown = look.night && !fx.thermal && far < 60.0;
        let (Some(p), true) = (p, shown) else {
            [b.eyes[0], b.eyes[1], b.collar].into_iter().for_each(|e| set(e, None));
            continue;
        };
        if !known.0.contains_key(&mesh.0.id()) {
            let Some(m) = meshes.get(&mesh.0).and_then(read) else { continue };
            known.0.insert(mesh.0.id(), m);
        }
        let m = &known.0[&mesh.0.id()];
        let (r, h) = sizes(far);
        let neck = (!m.collar.is_empty()).then(|| mean(p, &m.collar));
        set(b.collar, neck.map(|o| band(o, mean(p, &m.turn[0]), mean(p, &m.turn[1]), h)));
        // Eyes shine at whoever stands before the dog, and not from under closed lids.
        let c = m.eyes.each_ref().map(|e| mean(p, e));
        let (mid, side) = ((c[0] + c[1]) * 0.5, (c[1] - c[0]).normalize_or(Vec3::X));
        let to = at.affine().inverse().transform_point3(eye) - mid;
        let ahead = neck.map_or(Vec3::NEG_Z, |o| mid - o).reject_from_normalized(side).normalize_or(Vec3::NEG_Z);
        let awake = conds.get(of.parent()).map_or(true, |c| !matches!(c.kind, CondKind::Asleep | CondKind::Dead));
        for (i, s) in [-1.0f32, 1.0].into_iter().enumerate() {
            let out = (ahead * 0.5 + side * s).normalize();
            let on = awake && !m.eyes[i].is_empty() && to.normalize_or_zero().dot(out) > -0.1;
            shining += on as u32;
            set(b.eyes[i], on.then(|| Transform::from_translation(c[i] + out * (r * 0.3)).with_scale(Vec3::splat(r))));
        }
    }
    tel.set("beast_eyes", shining as f64);
    tel.set("beast_near_m", near as f64);
    tel.set("beast_us", t0.elapsed().as_secs_f64() * 1e6);
}

#[cfg(test)]
mod tests {
    use super::*;
    use co_body::dog::mesh::{dog_mesh, DogLod};
    use co_body::dog::{collar_ring, rest_pose, DogJoint, W};

    fn mesh(lod: DogLod) -> Mesh {
        let b = dog_mesh(lod).bake();
        Mesh::new(bevy::render::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, b.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, b.rgba)
    }

    /// If DOG repaints his dog, this says so before the eyes go out.
    #[test]
    fn eyes_and_collar_are_found_on_every_dog() {
        for lod in [DogLod::Near, DogLod::Mid, DogLod::Far] {
            let m = mesh(lod);
            let (p, k) = (points(&m).unwrap(), read(&m).unwrap());
            let [l, r] = k.eyes.each_ref().map(|e| mean(p, e));
            assert!(k.eyes.iter().all(|e| !e.is_empty()) && l.x < -0.03 && r.x > 0.03 && (l.y - r.y).abs() < 1e-3, "{lod:?} {l} {r}");
            let skull = rest_pose().get(DogJoint::Skull);
            assert!(r.distance(skull) < 0.25 * W, "{lod:?}: eye {r}, skull {skull}");
            // The far dog wears none; he is drawn from 32 m on.
            assert_eq!(k.collar.is_empty(), lod == DogLod::Far);
            if !k.collar.is_empty() {
                let t = band(mean(p, &k.collar), mean(p, &k.turn[0]), mean(p, &k.turn[1]), 0.05);
                println!("{lod:?}: collar {:.3} half widths {:.3}", t.translation, t.scale);
                assert!(t.translation.distance(collar_ring(&rest_pose())) < 0.16);
                assert!(t.scale.x > 0.07 && t.scale.x < 0.14 && t.scale.z > 0.07 && t.scale.z < 0.14, "{}", t.scale);
                // The neck goes up and forward through it.
                let up = t.rotation * Vec3::Y * (t.rotation * Vec3::Y).y.signum();
                assert!(up.y > 0.3 && up.x.abs() < 0.2, "{up}");
            }
        }
    }

    /// 52 degrees over 1800 lines, 12 m: the ink takes 2 lines off each edge.
    #[test]
    fn marks_outlive_the_ink_at_12_m() {
        let px = |m: f32| m / (2.0 * 12.0 * 26f32.to_radians().tan()) * 1800.0;
        let (r, h) = sizes(12.0);
        println!("eye {:.1} lines, collar {:.1}", px(2.0 * r), px(h));
        assert!(px(2.0 * r) >= 8.0 && px(h) >= 9.0);
    }
}
