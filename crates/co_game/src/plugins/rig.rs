//! BODY lane (client side). Builds a mannequin for every `NeedsRig` actor,
//! poses it each frame from `Kinematics`, and writes world-space `HitboxSet`.
//! Wave 0 placeholder pose; wave 1 swaps in `co_body` (skeleton/proportions)
//! and `co_motion` (procedural gait, foot IK, ragdoll).
use crate::state::*;
use bevy::prelude::*;
use co_core::{BodyPart, Capsule};

pub struct RigPlugin;

impl Plugin for RigPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (build_rigs, pose_rigs).chain().in_set(CoSet::Animation));
    }
}

/// Per-actor animation state.
#[derive(Component, Default)]
pub struct RigState {
    pub phase: f32,
    pub crouch: f32,
    pub scale: f32,
    pub build: f32,
}

/// A visible segment drawn between two hit box endpoints.
#[derive(Component)]
pub struct Segment {
    pub part: BodyPart,
    pub base_len: f32,
}

/// Parts drawn as visible meshes (the rest are hit-box-only refinements).
const VISIBLE: &[BodyPart] = &[
    BodyPart::Head, BodyPart::Neck, BodyPart::Chest, BodyPart::Abdomen, BodyPart::Hips,
    BodyPart::UpperArmL, BodyPart::UpperArmR, BodyPart::LowerArmL, BodyPart::LowerArmR, BodyPart::HandL, BodyPart::HandR,
    BodyPart::UpperLegFrontL, BodyPart::UpperLegFrontR, BodyPart::LowerLegFrontL, BodyPart::LowerLegFrontR,
    BodyPart::FootL, BodyPart::FootR,
];

fn build_rigs(
    mut commands: Commands,
    q: Query<(Entity, &NeedsRig), Added<NeedsRig>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    for (e, spec) in &q {
        let scale = spec.height / 1.8;
        let parts = local_parts(0.0, 0.0, 0.0, scale, spec.build);
        let outfit = mats.add(StandardMaterial { base_color: spec.outfit, perceptual_roughness: 0.95, ..default() });
        let skin = mats.add(StandardMaterial { base_color: spec.skin, perceptual_roughness: 0.8, ..default() });
        let boots = mats.add(StandardMaterial { base_color: Color::srgb(0.12, 0.10, 0.08), perceptual_roughness: 0.7, ..default() });
        commands.entity(e).insert((RigState { scale, build: spec.build, ..default() }, HitboxSet::default())).with_children(|p| {
            for (part, cap) in parts.iter().filter(|(bp, _)| VISIBLE.contains(bp)) {
                let len = (cap.b - cap.a).length();
                let mat = match part {
                    BodyPart::Head | BodyPart::HandL | BodyPart::HandR | BodyPart::Neck => skin.clone(),
                    BodyPart::FootL | BodyPart::FootR => boots.clone(),
                    _ => outfit.clone(),
                };
                p.spawn((
                    Mesh3d(meshes.add(Capsule3d::new(cap.radius, len.max(0.001)))),
                    MeshMaterial3d(mat),
                    seg_transform(cap, len),
                    Segment { part: *part, base_len: len },
                ));
            }
        });
    }
}

fn seg_transform(cap: &Capsule, base_len: f32) -> Transform {
    let d = cap.b - cap.a;
    let len = d.length();
    let rot = if len > 1e-5 { Quat::from_rotation_arc(Vec3::Y, d / len) } else { Quat::IDENTITY };
    Transform { translation: (cap.a + cap.b) * 0.5, rotation: rot, scale: Vec3::new(1.0, if base_len > 1e-4 { (len / base_len).max(0.01) } else { 1.0 }, 1.0) }
}

