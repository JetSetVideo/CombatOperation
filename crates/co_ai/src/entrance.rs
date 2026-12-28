//! Scripted enemy entrances (wave 5 D5, lane TACTICS4). Pure, deterministic timelines shared by the client's
//! `plugins/bots.rs` (moves the entering bots) and `plugins/entrances.rs` (cues, set pieces: rope, door, van,
//! lift doors, canopies). Both sides evaluate the SAME function of (kind, anchor, slot, t), so the bot on the rope
//! and the rope prop never drift apart.
//!
//! Conventions: `yaw` is the direction the squad moves OUT of the entrance (forward = `senses::yaw_forward`,
//! i.e. (-sin, 0, -cos)); `anchor` is the entrance point (`EntranceDef::pos`): roof edge top (rappel), door
//! centre at floor level (door breach), van rear bumper at ground level (van), lift door centre at floor level
//! (lift), landing-zone centre at ground level (parachute). `ground` is the floor height the squad ends on.
use crate::senses::yaw_forward;
use co_core::Vec3;

/// How a squad enters (mirror of `co_world::EntranceKind`; co_ai does not depend on co_world).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Rappel,
    DoorBreach,
    Van,
    Lift,
    Parachute,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Rappel, Kind::DoorBreach, Kind::Van, Kind::Lift, Kind::Parachute];
    pub fn name(self) -> &'static str {
        match self {
            Kind::Rappel => "rappel",
            Kind::DoorBreach => "door breach",
            Kind::Van => "van",
            Kind::Lift => "lift",
            Kind::Parachute => "parachute",
        }
    }
    /// Comic caption for the panel cut-in (FX6 reads `EntranceTrigger.kind`; this is the suggested text).
    pub fn caption(self) -> &'static str {
        match self {
            Kind::Rappel => "FROM THE ROOF!",
            Kind::DoorBreach => "BLAM! DOOR KICKED IN!",
            Kind::Van => "SCREEECH! THE VAN!",
            Kind::Lift => "DING! THE LIFT!",
            Kind::Parachute => "PARATROOPERS!",
        }
    }
}

/// Entering bots get actor ids `ID_BASE + entrance_index * MAX_SQUAD + slot` (disjoint from the level's
/// `100 + spawn index` bots and GOLIATH's 250).
pub const ID_BASE: u32 = 300;
pub const MAX_SQUAD: usize = 4;

pub fn bot_id(entrance_index: usize, slot: usize) -> u32 {
    ID_BASE + (entrance_index * MAX_SQUAD + slot.min(MAX_SQUAD - 1)) as u32
}

/// (entrance index, slot) of an entering bot's actor id.
pub fn decode_id(id: u32) -> Option<(usize, usize)> {
    let k = id.checked_sub(ID_BASE)? as usize;
    (k < 64 * MAX_SQUAD).then_some((k / MAX_SQUAD, k % MAX_SQUAD))
}

/// Height a parachute squad starts above its landing zone, m.
pub const CHUTE_H: f32 = 24.0;
/// Canopy sink rate, m/s.
pub const CHUTE_SINK: f32 = 5.5;
/// Rappel slide speed, m/s.
pub const RAPPEL_SPEED: f32 = 4.0;

/// Seconds between the cue and this slot starting to move.
pub fn slot_delay(kind: Kind, slot: usize) -> f32 {
    let s = slot as f32;
    match kind {
        Kind::Rappel => 0.4 + 0.7 * s,
        Kind::DoorBreach => 0.9 + 0.45 * s,
        Kind::Van => 1.6 + 0.5 * s,
        Kind::Lift => 1.4 + 0.35 * s,
        Kind::Parachute => 0.6 * s,
    }
}

