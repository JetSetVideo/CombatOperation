//! Numbers and names that live both here and in the game. Types are shared (`Rank`, `Role`, `Surface`); these could not be, so a change
//! on either side fails here.
use co_ai::{senses, Mind, MindParams, SolidList};
use co_core::{Caliber, Vec3};
use co_law::{alert, ammo, radar};

/// The circle on the radar ends exactly where `co_ai::hear` falls silent for a standing guard.
#[test]
fn the_circle_is_the_guards_own_hearing() {
    assert_eq!(radar::EAR_M, senses::Stance::Stand.eye_height());
    let ear = Vec3::Y * radar::EAR_M;
    let mut circles = 0;
    for i in 1..=100 {
        let loud = i as f32 / 100.0;
        let hears = |m: f32| co_ai::hear(ear, Vec3::X * m, loud, &SolidList::default()) > 0.0;
        let m = radar::reach(loud).open_m;
        if m > 0.02 {
            circles += 1;
            assert!(hears(m - 0.01) && !hears(m + 0.01), "loudness {loud}: {m} m");
        } else {
            assert!(!hears(0.03), "loudness {loud} is heard but has no circle");
        }
    }
    assert!(circles > 90, "{circles}");
}

#[test]
fn a_guards_own_steps_are_his_minds() {
    assert_eq!(alert::OWN_ENTER, MindParams::default().enter);
    assert_eq!(alert::to_scene(Mind::default().level), 0.0);
}

/// Every calibre of the game has its drawn cartridge; the two others belong to weapons without a calibre.
#[test]
fn every_calibre_has_its_cartridge() {
    let drawn: Vec<&str> = ammo::CARTRIDGES.iter().map(|c| c.id).collect();
    for c in Caliber::ALL {
        assert!(drawn.contains(&format!("{c:?}").as_str()), "{c:?} would be drawn as 9 mm");
    }
    assert_eq!(drawn.len(), Caliber::ALL.len() + 2, "a drawn cartridge without a calibre");
}
