//! HAND and STRIKE (CRITIC-1, gate 6.0): one tag on screen, one press = one action. Lanes submit `Candidate`s, `pick`
//! chooses, `ContextAction` (co_game `state::wave6`) publishes the winner; only the winner may act on the key.
use co_core::Vec3;

/// What HAND (Interact, F) does with the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hand {
    ShakeOff,
    LetGo,
    /// Holding a man who had surrendered: the knife stays away from him.
    LetGoAlive,
    Defuse,
    /// Guard from behind: grab or knife.
    Grab,
    /// A stunned man from the front: G is still the kick.
    GrabFront,
    /// A man who surrendered: G does nothing to him.
    GrabAlive,
    /// Knife only (a sleeper, a heavy): HAND does nothing.
    KnifeOnly,
    CutRope,
    /// Mission objective: photograph, plant, free the captive...
    Objective,
    Take,
    Open,
    Switch,
}

/// What STRIKE (Kick, G) does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Strike {
    #[default]
    Kick,
    Knife,
    ShakeOff,
    /// The key does nothing to this target.
    Nothing,
}

impl Hand {
    /// 1 = most important (table of CRITIC-1).
    pub fn prio(self) -> u8 {
        match self {
            Hand::ShakeOff => 1,
            Hand::LetGo | Hand::LetGoAlive => 2,
            Hand::Defuse => 3,
            Hand::Grab | Hand::GrabFront | Hand::GrabAlive | Hand::KnifeOnly => 4,
            Hand::CutRope => 5,
            Hand::Objective => 6,
            Hand::Take => 7,
            Hand::Open | Hand::Switch => 8,
        }
    }
    pub fn strike(self) -> Strike {
        match self {
            Hand::ShakeOff => Strike::ShakeOff,
            Hand::LetGo | Hand::Grab | Hand::KnifeOnly => Strike::Knife,
            Hand::LetGoAlive | Hand::GrabAlive => Strike::Nothing,
            _ => Strike::Kick,
        }
    }
    /// Word on the tag.
    pub fn word(self) -> &'static str {
        match self {
            Hand::ShakeOff => "SHAKE OFF",
            Hand::LetGo | Hand::LetGoAlive => "LET GO",
            Hand::Defuse => "DEFUSE",
            Hand::Grab | Hand::GrabFront | Hand::GrabAlive => "GRAB",
            Hand::KnifeOnly => "KNIFE",
            Hand::CutRope => "CUT",
            Hand::Objective => "USE",
            Hand::Take => "TAKE",
            Hand::Open => "OPEN",
            Hand::Switch => "SWITCH",
        }
    }
}

/// Who the target is, in the id space of the lane that submitted it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Objective(u32),
    Interactive(u32),
    Actor(u32),
    /// Slot of the range's gun table.
    RangeSlot(u32),
    /// Any other entity (bits), e.g. a `GroundWeapon`.
    Entity(u64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    pub hand: Hand,
    pub target: Target,
    /// Point of the target the tag hangs on and the view angle is measured to.
    pub pos: Vec3,
    /// Reach of this target, metres (horizontal, from the feet). The submitter has already checked its own height rule.
    pub range: f32,
    pub dist: f32,
    /// Clear line from the agent.
    pub clear: bool,
    /// Acts from anywhere inside its range, whatever the view (a captive at your feet, a latched dog).
    pub any_angle: bool,
    /// Word on the tag (`Hand::word` unless the lane knows better).
    pub word: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: Vec3,
    pub dir: Vec3,
    /// Any bot in Combat within 20 m: TAKE / OPEN / SWITCH only near the reticle.
    pub combat: bool,
}

/// Half angle of the view a target must lie in / the same for small things in a fight.
pub const VIEW_DEG: f32 = 60.0;
pub const COMBAT_DEG: f32 = 15.0;
/// A new tag must win this long before it replaces the old one.
pub const HOLD_S: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tag {
    pub hand: Hand,
    pub strike: Strike,
    pub target: Target,
    pub pos: Vec3,
    pub word: &'static str,
}

/// Memory between frames.
#[derive(Clone, Copy, Debug, Default)]
pub struct PickState {
    pub tag: Option<Tag>,
    challenger: Option<(Target, f32)>,
}

fn angle_deg(c: &Candidate, v: &View) -> f32 {
    let to = c.pos - v.eye;
    if to.length_squared() < 1e-6 { 0.0 } else { to.angle_between(v.dir).to_degrees() }
}

fn valid(c: &Candidate, v: &View) -> Option<f32> {
    let a = angle_deg(c, v);
    let max = if v.combat && c.hand.prio() >= 7 { COMBAT_DEG } else { VIEW_DEG };
    (c.clear && c.dist <= c.range && (c.any_angle || a <= max)).then_some(a)
}