/// Door / van doors / lift doors opening 0..1 at time t after the cue (0 for kinds without doors).
pub fn doors_open(kind: Kind, t: f32) -> f32 {
    let ramp = |a: f32, d: f32| ((t - a) / d).clamp(0.0, 1.0);
    match kind {
        // The kick lands at 0.6 s: the leaf slams open in 0.15 s.
        Kind::DoorBreach => ramp(0.6, 0.15),
        // Van brakes (0..1 s), rear doors swing at 1.1 s.
        Kind::Van => ramp(1.1, 0.4),
        // "Ding" at 0.9 s, doors slide 0.5 s.
        Kind::Lift => ramp(0.9, 0.5),
        Kind::Rappel | Kind::Parachute => 0.0,
    }
}

/// Lateral offset of a slot in a fan (-1.5 .. 1.5 m).
fn fan(slot: usize) -> f32 {
    [0.0, 1.1, -1.1, 2.3][slot % MAX_SQUAD]
}

/// Where one entering bot is at time `t` after the cue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub pos: Vec3,
    /// Body yaw (facing).
    pub yaw: f32,
    /// Off the ground (rope, canopy, jumping out of the van): MOTION shows the airborne pose.
    pub airborne: bool,
    /// Horizontal speed this step implies, m/s (animation gait).
    pub speed: f32,
    /// Not visible yet (behind the closed lift doors / still in the van / door).
    pub hidden: bool,
    /// On the rope (rappel) or under the canopy (parachute): the set piece draws the rope / canopy.
    pub hanging: bool,
    /// Entrance finished: the bot joins normal tactics from `pos`.
    pub done: bool,
}

/// Duration of one slot's whole entrance (from the cue), s.
pub fn slot_duration(kind: Kind, slot: usize, drop_h: f32) -> f32 {
    slot_delay(kind, slot) + body_duration(kind, drop_h)
}

fn body_duration(kind: Kind, drop_h: f32) -> f32 {
    match kind {
        Kind::Rappel => 0.5 + drop_h.max(0.5) / RAPPEL_SPEED + 0.9,
        Kind::DoorBreach => 1.6,
        Kind::Van => 0.35 + 1.4,
        Kind::Lift => 1.6,
        Kind::Parachute => CHUTE_H / CHUTE_SINK + 0.8,
    }
}

