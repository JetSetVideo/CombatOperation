//! Behaviour: which activity a bot performs, where it hides, how it aims.
use crate::mind::Alert;
use crate::tactics::EngageBand;
use crate::{visual_transmission, Occluder};
use co_core::{Aabb, Caliber, Rng, Vec3};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Activity {
    #[default]
    Patrol,
    /// Stop and stare toward the stimulus.
    Stare,
    /// Walk to the last known position.
    Investigate,
    /// Visit search points around the last known position.
    Search,
    /// Run to the alarm interactive.
    RaiseAlarm,
    /// Move to the chosen cover point.
    TakeCover,
    /// At cover: alternate hidden / exposed, fire when exposed and seeing.
    Peek,
    /// Suppressed: stay crouched behind cover, do not peek.
    Hide,
    /// Low health: run away from the threat.
    Flee,
    /// No cover: stand and shoot.
    Engage,
}

impl Activity {
    pub fn name(self) -> &'static str {
        match self {
            Activity::Patrol => "patrol",
            Activity::Stare => "stare",
            Activity::Investigate => "investigate",
            Activity::Search => "search",
            Activity::RaiseAlarm => "alarm",
            Activity::TakeCover => "cover",
            Activity::Peek => "peek",
            Activity::Hide => "hide",
            Activity::Flee => "flee",
            Activity::Engage => "engage",
        }
    }
}

/// Inputs of the decision.
#[derive(Clone, Copy, Debug, Default)]
pub struct BrainIn {
    pub state: Alert,
    pub state_time: f32,
    pub seeing: bool,
    /// hp / max.
    pub health_frac: f32,
    /// 0..1 suppression (incoming fire).
    pub suppression: f32,
    pub has_cover: bool,
    pub at_cover: bool,
    /// An alarm exists that nobody raised yet.
    pub alarm_available: bool,
    pub reached_last_known: bool,
}

pub const FLEE_HEALTH: f32 = 0.25;
pub const HIDE_SUPPRESSION: f32 = 0.6;
pub const STARE_TIME: f32 = 1.5;

/// Priority list: flee > hide > per-state default.
pub fn choose(b: &BrainIn) -> Activity {
    if b.state >= Alert::Alerted && b.health_frac < FLEE_HEALTH {
        return Activity::Flee;
    }
    if b.state >= Alert::Alerted && b.suppression > HIDE_SUPPRESSION {
        return if b.has_cover && !b.at_cover { Activity::TakeCover } else { Activity::Hide };
    }
    match b.state {
        Alert::Unaware => Activity::Patrol,
        Alert::Suspicious => {
            if b.state_time < STARE_TIME {
                Activity::Stare
            } else {
                Activity::Investigate
            }
        }
        Alert::Searching => {
            if b.reached_last_known {
                Activity::Search
            } else {
                Activity::Investigate
            }
        }
        Alert::Alerted => {
            if b.alarm_available {
                Activity::RaiseAlarm
            } else if b.has_cover && !b.at_cover {
                Activity::TakeCover
            } else if b.at_cover {
                Activity::Peek
            } else {
                Activity::Search
            }
        }
        Alert::Combat => {
            if !b.has_cover {
                Activity::Engage
            } else if b.at_cover {
                Activity::Peek
            } else {
                Activity::TakeCover
            }
        }
    }
}

/// Peek rhythm: hidden for 1.4 s, exposed for 1.8 s, phase-shifted per bot.
pub fn peek_exposed(t: f32, phase: f32) -> bool {
    ((t + phase) % 3.2) >= 1.4
}

/// A cover spot and the place to step to when peeking.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cover {
    pub pos: Vec3,
    /// Where to stand (upright) to see the threat; == pos when the cover is low.
    pub peek: Vec3,
    pub score: f32,
}

fn blocked_at(solids: &[Aabb], p: Vec3, r: f32) -> bool {
    solids.iter().any(|b| {
        p.x > b.min.x - r && p.x < b.max.x + r && p.z > b.min.z - r && p.z < b.max.z + r && p.y + 1.6 > b.min.y && p.y + 0.3 < b.max.y
    })
}

/// Sample cover points from the solids, relative to the threat. A point is
/// cover when a crouched chest (0.9 m) there is hidden from the threat's eye;
/// best = short run from the bot, 8..20 m from the threat, never closer than 5 m.
pub fn find_cover<O: Occluder + ?Sized>(bot: Vec3, threat_eye: Vec3, solids: &[Aabb], occ: &O) -> Option<Cover> {
    find_cover_band(bot, threat_eye, solids, occ, &EngageBand { min: 5.0, ideal: 14.0, max: f32::INFINITY })
}