/// The tag to draw this frame. The press acts on the returned tag, never on anything else.
pub fn pick(cands: &[Candidate], view: &View, st: &mut PickState, dt: f32) -> Option<Tag> {
    let tag = |c: &Candidate| Tag { hand: c.hand, strike: c.hand.strike(), target: c.target, pos: c.pos, word: c.word };
    let best = cands.iter().filter_map(|c| valid(c, view).map(|a| (c, a))).min_by(|a, b| a.0.hand.prio().cmp(&b.0.hand.prio()).then(a.1.total_cmp(&b.1))).map(|x| x.0);
    let held = st.tag.and_then(|t| cands.iter().find(|c| c.target == t.target && c.hand == t.hand && valid(c, view).is_some()));
    st.tag = match (held, best) {
        (Some(h), Some(b)) if b.target != h.target => {
            let t = match st.challenger {
                Some((c, t)) if c == b.target => t + dt,
                _ => dt,
            };
            if t >= HOLD_S {
                st.challenger = None;
                Some(tag(b))
            } else {
                st.challenger = Some((b.target, t));
                Some(tag(h))
            }
        }
        (_, b) => {
            st.challenger = None;
            b.map(tag)
        }
    };
    st.tag
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: View = View { eye: Vec3::new(0.0, 1.6, 0.0), dir: Vec3::NEG_Z, combat: false };

    fn c(hand: Hand, id: u32, x: f32, z: f32) -> Candidate {
        Candidate { hand, target: Target::Interactive(id), pos: Vec3::new(x, 1.2, z), range: 1.6, dist: (x * x + z * z).sqrt(), clear: true, any_angle: false, word: hand.word() }
    }

    #[test]
    fn one_press_is_one_action_document_inside_a_rescue_radius() {
        let captive = Candidate { hand: Hand::Objective, target: Target::Objective(71), range: 2.0, any_angle: true, ..c(Hand::Objective, 0, 0.0, -1.0) };
        let doc = c(Hand::Take, 9, 0.0, -0.8);
        let mut st = PickState::default();
        let t = pick(&[doc, captive], &V, &mut st, 0.016).unwrap();
        assert_eq!((t.target, t.strike), (Target::Objective(71), Strike::Kick));
        // The captive is free (no longer submitted): the next press takes the document.
        assert_eq!(pick(&[doc], &V, &mut st, 0.016).unwrap().target, Target::Interactive(9));
    }

    #[test]
    fn range_view_line_and_combat_rules() {
        let mut st = PickState::default();
        let mut p = |cs: &[Candidate], combat: bool| pick(cs, &View { combat, ..V }, &mut PickState::default(), 0.016).map(|t| t.target);
        assert_eq!(p(&[c(Hand::Open, 1, 0.0, -1.7)], false), None, "too far");
        assert_eq!(p(&[c(Hand::Open, 1, 0.0, 1.0)], false), None, "behind");
        assert_eq!(p(&[Candidate { clear: false, ..c(Hand::Open, 1, 0.0, -1.0) }], false), None, "wall between");
        let side = c(Hand::Open, 1, 0.6, -1.0);
        assert_eq!((p(&[side], false), p(&[side], true)), (Some(Target::Interactive(1)), None));
        assert_eq!(p(&[Candidate { hand: Hand::Grab, ..side }], true), Some(Target::Interactive(1)));
        // Ties go to the smallest angle.
        assert_eq!(p(&[side, c(Hand::Switch, 2, 0.1, -1.0)], false), Some(Target::Interactive(2)));
        assert_eq!(pick(&[], &V, &mut st, 0.016), None);
    }

    #[test]
    fn a_new_tag_needs_its_time() {
        let (a, b) = (c(Hand::Take, 1, 0.3, -1.0), c(Hand::Take, 2, 0.1, -1.0));
        let mut st = PickState::default();
        assert_eq!(pick(&[a], &V, &mut st, 0.05).unwrap().target, a.target);
        let seq: Vec<_> = (0..4).map(|_| pick(&[a, b], &V, &mut st, 0.05).unwrap().target).collect();
        assert_eq!(seq, [a.target, a.target, b.target, b.target]);
        assert_eq!(Hand::Grab.strike(), Strike::Knife);
    }

    /// CRITIC-4: the knife is offered from behind and on sleepers only; never on a man who gave up.
    #[test]
    fn who_the_strike_key_may_hurt() {
        use Hand::*;
        assert_eq!([LetGo, Grab, KnifeOnly].map(Hand::strike), [Strike::Knife; 3]);
        assert_eq!([LetGoAlive, GrabAlive].map(Hand::strike), [Strike::Nothing; 2]);
        assert_eq!([GrabFront, Defuse, CutRope, Objective, Take, Open, Switch].map(Hand::strike), [Strike::Kick; 7]);
    }
}