/// The timeline. `anchor`/`yaw`/`ground` as in the module doc; `t` = seconds since the cue.
pub fn step(kind: Kind, anchor: Vec3, yaw: f32, ground: f32, slot: usize, t: f32) -> Step {
    let f = yaw_forward(yaw);
    let r = Vec3::new(-f.z, 0.0, f.x);
    let lat = fan(slot);
    let drop_h = (anchor.y - ground).max(0.0);
    let local = t - slot_delay(kind, slot);
    let total = body_duration(kind, drop_h);
    let done = local >= total;
    let lt = local.clamp(0.0, total);
    let mut s = Step { pos: anchor, yaw, airborne: false, speed: 0.0, hidden: local < 0.0, hanging: false, done };
    match kind {
        Kind::Rappel => {
            // Step to the roof edge (0.5 s), slide down the rope 0.5 m off the wall, land, walk 2 m out.
            let edge = anchor + r * lat;
            let slide = drop_h.max(0.5) / RAPPEL_SPEED;
            if lt < 0.5 {
                // Over the parapet: from 0.6 m behind the edge to the rope point 0.5 m out.
                s.pos = edge + f * (-0.6 + 1.1 * lt / 0.5);
                s.speed = 2.2;
            } else if lt < 0.5 + slide {
                let k = (lt - 0.5) / slide;
                s.pos = edge + f * 0.5 + Vec3::Y * (-drop_h * k);
                s.airborne = true;
                s.hanging = true;
                s.speed = 0.0;
            } else {
                let k = ((lt - 0.5 - slide) / 0.9).min(1.0);
                s.pos = Vec3::new(edge.x, ground, edge.z) + f * (0.5 + 2.0 * k);
                s.speed = if done { 0.0 } else { 2.2 };
            }
            // Facing the wall on the rope (classic rappel), turned out once down.
            s.yaw = if lt < 0.5 + slide { yaw + std::f32::consts::PI } else { yaw };
            if lt < 0.5 {
                s.yaw = yaw;
            }
        }
        Kind::DoorBreach => {
            // Stacked 1.5 m behind the door, rush through once it is open, fan out 3.5 m beyond it.
            let start = anchor - f * (1.4 + 0.9 * slot as f32);
            let end = anchor + f * 3.5 + r * lat;
            let k = (lt / total).min(1.0);
            let k = k * k * (3.0 - 2.0 * k);
            s.pos = start.lerp(end, k);
            s.pos.y = ground;
            s.speed = if done { 0.0 } else { start.distance(end) / total };
            s.hidden = local < 0.0 || doors_open(kind, t) < 0.5;
        }
        Kind::Van => {
            // Crouched in the cargo bay (0.6 m up, 1.8 m in), hop out (0.35 s airborne), jog 3 m out in a fan.
            let bay = anchor - f * (1.2 + 0.5 * slot as f32) + Vec3::Y * 0.6;
            let out = Vec3::new(anchor.x, ground, anchor.z) + f * 0.6;
            let end = out + f * 3.0 + r * lat * 1.3;
            if lt < 0.35 {
                let k = lt / 0.35;
                s.pos = bay.lerp(out, k) + Vec3::Y * (0.4 * (std::f32::consts::PI * k).sin());
                s.airborne = true;
                s.speed = bay.distance(out) / 0.35;
            } else {
                let k = ((lt - 0.35) / 1.4).min(1.0);
                s.pos = out.lerp(end, k);
                s.speed = if done { 0.0 } else { out.distance(end) / 1.4 };
            }
            s.hidden = local < 0.0 || doors_open(kind, t) < 0.6;
            if s.hidden {
                s.pos = bay;
            }
        }
        Kind::Lift => {
            // Waiting 1 m inside the cabin, walk out 3 m once the doors part.
            let start = anchor - f * 1.0 + r * (lat * 0.4);
            let end = anchor + f * 3.0 + r * lat;
            let k = (lt / total).min(1.0);
            s.pos = start.lerp(end, k);
            s.pos.y = ground;
            s.speed = if done { 0.0 } else { start.distance(end) / total };
            s.hidden = local < 0.0 || doors_open(kind, t) < 0.4;
        }
        Kind::Parachute => {
            // Drop in a loose diamond, drifting 6 m along `yaw` under the canopy, flare + land, roll 0.8 s.
            let land = Vec3::new(anchor.x, ground, anchor.z) + r * lat * 2.5 + f * (slot as f32 * 1.6 - 1.5);
            let fall = CHUTE_H / CHUTE_SINK;
            if lt < fall {
                let k = lt / fall;
                s.pos = land - f * (6.0 * (1.0 - k)) + Vec3::Y * (CHUTE_H * (1.0 - k));
                s.airborne = true;
                s.hanging = true;
                s.speed = 6.0 / fall;
            } else {
                s.pos = land;
                s.speed = 0.0;
            }
            // Visible from the start of its drop (a speck high up, growing); hidden only before its delay.
        }
    }
    s
}

fn seg_blocked(solids: &[co_core::Aabb], a: Vec3, b: Vec3, pad: f32) -> bool {
    let lo = a.min(b) - Vec3::splat(pad);
    let hi = a.max(b) + Vec3::splat(pad);
    solids.iter().any(|s| s.min.x < hi.x && s.max.x > lo.x && s.min.y < hi.y && s.max.y > lo.y && s.min.z < hi.z && s.max.z > lo.z)
}

