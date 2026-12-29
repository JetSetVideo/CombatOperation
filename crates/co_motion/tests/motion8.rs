//! Wave 8, lane GAIT: A1 hands on switches, doors, wheels; A2 arms at a run by the weapon. `-- --nocapture` prints the numbers.
use co_body::gear::{gun_spec, GunFamily, GunSpec};
use co_body::{Joint, Pose, Proportions};
use co_motion::fit::{gun_fit, held_place, seg_seg};
use co_motion::interact::{Act, WorkIn};
use co_motion::limits::measure;
use co_motion::*;
use glam::Vec3;

const DT: f32 = 1.0 / 60.0;

fn flat(_: f32, _: f32) -> f32 {
    0.0
}

fn grip_of(s: &GunSpec) -> GripInput {
    GripInput { held: true, two_handed: s.two_handed, length_m: s.length, grip_from_butt: s.grip_from_butt, foregrip_from_butt: s.foregrip_from_butt }
}

#[derive(Clone)]
struct Hold {
    name: &'static str,
    spec: Option<GunSpec>,
    kg: f32,
}

fn holds() -> Vec<Hold> {
    use GunFamily::*;
    let g = |name, f, len, kg| Hold { name, spec: Some(gun_spec(f, len, false, 1965)), kg };
    vec![g("rifle", ClassicAssault, 0.88, 3.9), g("battle", BattleRifle, 1.05, 4.4), g("shotgun", PumpShotgun, 1.0, 3.6), g("smg", CompactSmg, 0.55, 2.6), g("pistol", Pistol, 0.20, 0.9), g("revolver", Revolver, 0.28, 1.1), g("heavy", HeavySniper, 1.45, 13.0), Hold { name: "empty", spec: None, kg: 0.0 }]
}

struct Man {
    st: MotionState,
    pos: Vec3,
    hold: Hold,
    npc: bool,
    /// Row A2 on.
    on: bool,
}

impl Man {
    fn new(hold: Hold) -> Self {
        let mut st = MotionState::new(Proportions::default());
        st.set_gun(hold.spec.as_ref());
        Self { st, pos: Vec3::ZERO, hold, npc: false, on: true }
    }

    fn take(&mut self, hold: Hold) {
        self.st.set_gun(hold.spec.as_ref());
        self.hold = hold;
    }

    fn step(&mut self, v: f32, gait: Gait, ads: f32, work: Option<WorkIn>, dt: f32) -> Pose {
        let vel = Vec3::NEG_Z * v;
        self.pos += vel * dt;
        let grip = self.hold.spec.as_ref().map(grip_of).unwrap_or_default();
        let extra = MotionExtra { grip: Some(grip), carry8: self.on, gun_kg: self.hold.kg, joints: true, npc: self.npc, work, ..Default::default() };
        let inp = MotionInput { position: self.pos, velocity: vel, grounded: true, stance: Stance::Stand, gait, body_yaw: 0.0, aim_yaw: 0.0, aim_pitch: 0.0, ads, lean: 0.0, jump_charge: 0.0, loadout_mass: 8.0, loadout_bulk: 0.2, landing_speed: 0.0, ground: &flat, extra };
        step(&mut self.st, &inp, dt)
    }
}

fn palm(p: &Pose, left: bool) -> Vec3 {
    let (w, t) = if left { (Joint::WristL, Joint::FingerTipL) } else { (Joint::WristR, Joint::FingerTipR) };
    p.get(w).lerp(p.get(t), 0.42)
}

fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let m = |x: &[f32]| x.iter().sum::<f32>() / x.len() as f32;
    let (ma, mb) = (m(a), m(b));
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        ab += (x - ma) * (y - mb);
        aa += (x - ma) * (x - ma);
        bb += (y - mb) * (y - mb);
    }
    ab / (aa * bb).sqrt().max(1e-9)
}

fn span(v: &[f32]) -> f32 {
    v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min)
}

