//! Row E5 (LETTER-15): a stunned man wears three stars that run in a tilted ring round his head, each pulling a trail of ink.
//! The ring slows down with him and the stars go out one by one: it is a clock. Stars = he wakes in seconds; a sleeper
//! breathes Z's instead (row E6). QA: `CO_W6_ON=E5 CO_W6_CONDITION=stunned@4,6`. Telemetry `stun_rings`, `stun_stars`.
use super::page::{hash01, lin};
use super::{comic, FxState, Word};
use crate::plugins::letter_pass::{LetterFrame, Mark, K_RIBBON, K_STAR};
use crate::state::*;
use bevy::prelude::*;
use co_core::{BodyPart, CueId};
use std::f32::consts::TAU;

pub const RINGS_MAX: usize = 6;
pub const SEEN_M: f32 = 40.0;
/// Shorter stuns get no ring: nobody could read it.
pub const LEAST_S: f32 = 0.8;
pub const STAR_M: f32 = 0.11;
const TRAIL: f32 = 75.0 / 360.0 * TAU;
const TRAIL_PARTS: usize = 6;

/// Turns per second: 1.3 when hit, 0.5 when he is almost back.
pub fn turns_per_s(left_s: f32, total_s: f32) -> f32 {
    0.5 + 0.8 * (left_s / total_s.max(0.01)).clamp(0.0, 1.0)
}

/// Size 0..1 of the three stars: in the last `max(0.5 s, 25 %)` one goes out per third.
pub fn star_sizes(left_s: f32, total_s: f32) -> [f32; 3] {
    let third = (0.25 * total_s).max(0.5).min(total_s) / 3.0;
    [2.0, 1.0, 0.0].map(|k| ((left_s - k * third) / third).clamp(0.0, 1.0)).map(|s| if s < 1.0 { s.sqrt() } else { 1.0 })
}

/// Place of star `k` on the ring, radians: 120 degrees apart, set by hand (+-8 degrees).
pub fn star_angle(k: usize, phase: f32, seed: u32) -> f32 {
    phase + k as f32 / 3.0 * TAU + (hash01(seed, k as u32) - 0.5) * 2.0 * 8f32.to_radians()
}

#[derive(Default)]
pub struct Ring {
    id: u32,
    phase: f32,
    at: Vec3,
    seen: bool,
    z_next: f32,
}

struct Look {
    fill: [[f32; 4]; 2],
    line: [f32; 4],
    trail: [f32; 4],
    points: f32,
    contour: f32,
}

fn look(era: comic::Era, p: &Palette) -> Look {
    let (paper, ink, red, yellow) = (lin(p.paper), lin(p.ink), lin(p.accents[0]), lin(p.accents[1]));
    match era {
        comic::Era::LigneClaire => Look { fill: [yellow; 2], line: ink, trail: ink, points: 6.0, contour: 0.045 },
        comic::Era::Pulp => Look { fill: [yellow, red], line: ink, trail: ink, points: 5.0, contour: 0.055 },
        comic::Era::Manga => Look { fill: [ink; 2], line: paper, trail: ink, points: 5.0, contour: 0.06 },
        comic::Era::GraphicNovel => Look { fill: [paper; 2], line: ink, trail: paper, points: 5.0, contour: 0.03 },
    }
}