/// Check an entrance against the level: returns the floor height the squad ends on, or why it cannot work.
/// Shared by `tests/entrances.rs` (authored data) and `plugins/entrances.rs` (runtime: a SETS5 rebuild that moves
/// a wall disables the entrance with a warning instead of spawning bots inside it).
pub fn validate(kind: Kind, anchor: Vec3, yaw: f32, squad_n: usize, solids: &[co_core::Aabb], grid: &crate::nav::NavGrid) -> Result<f32, &'static str> {
    let f = yaw_forward(yaw);
    let r = Vec3::new(-f.z, 0.0, f.x);
    // Floor the squad ends on: under the first slot's end point.
    let probe = match kind {
        Kind::Rappel => anchor + f * 2.5,
        Kind::Parachute => anchor,
        _ => anchor + f * 3.0,
    };
    let top = if kind == Kind::Rappel { anchor.y - 0.5 } else { anchor.y + 0.6 };
    let ground = grid.ground_at(probe.x, probe.z, top);
    if !ground.is_finite() || ground < -50.0 {
        return Err("no floor out front");
    }
    if kind == Kind::Rappel && !(2.0..=16.0).contains(&(anchor.y - ground)) {
        return Err("rappel drop must be 2-16 m");
    }
    if kind != Kind::Rappel && kind != Kind::Parachute && (ground - anchor.y).abs() > 0.6 {
        return Err("anchor not at floor level");
    }
    for slot in 0..squad_n.clamp(1, MAX_SQUAD) {
        let end = step(kind, anchor, yaw, ground, slot, 120.0).pos;
        let gy = grid.ground_at(end.x, end.z, end.y + 0.6);
        if (gy - ground).abs() > 0.6 || !grid.clear(end.x, end.z, gy, 0.3) || grid.snap(Vec3::new(end.x, gy, end.z), 0.6).is_none() {
            return Err("a squad end point is not walkable");
        }
        match kind {
            Kind::Rappel => {
                // Rope line clear from the roof edge to the ground.
                let rope = anchor + r * fan(slot) + f * 0.5;
                if seg_blocked(solids, rope.with_y(ground + 0.4), rope.with_y(anchor.y - 0.4), 0.2) {
                    return Err("rope line blocked");
                }
            }
            Kind::Parachute => {
                let land = step(kind, anchor, yaw, ground, slot, 120.0).pos;
                let high = step(kind, anchor, yaw, ground, slot, slot_delay(kind, slot) + 0.01).pos;
                if seg_blocked(solids, land + Vec3::Y * 0.4, high, 0.4) {
                    return Err("drop column blocked");
                }
            }
            Kind::DoorBreach | Kind::Lift => {
                // The path out of the door / lift is clear from the threshold on.
                let a = (anchor + f * 0.4).with_y(ground + 0.5);
                let b = end.with_y(ground + 0.5);
                if seg_blocked(solids, a, b, 0.15) {
                    return Err("exit path blocked");
                }
            }
            Kind::Van => {}
        }
    }
    match kind {
        Kind::Van => {
            // The van (4.6 x 2.2 x 2.3 m) parks behind the anchor on free, flat ground.
            let c = anchor - f * 2.6;
            for (dx, dz) in [(0.0, 0.0), (1.0, 2.0), (-1.0, 2.0), (1.0, -2.0), (-1.0, -2.0)] {
                let p = c + r * dx + f * dz;
                if (grid.ground_at(p.x, p.z, ground + 0.6) - ground).abs() > 0.4 {
                    return Err("van ground not flat");
                }
            }
            let half = Vec3::new(1.15, 0.0, 2.3);
            let (ex, ez) = (half.x * r.x.abs() + half.z * f.x.abs(), half.x * r.z.abs() + half.z * f.z.abs());
            let lo = Vec3::new(c.x - ex, ground + 0.15, c.z - ez);
            let hi = Vec3::new(c.x + ex, ground + 2.3, c.z + ez);
            if seg_blocked(solids, lo, hi, 0.0) {
                return Err("van parking box blocked");
            }
        }
        Kind::Lift => {
            // A wall behind the lift doors.
            let w = (anchor - f * 0.35).with_y(ground + 1.2);
            if !solids.iter().any(|s| s.contains(w) && s.max.y >= ground + 2.4) {
                return Err("no wall behind the lift doors");
            }
        }
        _ => {}
    }
    Ok(ground)
}

