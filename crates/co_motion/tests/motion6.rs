//! MOTION6 (wave 5b): B2 pickup + swap, B3 reload per weapon class, C1 kick — on GEAR's real models.
//! Reloads: the firing palm never leaves the grip (GEAR places the gun from it), the support hand REACHES
//! every work point (magazine well, slide / handle / bolt, loading port, belt pouch) within a few cm at
//! its key frames, the gun never clips the body more than the MOTION4 allowance, cues come in order at
//! the published times and the reload ends on COMBAT's clock; shotgun shell-by-shell is interruptible.
//! Kick: foot ahead at hip-ish height at the contact frame, inside the published hit volume. Pickup:
//! support palm at a floor item. Swap: firing hand at the carry spot when GEAR hands the gun over.
//! `cargo test -p co_motion --test motion6 -- --nocapture` prints the tables.
use co_body::gear::{gun_spec, GunFamily, GunSpec};
use co_body::{Joint, Pose, Proportions};
use co_motion::action::*;
use co_motion::fit::gun_fit;
use co_motion::*;
use glam::Vec3;

const DT: f32 = 1.0 / 60.0;

fn flat(_: f32, _: f32) -> f32 {
    0.0
}

/// (catalogue id, model, COMBAT reload_s, magazine, manual action).
fn weapons() -> Vec<(&'static str, GunSpec, f32, u32, bool)> {
    use GunFamily::*;
    // reload_s = 1.1 + 0.6 bulk (+ 0.35 mag for manual tube shotguns), bulk = (len - 0.15)/1.3 + mass/40.
    let rs = |len: f32, mass: f32, extra: f32| 1.1 + 0.6 * ((len - 0.15) / 1.3 + mass / 40.0).clamp(0.0, 1.0) + extra;
    vec![
        ("p9", gun_spec(Pistol, 0.20, false, 1980), rs(0.20, 0.95, 0.0), 15, false),
        ("r357", gun_spec(Revolver, 0.28, false, 1955), rs(0.28, 1.2, 0.0), 6, false),
        ("smg9c", gun_spec(CompactSmg, 0.55, false, 1965), rs(0.55, 2.6, 0.0), 30, false),
        ("smg9s", gun_spec(TubeSmg, 0.62, false, 1950), rs(0.62, 3.6, 0.0), 32, false),
        ("ar556", gun_spec(ModernAssault, 0.99, false, 1965), rs(0.99, 3.4, 0.0), 30, false),
        ("ar762", gun_spec(ClassicAssault, 0.88, false, 1955), rs(0.88, 3.9, 0.0), 30, false),
        ("br762", gun_spec(BattleRifle, 1.05, false, 1950), rs(1.05, 4.4, 0.0), 20, false),
        ("sn762", gun_spec(BoltSniper, 1.12, false, 1955), rs(1.12, 5.0, 0.0), 5, true),
        ("sg12p", gun_spec(PumpShotgun, 1.0, false, 1950), rs(1.0, 3.6, 0.35 * 6.0), 6, true),
        ("sg12d", gun_spec(DoubleShotgun, 0.65, false, 1950), rs(0.65, 2.7, 0.0), 2, false),
        // 40 mm break-action launcher (ARMS catalogue id gl40, CHAR5 GunFamily::Launcher model).
        ("gl40", gun_spec(Launcher, 0.73, false, 1961), rs(0.73, 2.7, 0.0), 1, true),
    ]
}

fn grip_of(s: &GunSpec) -> GripInput {
    GripInput { held: true, two_handed: s.two_handed, length_m: s.length, grip_from_butt: s.grip_from_butt, foregrip_from_butt: s.foregrip_from_butt }
}

fn input<'a>(g: GripInput, stance: Stance, ground: &'a dyn Fn(f32, f32) -> f32) -> MotionInput<'a> {
    MotionInput {
        position: Vec3::ZERO,
        velocity: Vec3::ZERO,
        grounded: true,
        stance,
        gait: Gait::Idle,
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
        extra: MotionExtra { grip: Some(g), ..Default::default() },
    }
}