/// Runs for 2.5 s, returns two strides or more of poses.
fn run(hold: &Hold, v: f32, gait: Gait, npc: bool) -> (Man, Vec<Pose>) {
    let mut m = Man::new(hold.clone());
    m.npc = npc;
    let mut out = vec![];
    for f in 0..240 {
        let p = m.step(v, gait, 0.0, None, DT);
        if f >= 150 {
            out.push(p);
        }
    }
    (m, out)
}

#[test]
fn arms_follow_the_weapon_at_a_run_and_a_sprint() {
    let mut fails = vec![];
    for h in holds() {
        for (gname, v, gait) in [("run", 3.8, Gait::Run), ("sprint", 6.2, Gait::Sprint)] {
            for npc in [false, true] {
                let (m, poses) = run(&h, v, gait, npc);
                let mut fail = |t: String| fails.push(format!("{} {gname} npc {npc}: {t}", h.name));
                let z = |f: &dyn Fn(&Pose) -> f32| poses.iter().map(f).collect::<Vec<f32>>();
                // Forward of the shoulder line, + = forward.
                let arm = |left: bool| z(&|p: &Pose| p.get(Joint::Neck).z - palm(p, left).z);
                let leg = |left: bool| z(&|p: &Pose| p.get(Joint::Pelvis).z - p.get(if left { Joint::KneeL } else { Joint::KneeR }).z);
                let (al, ar) = (arm(true), arm(false));
                let (cl, cr) = (correlation(&al, &leg(false)), correlation(&ar, &leg(true)));
                let gird = z(&|p: &Pose| measure(p).girdle);
                let lean = z(&|p: &Pose| measure(p).trunk_flex);
                let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
                println!("{:8} {gname:6} npc {npc:5}: left hand travels {:.2} m, with the right leg {cl:+.2}; right {:.2} m, {cr:+.2}; girdle {:.0} deg; trunk {:.0}", h.name, span(&al), span(&ar), span(&gird), mean(&lean));
                for p in &poses {
                    let v = measure(p).violations(1.5);
                    if !v.is_empty() {
                        fail(v.join("; "));
                        break;
                    }
                }
                if span(&gird) < 3.0 {
                    fail(format!("the chest does not swing ({:.1} deg)", span(&gird)));
                }
                let pumps = |t: f32, c: f32| t > if gait == Gait::Sprint { 0.45 } else { 0.25 } && c > 0.8;
                match (&h.spec, h.name) {
                    (None, _) => {
                        if !pumps(span(&al), cl) || !pumps(span(&ar), cr) {
                            fail("both arms must pump against the legs".into());
                        }
                    }
                    (Some(spec), n) => {
                        let two = !spec.family.is_handgun();
                        let (mut gap, mut clip, mut legs) = (0.0f32, 0.0f32, f32::MAX);
                        for p in &poses {
                            let f = gun_fit(p, &Proportions::default(), spec);
                            (gap, clip) = (gap.max(f.hg_gap), clip.max(f.clip));
                            // The line of the bore for 1.2 m from the muzzle against his own legs.
                            let pl = held_place(p, spec);
                            let b = pl.1 * Vec3::NEG_Z;
                            let mz = pl.0 + b * spec.length;
                            for (a, c) in [(Joint::HipL, Joint::KneeL), (Joint::KneeL, Joint::AnkleL), (Joint::AnkleL, Joint::ToeTipL), (Joint::HipR, Joint::KneeR), (Joint::KneeR, Joint::AnkleR), (Joint::AnkleR, Joint::ToeTipR)] {
                                let (x, y) = seg_seg(mz, mz + b * 1.2, p.get(a), p.get(c));
                                legs = legs.min(x.distance(y));
                            }
                        }
                        println!("         gun: support hand {:.1} cm off, {:.1} cm into the body, bore line passes his legs at {:.0} cm", gap * 100.0, clip * 100.0, legs * 100.0);
                        if two && gap > 0.04 {
                            fail(format!("support hand {:.1} cm off the gun", gap * 100.0));
                        }
                        if clip > if npc { 0.02 } else { 0.005 } {
                            fail(format!("gun {:.1} cm into the body", clip * 100.0));
                        }
                        if !two && (!pumps(span(&al), cl) || gap < 0.15) {
                            fail("the free arm must leave the pistol and pump".into());
                        }
                        if legs < 0.12 {
                            fail(format!("muzzle on his own leg ({:.0} cm)", legs * 100.0));
                        }
                        let p = poses.last().unwrap();
                        let muzzle = held_place(p, spec).0 + held_place(p, spec).1 * Vec3::NEG_Z * spec.length;
                        if ["rifle", "battle", "shotgun"].contains(&n) && !(muzzle.x < p.get(Joint::Neck).x && muzzle.y > p.get(Joint::ShoulderL).y) {
                            fail(format!("not across the chest: muzzle {muzzle:.2}"));
                        }
                        if n == "heavy" && (mean(&lean) > 2.0 || palm(p, false).y > p.get(Joint::Pelvis).y + 0.32) {
                            fail(format!("not at the hip, leaned back: trunk {:.0}, palm {:.2} over the pelvis", mean(&lean), palm(p, false).y - p.get(Joint::Pelvis).y));
                        }
                    }
                }
                let _ = m;
            }
        }
    }
    fails.iter().for_each(|f| println!("FAIL {f}"));
    assert!(fails.is_empty(), "{} faults", fails.len());
}

