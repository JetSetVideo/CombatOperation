//! Two-bone analytic IK (hip-knee-ankle, shoulder-elbow-wrist).
use glam::Vec3;

/// Solve a two-bone chain from `root` toward `target` with bone lengths `a` (root->mid)
/// and `b` (mid->end). `pole` is the direction the middle joint bends toward.
/// Returns (mid, end). `end == target` whenever the target is reachable.
pub fn two_bone(root: Vec3, target: Vec3, a: f32, b: f32, pole: Vec3) -> (Vec3, Vec3) {
    let to = target - root;
    let d_raw = to.length();
    let dir = if d_raw > 1e-6 { to / d_raw } else { Vec3::NEG_Y };
    let max = (a + b) * 0.9999;
    let min = (a - b).abs() + 1e-4;
    let d = d_raw.clamp(min, max);
    let end = root + dir * d;
    // Bend plane: pole component perpendicular to dir.
    let mut perp = pole - dir * pole.dot(dir);
    if perp.length_squared() < 1e-8 {
        perp = dir.any_orthonormal_vector();
    }
    let perp = perp.normalize();
    let cos_a = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0);
    let sin_a = (1.0 - cos_a * cos_a).max(0.0).sqrt();
    let mid = root + dir * (a * cos_a) + perp * (a * sin_a);
    (mid, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reaches_and_keeps_lengths() {
        let root = Vec3::new(0.0, 1.0, 0.0);
        let target = Vec3::new(0.1, 0.2, -0.3);
        let (m, e) = two_bone(root, target, 0.45, 0.42, Vec3::NEG_Z);
        assert!((e - target).length() < 1e-4);
        assert!(((m - root).length() - 0.45).abs() < 1e-4);
        assert!(((e - m).length() - 0.42).abs() < 1e-4);
        assert!(m.z < (root.z + e.z) * 0.5, "knee bends toward the pole");
    }

    #[test]
    fn unreachable_clamps_along_direction() {
        let (m, e) = two_bone(Vec3::ZERO, Vec3::new(0.0, -3.0, 0.0), 0.45, 0.42, Vec3::NEG_Z);
        assert!((e.y + 0.87).abs() < 1e-3);
        assert!(((m - Vec3::ZERO).length() - 0.45).abs() < 1e-4);
    }
}
