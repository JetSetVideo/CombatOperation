//! The eight hands in the game (wave 6, row A1): which pose each hand takes, and the way from one to the next.
use super::soldier::to_mesh;
use super::*;
use co_body::hands::{between, hand, HandPose};

/// Seconds from one pose to the next, drawn in two steps.
const TURN_S: f32 = 0.12;

pub struct Hands {
    /// [left, right] x pose.
    poses: [Vec<Handle<Mesh>>; 2],
    /// (right, from, to) with from < to: at 1/3 and 2/3.
    steps: HashMap<(bool, u8, u8), [Handle<Mesh>; 2]>,
}

/// Where one hand is: on its way from `from` to `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turning {
    pub from: HandPose,
    pub to: HandPose,
    pub t: f32,
}

impl Default for Turning {
    fn default() -> Self {
        Self { from: HandPose::Open, to: HandPose::Open, t: 1.0 }
    }
}

impl Turning {
    /// Follows `want`. A change of mind on the way starts from the nearer end.
    pub fn follow(&mut self, want: HandPose, dt: f32) {
        if want != self.to {
            let from = if self.t > 0.5 { self.to } else { self.from };
            *self = Self { from, to: want, t: if from == want { 1.0 } else { 0.0 } };
        }
        self.t = (self.t + dt / TURN_S).min(1.0);
    }
}

pub fn build(meshes: &mut Assets<Mesh>) -> Hands {
    let mut make = |m: co_body::co_mesh::PMesh| {
        let left = m.mirror_x();
        [left, m].map(|m| meshes.add(to_mesh(m.bake())))
    };
    let (mut poses, mut steps) = ([vec![], vec![]], HashMap::new());
    for (i, a) in HandPose::ALL.into_iter().enumerate() {
        let [l, r] = make(hand(a));
        poses[0].push(l);
        poses[1].push(r);
        for b in &HandPose::ALL[i + 1..] {
            let ([l1, r1], [l2, r2]) = (make(between(a, *b, 1.0 / 3.0)), make(between(a, *b, 2.0 / 3.0)));
            steps.insert((false, a as u8, *b as u8), [l1, l2]);
            steps.insert((true, a as u8, *b as u8), [r1, r2]);
        }
    }
    Hands { poses, steps }
}

impl Hands {
    pub fn mesh(&self, right: bool, h: Turning) -> &Handle<Mesh> {
        let at = &self.poses[right as usize];
        let (a, b) = (h.from as u8, h.to as u8);
        if h.t >= 1.0 || a == b {
            return &at[b as usize];
        }
        let late = h.t >= 0.5;
        let (key, k) = if a < b { ((right, a, b), late as usize) } else { ((right, b, a), !late as usize) };
        self.steps.get(&key).map_or(&at[b as usize], |s| &s[k])
    }
}

/// Is the support palm on the gun? `d` = from the firing palm to it, `bore` = where the muzzle points, `s` = height / 1.8 m.
pub fn on_fore(d: Vec3, bore: Vec3, s: f32) -> bool {
    let b = bore.normalize_or(Vec3::NEG_Z);
    let along = d.dot(b);
    along > 0.06 * s && (d - b * along).length() < 0.13 * s
}

/// What the hands are doing. `busy` = they work (rope, plug, throat) and hold no gun; `together` = the left palm really is at the
/// firing hand.
pub fn wanted(grip: Option<&WeaponGrip>, limp: bool, knife: bool, busy: bool, together: bool) -> (HandPose, HandPose) {
    use HandPose::*;
    static FORCED: std::sync::OnceLock<Option<HandPose>> = std::sync::OnceLock::new();
    // `CO_BODY6_HANDS=Fist`: every hand in one pose (pictures).
    if let Some(p) = FORCED.get_or_init(|| HandPose::ALL.into_iter().find(|p| std::env::var("CO_BODY6_HANDS").is_ok_and(|v| v == format!("{p:?}")))) {
        return (*p, *p);
    }
    if limp {
        return (Open, Open);
    }
    if knife {
        return (Open, Knife);
    }
    if busy {
        return (Pinch, Pinch);
    }
    let Some(g) = grip.filter(|g| g.held) else { return (Open, Open) };
    let left = match (g.two_handed, g.length_m < 0.4) {
        (false, _) => Open,
        (true, true) => if together { Cup } else { Open },
        (true, false) => if g.name.to_lowercase().contains("pump") { Pump } else { Handguard },
    };
    (left, Pistol)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_support_hand_is_on_the_gun_or_free() {
        assert!(on_fore(Vec3::new(0.02, 0.03, -0.30), Vec3::NEG_Z, 1.0));
        assert!(!on_fore(Vec3::new(-0.05, 0.35, -0.10), Vec3::NEG_Z, 1.0), "at his lips");
        assert!(!on_fore(Vec3::new(-0.3, -0.2, 0.1), Vec3::NEG_Z, 1.0), "by his hip");
    }

    #[test]
    fn a_hand_turns_in_steps_and_changes_its_mind() {
        let mut h = Turning::default();
        h.follow(HandPose::Fist, 0.05);
        assert!(h.from == HandPose::Open && h.to == HandPose::Fist && h.t > 0.3 && h.t < 0.5);
        h.follow(HandPose::Open, 0.01);
        assert_eq!((h.to, h.t), (HandPose::Open, 1.0), "back before half way: nothing to turn");
        h.follow(HandPose::Fist, 0.1);
        h.follow(HandPose::Knife, 0.01);
        assert_eq!((h.from, h.to), (HandPose::Fist, HandPose::Knife));
        h.follow(HandPose::Knife, 1.0);
        assert_eq!(h.t, 1.0);
    }

    #[test]
    fn each_weapon_gets_its_hands() {
        let g = |name: &str, two: bool, len: f32| WeaponGrip { held: true, two_handed: two, length_m: len, name: name.into(), ..default() };
        use HandPose::*;
        assert_eq!(wanted(Some(&g("9 mm pistol", true, 0.2)), false, false, false, true), (Cup, Pistol));
        assert_eq!(wanted(Some(&g("9 mm pistol", true, 0.2)), false, false, false, false), (Open, Pistol));
        assert_eq!(wanted(Some(&g("7.62 rifle", true, 0.9)), false, false, false, false), (Handguard, Pistol));
        assert_eq!(wanted(Some(&g("12ga pump shotgun", true, 1.0)), false, false, false, false), (Pump, Pistol));
        assert_eq!(wanted(Some(&g("7.62 rifle", true, 0.9)), false, true, false, false), (Open, Knife));
        assert_eq!(wanted(Some(&g("7.62 rifle", true, 0.9)), true, false, false, false), (Open, Open));
        assert_eq!(wanted(Some(&g("7.62 rifle", true, 0.9)), false, false, true, true), (Pinch, Pinch));
        assert_eq!(wanted(None, false, false, false, false), (Open, Open));
    }
}