/// [`find_cover`] for a weapon's engagement band: the distance to the threat is scored against
/// `band` (pistol cover ~9 m from the threat, rifle cover ~22 m; never closer than `band.min`,
/// penalised beyond `band.max`).
pub fn find_cover_band<O: Occluder + ?Sized>(bot: Vec3, threat_eye: Vec3, solids: &[Aabb], occ: &O, band: &EngageBand) -> Option<Cover> {
    let mut best: Option<Cover> = None;
    let threat_flat = Vec3::new(threat_eye.x, bot.y, threat_eye.z);
    // Already on a cover line (a post): when the crouched chest is hidden right here, fight from here
    // (bonus 3 = a 2 m run) instead of running to another cover.
    let to_bot = (bot - threat_flat).with_y(0.0).normalize_or_zero();
    if to_bot != Vec3::ZERO && !blocked_at(solids, bot, 0.3) && visual_transmission(occ, threat_eye, bot + Vec3::Y * 0.9) <= 0.2 {
        let perp = Vec3::new(-to_bot.z, 0.0, to_bot.x);
        let score = band.penalty(bot.distance(threat_flat)) - 3.0;
        let peek = find_peek(bot, perp, threat_eye, solids, occ).unwrap_or(bot);
        best = Some(Cover { pos: bot, peek, score });
    }
    for b in solids {
        let h = b.half();
        let c = b.center();
        if b.max.y - bot.y < 0.85 || b.min.y > bot.y + 0.3 {
            continue;
        }
        let cflat = Vec3::new(c.x, bot.y, c.z);
        if cflat.distance(bot) > 22.0 {
            continue;
        }
        let away = (cflat - threat_flat).normalize_or_zero();
        if away == Vec3::ZERO {
            continue;
        }
        let perp = Vec3::new(-away.z, 0.0, away.x);
        let ext = away.x.abs() * h.x + away.z.abs() * h.z;
        let pext = (perp.x.abs() * h.x + perp.z.abs() * h.z).min(6.0);
        for lat in [0.0, -0.5, 0.5, -0.9, 0.9] {
            let cand = cflat + away * (ext + 0.55) + perp * (lat * pext);
            if blocked_at(solids, cand, 0.3) {
                continue;
            }
            if visual_transmission(occ, threat_eye, cand + Vec3::Y * 0.9) > 0.2 {
                continue;
            }
            let dt = cand.distance(threat_flat);
            let score = 1.5 * cand.distance(bot) + band.penalty(dt);
            if best.is_none_or(|x| score < x.score) {
                let peek = find_peek(cand, perp, threat_eye, solids, occ).unwrap_or(cand);
                best = Some(Cover { pos: cand, peek, score });
            }
        }
    }
    best
}

/// From a cover spot, the nearest place (upright in place, or a side-step up
/// to 4 m along the cover) from which a standing eye sees the threat.
pub fn find_peek<O: Occluder + ?Sized>(cover: Vec3, perp: Vec3, threat_eye: Vec3, solids: &[Aabb], occ: &O) -> Option<Vec3> {
    let tgt = threat_eye - Vec3::Y * 0.3;
    if visual_transmission(occ, cover + Vec3::Y * 1.55, tgt) > 0.5 {
        return Some(cover);
    }
    for k in 1..=8 {
        for s in [1.0, -1.0] {
            let p = cover + perp * (s * 0.5 * k as f32);
            if !blocked_at(solids, p, 0.3) && visual_transmission(occ, p + Vec3::Y * 1.55, tgt) > 0.5 {
                return Some(p);
            }
        }
    }
    None
}

/// Deterministic search pattern around a point: `n` spots on 3..7 m rings.
pub fn search_points(center: Vec3, seed: u64, n: usize) -> Vec<Vec3> {
    let mut rng = Rng::new(seed);
    (0..n)
        .map(|i| {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU + rng.range(-0.4, 0.4);
            let r = rng.range(3.0, 7.0);
            center + Vec3::new(a.cos() * r, 0.0, a.sin() * r)
        })
        .collect()
}

/// Same as [`search_points`] into a re-used buffer (no allocation once warm).
pub fn fill_search_points(center: Vec3, seed: u64, n: usize, out: &mut Vec<Vec3>) {
    let mut rng = Rng::new(seed);
    out.clear();
    for i in 0..n {
        let a = (i as f32 / n as f32) * std::f32::consts::TAU + rng.range(-0.4, 0.4);
        let r = rng.range(3.0, 7.0);
        out.push(center + Vec3::new(a.cos() * r, 0.0, a.sin() * r));
    }
}

