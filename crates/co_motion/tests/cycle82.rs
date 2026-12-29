//! Gate 8.2: the support hand works pump and turn-bolt after a shot. `-- --nocapture` prints the numbers.
use co_body::gear::{gun_spec, GunFamily::*, GunSpec};
use co_body::guns8::{action_of, clock, hand_part, Action8, Work, WorkIn};
use co_body::{Joint, Pose, Proportions};
use co_motion::cycle::CycleIn;
use co_motion::*;
use glam::{Mat3, Vec3};

fn flat(_: f32, _: f32) -> f32 {
    0.0
}

fn guns() -> Vec<(&'static str, GunSpec, f32)> {
    vec![("sg12p", gun_spec(PumpShotgun, 1.0, false, 1950), 1.0), ("sn762", gun_spec(BoltSniper, 1.12, false, 1955), 60.0 / 45.0), ("sn338", gun_spec(BoltSniper, 1.25, false, 1990), 1.5)]
}

fn palm(p: &Pose, left: bool) -> Vec3 {
    let (w, t) = if left { (Joint::WristL, Joint::FingerTipL) } else { (Joint::WristR, Joint::FingerTipR) };
    p.get(w).lerp(p.get(t), 0.42)
}

/// A man with GEAR's drawn gun beside him, both fed with the same shots.
struct Man {
    st: MotionState,
    spec: GunSpec,
    cycle_s: f32,
    since: f32,
    gun: Work,
    npc: bool,
    on: bool,
    pos: Vec3,
}

impl Man {
    fn new(props: Proportions, spec: &GunSpec, cycle_s: f32) -> Self {
        let mut st = MotionState::new(props);
        st.set_gun(Some(spec));
        Man { st, spec: spec.clone(), cycle_s, since: 99.0, gun: Work::default(), npc: false, on: true, pos: Vec3::ZERO }
    }
    fn step(&mut self, shot: bool, ads: f32, v: f32, stance: Stance, dt: f32) -> Pose {
        let s = &self.spec;
        let grip = GripInput { held: true, two_handed: true, length_m: s.length, grip_from_butt: s.grip_from_butt, foregrip_from_butt: s.foregrip_from_butt };
        self.since = clock(self.since, shot, dt);
        self.gun.step(WorkIn { dt, shot, empty: false, cycle_s: self.cycle_s, open01: 0.0, rack01: 0.0, aiming: ads > 0.3 });
        if shot {
            self.st.apply_shot(6.0);
        }
        let vel = Vec3::NEG_Z * v;
        self.pos += vel * dt;
        let cycle = self.on.then_some(CycleIn { since: self.since, cycle_s: self.cycle_s });
        let extra = MotionExtra { grip: Some(grip), carry8: true, joints: true, npc: self.npc, gun_kg: 4.0, cycle, ..Default::default() };
        let gait = if v > 0.1 { Gait::Walk } else { Gait::Idle };
        let inp = MotionInput { position: self.pos, velocity: vel, grounded: true, stance, gait, body_yaw: 0.0, aim_yaw: 0.0, aim_pitch: 0.0, ads, lean: 0.0, jump_charge: 0.0, loadout_mass: 8.0, loadout_bulk: 0.2, landing_speed: 0.0, ground: &flat, extra };
        step(&mut self.st, &inp, dt)
    }
    /// Left palm and the hand's place on the drawn part, both from the drawn gun: x right, y up, z ahead.
    fn on_part(&self, p: &Pose) -> (Vec3, Vec3, f32) {
        let (m, at, way) = hand_part(&self.spec).unwrap();
        let d = (p.get(Joint::FingerTipR) - p.get(Joint::WristR)).normalize();
        let r = d.cross(Vec3::Y).normalize();
        let to = Mat3::from_cols(r, r.cross(d), d).transpose();
        let t = self.gun.t(m, action_of(self.spec.family));
        let (o, q) = way.at(t);
        let q = o + q * at - self.spec.grip_point();
        (to * (palm(p, true) - palm(p, false)), Vec3::new(q.x, q.y, -q.z), t)
    }
}

/// Bodies: the agent and the three soldiers.
fn men() -> Vec<(Proportions, bool)> {
    let soldiers = (0..4000u32).map(|i| co_body::Archetype::derive_cast(1.8, 0.5, None, i, false).2);
    let mut out = vec![(Proportions::default(), false)];
    for p in soldiers {
        if !out.iter().any(|o| o.0 == p) {
            out.push((p, true));
        }
    }
    out
}

#[test]
fn the_hand_goes_with_the_part() {
    let men = men();
    println!("{} bodies", men.len());
    for (id, spec, cycle) in guns() {
        assert_eq!(action_of(spec.family), Action8::Manual);
        for (props, npc) in &men {
            for (ads, v, stance) in [(1.0, 0.0, Stance::Stand), (0.0, 0.0, Stance::Stand), (1.0, 1.3, Stance::Stand), (1.0, 0.0, Stance::Crouch)] {
                for fps in [15.0f32, 60.0] {
                    let mut m = Man::new(*props, &spec, cycle);
                    m.npc = *npc;
                    let dt = 1.0 / fps;
                    for _ in 0..(1.5 * fps) as i32 {
                        m.step(false, ads, v, stance, dt);
                    }
                    let (mut lo, mut hi, mut back, mut worst) = (Vec3::MAX, Vec3::MIN, 0.0f32, 0.0f32);
                    for f in 0..(cycle * fps) as i32 {
                        let p = m.step(f == 0, ads, v, stance, dt);
                        let (hand, part, t) = m.on_part(&p);
                        if t > 0.02 {
                            (lo, hi) = (lo.min(hand - part), hi.max(hand - part));
                            worst = worst.max(hand.distance(part));
                        }
                        back = back.max(t);
                    }
                    // The place of the hand on the part does not change while the part moves, and it is on it.
                    let slip = (hi - lo).length();
                    let far = if m.st.worked.unwrap().pump { 0.13 } else { 0.075 };
                    assert!(back > 0.8 && slip < if *npc { 0.02 } else { 0.01 } && worst < far, "{id} npc {npc} h {:.2} ads {ads} v {v} {stance:?} {fps} fps: part back {back:.2}, hand slips {:.1} cm, is {:.1} cm off", props.height, slip * 100.0, worst * 100.0);
                    if fps > 30.0 && !npc {
                        println!("{id} ads {ads} v {v} {stance:?}: slip {:.2} cm, palm to part {:.1} cm", slip * 100.0, worst * 100.0);
                    }
                }
            }
        }
    }
}

