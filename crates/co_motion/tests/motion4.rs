//! MOTION4 (wave 3, G2) — weapon handling closure tests on GEAR's REAL models (co_body::gear):
//! both hands on the weapon in every gait/stance (support palm on the fore-grip, second hand on
//! revolvers/pistols and on the compact SMG), muzzle-down low ready while moving, shouldered when
//! firing incl. crouched, no stock/receiver through the cheek, vest or thighs (capsule test on
//! BODY's hit boxes). `-- --nocapture` prints the matrix.
use co_body::gear::{gun_spec, GunFamily, GunSpec};
use co_body::{Joint, Pose, Proportions};
use co_core::Caliber;
use co_motion::fit::{gun_fit, GunFit};
use co_motion::*;
use glam::Vec3;

const DT: f32 = 1.0 / 60.0;

fn flat(_: f32, _: f32) -> f32 {
    0.0
}

/// The weapons the 11 missions hand out (catalogue lengths, co_combat::weapons).
fn weapons() -> Vec<(&'static str, GunSpec)> {
    use GunFamily::*;
    vec![
        ("smg9c", gun_spec(CompactSmg, 0.55, false, 1965)),
        ("r357", gun_spec(Revolver, 0.28, false, 1955)),
        ("p9", gun_spec(Pistol, 0.20, false, 1980)),
        ("p22s", gun_spec(Pistol, 0.30, true, 1960)),
        ("ar556", gun_spec(ModernAssault, 0.99, false, 1965)),
        ("ar762", gun_spec(ClassicAssault, 0.88, false, 1955)),
        ("cb556", gun_spec(Carbine, 0.80, false, 1995)),
        ("smg9s", gun_spec(TubeSmg, 0.62, false, 1950)),
        ("sg12p", gun_spec(PumpShotgun, 1.0, false, 1950)),
        ("sn762", gun_spec(BoltSniper, 1.12, false, 1955)),
    ]
}

/// The model GEAR would draw for this grip (the client hands it to co_motion the same way).
fn spec_for(g: &GripInput) -> Option<GunSpec> {
    weapons().into_iter().map(|(_, s)| s).find(|s| (s.length - g.length_m).abs() < 1e-4 && (s.grip_from_butt - g.grip_from_butt).abs() < 1e-4)
}

fn grip_of(s: &GunSpec) -> GripInput {
    GripInput { held: true, two_handed: s.two_handed, length_m: s.length, grip_from_butt: s.grip_from_butt, foregrip_from_butt: s.foregrip_from_butt }
}

#[derive(Clone, Copy, Debug)]
struct Case {
    name: &'static str,
    stance: Stance,
    gait: Gait,
    speed: f32,
    ads: f32,
    fire: bool,
}

const CASES: [Case; 10] = [
    Case { name: "idle", stance: Stance::Stand, gait: Gait::Idle, speed: 0.0, ads: 0.0, fire: false },
    Case { name: "walk", stance: Stance::Stand, gait: Gait::Walk, speed: 1.5, ads: 0.0, fire: false },
    Case { name: "run", stance: Stance::Stand, gait: Gait::Run, speed: 3.6, ads: 0.0, fire: false },
    Case { name: "sneak-crouch", stance: Stance::Crouch, gait: Gait::Sneak, speed: 1.0, ads: 0.0, fire: false },
    Case { name: "crouch", stance: Stance::Crouch, gait: Gait::Idle, speed: 0.0, ads: 0.0, fire: false },
    Case { name: "ads", stance: Stance::Stand, gait: Gait::Idle, speed: 0.0, ads: 1.0, fire: false },
    Case { name: "fire", stance: Stance::Stand, gait: Gait::Idle, speed: 0.0, ads: 0.0, fire: true },
    Case { name: "crouch-ads", stance: Stance::Crouch, gait: Gait::Idle, speed: 0.0, ads: 1.0, fire: false },
    Case { name: "crouch-fire", stance: Stance::Crouch, gait: Gait::Idle, speed: 0.0, ads: 0.0, fire: true },
    Case { name: "walk-ads", stance: Stance::Stand, gait: Gait::Walk, speed: 1.5, ads: 1.0, fire: false },
];

/// Settle the case for 2.5 s (firing cases: a shot every 0.5 s for the last 1.5 s, sample 0.25 s
/// after the last one = between two shots, the frame a reel catches most often).
fn run(case: Case, g: GripInput, pitch: f32) -> (MotionState, Pose) {
    run_full(case, g, pitch, 0.0, 0.25)
}

