//! Where the drawn face is (CHAR4, wave 4, H3): ONE definition shared by the rig (which draws the
//! head) and the XIII strip's panel-1 lens (hud.rs), so the portrait camera can never look at the
//! back of a helmet while the face points elsewhere.
//!
//! Space: whatever space the `Pose` is in (character-local for a live `PoseC`, world for a
//! ragdoll `PoseC`). Head-local axes match the rig: +X right, +Y up the skull, -Z = face.
use crate::{hitbox::BodyFrame, Joint, Pose};
use glam::{Mat3, Quat, Vec3};

/// Max head yaw (rad) relative to where the neck points when the skull turns toward the aim.
pub const HEAD_YAW_MAX: f32 = 1.1;
/// Max head pitch (rad) relative to the neck.
pub const HEAD_PITCH_MAX: f32 = 0.52;
/// Eye line above `Joint::Head` (skull base), head-local metres for a 1.8 m reference body.
pub const EYE_UP: f32 = 0.124;
/// Front surface of the face at the eye line (head-local -Z distance), reference body.
pub const EYE_FWD: f32 = 0.09;

/// The drawn head without hair and hat: egg shapes (centre, half size) in the head frame of the 1.8 m reference body, scaled
/// with height and `head_scale`. Skull, jaw, nose, ears. Shared with the test that lays the hit boxes over the drawing.
pub const SKULL: [([f32; 3], [f32; 3]); 5] = [
    ([0.0, 0.125, 0.005], [0.08, 0.1, 0.095]),
    ([0.0, 0.055, -0.03], [0.062, 0.05, 0.062]),
    ([0.0, 0.098, -0.094], [0.014, 0.028, 0.022]),
    ([-0.08, 0.112, 0.005], [0.014, 0.028, 0.02]),
    ([0.08, 0.112, 0.005], [0.014, 0.028, 0.02]),
];

/// Yaw of a direction (0 = -Z, + = toward -X, matching `Quat::from_rotation_y`).
fn yaw_of(d: Vec3) -> f32 {
    (-d.x).atan2(-d.z)
}

/// Head frame rotation (columns right / up / back) of a pose, before any look turn.
pub fn head_rot(pose: &Pose) -> Quat {
    let cf = BodyFrame::chest(pose);
    let hf = BodyFrame::from_axes(cf.right, pose.get(Joint::HeadTop) - pose.get(Joint::Head));
    Quat::from_mat3(&Mat3::from_cols(hf.right, hf.up, -hf.fwd)).normalize()
}

/// Turn a head frame (columns right/up/back) toward `look` (unit vector, same space): yaw about
/// +Y clamped to +-`HEAD_YAW_MAX`, then pitch about the new head right clamped to +-`HEAD_PITCH_MAX`.
pub fn head_look(head: Quat, look: Vec3) -> Quat {
    let fwd = head * Vec3::NEG_Z;
    if look.length_squared() < 1e-6 || !look.is_finite() {
        return head;
    }
    let mut dy = yaw_of(look) - yaw_of(fwd);
    dy = (dy + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let q1 = Quat::from_rotation_y(dy.clamp(-HEAD_YAW_MAX, HEAD_YAW_MAX));
    let h1 = q1 * head;
    let f1 = h1 * Vec3::NEG_Z;
    let dp = (look.y.clamp(-1.0, 1.0).asin() - f1.y.clamp(-1.0, 1.0).asin()).clamp(-HEAD_PITCH_MAX, HEAD_PITCH_MAX);
    let right = h1 * Vec3::X;
    (Quat::from_axis_angle(right, dp) * h1).normalize()
}

/// The drawn face: point between the eyes on the face surface, the direction the face looks,
/// and the skull's up axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceView {
    pub eyes: Vec3,
    pub fwd: Vec3,
    pub up: Vec3,
}

/// Face of `pose`. `look` = aim direction in the pose's space (`None` for ragdolls: the skull
/// follows the neck), `head_k` = height / 1.8 x head_scale (1.0 = reference body).
pub fn face_view(pose: &Pose, look: Option<Vec3>, head_k: f32) -> FaceView {
    let mut q = head_rot(pose);
    if let Some(l) = look {
        q = head_look(q, l);
    }
    let (fwd, up) = (q * Vec3::NEG_Z, q * Vec3::Y);
    FaceView { eyes: pose.get(Joint::Head) + up * (EYE_UP * head_k) + fwd * (EYE_FWD * head_k), fwd, up }
}

/// Portrait lens for a face (XIII panel 1): `dist` metres out along the face direction, swung
/// `swing` rad about the skull's up axis (a 3/4 view reads better than dead-on), lifted 2 cm.
/// Returns (eye, look_at).
pub fn portrait_lens(f: FaceView, dist: f32, swing: f32) -> (Vec3, Vec3) {
    let dir = Quat::from_axis_angle(f.up.normalize_or(Vec3::Y), swing) * f.fwd;
    (f.eyes + dir * dist + f.up * 0.02, f.eyes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{rest_pose, Proportions};

    #[test]
    fn rest_face_looks_forward_from_the_front_of_the_head() {
        let p = rest_pose(&Proportions::default());
        let f = face_view(&p, None, 1.0);
        assert!(f.fwd.dot(Vec3::NEG_Z) > 0.97, "fwd {:?}", f.fwd);
        assert!(f.up.dot(Vec3::Y) > 0.97);
        let head = p.get(Joint::Head);
        assert!(f.eyes.z < head.z - 0.07 && f.eyes.y > head.y + 0.1, "eyes {:?} head {:?}", f.eyes, head);
        // The portrait lens sits in FRONT of the face.
        let (eye, at) = portrait_lens(f, 0.85, 0.3);
        assert!((eye - at).normalize().dot(f.fwd) > 0.9);
        assert!(eye.z < head.z - 0.7);
    }

    #[test]
    fn face_turns_toward_the_aim_within_limits() {
        let p = rest_pose(&Proportions::default());
        // Aim 90 deg to the right: the head turns HEAD_YAW_MAX, not more.
        let f = face_view(&p, Some(Vec3::X), 1.0);
        let yaw = f.fwd.x.atan2(-f.fwd.z);
        assert!((yaw - HEAD_YAW_MAX).abs() < 0.02, "yaw {yaw}");
        // A ragdoll lying face-up: the face points at the sky.
        let mut lying = p.clone();
        for j in lying.joints.iter_mut() {
            *j = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) * *j;
        }
        let f = face_view(&lying, None, 1.0);
        assert!(f.fwd.y > 0.95, "face-up fwd {:?}", f.fwd);
    }
}
