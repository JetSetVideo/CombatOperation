//! Geometry primitives and ray tests shared by ballistics, AI sight lines,
//! camera collision, sound occlusion and lag-compensated hit detection.
use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ray {
    pub origin: Vec3,
    /// Must be normalised.
    pub dir: Vec3,
}

impl Ray {
    pub fn new(origin: Vec3, dir: Vec3) -> Self {
        Self { origin, dir: dir.normalize_or_zero() }
    }
    pub fn at(&self, t: f32) -> Vec3 {
        self.origin + self.dir * t
    }
}

/// Entry + exit of a ray through a solid. `t_exit >= t_enter`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub t_enter: f32,
    pub t_exit: f32,
    /// Outward surface normal at the entry point.
    pub normal_enter: Vec3,
    /// Outward surface normal at the exit point.
    pub normal_exit: Vec3,
}

impl RayHit {
    /// Distance travelled inside the solid along the ray.
    pub fn thickness(&self) -> f32 {
        (self.t_exit - self.t_enter.max(0.0)).max(0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn new(min: Vec3, max: Vec3) -> Self {
        Self { min: min.min(max), max: min.max(max) }
    }
    pub fn from_center_half(c: Vec3, h: Vec3) -> Self {
        Self::new(c - h, c + h)
    }
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
    pub fn half(&self) -> Vec3 {
        (self.max - self.min) * 0.5
    }
    pub fn contains(&self, p: Vec3) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all()
    }
    pub fn intersects(&self, o: &Aabb) -> bool {
        self.min.cmple(o.max).all() && self.max.cmpge(o.min).all()
    }
    /// Slab test. Returns entry/exit even when the origin is inside (t_enter < 0).
    pub fn ray(&self, r: &Ray, max_t: f32) -> Option<RayHit> {
        let mut t0 = f32::NEG_INFINITY;
        let mut t1 = f32::INFINITY;
        let mut n0 = Vec3::ZERO;
        let mut n1 = Vec3::ZERO;
        for a in 0..3 {
            let o = r.origin[a];
            let d = r.dir[a];
            let (lo, hi) = (self.min[a], self.max[a]);
            if d.abs() < 1e-9 {
                if o < lo || o > hi {
                    return None;
                }
                continue;
            }
            let inv = 1.0 / d;
            let (mut ta, mut tb) = ((lo - o) * inv, (hi - o) * inv);
            let mut na = Vec3::ZERO;
            na[a] = -d.signum();
            let mut nb = Vec3::ZERO;
            nb[a] = d.signum();
            if ta > tb {
                std::mem::swap(&mut ta, &mut tb);
            }
            if ta > t0 {
                t0 = ta;
                n0 = na;
            }
            if tb < t1 {
                t1 = tb;
                n1 = nb;
            }
            if t0 > t1 {
                return None;
            }
        }
        if t1 < 0.0 || t0 > max_t {
            return None;
        }
        Some(RayHit { t_enter: t0, t_exit: t1, normal_enter: n0, normal_exit: n1 })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sphere {
    pub center: Vec3,
    pub radius: f32,
}

impl Sphere {
    pub fn ray(&self, r: &Ray, max_t: f32) -> Option<RayHit> {
        let oc = r.origin - self.center;
        let b = oc.dot(r.dir);
        let c = oc.length_squared() - self.radius * self.radius;
        let disc = b * b - c;
        if disc < 0.0 {
            return None;
        }
        let s = disc.sqrt();
        let (t0, t1) = (-b - s, -b + s);
        if t1 < 0.0 || t0 > max_t {
            return None;
        }
        let n0 = (r.at(t0) - self.center).normalize_or_zero();
        let n1 = (r.at(t1) - self.center).normalize_or_zero();
        Some(RayHit { t_enter: t0, t_exit: t1, normal_enter: n0, normal_exit: n1 })
    }
}

/// Swept sphere between `a` and `b`. Hit boxes for limbs are capsules.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Capsule {
    pub a: Vec3,
    pub b: Vec3,
    pub radius: f32,
}

impl Capsule {
    pub fn new(a: Vec3, b: Vec3, radius: f32) -> Self {
        Self { a, b, radius }
    }

    /// Closest point on the core segment to `p`.
    pub fn closest_on_segment(&self, p: Vec3) -> Vec3 {
        let ab = self.b - self.a;
        let l2 = ab.length_squared();
        if l2 < 1e-12 {
            return self.a;
        }
        let t = ((p - self.a).dot(ab) / l2).clamp(0.0, 1.0);
        self.a + ab * t
    }

    pub fn contains(&self, p: Vec3) -> bool {
        (p - self.closest_on_segment(p)).length_squared() <= self.radius * self.radius
    }

    /// Exact ray/capsule test: infinite cylinder clipped to the segment + two end spheres.
    pub fn ray(&self, r: &Ray, max_t: f32) -> Option<RayHit> {
        let mut best: Option<RayHit> = None;
        let mut merge = |h: RayHit| {
            best = Some(match best {
                None => h,
                Some(b) => RayHit {
                    t_enter: b.t_enter.min(h.t_enter),
                    normal_enter: if h.t_enter < b.t_enter { h.normal_enter } else { b.normal_enter },
                    t_exit: b.t_exit.max(h.t_exit),
                    normal_exit: if h.t_exit > b.t_exit { h.normal_exit } else { b.normal_exit },
                },
            })
        };
        for c in [self.a, self.b] {
            if let Some(h) = (Sphere { center: c, radius: self.radius }).ray(r, f32::INFINITY) {
                merge(h);
            }
        }
        let ab = self.b - self.a;
        let len = ab.length();
        if len > 1e-6 {
            let axis = ab / len;
            let oc = r.origin - self.a;
            let d_perp = r.dir - axis * r.dir.dot(axis);
            let o_perp = oc - axis * oc.dot(axis);
            let qa = d_perp.length_squared();
            if qa > 1e-12 {
                let qb = 2.0 * d_perp.dot(o_perp);
                let qc = o_perp.length_squared() - self.radius * self.radius;
                let disc = qb * qb - 4.0 * qa * qc;
                if disc >= 0.0 {
                    let s = disc.sqrt();
                    let t0 = (-qb - s) / (2.0 * qa);
                    let t1 = (-qb + s) / (2.0 * qa);
                    // Clip each root to the finite cylinder.
                    let mut tin = None;
                    let mut tout = None;
                    for (t, is_in) in [(t0, true), (t1, false)] {
                        let h = (r.at(t) - self.a).dot(axis);
                        if (0.0..=len).contains(&h) {
                            if is_in {
                                tin = Some(t)
                            } else {
                                tout = Some(t)
                            }
                        }
                    }
                    let nrm = |t: f32| {
                        let p = r.at(t);
                        (p - (self.a + axis * (p - self.a).dot(axis))).normalize_or_zero()
                    };
                    if let (Some(a), Some(b)) = (tin, tout) {
                        merge(RayHit { t_enter: a, t_exit: b, normal_enter: nrm(a), normal_exit: nrm(b) });
                    } else if let Some(a) = tin {
                        merge(RayHit { t_enter: a, t_exit: a, normal_enter: nrm(a), normal_exit: nrm(a) });
                    } else if let Some(b) = tout {
                        merge(RayHit { t_enter: b, t_exit: b, normal_enter: nrm(b), normal_exit: nrm(b) });
                    }
                }
            }
        }
        best.filter(|h| h.t_exit >= 0.0 && h.t_enter <= max_t)
    }
}

/// Reflect `d` about normal `n`.
pub fn reflect(d: Vec3, n: Vec3) -> Vec3 {
    d - 2.0 * d.dot(n) * n
}

/// Angle (radians) between the incoming direction and the surface normal;
/// 0 = perpendicular impact, PI/2 = grazing.
pub fn incidence_angle(dir: Vec3, normal: Vec3) -> f32 {
    (-dir).normalize_or_zero().dot(normal.normalize_or_zero()).clamp(-1.0, 1.0).acos()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aabb_through() {
        let b = Aabb::new(Vec3::new(-1., -1., -1.), Vec3::new(1., 1., 1.));
        let h = b.ray(&Ray::new(Vec3::new(-5., 0., 0.), Vec3::X), 100.).unwrap();
        assert!((h.t_enter - 4.0).abs() < 1e-5 && (h.t_exit - 6.0).abs() < 1e-5);
        assert_eq!(h.normal_enter, Vec3::new(-1., 0., 0.));
        assert_eq!(h.normal_exit, Vec3::new(1., 0., 0.));
        assert!((h.thickness() - 2.0).abs() < 1e-5);
        assert!(b.ray(&Ray::new(Vec3::new(-5., 2., 0.), Vec3::X), 100.).is_none());
    }

    #[test]
    fn capsule_side_and_cap() {
        let c = Capsule::new(Vec3::ZERO, Vec3::new(0., 2., 0.), 0.5);
        let h = c.ray(&Ray::new(Vec3::new(-5., 1., 0.), Vec3::X), 100.).unwrap();
        assert!((h.t_enter - 4.5).abs() < 1e-4, "{h:?}");
        assert!((h.t_exit - 5.5).abs() < 1e-4);
        let top = c.ray(&Ray::new(Vec3::new(0., 10., 0.), -Vec3::Y), 100.).unwrap();
        assert!((top.t_enter - 7.5).abs() < 1e-4, "{top:?}");
        assert!((top.t_exit - 10.5).abs() < 1e-4);
        assert!(c.ray(&Ray::new(Vec3::new(-5., 1., 0.8), Vec3::X), 100.).is_none());
    }

    #[test]
    fn incidence() {
        assert!(incidence_angle(-Vec3::Y, Vec3::Y).abs() < 1e-5);
        let g = incidence_angle(Vec3::X, Vec3::Y);
        assert!((g - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    }
}
