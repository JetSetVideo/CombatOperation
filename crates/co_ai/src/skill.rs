//! Per-role skill and the first-contact rule (fairness).
//!
//! * `Role` comes from `co_world::BotSpawnDef.role` ("guard", "sentry", "sniper",
//!   "officer", "heavy", "civilian", "dog").
//! * `Skill` scales marksmanship (`co_combat::bot_spread` skill input), reaction,
//!   sight range and hearing; civilians and dogs never fire.
//! * First contact: the first burst after a bot (re)acquires the player is a
//!   deliberate warning burst aimed OFF the body (0.9..1.6 m beside/above the
//!   chest), so the first thing the player gets is a crack + suppression, never a
//!   first-shot kill. Aimed fire targets the chest; only a sniper that has held
//!   the target for >= `SNIPER_HEAD_AIM_S` may aim at the head.
use co_core::{Rng, Vec3};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Role {
    #[default]
    Guard,
    Sentry,
    Sniper,
    Officer,
    Heavy,
    Civilian,
    Dog,
}

impl Role {
    pub const ALL: [Role; 7] = [Role::Guard, Role::Sentry, Role::Sniper, Role::Officer, Role::Heavy, Role::Civilian, Role::Dog];
    pub fn parse(s: &str) -> Role {
        match s.trim().to_ascii_lowercase().as_str() {
            "sentry" => Role::Sentry,
            "sniper" => Role::Sniper,
            "officer" => Role::Officer,
            "heavy" | "gunner" => Role::Heavy,
            "civilian" | "civ" => Role::Civilian,
            "dog" => Role::Dog,
            _ => Role::Guard,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Role::Guard => "guard",
            Role::Sentry => "sentry",
            Role::Sniper => "sniper",
            Role::Officer => "officer",
            Role::Heavy => "heavy",
            Role::Civilian => "civilian",
            Role::Dog => "dog",
        }
    }
    pub fn armed(self) -> bool {
        !matches!(self, Role::Civilian | Role::Dog)
    }
}

/// Seconds a sniper must hold a target before a head aim is allowed.
pub const SNIPER_HEAD_AIM_S: f32 = 3.0;
/// Shots in the warning burst when a weapon fires single shots.
pub const WARNING_SHOTS_SINGLE: u8 = 1;
/// Seconds out of sight after which the next sighting is a new first contact.
pub const RECONTACT_S: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skill {
    /// 0..1 marksmanship fed to `co_combat::bot_spread`.
    pub aim: f32,
    /// Multiplier on the bot's reaction time (> 1 = slower to shoot).
    pub reaction_mult: f32,
    /// Multiplier on vision range.
    pub sight_mult: f32,
    /// Multiplier on hearing strength.
    pub hearing_mult: f32,
    /// Multiplier on rounds per burst.
    pub burst_mult: f32,
    /// Fires at all.
    pub fires: bool,
}

pub fn skill(role: Role) -> Skill {
    let s = |aim, reaction_mult, sight_mult, hearing_mult, burst_mult, fires| Skill { aim, reaction_mult, sight_mult, hearing_mult, burst_mult, fires };
    match role {
        Role::Guard => s(0.35, 1.0, 1.0, 1.0, 1.0, true),
        Role::Sentry => s(0.30, 1.15, 1.1, 0.9, 1.0, true),
        Role::Sniper => s(0.85, 1.6, 1.35, 0.8, 0.34, true),
        Role::Officer => s(0.6, 0.9, 1.0, 1.0, 1.0, true),
        Role::Heavy => s(0.25, 1.25, 0.95, 0.9, 2.0, true),
        Role::Civilian => s(0.0, 1.0, 0.9, 1.0, 0.0, false),
        Role::Dog => s(0.0, 0.7, 0.8, 1.8, 0.0, false),
    }
}

/// Weapon of a bot on a given mission: the period table below, corrected where the faction is known (MIL-8).
pub fn bot_weapon_id(mission: u32, role: Role, year: u32, slot: u8) -> &'static str {
    match (mission, role_weapon_id(role, year, slot)) {
        // 1959 garden party: pistols under dinner jackets, no rifles.
        (2, "ar762") => "p765",
        // 1972 East Berlin: Kalashnikov-pattern rifles, never the American 5.56.
        (5, "ar556") => "ar762",
        (_, id) => id,
    }
}

/// Catalogue id (co_combat) of the weapon a role carries in a given era.
/// `""` = unarmed.
pub fn role_weapon_id(role: Role, year: u32, slot: u8) -> &'static str {
    match role {
        Role::Civilian | Role::Dog => "",
        Role::Sniper => {
            if year >= 1990 {
                "sn338"
            } else {
                "sn762"
            }
        }
        Role::Officer => {
            if year >= 1965 && slot >= 1 {
                "smg9c"
            } else {
                "p9"
            }
        }
        Role::Heavy => "br762",
        Role::Guard | Role::Sentry => match (slot, year) {
            (0, _) => "p9",
            (2, y) if y >= 1965 => "smg9c",
            (2, _) => "smg9s",
            (3 | 4, _) => "sn762",
            (_, y) if y >= 1995 => "cb556",
            (_, y) if y >= 1970 => "ar556",
            (_, y) if y >= 1955 => "ar762",
            _ => "br762",
        },
    }
}

/// Where the bot aims this shot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimPick {
    pub point: Vec3,
    /// Deliberate warning shot (off the body).
    pub warning: bool,
    /// Spread multiplier for this shot.
    pub spread_mult: f32,
}