/// Speed up from standing to a sprint and stop again, then change the weapon at a run: no joint of an arm jumps.
#[test]
fn nothing_pops() {
    let all = holds();
    let joints = [Joint::ElbowL, Joint::WristL, Joint::FingerTipL, Joint::ElbowR, Joint::WristR, Joint::FingerTipR, Joint::Neck];
    // A sprinting hand passes the body at 7 m/s, so speed says nothing. A jump is a change of speed: of the way made in one
    // frame against the way made in the frame before. A pumping hand changes by about 3 cm.
    // Seen from the neck: the hips' bounce at a sprint is the legs' matter (wave 6).
    let far = |a: &Pose, b: &Pose, c: &Pose| joints.iter().map(|j| { let of = |p: &Pose| p.get(*j) - p.get(Joint::Neck); (of(a) - of(b) * 2.0 + of(c)).length() }).fold(0.0f32, f32::max);
    let mut worst = (0.0f32, String::new());
    for h in &all {
        let mut m = Man::new(h.clone());
        let mut was = m.step(0.0, Gait::Idle, 0.0, None, DT);
        let mut was2 = was.clone();
        for f in 0..420 {
            let t = f as f32 * DT;
            let (v, g) = if t < 1.0 { (0.0, Gait::Idle) } else if t < 4.5 { (((t - 1.0) * 6.0).min(6.2), if t < 1.7 { Gait::Run } else { Gait::Sprint }) } else { ((6.2 - (t - 4.5) * 12.0).max(0.0), if t < 5.0 { Gait::Run } else { Gait::Idle }) };
            let p = m.step(v, g, 0.0, None, DT);
            let d = far(&p, &was, &was2);
            if d > 0.05 && std::env::var("G8_DIAG").is_ok() {
                println!("POP {} {t:.2} {:?}", h.name, joints.map(|j| ((p.get(j) - p.get(Joint::Neck) - (was.get(j) - was.get(Joint::Neck)) * 2.0 + was2.get(j) - was2.get(Joint::Neck)) * 100.0).round().to_array().map(|x| x as i32)));
            }
            if f > 30 && d > worst.0 {
                worst = (d, format!("{} at {t:.2} s ({v:.1} m/s)", h.name));
            }
            (was2, was) = (was, p);
        }
    }
    println!("speeding up and stopping: worst {:.1} cm a frame, {}", worst.0 * 100.0, worst.1);
    assert!(worst.0 < 0.065, "{worst:?}");
    let mut worst = [(0.0f32, String::new()), (0.0f32, String::new()), (0.0f32, String::new())];
    for a in &all {
        for b in &all {
            // By COMBAT's switch clock (away to the sling or the holster, then the other one up), and dealt into his hands in
            // one frame, which only a script does.
            // The third number is wave 6 by the clock: its hands were never slower.
            for (wait, way) in [(100, 0), (109, 0), (118, 0), (100, 1), (109, 1), (118, 1), (100, 2), (109, 2), (118, 2)] {
                let clock = way > 0;
                let mut m = Man::new(a.clone());
                m.on = way < 2;
                let mut was = m.step(4.2, Gait::Run, 0.0, None, DT);
                let mut was2 = was.clone();
                for f in 0..150 {
                    if f == wait {
                        m.take(b.clone());
                    }
                    let x = (f - wait) as f32 / 30.0;
                    m.st.action.swap = if clock && (-1.0..1.0).contains(&x) { Some(if x < 0.0 { (1, 1.0 + x) } else { (2, x) }) } else { None };
                    let p = m.step(4.2, Gait::Run, 0.0, None, DT);
                    let d = far(&p, &was, &was2);
                    if f > 60 && d > worst[way].0 {
                        worst[way] = (d, format!("{} to {}, frame {}", a.name, b.name, f as i32 - wait));
                    }
                    (was2, was) = (was, p);
                }
            }
        }
    }
    println!("changing at a run: by the clock {:.1} cm a frame ({}; wave 6 {:.1}), in one frame {:.1} ({})", worst[1].0 * 100.0, worst[1].1, worst[2].0 * 100.0, worst[0].0 * 100.0, worst[0].1);
    assert!(worst[1].0 < 0.13 && worst[0].0 < 0.16, "{worst:?}");
}

