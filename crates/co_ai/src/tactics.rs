//! Tactics: cover posts for idle/patrolling bots, engagement distance by weapon class.
//!
//! * **Cover posts.** A bot that stands still (patrol stop, sentry home) stands on a *cover line*:
//!   within [`COVER_NEAR`] (1.5 m) of a solid that reaches at least waist height, preferably with
//!   the cover between it and the likely threat (crouched chest hidden from the threat side) while a
//!   standing eye still watches that side (low cover / wall corner). [`find_post`] picks it near an
//!   anchor (spawn or patrol stop); [`assign_posts`] turns a level's spawn + patrol into posts.
//! * **Engagement bands.** [`band`] = (min, ideal, max) fight distance per weapon class: pistols
//!   fight close (ideal 9 m, never fire beyond 25 m), rifles far (ideal 22 m, up to 70 m). Cover
//!   choice aims for the ideal distance; a bot out of band advances (or holds) instead of firing.
use crate::Occluder;
#[cfg(test)]
use crate::visual_transmission;
use co_core::{Aabb, Ray, Vec3};

/// "Near cover" radius (m, horizontal, body centre to the cover footprint).
pub const COVER_NEAR: f32 = 1.5;
/// A solid counts as cover when it reaches at least this high above the floor.
pub const COVER_MIN_H: f32 = 0.8;
/// Search radius for a static bot's home post around its spawn (m).
pub const HOME_R: f32 = 10.0;
/// Search radius for a patrol stop's post around the authored stop (m).
pub const STOP_R: f32 = 6.0;
/// Seconds a patrolling bot holds a stop that has a cover post (scanning toward the threat side).
pub const POST_WAIT: f32 = 5.0;
/// Seconds it pauses at a stop with no cover in reach (keeps moving: no idling in the open).
pub const PASS_WAIT: f32 = 0.5;
/// Score cost (m of walking) of a post whose cover is not between it and the threat side.
pub const UNPROTECTED_COST: f32 = 7.0;
/// Gap between a post and its cover face (body radius 0.3 + margin).
pub const POST_GAP: f32 = 0.5;

/// Weapon family as the AI reasons about it (the client maps co_combat's `WeaponClass`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ArmClass {
    Pistol,
    Smg,
    Shotgun,
    #[default]
    Rifle,
    Mg,
    Sniper,
    Unarmed,
}

impl ArmClass {
    pub fn name(self) -> &'static str {
        match self {
            ArmClass::Pistol => "pistol",
            ArmClass::Smg => "smg",
            ArmClass::Shotgun => "shotgun",
            ArmClass::Rifle => "rifle",
            ArmClass::Mg => "mg",
            ArmClass::Sniper => "sniper",
            ArmClass::Unarmed => "unarmed",
        }
    }
}

/// Fight distances (m) for a weapon class.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngageBand {
    /// Closer than this the bot prefers to back off / not pick cover.
    pub min: f32,
    /// Distance the bot tries to fight from (cover choice, advance target).
    pub ideal: f32,
    /// Never fires beyond this; advances instead.
    pub max: f32,
}

pub fn band(c: ArmClass) -> EngageBand {
    let b = |min, ideal, max| EngageBand { min, ideal, max };
    match c {
        ArmClass::Pistol => b(3.0, 9.0, 25.0),
        ArmClass::Smg => b(4.0, 13.0, 40.0),
        ArmClass::Shotgun => b(2.0, 7.0, 18.0),
        ArmClass::Rifle => b(8.0, 22.0, 70.0),
        ArmClass::Mg => b(10.0, 25.0, 80.0),
        ArmClass::Sniper => b(20.0, 40.0, 150.0),
        ArmClass::Unarmed => b(0.0, 1.5, 2.0),
    }
}

/// Is a level a "pistol level" for the player (best weapon of the loadout is a pistol/SMG/shotgun)?
pub fn is_pistol_level(player_loadout: &[ArmClass]) -> bool {
    !player_loadout.iter().any(|c| matches!(c, ArmClass::Rifle | ArmClass::Mg | ArmClass::Sniper))
}

/// Band of a bot on a level: on pistol levels (the player carries nothing longer than an SMG) every
/// bot fights at pistol range too: ideal <= 12 m, never fires beyond 30 m (so fights happen where a
/// pistol can answer; jury V1: M2/M4 0 hits from 11/14 shots at long open ranges).
pub fn band_on_level(c: ArmClass, pistol_level: bool) -> EngageBand {
    let b = band(c);
    if pistol_level && c != ArmClass::Unarmed {
        EngageBand { min: b.min.min(4.0), ideal: b.ideal.min(12.0), max: b.max.min(30.0) }
    } else {
        b
    }
}