/// One ring: `n` its axis, `r` its radius, `size` a star. `eye` = where the reader is, `cam` = his right and up.
#[allow(clippy::too_many_arguments)]
fn draw(out: &mut Vec<Mark>, l: &Look, c: Vec3, n: Vec3, r: f32, size: f32, phase: f32, sizes: [f32; 3], seed: u32, eye: Vec3, cam: (Vec3, Vec3), slack: f32) {
    let x = cam.0.reject_from_normalized(n).normalize_or(Vec3::X);
    let y = n.cross(x);
    let on = |a: f32, r: f32| c + (x * a.cos() + y * a.sin()) * r;
    let mut trail = |a0: f32, len: f32, r: f32, w0: f32, w1: f32, s: f32| {
        for i in 0..TRAIL_PARTS {
            let (u0, u1) = (i as f32 / TRAIL_PARTS as f32, (i + 1) as f32 / TRAIL_PARTS as f32);
            let (p, q) = (on(a0 - len * u0, r), on(a0 - len * u1, r));
            // the ribbon turns its flat side to the reader
            let side = |p: Vec3, q: Vec3| (q - p).cross(eye - p).normalize_or(n) * 0.5;
            let (sp, sq) = (side(p, q) * w0, side(q, q + (q - p)) * w0);
            let wear = (1.0 - w1) * u0;
            out.push(Mark { at: [p - sp, q - sq, q + sq, p + sp], cell: [u0, 0.0, u1, 1.0], ratio: w0 / p.distance(q).max(1e-4), fill: l.trail, line: l.trail, a: [0.0, wear * 0.25, 0.0, K_RIBBON], b: [s, slack, 0.0, 0.0], ..default() });
        }
    };
    for k in 0..3 {
        if sizes[k] <= 0.0 {
            continue;
        }
        let a = star_angle(k, phase, seed);
        trail(a - 0.12, TRAIL * sizes[k].max(0.4), r, size * 0.62 * sizes[k], 0.3, k as f32);
        trail(a - 0.30, TRAIL * 0.55, r * 1.17, size * 0.14, 1.0, k as f32 + 5.0);
    }
    for k in 0..3 {
        if sizes[k] <= 0.0 {
            continue;
        }
        let a = star_angle(k, phase, seed);
        // almost out: a dot of ink stays for a moment
        let s = size * sizes[k].max(0.22) * 0.65;
        let spin = phase * 0.6 + k as f32;
        let bob = n * (0.02 * (phase * 1.7 + k as f32 * 2.1).sin() * r / 0.24);
        let (rr, uu) = (cam.0 * spin.cos() + cam.1 * spin.sin(), cam.1 * spin.cos() - cam.0 * spin.sin());
        out.push(Mark { fill: l.fill[k % 2], line: l.line, a: [l.contour, 0.0, 0.0, K_STAR], b: [k as f32, slack, 0.0, l.points], ..Mark::flat(on(a, r) + bob, rr * s, uu * s) });
    }
}