/// Local-space hit boxes (character faces -Z, origin between the feet).
/// `phase` = gait cycle radians, `swing` 0..1 stride amplitude, `crouch` 0..1.
pub fn local_parts(phase: f32, swing: f32, crouch: f32, s: f32, build: f32) -> Vec<(BodyPart, Capsule)> {
    use BodyPart::*;
    let w = 0.85 + build * 0.3; // girth
    let drop = crouch * 0.38;
    let pelvis = Vec3::new(0.0, 0.95 - drop, 0.0);
    let lean = crouch * 0.25 + swing * 0.08;
    let up = Vec3::new(0.0, lean.cos(), -lean.sin());
    let at = |h: f32| pelvis + up * h;
    let chest_c = at(0.43);
    let sh_y = at(0.52);
    let neck_b = at(0.57);
    let head_c = at(0.71);
    let fwd = Vec3::NEG_Z;
    let cap = |a: Vec3, b: Vec3, r: f32| Capsule::new(a * s, b * s, r * s);
    let mut v = vec![
        (Head, cap(head_c - Vec3::Y * 0.04, head_c + Vec3::Y * 0.05, 0.105)),
        (Neck, cap(neck_b, head_c - Vec3::Y * 0.09, 0.055)),
        (Chest, cap(at(0.34) + fwd * 0.05, at(0.48) + fwd * 0.05, 0.12 * w)),
        (Heart, cap(chest_c + fwd * 0.07 + Vec3::X * 0.035, chest_c + fwd * 0.07 + Vec3::X * 0.035, 0.045)),
        (Abdomen, cap(at(0.12) + fwd * 0.05, at(0.28) + fwd * 0.05, 0.12 * w)),
        (UpperBack, cap(at(0.36) - fwd * 0.06, at(0.48) - fwd * 0.06, 0.115 * w)),
        (MiddleBack, cap(at(0.24) - fwd * 0.06, at(0.33) - fwd * 0.06, 0.11 * w)),
        (LowerBack, cap(at(0.10) - fwd * 0.06, at(0.20) - fwd * 0.06, 0.11 * w)),
        (Hips, cap(pelvis + Vec3::X * -0.1 * w, pelvis + Vec3::X * 0.1 * w, 0.12 * w)),
        (Groin, cap(pelvis + fwd * 0.07 - Vec3::Y * 0.08, pelvis + fwd * 0.07 - Vec3::Y * 0.08, 0.05)),
        (Buttocks, cap(pelvis - fwd * 0.09 + Vec3::X * -0.07 - Vec3::Y * 0.05, pelvis - fwd * 0.09 + Vec3::X * 0.07 - Vec3::Y * 0.05, 0.08 * w)),
    ];
    // Arms: rifle-ready pose, right hand on the grip, left on the handguard.
    for (side, sx) in [(0, -1.0f32), (1, 1.0f32)] {
        let sh = sh_y + Vec3::X * 0.2 * sx * w;
        let hand = if sx > 0.0 { at(0.36) + Vec3::new(0.14, 0.0, -0.32) } else { at(0.40) + Vec3::new(-0.02, 0.0, -0.58) };
        let elbow = (sh + hand) * 0.5 + Vec3::new(0.12 * sx, -0.12, 0.08);
        let fingers = hand + (hand - elbow).normalize() * 0.07;
        let pick = |l: BodyPart, r: BodyPart| if side == 0 { l } else { r };
        v.push((pick(ShoulderL, ShoulderR), cap(sh - Vec3::X * 0.05 * sx, sh, 0.075 * w)));
        v.push((pick(UpperArmL, UpperArmR), cap(sh, elbow, 0.055 * w)));
        v.push((pick(ElbowL, ElbowR), cap(elbow, elbow, 0.045)));
        v.push((pick(LowerArmL, LowerArmR), cap(elbow, hand, 0.045 * w)));
        v.push((pick(HandL, HandR), cap(hand, hand + (hand - elbow).normalize() * 0.03, 0.04)));
        v.push((pick(FingersL, FingersR), cap(fingers, fingers + (hand - elbow).normalize() * 0.04, 0.025)));
    }
    // Legs with a simple pendulum stride and crouch bend.
    for (side, sx) in [(0, -1.0f32), (1, 1.0f32)] {
        let ph = phase + if side == 0 { 0.0 } else { std::f32::consts::PI };
        let thigh_a = ph.sin() * 0.5 * swing - crouch * 0.9;
        let knee_bend = (0.15 + (ph.cos().max(0.0)) * 0.9 * swing) + crouch * 1.6;
        let hip = pelvis + Vec3::new(0.1 * sx * w, -0.03, 0.0);
        let rot_x = |a: f32, v: Vec3| Quat::from_rotation_x(a) * v;
        let knee = hip + rot_x(thigh_a, Vec3::new(0.0, -0.44, 0.0));
        let ankle = knee + rot_x(thigh_a - knee_bend, Vec3::new(0.0, -0.43, 0.0));
        let toe_dir = Vec3::new(0.0, 0.0, -1.0);
        let heel = ankle + Vec3::new(0.0, -0.05, 0.05);
        let ball = heel + toe_dir * 0.17;
        let pick = |l: BodyPart, r: BodyPart| if side == 0 { l } else { r };
        let thigh_mid = (hip + knee) * 0.5;
        let shin_mid = (knee + ankle) * 0.5;
        let leg_fwd = |a: Vec3, b: Vec3| (b - a).cross(Vec3::X * sx).normalize_or_zero() * sx * -1.0;
        let tf = leg_fwd(hip, knee) * 0.03;
        let sf = leg_fwd(knee, ankle) * 0.025;
        v.push((pick(UpperLegFrontL, UpperLegFrontR), cap(hip + tf, knee + tf, 0.075 * w)));
        v.push((pick(UpperLegBackL, UpperLegBackR), cap(hip - tf + (thigh_mid - hip) * 0.1, knee - tf, 0.07 * w)));
        v.push((pick(KneeL, KneeR), cap(knee, knee, 0.055)));
        v.push((pick(LowerLegFrontL, LowerLegFrontR), cap(knee + sf, ankle + sf, 0.05 * w)));
        v.push((pick(LowerLegBackL, LowerLegBackR), cap(knee - sf + (shin_mid - knee) * 0.1, ankle - sf, 0.055 * w)));
        v.push((pick(AnkleL, AnkleR), cap(ankle, ankle, 0.04)));
        v.push((pick(FootL, FootR), cap(heel, ball, 0.045)));
        v.push((pick(ToesL, ToesR), cap(ball, ball + toe_dir * 0.06, 0.035)));
    }
    v
}

