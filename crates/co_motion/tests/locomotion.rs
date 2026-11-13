//! Behaviour tests for co_motion locomotion (numbers printed with --nocapture).
use co_body::{Joint, Proportions};
use co_core::BodyPart;
use co_motion::*;
use glam::Vec3;

const DT: f32 = 1.0 / 60.0;

struct RunStats {
    max_drift: f32,
    stances: u32,
    min_clear: f32,
    min_contact: f32,
    mean_balance: f32,
}

fn input<'a>(pos: Vec3, vel: Vec3, gait: Gait, stance: Stance, ground: &'a dyn Fn(f32, f32) -> f32) -> MotionInput<'a> {
    MotionInput {
        position: pos,
        velocity: vel,
        grounded: true,
        stance,
        gait,
        body_yaw: 0.0,
        aim_yaw: 0.0,
        aim_pitch: 0.0,
        ads: 0.0,
        lean: 0.0,
        jump_charge: 0.0,
        loadout_mass: 8.0,
        loadout_bulk: 0.2,
        landing_speed: 0.0,
        ground,
        extra: MotionExtra::default(),
    }
}

/// Walk at constant world velocity, root glued to the ground; measure planted-ball drift.
fn run(vel: Vec3, gait: Gait, stance: Stance, secs: f32, ground: &dyn Fn(f32, f32) -> f32) -> RunStats {
    let mut st = MotionState::new(Proportions::default());
    let mut pos = Vec3::ZERO;
    let mut anchor = [Vec3::ZERO; 2];
    let mut was = [false; 2];
    let mut s = RunStats { max_drift: 0.0, stances: 0, min_clear: f32::MAX, min_contact: 1.0, mean_balance: 0.0 };
    let n = (secs / DT) as usize;
    for frame in 0..n {
        // Ramp the speed in over 0.5 s like the controller does.
        let ramp = ((frame as f32 * DT) / 0.5).min(1.0);
        let v = vel * ramp;
        pos += v * DT;
        pos.y = ground(pos.x, pos.z);
        let pose = step(&mut st, &input(pos, v, gait, stance, ground), DT);
        let w = to_world(&pose, pos, 0.0);
        for (i, jb) in [(0, Joint::BallL), (1, Joint::BallR)] {
            let planted = st.feet[i].planted;
            let b = w[jb.index()];
            if planted && was[i] {
                s.max_drift = s.max_drift.max((b - anchor[i]).length());
            }
            if planted && !was[i] {
                anchor[i] = b;
                s.stances += 1;
            }
            was[i] = planted;
        }
        for j in [Joint::HeelL, Joint::HeelR, Joint::BallL, Joint::BallR, Joint::ToeTipL, Joint::ToeTipR, Joint::AnkleL, Joint::AnkleR] {
            let p = w[j.index()];
            s.min_clear = s.min_clear.min(p.y - ground(p.x, p.z));
        }
        if frame as f32 * DT > 1.0 {
            s.min_contact = s.min_contact.min(st.foot_contact);
        }
        s.mean_balance += st.balance / n as f32;
        for p in pose.joints {
            assert!(p.is_finite());
        }
    }
    s
}

fn flat(_: f32, _: f32) -> f32 {
    0.0
}

fn step_ground(_: f32, z: f32) -> f32 {
    if z < -3.0 {
        0.5
    } else {
        0.0
    }
}

#[test]
fn planted_foot_drift_walk_run_sprint_strafe_back() {
    for (name, vel, gait) in [
        ("sneak", Vec3::new(0.0, 0.0, -1.4), Gait::Sneak),
        ("walk", Vec3::new(0.0, 0.0, -1.6), Gait::Walk),
        ("walk_fast", Vec3::new(0.0, 0.0, -2.5), Gait::Walk),
        ("run", Vec3::new(0.0, 0.0, -4.4), Gait::Run),
        ("sprint", Vec3::new(0.0, 0.0, -6.4), Gait::Sprint),
        ("strafe", Vec3::new(2.4, 0.0, 0.0), Gait::Walk),
        ("backward", Vec3::new(0.0, 0.0, 2.2), Gait::Walk),
    ] {
        let s = run(vel, gait, Stance::Stand, 5.0, &flat);
        println!("{name}: drift {:.4} m over {} stances, min clearance {:.4} m, min contact {:.2}, mean balance {:.2}", s.max_drift, s.stances, s.min_clear, s.min_contact, s.mean_balance);
        assert!(s.stances >= 4, "{name}: feet must actually step ({})", s.stances);
        assert!(s.max_drift < 0.02, "{name}: planted foot drift {} m", s.max_drift);
        assert!(s.min_clear > -0.01, "{name}: foot below ground {}", s.min_clear);
    }
}

#[test]
fn crouch_walk_keeps_feet_planted() {
    let s = run(Vec3::new(0.0, 0.0, -1.6), Gait::Walk, Stance::Crouch, 5.0, &flat);
    println!("crouch: drift {:.4} m over {} stances, min clearance {:.4}", s.max_drift, s.stances, s.min_clear);
    assert!(s.max_drift < 0.02);
    assert!(s.min_clear > -0.01);
}

