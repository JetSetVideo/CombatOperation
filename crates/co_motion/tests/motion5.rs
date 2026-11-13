//! MOTION5 (wave 4, H1) — weapon handling as the shoulder camera SEES it, on GEAR's real models:
//! two hands on SMGs / short guns in every pose incl. sprint + crouched sneak (support hand on the gun
//! AND not hidden by the torso from the over-the-right-shoulder camera), sprint = trunk lean + knee drive
//! + weapon at port arms in both hands (never missing from the hands), pistols at full extension when
//! aiming (isosceles), rifle butt in the shoulder POCKET at ADS (not mid-chest). `-- --nocapture` prints
//! the matrix.
use co_body::gear::{gun_spec, GunFamily, GunSpec};
use co_body::{Joint, Pose, Proportions};
use co_core::Caliber;
use co_motion::fit::gun_fit;
use co_motion::view::{butt_pocket, view, View, CAM_FAR, CAM_NEAR, CROUCH_DROP};
use co_motion::*;
use glam::Vec3;

const DT: f32 = 1.0 / 60.0;

fn flat(_: f32, _: f32) -> f32 {
    0.0
}

fn weapons() -> Vec<(&'static str, GunSpec)> {
    use GunFamily::*;
    vec![
        ("smg9c", gun_spec(CompactSmg, 0.55, false, 1965)),
        ("smg9s", gun_spec(TubeSmg, 0.62, false, 1950)),
        ("r357", gun_spec(Revolver, 0.28, false, 1955)),
        ("r357s", gun_spec(Revolver, 0.18, false, 1960)),
        ("p765", gun_spec(Pistol, 0.17, false, 1950)),
        ("p9", gun_spec(Pistol, 0.20, false, 1980)),
        ("p22s", gun_spec(Pistol, 0.30, true, 1960)),
        ("ar556", gun_spec(ModernAssault, 0.99, false, 1965)),
        ("ar762", gun_spec(ClassicAssault, 0.88, false, 1955)),
        ("cb556", gun_spec(Carbine, 0.80, false, 1995)),
        ("br762", gun_spec(BattleRifle, 1.05, false, 1950)),
        ("sg12p", gun_spec(PumpShotgun, 1.0, false, 1950)),
        ("sn762", gun_spec(BoltSniper, 1.12, false, 1955)),
    ]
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
    Case { name: "sprint", stance: Stance::Stand, gait: Gait::Sprint, speed: 6.5, ads: 0.0, fire: false },
    Case { name: "sneak-crouch", stance: Stance::Crouch, gait: Gait::Sneak, speed: 1.0, ads: 0.0, fire: false },
    Case { name: "crouch", stance: Stance::Crouch, gait: Gait::Idle, speed: 0.0, ads: 0.0, fire: false },
    Case { name: "ads", stance: Stance::Stand, gait: Gait::Idle, speed: 0.0, ads: 1.0, fire: false },
    Case { name: "fire", stance: Stance::Stand, gait: Gait::Idle, speed: 0.0, ads: 0.0, fire: true },
    Case { name: "crouch-ads", stance: Stance::Crouch, gait: Gait::Idle, speed: 0.0, ads: 1.0, fire: false },
    Case { name: "crouch-fire", stance: Stance::Crouch, gait: Gait::Idle, speed: 0.0, ads: 0.0, fire: true },
];

/// Settle 2.5 s (fire: a shot every 0.5 s, sampled 0.25 s after the last); returns every pose of
/// the last 0.6 s (a full stride at every gait) plus the final state.
fn run(case: Case, spec: &GunSpec) -> (MotionState, Vec<Pose>) {
    let g = grip_of(spec);
    let mut st = MotionState::new(Proportions::default());
    st.set_gun(Some(spec));
    let mut pos = Vec3::ZERO;
    let vel = Vec3::new(0.0, 0.0, -case.speed);
    let frames = (2.5 / DT) as usize;
    let mut poses = Vec::new();
    for f in 0..frames {
        pos += vel * DT;
        let inp = MotionInput {
            position: pos,
            velocity: vel,
            grounded: true,
            stance: case.stance,
            gait: case.gait,
            body_yaw: 0.0,
            aim_yaw: 0.0,
            aim_pitch: 0.0,
            ads: case.ads,
            lean: 0.0,
            jump_charge: 0.0,
            loadout_mass: 8.0,
            loadout_bulk: 0.2,
            landing_speed: 0.0,
            ground: &flat,
            extra: MotionExtra { grip: Some(g), npc: std::env::var("M5_NPC").is_ok(), ..Default::default() },
        };
        if case.fire && f + 15 + 90 >= frames && f + 15 <= frames && (frames - 15 - f) % 30 == 0 {
            st.apply_shot(shot_momentum(Caliber::Nato556));
        }
        let p = step(&mut st, &inp, DT);
        if f + 36 >= frames {
            // Character-local pose relative to the root (cameras are root-relative).
            poses.push(p);
        }
    }
    (st, poses)
}

