//! Wave 8, lane GAUGE. U1 U2: geometry of the light moon and its neighbours, readable at every window size.
//!
//! Angles: degrees, clockwise from straight up on the screen. Screen y points down. World: yaw 0 looks along -Z.
//! Same convention as wave 7's `radar.rs`, so that its ring and this file fit together (`docs/wave8/spec/FOR-DISC7.md`).
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Every number of the instrument. Pixels are at UI scale 1 (window 900 px high).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GaugeLaw {
    /// Radius of the moon, px, 26..=28. 44 px across in the smallest window is the floor: at 27 px nobody saw it (PARENT, gate 8.3).
    pub moon_px: f32,
    /// Length of a tick that counts, px, 5..=8.
    pub tick_px: f32,
    /// Thickness of a tick, px, 2.36..=3.5.
    pub tick_w_px: f32,
    /// Height of the rags in a full searchlight, share of the radius, 0.2..=0.35.
    pub rag: f32,
    /// Air between ring and moon, px, 0.5..=4.
    pub air_px: f32,
    /// Where the moon hangs on the ring, degrees, 194..=210 (lower left; 196 keeps clear of the headshot strip).
    pub hang_deg: f32,
    /// Thickness of the seen-from dots, px, 1.77..=3.
    pub dot_px: f32,
    /// Speed under which the agent counts as standing still, m/s, 0.1..=0.6.
    pub still_mps: f32,
    /// Weight of the certainty on what is left of the ghost, 0.5..=1.5.
    pub k_ghost: f32,
}

impl Default for GaugeLaw {
    fn default() -> Self {
        Self { moon_px: 27.0, tick_px: 5.0, tick_w_px: 2.6, rag: 0.28, air_px: 0.7, hang_deg: 196.0, dot_px: 2.0, still_mps: 0.3, k_ghost: 1.0 }
    }
}

impl GaugeLaw {
    pub const LOW: GaugeLaw = GaugeLaw { moon_px: 26.0, tick_px: 5.0, tick_w_px: 2.36, rag: 0.2, air_px: 0.5, hang_deg: 194.0, dot_px: 1.77, still_mps: 0.1, k_ghost: 0.5 };
    pub const HIGH: GaugeLaw = GaugeLaw { moon_px: 28.0, tick_px: 8.0, tick_w_px: 3.5, rag: 0.35, air_px: 4.0, hang_deg: 210.0, dot_px: 3.0, still_mps: 0.6, k_ghost: 1.5 };
}

fn c01(x: f32) -> f32 {
    if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 }
}
fn fin(x: f32, or: f32) -> f32 {
    if x.is_finite() { x } else { or }
}

/// Screen scale from the logical height, 0.85..=1.6; 1 at 900 px. The same as wave 7's `radar::ui_scale`.
pub fn ui_scale(screen_h: f32) -> f32 {
    fin(screen_h / 900.0, 1.0).clamp(0.85, 1.6)
}

/// Point at `deg` on a circle, from its middle.
pub fn polar(r: f32, deg: f32) -> Vec2 {
    let (s, c) = deg.to_radians().sin_cos();
    Vec2::new(s, -c) * r
}

// ---------------------------------------------------------------- the moon

/// Where the shadow line crosses the middle of the moon, in radii: -1 new moon .. +1 full moon. The line is half an ellipse,
/// so the lit area is `(1 + k) / 2` of the disc and equals the exposure exactly.
pub fn moon_k(exposure: f32) -> f32 {
    2.0 * c01(exposure) - 1.0
}

/// Is this point of the unit disc lit? `x` toward the lit side.
pub fn moon_lit(p: Vec2, exposure: f32) -> bool {
    p.length_squared() <= 1.0 && p.x > -moon_k(exposure) * (1.0 - p.y * p.y).max(0.0).sqrt()
}

/// Outline of the lit part, unit radius, lit side at +x: down the limb, back up along the shadow line.
pub fn moon_outline(exposure: f32, n: usize) -> Vec<Vec2> {
    let (n, k) = (n.clamp(8, 512), moon_k(exposure));
    let at = |i: usize| (i as f32 / n as f32 * PI).sin_cos();
    let limb = (0..=n).map(at).map(|(s, c)| Vec2::new(s, -c));
    let back = (1..n).rev().map(at).map(|(s, c)| Vec2::new(-k * s, -c));
    limb.chain(back).collect()
}