type Heads<'w, 's> = Query<'w, 's, (&'static Actor, &'static ConditionC, &'static GlobalTransform, Option<&'static HitboxSet>, Option<&'static Player>)>;

#[allow(clippy::too_many_arguments)]
pub fn stun_stars(time: Res<Time>, mut rings: Local<Vec<Ring>>, mut st: ResMut<FxState>, heads: Heads, cam: Query<(&GlobalTransform, &Projection), With<MainCamera>>, palette: Res<Palette>, camfx: Res<CameraFx>, mut frame: ResMut<LetterFrame>, mut tel: ResMut<Telemetry>) {
    if !st.g1 {
        return;
    }
    let (stars_on, sleep_on) = (!w6_off("E5"), !w6_off("E6"));
    let Ok((cg, proj)) = cam.single() else { return };
    let (eye, cr, cu, cf) = (cg.translation(), cg.right().as_vec3(), cg.up().as_vec3(), cg.forward().as_vec3());
    let tan = if let Projection::Perspective(p) = proj { (p.fov * 0.5).tan() } else { 0.4877 };
    let dt = time.delta_secs();
    let era = st.era.unwrap_or_default();
    let l = look(era, &palette);
    let (mut shown, mut stars) = (0, 0);
    for r in rings.iter_mut() {
        r.seen = false;
    }
    for (a, cond, gt, hb, is_player) in &heads {
        let (stunned, asleep) = (stars_on && cond.kind == CondKind::Stunned && cond.total_s >= LEAST_S, sleep_on && cond.kind == CondKind::Asleep);
        if !stunned && !asleep {
            continue;
        }
        let head = hb.and_then(|h| h.parts.iter().find(|(b, _)| *b == BodyPart::Head)).map(|(_, c)| ((c.a + c.b) * 0.5, c.radius, c.a.y.max(c.b.y) + c.radius));
        let (mid, hr, top) = head.unwrap_or((gt.translation() + Vec3::Y * 1.65, 0.11, gt.translation().y + 1.78));
        let want = Vec3::new(mid.x, top + 0.10, mid.z);
        let i = rings.iter().position(|r| r.id == a.id.0).unwrap_or_else(|| {
            rings.push(Ring { id: a.id.0, at: want, ..default() });
            rings.len() - 1
        });
        let ring = &mut rings[i];
        ring.seen = true;
        ring.at += (want - ring.at) * (1.0 - (-dt / 0.08).exp());
        let d = ring.at.distance(eye);
        if asleep {
            ring.z_next -= dt;
            if ring.z_next <= 0.0 && d < 25.0 {
                ring.z_next = 2.4;
                st.say(Word { text: "Z(Z)", cue: Some(CueId::Asleep), src: Some(a.id.0), pos: want + Vec3::Y * 0.15, color: palette.paper, shadow: palette.ink, tilt: -0.25, shooter: u32::MAX, ..default() });
            }
            continue;
        }
        ring.phase += dt * TAU * turns_per_s(cond.left_s, cond.total_s);
        if d > SEEN_M || shown >= RINGS_MAX || (ring.at - eye).dot(cf) < 0.3 || camfx.cinematic > 0.5 {
            continue;
        }
        let sizes = star_sizes(cond.left_s, cond.total_s);
        // tilted 18 degrees toward the reader, swaying 6 degrees at 0.5 Hz
        let sway = 6f32.to_radians() * (time.elapsed_secs() * 0.5 * TAU).sin();
        let toward = (eye - ring.at).with_y(0.0).normalize_or(Vec3::Z);
        let n = (Vec3::Y * (18f32.to_radians() + sway).cos() + toward * (18f32.to_radians() + sway).sin()).normalize();
        // a star is never under 12 px of a 1080 row page
        let least = 12.0 / 1080.0 * 2.0 * tan * d;
        let size = STAR_M.max(least * 1.6);
        let r = 1.6 * hr + 0.04 + (size - STAR_M) * 0.6;
        draw(&mut frame.marks, &l, ring.at, n, r, size * 1.55, ring.phase, sizes, a.id.0, eye, (cr, cu), 0.02);
        // the agent himself: the same ring, large and thin, at the edge of his page for 0.4 s
        if is_player.is_some() && cond.total_s - cond.left_s < 0.4 {
            let k = 2.0 * tan * 1.5;
            draw(&mut frame.marks, &l, eye + cf * 1.5, -cf, 0.35 * k, 0.07 * k, ring.phase, [1.0; 3], 5, eye, (cr, cu), -1.0);
        }
        shown += 1;
        stars = stars.max(sizes.iter().filter(|s| **s > 0.0).count());
    }
    rings.retain(|r| r.seen);
    tel.set("stun_rings", shown as f64);
    tel.set("stun_stars", stars as f64);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_go_out_one_by_one() {
        let n = |left: f32, total: f32| star_sizes(left, total).iter().filter(|s| **s > 0.0).count();
        for total in [1.2, 3.0, 8.0] {
            let w = (0.25f32 * total).max(0.5);
            assert_eq!((n(total, total), n(w + 0.01, total), n(w * 0.5, total), n(w * 0.2, total), n(0.0, total)), (3, 3, 2, 1, 0), "{total}");
            let mut last = 3;
            for k in 0..=200 {
                let c = n(total * (1.0 - k as f32 / 200.0), total);
                assert!(c <= last && last - c <= 1);
                last = c;
            }
        }
        // the agent's own 1.2 s: every star has 0.17 s to leave
        assert!((0.5f32 / 3.0 - 0.167).abs() < 0.01);
    }

    #[test]
    fn the_ring_is_set_by_hand_and_slows_down() {
        for seed in 0..50 {
            for phase in [0.0, 1.0, 40.0] {
                let a: Vec<f32> = (0..3).map(|k| star_angle(k, phase, seed)).collect();
                for (p, q) in [(a[0], a[1]), (a[1], a[2]), (a[2], a[0] + TAU)] {
                    assert!((104.0..=136.0).contains(&(q - p).to_degrees()), "{}", (q - p).to_degrees());
                }
            }
        }
        assert!((turns_per_s(3.0, 3.0) - 1.3).abs() < 1e-5 && (turns_per_s(0.0, 3.0) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn a_ring_is_three_stars_with_two_trails_each() {
        let p = Palette::default();
        let mut out = Vec::new();
        draw(&mut out, &look(comic::Era::Pulp, &p), Vec3::Y, Vec3::Y, 0.24, 0.11, 0.3, [1.0; 3], 1, Vec3::new(0.0, 1.5, 4.0), (Vec3::X, Vec3::Y), 0.02);
        assert_eq!((out.len(), out.iter().filter(|m| m.a[3] == K_STAR).count()), (3 * (2 * TRAIL_PARTS + 1), 3));
        // on the far half of the ring a star lies behind the head's centre
        assert!(out.iter().any(|m| (m.at[0] + m.at[2]).z * 0.5 < -0.05) && out.iter().any(|m| (m.at[0] + m.at[2]).z * 0.5 > 0.05));
    }
}
