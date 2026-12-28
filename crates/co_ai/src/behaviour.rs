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
    /// "HALT!": weapon up, no shot yet (D2; the published state stays Searching). Also: gun on the corner he left by.
    Challenge,
    /// Threat budget: go round to where the agent will leave, then hold that corner.
    Flank,
    /// A recruit stays with an armed man instead of thinking for himself.
    Follow,
    /// Walk to a man on the ground, kneel, check him, wake him.
    CheckBody,
    /// No weapon in his hands: `disarm::choose` decides.
    Disarmed,
}

impl Activity {
    /// Number of activities (length of every per-activity table).
    pub const COUNT: usize = Activity::Disarmed as usize + 1;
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
            Activity::Challenge => "challenge",
            Activity::Flank => "flank",
            Activity::Follow => "follow",
            Activity::CheckBody => "check_body",
            Activity::Disarmed => "disarmed",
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
    /// This bot holds the alarm ticket (`alarm_ticket_ok`; one runner at a time): it may leave a fight for the alarm.
    pub alarm_runner: bool,
}

/// A fighting guard may take the alarm ticket after this long in Combat...
pub const COMBAT_ALARM_AFTER_S: f32 = 2.0;
/// ... when a working alarm is this close (council `RANK_ALARM_PATH_M`, Regular).
pub const COMBAT_ALARM_M: f32 = 25.0;
/// Pause before the next guard may take the ticket of a runner who died or gave up.
pub const ALARM_TICKET_GAP_S: f32 = 4.0;

/// May this fighting guard run for the alarm? Snipers and gunners hold their post.
pub fn alarm_ticket_ok(role: crate::skill::Role, state: Alert, state_time: f32, alarm_dist: f32) -> bool {
    use crate::skill::Role;
    matches!(role, Role::Guard | Role::Sentry | Role::Officer) && state == Alert::Combat && state_time >= COMBAT_ALARM_AFTER_S && alarm_dist <= COMBAT_ALARM_M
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
            if b.alarm_runner && b.alarm_available {
                Activity::RaiseAlarm
            } else if !b.has_cover {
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
    /// Low cover (desk / sandbag height, wave 4 H8): a CROUCHED eye already sees the threat over it, so the bot
    /// fights crouched in place (head + shoulders above the cover) instead of standing up to peek.
    pub low: bool,
}

/// Lowest solid that counts as fighting cover (an office desk is 0.76 m; wave 4 H8: J30 saw M8 bots in the open
/// beside desks). Solids from 0.72 m hide a kneeling torso; taller ones (>= 0.85 m) also hide the crouched chest.
pub const LOW_COVER_H: f32 = 0.72;
/// Hidden test heights above the cover spot's floor: kneeling torso (any cover) / crouched chest (full cover).
pub const HIDE_LOW_Y: f32 = 0.62;
pub const HIDE_FULL_Y: f32 = 0.9;
/// Score added when only the kneeling torso is hidden (partial cover: prefer full cover at equal run).
pub const PARTIAL_COVER_COST: f32 = 1.5;
/// Crouched eye height (co_ai::senses::Stance::Crouch).
const CROUCH_EYE: f32 = 1.05;

/// Can a crouched bot at `spot` see the threat over the cover in front of it?
/// ... and its muzzle (0.2 m under the eye, 0.3 m forward) has a clear line to the threat's chest.
fn crouch_sees<O: Occluder + ?Sized>(spot: Vec3, threat_eye: Vec3, occ: &O) -> bool {
    let fwd = (threat_eye - spot).with_y(0.0).normalize_or_zero();
    let muzzle = spot + Vec3::Y * (CROUCH_EYE - 0.2) + fwd * 0.3;
    visual_transmission(occ, spot + Vec3::Y * CROUCH_EYE, threat_eye - Vec3::Y * 0.3) > 0.5 && visual_transmission(occ, muzzle, threat_eye - Vec3::Y * 0.35) > 0.5
}

/// Cover rules: lowest solid, lowest point that must be hidden, whether low cover is fought crouched in place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverOpts {
    pub min_h: f32,
    pub hide_low_y: f32,
    pub crouch_peek: bool,
    /// Spots within 1.2 m of this point are skipped (a cover the bot just found it cannot fight from).
    pub avoid: Option<Vec3>,
    /// Score added to a cover with no place to see the threat from (no crouched view, no stand-up / side-step peek).
    pub no_peek_cost: f32,
}

impl Default for CoverOpts {
    /// Wave 4 (H8): desks count, kneeling torso hidden, crouched fire over low cover.
    fn default() -> Self {
        CoverOpts { min_h: LOW_COVER_H, hide_low_y: HIDE_LOW_Y, crouch_peek: true, avoid: None, no_peek_cost: NO_PEEK_COST }
    }
}