fn run_gap(case: Case, g: GripInput, pitch: f32, gap: f32) -> (MotionState, Pose) {
    run_full(case, g, pitch, 0.0, gap)
}

/// Same, aiming `yaw` rad off the body yaw, sampled `gap` s after the last shot.
fn run_full(case: Case, g: GripInput, pitch: f32, yaw: f32, gap: f32) -> (MotionState, Pose) {
    run_body(Proportions::default(), false, case, g, pitch, yaw, gap)
}

fn run_body(body: Proportions, npc: bool, case: Case, g: GripInput, pitch: f32, yaw: f32, gap: f32) -> (MotionState, Pose) {
    let mut st = MotionState::new(body);
    st.set_gun(spec_for(&g).as_ref());
    let mut pos = Vec3::ZERO;
    let vel = Vec3::new(0.0, 0.0, -case.speed);
    let mut p = Pose::default();
    let frames = (2.5 / DT) as usize;
    for f in 0..frames {
        pos += vel * DT;
        let inp = MotionInput {
            position: pos,
            velocity: vel,
            grounded: true,
            stance: case.stance,
            gait: case.gait,
            body_yaw: 0.0,
            aim_yaw: yaw,
            aim_pitch: pitch,
            ads: case.ads,
            lean: 0.0,
            jump_charge: 0.0,
            loadout_mass: 8.0,
            loadout_bulk: 0.2,
            landing_speed: 0.0,
            ground: &flat,
            extra: MotionExtra { grip: Some(g), npc, ..Default::default() },
        };
        let gapf = (gap / DT) as usize;
        if case.fire && f + gapf + 90 >= frames && f + gapf <= frames && (frames - gapf - f) % 30 == 0 {
            st.apply_shot(shot_momentum(Caliber::Nato556));
        }
        p = step(&mut st, &inp, DT);
    }
    (st, p)
}

fn bore_down(p: &Pose) -> f32 {
    let d = (p.get(Joint::FingerTipR) - p.get(Joint::WristR)).normalize();
    (-d.y).asin().to_degrees()
}

fn matrix(pitch: f32, yaw: f32, gap: f32) -> Vec<(&'static str, &'static str, GunSpec, MotionState, Pose, GunFit)> {
    let mut out = Vec::new();
    for (wn, spec) in weapons() {
        for c in CASES {
            let (st, p) = run_full(c, grip_of(&spec), pitch, yaw, gap);
            let fit = gun_fit(&p, &Proportions::default(), &spec);
            out.push((wn, c.name, spec.clone(), st, p, fit));
        }
    }
    out
}

#[test]
fn g2_weapon_fit_matrix() {
    let mut fails = Vec::new();
    // Level / aiming down / turned 0.6 rad off the body (twist) / at the recoil peak (33 ms).
    for (pitch, yaw, gap) in [(0.0f32, 0.0f32, 0.25f32), (-0.25, 0.0, 0.25), (0.1, 0.6, 0.25), (0.0, -0.5, 0.25), (0.0, 0.0, 0.033)] {
        for (wn, cn, spec, st, p, f) in matrix(pitch, yaw, gap) {
            let handgun = spec.family.is_handgun();
            println!(
                "{wn:6} {cn:12} pitch {pitch:+.2} yaw {yaw:+.1} gap {gap:.2}: pen {:5.1} cm ({:?}) clip {:4.1} | fore gap {:4.1} hg {:4.1} cm | butt contact {:5.1} cm | bore {:5.1} deg down | pose_ads {:.2} hold {:.2} push {:.1} cm",
                f.pen * 100.0,
                f.pen_part,
                f.clip * 100.0,
                f.fore_gap * 100.0,
                f.hg_gap * 100.0,
                f.butt_contact * 100.0,
                bore_down(&p),
                st.pose_ads,
                st.hold,
                st.gun_push.length() * 100.0
            );
            if f.clip > 0.003 {
                fails.push(format!("{wn} {cn} {pitch} {yaw} {gap}: clip {:.1} cm into {:?}", f.clip * 100.0, f.pen_part));
            }
            if f.hg_gap > 0.04 {
                fails.push(format!("{wn} {cn} {pitch} {yaw} {gap}: support hand {:.1} cm off the handguard", f.hg_gap * 100.0));
            }
            let shouldered = st.pose_ads > 0.9;
            if shouldered && !handgun && spec.family != GunFamily::DoubleShotgun && f.butt_contact > 0.05 {
                fails.push(format!("{wn} {cn} {pitch} {yaw} {gap}: butt {:.1} cm off the shoulder pocket while shouldered", f.butt_contact * 100.0));
            }
        }
    }
    for f in &fails {
        println!("FAIL {f}");
    }
    assert!(fails.is_empty(), "{} G2 failures", fails.len());
}

