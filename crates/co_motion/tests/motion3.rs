//! MOTION3 (wave 2) rules: low ready in the hands at idle/walk, shouldered long gun with cheek
//! weld when firing, pistol isosceles, sprint pose (lean, knee drive, port arms), hit flinch +
//! head snap within 0.1 s, catch step, per-shot body recoil by caliber, weight-shifted idle,
//! grounded ragdolls. Run with `-- --nocapture` for the numbers.
use co_body::{Joint, Pose, Proportions};
use co_core::{BodyPart, Caliber};
use co_motion::*;
use glam::{EulerRot, Quat, Vec3};

const DT: f32 = 1.0 / 60.0;

fn flat(_: f32, _: f32) -> f32 {
    0.0
}

fn input<'a>(pos: Vec3, vel: Vec3, gait: Gait, ground: &'a dyn Fn(f32, f32) -> f32) -> MotionInput<'a> {
    MotionInput {
        position: pos,
        velocity: vel,
        grounded: true,
        stance: Stance::Stand,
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

const RIFLE: GripInput = GripInput { held: true, two_handed: true, length_m: 0.95, grip_from_butt: 0.27, foregrip_from_butt: 0.55 };
/// GEAR's pistols: two_handed (cup grip), foregrip == grip.
const PISTOL: GripInput = GripInput { held: true, two_handed: true, length_m: 0.22, grip_from_butt: 0.045, foregrip_from_butt: 0.045 };

fn palm(p: &Pose, w: Joint, t: Joint) -> Vec3 {
    p.get(w) + (p.get(t) - p.get(w)) * 0.42
}

fn bore(p: &Pose) -> Vec3 {
    (p.get(Joint::FingerTipR) - p.get(Joint::WristR)).normalize()
}

fn deg(a: Vec3, b: Vec3) -> f32 {
    a.normalize().dot(b.normalize()).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Settle an actor standing (or moving at `vel`) for `secs`, return the last pose.
fn settle(st: &mut MotionState, g: Option<GripInput>, vel: Vec3, gait: Gait, ads: f32, secs: f32) -> Pose {
    let mut pos = Vec3::ZERO;
    let mut p = Pose::default();
    for _ in 0..(secs / DT) as usize {
        pos += vel * DT;
        let mut inp = input(pos, vel, gait, &flat);
        inp.ads = ads;
        inp.extra.grip = g;
        p = step(st, &inp, DT);
    }
    p
}

#[test]
fn low_ready_keeps_the_weapon_in_both_hands_at_idle_and_walk() {
    for (name, g) in [("rifle", RIFLE), ("pistol", PISTOL)] {
        for (gait, v) in [(Gait::Idle, 0.0f32), (Gait::Walk, 1.5)] {
            let mut st = MotionState::new(Proportions::default());
            let p = settle(&mut st, Some(g), Vec3::new(0.0, 0.0, -v), gait, 0.0, 2.0);
            let d = bore(&p);
            let down = (-d.y).asin().to_degrees();
            let (pr, pl) = (palm(&p, Joint::WristR, Joint::FingerTipR), palm(&p, Joint::WristL, Joint::FingerTipL));
            let chest = p.get(Joint::Chest);
            let sk = Skeleton::new(&Proportions::default());
            let ext = (p.get(Joint::WristR) - p.get(Joint::ShoulderR)).length() / (sk.upper_arm + sk.forearm);
            println!("{name} {gait:?}: muzzle {down:.1} deg down, right palm {pr:.3?} (chest z {:.3}), hands {:.3} m apart, hold {:.2}, firing arm extension {ext:.2}", chest.z, (pl - pr).length(), st.hold);
            if !g.long_gun() {
                assert!(ext > 0.65, "{name}: pistol low ready, gun arm out, not collapsed ({ext})");
            }
            assert!(st.hold > 0.99, "{name}: weapon held");
            assert!(pr.z < chest.z - 0.10, "{name}: gun hand out in front of the chest");
            if g.long_gun() {
                assert!((20.0..45.0).contains(&down), "{name}: low ready 20-45 deg muzzle-down ({down})");
                let along = (pl - pr).dot(d);
                // MOTION4: support palm FORE_LIFT above the grip line (GEAR's fore-grip point).
                assert!((along - (g.foregrip_from_butt - g.grip_from_butt)).abs() < 0.03 && (((pl - pr) - d * along).length() - co_motion::locomotion::FORE_LIFT).abs() < 0.015, "{name}: support hand on the fore-end");
            } else {
                assert!((25.0..45.0).contains(&down), "{name}: pistol low ready 25-45 deg ({down})");
                let sk = Skeleton::new(&Proportions::default());
                assert!(pr.x > sk.hip_half, "{name}: gun right of the hip line (reads from the shoulder camera)");
                assert!((pl - pr).length() < 0.08, "{name}: two-hand low ready (support hand cups, J10)");
            }
        }
    }
}

#[test]
fn firing_shoulders_the_long_gun_with_a_cheek_weld() {
    let mut st = MotionState::new(Proportions::default());
    settle(&mut st, Some(RIFLE), Vec3::ZERO, Gait::Idle, 0.0, 1.0);
    st.apply_shot(shot_momentum(Caliber::Nato556));
    let p = settle(&mut st, Some(RIFLE), Vec3::ZERO, Gait::Idle, 0.0, 0.3);
    let d = bore(&p);
    let pr = palm(&p, Joint::WristR, Joint::FingerTipR);
    let pl = palm(&p, Joint::WristL, Joint::FingerTipL);
    // Bore point at the butt with GEAR's placement (grip_drop 0.07 for the 5.56 rifles).
    let gu = d.cross(Vec3::Y).normalize().cross(d);
    let butt = pr + gu * 0.07 - d * RIFLE.grip_from_butt;
    let sh = p.get(Joint::ShoulderR);
    let plate = butt - gu * 0.07; // butt plate centre (in the shoulder pocket)
    // Eye: in front of the head centre; distance from the eye to the bore line.
    // Eye: 55 % up the skull (Head = skull base, HeadTop = crown), 9 cm forward (CHAR2's face).
    let head = p.get(Joint::Head);
    let eye = head + (p.get(Joint::HeadTop) - head) * 0.55 + Vec3::new(0.0, 0.0, -0.09);
    let t = (eye - butt).dot(d);
    let off = (eye - (butt + d * t)).length();
    println!("   eye-bore offset {:.3?} (x right, y up)", eye - (butt + d * t));
    let ang = deg(d, Vec3::NEG_Z);
    let along = (pl - pr).dot(d);
    println!("hip fire 5.56 after 0.3 s: pose_ads {:.2}, bore vs aim {ang:.1} deg, butt-shoulder {:.3} m, eye-bore {off:.3} m, support palm {along:.3} m along the bore", st.pose_ads, (plate - sh).length());
    assert!(st.pose_ads > 0.85, "weapon shouldered when firing without ADS");
    assert!(ang < 3.0, "bore on the aim");
    assert!((plate - sh).length() < 0.16, "butt plate in the shoulder pocket");
    // MOTION4: the comb now rests ON the cheek (head capsule contact, tests/motion4.rs) instead of
    // running through the skull: the bore sits ~8 cm right / ~7.5 cm under this midline eye estimate.
    assert!(off < 0.13, "cheek weld: the bore runs just under/beside the eye");
    assert!((along - 0.28).abs() < 0.03, "support hand on the handguard");
    // Back to low ready a while after the last shot (MOTION4: held up 2.5 s after the last shot).
    settle(&mut st, Some(RIFLE), Vec3::ZERO, Gait::Idle, 0.0, 4.0);
    assert!(st.pose_ads < 0.1);
}

#[test]
fn pistol_ads_is_an_isosceles_at_the_eye_line() {
    let mut st = MotionState::new(Proportions::default());
    let p = settle(&mut st, Some(PISTOL), Vec3::ZERO, Gait::Idle, 1.0, 1.5);
    let sk = Skeleton::new(&Proportions::default());
    let ext = |s: Joint, w: Joint| (p.get(w) - p.get(s)).length() / (sk.upper_arm + sk.forearm);
    let (er, el) = (ext(Joint::ShoulderR, Joint::WristR), ext(Joint::ShoulderL, Joint::WristL));
    let pr = palm(&p, Joint::WristR, Joint::FingerTipR);
    let head = p.get(Joint::Head);
    let eye_y = head.y + (p.get(Joint::HeadTop).y - head.y) * 0.55;
    let (elb_r, elb_l) = (p.get(Joint::ElbowR), p.get(Joint::ElbowL));
    println!("pistol ADS: arm extension R {er:.2} L {el:.2}, palm {pr:.3?}, eye y {eye_y:.3}, elbows x {:.3}/{:.3}, bore vs aim {:.2} deg", elb_r.x, elb_l.x, deg(bore(&p), Vec3::NEG_Z));
    assert!(er > 0.85 && el > 0.80, "both arms extended");
    assert!(er < 0.995, "elbows soft, not locked");
    assert!(pr.y > eye_y - 0.13 && pr.y < eye_y, "gun at the eye line (palm just under the sights)");
    assert!(pr.x.abs() < 0.06, "gun centred under the eyes");
    assert!(elb_r.x > 0.05 && elb_l.x < -0.05, "each elbow on its own side: no arm across the chest");
    assert!(deg(bore(&p), Vec3::NEG_Z) < 2.0);
}

/// Trunk lean (pelvis -> neck from vertical) and max thigh elevation over a few strides.
fn gait_shape(g: Option<GripInput>, speed: f32, gait: Gait) -> (f32, f32, Pose) {
    let mut st = MotionState::new(Proportions::default());
    let mut pos = Vec3::ZERO;
    let (mut lean, mut thigh, mut n) = (0.0f32, 0.0f32, 0);
    let mut last = Pose::default();
    for f in 0..300 {
        let v = Vec3::new(0.0, 0.0, -speed) * (f as f32 * DT / 0.5).min(1.0);
        pos += v * DT;
        let mut inp = input(pos, v, gait, &flat);
        inp.extra.grip = g;
        let p = step(&mut st, &inp, DT);
        if f > 120 {
            let t = p.get(Joint::Neck) - p.get(Joint::Pelvis);
            lean += (-t.z).atan2(t.y).to_degrees();
            n += 1;
            for (h, k) in [(Joint::HipL, Joint::KneeL), (Joint::HipR, Joint::KneeR)] {
                let th = p.get(k) - p.get(h);
                thigh = thigh.max((-th.z).atan2(-th.y).to_degrees());
            }
        }
        last = p;
    }
    (lean / n as f32, thigh, last)
}

#[test]
fn sprint_leans_drives_the_knees_and_ports_the_rifle() {
    let (run_lean, run_thigh, _) = gait_shape(Some(RIFLE), 4.0, Gait::Run);
    let (lean, thigh, p) = gait_shape(Some(RIFLE), 6.2, Gait::Sprint);
    let d = bore(&p);
    let (pr, pl) = (palm(&p, Joint::WristR, Joint::FingerTipR), palm(&p, Joint::WristL, Joint::FingerTipL));
    let along = (pl - pr).dot(d);
    println!("run: lean {run_lean:.1} deg, thigh max {run_thigh:.1} deg | sprint: lean {lean:.1} deg, thigh max {thigh:.1} deg, bore {d:.2?} ({:.0} deg off the aim), support palm {along:.3} m along it", deg(d, Vec3::NEG_Z));
    assert!((12.0..22.0).contains(&lean), "sprint trunk lean ~15 deg ({lean})");
    assert!(lean > run_lean + 3.0);
    assert!(thigh > 55.0 && thigh > run_thigh + 8.0, "knee drive ({thigh} vs run {run_thigh})");
    assert!(d.y > 0.3 && d.x < -0.2, "port arms: muzzle up and to the left");
    // MOTION5 (H1): a true port arms lies across the chest (muzzle past the left shoulder, ~75 deg off
    // the aim). GEAR follows MOTION's hand axis at any angle (gear.rs `dir = hand_dir`), so MOTION3's
    // 58 deg "hand-axis window" no longer applies; the muzzle still points forward of the frontal plane.
    assert!(d.y > 0.45 && d.x < -0.5 && d.z < 0.0, "port arms: muzzle up past the left shoulder, forward of the chest plane");
    assert!((along - 0.28).abs() < 0.04, "both hands still on the rifle");
    // Pistol (MOTION5: two-hand low ready at a sprint, was a one-hand carry): muzzle down-forward.
    let (_, _, p) = gait_shape(Some(PISTOL), 6.2, Gait::Sprint);
    let d = bore(&p);
    println!("pistol sprint: bore {d:.2?}");
    assert!(d.y < -0.5 && d.z < -0.5);
}

/// Twin actors: identical history, only `hit` gets the BodyHit. Returns per-frame max joint
/// displacement of `probe` (m) and head-axis angle change (deg) after the hit.
fn twin_hit(part: BodyPart, dir: Vec3, energy: f32, frames: usize, g: Option<GripInput>) -> Vec<(f32, f32, f32)> {
    let mut a = MotionState::new(Proportions::default());
    settle(&mut a, g, Vec3::ZERO, Gait::Idle, 0.0, 1.0);
    let mut b = a.clone();
    b.apply_hit(part, dir, energy);
    let mut out = Vec::new();
    for _ in 0..frames {
        let mut inp = input(Vec3::ZERO, Vec3::ZERO, Gait::Idle, &flat);
        inp.extra.grip = g;
        let pa = step(&mut a, &inp, DT);
        let pb = step(&mut b, &inp, DT);
        let chest = (pb.get(Joint::Chest) - pa.get(Joint::Chest)).length().max((pb.get(Joint::Neck) - pa.get(Joint::Neck)).length());
        let head_ax = |p: &Pose| p.get(Joint::HeadTop) - p.get(Joint::Head);
        let ang = deg(head_ax(&pa), head_ax(&pb));
        let feet = (pb.get(Joint::BallL) - pa.get(Joint::BallL)).length().max((pb.get(Joint::BallR) - pa.get(Joint::BallR)).length());
        out.push((chest, ang, feet));
    }
    out
}

#[test]
fn hit_flinch_and_head_snap_within_100_ms() {
    // 5.56 chest hit from the front (~1700 J): torso thrown back.
    let tr = twin_hit(BodyPart::Chest, Vec3::Z, 1700.0, 90, Some(RIFLE));
    let at = |t: f32| tr[((t / DT).round() as usize).saturating_sub(1)];
    println!("chest 1700 J: chest/neck moved {:.3} m at 50 ms, {:.3} m at 100 ms, head {:.1} deg at 100 ms, {:.3} m at 1.5 s", at(0.05).0, at(0.1).0, at(0.1).1, at(1.5).0);
    assert!(at(0.1).0 > 0.05, "visible flinch by 100 ms");
    assert!(at(1.5).0 < 0.02, "recovers");
    // 9 mm arm hit at range (~350 J): still a visible flinch.
    let tr = twin_hit(BodyPart::UpperArmL, Vec3::new(1.0, 0.0, 0.3), 350.0, 12, Some(PISTOL));
    println!("arm 350 J: chest/neck moved {:.3} m at 100 ms", tr[5].0.max(tr[6].0));
    assert!(tr[5].0.max(tr[6].0) > 0.02);
    // Headshot: head snaps along the shot.
    let tr = twin_hit(BodyPart::Head, Vec3::new(0.3, 0.0, 1.0), 450.0, 90, Some(PISTOL));
    let at = |t: f32| tr[((t / DT).round() as usize).saturating_sub(1)];
    println!("headshot 450 J: head axis {:.1} deg at 50 ms, {:.1} deg at 100 ms, {:.1} deg at 1.5 s", at(0.05).1, at(0.1).1, at(1.5).1);
    assert!(at(0.1).1 > 20.0, "head snap >= 20 deg by 100 ms");
    assert!(at(1.5).1 < 3.0);
}

#[test]
fn heavy_hit_takes_a_catch_step_then_recovers() {
    let tr = twin_hit(BodyPart::Chest, Vec3::Z, 2500.0, 180, Some(RIFLE));
    let peak_feet = tr.iter().take(50).map(|x| x.2).fold(0.0, f32::max);
    let end_feet = tr.last().unwrap().2;
    println!("chest 2500 J: catch step {:.3} m within 0.8 s, foot offset after 3 s {:.3} m", peak_feet, end_feet);
    assert!(peak_feet > 0.10, "a foot steps along the shot");
    assert!(end_feet < 0.06, "and steps back");
    // A light hit keeps the feet planted.
    let tr = twin_hit(BodyPart::Chest, Vec3::Z, 300.0, 60, Some(RIFLE));
    assert!(tr.iter().map(|x| x.2).fold(0.0, f32::max) < 0.01);
}

#[test]
fn per_shot_body_recoil_scales_with_caliber() {
    let mut res = Vec::new();
    for (name, cal, g) in [("9mm", Caliber::Para9, PISTOL), ("5.56", Caliber::Nato556, RIFLE), (".357", Caliber::Magnum357, PISTOL)] {
        let mut a = MotionState::new(Proportions::default());
        settle(&mut a, Some(g), Vec3::ZERO, Gait::Idle, 1.0, 1.0);
        let mut b = a.clone();
        b.apply_shot(shot_momentum(cal));
        a.since_shot = 0.0; // same shouldering, no kick
        let (mut peak, mut t_peak, mut at150, mut rise) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for f in 1..=30 {
            let mut inp = input(Vec3::ZERO, Vec3::ZERO, Gait::Idle, &flat);
            inp.ads = 1.0;
            inp.extra.grip = Some(g);
            let pa = step(&mut a, &inp, DT);
            let pb = step(&mut b, &inp, DT);
            let dsh = (pb.get(Joint::ShoulderR) - pa.get(Joint::ShoulderR)).length() + (pb.get(Joint::HeadTop) - pa.get(Joint::HeadTop)).length();
            if dsh > peak {
                peak = dsh;
                t_peak = f as f32 * DT;
            }
            rise = rise.max(deg(bore(&pa), bore(&pb)));
            if f == 9 {
                at150 = dsh;
            }
        }
        println!("{name}: momentum {:.2} N s, body recoil (shoulder + head) peak {:.3} m at {:.0} ms, {:.0} % left at 150 ms, muzzle rise {rise:.1} deg", shot_momentum(cal), peak, t_peak * 1000.0, at150 / peak * 100.0);
        assert!(t_peak <= 0.07);
        assert!(at150 < 0.5 * peak, "{name}: recovers within ~100-150 ms");
        res.push(peak);
    }
    assert!(res[2] > res[1] && res[1] > res[0], ".357 > 5.56 > 9mm: {res:?}");
}

#[test]
fn bots_idle_with_weight_shift_and_breathing() {
    let mut st = MotionState::new(Proportions::default());
    st.idle_seed = 0.41;
    let mut inp = input(Vec3::ZERO, Vec3::ZERO, Gait::Idle, &flat);
    inp.extra.grip = Some(RIFLE);
    inp.extra.npc = true;
    let p0 = settle(&mut st, Some(RIFLE), Vec3::ZERO, Gait::Idle, 0.0, 0.1);
    let balls = [p0.get(Joint::BallL), p0.get(Joint::BallR)];
    let (mut xmin, mut xmax, mut ymin, mut ymax, mut knee_diff, mut drift) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN, 0.0f32, 0.0f32);
    for f in 0..(20.0 / DT) as usize {
        let p = step(&mut st, &inp, DT);
        if f < 120 {
            continue;
        }
        let pel = p.get(Joint::Pelvis);
        xmin = xmin.min(pel.x);
        xmax = xmax.max(pel.x);
        let ch = p.get(Joint::Neck).y;
        ymin = ymin.min(ch);
        ymax = ymax.max(ch);
        let knee = |h: Joint, k: Joint, a: Joint| deg(p.get(h) - p.get(k), p.get(a) - p.get(k));
        knee_diff = knee_diff.max((knee(Joint::HipL, Joint::KneeL, Joint::AnkleL) - knee(Joint::HipR, Joint::KneeR, Joint::AnkleR)).abs());
        drift = drift.max((p.get(Joint::BallL) - balls[0]).length()).max((p.get(Joint::BallR) - balls[1]).length());
    }
    println!("bot idle 20 s: pelvis sway {:.3} m, neck rise/fall {:.4} m, max knee-angle difference {knee_diff:.1} deg, feet drift {drift:.4} m", xmax - xmin, ymax - ymin);
    assert!(xmax - xmin > 0.06, "weight shifts from leg to leg");
    assert!(ymax - ymin > 0.008, "breathing");
    assert!(knee_diff > 5.0, "free knee bends (contrapposto)");
    assert!(drift < 0.01, "feet stay planted");
    // Aiming freezes it.
    inp.ads = 1.0;
    let (mut a0, mut a1) = (f32::MAX, f32::MIN);
    for f in 0..600 {
        let p = step(&mut st, &inp, DT);
        if f > 180 {
            a0 = a0.min(p.get(Joint::Pelvis).x);
            a1 = a1.max(p.get(Joint::Pelvis).x);
        }
    }
    assert!(a1 - a0 < 0.01, "steady while aiming ({})", a1 - a0);
}

#[test]
fn ragdolls_stay_grounded_for_five_seconds() {
    let sk = Skeleton::new(&Proportions::default());
    for (name, dir, e, ground_y) in [("front chest 1700 J", Vec3::Z, 1700.0f32, 0.0f32), ("side 500 J", Vec3::X, 500.0, 0.0), ("back 3000 J on a deck", -Vec3::Z, 3000.0, 6.2)] {
        let g = move |_: f32, _: f32| ground_y;
        let mut pose = sk.rest_pose();
        // Start from a walking pose too (knees/arms not at rest).
        let mut st = MotionState::new(Proportions::default());
        pose = {
            let p = settle(&mut st, Some(RIFLE), Vec3::new(0.0, 0.0, -1.5), Gait::Walk, 0.0, 1.3);
            if co_body::pose_is_valid(&p) { p } else { pose }
        };
        let world = to_world(&pose, Vec3::new(0.0, ground_y, 0.0), 0.0);
        let mut r = Ragdoll::from_world(&world, Vec3::new(0.0, 0.0, -1.5));
        r.impulse(world[Joint::Chest.index()], ragdoll_dv(dir, e));
        co_motion::ragdoll::go_limp(&mut r, 0.0);
        let (mut grounded_t, mut first_down, mut max_after) = (0.0f32, None, 0.0f32);
        for f in 0..(9.0 / DT) as usize {
            r.step(DT, &g);
            let h = r.pos[Joint::Pelvis.index()].y - ground_y;
            if h < 0.4 {
                grounded_t += DT;
                first_down.get_or_insert(f as f32 * DT);
            } else {
                grounded_t = 0.0;
            }
            if first_down.is_some() {
                max_after = max_after.max(h);
            }
            assert!(r.pos.iter().all(|p| p.y > ground_y - 0.02), "{name}: below the floor");
        }
        println!("{name}: pelvis < 0.4 m from {:.2} s, grounded {grounded_t:.1} s continuously, max pelvis height after {max_after:.3} m, at rest {}", first_down.unwrap_or(-1.0), r.at_rest);
        assert!(first_down.is_some_and(|t| t < 2.0), "{name}: down within 2 s");
        assert!(grounded_t >= 5.0 && max_after < 0.4, "{name}: stays down >= 5 s");
    }
}

#[test]
fn shot_recoil_is_deterministic_and_bounded() {
    // Full-auto 5.56 at 12 rounds/s for 2 s: the stacked recoil stays bounded and recovers.
    let mut st = MotionState::new(Proportions::default());
    settle(&mut st, Some(RIFLE), Vec3::ZERO, Gait::Idle, 1.0, 1.0);
    let mut max_x: f32 = 0.0;
    for f in 0..240 {
        if f < 120 && f % 5 == 0 {
            st.apply_shot(shot_momentum(Caliber::Nato556));
        }
        let mut inp = input(Vec3::ZERO, Vec3::ZERO, Gait::Idle, &flat);
        inp.ads = 1.0;
        inp.extra.grip = Some(RIFLE);
        let p = step(&mut st, &inp, DT);
        assert!(co_body::pose_is_valid(&p));
        max_x = max_x.max(st.recoil.x);
    }
    println!("full auto 5.56: max recoil amplitude {max_x:.2}, final {:.4}", st.recoil.x);
    assert!(max_x < 2.5 && st.recoil.x.abs() < 0.01);
    let _ = Quat::from_euler(EulerRot::YXZ, 0.0, 0.0, 0.0);
}

#[test]
fn ragdoll_draped_over_cover_slides_to_the_floor() {
    // A bot shot beside a 0.8 m trough / sandbag wall falls across it: it must not hang there.
    let sk = Skeleton::new(&Proportions::default());
    for (name, box_h, push) in [("trough 0.8 m", 0.8f32, 2.0f32), ("sandbags 0.7 m", 0.7, 3.0), ("crate 1.0 m", 1.0, 2.5)] {
        let world = to_world(&sk.rest_pose(), Vec3::new(0.0, 0.0, 0.25), 0.0);
        let mut r = Ragdoll::from_world(&world, Vec3::ZERO);
        // Box just behind the body (+Z), the shot throws him back across it.
        r.colliders.push(co_core::Aabb::new(Vec3::new(-1.5, 0.0, 0.45), Vec3::new(1.5, box_h, 1.45)));
        r.impulse(world[Joint::Chest.index()], Vec3::new(0.0, 0.0, push));
        co_motion::ragdoll::go_limp(&mut r, 0.0);
        let support = |p: Vec3| if p.x > -1.5 && p.x < 1.5 && p.z > 0.45 && p.z < 1.45 && p.y >= box_h - 0.05 { box_h } else { 0.0 };
        let (mut grounded, mut t_down) = (0.0f32, None);
        for f in 0..(10.0 / DT) as usize {
            r.step(DT, &flat);
            let pel = r.pos[Joint::Pelvis.index()];
            if pel.y - support(pel) < 0.4 {
                grounded += DT;
                t_down.get_or_insert(f as f32 * DT);
            } else {
                grounded = 0.0;
            }
        }
        let pel = r.pos[Joint::Pelvis.index()];
        println!("{name}: pelvis {pel:.2?} (support {:.2}), down at {t_down:?} s, grounded {grounded:.1} s, at rest {}, bone err {:.2} %", support(pel), r.at_rest, r.max_bone_error() * 100.0);
        assert!(grounded >= 5.0, "{name}: body hangs over the edge (pelvis {:.2} m above its support)", pel.y - support(pel));
        assert!(r.max_bone_error() < 0.03);
    }
}
