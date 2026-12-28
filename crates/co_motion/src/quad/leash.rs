//! SCULPT-8: a leash is a line with two ends and a fixed length, slack or straight. `cloth.rs` chains have one anchor only.
use glam::Vec3;

/// Points along the line.
pub const POINTS: usize = 25;
/// Half of the drawn 12 mm.
pub const RADIUS: f32 = 0.006;

pub fn length(p: &[Vec3]) -> f32 {
    p.windows(2).map(|w| w[0].distance(w[1])).sum()
}

fn hung(a: Vec3, b: Vec3, sag: f32, side: Vec3, floor: &dyn Fn(f32, f32) -> f32) -> [Vec3; POINTS] {
    std::array::from_fn(|i| {
        let u = i as f32 / (POINTS - 1) as f32;
        let bow = 4.0 * u * (1.0 - u);
        let mut p = a.lerp(b, u) - Vec3::Y * (sag * bow);
        let f = floor(p.x, p.z) + RADIUS;
        if p.y < f && i > 0 && i < POINTS - 1 {
            // What does not fit in the air lies on the floor in a bow.
            p += side * ((f - p.y) * 0.35 * bow);
            p.y = f;
        }
        p
    })
}

/// `len` metres of line from the hand `a` to the ring `b`: a parabola that carries the slack, resting on the floor where it
/// touches; straight when the ends are `len` or more apart. The ends are exact.
pub fn leash(a: Vec3, b: Vec3, len: f32, floor: &dyn Fn(f32, f32) -> f32) -> [Vec3; POINTS] {
    let d = b - a;
    let side = Vec3::new(-d.z, 0.0, d.x).normalize_or(Vec3::X);
    let (mut lo, mut hi) = (0.0f32, len * 4.0);
    if d.length() >= len || length(&hung(a, b, hi, side, floor)) < len {
        return hung(a, b, if d.length() >= len { 0.0 } else { hi }, side, floor);
    }
    for _ in 0..26 {
        let m = 0.5 * (lo + hi);
        if length(&hung(a, b, m, side, floor)) < len { lo = m } else { hi = m }
    }
    hung(a, b, 0.5 * (lo + hi), side, floor)
}

/// Metres the handler pays out for a dog `dist` away; the rest hangs folded from his fist. 0.15-0.30 m of sag at heel.
pub fn paid_out(dist: f32, len: f32) -> f32 {
    (dist * 1.10 + 0.10).clamp(0.55, len)
}

/// Slack line: height of the straight chord over the lowest point.
pub fn sag(p: &[Vec3]) -> f32 {
    let (a, b) = (p[0], p[p.len() - 1]);
    p.iter().enumerate().map(|(i, q)| a.lerp(b, i as f32 / (p.len() - 1) as f32).y - q.y).fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_its_length_and_its_ends() {
        let floor = |_: f32, _: f32| 0.0;
        for (hand, ring) in [((0.0, 0.95, 0.0), (0.3, 0.55, 0.2)), ((0.0, 1.0, 0.0), (0.1, 0.5, 0.05)), ((0.0, 1.0, 0.0), (1.2, 0.5, 0.0)), ((0.0, 0.9, 0.0), (0.7, 0.5, 0.7)), ((0.0, 1.0, 0.0), (1.40, 0.56, 0.0))] {
            let (a, b) = (Vec3::from(hand), Vec3::from(ring));
            let l = leash(a, b, 1.5, &floor);
            assert!((length(&l) - 1.5).abs() < 0.03, "{hand:?} {ring:?}: {}", length(&l));
            assert!(l[0].distance(a) < 1e-5 && l[POINTS - 1].distance(b) < 1e-5);
            assert!(l.iter().all(|p| p.y >= RADIUS - 1e-5));
        }
    }

    #[test]
    fn heel_sags_and_strain_is_straight() {
        let floor = |_: f32, _: f32| 0.0;
        let (a, b) = (Vec3::new(0.0, 0.95, 0.0), Vec3::new(0.35, 0.55, -0.15));
        let s = sag(&leash(a, b, paid_out(a.distance(b), 1.5), &floor));
        assert!((0.15..=0.30).contains(&s), "sag {s}");
        let far = Vec3::new(1.6, 0.5, 0.0);
        assert!(sag(&leash(a, far, paid_out(a.distance(far), 1.5), &floor)) < 1e-4);
    }
}
