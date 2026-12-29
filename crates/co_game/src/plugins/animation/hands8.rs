//! Wave 8, lane GAIT: the client side of A1 (hands on switches, doors, wheels) and A2 (arms at a run).
//!
//! * `HandWork` (writer SWITCH) becomes `co_motion::interact::WorkIn`; the pose reaches, touches at `t01` = 0.5 and comes home.
//! * `turn_palms` runs after the rig: a pose holds positions only, so the rig draws every free palm edge-on to what it touches.
//! * QA: `CO_GAIT8_TEST=flip@3,push@6[@x:y:z]` plays acts at these seconds of sim time (in front of him, or at a world point);
//!   `CO_GAIT8_HANDS=free` treats his hands as empty at a run (the gun is still drawn).
//!
//! Telemetry `gait8.*`: `act`, `t01`, `reach`, `contact_cm` (at the last contact), `contacts`, `out_of_reach`, `effort`, `carry`
//! (0 port, 1 low in two hands, 2 one hand, 3 heavy, 4 free), `run01`, `swing`, `both_hands` (a wheel wants the gun hand too).
use crate::plugins::rig::{RigHand, RigState};
use crate::state::*;
use bevy::prelude::*;
use co_body::Joint;
use co_motion::interact::carry::CarryLaw;
use co_motion::interact::{Act, WorkIn};
use co_motion::MotionState;

/// The act of the contract as the pose knows it.
pub fn act_of(a: HandAct) -> Option<Act> {
    Some(match a {
        HandAct::None => return None,
        HandAct::Flip => Act::Flip,
        HandAct::Push => Act::Push,
        HandAct::Pull => Act::Pull,
        HandAct::Crank => Act::Crank,
        HandAct::Take => Act::Take,
    })
}

/// `gun` = something is in the gun hand.
pub fn work_in(hw: &HandWork, gun: bool) -> Option<WorkIn> {
    if w8_off("A1") {
        return None;
    }
    act_of(hw.act).map(|act| WorkIn { act, at: hw.at, t01: hw.t01, both: !gun })
}

pub fn law() -> CarryLaw {
    CarryLaw::default()
}

/// Weight of a weapon by its display name or id, kg (0 = not a gun of the catalogue).
#[derive(Default)]
pub struct Weights(std::collections::HashMap<String, f32>);

impl Weights {
    pub fn kg(&mut self, name: &str) -> f32 {
        if self.0.is_empty() {
            for d in co_combat::catalogue().into_iter().filter(|d| d.throwable.is_none()) {
                self.0.insert(d.name.to_string(), d.mass_kg);
                self.0.insert(d.id.to_string(), d.mass_kg);
            }
        }
        self.0.get(name).copied().unwrap_or(0.0)
    }
}

/// `CO_GAIT8_HANDS=free`.
pub fn forced_free() -> bool {
    static F: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *F.get_or_init(|| std::env::var("CO_GAIT8_HANDS").is_ok_and(|v| v == "free"))
}

pub fn publish(tele: &mut Telemetry, st: &MotionState, hw: &HandWork, n_contact: &mut bool) {
    let o = &st.work_out;
    let on = st.work.is_some();
    tele.set("gait8.act", hw.act as u8 as f64);
    tele.set("gait8.t01", hw.t01 as f64);
    tele.set("gait8.reach", o.reach as f64);
    tele.set("gait8.effort", o.effort as f64);
    tele.set("gait8.both_hands", (on && hw.act == HandAct::Crank) as u8 as f64);
    if on && hw.t01 >= 0.5 && !*n_contact {
        // First frame at or past the contact.
        *n_contact = true;
        tele.add("gait8.contacts", 1.0);
        tele.set("gait8.contact_cm", (o.hand.distance(o.want) * 100.0) as f64);
        tele.set("gait8.contact_t01", hw.t01 as f64);
        tele.set("gait8.miss_cm", (o.miss * 100.0) as f64);
        tele.set("gait8.left", o.left as u8 as f64);
        if o.miss > 0.0 {
            tele.add("gait8.out_of_reach", 1.0);
        }
    }
    if hw.t01 < 0.5 {
        *n_contact = false;
    }
    tele.set("gait8.carry", st.carry.kind.map_or(-1.0, |k| k as u8 as f64));
    tele.set("gait8.run01", st.carry.run as f64);
    tele.set("gait8.swing", st.carry.s as f64);
}