#[test]
fn feet_never_below_ground_on_half_metre_step() {
    for (name, vel, gait) in [("walk", Vec3::new(0.0, 0.0, -1.6), Gait::Walk), ("run", Vec3::new(0.0, 0.0, -4.4), Gait::Run)] {
        let s = run(vel, gait, Stance::Stand, 4.0, &step_ground);
        println!("step {name}: min clearance {:.4} m, drift {:.4} m, stances {}", s.min_clear, s.max_drift, s.stances);
        assert!(s.min_clear > -0.01, "{name}: foot {} m below ground", s.min_clear);
    }
}

fn landing_peak(v: f32, mass: f32) -> f32 {
    let mut st = MotionState::new(Proportions::default());
    let g = flat;
    let mut inp = input(Vec3::ZERO, Vec3::ZERO, Gait::Idle, Stance::Stand, &g);
    inp.loadout_mass = mass;
    for _ in 0..30 {
        step(&mut st, &inp, DT);
    }
    inp.grounded = false;
    inp.position.y = 1.0;
    inp.velocity.y = -v;
    for _ in 0..12 {
        step(&mut st, &inp, DT);
    }
    inp.grounded = true;
    inp.position.y = 0.0;
    inp.velocity.y = 0.0;
    inp.landing_speed = v;
    let mut peak: f32 = 0.0;
    for _ in 0..90 {
        step(&mut st, &inp, DT);
        peak = peak.max(-st.pel_x);
        let pel = st.pelvis_world.y;
        assert!(pel > 0.3, "pelvis {pel}");
    }
    peak
}

#[test]
fn landing_compression_monotonic_in_speed_and_load() {
    let mut prev = 0.0;
    for v in [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0] {
        let p = landing_peak(v, 8.0);
        println!("landing {v} m/s -> compression {:.3} m", p);
        assert!(p > prev, "compression must grow with landing speed");
        prev = p;
    }
    let light = landing_peak(5.0, 0.0);
    let heavy = landing_peak(5.0, 40.0);
    println!("landing 5 m/s: light {:.3} m, heavy {:.3} m", light, heavy);
    assert!(heavy > light);
}

#[test]
fn heavier_loadout_shorter_stride_lower_top_speed() {
    let p = Proportions::default();
    let light = MotionParams::new(&p, 4.0, 0.0);
    let heavy = MotionParams::new(&p, 35.0, 0.8);
    for v in [1.5, 3.0, 4.5] {
        let (l, h) = (light.stride_length(v, false, 0.0), heavy.stride_length(v, false, 0.0));
        println!("stride @ {v} m/s: light {:.2} m heavy {:.2} m", l, h);
        assert!(h < l);
    }
    println!("top sprint light {:.2} heavy {:.2}; jump {:.2} vs {:.2}", light.top_sprint, heavy.top_sprint, light.jump_speed, heavy.jump_speed);
    for g in [Gait::Walk, Gait::Run, Gait::Sprint] {
        assert!(heavy.top_speed(g, Stance::Stand) < light.top_speed(g, Stance::Stand));
    }
    assert!(heavy.jump_speed < light.jump_speed);
    assert!(heavy.accel < light.accel);
    // Longer legs -> faster, longer strides.
    let tall = MotionParams::new(&Proportions { height: 1.95, ..p }, 4.0, 0.0);
    assert!(tall.top_run > light.top_run && tall.stride_length(3.0, false, 0.0) > light.stride_length(3.0, false, 0.0));
}

#[test]
fn balance_and_contact_track_gait() {
    let idle = run(Vec3::ZERO, Gait::Idle, Stance::Stand, 2.0, &flat);
    let walk = run(Vec3::new(0.0, 0.0, -1.6), Gait::Walk, Stance::Stand, 3.0, &flat);
    let sprint = run(Vec3::new(0.0, 0.0, -6.4), Gait::Sprint, Stance::Stand, 3.0, &flat);
    println!("balance idle {:.2} walk {:.2} sprint {:.2}; contact min idle {:.2} sprint {:.2}", idle.mean_balance, walk.mean_balance, sprint.mean_balance, idle.min_contact, sprint.min_contact);
    assert!(idle.mean_balance > walk.mean_balance && walk.mean_balance > sprint.mean_balance);
    assert!(idle.min_contact > 0.95 && sprint.min_contact < 0.5);
}

#[test]
fn takeoff_windup_dips_the_pelvis() {
    let mut st = MotionState::new(Proportions::default());
    let g = flat;
    let mut inp = input(Vec3::ZERO, Vec3::ZERO, Gait::Idle, Stance::Stand, &g);
    for _ in 0..30 {
        step(&mut st, &inp, DT);
    }
    let y0 = st.pelvis_world.y;
    let mut low = y0;
    for f in 0..5 {
        inp.jump_charge = (f as f32 + 1.0) / 5.0;
        step(&mut st, &inp, DT);
        low = low.min(st.pelvis_world.y);
    }
    println!("take-off wind-up: pelvis {:.3} -> {:.3} m (dip {:.3} m)", y0, low, y0 - low);
    assert!(y0 - low > 0.06);
}

