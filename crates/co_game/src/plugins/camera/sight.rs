//! Wave 8, C2: the lens asks the same question as the guards (`co_ai::view::sight`), and the proof that lens, guard and radar
//! agree on the real levels. `CO_W8_OFF=C2` = the old ray of the camera, which stopped at panes and saw through smoke and leaves.
use super::*;
use crate::plugins::bots::AiWorld;
use co_ai::view::{sight, Air, Eye, Seen};

/// `WorldSolids` for `co_ai`.
pub struct Occ<'a>(pub &'a WorldSolids);

impl co_ai::Occluder for Occ<'_> {
    fn first_hit(&self, ray: &Ray, max_t: f32) -> Option<(co_core::MaterialId, co_core::RayHit)> {
        self.0.raycast(ray, max_t).map(|(i, h)| (self.0.solids[i].material, h))
    }
}

pub struct Look<'a> {
    pub solids: &'a WorldSolids,
    pub ai: Option<&'a AiWorld>,
    pub now: f32,
    pub off: bool,
}

impl Look<'_> {
    pub fn seen(&self, who: Eye, from: Vec3, to: Vec3) -> Seen {
        let air = self.ai.map(|a| Air { smoke: &a.smoke, leaves: &a.foliage, now: self.now });
        sight(who, &Occ(self.solids), air.as_ref(), from, to)
    }
    /// Does the lens see the point? The last `slack` metres do not count: his own cover touches him.
    pub fn sees(&self, from: Vec3, to: Vec3, slack: f32) -> bool {
        let d = to - from;
        let left = (d.length() - slack).max(0.0);
        if self.off {
            return self.solids.raycast(&Ray::new(from, d), left).is_none();
        }
        self.seen(Eye::Lens, from, from + d.normalize_or_zero() * left).yes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use co_ai::senses::{self as sn, foliage::Clump, TargetView, VisionParams};
    use co_ai::view::Why;
    use std::collections::BTreeMap;

    fn world(id: u32) -> (WorldSolids, AiWorld, Aabb) {
        let def = co_world::maps::level(id as _).unwrap();
        let mut w = WorldSolids { terrain: def.terrain(), ..default() };
        let solid = |aabb, material, alive| Solid { aabb, material, chunk: 0, alive, entity: None, surface: co_core::Surface::of(material, "") };
        w.solids.extend(def.solids.iter().map(|s| solid(Aabb::from_center_half(s.center, s.size * 0.5), s.material, true)));
        for p in &def.height_patches {
            w.patch_solid.push(w.solids.len());
            w.solids.push(solid(Aabb::new(Vec3::ZERO, Vec3::ZERO), p.material, false));
        }
        let mut ai = AiWorld::default();
        ai.foliage.0 = co_world::grown::foliage::foliage(&def).into_iter().map(|(center, half, rot)| Clump { center, half, rot }).collect();
        (w, ai, def.bounds)
    }

    /// 10,000 pairs of an eye and a chest, 2 to 45 m apart, in Cap Ferrat (glass, plants), the jungle (plants, ramps) and the
    /// tower (glass). Smoke grenades lie in all three. The guard's answer is his real sense (`see_with`), not the shared law.
    #[test]
    fn lens_guard_and_radar_give_one_answer_on_ten_thousand_pairs() {
        let mut r = co_core::Rng::new(8);
        let (mut why, mut old_lens, mut old_radar) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let (mut n, mut split_new, mut combat, mut pane, mut back_old) = (0, 0, 0, 0, 0);
        for (level, pairs) in [(2, 3334), (7, 3333), (8, 3333)] {
            let (w, mut ai, b) = world(level);
            let spot = |r: &mut co_core::Rng| {
                let (x, z) = (r.range(b.min.x, b.max.x), r.range(b.min.z, b.max.z));
                Vec3::new(x, w.ground_height(x, z, r.range(0.0, 9.0)), z)
            };
            for _ in 0..14 {
                let at = spot(&mut r);
                ai.smoke.add(at, 4.0, 60.0, 0.0);
            }
            let look = Look { solids: &w, ai: Some(&ai), now: 10.0, off: false };
            let old = Look { off: true, ..Look { solids: &w, ai: Some(&ai), now: 10.0, off: true } };
            let mut k = 0;
            while k < pairs {
                let a = spot(&mut r) + Vec3::Y * 1.6;
                let ang = r.range(-PI, PI);
                let (x, z) = (a.x + ang.sin() * r.range(2.0, 45.0), a.z + ang.cos() * r.range(2.0, 45.0));
                let c = Vec3::new(x, w.ground_height(x, z, a.y), z) + Vec3::Y * 1.2;
                let d = a.distance(c);
                if !(2.0..45.0).contains(&d) || [a, c].iter().any(|p| w.solids.iter().any(|s| s.alive && s.aabb.contains(*p))) {
                    continue;
                }
                k += 1;
                n += 1;
                let lens = look.seen(Eye::Lens, a, c);
                *why.entry((level, lens.why)).or_insert(0) += 1;
                // the guard through his own sense, as bots.rs calls it
                let guard = |fight: bool| {
                    let leaves = ai.foliage.hides(d, fight);
                    let veil = |p, q| ai.smoke.transmission(p, q, 10.0) * if leaves { ai.foliage.transmission(p, q) } else { 1.0 };
                    let tv = TargetView { points: &[c], center: c, visibility: 1.0, light: 1.0, speed: 0.0 };
                    let vp = VisionParams { max_range: 500.0, ..Default::default() };
                    sn::see_with(a, sn::yaw_toward(c - a), &vp, &tv, &Occ(&w), &veil).los_fraction >= co_ai::view::SEEN_MIN
                };
                let radar = look.seen(Eye::Radar, a, c);
                assert_eq!(lens.yes(), radar.yes());
                back_old += ((co_ai::visual_transmission(&Occ(&w), a, c) >= 0.5) != (co_ai::visual_transmission(&Occ(&w), c, a) >= 0.5)) as u32;
                if lens.yes() != guard(false) {
                    // the guard still walks through a wall that begins in a pane (`lib.rs`, see `co_ai::view::through`)
                    assert!(lens.why == Why::Solid && co_ai::visual_transmission(&Occ(&w), a, c) >= 0.5, "level {level}: {a} {c} {lens:?}");
                    pane += 1;
                    continue;
                }
                split_new += (lens.yes() != guard(false)) as u32;
                // the one difference that is meant: a guard who fights keeps his eyes on the bush
                if guard(true) != lens.yes() {
                    assert_eq!(lens.why, Why::Leaves);
                    combat += 1;
                }
                assert_eq!(look.seen(Eye::Guard { combat: true }, a, c).yes(), guard(true));
                // back the same way (the man sees whoever sees him)
                let back = look.seen(Eye::Lens, c, a);
                assert_eq!(back.yes(), lens.yes(), "level {level}: {a} {c} {lens:?} {back:?}");
                // wave 6: every wrong answer has a cause
                let was = old.sees(a, c, 0.0);
                if was != lens.yes() {
                    assert!(match lens.why { Why::Glass => !was, Why::Smoke | Why::Leaves => was, _ => false }, "level {level}: {a} {c} {lens:?} old lens {was}");
                    *old_lens.entry(lens.why).or_insert(0) += 1;
                }
                // the old radar knew smoke only, as a ball
                let ball = |s: &co_ai::SmokeCloud| crate::plugins::hud::seg_hits_sphere(a, c, crate::plugins::hud::smoke_sphere(s.pos, s.radius).0, crate::plugins::hud::smoke_sphere(s.pos, s.radius).1);
                let was = !ai.smoke.clouds.iter().any(ball);
                if was != lens.yes() {
                    *old_radar.entry(lens.why).or_insert(0) += 1;
                }
            }
        }
        println!("pairs {n}\nwhy {why:?}\nnew: lens, guard, radar differ {split_new}; guard in combat sees into leaves {combat}\nguard sees through a wall that begins in a pane {pane}, wave 6 pairs where only one sees the other {back_old}\nwave 6 lens wrong {old_lens:?}\nwave 6 radar wrong {old_radar:?}");
        assert_eq!((n, split_new), (10_000, 0));
        for w in [Why::Clear, Why::Glass, Why::Solid, Why::Smoke, Why::Leaves] {
            assert!(why.iter().filter(|((_, x), _)| *x == w).map(|(_, n)| n).sum::<i32>() > 20, "{w:?} hardly tested");
        }
    }
}