/// Area of a closed outline.
pub fn area(o: &[Vec2]) -> f32 {
    (0..o.len()).map(|i| o[i].perp_dot(o[(i + 1) % o.len()])).sum::<f32>().abs() * 0.5
}

/// Steps 0 Black, 1 Dim, 2 Half, 3 Lit, 4 Glaring, with hysteresis. Only for the test hook and while LIGHT is silent.
pub fn step_of(lit: f32, prev: u8) -> u8 {
    let lit = c01(lit);
    [0.08, 0.25, 0.50, 0.80].iter().enumerate().filter(|(i, t)| lit > *t + if prev as usize > *i { -0.02 } else { 0.02 }).count() as u8
}

/// Teeth of the torn rim.
pub const RAGS: f32 = 11.0;

/// Radius of the rim at `deg`, in moon radii: 1 when no searchlight touches him, else pointed rags out to `1 + law.rag`.
/// `turn` moves the rags (0..1 = one tooth), so that the rim flickers in steps like a drawing.
pub fn rim(deg: f32, beam: f32, turn: f32, law: &GaugeLaw) -> f32 {
    let x = (fin(deg, 0.0) / 360.0 * RAGS + fin(turn, 0.0)).rem_euclid(1.0);
    1.0 + rag_height(beam, law) * (1.0 - (2.0 * x - 1.0).abs())
}

/// A searchlight shows at once: the rags start at 45 % of their height, never as a tremble that could be missed.
pub fn rag_height(beam: f32, law: &GaugeLaw) -> f32 {
    let b = c01(beam);
    if b < 0.02 { 0.0 } else { law.rag * (0.45 + 0.55 * b) }
}

// ---------------------------------------------------------------- the ring and the place of the moon

/// The radar as it is this frame, logical px. Whoever draws the ring fills it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    /// Middle on the screen.
    pub c: Vec2,
    /// Radius of the map.
    pub r_disc: f32,
    /// Outer radius of everything round it (arcs included).
    pub r_out: f32,
    /// Metres from the arrow to the rim of the map.
    pub range_m: f32,
}

impl Ring {
    /// Today's radar (`hud.rs`: box 230 px, 20 px from the corner, scaled by `hud_radar_scale`). Its men and its arrow lie 5 px up and left
    /// of the middle of the printed disc (seen on a capture), and the marks must agree with the men, so this is THEIR middle.
    pub fn wave6(screen: Vec2, scale: f32) -> Ring {
        let s = fin(scale, 1.0).clamp(0.3, 1.0);
        Ring { c: Vec2::new(screen.x - 20.0 - 120.0 * s, 20.0 + 110.0 * s), r_disc: 110.0 * s, r_out: 117.0 * s, range_m: 45.0 }
    }
    /// Wave 7's ring with his default numbers (`co_law/radar.rs`: Disc::new, arcs, centre). `size` 0.58 = open fire. A PORT for the tests of this
    /// crate, tied to `co_law` in `co_game/src/ties7.rs`; the game builds its ring from `co_law` itself.
    pub fn wave7(screen: Vec2, size: f32) -> Ring {
        let ui = ui_scale(screen.y);
        let r = (96.0 * ui * size).max(52.0 * ui);
        let out = r + 4.0 + ((14.0 + 4.0 * (1.0 - size)) * ui).max(11.0);
        Ring { c: Vec2::new(screen.x - 20.0 - out - 1.0, 20.0 + out + 1.0), r_disc: r, r_out: out, range_m: 45.0 * r / (96.0 * ui) }
    }
    pub fn px_per_m(&self) -> f32 {
        self.r_disc / self.range_m.max(1.0)
    }
    /// World offset from the agent to pixels from the middle; his view is up. Same turn as `hud.rs::radar_xy`.
    pub fn place(&self, rel: Vec3, yaw: f32) -> Vec2 {
        let (s, c) = fin(yaw, 0.0).sin_cos();
        let v = Vec2::new(rel.x * c - rel.z * s, rel.x * s + rel.z * c) * self.px_per_m();
        if v.is_finite() { v.clamp(Vec2::splat(-1e4), Vec2::splat(1e4)) } else { Vec2::ZERO }
    }
}

