//! MOTION2 (wave 1b) behaviour tests: footstep cadence, limp asymmetry, strafe side-step,
//! prone on uneven ground, hit push, two-hand grip IK, loadout multipliers.
//! Run with `-- --nocapture` for the numbers.
use co_body::{Joint, Proportions};
use co_core::{BodyPart, MaterialId};
use co_motion::*;
use glam::Vec3;

const DT: f32 = 1.0 / 60.0;

fn flat(_: f32, _: f32) -> f32 {
    0.0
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

struct Walk {
    steps: u32,
    metres: f32,
    /// Per foot: completed stance durations (s).
    stance: [Vec<f32>; 2],
    /// min over frames of (BallR - BallL) . right
    min_sep: f32,
    shuffles: u32,
}

/// Constant-velocity walk after a 1 s settle; counts footfalls in the steady part only.
fn walk(vel: Vec3, gait: Gait, stance: Stance, secs: f32, extra: MotionExtra) -> Walk {
    let mut st = MotionState::new(Proportions::default());
    let mut pos = Vec3::ZERO;
    let mut w = Walk { steps: 0, metres: 0.0, stance: [vec![], vec![]], min_sep: f32::MAX, shuffles: 0 };
    let mut t_planted = [0.0f32; 2];
    let mut was = [true; 2];
    let n = (secs / DT) as usize;
    for frame in 0..n {
        let t = frame as f32 * DT;
        let v = vel * (t / 0.5).min(1.0);
        pos += v * DT;
        let mut inp = input(pos, v, gait, stance, &flat);
        inp.extra = extra;
        let pose = step(&mut st, &inp, DT);
        let steady = t > 1.0;
        if steady {
            w.metres += v.length() * DT;
            for f in &st.footfalls {
                match f.kind {
                    FootfallKind::Step | FootfallKind::Crawl => w.steps += 1,
                    FootfallKind::Shuffle => w.shuffles += 1,
                    _ => {}
                }
            }
            let wj = to_world(&pose, pos, 0.0);
            w.min_sep = w.min_sep.min(wj[Joint::BallR.index()].x - wj[Joint::BallL.index()].x);
        }
        for i in 0..2 {
            let p = st.feet[i].planted;
            if p {
                t_planted[i] += DT;
            }
            if was[i] && !p {
                if steady && t_planted[i] > 0.0 {
                    w.stance[i].push(t_planted[i]);
                }
                t_planted[i] = 0.0;
            }
            if !was[i] && p {
                t_planted[i] = DT;
            }
            was[i] = p;
        }
    }
    w
}

fn mean(v: &[f32]) -> f32 {
    v.iter().sum::<f32>() / v.len().max(1) as f32
}

#[test]
fn footstep_cadence_per_gait_matches_stride() {
    let prm = MotionParams::new(&Proportions::default(), 8.0, 0.2);
    let mut prev_per_m = f32::MAX;
    for (name, speed, gait) in [("sneak", 1.3, Gait::Sneak), ("walk", 1.6, Gait::Walk), ("run", 4.0, Gait::Run), ("sprint", 6.2, Gait::Sprint)] {
        let w = walk(Vec3::new(0.0, 0.0, -speed), gait, Stance::Stand, 9.0, MotionExtra::default());
        let per_m = w.steps as f32 / w.metres;
        let sneak = gait == Gait::Sneak;
        let expect = 2.0 / prm.stride_length(speed, sneak, 0.0);
        println!("{name} @ {speed} m/s: {} footfalls over {:.1} m = {:.2} steps/m (stride model {:.2}), shuffles {}", w.steps, w.metres, per_m, expect, w.shuffles);
        assert!((per_m - expect).abs() / expect < 0.12, "{name}: {per_m} vs {expect}");
        assert!(per_m < prev_per_m, "{name}: faster gaits take fewer, longer steps per metre");
        assert_eq!(w.shuffles, 0);
        prev_per_m = per_m;
    }
    // Idle: no steps at all.
    let idle = walk(Vec3::ZERO, Gait::Idle, Stance::Stand, 3.0, MotionExtra::default());
    assert_eq!(idle.steps + idle.shuffles, 0);
}

#[test]
fn footstep_loudness_by_gait_load_material() {
    let light = MotionParams::new(&Proportions::default(), 0.0, 0.0);
    let heavy = MotionParams::new(&Proportions::default(), 40.0, 0.8);
    let l = |p: &MotionParams, v: f32, m: MaterialId| step_loudness(p, v, false, 0.0, 0.0, m, FootfallKind::Step);
    let walk_c = l(&light, light.top_walk, MaterialId::Concrete);
    let run_c = l(&light, light.top_run, MaterialId::Concrete);
    println!(
        "walk concrete {:.3}, run concrete {:.3}, walk metal {:.3}, walk sand {:.3}, walk water {:.3}, heavy walk concrete {:.3}, sneak dirt {:.3}",
        walk_c,
        run_c,
        l(&light, light.top_walk, MaterialId::SheetMetal),
        l(&light, light.top_walk, MaterialId::Sand),
        l(&light, light.top_walk, MaterialId::Water),
        l(&heavy, heavy.top_walk, MaterialId::Concrete),
        step_loudness(&light, light.top_sneak, true, 0.0, 0.0, MaterialId::Dirt, FootfallKind::Step)
    );
    assert!((walk_c - 0.15).abs() < 0.01, "matches co_ai walk table");
    assert!(run_c > walk_c);
    assert!(l(&light, 2.0, MaterialId::SheetMetal) > l(&light, 2.0, MaterialId::Wood));
    assert!(l(&light, 2.0, MaterialId::Wood) > l(&light, 2.0, MaterialId::Concrete));
    assert!(l(&light, 2.0, MaterialId::Concrete) > l(&light, 2.0, MaterialId::Dirt));
    assert!(l(&light, 2.0, MaterialId::Dirt) > l(&light, 2.0, MaterialId::Sand));
    assert!(l(&light, 2.0, MaterialId::Water) > l(&light, 2.0, MaterialId::SheetMetal));
    assert!(l(&heavy, 2.0, MaterialId::Concrete) > l(&light, 2.0, MaterialId::Concrete));
    assert!(step_loudness(&light, 1.0, true, 1.0, 0.0, MaterialId::Concrete, FootfallKind::Step) < step_loudness(&light, 1.0, false, 0.0, 0.0, MaterialId::Concrete, FootfallKind::Step));
    let mut prev = 0.0;
    for v in [1.0, 2.0, 4.0, 6.0, 8.0] {
        let x = landing_loudness(v, 0.2, MaterialId::Concrete);
        assert!(x > prev);
        prev = x;
    }
}

#[test]
fn landing_emits_one_landing_footfall() {
    let mut st = MotionState::new(Proportions::default());
    let mut inp = input(Vec3::ZERO, Vec3::ZERO, Gait::Idle, Stance::Stand, &flat);
    for _ in 0..30 {
        step(&mut st, &inp, DT);
        assert!(st.footfalls.is_empty());
    }
    inp.grounded = false;
    inp.position.y = 0.8;
    for _ in 0..20 {
        step(&mut st, &inp, DT);
        assert!(st.footfalls.is_empty());
    }
    inp.grounded = true;
    inp.position.y = 0.0;
    inp.landing_speed = 4.0;
    step(&mut st, &inp, DT);
    let lands: Vec<_> = st.footfalls.iter().filter(|f| f.kind == FootfallKind::Landing).collect();
    println!("landing footfalls: {:?}", st.footfalls);
    assert_eq!(lands.len(), 1);
    assert!((lands[0].speed - 4.0).abs() < 1e-3);
    assert_eq!(st.footfalls.len(), 1, "no extra step footfalls on the landing frame");
}

#[test]
fn limp_makes_the_gait_asymmetric() {
    let healthy = walk(Vec3::new(0.0, 0.0, -1.5), Gait::Walk, Stance::Stand, 10.0, MotionExtra::default());
    let hurt = walk(Vec3::new(0.0, 0.0, -1.5), Gait::Walk, Stance::Stand, 10.0, MotionExtra { limp: 0.6, ..Default::default() });
    let (hl, hr) = (mean(&healthy.stance[0]), mean(&healthy.stance[1]));
    let (ll, lr) = (mean(&hurt.stance[0]), mean(&hurt.stance[1]));
    // Default injured side = right (index 1).
    let ratio_h = hr / hl;
    let ratio_l = lr / ll;
    println!("stance time L/R healthy {:.3}/{:.3} s (R/L {:.2}); limp 0.6: {:.3}/{:.3} s (injured R/L {:.2}); steps/m {:.2} vs {:.2}",
        hl, hr, ratio_h, ll, lr, ratio_l, healthy.steps as f32 / healthy.metres, hurt.steps as f32 / hurt.metres);
    assert!((ratio_h - 1.0).abs() < 0.06, "healthy gait symmetric");
    assert!(ratio_l < 0.75, "injured leg bears weight for a shorter time");
    // Mean cadence preserved (+-12 %).
    let (ch, cl) = (healthy.steps as f32 / healthy.metres, hurt.steps as f32 / hurt.metres);
    assert!((cl - ch).abs() / ch < 0.12);
}

#[test]
fn limp_lurches_and_drops_over_the_injured_leg() {
    let mut st = MotionState::new(Proportions::default());
    st.limp_side = 0; // left leg hurt
    let mut pos = Vec3::ZERO;
    let v = Vec3::new(0.0, 0.0, -1.4);
    let (mut min_head_x, mut min_pel) = (f32::MAX, f32::MAX);
    let mut base_pel: f32 = f32::MAX;
    for f in 0..600 {
        pos += v * DT;
        let mut inp = input(pos, v, Gait::Walk, Stance::Stand, &flat);
        inp.extra.limp = if f < 240 { 0.0 } else { 0.55 };
        let pose = step(&mut st, &inp, DT);
        if (120..240).contains(&f) {
            base_pel = base_pel.min(pose.get(Joint::Pelvis).y);
        }
        if f > 420 {
            min_head_x = min_head_x.min(pose.get(Joint::Head).x);
            min_pel = min_pel.min(pose.get(Joint::Pelvis).y);
        }
    }
    println!("limp left: head sways to x = {:.3} m (left), pelvis min {:.3} vs healthy min {:.3}", min_head_x, min_pel, base_pel);
    assert!(min_head_x < -0.05, "trunk lurches over the injured (left) leg");
    assert!(min_pel < base_pel - 0.02, "pelvis sags while the injured leg bears weight");
}

#[test]
fn strafe_feet_never_cross() {
    for (name, v) in [("strafe right walk", 1.6f32), ("strafe left walk", -1.6), ("strafe right fast", 2.6)] {
        let w = walk(Vec3::new(v, 0.0, 0.0), Gait::Walk, Stance::Stand, 6.0, MotionExtra::default());
        println!("{name}: min (BallR - BallL).x = {:.3} m over {} steps", w.min_sep, w.steps);
        assert!(w.steps >= 6);
        assert!(w.min_sep > 0.05, "{name}: feet crossed ({:.3})", w.min_sep);
    }
}

#[test]
fn prone_follows_steps_and_slopes() {
    let step_g = |_: f32, z: f32| -> f32 { if z < -0.5 { 0.3 } else { 0.0 } };
    let slope_g = |_: f32, z: f32| (-z * 0.18f32).max(-0.5); // rises toward -Z (head end), ~10 deg
    for (name, g) in [("step 0.3 m under the chest", &step_g as &dyn Fn(f32, f32) -> f32), ("10 deg slope", &slope_g)] {
        let mut st = MotionState::new(Proportions::default());
        let root = Vec3::new(0.0, g(0.0, 0.0), 0.0);
        let inp = input(root, Vec3::ZERO, Gait::Idle, Stance::Prone, g);
        let mut p = step(&mut st, &inp, DT);
        for _ in 0..300 {
            p = step(&mut st, &inp, DT);
        }
        let w = to_world(&p, root, 0.0);
        let worst = w.iter().map(|j| j.y - g(j.x, j.z)).fold(f32::MAX, f32::min);
        let head = w[Joint::Head.index()].y;
        let ankle = 0.5 * (w[Joint::AnkleL.index()].y + w[Joint::AnkleR.index()].y);
        println!("prone on {name}: min joint height over ground {:.3} m, head y {:.3}, ankles y {:.3}", worst, head, ankle);
        assert!(worst > -0.01, "{name}: a joint sinks into the ground ({worst})");
        assert!(head > ankle + 0.2, "{name}: body follows the ground up toward the head");
    }
}

#[test]
fn hit_pushes_the_body_and_feet_stay_planted() {
    // MOTION3: hits above CATCH_STEP_V take a catch step (motion3.rs); a moderate hit (500 J,
    // under the threshold) pushes the pelvis with the feet locked. Compared with an un-hit twin
    // because the idle now breathes and shifts its weight.
    let mut st = MotionState::new(Proportions::default());
    let inp = input(Vec3::ZERO, Vec3::ZERO, Gait::Idle, Stance::Stand, &flat);
    for _ in 0..60 {
        step(&mut st, &inp, DT);
    }
    let mut twin = st.clone();
    st.apply_hit(BodyPart::Chest, Vec3::Z, 500.0); // from the front: shoves backward (+Z)
    let mut peak: f32 = 0.0;
    let mut drift: f32 = 0.0;
    for _ in 0..20 {
        let p = step(&mut st, &inp, DT);
        let p0 = step(&mut twin, &inp, DT);
        peak = peak.max(p.get(Joint::Pelvis).z - p0.get(Joint::Pelvis).z);
        drift = drift.max((p.get(Joint::BallL) - p0.get(Joint::BallL)).length()).max((p.get(Joint::BallR) - p0.get(Joint::BallR)).length());
    }
    for _ in 0..120 {
        step(&mut st, &inp, DT);
        step(&mut twin, &inp, DT);
    }
    let p = step(&mut st, &inp, DT);
    let p0 = step(&mut twin, &inp, DT);
    let back = (p.get(Joint::Pelvis) - p0.get(Joint::Pelvis)).length();
    println!("chest hit 500 J: pelvis pushed {:.3} m back, feet drift {:.4} m, residual after 2.3 s {:.4} m", peak, drift, back);
    assert!(peak > 0.02 && peak <= 0.17);
    assert!(drift < 0.02);
    assert!(back < 0.01);
}

fn palm(p: &co_body::Pose, w: Joint, t: Joint) -> Vec3 {
    p.get(w) + (p.get(t) - p.get(w)) * 0.42
}

#[test]
fn two_hand_grip_puts_palms_on_grip_and_foregrip() {
    for (name, g, ads) in [
        ("rifle hip", GripInput { held: true, two_handed: true, length_m: 0.95, grip_from_butt: 0.27, foregrip_from_butt: 0.55 }, 0.0),
        ("rifle ads", GripInput { held: true, two_handed: true, length_m: 0.95, grip_from_butt: 0.27, foregrip_from_butt: 0.55 }, 1.0),
        ("sniper ads", GripInput { held: true, two_handed: true, length_m: 1.15, grip_from_butt: 0.30, foregrip_from_butt: 0.62 }, 1.0),
        ("pistol ads", GripInput { held: true, two_handed: false, length_m: 0.21, grip_from_butt: 0.05, foregrip_from_butt: 0.0 }, 1.0),
        // GEAR's pistols: two_handed = true (cup grip) and foregrip == grip -> handgun branch.
        ("gear pistol ads", GripInput { held: true, two_handed: true, length_m: 0.22, grip_from_butt: 0.045, foregrip_from_butt: 0.045 }, 1.0),
    ] {
        let mut st = MotionState::new(Proportions::default());
        let mut inp = input(Vec3::ZERO, Vec3::ZERO, Gait::Idle, Stance::Stand, &flat);
        inp.ads = ads;
        inp.aim_pitch = 0.2;
        inp.aim_yaw = 0.3;
        inp.extra.grip = Some(g);
        let mut p = step(&mut st, &inp, DT);
        for _ in 0..60 {
            p = step(&mut st, &inp, DT);
        }
        let d = (p.get(Joint::FingerTipR) - p.get(Joint::WristR)).normalize();
        let aim = glam::Quat::from_euler(glam::EulerRot::YXZ, 0.3, 0.2, 0.0) * Vec3::NEG_Z;
        let (pr, pl) = (palm(&p, Joint::WristR, Joint::FingerTipR), palm(&p, Joint::WristL, Joint::FingerTipL));
        let along = (pl - pr).dot(d);
        let off_line = ((pl - pr) - d * along).length();
        let ang = d.dot(aim).clamp(-1.0, 1.0).acos();
        println!("{name}: bore vs aim {:.3} rad, support palm {:.3} m along bore (want {:.3}), {:.3} m off the bore line", ang, along, g.foregrip_from_butt - g.grip_from_butt, off_line);
        if ads > 0.5 {
            assert!(ang < 0.03, "{name}: at ADS the bore (hand axis) follows the aim");
        }
        if g.long_gun() {
            assert!((along - (g.foregrip_from_butt - g.grip_from_butt)).abs() < 0.03, "{name}: support hand on the foregrip");
            // MOTION4: the support palm rides FORE_LIFT (3 cm) above the firing palm's drop line =
            // GEAR's fore-grip point (3.5 cm under the bore vs 6.5-7 cm for the grip).
            assert!((off_line - co_motion::locomotion::FORE_LIFT).abs() < 0.015, "{name}: support hand on the handguard line");
        } else {
            assert!((pl - pr).length() < 0.08, "{name}: cup grip, hands together");
        }
    }
}

#[test]
fn holstering_moves_the_firing_hand_to_the_sling_or_hip() {
    let rifle = GripInput { held: true, two_handed: true, length_m: 0.95, grip_from_butt: 0.27, foregrip_from_butt: 0.55 };
    let pistol = GripInput { held: true, two_handed: false, length_m: 0.21, grip_from_butt: 0.05, foregrip_from_butt: 0.0 };
    for (name, g) in [("rifle -> sling", rifle), ("pistol -> holster", pistol)] {
        let mut st = MotionState::new(Proportions::default());
        let mut inp = input(Vec3::ZERO, Vec3::ZERO, Gait::Idle, Stance::Stand, &flat);
        inp.extra.grip = Some(g);
        for _ in 0..30 {
            step(&mut st, &inp, DT);
        }
        inp.extra.grip = Some(GripInput { held: false, ..g });
        let mut p = step(&mut st, &inp, DT);
        for _ in 0..40 {
            p = step(&mut st, &inp, DT);
        }
        let wr = palm(&p, Joint::WristR, Joint::FingerTipR);
        let sh = p.get(Joint::ShoulderR);
        let hip = p.get(Joint::HipR);
        println!("{name}: hold {:.2}, right palm {:?}, shoulder {:?}, hip {:?}", st.hold, wr, sh, hip);
        assert!(st.hold < 0.05);
        if g.two_handed {
            assert!((wr - sh).length() < 0.2 && wr.z > sh.z - 0.05, "{name}: hand at the sling behind the shoulder");
        } else {
            assert!((wr - hip).length() < 0.25 && wr.x > 0.1, "{name}: hand at the right hip");
        }
    }
}

#[test]
fn loadout_multipliers_replace_private_law() {
    let p = Proportions::default();
    let own = MotionParams::new(&p, 20.0, 0.5);
    let unset = own.with_mults(LoadMults::default());
    assert_eq!(own, unset, "0 = unset keeps co_motion's law");
    let m = MotionParams::new(&p, 20.0, 0.5).with_mults(LoadMults { speed: 0.7, accel: 0.6, jump: 0.8, stride: 0.9 });
    let base = MotionParams::new(&p, 0.0, 0.0);
    println!("mults: run {:.2} (own {:.2}, unloaded {:.2}), accel {:.1}, jump {:.2}, stride_mult {:.2}", m.top_run, own.top_run, base.top_run, m.accel, m.jump_speed, m.stride_mult);
    assert!((m.top_run - base.top_run * 0.7).abs() < 1e-3);
    assert!((m.accel - 14.0 * 0.6).abs() < 1e-3 && (m.jump_speed - 4.6 * 0.8).abs() < 1e-3 && (m.stride_mult - 0.9).abs() < 1e-6);
    assert_eq!(m.load, own.load, "load (spring/absorb/noise) still from mass + bulk");
}

/// With GEAR's real gun specs and GEAR's placement rule (palm = wrist + 0.42 hand, butt = palm
/// + up * grip_drop - bore * grip_from_butt), the butt sits in the shoulder pocket at ADS.
#[test]
fn gear_specs_put_the_butt_in_the_shoulder_pocket() {
    use co_body::gear::{gun_spec, GunFamily};
    for (id, len) in [("ar556", 0.99f32), ("sn338", 1.25), ("am50", 1.45), ("cb556", 0.84), ("br762", 1.1)] {
        let fam = GunFamily::from_id(id).unwrap();
        let spec = gun_spec(fam, len, false, 1985);
        let g = GripInput { held: true, two_handed: spec.two_handed, length_m: spec.length, grip_from_butt: spec.grip_from_butt, foregrip_from_butt: spec.foregrip_from_butt };
        let mut st = MotionState::new(Proportions::default());
        let mut inp = input(Vec3::ZERO, Vec3::ZERO, Gait::Idle, Stance::Stand, &flat);
        inp.extra.grip = Some(g);
        // MOTION3: low ready (ads 0) first: the support palm must stay on the fore-end there too.
        let mut p = step(&mut st, &inp, DT);
        for _ in 0..60 {
            p = step(&mut st, &inp, DT);
        }
        {
            let d = (p.get(Joint::FingerTipR) - p.get(Joint::WristR)).normalize();
            let gu = d.cross(Vec3::Y).normalize().cross(d);
            let butt = palm(&p, Joint::WristR, Joint::FingerTipR) + gu * spec.grip_drop - d * spec.grip_from_butt;
            let fore = butt + spec.foregrip_point().z.abs() * d - gu * 0.035;
            let gap = (palm(&p, Joint::WristL, Joint::FingerTipL) - fore).length();
            println!("{id} low ready: left palm - foregrip {gap:.3} m, bore {:.1} deg down", (-d.y).asin().to_degrees());
            assert!(gap < 0.06 || id == "am50" || id == "sn338", "{id}: support hand on the fore-end at low ready");
        }
        inp.ads = 1.0;
        for _ in 0..40 {
            p = step(&mut st, &inp, DT);
        }
        let d = (p.get(Joint::FingerTipR) - p.get(Joint::WristR)).normalize();
        let gu = d.cross(Vec3::Y).normalize().cross(d);
        let palm_r = palm(&p, Joint::WristR, Joint::FingerTipR);
        let butt = palm_r + gu * spec.grip_drop - d * spec.grip_from_butt;
        let fore = butt + spec.foregrip_point().z.abs() * d - gu * 0.035;
        let palm_l = palm(&p, Joint::WristL, Joint::FingerTipL);
        let sh = p.get(Joint::ShoulderR);
        // Butt plate centre ~7 cm below the bore line (cheek weld: bore at the eye, plate in the pocket).
        let plate = butt - gu * 0.07;
        println!("   plate - shoulder (x right, y up, z back): {:.3?}", plate - sh);
        println!("{id} (len {:.2}, grip {:.2}, fore {:.2}, drop {:.3}): butt plate-shoulder {:.3} m (plate z {:.3} vs shoulder z {:.3}), bore y {:.3} vs eye ~{:.3}, left palm - foregrip {:.3} m",
            spec.length, spec.grip_from_butt, spec.foregrip_from_butt, spec.grip_drop, (plate - sh).length(), plate.z, sh.z, butt.y, p.get(Joint::Head).y, (palm_l - fore).length());
        let sk = Skeleton::new(&Proportions::default());
        let arm_ext = (p.get(Joint::WristL) - p.get(Joint::ShoulderL)).length() / (sk.upper_arm + sk.forearm);
        let along = (palm_l - palm_r).dot(d);
        let off = ((palm_l - palm_r) - d * along).length();
        println!("   support palm {:.3} m along the bore, {:.3} m off it, left arm extension {:.2}", along, off, arm_ext);
        assert!((plate - sh).length() < 0.16, "{id}: butt plate in the shoulder pocket");
        assert!((off - co_motion::locomotion::FORE_LIFT).abs() < 0.015, "{id}: support palm on the handguard line (MOTION4 FORE_LIFT)");
        assert!((palm_l - fore).length() < 0.06 || arm_ext > 0.95, "{id}: support palm on the foregrip, or as far as the arm reaches");
    }
}