/// Up to `MAX_SQUAD` roles for an entrance (default: two guards).
pub fn squad(roles: &[String]) -> Vec<String> {
    if roles.is_empty() {
        vec!["guard".into(), "guard".into()]
    } else {
        roles.iter().take(MAX_SQUAD).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_and_stay_clear_of_level_bots() {
        for e in 0..8 {
            for s in 0..MAX_SQUAD {
                let id = bot_id(e, s);
                assert!(id >= ID_BASE && id != 250);
                assert_eq!(decode_id(id), Some((e, s)));
            }
        }
        assert_eq!(decode_id(120), None);
    }

    #[test]
    fn every_kind_starts_at_its_set_piece_and_ends_on_the_ground_out_front() {
        let anchor = Vec3::new(10.0, 6.0, -4.0);
        for kind in Kind::ALL {
            let a = if matches!(kind, Kind::Rappel) { anchor } else { anchor.with_y(0.0) };
            for slot in 0..MAX_SQUAD {
                let total = slot_duration(kind, slot, 6.0);
                let s0 = step(kind, a, 0.0, 0.0, slot, 0.0);
                let s1 = step(kind, a, 0.0, 0.0, slot, total + 0.01);
                assert!(!s0.done && s1.done, "{kind:?} {slot}");
                assert!(s1.pos.y.abs() < 1e-3, "{kind:?} ends on the ground: {:?}", s1.pos);
                assert!(!s1.airborne && !s1.hidden && !s1.hanging);
                // Ended in front of the entrance (yaw 0 = forward -Z).
                assert!(kind == Kind::Parachute || s1.pos.z < a.z + 0.01, "{kind:?} slot {slot} ends behind its entrance: {:?}", s1.pos);
                // Continuous: no step longer than 0.6 m in 1/30 s (except the start of a hidden phase).
                let mut prev = s0.pos;
                let mut t = 0.0;
                while t < total {
                    t += 1.0 / 30.0;
                    let s = step(kind, a, 0.0, 0.0, slot, t);
                    assert!(s.pos.distance(prev) < 0.6, "{kind:?} slot {slot} jumps at t {t}: {prev:?} -> {:?}", s.pos);
                    prev = s.pos;
                }
            }
        }
    }

    #[test]
    fn rappel_hangs_on_the_rope_and_parachute_starts_high() {
        let a = Vec3::new(0.0, 7.0, 0.0);
        let mid = step(Kind::Rappel, a, 0.0, 0.0, 0, slot_delay(Kind::Rappel, 0) + 0.5 + 0.8);
        assert!(mid.hanging && mid.airborne && mid.pos.y > 0.5 && mid.pos.y < 7.0);
        let p = step(Kind::Parachute, Vec3::ZERO, 0.0, 0.0, 0, 0.1);
        assert!(p.pos.y > CHUTE_H * 0.9 && p.hanging);
        // Squad bots stay at least 1 m apart when they finish.
        for kind in Kind::ALL {
            let ends: Vec<Vec3> = (0..MAX_SQUAD).map(|s| step(kind, a.with_y(0.0), 0.0, 0.0, s, 30.0).pos).collect();
            for i in 0..ends.len() {
                for j in i + 1..ends.len() {
                    assert!(ends[i].distance(ends[j]) > 0.9, "{kind:?} {i}/{j}");
                }
            }
        }
    }

    #[test]
    fn doors_open_before_anyone_walks_through() {
        for kind in [Kind::DoorBreach, Kind::Van, Kind::Lift] {
            for slot in 0..MAX_SQUAD {
                let t = slot_delay(kind, slot) + 0.05;
                let s = step(kind, Vec3::ZERO, 0.0, 0.0, slot, t);
                assert!(doors_open(kind, t) > 0.3 || s.hidden, "{kind:?} slot {slot} walks through a closed door");
            }
            assert_eq!(doors_open(kind, 0.0), 0.0);
            assert_eq!(doors_open(kind, 5.0), 1.0);
        }
    }
}