/// The moon on the ring, logical px on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dock {
    pub c: Vec2,
    pub r: f32,
    /// Direction from ring to moon, degrees. The ticks sit on that side.
    pub out_deg: f32,
    /// Radius that holds the rags and their paper edge.
    pub r_rag: f32,
    /// Radius that holds the ticks too.
    pub reach: f32,
    pub tick_w: f32,
}

/// Paper edge round everything that lies on the picture, px.
pub const HALO_PX: f32 = 1.6;

/// The moon hangs outside the ring at the lower left and follows it when it shrinks. It keeps its own size.
pub fn dock(ring: &Ring, ui: f32, law: &GaugeLaw) -> Dock {
    let u = fin(ui, 1.0).clamp(0.85, 1.6);
    let r = law.moon_px * u;
    let r_rag = r * (1.0 + law.rag) + HALO_PX;
    Dock {
        c: ring.c + polar(ring.r_out + law.air_px * u + r_rag, law.hang_deg),
        r,
        out_deg: law.hang_deg,
        r_rag,
        reach: r_rag + law.tick_px * u + HALO_PX,
        tick_w: law.tick_w_px * u,
    }
}

/// Degrees between two ticks.
pub const TICK_GAP: f32 = 31.0;

impl Dock {
    /// Tick `i` of 5: (from, to) on the screen. A tick that counts (`i <= step`) is long, the others are stubs.
    pub fn tick(&self, i: u8, step: u8) -> (Vec2, Vec2) {
        let deg = self.out_deg + (i.min(4) as f32 - 2.0) * TICK_GAP;
        let (r0, r1) = (self.r_rag, self.reach - HALO_PX);
        let to = if i <= step { r1 } else { r0 + (r1 - r0) * 0.3 };
        (self.c + polar(r0, deg), self.c + polar(to, deg))
    }
}

// ---------------------------------------------------------------- the arrow

/// Outline of the arrow, px at UI scale 1, pointing up: 0 standing (tall), 1 crouched (low), 2 prone (flat).
pub fn arrow(stance: u8) -> [Vec2; 4] {
    let (tip, wide, base, notch) = [(-12.5, 7.5, 10.0, 5.5), (-7.5, 10.0, 8.0, 3.0), (-4.5, 13.0, 5.0, 1.0)][stance.min(2) as usize];
    [Vec2::new(0.0, tip), Vec2::new(wide, base), Vec2::new(0.0, notch), Vec2::new(-wide, base)]
}

/// Share of the arrow below the line `y` (screen y, down).
pub fn arrow_below(stance: u8, y: f32) -> f32 {
    let a = arrow(stance);
    // Half of it: tip, right foot, notch. The other half is its mirror.
    let tri = [a[0], a[1], a[2]];
    let mut cut: Vec<Vec2> = Vec::with_capacity(5);
    for i in 0..3 {
        let (p, q) = (tri[i], tri[(i + 1) % 3]);
        if p.y >= y {
            cut.push(p);
        }
        if (p.y >= y) != (q.y >= y) {
            cut.push(p.lerp(q, (y - p.y) / (q.y - p.y)));
        }
    }
    if cut.len() < 3 { 0.0 } else { (area(&cut) / area(&tri)).clamp(0.0, 1.0) }
}

/// The arrow is ink above this line and paper below it. The paper has the same share of the arrow as the light has of the moon.
pub fn arrow_line(stance: u8, exposure: f32) -> f32 {
    let (e, a) = (c01(exposure), arrow(stance));
    let (mut hi, mut lo) = (a[0].y - 0.5, a[1].y + 0.5);
    if e <= 0.0 {
        return lo;
    }
    if e >= 1.0 {
        return hi;
    }
    for _ in 0..24 {
        let m = 0.5 * (hi + lo);
        if arrow_below(stance, m) > e { hi = m } else { lo = m }
    }
    0.5 * (hi + lo)
}

// ---------------------------------------------------------------- on the map

/// The seen-from circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeenRing {
    pub r_px: f32,
    /// He can be seen from beyond this map: the dots become strokes that point outward at the rim.
    pub beyond: bool,
    pub dots: u32,
    pub dot_px: f32,
}