fn settle(spec: &GunSpec, stance: Stance) -> MotionState {
    let mut st = MotionState::new(Proportions::default());
    st.set_gun(Some(spec));
    let g = grip_of(spec);
    for _ in 0..90 {
        step(&mut st, &input(g, stance, &flat), DT);
    }
    st
}

fn palm(p: &Pose, w: Joint, t: Joint) -> Vec3 {
    p.get(w) + (p.get(t) - p.get(w)) * 0.42
}

#[derive(Default, Debug)]
struct ReloadStats {
    /// Max support-palm miss of its target while an action drives it (reach), cm.
    reach_max_cm: f32,
    /// Max support-palm distance to the WORK POINT (unsmoothed key target) at the on-gun cue frames (MagIn, Rack,
    /// ShellIn, BreakClose, CylIn, BoltClose), cm.
    on_gun_max_cm: f32,
    /// Firing palm drift from where the grip would be without the reload's tilt/pull (sanity: stays on grip), cm.
    right_dev_max_cm: f32,
    clip_max_cm: f32,
    cues: Vec<(Cue, f32)>,
    end_s: f32,
    mag_drop_y: Option<f32>,
}

fn run_reload(spec: &GunSpec, plan: ReloadPlan, stance: Stance, interrupt_at: Option<f32>) -> ReloadStats {
    let mut st = settle(spec, stance);
    let g = grip_of(spec);
    assert!(st.action.start_reload(plan));
    let mut out = ReloadStats::default();
    let mut t = 0.0;
    while st.action.reload.is_some() && t < 8.0 {
        if let Some(at) = interrupt_at {
            if t >= at && t - DT < at {
                st.action.interrupt_reload();
            }
        }
        let p = step(&mut st, &input(g, stance, &flat), DT);
        t += DT;
        let o = st.action_out;
        if o.left_active && t > 0.06 {
            out.reach_max_cm = out.reach_max_cm.max((o.left_palm - o.left_target).length() * 100.0);
        }
        // The firing palm IS the held palm (the gun rides it): its distance to the posed wrist+0.42 hand.
        out.right_dev_max_cm = out.right_dev_max_cm.max((palm(&p, Joint::WristR, Joint::FingerTipR) - o.right_palm).length() * 100.0);
        let f = gun_fit(&p, &st.props, spec);
        if f.clip * 100.0 > out.clip_max_cm && std::env::var("M6_CLIP").is_ok() {
            println!("  clip {:.1} cm part {:?} at {t:.2}s", f.clip * 100.0, f.pen_part);
        }
        out.clip_max_cm = out.clip_max_cm.max(f.clip * 100.0);
        for (c, at) in st.action_cues.iter() {
            out.cues.push((*c, t));
            if matches!(c, Cue::MagIn | Cue::Rack | Cue::ShellIn | Cue::BreakClose | Cue::CylIn | Cue::BoltClose) {
                out.on_gun_max_cm = out.on_gun_max_cm.max((o.left_palm - o.left_key).length() * 100.0);
            }
            if *c == Cue::MagDrop {
                out.mag_drop_y = Some(at.y);
            }
        }
    }
    out.end_s = t;
    out
}

#[test]
fn classes_cover_the_catalogue_and_the_launcher() {
    let want = [
        ("p9", ReloadClass::PistolMag),
        ("r357", ReloadClass::RevolverSpeedLoader),
        ("smg9c", ReloadClass::SmgMag),
        ("ar556", ReloadClass::RifleMag),
        ("am50", ReloadClass::RifleMag),
        ("sn762", ReloadClass::BoltAction),
        ("sg12p", ReloadClass::ShotgunShells),
        ("sg12d", ReloadClass::BreakAction),
        ("m79", ReloadClass::BreakAction),
        ("gl40", ReloadClass::BreakAction),
    ];
    for (id, c) in want {
        assert_eq!(ReloadClass::classify(id, "", 0.7, 5, false), c, "{id}");
    }
    assert_eq!(ReloadClass::classify("x", "40mm grenade launcher", 0.7, 1, true), ReloadClass::BreakAction);
    let all: std::collections::HashSet<_> = ReloadClass::ALL.iter().map(|c| c.code()).collect();
    assert_eq!(all.len(), 7);
}