impl CoverOpts {
    /// Jury-V3 rules (A/B baseline, `CO_AI_H8=0`): solids >= 0.85 m, crouched chest hidden, stand to peek.
    pub const V3: CoverOpts = CoverOpts { min_h: 0.85, hide_low_y: HIDE_FULL_Y, crouch_peek: false, avoid: None, no_peek_cost: 0.0 };
}

/// Cover quality of a spot against the threat: None = exposed, Some(cost) = 0 full / PARTIAL_COVER_COST partial.
/// The hiding solid must stand within [`COVER_REACH`] of the spot (a far wall that happens to clip the sight line
/// is not cover the bot can fight from).
fn hidden_cost<O: Occluder + ?Sized>(spot: Vec3, threat_eye: Vec3, occ: &O, opts: &CoverOpts) -> Option<f32> {
    let low = spot + Vec3::Y * opts.hide_low_y;
    if visual_transmission(occ, threat_eye, low) > 0.2 {
        return None;
    }
    let to = threat_eye - low;
    let len = to.length();
    if len < 1e-3 || occ.first_hit(&co_core::Ray::new(low, to / len), COVER_REACH.min(len)).is_none() {
        return None;
    }
    Some(if visual_transmission(occ, threat_eye, spot + Vec3::Y * HIDE_FULL_Y) <= 0.2 { 0.0 } else { PARTIAL_COVER_COST })
}

/// Does a chosen cover spot still hide the bot from a (moved) threat? Wave 4: bots kept re-searching cover every
/// time the player moved 4 m and ran from cover to cover without ever firing; a spot that still hides is kept.
pub fn cover_holds<O: Occluder + ?Sized>(spot: Vec3, threat_eye: Vec3, occ: &O, opts: &CoverOpts) -> bool {
    hidden_cost(spot, threat_eye, occ, opts).is_some()
}

/// The solid a cover spot hides behind must be this close (m).
pub const COVER_REACH: f32 = 2.0;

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
    find_cover_band_with(bot, threat_eye, solids, occ, band, &CoverOpts::default())
}

/// [`find_cover_band`] with explicit cover rules (A/B against the V3 rules).
pub fn find_cover_band_with<O: Occluder + ?Sized>(bot: Vec3, threat_eye: Vec3, solids: &[Aabb], occ: &O, band: &EngageBand, opts: &CoverOpts) -> Option<Cover> {
    let mut best: Option<Cover> = None;
    let threat_flat = Vec3::new(threat_eye.x, bot.y, threat_eye.z);
    // Already on a cover line (a post): when the crouched chest is hidden right here, fight from here
    // (bonus 3 = a 2 m run) instead of running to another cover.
    let to_bot = (bot - threat_flat).with_y(0.0).normalize_or_zero();
    if to_bot != Vec3::ZERO && !blocked_at(solids, bot, 0.3) {
        if let Some(cost) = hidden_cost(bot, threat_eye, occ, opts) {
            let perp = Vec3::new(-to_bot.z, 0.0, to_bot.x);
            let score = band.penalty(bot.distance(threat_flat)) - 3.0 + cost;
            if opts.avoid.is_none_or(|a| a.distance(bot) > 1.2) {
                best = Some(make_cover(bot, perp, threat_eye, solids, occ, score, opts));
            }
        }
    }
    for b in solids {
        let h = b.half();
        let c = b.center();
        if b.max.y - bot.y < opts.min_h || b.min.y > bot.y + 0.3 {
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
            let Some(cost) = hidden_cost(cand, threat_eye, occ, opts) else {
                continue;
            };
            let dt = cand.distance(threat_flat);
            let score = 1.5 * cand.distance(bot) + band.penalty(dt) + cost;
            if best.is_none_or(|x| score < x.score) && opts.avoid.is_none_or(|a| a.distance(cand) > 1.2) {
                let c = make_cover(cand, perp, threat_eye, solids, occ, score, opts);
                if best.is_none_or(|x| c.score < x.score) {
                    best = Some(c);
                }
            }
        }
    }
    best
}

/// Cover at `pos`: low (crouched eye sees over it -> fight crouched in place) or a stand-up / side-step peek.
fn make_cover<O: Occluder + ?Sized>(pos: Vec3, perp: Vec3, threat_eye: Vec3, solids: &[Aabb], occ: &O, score: f32, opts: &CoverOpts) -> Cover {
    if opts.crouch_peek && crouch_sees(pos, threat_eye, occ) {
        return Cover { pos, peek: pos, score, low: true };
    }
    match find_peek(pos, perp, threat_eye, solids, occ) {
        Some(peek) => Cover { pos, peek, score, low: false },
        // Wave 4: a blind spot (bots "peeked" there for 20 s without ever seeing the player) only wins when
        // nothing better exists.
        None => Cover { pos, peek: pos, score: score + opts.no_peek_cost, low: false },
    }
}