/// Wave 6 (A2, BODY's finding 2): the same 500 cases and the same limits on the three soldier bodies, as the player's exact
/// clearance places the gun and as the guards' cheap one does.
#[test]
fn rifles_fit_the_three_bodies() {
    use co_body::bodies::{soldier, Morph};
    let mut all = Vec::new();
    for (bn, m) in [("LEAN", Morph::Lean), ("STOCKY", Morph::Stocky), ("BIG", Morph::Big)] {
        let body = soldier(m, co_body::Sex::Male, 1.0);
        for npc in [false, true] {
            let mut fails6: Vec<String> = Vec::new();
            let (mut n, mut worst) = ([0u32; 3], [0.0f32; 3]);
            let mut most = [String::new(), String::new(), String::new()];
            for (pitch, yaw, gap) in [(0.0f32, 0.0f32, 0.25f32), (-0.25, 0.0, 0.25), (0.1, 0.6, 0.25), (0.0, -0.5, 0.25), (0.0, 0.0, 0.033)] {
                for (wn, spec) in weapons() {
                    for c in CASES {
                        let (st, p) = run_body(body, npc, c, grip_of(&spec), pitch, yaw, gap);
                        let f = gun_fit(&p, &body, &spec);
                        let rifle = st.pose_ads > 0.9 && !spec.family.is_handgun() && spec.family != GunFamily::DoubleShotgun;
                        for (i, (v, limit)) in [(if rifle { f.butt_contact } else { 0.0 }, 0.05), (f.hg_gap, 0.04), (f.clip, 0.003)].into_iter().enumerate() {
                            n[i] += (v > limit) as u32;
                            if v > limit { fails6.push(format!("{i} {wn} {} {pitch} {yaw} {gap} {:.1}", c.name, v * 100.0)); }
                            if v > worst[i] {
                                worst[i] = v;
                                most[i] = format!("{wn} {} {pitch} {yaw} {gap} {:?}", c.name, f.pen_part);
                            }
                        }
                    }
                }
            }
            if std::env::var("M7_T").is_ok() { println!("{fails6:#?}"); }
            println!("{bn:6} npc {npc:5}: butt off {} (worst {:.1} cm, {}) | hand off {} ({:.1} cm, {}) | clip {} ({:.1} cm, {})", n[0], worst[0] * 100.0, most[0], n[1], worst[1] * 100.0, most[1], n[2], worst[2] * 100.0, most[2]);
            all.push((bn, npc, n));
        }
    }
    assert!(all.iter().all(|a| a.2 == [0; 3]), "{all:?}");
}

#[test]
fn firing_keeps_the_weapon_up_between_shots() {
    // J20/J18: a reel frame between two aimed shots must show the shouldered rifle / isosceles
    // pistol, also crouched (V2 M6_J6 caught the revolver back at low ready 0.6 s after a shot).
    for (wn, spec) in weapons() {
        for c in [CASES[6], CASES[8]] {
            let (st, _) = run_gap(c, grip_of(&spec), 0.0, 1.5);
            println!("{wn:6} {}: pose_ads {:.2} 1.5 s after the last of 4 shots", c.name, st.pose_ads);
            assert!(st.pose_ads > 0.95, "{wn} {}: weapon raised between shots ({})", c.name, st.pose_ads);
        }
    }
}

#[test]
fn low_ready_muzzle_down_both_hands_while_moving() {
    for (wn, spec) in weapons() {
        for c in [CASES[0], CASES[1], CASES[2], CASES[3], CASES[4]] {
            let (st, p) = run(c, grip_of(&spec), 0.0);
            let down = bore_down(&p);
            let f = gun_fit(&p, &Proportions::default(), &spec);
            assert!(st.hold > 0.99 && st.pose_ads < 0.05, "{wn} {}: held at low ready", c.name);
            assert!((20.0..50.0).contains(&down), "{wn} {}: muzzle down 20-50 deg ({down:.1})", c.name);
            assert!(f.hg_gap < 0.04, "{wn} {}: both hands on ({:.1} cm)", c.name, f.hg_gap * 100.0);
        }
    }
}