#[test]
fn reload_per_class_keeps_hands_on_the_work() {
    println!("{:<7} {:<22} {:>5} {:>6} {:>7} {:>7} {:>6} {:>6}  cues", "weapon", "class", "plan", "end", "reach", "on-gun", "rdev", "clip");
    for (id, spec, reload_s, mag, manual) in weapons() {
        let class = ReloadClass::classify(id, "", spec.length, mag, manual);
        let need = if class.shell_by_shell() { mag.min(4) } else { mag };
        let plan = ReloadPlan::new(class, reload_s, need);
        for stance in [Stance::Stand, Stance::Crouch] {
            let r = run_reload(&spec, plan, stance, None);
            let cues: Vec<String> = r.cues.iter().map(|(c, t)| format!("{c:?}@{t:.2}")).collect();
            println!(
                "{:<7} {:<22} {:>5.2} {:>6.2} {:>6.1}c {:>6.1}c {:>5.1}c {:>5.1}c  {}",
                id,
                format!("{}{}", class.name(), if stance == Stance::Crouch { "/c" } else { "" }),
                plan.length(),
                r.end_s,
                r.reach_max_cm,
                r.on_gun_max_cm,
                r.right_dev_max_cm,
                r.clip_max_cm,
                cues.join(" ")
            );
            // Ends on COMBAT's clock (one frame of slack), shell classes on their own plan.
            assert!((r.end_s - plan.length()).abs() <= DT * 1.5, "{id} end {} vs plan {}", r.end_s, plan.length());
            if !class.shell_by_shell() {
                assert!((plan.length() - reload_s).abs() < 1e-4, "{id}: mag-class plan must equal COMBAT reload_s");
            }
            assert!(r.right_dev_max_cm < 0.5, "{id}: firing palm left the grip ({:.2} cm)", r.right_dev_max_cm);
            assert!(r.on_gun_max_cm <= 4.0, "{id} {:?}: support hand misses the gun at a work cue by {:.1} cm", stance, r.on_gun_max_cm);
            assert!(r.reach_max_cm <= 9.0, "{id} {:?}: support hand out of reach by {:.1} cm", stance, r.reach_max_cm);
            assert!(r.clip_max_cm <= 3.0, "{id} {:?}: gun clips the body {:.1} cm during the reload", stance, r.clip_max_cm);
            // Cue order + completeness.
            let names: Vec<Cue> = r.cues.iter().map(|c| c.0).collect();
            assert_eq!(names.last(), Some(&Cue::ReloadDone), "{id}");
            if class.drops_mag() {
                let i_drop = names.iter().position(|c| *c == Cue::MagDrop).expect("MagDrop");
                let i_in = names.iter().position(|c| *c == Cue::MagIn).expect("MagIn");
                if class == ReloadClass::RevolverSpeedLoader {
                    assert!(i_in < i_drop, "{id}: speed-loader drops after the rounds are in");
                } else {
                    assert!(i_drop < i_in, "{id}: old magazine drops before the new one goes in");
                }
                let y = r.mag_drop_y.unwrap();
                assert!(y > 0.5 && y < 1.6, "{id}: magazine drop point at {y:.2} m");
            }
            if class.shell_by_shell() {
                assert_eq!(names.iter().filter(|c| **c == Cue::ShellIn).count() as u32, need, "{id}");
            }
            if class == ReloadClass::BreakAction {
                let o = names.iter().position(|c| *c == Cue::BreakOpen).unwrap();
                let s = names.iter().position(|c| *c == Cue::ShellIn).unwrap();
                let c = names.iter().position(|c| *c == Cue::BreakClose).unwrap();
                assert!(o < s && s < c, "{id}");
            }
        }
    }
}