/// Drawn only while he stands still or crouches, and never smaller than the arrow. `metres` = `Exposure.seen_from_m`; no
/// coefficient, it is the truth.
pub fn seen_ring(metres: f32, speed: f32, low: bool, ring: &Ring, ui: f32, law: &GaugeLaw) -> Option<SeenRing> {
    let u = fin(ui, 1.0).clamp(0.85, 1.6);
    let (m, v) = (fin(metres, 0.0), fin(speed, 9.0));
    let r = m * ring.px_per_m();
    if (v > law.still_mps && !low) || r < 15.0 * u {
        return None;
    }
    let rim = ring.r_disc - 5.0 * u;
    let r_px = r.min(rim);
    Some(SeenRing { r_px, beyond: r > rim, dots: (TAU * r_px / (7.0 * u)).round() as u32, dot_px: law.dot_px * u })
}

/// How much of the ghost's paper is torn away, 0 whole .. 0.8 last shreds; None = nothing left to draw.
pub fn torn(sure: f32, law: &GaugeLaw) -> Option<f32> {
    let s = c01(c01(sure) * law.k_ghost);
    (s > 0.04).then(|| 0.8 * (1.0 - s))
}

/// Metres he must have walked away from his ghost before it is drawn: before that it is no memory, it is him.
pub const GHOST_APART_M: f32 = 3.0;
/// In the world it also needs this much air to the lens (the camera hangs 3.6 m behind him), or it fills the picture.
pub const GHOST_LENS_M: f32 = 4.0;

/// Is the ghost drawn (on the map, in the world)?
pub fn ghost_drawn(from_agent_m: f32, from_lens_m: f32) -> (bool, bool) {
    let map = from_agent_m.is_finite() && from_agent_m >= GHOST_APART_M;
    (map, map && from_lens_m.is_finite() && from_lens_m >= GHOST_LENS_M)
}

/// Mark at `v` px from the middle, kept on the map with `air` px to the rim. true = it lies beyond the map.
pub fn keep_on(ring: &Ring, v: Vec2, air: f32) -> (Vec2, bool) {
    let most = (ring.r_disc - air).max(1.0);
    if v.length() > most { (v.normalize_or(Vec2::NEG_Y) * most, true) } else { (v, false) }
}

/// A searchlight seen from above: the part of the floor where its cone can touch a man.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wedge {
    /// Half angle on the map, radians.
    pub half: f32,
    /// Metres from the lamp's foot where it begins to touch a standing man, and where it ends.
    pub near_m: f32,
    pub far_m: f32,
}

pub const MAN_M: f32 = 1.8;

/// The TRUE wedge: a lamp on a tower passes over what stands close to it, and its light ends where it meets the floor.
/// `floor_y` = the agent's feet.
pub fn beam_wedge(pos: Vec3, dir: Vec3, outer: f32, range: f32, floor_y: f32) -> Option<Wedge> {
    let (d, o, range) = (dir.normalize_or_zero(), fin(outer, 0.0).clamp(0.005, 1.4), fin(range, 0.0).clamp(0.0, 1000.0));
    if d == Vec3::ZERO || !pos.is_finite() || range <= 0.0 {
        return None;
    }
    let down = (-d.y).clamp(-1.0, 1.0).asin();
    let h = pos.y - fin(floor_y, 0.0);
    // Height of a ray at pitch `a` (positive = down) after x metres: h - x tan a.
    let reach = |drop: f32, a: f32| if drop <= 0.0 { 0.0 } else if a <= 1e-3 { f32::INFINITY } else { drop / a.min(1.55).tan() };
    let near = reach(h - MAN_M, down + o);
    let far = if h <= 0.0 { range } else { reach(h, down - o) }.min(range * (down - o).max(0.0).cos().max(0.05));
    let half = if down + o >= 1.5 { PI } else { (o.sin() / down.cos().max(1e-3)).min(1.0).asin() };
    (near < far).then_some(Wedge { half, near_m: near, far_m: far })
}

// ---------------------------------------------------------------- weapon and door

/// How far round `i` of `n` blushes, 0 cool .. 1 hot. Round 0 lies at the muzzle side and is the first to blush.
pub fn blush(i: usize, n: usize, heat: f32) -> f32 {
    c01(c01(heat) * n.max(1) as f32 - i as f32)
}