/// Aiming out of a run brings both hands back on the pistol.
#[test]
fn aiming_ends_the_run_carry() {
    let h = holds().into_iter().find(|h| h.name == "pistol").unwrap();
    let mut m = Man::new(h.clone());
    let mut p = Pose::default();
    for f in 0..200 {
        p = m.step(3.4, Gait::Run, if f > 140 { 1.0 } else { 0.0 }, None, DT);
    }
    let f = gun_fit(&p, &Proportions::default(), h.spec.as_ref().unwrap());
    assert!(f.hg_gap < 0.04 && m.st.pose_ads > 0.95, "{f:?}");
}

#[derive(Debug)]
struct Done {
    err: f32,
    pose: Pose,
    miss: f32,
    left: bool,
    jump: f32,
    end: f32,
    feet: [Vec3; 2],
}

/// One whole act of `secs` with a frame at exactly t01 = 0.5.
fn act(h: &Hold, act: Act, at: Vec3, secs: f32, both: bool) -> Done {
    let mut m = Man::new(h.clone());
    let mut was = Pose::default();
    for _ in 0..90 {
        was = m.step(0.0, Gait::Idle, 0.0, None, DT);
    }
    let start = was.clone();
    let mut was2 = was.clone();
    let n = (secs / DT / 2.0).round() as i32 * 2;
    let mut d = Done { err: 9.0, pose: was.clone(), miss: 0.0, left: true, jump: 0.0, end: 0.0, feet: [Vec3::ZERO; 2] };
    for f in 0..=n + 30 {
        let t01 = f as f32 / n as f32;
        let p = m.step(0.0, Gait::Idle, 0.0, (f < n).then_some(WorkIn { act, at, t01, both }), DT);
        for j in [Joint::ElbowL, Joint::WristL, Joint::ElbowR, Joint::WristR, Joint::Neck, Joint::Pelvis] {
            let x = (p.get(j) - was.get(j) * 2.0 + was2.get(j)).length();
            if x > 0.05 && std::env::var("G8_DIAG").is_ok() {
                println!("JUMP {} {act:?} {at:.2} t {t01:.2} {j:?} {:.2} -> {:.2}, shoulders {:.2} {:.2} out {:.2?}", h.name, was.get(j), p.get(j), p.get(Joint::ShoulderL), p.get(Joint::ShoulderR), m.st.work_out);
            }
            d.jump = d.jump.max(x);
        }
        if f == n / 2 {
            let o = m.st.work_out;
            let tip = if act == Act::Flip { p.get(if o.left { Joint::FingerTipL } else { Joint::FingerTipR }) } else { palm(&p, o.left) };
            (d.err, d.miss, d.left, d.pose, d.feet) = (tip.distance(at), o.miss, o.left, p.clone(), [m.st.feet[0].ball, m.st.feet[1].ball]);
        }
        (was2, was) = (was, p);
    }
    d.end = [Joint::WristL, Joint::WristR].map(|j| was.get(j).distance(start.get(j))).into_iter().fold(0.0, f32::max);
    d
}