/// Score added to a cover spot from which the threat cannot be seen at all (see [`CoverOpts::no_peek_cost`]).
pub const NO_PEEK_COST: f32 = 6.0;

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
        // Gate 6.0: the one guard who holds the ticket leaves the fight for the alarm; the others fight on.
        let run = BrainIn { state: Alert::Combat, has_cover: true, alarm_available: true, alarm_runner: true, ..base };
        assert_eq!(choose(&run), Activity::RaiseAlarm);
        assert_eq!(choose(&BrainIn { alarm_runner: false, ..run }), Activity::TakeCover);
        assert_eq!(choose(&BrainIn { alarm_available: false, ..run }), Activity::TakeCover, "already ringing");
        assert_eq!(choose(&BrainIn { suppression: 0.9, ..run }), Activity::TakeCover, "pinned down");
        use crate::skill::Role;
        assert!(alarm_ticket_ok(Role::Guard, Alert::Combat, 2.5, 20.0));
        assert!(!alarm_ticket_ok(Role::Guard, Alert::Combat, 0.5, 20.0) && !alarm_ticket_ok(Role::Guard, Alert::Combat, 2.5, 30.0));
        assert!(!alarm_ticket_ok(Role::Sniper, Alert::Combat, 9.0, 5.0) && !alarm_ticket_ok(Role::Heavy, Alert::Combat, 9.0, 5.0));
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
    fn office_desks_are_cover_and_the_bot_fights_crouched_over_them() {
        // M8 (J30 M8_J5): a 3 x 0.8 m desk 0.76 m high between the bot and the player 12 m away, nothing else.
        let desk = Aabb::new(Vec3::new(-1.5, 0.0, -10.4), Vec3::new(1.5, 0.76, -9.6));
        let occ = SolidList(vec![(desk, MaterialId::Wood)]);
        let threat = Vec3::new(0.0, 1.6, 0.0);
        let bot = Vec3::new(2.5, 0.0, -13.0);
        let c = find_cover_band(bot, threat, &[desk], &occ, &crate::tactics::band(crate::tactics::ArmClass::Smg)).expect("desk cover");
        assert!(c.pos.z < -10.4 && c.pos.x.abs() < 1.6, "behind the desk: {:?}", c.pos);
        assert!(c.low, "a crouched eye sees over a desk: fight crouched in place");
        assert_eq!(c.peek, c.pos);
        assert!(visual_transmission(&occ, threat, c.pos + Vec3::Y * HIDE_LOW_Y) <= 0.2, "kneeling torso hidden");
        // A full-height cover nearby at the same run wins over the partial desk cover.
        let wall = Aabb::new(Vec3::new(3.5, 0.0, -10.4), Vec3::new(5.5, 1.1, -9.6));
        let occ2 = SolidList(vec![(desk, MaterialId::Wood), (wall, MaterialId::Concrete)]);
        let c2 = find_cover_band(bot, threat, &[desk, wall], &occ2, &crate::tactics::band(crate::tactics::ArmClass::Smg)).expect("cover");
        assert!(c2.pos.x > 3.0, "full cover preferred: {:?}", c2.pos);
        assert!(!c2.low);
        // The V3 rules (A/B baseline) never used the desk: no cover at all -> the bot stood in the open (Engage).
        assert!(find_cover_band_with(bot, threat, &[desk], &occ, &crate::tactics::band(crate::tactics::ArmClass::Smg), &CoverOpts::V3).is_none());
    }

    #[test]
    fn a_blind_cover_costs_no_peek_cost() {
        // A 24 m long 2.4 m booth wall: the bot behind its middle cannot stand up or side-step (<= 4 m) to see the threat.
        let booth = Aabb::new(Vec3::new(-12.0, 0.0, -6.0), Vec3::new(12.0, 2.4, -5.6));
        let occ = SolidList(vec![(booth, MaterialId::Concrete)]);
        let threat = Vec3::new(0.0, 1.6, 6.0);
        let bot = Vec3::new(0.0, 0.0, -7.0);
        let band = crate::tactics::band(crate::tactics::ArmClass::Smg);
        let blind = find_cover_band(bot, threat, &[booth], &occ, &band).expect("cover");
        let free = find_cover_band_with(bot, threat, &[booth], &occ, &band, &CoverOpts { no_peek_cost: 0.0, ..CoverOpts::default() }).expect("cover");
        assert_eq!(blind.pos, free.pos);
        assert!((blind.score - free.score - NO_PEEK_COST).abs() < 1e-4, "{} vs {}", blind.score, free.score);
        // Told to avoid that spot, it picks another one >= 1.2 m away.
        let opts = CoverOpts { avoid: Some(blind.pos), ..CoverOpts::default() };
        let other = find_cover_band_with(bot, threat, &[booth], &occ, &band, &opts).expect("other cover");
        assert!(other.pos.distance(blind.pos) > 1.2);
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