fn pose_rigs(
    time: Res<Time>,
    mut actors: Query<(&GlobalTransform, &Transform, Option<&Kinematics>, &mut RigState, &mut HitboxSet, &Children)>,
    mut segs: Query<(&Segment, &mut Transform), Without<RigState>>,
) {
    let dt = time.delta_secs();
    for (_gt, tf, kin, mut rs, mut hb, children) in &mut actors {
        let (speed, crouch_t) = kin.map(|k| (Vec2::new(k.velocity.x, k.velocity.z).length(), if k.stance == Stance::Crouch { 1.0 } else { 0.0 })).unwrap_or((0.0, 0.0));
        let stride = 1.35 * rs.scale;
        rs.phase = (rs.phase + speed / stride * std::f32::consts::PI * dt) % std::f32::consts::TAU;
        rs.crouch += (crouch_t - rs.crouch) * (dt * 8.0).min(1.0);
        let swing = (speed / 6.0).min(1.0);
        let parts = local_parts(rs.phase, swing, rs.crouch, rs.scale, rs.build);
        let m = tf.compute_matrix();
        hb.parts.clear();
        hb.parts.extend(parts.iter().map(|(p, c)| (*p, Capsule::new(m.transform_point3(c.a), m.transform_point3(c.b), c.radius))));
        for child in children.iter() {
            if let Ok((seg, mut st)) = segs.get_mut(child) {
                if let Some((_, c)) = parts.iter().find(|(p, _)| *p == seg.part) {
                    *st = seg_transform(c, seg.base_len);
                }
            }
        }
    }
}
