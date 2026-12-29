//! VERIFY: where two lanes meet. Each check uses the public functions of both. An `#[ignore]` names a contradiction that is still open.
use co_law::alert::*;
use co_law::{fire, ground, hazard, radar, style, vitals, words};
use glam::Vec3;

fn ripple_hp() -> f32 {
    let law = hazard::HazardLaw::default();
    let t = [hazard::Trap { kind: hazard::Kind::Mine, pos: Vec3::ZERO, yaw: 0.0, live: true }; 4];
    hazard::chain_harm(&t, &hazard::chain(&t, 0, &law), &[true; 4], Vec3::ZERO, 1.0, &law)
}

/// HAZARD promises that one ripple is no sudden death; VITALS multiplies every hit by `k_damage`.
#[test]
fn a_healthy_man_survives_a_ripple_at_default_numbers() {
    let mut law = vitals::VitalsLaw::default();
    let hp = ripple_hp();
    let mut b = vitals::Body::default();
    assert!(!b.hit(vitals::Part::Gut, hp, &law), "{hp} hp kill him");
    let mut k = 1.0;
    loop {
        law.k_damage = k;
        if vitals::Body::default().hit(vitals::Part::Gut, hp, &law) { break }
        k += 0.01;
    }
    println!("SEAM ripple {hp} hp leaves {} hp; he dies from k_damage {k:.2} on", b.hp);
}

/// HAZARD: "a blast is one sure report". ALERT gives red only to a man in Combat.
#[test]
fn what_a_blast_does_to_the_ring() {
    let p = |combat| pressure(&[Report { own: 1.0, combat, age_s: 0.0, told_s: 99.0 }], &PressureLaw::default());
    println!("SEAM blast heard, nobody in Combat: {:?} ({}); with one man in Combat: {:?}", Level::of(p(false)), p(false), Level::of(p(true)));
    assert_eq!((Level::of(p(false)), Level::of(p(true))), (Level::Hunt, Level::OpenFire));
}

#[test]
fn the_dog_is_let_go_at_the_level_that_orders_an_assault() {
    assert_eq!(order(Level::Hunt, Rank::Regular, Role::Dog).duty, Duty::Assault);
}

/// WORDS makes crouched steps quieter, RADAR draws the circle that guards really hear.
#[test]
fn crouched_steps_have_no_word_and_a_smaller_circle() {
    let k = words::step_noise(1.0, &words::WordsLaw::default());
    let (up, down) = (radar::reach(0.15), radar::reach(0.15 * k));
    println!("SEAM walking step {:.2} m, the same step crouched {:.2} m", up.open_m, down.open_m);
    assert!(!words::step_drawn(1.0, 0.0, false) && down.open_m < up.open_m);
}

#[test]
fn style_names_the_ground_that_ground_shapes() {
    for d in &style::ALL {
        assert_eq!(d.ground(), ground::place_of(d.id).kind, "level {}", d.id);
    }
}

/// GROUND keeps 1.5 m round things flat; oil runs further than that.
#[test]
fn how_far_oil_runs() {
    let law = fire::OilLaw::default();
    let r = (fire::pool_area(200.0, &law) / std::f32::consts::PI).sqrt();
    println!("SEAM one drum of oil: mean radius {r:.2} m; GROUND keeps 1.5 m flat");
    assert!(r > 1.5);
}