#[test]
fn shotgun_reload_is_interruptible() {
    let (_, spec, rs, _, _) = weapons().into_iter().find(|w| w.0 == "sg12p").unwrap();
    let plan = ReloadPlan::new(ReloadClass::ShotgunShells, rs, 5);
    let full = run_reload(&spec, plan, Stance::Stand, None);
    let cut_at = plan.pre + plan.shell_s * 2.3;
    let cut = run_reload(&spec, plan, Stance::Stand, Some(cut_at));
    let shells = cut.cues.iter().filter(|c| c.0 == Cue::ShellIn).count();
    let rack = cut.cues.iter().find(|c| c.0 == Cue::Rack).map(|c| c.1).unwrap();
    println!("full {:.2}s (5 shells) | interrupted at {:.2}s: {} shells, rack at {:.2}s, done {:.2}s (exit {:.2}s)", full.end_s, cut_at, shells, rack, cut.end_s, cut.end_s - cut_at);
    assert_eq!(shells, 2);
    assert!(cut.end_s - cut_at <= plan.post + 0.05, "exit after interrupt {:.2}s", cut.end_s - cut_at);
    assert!(cut.end_s < full.end_s - 0.5);
    // (the post-interrupt transit to the pump is a fast 33 ms-smoothed jump of the target)
    assert!(cut.reach_max_cm <= 12.0, "{}", cut.reach_max_cm);
    // Magazine classes cannot be interrupted.
    let mut d = Driver::default();
    d.start_reload(ReloadPlan::new(ReloadClass::RifleMag, 1.6, 30));
    let mut v = Vec::new();
    d.advance(0.3, &mut v);
    assert!(!d.interrupt_reload());
}

#[test]
fn kick_reaches_forward_at_contact_inside_the_hit_volume() {
    let (_, spec, ..) = weapons().into_iter().find(|w| w.0 == "ar556").unwrap();
    let mut st = settle(&spec, Stance::Stand);
    let g = grip_of(&spec);
    assert!(st.action.start_kick());
    assert!(!st.action.start_kick(), "cooldown");
    let (mut t, mut contact) = (0.0, None);
    let mut peak_fwd = 0.0f32;
    let mut lowest_left = f32::MAX;
    while t < KICK_TOTAL + 0.3 {
        let p = step(&mut st, &input(g, Stance::Stand, &flat), DT);
        t += DT;
        peak_fwd = peak_fwd.max(-p.get(Joint::BallR).z);
        lowest_left = lowest_left.min(p.get(Joint::BallL).y.min(p.get(Joint::HeelL).y));
        for (c, at) in st.action_cues.iter() {
            if *c == Cue::KickContact {
                contact = Some((t, *at, p.get(Joint::AnkleR), p.get(Joint::KneeR)));
            }
        }
    }
    let (tc, ball, ankle, knee) = contact.expect("contact cue");
    let centre = Vec3::new(0.0, KICK_HEIGHT, -KICK_REACH);
    println!("contact {tc:.3}s ball {ball:.2} ankle {ankle:.2} knee {knee:.2}  dist to volume centre {:.2} m (r {KICK_RADIUS}) peak fwd {peak_fwd:.2}", (ball - centre).length());
    assert!((tc - KICK_CONTACT).abs() <= DT * 1.5);
    assert!(-ball.z > 0.55 && ball.y > 0.35 && ball.y < 0.95, "foot ahead at kick height: {ball}");
    assert!((ball - centre).length() < KICK_RADIUS, "contact foot inside the hit volume");
    assert!(lowest_left > -0.02, "support foot stays on the ground");
    // Recovered: the leg is back on its planted foot.
    let p = step(&mut st, &input(g, Stance::Stand, &flat), DT);
    assert!(p.get(Joint::BallR).y < 0.06 && -p.get(Joint::BallR).z < 0.3, "{}", p.get(Joint::BallR));
    // Cooldown elapses.
    let mut v = Vec::new();
    st.action.advance(KICK_COOLDOWN, &mut v);
    assert!(st.action.start_kick());
}