#[test]
fn landing_while_running_keeps_a_foot_planted() {
    let mut st = MotionState::new(Proportions::default());
    let g = flat;
    let v = Vec3::new(0.0, 0.0, -4.0);
    let mut pos = Vec3::ZERO;
    let mut inp = input(pos, v, Gait::Run, Stance::Stand, &g);
    for _ in 0..60 {
        pos += v * DT;
        inp.position = pos;
        step(&mut st, &inp, DT);
    }
    inp.grounded = false;
    for f in 0..30 {
        pos += v * DT;
        inp.position = pos + Vec3::Y * (0.6 * (f as f32 / 30.0 * std::f32::consts::PI).sin());
        step(&mut st, &inp, DT);
    }
    inp.grounded = true;
    inp.landing_speed = 4.0;
    let mut min_planted = 2;
    for _ in 0..6 {
        pos += v * DT;
        inp.position = pos;
        step(&mut st, &inp, DT);
        min_planted = min_planted.min(st.feet.iter().filter(|f| f.planted).count());
    }
    println!("landing at run speed: min planted feet over first 0.1 s = {min_planted}, compression {:.3} m", -st.pel_x);
    assert!(min_planted >= 1);
}

#[test]
fn hit_reaction_snaps_and_decays() {
    let mut st = MotionState::new(Proportions::default());
    let g = flat;
    let inp = input(Vec3::ZERO, Vec3::ZERO, Gait::Idle, Stance::Stand, &g);
    let base = step(&mut st, &inp, DT);
    // MOTION3: the idle breathes/shifts weight, so compare against an un-hit twin.
    let mut twin = st.clone();
    st.apply_hit(BodyPart::Head, Vec3::Z, 1500.0); // shot from the front, pushes the head back (+Z)
    let mut peak: f32 = 0.0;
    for _ in 0..6 {
        let p = step(&mut st, &inp, DT);
        let b = step(&mut twin, &inp, DT);
        peak = peak.max(p.get(Joint::HeadTop).z - b.get(Joint::HeadTop).z);
    }
    let _ = base;
    let bal_hit = st.balance;
    for _ in 0..180 {
        step(&mut st, &inp, DT);
        step(&mut twin, &inp, DT);
    }
    let after = step(&mut st, &inp, DT);
    let base = step(&mut twin, &inp, DT);
    let residual = (after.get(Joint::HeadTop) - base.get(Joint::HeadTop)).length();
    println!("head snap peak {:.3} m back, balance after hit {:.2}, residual after 2 s {:.5} m", peak, bal_hit, residual);
    assert!(peak > 0.03);
    assert!(bal_hit < 0.8);
    assert!(residual < 0.002);
    // Leg hit buckles: pelvis drops.
    let y0 = st.pelvis_world.y;
    st.apply_hit(BodyPart::KneeL, Vec3::Z, 1500.0);
    let mut low = y0;
    for _ in 0..20 {
        step(&mut st, &inp, DT);
        low = low.min(st.pelvis_world.y);
    }
    println!("knee buckle: pelvis {:.3} -> {:.3}", y0, low);
    assert!(low < y0 - 0.02);
}

#[test]
fn idle_turn_in_place_steps_feet() {
    let mut st = MotionState::new(Proportions::default());
    let g = flat;
    let mut inp = input(Vec3::ZERO, Vec3::ZERO, Gait::Idle, Stance::Stand, &g);
    let mut lifts = 0;
    let mut was = [true; 2];
    for f in 0..240 {
        inp.body_yaw = (f as f32 * DT * 1.5).min(1.5);
        inp.aim_yaw = inp.body_yaw;
        step(&mut st, &inp, DT);
        for i in 0..2 {
            if was[i] && !st.feet[i].planted {
                lifts += 1;
            }
            was[i] = st.feet[i].planted;
        }
    }
    let yaw_err = ang_diff(st.feet[0].yaw, 1.5 + 0.06).abs().max(ang_diff(st.feet[1].yaw, 1.5 - 0.06).abs());
    println!("turn in place 86 deg: {lifts} corrective steps, foot yaw error {:.3} rad", yaw_err);
    assert!(lifts >= 2 && yaw_err < 0.46);
}

#[test]
fn prone_pose_lies_on_ground_and_stays_finite() {
    let mut st = MotionState::new(Proportions::default());
    let g = flat;
    let inp = input(Vec3::ZERO, Vec3::new(0.0, 0.0, -0.5), Gait::Walk, Stance::Prone, &g);
    let mut p = step(&mut st, &inp, DT);
    for _ in 0..240 {
        p = step(&mut st, &inp, DT);
    }
    let hmax = p.joints.iter().map(|j| j.y).fold(f32::MIN, f32::max);
    let hmin = p.joints.iter().map(|j| j.y).fold(f32::MAX, f32::min);
    println!("prone: joint heights {:.3}..{:.3} m, balance {:.2}", hmin, hmax, st.balance);
    assert!(hmax < 0.6 && hmin > -0.01 && st.balance > 0.6);
}
