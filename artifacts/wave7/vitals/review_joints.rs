// VITALS' review of JOINTS: seams and bounds. One line per attempt.
use co_law::alert::{GuardLaw, Rank, Role};
use co_law::joints::*;
use co_law::param::{rand01, storm};
use co_law::vitals::{effects, Body, Part, VitalsLaw};

fn say(ok: bool, what: &str, got: String) { println!("{} {what}: {got}", if ok { "PASS" } else { "FAIL" }); }
fn pose(set: &[(Dof, f32)]) -> Angles { let mut a = Angles::default(); set.iter().for_each(|&(d, v)| a.set(d, v)); a }

fn main() {
    use Dof::*;
    let law = JointLaw::default();
    let hurt = |arm: f32, leg: f32| limits(&law, &Wound { arm: [0.0, arm], leg: [0.0, leg] });

    // 1. Random laws and wounds.
    let (mut s, mut past, mut twice, mut most, mut n) = (5u64, 0.0f32, 0.0f32, 0usize, 0);
    storm::<JointLaw>(300, 21, |l, _| {
        let rows = limits(l, &Wound { arm: [rand01(&mut s), rand01(&mut s)], leg: [rand01(&mut s), rand01(&mut s)] });
        let x = Angles(std::array::from_fn(|_| (rand01(&mut s) - 0.5) * 240.0));
        let (p, k) = project_counted(&x, &rows);
        n += 1;
        most = most.max(k);
        past = rows.iter().map(|r| r.past(&p)).fold(past, f32::max);
        twice = twice.max(project(&p, &rows).distance(&p));
    });
    say(past <= INSIDE_DEG && twice == 0.0, &format!("{n} random laws + wounds, worst over a limit / second projection"), format!("{past:.4} / {twice:.4} deg, {most} sweeps"));

    // 2. Can a man with a useless leg still crouch, and with a numb arm still hold a rifle?
    let crouch = pose(&[(HipFlexR, 95.0), (KneeR, 115.0), (AnkleR, 18.0), (HipFlexL, 95.0), (KneeL, 115.0), (AnkleL, 18.0)]);
    let hold = pose(&[(ArmR, 55.0), (ElbowR, 100.0), (ClavFwdR, 12.0), (ArmL, 80.0), (ElbowL, 45.0)]);
    for w in [0.35, 0.5, 0.6, 1.0] {
        let (c, h) = (project(&crouch, &hurt(0.0, w)), project(&hold, &hurt(w, 0.0)));
        say(c.get(KneeR) > 100.0, &format!("leg wound {w}: crouch keeps his knee bent (wants 115)"), format!("knee {:.0}, hip {:.0} deg", c.get(KneeR), c.get(HipFlexR)));
        say(h.distance(&hold) < 5.0, &format!("arm wound {w}: trigger arm keeps its hold (wants 55 / 100)"), format!("arm {:.0}, elbow {:.0} deg", h.get(ArmR), h.get(ElbowR)));
    }

    // 3. The frame of the hit, with my numbers, raw and eased.
    let (v, mut b) = (VitalsLaw::default(), Body::default());
    b.hit(Part::Leg(co_law::vitals::Side::R), 38.0, &v);
    let w = effects(&b, &v).limp[1];
    let jump = project(&crouch, &hurt(0.0, w)).distance(&project(&crouch, &hurt(0.0, 0.0)));
    let mut worst = 0.0f32;
    for i in 0..18 {
        let at = |i: f32| project(&crouch, &hurt(0.0, w * (i / 18.0f32).min(1.0)));
        worst = worst.max(at(i as f32).distance(&at(i as f32 + 1.0)));
    }
    say(worst < 10.0, &format!("38 hp in the leg while crouched, wound {w:.2}, eased 0.3 s at 60 fps"), format!("{jump:.0} deg in one frame raw, {worst:.1} eased"));

    // 4. The weld ignores wounds.
    for w in [0.35, 1.0] {
        let rows = hurt(w, 0.0);
        let a = cheek_weld(Side::Right, 1.0, 0.0, &law).angles;
        let (name, by) = rows.iter().map(|r| (r.name, r.past(&a))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let p = project(&a, &rows);
        let roll = p.get(SpineSide) + p.get(NeckSide) + p.get(HeadSide);
        say(by <= INSIDE_DEG && roll.abs() < 1.0, &format!("cheek weld with weapon arm wounded {w}"), format!("{by:.1} deg over '{name}', eyes tilt {roll:.1} after projection"));
    }

    // 5. Frame rate.
    let run = |fps: f32| {
        let rows = hurt(0.0, 0.0);
        let (mut x, mut v) = (pose(&[(KneeL, 60.0), (ArmR, 90.0)]), pose(&[(KneeL, 300.0), (HipFlexL, 200.0)]));
        for i in 0..(1.5 * fps) as usize { soft_step(&mut x, &mut v, &Angles::default(), &rows, tone(Cause::Dead, i as f32 / fps, &law), 1.0 / fps, &law); }
        x
    };
    let d = run(20.0).distance(&run(144.0));
    say(d < 10.0, "a dying body after 1.5 s at 20 against 144 fps", format!("{d:.1} deg apart over all joints"));
    let clock = |fps: f32| { let mut c = IdleClock { t: 0.0, rate: 0.55 }; (0..(5.0 * fps) as usize).for_each(|_| c.step(1.0 / fps, 1.0)); c.t };
    say((clock(10.0) - clock(144.0)).abs() < 0.1, "idle clock after 5 s at 10 / 144 fps", format!("{:.3} / {:.3} s", clock(10.0), clock(144.0)));

    // 6. Feet: small changes of speed, and walking backward.
    let mut step = (0.0f32, 0.0f32, 0.0f32);
    for i in 0..700 {
        for p in 0..50 {
            let (a, c) = (foot_roll(p as f32 / 50.0, i as f32 * 0.01, 0.0, &law), foot_roll(p as f32 / 50.0, i as f32 * 0.01 + 0.01, 0.0, &law));
            if (a.sole - c.sole).abs() > step.0 { step = ((a.sole - c.sole).abs(), i as f32 * 0.01, p as f32 / 50.0); }
        }
    }
    say(step.0 < 3.0, "sole, largest change for 0.01 m/s more speed", format!("{:.2} deg at {:.2} m/s, stride {:.2}", step.0, step.1, step.2));
    let (f, k) = (foot_roll(0.0, 1.4, 0.0, &law), foot_roll(0.0, -1.4, 0.0, &law));
    say(k.sole >= 0.0, "walking backward lands on the toes", format!("sole at contact {:.0} deg forward, {:.0} deg backward (minus = heel first)", f.sole, k.sole));

    // 7. Hostile time and stun.
    let mut bad = 0;
    for t in co_law::param::HOSTILE { for l in co_law::param::HOSTILE { bad += !(0.0..=1.0).contains(&tone(Cause::Stun { left: l }, t, &law)) as u32; } }
    say(bad == 0, "stun tone with hostile time", format!("{bad} of 196 outside 0..1"));
    let g = GuardLaw::default();
    let r = |a: f32| idle_tempo(a, 1.0, Rank::Regular, Role::Guard, &g, &law).rate;
    say(r(0.0) < 0.7 && r(1.0) >= 1.0, "a bored guard is slow, a hunted one is not", format!("{:.2} at alert 0, {:.2} at 1", r(0.0), r(1.0)));
}