#[test]
fn cost_of_clearance_and_fit() {
    // Min over 8 batches (the machine is shared with 9 sibling lanes: the min is the clean cost).
    use std::time::Instant;
    for (wn, spec) in weapons().into_iter().filter(|(n, _)| *n == "ar556" || *n == "smg9c" || *n == "r357") {
        let g = grip_of(&spec);
        for (label, with_gun) in [("no model", false), ("model", true)] {
            let mut st = MotionState::new(Proportions::default());
            if with_gun {
                st.set_gun(Some(&spec));
            }
            let mut p = Pose::default();
            let (mut step_us, mut fit_us) = (f64::MAX, f64::MAX);
            let mut f = 0usize;
            for _ in 0..8 {
                let t0 = Instant::now();
                for _ in 0..60 {
                    f += 1;
                    let inp = MotionInput { position: Vec3::ZERO, velocity: Vec3::ZERO, grounded: true, stance: Stance::Stand, gait: Gait::Idle, body_yaw: 0.0, aim_yaw: 0.0, aim_pitch: 0.0, ads: if f % 120 > 60 { 1.0 } else { 0.0 }, lean: 0.0, jump_charge: 0.0, loadout_mass: 8.0, loadout_bulk: 0.2, landing_speed: 0.0, ground: &flat, extra: MotionExtra { grip: Some(g), ..Default::default() } };
                    p = step(&mut st, &inp, DT);
                }
                step_us = step_us.min(t0.elapsed().as_secs_f64() * 1e6 / 60.0);
                let pts = co_motion::fit::spec_points(&spec);
                let t1 = Instant::now();
                for _ in 0..20 {
                    std::hint::black_box(co_motion::fit::gun_fit_pts(&p, &Proportions::default(), &spec, &pts));
                }
                fit_us = fit_us.min(t1.elapsed().as_secs_f64() * 1e6 / 20.0);
            }
            println!("COST {wn} {label}: step {step_us:.1} us, gun_fit {fit_us:.1} us, model points {}", st.gun_pts.len());
        }
    }
}

/// Bot vs player twin: a 9 mm chest hit (350 J, from the front) must read in the main view on a
/// bot at 15-45 m: neck thrown >= 12 cm within 0.2 s, still >= 6 cm at 0.35 s, a half step back.
#[test]
fn bot_hit_reaction_reads_in_the_main_view() {
    let g = grip_of(&weapons()[0].1);
    let mk = |npc: bool| {
        let mut st = MotionState::new(Proportions::default());
        let mut p = Pose::default();
        for _ in 0..90 {
            let inp = MotionInput { position: Vec3::ZERO, velocity: Vec3::ZERO, grounded: true, stance: Stance::Stand, gait: Gait::Idle, body_yaw: 0.0, aim_yaw: 0.0, aim_pitch: 0.0, ads: 0.0, lean: 0.0, jump_charge: 0.0, loadout_mass: 8.0, loadout_bulk: 0.2, landing_speed: 0.0, ground: &flat, extra: MotionExtra { grip: Some(g), npc, ..Default::default() } };
            p = step(&mut st, &inp, DT);
        }
        (st, p)
    };
    for npc in [false, true] {
        let (mut a, _) = mk(npc);
        let mut b = a.clone();
        b.apply_hit(co_core::BodyPart::Chest, Vec3::new(0.0, 0.0, 1.0), 350.0);
        let (mut at15, mut at35, mut foot) = (0.0f32, 0.0f32, 0.0f32);
        for f in 1..=36 {
            let inp = |npc| MotionInput { position: Vec3::ZERO, velocity: Vec3::ZERO, grounded: true, stance: Stance::Stand, gait: Gait::Idle, body_yaw: 0.0, aim_yaw: 0.0, aim_pitch: 0.0, ads: 0.0, lean: 0.0, jump_charge: 0.0, loadout_mass: 8.0, loadout_bulk: 0.2, landing_speed: 0.0, ground: &flat, extra: MotionExtra { grip: Some(g), npc, ..Default::default() } };
            let pa = step(&mut a, &inp(npc), DT);
            let pb = step(&mut b, &inp(npc), DT);
            let dn = (pb.get(Joint::Neck) - pa.get(Joint::Neck)).length();
            foot = foot.max((pb.get(Joint::BallL) - pa.get(Joint::BallL)).length().max((pb.get(Joint::BallR) - pa.get(Joint::BallR)).length()));
            if f <= 12 {
                at15 = at15.max(dn);
            }
            if f == 21 {
                at35 = dn;
            }
        }
        println!("{}: 9 mm chest hit -> neck {:.3} m (<= 0.2 s), {:.3} m at 0.35 s, foot step {:.3} m", if npc { "bot" } else { "player" }, at15, at35, foot);
        if npc {
            assert!(at15 >= 0.12 && at35 >= 0.06 && foot >= 0.08, "bot hit reaction readable");
        }
    }
}