fn cam_for(c: Case, far: bool) -> Vec3 {
    let base = if far { CAM_FAR } else { CAM_NEAR };
    if c.stance == Stance::Crouch {
        base - Vec3::Y * CROUCH_DROP
    } else {
        base
    }
}

/// Worst (min) view over the sampled poses of the stride.
fn worst_view(poses: &[Pose], spec: &GunSpec, cam: Vec3) -> View {
    let mut w = View { support: f32::MAX, firing: f32::MAX, gun_vis: 1.0 };
    for p in poses {
        let v = view(p, &Proportions::default(), Some(spec), cam);
        w.support = w.support.min(v.support);
        w.firing = w.firing.min(v.firing);
        w.gun_vis = w.gun_vis.min(v.gun_vis);
    }
    w
}

/// Eye relative to the bore line (m): + x = eye right of the bore, + y = eye above it.
fn eye_over_bore(st: &MotionState, p: &Pose) -> (f32, f32) {
    let w = p.get(Joint::WristR);
    let d = (p.get(Joint::FingerTipR) - w).normalize();
    let palm = w + (p.get(Joint::FingerTipR) - w) * 0.42;
    let v = st.eye - palm;
    let vp = v - d * v.dot(d);
    let gr = d.cross(Vec3::Y).normalize();
    let gu = gr.cross(d);
    (vp.dot(gr), vp.dot(gu))
}

fn trunk_lean_deg(p: &Pose) -> f32 {
    let tr = p.get(Joint::Neck) - p.get(Joint::Pelvis);
    (-tr.z).atan2(tr.y).to_degrees()
}

fn arm_ext(st: &MotionState, p: &Pose, s: Joint, w: Joint) -> f32 {
    (p.get(w) - p.get(s)).length() / (st.skel.upper_arm + st.skel.forearm)
}