impl EngageBand {
    /// Score penalty of fighting from `d` metres (0 at the ideal distance).
    pub fn penalty(&self, d: f32) -> f32 {
        let mut p = 0.4 * (d - self.ideal).abs();
        if d < self.min {
            p += 30.0;
        }
        if d > self.max {
            p += 20.0;
        }
        p
    }
    pub fn in_range(&self, d: f32) -> bool {
        d <= self.max
    }
}

/// Is `b` cover for someone whose feet are at height `floor`: reaches >= `COVER_MIN_H` above the
/// floor, starts below the knee (not a balcony/roof), and is not the floor itself.
pub fn is_cover_solid(b: &Aabb, floor: f32) -> bool {
    b.max.y >= floor + COVER_MIN_H && b.min.y <= floor + 0.5 && (b.max.x - b.min.x).min(b.max.z - b.min.z) >= 0.05
}

/// Horizontal distance from `p` (feet) to the footprint of the nearest cover solid, if any within `within`.
pub fn cover_distance(p: Vec3, solids: &[Aabb], within: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for b in solids {
        if !is_cover_solid(b, p.y) {
            continue;
        }
        let dx = (b.min.x - p.x).max(p.x - b.max.x).max(0.0);
        let dz = (b.min.z - p.z).max(p.z - b.max.z).max(0.0);
        let d = (dx * dx + dz * dz).sqrt();
        if d <= within && best.is_none_or(|x| d < x) {
            best = Some(d);
        }
    }
    best
}

/// Within [`COVER_NEAR`] of cover?
pub fn near_cover(p: Vec3, solids: &[Aabb]) -> bool {
    cover_distance(p, solids, COVER_NEAR).is_some()
}

/// Wave 4 (H8) metric + rule: is a bot at `feet` firing at `target` FROM cover? A solid at least desk high
/// ([`crate::behaviour::LOW_COVER_H`]) above the bot's floor whose footprint comes within [`FIRE_COVER_R`] of the
/// feet, in front of or beside the bot (not behind it, relative to the target): a desk / low wall it fires over, or
/// the pillar / wagon corner it leans out from.
pub fn fighting_from_cover(feet: Vec3, target: Vec3, solids: &[Aabb]) -> bool {
    let to = (target - feet).with_y(0.0).normalize_or_zero();
    solids.iter().any(|b| {
        if b.max.y < feet.y + crate::behaviour::LOW_COVER_H || b.min.y > feet.y + 0.5 {
            return false;
        }
        let c = Vec3::new(feet.x.clamp(b.min.x, b.max.x), feet.y, feet.z.clamp(b.min.z, b.max.z));
        let d = (c - feet).with_y(0.0);
        let dl = d.length();
        dl <= FIRE_COVER_R && (dl < 1e-3 || d.dot(to) >= -0.2 * dl)
    })
}

/// Reach of [`fighting_from_cover`] (m, feet to the solid's footprint).
pub const FIRE_COVER_R: f32 = 1.2;

/// A place to stand still.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub pos: Vec3,
    /// Yaw to face while waiting there (toward the likely threat).
    pub face_yaw: f32,
    /// Distance to the cover footprint (m).
    pub cover_dist: f32,
    /// Crouched chest hidden from the threat side by adjacent cover.
    pub protected: bool,
    /// Standing eye sees out toward the threat side (>= 6 m clear).
    pub watch: bool,
}

fn first_hit_t<O: Occluder + ?Sized>(occ: &O, from: Vec3, dir: Vec3, max: f32) -> Option<f32> {
    occ.first_hit(&Ray { origin: from, dir }, max).map(|(_, h)| h.t_enter)
}

fn yaw_toward(dir: Vec3) -> f32 {
    (-dir.x).atan2(-dir.z)
}