/// Opening of the ear beside a door's tag word, 0 shut .. 1 wide, for the loudness the door will make (0.04 .. 0.54).
pub fn ear(loudness: f32) -> f32 {
    c01((fin(loudness, 0.0) - 0.04) / 0.5)
}

/// Points of a hanging thread from `a` to `b`, sagging by 6 % of its length.
pub fn thread(a: Vec3, b: Vec3, u: f32) -> Vec3 {
    let t = c01(u);
    a.lerp(b, t) - Vec3::Y * (a.distance(b).min(40.0) * 0.06 * 4.0 * t * (1.0 - t))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [(f32, f32); 4] = [(1280.0, 720.0), (1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1440.0)];
    const HOSTILE: [f32; 7] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1e9, 0.0, 1.0, 1e9];

    fn laws() -> [GaugeLaw; 3] {
        [GaugeLaw::LOW, GaugeLaw::default(), GaugeLaw::HIGH]
    }

    fn rings(s: Vec2) -> Vec<Ring> {
        (0..=10).flat_map(|i| [Ring::wave7(s, 0.58 + 0.042 * i as f32), Ring::wave6(s, 0.5 + 0.05 * i as f32)]).collect()
    }

    #[test]
    fn gauge_moon_area_is_the_exposure() {
        let mut last = -1.0;
        for i in 0..=200 {
            let e = i as f32 / 200.0;
            // counted on a grid
            let (mut lit, mut all) = (0u32, 0u32);
            for y in 0..200 {
                for x in 0..200 {
                    let p = Vec2::new((x as f32 + 0.5) / 100.0 - 1.0, (y as f32 + 0.5) / 100.0 - 1.0);
                    all += (p.length_squared() <= 1.0) as u32;
                    lit += moon_lit(p, e) as u32;
                }
            }
            let grid = lit as f32 / all as f32;
            // and from the outline
            let line = area(&moon_outline(e, 256)) / PI;
            assert!((grid - e).abs() < 0.006, "exposure {e}: {grid} of the disc is lit");
            assert!((line - e).abs() < 0.002, "exposure {e}: outline holds {line}");
            assert!(line > last, "exposure {e}: the moon must grow");
            last = line;
        }
    }

    #[test]
    fn gauge_steps_do_not_flicker() {
        let mut s = 0;
        let mut seen = vec![0];
        for i in 0..=1000 {
            let n = step_of(i as f32 / 1000.0, s);
            assert!(n >= s);
            if n != s {
                seen.push(n);
            }
            s = n;
        }
        assert_eq!(seen, [0, 1, 2, 3, 4]);
        for t in [0.08, 0.25, 0.5, 0.8f32] {
            let mut s = step_of(t, 0);
            let first = s;
            let mut changes = 0;
            for i in 0..100 {
                let n = step_of(t + if i % 2 == 0 { 0.015 } else { -0.015 }, s);
                changes += (n != s) as u32;
                s = n;
            }
            assert!(changes == 0, "{t}: {first} then {changes} changes");
        }
    }

    #[test]
    fn gauge_moon_never_covers_anything() {
        for law in laws() {
            for (w, h) in SCREENS {
                let s = Vec2::new(w, h);
                for ring in rings(s) {
                    let d = dock(&ring, ui_scale(h), &law);
                    let who = format!("{w}x{h} disc {:.0}", ring.r_disc);
                    // Minimum sizes of PROMPT section 3.
                    assert!(2.0 * d.r >= 44.0, "{who}: moon {:.1} px across", 2.0 * d.r);
                    assert!(d.tick_w >= 2.0 && law.dot_px * ui_scale(h) >= 1.5, "{who}: tick {:.2}", d.tick_w);
                    // Torn rim and every tick stay outside the ring, but close to it.
                    let gap = d.c.distance(ring.c) - d.r_rag - ring.r_out;
                    assert!((0.0..=7.0).contains(&gap), "{who}: {gap:.1} px to the ring");
                    for i in 0..5 {
                        let (a, b) = d.tick(i, 4);
                        assert!(a.distance(ring.c).min(b.distance(ring.c)) > ring.r_out + d.tick_w, "{who}: tick {i} on the arcs");
                        assert!(b.distance(d.c) <= d.reach);
                    }
                    // lower left of the ring
                    assert!(d.c.x < ring.c.x && d.c.y > ring.c.y, "{who}");
                    let (lo, hi) = (d.c - d.reach, d.c + d.reach);
                    assert!(lo.min_element() > 0.0 && hi.x < w && hi.y < h, "{who}: off the page");
                    // left, top, right, bottom of the neighbours
                    let blocks = [
                        ("objective card", 0.0, 0.0, 20.0 + 420.0, 0.45 * h),
                        ("status card", 0.0, h - 230.0, 340.0, h),
                        ("weapon card", w - 350.0, h - 250.0, w, h),
                        ("reticle", 0.4 * w, 0.0, 0.6 * w, h),
                        ("agent, right shoulder", 0.22 * w, 0.25 * h, 0.42 * w, h),
                        ("agent, left shoulder", 0.58 * w, 0.25 * h, 0.78 * w, h),
                    ];
                    for (n, x0, y0, x1, y1) in blocks {
                        assert!(lo.x >= x1 || hi.x <= x0 || lo.y >= y1 || hi.y <= y0, "{who}: moon {lo} {hi} over {n}");
                    }
                }
            }
        }
    }

    /// The headshot strip ends 266 px from the right edge (`hud.rs::strip_layout_for`).
    #[test]
    fn gauge_moon_leaves_the_strip_alone() {
        for (w, h) in SCREENS {
            for ring in rings(Vec2::new(w, h)) {
                let d = dock(&ring, ui_scale(h), &GaugeLaw::default());
                println!("GAUGE {w}x{h} disc {:.0}: moon {:.1} px across at {:.0}, reach {:.1}", ring.r_disc, 2.0 * d.r, d.c, d.reach);
                // Wave 7's ring crosses that line by itself in windows of 1080 rows and more; the moon adds nothing to it.
                let free = (w - 266.0).min(ring.c.x - ring.r_out);
                assert!(d.c.x - d.reach >= free, "{w}x{h} disc {:.0}: {:.0} < {free:.0}", ring.r_disc, d.c.x - d.reach);
            }
        }
    }

    #[test]
    fn gauge_rags_show_a_searchlight_and_stay_in_their_place() {
        for law in laws() {
            assert!((0..360).all(|a| rim(a as f32, 0.0, 0.3, &law) == 1.0), "no beam, no rags");
            for b in [0.05, 0.5, 1.0] {
                let r: Vec<f32> = (0..3600).map(|a| rim(a as f32 * 0.1, b, 0.0, &law)).collect();
                let (lo, hi) = r.iter().fold((9.0f32, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
                assert!(lo < 1.01 && hi <= 1.0 + law.rag + 1e-5, "{lo} {hi}");
                assert!((hi - 1.0) * law.moon_px * 0.85 >= 1.1, "beam {b}: rags of {:.1} px cannot be seen", (hi - 1.0) * law.moon_px * 0.85);
                let tips = (0..3600).filter(|&i| r[i] > r[(i + 3599) % 3600] && r[i] >= r[(i + 1) % 3600]).count();
                assert_eq!(tips, RAGS as usize);
            }
        }
    }

    #[test]
    fn gauge_arrow_says_the_same_as_the_moon() {
        for st in 0..3 {
            assert_eq!((arrow_below(st, arrow_line(st, 0.0)), arrow_below(st, arrow_line(st, 1.0))), (0.0, 1.0));
            for i in 0..=100 {
                let e = i as f32 / 100.0;
                let got = arrow_below(st, arrow_line(st, e));
                assert!((got - e).abs() < 0.01, "stance {st}, exposure {e}: {got}");
            }
        }
        // Three outlines that no eye confuses: height over width falls by at least a third each time.
        let ratio = |s: u8| (arrow(s)[1].y - arrow(s)[0].y) / (2.0 * arrow(s)[1].x);
        assert!(ratio(1) < 0.67 * ratio(0) && ratio(2) < 0.67 * ratio(1), "{} {} {}", ratio(0), ratio(1), ratio(2));
    }

    #[test]
    fn gauge_seen_ring_is_true_and_quiet_while_he_walks() {
        let ring = Ring::wave7(Vec2::new(1600.0, 900.0), 1.0);
        for law in laws() {
            assert_eq!(seen_ring(20.0, 2.0, false, &ring, 1.0, &law), None);
            let r = seen_ring(20.0, 0.0, false, &ring, 1.0, &law).unwrap();
            assert!((r.r_px / ring.px_per_m() - 20.0).abs() < 1e-3 && !r.beyond);
            assert!(seen_ring(20.0, 2.0, true, &ring, 1.0, &law).is_some(), "crouched he may move");
            let far = seen_ring(80.0, 0.0, false, &ring, 1.0, &law).unwrap();
            assert!(far.beyond && far.r_px < ring.r_disc);
        }
    }

    #[test]
    fn gauge_wedge_is_where_a_man_is_really_touched() {
        for (h, down, o) in [(8.0f32, 25.0f32, 6.0f32), (4.0, 10.0, 9.0), (12.0, 40.0, 4.0), (6.0, 3.0, 8.0)] {
            let (p, a, o) = (Vec3::new(0.0, h, 0.0), down.to_radians(), o.to_radians());
            let d = Vec3::new(0.0, -a.sin(), -a.cos());
            let w = beam_wedge(p, d, o, 60.0, 0.0).unwrap();
            // the cone itself, asked at 19 heights of a man
            let touched = |x: f32| {
                (0..=18).any(|i| {
                    let q = Vec3::new(0.0, 0.1 * i as f32, -x) - p;
                    q.length() <= 60.0 && q.angle_between(d) <= o
                })
            };
            for i in 1..600 {
                let x = i as f32 * 0.1;
                if (x - w.near_m).abs() > 0.4 && (x - w.far_m).abs() > 0.8 {
                    assert_eq!(touched(x), x > w.near_m && x < w.far_m, "lamp {h} m, {down} deg: {x} m, wedge {w:?}");
                }
            }
        }
        assert_eq!(beam_wedge(Vec3::Y * 8.0, Vec3::Y, 0.1, 60.0, 0.0), None, "a lamp at the sky touches nobody");
    }

    #[test]
    fn gauge_ghost_tears_away() {
        for law in laws() {
            assert_eq!(torn(0.0, &law), None);
            let mut last = 1.0;
            for i in 10..=100 {
                let t = torn(i as f32 / 100.0, &law).unwrap();
                assert!((0.0..=0.8).contains(&t) && t <= last);
                last = t;
            }
        }
        // At his heels: nothing. He left it, but it stands before the lens: on the map only.
        assert_eq!((ghost_drawn(1.5, 6.0), ghost_drawn(3.5, 1.0), ghost_drawn(8.0, 10.0), ghost_drawn(f32::NAN, 9.0)), ((false, false), (true, false), (true, true), (false, false)));
        assert_eq!((blush(0, 8, 0.2), blush(7, 8, 0.2), blush(7, 8, 1.0)), (1.0, 0.0, 1.0));
        assert!(ear(0.04) == 0.0 && ear(0.54) == 1.0);
        assert_eq!((thread(Vec3::ZERO, Vec3::X, 0.0), thread(Vec3::ZERO, Vec3::X, 1.0)), (Vec3::ZERO, Vec3::X));
    }

    #[test]
    fn gauge_broken_inputs_stay_finite() {
        let law = GaugeLaw::default();
        let ring = Ring::wave6(Vec2::new(1280.0, 720.0), 1.0);
        for x in HOSTILE {
            for y in HOSTILE {
                let d = dock(&Ring::wave6(Vec2::new(1280.0, 720.0), x), y, &law);
                let p = ring.place(Vec3::new(x, 0.0, y), y);
                let mut out = vec![d.c.x, d.c.y, d.r, rim(x, y, x, &law), arrow_line(0, x), moon_k(x), ui_scale(x), p.x, p.y, blush(3, 0, x), ear(x)];
                if let Some(s) = seen_ring(x, y, true, &ring, y, &law) {
                    out.push(s.r_px);
                }
                if let Some(w) = beam_wedge(Vec3::new(0.0, x, 0.0), Vec3::new(0.0, y, -1.0), x, y, 0.0) {
                    out.extend([w.half, w.near_m, w.far_m]);
                }
                assert!(out.iter().all(|v| v.is_finite()), "{x} {y}: {out:?}");
            }
        }
    }
}