#[test]
fn flip_touches_at_one_half() {
    touches(Act::Flip);
}
#[test]
fn push_touches_at_one_half() {
    touches(Act::Push);
}
#[test]
fn pull_touches_at_one_half() {
    touches(Act::Pull);
}
#[test]
fn crank_touches_at_one_half() {
    touches(Act::Crank);
}
#[test]
fn take_touches_at_one_half() {
    touches(Act::Take);
}

fn touches(a: Act) {
    let mut fails = vec![];
    let sk = Skeleton::new(&Proportions::default());
    let arm = sk.upper_arm + sk.forearm;
    for h in holds().into_iter().filter(|h| ["rifle", "battle", "smg", "pistol", "empty"].contains(&h.name)) {
        {
            let mut worst = (0.0f32, Vec3::ZERO);
            let mut usual = 0.0f32;
            let (mut jump, mut end, mut n, mut out) = (0.0f32, 0.0f32, 0, 0);
            for x in [-0.45f32, -0.1, 0.25] {
                for y in [0.55f32, 0.9, 1.25, 1.75] {
                    for z in [0.35f32, 0.55, 0.8] {
                        let at = Vec3::new(x, y, -z);
                        let d = act(&h, a, at, if a == Act::Crank { 1.6 } else { 0.8 }, false);
                        n += 1;
                        let s = d.pose.get(if d.left { Joint::ShoulderL } else { Joint::ShoulderR });
                        let w = d.pose.get(if d.left { Joint::WristL } else { Joint::WristR });
                        if w.distance(s) > arm * 1.0005 {
                            fails.push(format!("{} {a:?} {at}: the arm stretched", h.name));
                        }
                        if d.miss > 0.0 {
                            // Said to be out of reach: the controller brings him nearer (`want_root`).
                            out += 1;
                        } else if d.err > worst.0 {
                            worst = (d.err, at);
                        }
                        let v = measure(&d.pose).violations(2.0);
                        if !v.is_empty() {
                            fails.push(format!("{} {a:?} {at}: {}", h.name, v.join("; ")));
                        }
                        (jump, end) = (jump.max(d.jump), end.max(d.end));
                        // Where things on walls and doors are. (An arm that starts from straight bends its elbow in one quick move: SMG.)
                        if (0.9..1.55).contains(&y) && (0.5..0.7).contains(&z) {
                            usual = usual.max(d.jump);
                        }
                        if h.spec.is_some() && !d.left {
                            fails.push(format!("{} {a:?}: the gun hand worked", h.name));
                        }
                    }
                }
            }
            println!("{:8} {a:?}: {out} of {n} out of reach; worst {:.1} cm at {:.2}, worst jolt {:.1} cm (switch and door heights {:.1}), home within {:.1} cm", h.name, worst.0 * 100.0, worst.1, jump * 100.0, usual * 100.0, end * 100.0);
            if worst.0 > 0.02 {
                fails.push(format!("{} {a:?}: {:.1} cm off at {:.2}", h.name, worst.0 * 100.0, worst.1));
            }
            if out * 5 > n || usual > 0.095 || jump > 0.20 || end > 0.07 {
                fails.push(format!("{} {a:?}: jump {jump:.3} m, home {end:.3} m", h.name));
            }
        }
    }
    fails.iter().take(40).for_each(|f| println!("FAIL {f}"));
    assert!(fails.is_empty(), "{} faults", fails.len());
}