/// Minimum reaction time before a bot may fire at a target it just acquired.
pub const MIN_REACTION: f32 = 0.35;

/// Per-bot reaction time, 0.35..0.65 s (deterministic per seed).
pub fn reaction_time(seed: u64) -> f32 {
    MIN_REACTION + 0.3 * Rng::new(seed).f32()
}

/// Bot aim cone half-angle (deg): grows with distance, target speed and the
/// bot's own stress; the first shots after acquisition are wild and settle.
pub fn bot_spread_deg(distance: f32, target_speed: f32, stress: f32, seen_time: f32) -> f32 {
    0.8 + 0.06 * distance + 0.9 * target_speed + 6.0 * stress.clamp(0.0, 1.0) + 4.0 * (-1.5 * seen_time).exp()
}

/// Shot direction: the line to `target` deviated inside a cone of `spread_deg`.
pub fn aim_dir(muzzle: Vec3, target: Vec3, spread_deg: f32, rng: &mut Rng) -> Vec3 {
    let to = (target - muzzle).normalize_or_zero();
    let right = to.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(to).normalize_or_zero();
    // Gaussian with sd = 0.75 x the cone half-angle (most shots inside the cone, some flyers).
    let s = spread_deg.to_radians() * 0.75;
    (to + right * (rng.gauss() * s) + up * (rng.gauss() * s)).normalize_or_zero()
}

/// A bot's firearm (game-tuned, period-appropriate calibers).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BotWeapon {
    pub caliber: Caliber,
    pub rpm: f32,
    /// Rounds per burst before a pause.
    pub burst: u8,
    pub burst_pause: f32,
    pub mag: u32,
    pub reload: f32,
}