/// Aim point for one shot. `contact_bursts` = completed bursts since this
/// contact began (0 = the first, warning burst). `seen_time` = continuous
/// seconds in sight. `right` = shooter's right vector (horizontal).
pub fn aim_point(role: Role, contact_bursts: u32, seen_time: f32, chest: Vec3, head: Vec3, right: Vec3, rng: &mut Rng) -> AimPick {
    if contact_bursts == 0 && !(role == Role::Sniper && seen_time >= SNIPER_HEAD_AIM_S) {
        let side = if rng.f32() < 0.5 { -1.0 } else { 1.0 };
        let lateral = rng.range(0.9, 1.6);
        let up = rng.range(0.2, 0.8);
        return AimPick { point: chest + right * (side * lateral) + Vec3::Y * up, warning: true, spread_mult: 0.35 };
    }
    if role == Role::Sniper && seen_time >= SNIPER_HEAD_AIM_S {
        return AimPick { point: head, warning: false, spread_mult: 1.0 };
    }
    AimPick { point: chest, warning: false, spread_mult: 1.0 }
}

/// Closest approach of the ray (o, dir) to p (behind the muzzle = distance to o).
pub fn ray_miss(o: Vec3, dir: Vec3, p: Vec3) -> f32 {
    let t = (p - o).dot(dir).max(0.0);
    (o + dir * t).distance(p)
}

/// Warning shots must stay off the body: if the (spread) direction passes within
/// `clearance` of the chest or head, fall back to the exact warning point.
pub fn keep_off_body(muzzle: Vec3, dir: Vec3, pick: &AimPick, chest: Vec3, head: Vec3, clearance: f32) -> Vec3 {
    if !pick.warning || (ray_miss(muzzle, dir, chest) >= clearance && ray_miss(muzzle, dir, head) >= clearance) {
        return dir;
    }
    (pick.point - muzzle).normalize_or_zero()
}

/// Shots in this bot's bursts for its weapon's base burst.
pub fn burst_len(base: u8, sk: &Skill) -> u8 {
    ((base as f32 * sk.burst_mult).round() as u8).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::behaviour::aim_dir;

    #[test]
    fn roles_parse_and_rank() {
        assert_eq!(Role::parse("Sniper"), Role::Sniper);
        assert_eq!(Role::parse("sentry"), Role::Sentry);
        assert_eq!(Role::parse("whatever"), Role::Guard);
        let (g, sn, of, hv) = (skill(Role::Guard), skill(Role::Sniper), skill(Role::Officer), skill(Role::Heavy));
        assert!(sn.aim > of.aim && of.aim > g.aim && g.aim > hv.aim);
        assert!(sn.reaction_mult > g.reaction_mult, "a sniper takes longer to settle");
        assert!(!skill(Role::Civilian).fires && !skill(Role::Dog).fires);
        assert_eq!(role_weapon_id(Role::Civilian, 1990, 0), "");
        assert_eq!(role_weapon_id(Role::Sniper, 2005, 4), "sn338");
        assert_eq!(role_weapon_id(Role::Guard, 1958, 1), "ar762");
        assert_eq!(bot_weapon_id(5, Role::Guard, 1972, 1), "ar762");
        assert_eq!(bot_weapon_id(6, Role::Guard, 1977, 1), "ar556");
        assert_eq!((bot_weapon_id(2, Role::Guard, 1959, 1), bot_weapon_id(2, Role::Guard, 1959, 2)), ("p765", "smg9s"));
    }

    use super::ray_miss as miss;

    #[test]
    fn first_burst_never_hits_the_body() {
        // Guard 15 m away, wide-ish spread (8 deg), 2000 first-contact shots.
        let muzzle = Vec3::new(0.0, 1.4, 0.0);
        let chest = Vec3::new(0.0, 1.35, -15.0);
        let head = chest + Vec3::Y * 0.4;
        let right = Vec3::X;
        let mut rng = Rng::new(7);
        let mut body_hits = 0;
        for _ in 0..2000 {
            let pick = aim_point(Role::Guard, 0, 0.5, chest, head, right, &mut rng);
            assert!(pick.warning);
            let d = aim_dir(muzzle, pick.point, 8.0 * pick.spread_mult, &mut rng);
            let d = keep_off_body(muzzle, d, &pick, chest, head, 0.6);
            // body = head sphere 0.15 m + torso ~0.3 m radius around the chest
            if miss(muzzle, d, head) < 0.15 || miss(muzzle, d, chest) < 0.3 {
                body_hits += 1;
            }
        }
        assert!(body_hits == 0, "warning bursts hit the body {body_hits}/2000 times");
    }

    #[test]
    fn no_head_aim_unless_sniper_with_long_aim() {
        let chest = Vec3::new(0.0, 1.35, -20.0);
        let head = chest + Vec3::Y * 0.4;
        let mut rng = Rng::new(3);
        for role in [Role::Guard, Role::Officer, Role::Heavy, Role::Sentry] {
            for bursts in 0..4 {
                let p = aim_point(role, bursts, 10.0, chest, head, Vec3::X, &mut rng);
                assert_ne!(p.point, head, "{role:?} aimed at the head");
            }
        }
        let quick = aim_point(Role::Sniper, 0, 1.0, chest, head, Vec3::X, &mut rng);
        assert!(quick.warning, "a sniper who just acquired fires a warning shot");
        let long = aim_point(Role::Sniper, 0, SNIPER_HEAD_AIM_S + 0.1, chest, head, Vec3::X, &mut rng);
        assert_eq!(long.point, head);
        assert_eq!(aim_point(Role::Guard, 1, 1.0, chest, head, Vec3::X, &mut rng).point, chest);
    }
}