/// Rolls the hand pieces of the working hands about their own length until the palm looks where the act wants it.
#[allow(clippy::type_complexity)]
pub fn turn_palms(men: Query<(&super::MotionC, &RigState, &Children), With<Player>>, mut hands: Query<(&RigHand, &mut Transform)>) {
    for (mc, rig, children) in &men {
        let o = &mc.state.work_out;
        if o.palm_w.iter().all(|w| *w < 0.01) {
            continue;
        }
        for c in children.iter() {
            let Ok((h, mut t)) = hands.get_mut(c) else { continue };
            let i = !h.left as usize;
            let w = o.palm_w[i];
            if w < 0.01 {
                continue;
            }
            let (jw, jt) = if h.left { (Joint::WristL, Joint::FingerTipL) } else { (Joint::WristR, Joint::FingerTipR) };
            let (wrist, tip) = (rig.local.get(jw), rig.local.get(jt));
            let y = (tip - wrist).normalize_or(Vec3::Y);
            // `co_body::hands`: the left palm looks to +X of its frame, the right one to -X.
            let now = t.rotation * Vec3::X * if h.left { 1.0 } else { -1.0 };
            let flat = |v: Vec3| (v - y * v.dot(y)).normalize_or_zero();
            let (a, b) = (flat(now), flat(o.palm[i]));
            if a == Vec3::ZERO || b == Vec3::ZERO {
                continue;
            }
            let ang = a.cross(b).dot(y).atan2(a.dot(b)) * w;
            let q = Quat::from_axis_angle(y, ang);
            t.translation = wrist + q * (t.translation - wrist);
            t.rotation = (q * t.rotation).normalize();
        }
    }
}

pub struct Take8 {
    act: HandAct,
    at_s: f32,
    point: Option<Vec3>,
}

/// Seconds of each act in the test hook.
fn length(a: HandAct) -> f32 {
    match a {
        HandAct::Flip => 0.8,
        HandAct::Crank => 1.8,
        HandAct::Pull => 1.0,
        _ => 0.9,
    }
}

fn parse(v: &str) -> Vec<Take8> {
    v.split(',')
        .filter_map(|x| {
            let mut it = x.trim().split('@');
            let act = match it.next()? {
                "flip" => HandAct::Flip,
                "push" => HandAct::Push,
                "pull" => HandAct::Pull,
                "crank" => HandAct::Crank,
                "take" => HandAct::Take,
                _ => return None,
            };
            let at_s = it.next()?.parse().ok()?;
            let point = it.next().and_then(|p| {
                let n: Vec<f32> = p.split(':').filter_map(|c| c.parse().ok()).collect();
                (n.len() == 3).then(|| Vec3::new(n[0], n[1], n[2]))
            });
            Some(Take8 { act, at_s, point })
        })
        .collect()
}

pub fn wanted_test() -> bool {
    std::env::var("CO_GAIT8_TEST").is_ok()
}

/// Test hook: stands in for SWITCH's hand (registered only when `CO_GAIT8_TEST` is set).
pub fn play_test(time: Res<Time>, mut list: Local<Option<Vec<Take8>>>, mut clock: Local<f32>, mut hw: ResMut<HandWork>, me: Query<(&Transform, &Kinematics), With<Player>>) {
    let list = list.get_or_insert_with(|| parse(&std::env::var("CO_GAIT8_TEST").unwrap_or_default()));
    let was = *clock;
    *clock += time.delta_secs();
    let Ok((tf, k)) = me.single() else { return };
    let Some(j) = list.iter_mut().find(|j| (j.at_s..j.at_s + length(j.act)).contains(&*clock)) else {
        if list.iter().any(|j| (j.at_s..j.at_s + length(j.act)).contains(&was)) {
            *hw = HandWork::default();
        }
        return;
    };
    let (f, r) = co_motion::basis(k.body_yaw);
    let (x, y, z) = match j.act {
        HandAct::Flip => (-0.08, 1.30, 0.55),
        HandAct::Push => (-0.10, 1.25, 0.58),
        HandAct::Pull => (-0.10, 1.05, 0.55),
        HandAct::Crank => (-0.17, 1.15, 0.50),
        _ => (-0.10, 0.92, 0.50),
    };
    let at = *j.point.get_or_insert(tf.translation + r * x + Vec3::Y * y + f * z);
    let t = (*clock - j.at_s) / length(j.act);
    // The contact gets a frame of its own.
    let before = (was - j.at_s) / length(j.act);
    *hw = HandWork { act: j.act, at, t01: if before < 0.5 && t > 0.5 { 0.5 } else { t } };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hook_reads_its_list() {
        let l = parse("flip@3,push@6.5@1:1.2:-3, nonsense@2");
        assert!(l.len() == 2 && l[0].act == HandAct::Flip && l[1].at_s == 6.5 && l[1].point == Some(Vec3::new(1.0, 1.2, -3.0)));
    }

    #[test]
    fn no_system_asks_for_the_same_thing_twice() {
        let mut w = World::new();
        IntoSystem::into_system(turn_palms).initialize(&mut w);
        IntoSystem::into_system(play_test).initialize(&mut w);
    }

    /// The gun hand is never asked, and a heavy rifle weighs what the catalogue says.
    #[test]
    fn work_and_weights() {
        let hw = HandWork { act: HandAct::Crank, at: Vec3::ONE, t01: 0.4 };
        assert!(work_in(&hw, true).is_some_and(|w| !w.both) && work_in(&hw, false).is_some_and(|w| w.both));
        assert!(work_in(&HandWork::default(), true).is_none());
        let mut k = Weights::default();
        assert!(k.kg("am50") > 12.0 && k.kg("p9") < 2.0 && k.kg("frag") == 0.0);
        assert!(law().slow(k.kg("am50")) < 0.85 && law().slow(k.kg("ar556")) == 1.0);
    }
}