pub fn bot_weapon(i: usize) -> BotWeapon {
    match i % 3 {
        0 => BotWeapon { caliber: Caliber::Soviet762x39, rpm: 600.0, burst: 3, burst_pause: 0.7, mag: 30, reload: 2.6 },
        1 => BotWeapon { caliber: Caliber::Para9, rpm: 650.0, burst: 4, burst_pause: 0.6, mag: 32, reload: 2.2 },
        _ => BotWeapon { caliber: Caliber::Nato556, rpm: 700.0, burst: 3, burst_pause: 0.8, mag: 30, reload: 2.5 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SolidList;
    use co_core::MaterialId;

    #[test]
    fn priorities() {
        let base = BrainIn { health_frac: 1.0, ..Default::default() };
        assert_eq!(choose(&base), Activity::Patrol);
        assert_eq!(choose(&BrainIn { state: Alert::Suspicious, ..base }), Activity::Stare);
        assert_eq!(choose(&BrainIn { state: Alert::Suspicious, state_time: 2.0, ..base }), Activity::Investigate);
        assert_eq!(choose(&BrainIn { state: Alert::Searching, reached_last_known: true, ..base }), Activity::Search);
        assert_eq!(choose(&BrainIn { state: Alert::Alerted, alarm_available: true, ..base }), Activity::RaiseAlarm);
        assert_eq!(choose(&BrainIn { state: Alert::Combat, has_cover: true, ..base }), Activity::TakeCover);
        assert_eq!(choose(&BrainIn { state: Alert::Combat, has_cover: true, at_cover: true, ..base }), Activity::Peek);
        assert_eq!(choose(&BrainIn { state: Alert::Combat, ..base }), Activity::Engage);
        assert_eq!(choose(&BrainIn { state: Alert::Combat, has_cover: true, at_cover: true, suppression: 0.8, ..base }), Activity::Hide);
        assert_eq!(choose(&BrainIn { state: Alert::Combat, health_frac: 0.2, suppression: 0.9, ..base }), Activity::Flee);
        // Low health while unaware does not flee.
        assert_eq!(choose(&BrainIn { health_frac: 0.1, ..base }), Activity::Patrol);
    }

    #[test]
    fn cover_point_is_hidden_behind_the_wall() {
        let wall = Aabb::from_center_half(Vec3::new(0.0, 1.1, 0.0), Vec3::new(5.0, 1.1, 0.15));
        let solids = vec![wall];
        let occ = SolidList(vec![(wall, MaterialId::Concrete)]);
        let threat = Vec3::new(1.0, 1.6, 15.0);
        let bot = Vec3::new(3.0, 0.0, -4.0);
        let c = find_cover(bot, threat, &solids, &occ).expect("cover");
        assert!(c.pos.z < -0.15, "on the far side: {:?}", c.pos);
        assert_eq!(visual_transmission(&occ, threat, c.pos + Vec3::Y * 0.9), 0.0);
        // The 2.2 m wall cannot be peeked over: the peek spot is a side step past the edge.
        assert!(c.peek.x.abs() > 4.9, "peek beside the wall: {:?}", c.peek);
        assert!(visual_transmission(&occ, c.peek + Vec3::Y * 1.55, threat - Vec3::Y * 0.3) > 0.5);
        // Low sandbags: peek in place by standing up.
        let bags = Aabb::from_center_half(Vec3::new(0.0, 0.5, 0.0), Vec3::new(3.0, 0.5, 0.3));
        let occ2 = SolidList(vec![(bags, MaterialId::Sand)]);
        let c2 = find_cover(bot, threat, &[bags], &occ2).expect("bag cover");
        assert_eq!(c2.pos, c2.peek);
        // No solids, no cover.
        assert!(find_cover(bot, threat, &[], &SolidList::default()).is_none());
    }

    #[test]
    fn a_bot_already_hidden_fights_from_its_post() {
        // Bot crouched right behind a waist-high wall (its post): it stays instead of running to another face.
        let wall = Aabb::from_center_half(Vec3::new(0.0, 0.55, -3.0), Vec3::new(4.0, 0.55, 0.2));
        let occ = SolidList(vec![(wall, MaterialId::Concrete)]);
        let bot = Vec3::new(0.5, 0.0, -2.0);
        // The wall (z -3) is between the bot (z -2) and the threat (z -20).
        let threat = Vec3::new(0.0, 1.6, -20.0);
        let c = find_cover_band(bot, threat, &[wall], &occ, &crate::tactics::band(crate::tactics::ArmClass::Rifle)).expect("cover");
        assert_eq!(c.pos, bot);
        assert_eq!(c.peek, bot, "low wall: peek by standing up");
    }

    #[test]
    fn cover_distance_follows_the_weapon_band() {
        // Two walls: one 8 m from the threat, one 22 m. Pistols pick the near one, rifles the far one.
        let near = Aabb::from_center_half(Vec3::new(0.0, 0.6, -8.0), Vec3::new(2.0, 0.6, 0.2));
        let far = Aabb::from_center_half(Vec3::new(0.0, 0.6, -22.0), Vec3::new(2.0, 0.6, 0.2));
        let solids = vec![near, far];
        let occ = SolidList(vec![(near, MaterialId::Concrete), (far, MaterialId::Concrete)]);
        let threat = Vec3::new(0.0, 1.6, 0.0);
        let bot = Vec3::new(0.0, 0.0, -15.0);
        use crate::tactics::{band, ArmClass};
        let p = find_cover_band(bot, threat, &solids, &occ, &band(ArmClass::Pistol)).expect("pistol cover");
        let r = find_cover_band(bot, threat, &solids, &occ, &band(ArmClass::Rifle)).expect("rifle cover");
        assert!(p.pos.z > -10.0 && p.pos.z < -8.0, "pistol behind the near wall {:?}", p.pos);
        assert!(r.pos.z < -22.0, "rifle behind the far wall {:?}", r.pos);
    }

    #[test]
    fn fair_aim() {
        for s in 0..50 {
            assert!(reaction_time(s) >= MIN_REACTION);
        }
        let near = bot_spread_deg(10.0, 0.0, 0.0, 2.0);
        assert!(bot_spread_deg(40.0, 0.0, 0.0, 2.0) > near);
        assert!(bot_spread_deg(10.0, 6.8, 0.0, 2.0) > near);
        assert!(bot_spread_deg(10.0, 0.0, 0.8, 2.0) > near);
        assert!(bot_spread_deg(10.0, 0.0, 0.0, 0.0) > near);
        let mut r = Rng::new(3);
        let d = aim_dir(Vec3::ZERO, Vec3::new(0.0, 0.0, -10.0), 2.0, &mut r);
        assert!(d.dot(Vec3::NEG_Z) > 0.99);
    }

    #[test]
    fn search_points_deterministic_and_around_center() {
        let a = search_points(Vec3::new(5.0, 0.0, 5.0), 9, 5);
        assert_eq!(a, search_points(Vec3::new(5.0, 0.0, 5.0), 9, 5));
        for p in &a {
            let d = p.distance(Vec3::new(5.0, 0.0, 5.0));
            assert!((3.0..=7.0).contains(&d));
        }
        assert!(peek_exposed(2.0, 0.0) && !peek_exposed(0.5, 0.0));
    }
}