/// Rate a candidate post at `p` (feet, on the floor) watching along `dir` (horizontal unit).
fn rate<O: Occluder + ?Sized>(p: Vec3, dir: Vec3, occ: &O) -> (bool, bool) {
    // Protected: the crouched chest ray toward the threat side hits cover within 1.5 m, and so does a
    // ray 25 deg to either side (the cover is a line, not a post).
    let chest = p + Vec3::Y * 0.9;
    let side = |a: f32| {
        let (s, c) = a.sin_cos();
        Vec3::new(dir.x * c - dir.z * s, 0.0, dir.x * s + dir.z * c)
    };
    let protected = first_hit_t(occ, chest, dir, 1.6).is_some() && (first_hit_t(occ, chest, side(0.44), 1.9).is_some() || first_hit_t(occ, chest, side(-0.44), 1.9).is_some());
    // Watch: a standing eye (or a half step to either side, i.e. a corner) sees 6 m out.
    let eye = p + Vec3::Y * 1.55;
    let lat = Vec3::new(-dir.z, 0.0, dir.x);
    let watch = [Vec3::ZERO, lat * 0.6, -lat * 0.6].iter().any(|o| first_hit_t(occ, eye + *o, dir, 6.0).is_none());
    (protected, watch)
}

/// Best post near `anchor` (feet) within `max_r` m watching toward `threat` (any point on the threat
/// side; only its direction matters). `stand(p)` returns the floor point an agent can stand on at
/// (x, z) on the anchor's floor, or None (inside a solid / no floor / another floor).
/// Returns None when no cover solid is reachable within `max_r`.
/// `reach(from, to)` must say whether an agent can walk from the anchor to a candidate (nav path found);
/// it is only asked for candidates that would become the new best.
pub fn find_post<O: Occluder + ?Sized>(anchor: Vec3, threat: Vec3, max_r: f32, solids: &[Aabb], occ: &O, stand: &dyn Fn(Vec3) -> Option<Vec3>, reach: &dyn Fn(Vec3, Vec3) -> bool) -> Option<Post> {
    let mut dir = (threat - anchor).with_y(0.0).normalize_or_zero();
    if dir == Vec3::ZERO {
        dir = Vec3::NEG_Z;
    }
    let face_yaw = yaw_toward(dir);
    // Only solids near the anchor can be cover for a candidate (cheap O(local) cover distance).
    let near_r = max_r + COVER_NEAR + 1.0;
    let local: Vec<Aabb> = solids
        .iter()
        .filter(|b| {
            let dx = (b.min.x - anchor.x).max(anchor.x - b.max.x).max(0.0);
            let dz = (b.min.z - anchor.z).max(anchor.z - b.max.z).max(0.0);
            dx * dx + dz * dz <= near_r * near_r
        })
        .copied()
        .collect();
    let mut best: Option<(f32, Post)> = None;
    let consider = |cand: Vec3, best: &mut Option<(f32, Post)>| {
        let flat = cand.with_y(anchor.y).distance(anchor);
        if flat > max_r || best.is_some_and(|(s, _)| flat >= s) {
            return;
        }
        let Some(p) = stand(cand) else { return };
        if (p.y - anchor.y).abs() > 0.6 {
            return;
        }
        let Some(cd) = cover_distance(p, &local, COVER_NEAR) else { return };
        // Lower bound (protected + watch): skip the ray tests when it cannot win.
        if best.is_some_and(|(s, _)| flat + 0.5 * cd >= s) {
            return;
        }
        let (protected, watch) = rate(p, dir, occ);
        let score = flat + if protected { 0.0 } else { UNPROTECTED_COST } + if watch { 0.0 } else { 2.5 } + 0.5 * cd;
        if best.is_none_or(|(s, _)| score < s) && (flat < 0.3 || reach(anchor, p)) {
            *best = Some((score, Post { pos: p, face_yaw, cover_dist: cd, protected, watch }));
        }
    };
    // The anchor itself (already on a cover line?).
    consider(anchor, &mut best);
    for b in &local {
        if !is_cover_solid(b, anchor.y) {
            continue;
        }
        // Skip solids whose footprint is farther than max_r + gap from the anchor.
        let dx = (b.min.x - anchor.x).max(anchor.x - b.max.x).max(0.0);
        let dz = (b.min.z - anchor.z).max(anchor.z - b.max.z).max(0.0);
        if (dx * dx + dz * dz).sqrt() > max_r + POST_GAP {
            continue;
        }
        let g = POST_GAP + 0.3;
        // Sample along each face, 0.75 m apart, `g` out from the face (max 12 per face).
        let faces = [
            (Vec3::new(b.min.x - g, 0.0, b.min.z), Vec3::Z, b.max.z - b.min.z),
            (Vec3::new(b.max.x + g, 0.0, b.min.z), Vec3::Z, b.max.z - b.min.z),
            (Vec3::new(b.min.x, 0.0, b.min.z - g), Vec3::X, b.max.x - b.min.x),
            (Vec3::new(b.min.x, 0.0, b.max.z + g), Vec3::X, b.max.x - b.min.x),
        ];
        for (start, along, len) in faces {
            let n = ((len / 0.75).ceil() as usize).clamp(1, 12);
            for i in 0..=n {
                let t = len * i as f32 / n as f32;
                let c = start + along * t;
                consider(Vec3::new(c.x, anchor.y, c.z), &mut best);
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Posts for one bot: (home post, patrol stops snapped to posts). `threat` = likely threat point
/// (the player's entry). Spawn snaps within `home_r`, patrol stops within `stop_r` (so the route
/// keeps its shape); a stop with no cover in reach keeps its authored point and faces the threat.
#[allow(clippy::too_many_arguments)]
pub fn assign_posts<O: Occluder + ?Sized>(spawn: Vec3, patrol: &[Vec3], threat: Vec3, home_r: f32, stop_r: f32, solids: &[Aabb], occ: &O, stand: &dyn Fn(Vec3) -> Option<Vec3>, reach: &dyn Fn(Vec3, Vec3) -> bool) -> (Post, Vec<Post>) {
    let fallback = |p: Vec3| {
        let dir = (threat - p).with_y(0.0).normalize_or_zero();
        Post { pos: p, face_yaw: if dir == Vec3::ZERO { 0.0 } else { yaw_toward(dir) }, cover_dist: cover_distance(p, solids, COVER_NEAR).unwrap_or(f32::INFINITY), protected: false, watch: true }
    };
    let home = find_post(spawn, threat, home_r, solids, occ, stand, reach).unwrap_or_else(|| fallback(spawn));
    let stops = patrol.iter().map(|&p| find_post(p, threat, stop_r, solids, occ, stand, reach).unwrap_or_else(|| fallback(p))).collect();
    (home, stops)
}

/// `stand` for [`find_post`] on a nav grid: the floor at (x, z) reachable from `p.y`, if a body of
/// radius 0.32 fits there, it is not within 2 m of stairs/steps/floor holes nor in a doorway (mission routes),
/// and a walkable node lies within 0.5 m on the same floor (connected).
/// Posts stay this far (m) from stairs / steps / floor holes and out of doorways (mission routes run there).
pub const KEEP_OFF_STEPS: f32 = 2.0;

/// Is there a step, stair flight or floor hole within [`KEEP_OFF_STEPS`] of `p` (feet)? Samples the floor reachable
/// from just above the feet in 8 directions at 0.7 / 1.4 / 2.0 m: a floor 0.15-2.0 m above or below = steps.
pub fn near_steps(g: &crate::nav::NavGrid, p: Vec3) -> bool {
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        let (sz, cx) = a.sin_cos();
        for r in [0.7, 1.4, KEEP_OFF_STEPS] {
            let (x, z) = (p.x + cx * r, p.z + sz * r);
            if !g.clear(x, z, p.y, 0.05) {
                break; // a wall/crate: the floor behind it does not matter
            }
            let f = g.ground_point(x, z, p.y + 0.1);
            let d = (f - p.y).abs();
            if d > 0.15 && d < 2.0 {
                return true;
            }
        }
    }
    false
}

/// Is `p` in a doorway / passage narrower than ~2.6 m (blocked 1 m to both sides on x or on z)?
pub fn in_doorway(g: &crate::nav::NavGrid, p: Vec3) -> bool {
    let b = |dx: f32, dz: f32| !g.clear(p.x + dx, p.z + dz, p.y, 0.3);
    (b(1.0, 0.0) && b(-1.0, 0.0)) || (b(0.0, 1.0) && b(0.0, -1.0))
}

pub fn grid_stand(g: &crate::nav::NavGrid, p: Vec3) -> Option<Vec3> {
    let y = g.ground_at(p.x, p.z, p.y + 0.3);
    if (y - p.y).abs() > 0.6 || !g.clear(p.x, p.z, y, 0.32) {
        return None;
    }
    let q = Vec3::new(p.x, y, p.z);
    if near_steps(g, q) || in_doorway(g, q) {
        return None;
    }
    let n = g.snap(q, 0.5)?;
    let np = g.node_pos(n);
    ((np.y - y).abs() < 0.3 && np.with_y(0.0).distance(q.with_y(0.0)) <= 0.75).then_some(q)
}

/// Posts keep at least this far (m, horizontal) from a known walking route (the mission run's waypoints).
pub const ROUTE_CLEAR: f32 = 1.2;

/// Horizontal distance from `p` to a polyline `route` (only segments with an end within 2.5 m of p's floor).
pub fn route_dist(p: Vec3, route: &[Vec3]) -> f32 {
    let mut best = f32::INFINITY;
    for w in route.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (a.y - p.y).abs() > 2.5 && (b.y - p.y).abs() > 2.5 {
            continue;
        }
        let (dx, dz) = (b.x - a.x, b.z - a.z);
        let l = dx * dx + dz * dz;
        let t = if l < 1e-6 { 0.0 } else { (((p.x - a.x) * dx + (p.z - a.z) * dz) / l).clamp(0.0, 1.0) };
        best = best.min(((p.x - a.x - t * dx).powi(2) + (p.z - a.z - t * dz).powi(2)).sqrt());
    }
    best
}

/// `goto` waypoints of a harness scenario JSON (the authored mission run route); empty on any error.
pub fn route_from_scenario(json: &str) -> Vec<Vec3> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    v["keys"].as_array().map_or(Vec::new(), |ks| {
        ks.iter()
            .filter_map(|k| {
                let g = k["goto"].as_array()?;
                let f = |i: usize| g.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
                Some(Vec3::new(f(0), f(1), f(2)))
            })
            .collect()
    })
}

/// The share (0..1) of a set of idle samples `(position, seconds)` spent within [`COVER_NEAR`] of cover.
pub fn idle_near_cover_share(samples: &[(Vec3, f32)], solids: &[Aabb]) -> f32 {
    let total: f32 = samples.iter().map(|s| s.1).sum();
    if total <= 0.0 {
        return 0.0;
    }
    samples.iter().filter(|s| near_cover(s.0, solids)).map(|s| s.1).sum::<f32>() / total
}

#[cfg(test)]
mod tests {
    #[test]
    fn fighting_from_cover_needs_a_close_solid_in_front_or_beside() {
        let desk = Aabb::new(Vec3::new(-1.5, 0.0, -0.9), Vec3::new(1.5, 0.76, -0.1));
        let target = Vec3::new(0.0, 1.3, -15.0);
        // Crouched right behind the desk, firing over it.
        assert!(fighting_from_cover(Vec3::ZERO, target, &[desk]));
        // Desk BEHIND the bot (target the other way): open ground.
        assert!(!fighting_from_cover(Vec3::ZERO, Vec3::new(0.0, 1.3, 15.0), &[desk]));
        // 3 m from the desk: open ground.
        assert!(!fighting_from_cover(Vec3::new(0.0, 0.0, 3.0), target, &[desk]));
        // Leaning out beside a pillar (pillar at the bot's side).
        let pillar = Aabb::new(Vec3::new(0.4, 0.0, -0.3), Vec3::new(1.0, 3.0, 0.3));
        assert!(fighting_from_cover(Vec3::ZERO, target, &[pillar]));
        // A 0.4 m kerb is not cover.
        let kerb = Aabb::new(Vec3::new(-1.5, 0.0, -0.9), Vec3::new(1.5, 0.4, -0.1));
        assert!(!fighting_from_cover(Vec3::ZERO, target, &[kerb]));
    }

    use super::*;
    use crate::SolidList;
    use co_core::MaterialId;

    fn open_floor(p: Vec3, solids: &[Aabb]) -> Option<Vec3> {
        let blocked = solids.iter().any(|b| p.x > b.min.x - 0.35 && p.x < b.max.x + 0.35 && p.z > b.min.z - 0.35 && p.z < b.max.z + 0.35 && b.max.y > p.y + 0.55 && b.min.y < p.y + 1.7);
        if blocked {
            None
        } else {
            Some(p.with_y(0.0))
        }
    }

    #[test]
    fn bands_pistol_close_rifle_far() {
        let p = band(ArmClass::Pistol);
        let r = band(ArmClass::Rifle);
        let s = band(ArmClass::Sniper);
        assert!(p.ideal < band(ArmClass::Smg).ideal && band(ArmClass::Smg).ideal < r.ideal && r.ideal < s.ideal);
        assert!(p.max <= 25.0 && r.max >= 60.0);
        assert!(!p.in_range(30.0) && r.in_range(30.0));
        assert!(p.penalty(9.0) < p.penalty(20.0) && r.penalty(22.0) < r.penalty(9.0));
    }

    #[test]
    fn pistol_levels_cap_every_band() {
        use ArmClass::*;
        assert!(is_pistol_level(&[Pistol, Pistol, Smg, Shotgun]));
        assert!(!is_pistol_level(&[Pistol, Smg, Rifle]));
        let r = band_on_level(Rifle, true);
        assert!(r.ideal <= 12.0 && r.max <= 30.0, "{r:?}");
        assert_eq!(band_on_level(Rifle, false), band(Rifle));
        assert_eq!(band_on_level(Pistol, true), band(Pistol));
    }

    #[test]
    fn post_snaps_behind_low_wall_facing_the_threat() {
        // Waist-high wall (1.1 m) 3 m north of the bot, threat far to the north (-z).
        let wall = Aabb::from_center_half(Vec3::new(0.0, 0.55, -3.0), Vec3::new(4.0, 0.55, 0.2));
        let solids = vec![wall];
        let occ = SolidList(vec![(wall, MaterialId::Concrete)]);
        let anchor = Vec3::new(0.5, 0.0, 0.0);
        let threat = Vec3::new(0.0, 0.0, -40.0);
        let post = find_post(anchor, threat, 5.0, &solids, &occ, &|p| open_floor(p, &solids), &|_, _| true).expect("post");
        assert!(post.protected && post.watch, "{post:?}");
        assert!(post.pos.z > -3.0 && post.pos.z < -1.9, "on the bot's side of the wall, close to it: {post:?}");
        assert!(near_cover(post.pos, &solids));
        // Faces the threat (yaw 0 = -z).
        assert!(post.face_yaw.abs() < 0.2, "{}", post.face_yaw);
        // Crouched chest hidden from a threat eye 20 m away, standing eye sees it.
        let teye = Vec3::new(post.pos.x, 1.6, -23.0);
        assert_eq!(visual_transmission(&occ, teye, post.pos + Vec3::Y * 0.9), 0.0);
        assert!(visual_transmission(&occ, teye, post.pos + Vec3::Y * 1.55) > 0.9);
    }

    #[test]
    fn far_side_is_not_chosen_and_out_of_reach_gives_none() {
        let wall = Aabb::from_center_half(Vec3::new(0.0, 0.55, -3.0), Vec3::new(4.0, 0.55, 0.2));
        let solids = vec![wall];
        let occ = SolidList(vec![(wall, MaterialId::Concrete)]);
        // Anchor north of the wall, threat south: post on the north face (between wall and anchor).
        let post = find_post(Vec3::new(0.0, 0.0, -6.0), Vec3::new(0.0, 0.0, 40.0), 5.0, &solids, &occ, &|p| open_floor(p, &solids), &|_, _| true).expect("post");
        assert!(post.pos.z < -3.0 && post.protected, "{post:?}");
        // Wall 20 m away: nothing within 4 m.
        assert!(find_post(Vec3::new(0.0, 0.0, 20.0), Vec3::new(0.0, 0.0, -40.0), 4.0, &solids, &occ, &|p| open_floor(p, &solids), &|_, _| true).is_none());
        // Low curb (0.4 m) is not cover; a balcony slab (min y 3 m) is not cover.
        assert!(!is_cover_solid(&Aabb::from_center_half(Vec3::new(0.0, 0.2, 0.0), Vec3::new(2.0, 0.2, 0.2)), 0.0));
        assert!(!is_cover_solid(&Aabb::from_center_half(Vec3::new(0.0, 3.2, 0.0), Vec3::new(2.0, 0.2, 2.0)), 0.0));
    }

    #[test]
    fn idle_share_counts_seconds() {
        let wall = Aabb::from_center_half(Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
        let s = idle_near_cover_share(&[(Vec3::new(2.0, 0.0, 0.0), 3.0), (Vec3::new(10.0, 0.0, 0.0), 1.0)], &[wall]);
        assert!((s - 0.75).abs() < 1e-5);
    }

    #[test]
    fn assign_posts_keeps_stops_without_cover() {
        let wall = Aabb::from_center_half(Vec3::new(0.0, 0.55, -3.0), Vec3::new(4.0, 0.55, 0.2));
        let solids = vec![wall];
        let occ = SolidList(vec![(wall, MaterialId::Concrete)]);
        let far = Vec3::new(30.0, 0.0, 0.0);
        let (home, stops) = assign_posts(Vec3::new(0.0, 0.0, 0.0), &[Vec3::new(1.0, 0.0, -1.0), far], Vec3::new(0.0, 0.0, -40.0), 5.0, 3.0, &solids, &occ, &|p| open_floor(p, &solids), &|_, _| true);
        assert!(near_cover(home.pos, &solids));
        assert!(near_cover(stops[0].pos, &solids));
        assert_eq!(stops[1].pos, far);
    }
}