#[test]
fn pickup_reaches_the_floor_then_checks_at_the_chest() {
    for (id, spec, ..) in weapons().into_iter().filter(|w| ["p9", "ar556"].contains(&w.0)) {
        let mut st = settle(&spec, Stance::Stand);
        let g = grip_of(&spec);
        let item = Vec3::new(-0.15, 0.10, -0.55);
        assert!(st.action.start_pickup(item, Driver::pickup_low(item.y, 0.0)));
        let (mut t, mut grab) = (0.0, None);
        let mut check_y = 0.0f32;
        let mut clip = 0.0f32;
        while st.action.pickup.is_some() {
            let p = step(&mut st, &input(g, Stance::Stand, &flat), DT);
            t += DT;
            for (c, at) in st.action_cues.iter() {
                if *c == Cue::PickupGrab {
                    grab = Some((t, *at));
                }
            }
            if t > PICK_REACH + PICK_GRAB + PICK_CHECK * 0.9 && t < PICK_REACH + PICK_GRAB + PICK_CHECK {
                check_y = palm(&p, Joint::WristL, Joint::FingerTipL).y;
            }
            clip = clip.max(gun_fit(&p, &st.props, &spec).clip * 100.0);
        }
        let (tg, at) = grab.expect("grab cue");
        println!("{id}: grab at {tg:.2}s palm {at:.2} miss {:.1} cm, check palm y {check_y:.2}, done {t:.2}s, clip {clip:.1} cm", (at - item).length() * 100.0);
        assert!((at - item).length() < 0.06, "{id}: support palm reaches the floor item");
        assert!(check_y > 0.95 && check_y < 1.45, "{id}: item checked in front of the chest ({check_y:.2})");
        assert!((t - PICK_TOTAL).abs() < DT * 1.5);
        assert!(clip <= 3.0, "{id}: weapon clips {clip:.1} cm while crouched");
    }
}

#[test]
fn swap_hand_meets_the_carry_spot_at_hand_over() {
    use co_body::gear::{carry_local, carry_spot};
    for (id, spec, ..) in weapons().into_iter().filter(|w| ["p9", "ar556", "smg9c"].contains(&w.0)) {
        let mut st = settle(&spec, Stance::Stand);
        let mut g = grip_of(&spec);
        let mut at_handover = Vec3::ZERO;
        let mut worst_drop = 0.0f32;
        for (ph, n) in [(1u8, 60), (2u8, 60)] {
            for i in 0..=n {
                let prog = i as f32 / n as f32;
                st.action.swap = Some((ph, prog));
                g.held = co_body::gear::held_in_switch(ph, prog);
                let p = step(&mut st, &input(g, Stance::Stand, &flat), DT);
                let pr = palm(&p, Joint::WristR, Joint::FingerTipR);
                if ph == 1 && i == n / 2 {
                    at_handover = pr;
                }
                // Draw finished: the hand is back at the ready.
                if ph == 2 && i == n {
                    worst_drop = (pr - st.action_out.right_palm).length() * 100.0;
                }
            }
        }
        st.action.swap = None;
        // GEAR's carry spot grip point in the pelvis frame (yaw 0, upright: ~character-local + pelvis).
        let spot = carry_spot(&spec, 0);
        let pel = Vec3::new(0.0, 0.98, 0.0);
        let (o, r) = carry_local(&spec, spot, 1.0, 0.17, 0.12);
        let grip = o + r * spec.grip_point();
        let base = if matches!(spot, co_body::gear::CarrySpot::HipR | co_body::gear::CarrySpot::Belt) { pel } else { Vec3::new(0.0, 1.38, 0.0) };
        let d = (at_handover - (base + grip)).length();
        println!("{id}: spot {spot:?} palm at hand-over {at_handover:.2} vs carry grip ~{:.2} ({:.0} cm), back at ready {:.1} cm", base + grip, d * 100.0, worst_drop);
        assert!(worst_drop < 1.0, "{id}: draw ends with the hand on the grip");
        let lim = if spot == co_body::gear::CarrySpot::HipR { 0.15 } else { 0.24 };
        assert!(d < lim, "{id}: hand at the carry spot when GEAR hands over ({:.0} cm)", d * 100.0);
    }
}
