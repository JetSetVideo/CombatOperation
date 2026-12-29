//! Ring review of lane GAIT by lane GUNS (wave 8): hostile input through the real `step`.
use co_body::gear::{gun_spec, GunFamily};
use co_body::{Joint, Pose, Proportions};
use co_motion::interact::{Act, WorkIn};
use co_motion::*;
use glam::Vec3;

fn flat(_: f32, _: f32) -> f32 {
    0.0
}

struct Man {
    st: MotionState,
    pos: Vec3,
    grip: GripInput,
}

impl Man {
    fn new(armed: bool) -> Self {
        let s = gun_spec(GunFamily::ClassicAssault, 0.88, false, 1955);
        let mut st = MotionState::new(Proportions::default());
        st.set_gun(armed.then_some(&s));
        let grip = if armed { GripInput { held: true, two_handed: true, length_m: s.length, grip_from_butt: s.grip_from_butt, foregrip_from_butt: s.foregrip_from_butt } } else { GripInput::default() };
        Self { st, pos: Vec3::ZERO, grip }
    }
    fn step(&mut self, work: Option<WorkIn>, dt: f32) -> Pose {
        let (vel, gait, ads) = (Vec3::ZERO, Gait::Idle, 0.0);
        let extra = MotionExtra { grip: Some(self.grip), carry8: true, gun_kg: 3.9, joints: true, work, ..Default::default() };
        let inp = MotionInput { position: self.pos, velocity: vel, grounded: true, stance: Stance::Stand, gait, body_yaw: 0.0, aim_yaw: 0.0, aim_pitch: 0.0, ads, lean: 0.0, jump_charge: 0.0, loadout_mass: 8.0, loadout_bulk: 0.2, landing_speed: 0.0, ground: &flat, extra };
        step(&mut self.st, &inp, dt)
    }
}

fn bones(p: &Pose) -> [f32; 4] {
    let d = |a, b| p.get(a).distance(p.get(b));
    [d(Joint::ShoulderL, Joint::ElbowL), d(Joint::ElbowL, Joint::WristL), d(Joint::ShoulderR, Joint::ElbowR), d(Joint::ElbowR, Joint::WristR)]
}

fn sound(p: &Pose) -> Result<(), String> {
    if let Some(j) = Joint::ALL.iter().find(|j| !p.get(**j).is_finite()) {
        return Err(format!("{j:?} is {}", p.get(*j)));
    }
    let b = bones(p);
    if b.iter().any(|l| !(0.18..0.40).contains(l)) || p.get(Joint::Head).y < 0.3 {
        return Err(format!("arm bones {b:?}, head {}", p.get(Joint::Head)));
    }
    Ok(())
}

#[test]
fn a_bad_clock_does_not_spoil_the_man() {
    let mut fails = vec![];
    for armed in [false, true] {
        for act in Act::ALL {
            for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -3.0, 7.0] {
                let mut m = Man::new(armed);
                let w = |t01| Some(WorkIn { act, at: Vec3::new(-0.2, 1.2, -0.55), t01, both: !armed });
                (0..30).for_each(|i| { m.step(w(i as f32 / 60.0), 1.0 / 60.0); });
                let hit = sound(&m.step(w(bad), 1.0 / 60.0));
                (0..90).for_each(|_| { m.step(None, 1.0 / 60.0); });
                let after = sound(&m.step(None, 1.0 / 60.0));
                if hit.is_err() || after.is_err() {
                    fails.push(format!("{act:?} armed {armed} t01 {bad}: {hit:?}; 1.5 s later {after:?}"));
                }
            }
        }
    }
    assert!(fails.is_empty(), "{} of 50\n{}", fails.len(), fails.join("\n"));
}

#[test]
fn any_point_and_any_frame_time_gives_a_man() {
    let mut fails = vec![];
    for armed in [false, true] {
        for act in Act::ALL {
            for at in [Vec3::ZERO, Vec3::Y * 1.2, Vec3::Y * 9.0, Vec3::Y * -5.0, Vec3::new(0.0, 1.2, 0.5), Vec3::new(0.9, 0.05, -0.9), Vec3::new(-1.7, 2.6, 0.0), Vec3::splat(f32::NAN), Vec3::new(0.0, 1.2, -1e6)] {
                for dt in [1.0 / 240.0, 1.0 / 60.0, 0.05, 0.25] {
                    let mut m = Man::new(armed);
                    let n = (1.0 / dt) as usize;
                    for i in 0..=n {
                        if let Err(e) = sound(&m.step(Some(WorkIn { act, at, t01: i as f32 / n as f32, both: !armed }), dt)) {
                            fails.push(format!("{act:?} armed {armed} at {at} dt {dt}: {e}"));
                            break;
                        }
                    }
                }
            }
        }
    }
    assert!(fails.is_empty(), "{}\n{}", fails.len(), fails.join("\n"));
}

/// Another switch while the hand is still on the first one: fastest hand on the way, m/s.
#[test]
fn a_change_of_mind_is_not_a_jump() {
    let mut worst = (0.0f32, String::new());
    for a in Act::ALL {
        for b in Act::ALL {
            for cut in [0.2f32, 0.35, 0.5, 0.6, 0.8] {
                let mut m = Man::new(true);
                let mut last: Option<Vec3> = None;
                let one = |act, at, t01| Some(WorkIn { act, at, t01, both: false });
                (0..60).for_each(|_| { m.step(None, 1.0 / 60.0); });
                for i in 0..110 {
                    let t = i as f32 / 60.0;
                    let w = if t < cut { one(a, Vec3::new(-0.35, 1.35, -0.5), t) } else { one(b, Vec3::new(0.3, 0.9, -0.5), (t - cut).min(1.0)) };
                    let p = m.step(w, 1.0 / 60.0);
                    let h = p.get(Joint::WristL);
                    if let Some(l) = last {
                        let v = l.distance(h) * 60.0;

                        if v > worst.0 {
                            worst = (v, format!("{a:?} to {b:?} broken off at {cut}, frame {i}"));
                        }
                    }
                    last = Some(h);
                }
            }
        }
    }
    println!("fastest wrist: {worst:?}");
    assert!(worst.0 < 9.0, "{worst:?}");
}