#[test]
fn a_push_has_weight_and_a_far_point_is_not_reached_by_a_longer_arm() {
    let rifle = &holds()[0];
    let d = act(rifle, Act::Push, Vec3::new(-0.15, 1.2, -0.55), 0.9, false);
    let pel = d.pose.get(Joint::Pelvis);
    let (lead, rear) = ((d.feet[0].z + 0.06 - pel.z).abs(), (d.feet[1].z + 0.06 - pel.z).abs()); // middle of the foot = 6 cm behind the ball
    let hand = (d.pose.get(Joint::FingerTipL) - d.pose.get(Joint::WristL)).normalize();
    let fore = (d.pose.get(Joint::WristL) - d.pose.get(Joint::ElbowL)).normalize();
    println!("push: feet {:.2?}, pelvis {pel:.2}, lead {lead:.2} rear {rear:.2}, hand up {:.2}, wrist bent {:.0} deg", d.feet, hand.y, hand.angle_between(fore).to_degrees());
    assert!(d.feet[0].z < d.feet[1].z - 0.12 && lead < rear, "weight on the leading foot");
    assert!(hand.y > 0.8 && hand.angle_between(fore).to_degrees() < 85.0, "palm flat, wrist possible");
    let far = act(rifle, Act::Push, Vec3::new(0.0, 1.2, -1.6), 0.9, false);
    println!("far: {:.0} cm short, says {:.0}", far.err * 100.0, far.miss * 100.0);
    assert!(far.err > 0.2 && far.miss > 0.1);
}

#[test]
fn a_wheel_gets_two_hands_when_they_are_free() {
    let empty = holds().pop().unwrap();
    let mut m = Man::new(empty);
    for _ in 0..90 {
        m.step(0.0, Gait::Idle, 0.0, None, DT);
    }
    let at = Vec3::new(-0.17, 1.15, -0.5);
    let r = co_motion::interact::InteractLaw::default().wheel_r;
    let mut turned = 0.0f32;
    for f in 0..=120 {
        let t01 = f as f32 / 120.0;
        let p = m.step(0.0, Gait::Idle, 0.0, Some(WorkIn { act: Act::Crank, at, t01, both: true }), DT);
        if (0.5..0.79).contains(&t01) {
            let hub = at + Vec3::X * r * m.st.skel.s;
            let (l, q) = (palm(&p, true) - hub, palm(&p, false) - hub);
            assert!((l.length() - r).abs() < 0.02 && (q.length() - r).abs() < 0.02 && l.dot(q) < -0.9 * r * r, "t {t01:.2}: {l} {q}");
            turned = l.y.atan2(-l.x).to_degrees();
        }
    }
    println!("wheel turned {turned:.0} deg");
    assert!(turned > 85.0);
}

/// The gun hangs clear of the arm that works.
#[test]
fn the_working_arm_stays_off_the_gun() {
    let mut worst = (9.0f32, String::new());
    for h in holds().into_iter().filter(|h| ["rifle", "battle", "smg", "pistol"].contains(&h.name)) {
        let spec = h.spec.clone().unwrap();
        for a in Act::ALL {
            for x in [-0.45f32, -0.1, 0.25] {
                let mut m = Man::new(h.clone());
                for _ in 0..90 {
                    m.step(0.0, Gait::Idle, 0.0, None, DT);
                }
                for f in 0..=60 {
                    let t01 = f as f32 / 60.0;
                    let p = m.step(0.0, Gait::Idle, 0.0, Some(WorkIn { act: a, at: Vec3::new(x, 1.15, -0.55), t01, both: false }), DT);
                    if !(0.38..0.70).contains(&t01) {
                        continue;
                    }
                    let pl = held_place(&p, &spec);
                    let (q, r) = seg_seg(pl.0, pl.0 + pl.1 * Vec3::NEG_Z * spec.length, p.get(Joint::ElbowL).lerp(p.get(Joint::WristL), 0.4), p.get(Joint::FingerTipL));
                    if q.distance(r) < worst.0 {
                        worst = (q.distance(r), format!("{} {a:?} x {x} t {t01:.2}", h.name));
                    }
                }
            }
        }
    }
    println!("nearest: {:.1} cm, {}", worst.0 * 100.0, worst.1);
    assert!(worst.0 > 0.12, "{worst:?}");
}
