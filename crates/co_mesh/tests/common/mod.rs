//! Shapes and checks shared by the tests.
#![allow(dead_code)]
use co_mesh::*;
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

pub fn close(a: f32, b: f32, eps: f32) {
    assert!((a - b).abs() <= eps, "{a} is not {b} +- {eps}");
}

/// Closed, normal law kept, and every face looks outward by a test that shares no code with `check`:
/// a point 0.2 mm in front of a face is outside, one 0.2 mm behind it is inside.
pub fn good(name: &str, m: &PMesh) {
    let r = m.check();
    assert!(r.solid() && r.lawful(), "{name}: {r:?}");
    outward(name, m);
}

pub fn outward(name: &str, m: &PMesh) {
    for t in m.triangles() {
        let p = t.map(|i| m.pos[i as usize]);
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let c = (p[0] + p[1] + p[2]) / 3.0;
        let (out, inn) = (m.winding(c + n * 2e-4), m.winding(c - n * 2e-4));
        assert!(out.abs() < 0.1 && (inn - 1.0).abs() < 0.1, "{name}: face at {c} normal {n}: outside {out}, inside {inn}");
    }
}

pub fn limb_rings() -> Vec<Ring> {
    [(0.0, 0.05), (0.1, 0.06), (0.2, 0.055), (0.3, 0.045), (0.4, 0.04), (0.45, 0.035)]
        .map(|(y, r)| Ring::new(Vec3::Y * y, r, r * 1.1, r * 0.9).squared(2.3)).to_vec()
}
pub fn limb() -> PMesh {
    loft(&limb_rings(), 12, Caps::FLAT)
}
pub fn drum() -> PMesh {
    lathe(&[(0.0, 0.0), (0.29, 0.0), (0.29, 0.44), (0.29, 0.88), (0.0, 0.88)].map(Vec2::from), 32)
}
fn ring_profile(n: usize, a: f32, b: f32) -> Vec<Vec2> {
    (0..n).map(|i| {
        let (s, c) = (i as f32 / n as f32 * TAU).sin_cos();
        Vec2::new(c * a, s * b)
    }).collect()
}
/// Quarter bend of a pipe, given clockwise on purpose.
pub fn hook() -> PMesh {
    let path: Vec<Vec3> = (0..10).map(|i| {
        let (s, c) = (i as f32 / 9.0 * TAU / 4.0).sin_cos();
        Vec3::new(1.0 - c, s, 0.1 * s)
    }).collect();
    let mut p = ring_profile(12, 0.05, 0.05);
    p.reverse();
    sweep(&p, &frames(&path, Vec3::Z, false), false)
}
/// Closed path that is not flat, square profile.
pub fn brim() -> PMesh {
    let path: Vec<Vec3> = (0..24).map(|i| {
        let a = i as f32 / 24.0 * TAU;
        Vec3::new(a.cos() * 0.15, 0.02 * (2.0 * a).cos(), a.sin() * 0.18)
    }).collect();
    let square = [(-0.03, -0.004), (0.03, -0.004), (0.03, 0.004), (-0.03, 0.004)].map(Vec2::from);
    sweep(&square, &frames(&path, Vec3::Y, true), true)
}