/// Hand and forearm on their way over the scope stay out of his face.
#[test]
fn the_hand_passes_before_the_face() {
    for (id, spec, cycle) in guns() {
        for (props, npc) in men() {
            for ads in [0.0f32, 1.0] {
                let mut m = Man::new(props, &spec, cycle);
                m.npc = npc;
                let dt = 1.0 / 60.0;
                for _ in 0..90 {
                    m.step(false, ads, 0.0, Stance::Stand, dt);
                }
                let mut near = (f32::MAX, 0.0);
                for f in 0..(1.2 * cycle / dt) as i32 {
                    let p = m.step(f == 0, ads, 0.0, Stance::Stand, dt);
                    let head = co_body::hitboxes(&p, &m.st.props).into_iter().find(|h| h.0 == co_core::BodyPart::Head).unwrap().1;
                    let (w, t) = (p.get(Joint::WristL), p.get(Joint::FingerTipL));
                    for (a, b, r) in [(w, w.lerp(t, 0.6), 0.022), (p.get(Joint::ElbowL), w, 0.03)] {
                        for i in 0..=8 {
                            let q = a.lerp(b, i as f32 / 8.0);
                            let d = q.distance(head.closest_on_segment(q)) - head.radius - r;
                            if d < near.0 {
                                near = (d, f as f32 * dt / cycle);
                            }
                        }
                    }
                }
                println!("{id} h {:.2} npc {npc} ads {ads}: nearest to the face {:.1} cm at {:.2} of the cycle", props.height, near.0 * 100.0, near.1);
                assert!(near.0 > 0.005, "{id} {:.2}: {near:?}", props.height);
            }
        }
    }
}

/// Shots faster than the hand (a guard's burst), a reload in the middle, and the row off.
#[test]
fn nothing_jumps_and_off_is_off() {
    for (id, spec, cycle) in guns() {
        // (shot every so many cycles, reload in the middle, hand works the part)
        let run = |every: f32, reload: bool, on: bool| {
            let mut m = Man::new(Proportions::default(), &spec, cycle);
            m.on = on;
            let dt = 1.0 / 60.0;
            for _ in 0..90 {
                m.step(false, 1.0, 0.0, Stance::Stand, dt);
            }
            let (mut last, mut v0, mut worst, mut fast) = (None::<Vec3>, Vec3::ZERO, 0.0f32, 0.0f32);
            let gap = ((every * cycle / dt) as i32).max(1);
            for f in 0..240 {
                let shot = if reload { f == 0 } else { f % gap == 0 && f < 180 };
                if reload && f == (every * cycle / dt) as i32 {
                    let class = ReloadClass::classify(id, "", spec.length, 5, true);
                    assert!(m.st.action.start_reload(ReloadPlan::new(class, 2.0, 2)));
                }
                let p = m.step(shot, 1.0, 0.0, Stance::Stand, dt);
                let h = palm(&p, true) - palm(&p, false);
                if let Some(l) = last {
                    let v = h - l;
                    worst = worst.max((v - v0).length());
                    fast = fast.max(v.length() / dt);
                    v0 = v;
                }
                last = Some(h);
            }
            println!("{id} {} {every} cycles, hand works {on}: jolt {:.1} cm a frame, fastest {fast:.1} m/s", if reload { "reload after" } else { "shot every" }, worst * 100.0);
            (worst, fast)
        };
        for every in [0.1f32, 0.37, 0.61, 0.83, 1.0] {
            let (worst, fast) = run(every, false, true);
            assert!(fast < 6.5 && worst < 0.09, "{id} {every}: {fast} m/s, jolt {worst}");
            // Wave 5's reload has quick hands of its own: the bolt must not make them quicker.
            let (a, b) = (run(every, true, true), run(every, true, false));
            assert!(a.0 < b.0 + 0.03 && a.1 < b.1 + 1.5, "{id} reload after {every}: {a:?} against {b:?}");
        }
        // Off: bit for bit the pose without the field.
        let (mut a, mut b) = (Man::new(Proportions::default(), &spec, cycle), Man::new(Proportions::default(), &spec, cycle));
        (a.on, b.on) = (false, true);
        for f in 0..40 {
            let (p, q) = (a.step(false, 1.0, 0.0, Stance::Stand, 1.0 / 60.0), b.step(false, 1.0, 0.0, Stance::Stand, 1.0 / 60.0));
            assert_eq!(p.joints, q.joints, "no shot, frame {f}");
        }
        for v in [f32::NAN, f32::INFINITY, -3.0, 1e9] {
            b.cycle_s = v;
            b.since = v;
            let p = b.step(false, 1.0, 0.0, Stance::Stand, 1.0 / 60.0);
            assert!(p.joints.iter().all(|j| j.is_finite()), "{v}");
        }
    }
}