#[test]
fn h1_matrix() {
    let mut fails = Vec::new();
    let wf = std::env::var("M5_W").unwrap_or_default();
    let cf = std::env::var("M5_C").unwrap_or_default();
    for (wn, spec) in weapons().into_iter().filter(|(n, _)| wf.is_empty() || wf.split(',').any(|x| x == *n)) {
        let handgun = spec.family.is_handgun();
        let short = grip_of(&spec).short_long_gun();
        for c in CASES.into_iter().filter(|c| cf.is_empty() || cf.split(',').any(|x| x == c.name)) {
            let (st, poses) = run(c, &spec);
            let p = poses.last().unwrap();
            let f = gun_fit(p, &Proportions::default(), &spec);
            let mut hg_max = 0.0f32;
            let mut clip_max = 0.0f32;
            for q in &poses {
                let fq = gun_fit(q, &Proportions::default(), &spec);
                hg_max = hg_max.max(fq.hg_gap);
                clip_max = clip_max.max(fq.clip);
            }
            let vn = worst_view(&poses, &spec, cam_for(c, false));
            let vf = worst_view(&poses, &spec, cam_for(c, true));
            let (pk_lat, pk_drop) = butt_pocket(p, &spec);
            let bore = (p.get(Joint::FingerTipR) - p.get(Joint::WristR)).normalize();
            let (eye_dx, eye_dy) = eye_over_bore(&st, p);
            println!(
                "{wn:6} {:12} hg {:4.1} cm clip {:3.1} | support vis near {:+5.1} far {:+5.1} cm | firing {:+5.1} | gun vis {:3.0}%/{:3.0}% | pocket {:+.2} drop {:+5.1} cm eye-bore x {:+5.1} y {:+5.1} | ext R {:.2} L {:.2} | lean {:4.1} | bore up {:+5.1} left {:+5.1} | ads {:.2} sprint {:.2}",
                c.name,
                hg_max * 100.0,
                clip_max * 100.0,
                vn.support * 100.0,
                vf.support * 100.0,
                vn.firing * 100.0,
                vn.gun_vis * 100.0,
                vf.gun_vis * 100.0,
                pk_lat,
                pk_drop * 100.0,
                eye_dx * 100.0,
                eye_dy * 100.0,
                arm_ext(&st, p, Joint::ShoulderR, Joint::WristR),
                arm_ext(&st, p, Joint::ShoulderL, Joint::WristL),
                trunk_lean_deg(p),
                bore.y.asin().to_degrees(),
                (-bore.x).asin().to_degrees(),
                st.pose_ads,
                st.sprint,
            );
            let _ = f;
            if c.name == "idle" {
                println!("{wn:6} fore-end span {:.2} m", spec.foregrip_from_butt - spec.grip_from_butt);
            }
            if std::env::var("M5_ARM").is_ok() {
                let (sl, el, wl) = (p.get(Joint::ShoulderL), p.get(Joint::ElbowL), p.get(Joint::WristL));
                let (pel, ch) = (p.get(Joint::Pelvis), p.get(Joint::Chest));
                println!("{wn:6} {:12} ARM L shoulder {sl:.2?} elbow {el:.2?} wrist {wl:.2?} | pelvis {pel:.2?} chest {ch:.2?}", c.name);
            }
            let low_ready = matches!(c.name, "idle" | "walk" | "run" | "sprint" | "sneak-crouch" | "crouch");
            let mut fail = |m: String| fails.push(format!("{wn} {}: {m}", c.name));
            // Both hands ON the weapon in every pose (incl. sprint: V3 handguns were one-hand carried).
            if hg_max > 0.04 {
                fail(format!("support hand {:.1} cm off the gun", hg_max * 100.0));
            }
            if clip_max > 0.003 {
                fail(format!("weapon {:.1} cm into the body", clip_max * 100.0));
            }
            // Short guns (V3 "one-handed SMG" M0_J3/J4/J5): the support hand reads from the shoulder cam.
            if short && low_ready && (vn.support < -0.03 || vf.support < -0.03) {
                fail(format!("support hand hidden from the shoulder cam ({:.1} / {:.1} cm)", vn.support * 100.0, vf.support * 100.0));
            }
            if short && low_ready && vn.gun_vis < 0.25 {
                fail(format!("gun hidden ({:.0} % visible)", vn.gun_vis * 100.0));
            }
            if c.name == "sprint" {
                // Sprint: lean 10-17 deg (J28 10-15; the test sprints at 6.5 m/s, the game ~2 deg less), weapon never missing from the hands (V3 M4_J4 / M7_J3 "hands empty").
                let lean = trunk_lean_deg(p);
                if !(10.0..=17.0).contains(&lean) {
                    fail(format!("sprint trunk lean {lean:.1} deg"));
                }
                if handgun && vn.gun_vis < 0.25 {
                    fail(format!("handgun hidden at a sprint ({:.0} %)", vn.gun_vis * 100.0));
                }
                if !handgun && !short {
                    // Port arms: muzzle above and outside the support shoulder (reads past the body).
                    let place = co_motion::fit::held_place(p, &spec);
                    let muzzle = place.0 + place.1 * Vec3::new(0.0, 0.0, -spec.length);
                    let sl = p.get(Joint::ShoulderL);
                    let (mc_n, mc_f) = (co_motion::view::point_clear(p, &Proportions::default(), cam_for(c, false), muzzle), co_motion::view::point_clear(p, &Proportions::default(), cam_for(c, true), muzzle));
                    println!("{wn:6} port arms: muzzle {muzzle:.2?} (left shoulder {sl:.2?}, head top {:.2?}) sight clearance near {:+.1} far {:+.1} cm", p.get(Joint::HeadTop), mc_n * 100.0, mc_f * 100.0);
                    if !(muzzle.y > sl.y + 0.12 && muzzle.x < sl.x) {
                        fail(format!("port arms muzzle not past the left shoulder ({:.2},{:.2} vs {:.2},{:.2})", muzzle.x, muzzle.y, sl.x, sl.y));
                    }
                }
            }
            if !handgun && st.pose_ads > 0.9 {
                // Shouldered: butt plate in the pocket (V3 grip_front_2 "butt at mid-chest"), eye over the bore.
                if pk_lat < 0.55 || !(-0.06..=0.10).contains(&pk_drop) {
                    fail(format!("butt not in the shoulder pocket (lateral {pk_lat:.2}, {:.1} cm under the shoulder)", pk_drop * 100.0));
                }
                if eye_dx.abs() > 0.07 {
                    fail(format!("eye {:.1} cm beside the bore", eye_dx * 100.0));
                }
            }
            if handgun && st.pose_ads > 0.9 && arm_ext(&st, p, Joint::ShoulderR, Joint::WristR) < 0.96 {
                fail(format!("isosceles arm not extended ({:.2})", arm_ext(&st, p, Joint::ShoulderR, Joint::WristR)));
            }
        }
    }
    for f in &fails {
        println!("FAIL {f}");
    }
    assert!(fails.is_empty(), "{} H1 failures", fails.len());
}

#[test]
fn cost_of_the_view_probe() {
    // Min over 8 batches (shared machine): the telemetry probe runs every 8th frame in the client.
    let spec = weapons().into_iter().find(|(n, _)| *n == "ar556").unwrap().1;
    let (_, poses) = run(CASES[0], &spec);
    let p = poses.last().unwrap();
    let mut best = f64::MAX;
    for _ in 0..8 {
        let t = std::time::Instant::now();
        for _ in 0..10 {
            std::hint::black_box(view(p, &Proportions::default(), Some(&spec), CAM_NEAR));
        }
        best = best.min(t.elapsed().as_secs_f64() * 1e6 / 10.0);
    }
    println!("COST view probe (ar556): {best:.1} us per call");
}
