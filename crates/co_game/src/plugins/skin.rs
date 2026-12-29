//! Wave 6, lane BODY: the one-piece skin of a soldier (SCULPT-3 and -4). Default; `CO_RIG=rigid` = one rigid piece per bone.
//!
//! `rig.rs` still dresses the man and computes his pose; with the skin on it leaves the body pieces out and hangs a
//! [`SkinOf`] on him. This file draws that body as one skin on 37 bones. It is cut by colour into at most eight buffers, so
//! the cel, thermal and night rim materials work as they do on the rigid pieces.
use super::rig::soldier::to_mesh;
use crate::state::*;
use bevy::prelude::*;
use std::collections::HashMap;
use bevy::render::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::render::mesh::VertexAttributeValues;
use bevy::render::primitives::Aabb as Culling;
use co_body::co_mesh::figure::Lod;
use co_body::skin::{bind_bones, bones, skin, BONES};

pub struct SkinPlugin;

impl Plugin for SkinPlugin {
    fn build(&self, app: &mut App) {
        if skin_on() {
            app.add_systems(Startup, load).add_systems(Update, (dress, pose_skins).chain().after(super::rig::update_rigs).in_set(CoSet::Rig));
        }
    }
}

pub fn skin_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CO_RIG").map_or(true, |v| v != "rigid") && !w6_off("A2"))
}

/// Which skin a man wears. Writer: `rig.rs`, once.
#[derive(Component)]
pub struct SkinOf {
    /// Index into `co_body::bodies::shapes`, and his size against it.
    pub shape: usize,
    pub k: f32,
    /// Material per face tag; a tag that is missing is not drawn (low shoes keep their own mesh).
    pub mats: Vec<(u8, Handle<StandardMaterial>)>,
}

#[derive(Component)]
struct SkinBones {
    joints: Vec<Entity>,
    /// Buffer entity and its tag.
    parts: Vec<(Entity, u8)>,
    lod: usize,
}

#[derive(Resource)]
struct SkinMeshes {
    /// [shape][lod][tag]
    meshes: Vec<[HashMap<u8, Handle<Mesh>>; 3]>,
    binds: Vec<Handle<SkinnedMeshInverseBindposes>>,
}

const LODS: [Lod; 3] = [Lod::Near, Lod::Mid, Lod::Far];
/// Metres; a level is left 10 % later than it is entered.
const FAR_FROM: [f32; 2] = [8.0, 25.0];

fn load(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>, mut tele: ResMut<Telemetry>) {
    let t0 = std::time::Instant::now();
    let n = co_body::bodies::shapes().len();
    let all = (0..n).map(|i| LODS.map(|lod| {
        skin(i, lod).bake_by_tag().into_iter().map(|(tag, mut b)| {
            let (joints, weights) = (std::mem::take(&mut b.joints), std::mem::take(&mut b.weights));
            let m = to_mesh(b)
                .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(joints))
                .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights);
            (tag, meshes.add(m))
        }).collect()
    })).collect();
    let inverse = |i: usize| -> Vec<Mat4> { bind_bones(i).iter().map(|(o, q)| Mat4::from_rotation_translation(*q, *o).inverse()).collect() };
    let binds = (0..n).map(|i| binds.add(SkinnedMeshInverseBindposes::from(inverse(i)))).collect();
    commands.insert_resource(SkinMeshes { meshes: all, binds });
    tele.set("body6_skin_build_ms", t0.elapsed().as_secs_f64() * 1e3);
}

fn dress(mut commands: Commands, q: Query<(Entity, &SkinOf), Without<SkinBones>>, set: Option<Res<SkinMeshes>>) {
    let Some(set) = set else { return };
    for (e, of) in &q {
        let joints: Vec<Entity> = (0..BONES).map(|_| commands.spawn((Transform::default(), Visibility::default(), ChildOf(e))).id()).collect();
        let parts = of.mats.iter().filter_map(|(tag, mat)| {
            let mesh = set.meshes[of.shape][0].get(tag)?.clone();
            let skinned = SkinnedMesh { inverse_bindposes: set.binds[of.shape].clone(), joints: joints.clone() };
            // The box of the bind pose would hide a man who lies down or flies; this one holds any pose.
            let cull = Culling { center: Vec3::Y.into(), half_extents: Vec3::splat(1.3).into() };
            Some((commands.spawn((Name::new("Skin"), Mesh3d(mesh), MeshMaterial3d(mat.clone()), Transform::default(), skinned, cull, ChildOf(e))).id(), *tag))
        }).collect();
        commands.entity(e).insert(SkinBones { joints, parts, lod: 0 });
    }
}

#[allow(clippy::type_complexity)]
fn pose_skins(
    mut men: Query<(&GlobalTransform, &super::rig::RigState, &SkinOf, &mut SkinBones, Option<&PoseTwistC>)>,
    mut joints: Query<&mut Transform, (Without<SkinBones>, Without<Mesh3d>, Without<Camera3d>)>,
    mut parts: Query<(&mut Mesh3d, &mut Transform), Without<SkinBones>>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    set: Option<Res<SkinMeshes>>,
    mut tele: ResMut<Telemetry>,
) {
    let Some(set) = set else { return };
    let t0 = std::time::Instant::now();
    let eye = cam.iter().next().map(|c| c.translation());
    let (mut n, mut draws) = (0, 0);
    for (at, rig, of, mut sb, twist) in &mut men {
        let now = bones(&rig.local, &twist.map(|t| t.0).unwrap_or_default());
        for (e, (o, q)) in sb.joints.iter().zip(now) {
            if let Ok(mut t) = joints.get_mut(*e) {
                *t = Transform { translation: o, rotation: q, scale: Vec3::splat(of.k) };
            }
        }
        // The pelvis carries the culling box; the skin itself ignores the place of its entity.
        let pelvis = rig.local.get(co_body::Joint::Pelvis);
        let far = eye.map_or(0.0, |e| e.distance(at.transform_point(pelvis)));
        let lod = FAR_FROM.iter().enumerate().filter(|(i, d)| far > **d * if sb.lod > *i { 0.9 } else { 1.0 }).count();
        for (e, tag) in &sb.parts {
            let Ok((mut mesh, mut t)) = parts.get_mut(*e) else { continue };
            t.translation = pelvis - Vec3::Y;
            if lod != sb.lod {
                if let Some(m) = set.meshes[of.shape][lod].get(tag) {
                    mesh.0 = m.clone();
                }
            }
        }
        sb.lod = lod;
        n += 1;
        draws += sb.parts.len();
    }
    tele.set("body6_skins", n as f64);
    tele.set("body6_skin_draws", draws as f64);
    tele.set("body6_skin_us", t0.elapsed().as_secs_f64() * 1e6);
}
