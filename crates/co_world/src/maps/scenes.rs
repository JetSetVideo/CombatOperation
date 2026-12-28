//! Wave 6, H1: one directed idle scene per level, as data. Who, where, which act when, and the opening it gives the player.
//! Positions differ from the council's table wherever the map did not allow it (`docs/wave6/SCENES.md` lists why).
//! Smokers and stretchers are never Veterans. The set pieces (brazier, tray, mirror ...) are props without colliders.
use super::kit::*;
use crate::def::PropShape::*;
use crate::def::*;
use co_core::{MaterialId, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};
use HandAt::*;
use SceneAct::*;

/// Feet, yaw toward another point.
fn face(at: Vec3, to: Vec3) -> f32 {
    let d = to - at;
    (-d.x).atan2(-d.z)
}
fn who(bot: usize, at: Vec3, yaw: f32) -> SceneActor {
    SceneActor { bot, at, yaw }
}
fn beat(actor: usize, t: f32, dur: f32, act: SceneAct) -> SceneBeat {
    SceneBeat { actor, t, dur, act, hand: None, prop: None }
}
fn hand(actor: usize, t: f32, dur: f32, hand: HandAt, prop: Option<SceneProp>) -> SceneBeat {
    SceneBeat { actor, t, dur, act: HandTo, hand: Some(hand), prop }
}

/// Adds the scene and its set piece to the level.
pub fn add(k: &mut Kit) {
    let m = k.l.mission_id;
    let floor = |k: &Kit, bot: usize| k.l.bots[bot].pos.y;
    let (name, actors, beats, loop_s, gap_s, opening, why): (&str, Vec<SceneActor>, Vec<SceneBeat>, f32, f32, [f32; 2], &str);
    let mut word = None;
    match m {
        0 => {
            let at = v(-14.0, 0.0, -22.0);
            name = "Drill";
            actors = vec![who(1, at, PI)];
            beats = vec![hand(0, 0.0, 1.2, Belt, None), hand(0, 2.0, 1.2, Belt, None), hand(0, 4.0, 1.2, Belt, Some(SceneProp::Magazine)), beat(0, 6.0, 3.0, Stretch)];
            (loop_s, gap_s, opening, why) = (10.0, 6.0, [4.0, 9.0], "drops the magazine and stretches, gun in the holster");
        }
        1 => {
            let fire = v(-11.3, 0.0, 39.2);
            let (a, b) = (v(-10.4, 0.0, 39.5), v(-11.6, 0.0, 38.3));
            k.prop(Cylinder, fire + Vec3::Y * 0.4, v(0.6, 0.8, 0.6), Vec3::ZERO, [0.24, 0.15, 0.11], MaterialId::Steel, "scene brazier");
            k.glow(Cylinder, fire + Vec3::Y * 0.82, v(0.5, 0.08, 0.5), Vec3::ZERO, [1.0, 0.42, 0.10], 3.0, "scene coals");
            name = "Brazier";
            actors = vec![who(6, a, face(a, fire)), who(9, b, face(b, fire))];
            beats = vec![beat(0, 0.0, 14.0, WarmHands), beat(1, 0.0, 9.0, WarmHands), beat(1, 9.0, 5.0, Talk)];
            (loop_s, gap_s, opening, why) = (14.0, 22.0, [1.0, 13.0], "the fire blinds both to the dark side");
        }
        2 => {
            let at = v(-40.0, floor(k, 1), 28.35);
            name = "Last light";
            actors = vec![who(1, at, -0.9)];
            beats = vec![beat(0, 0.0, 16.0, Lean), beat(0, 1.0, 4.6, LightUp), beat(0, 8.0, 1.6, Smoke), beat(0, 13.0, 1.6, Smoke)];
            (loop_s, gap_s, opening, why) = (16.0, 18.0, [1.0, 15.0], "leans with his back to the garden path");
        }
        3 => {
            let at = v(0.0, 0.5, 39.6);
            k.prop(Box, v(0.72, 0.72, 39.6), v(0.5, 0.44, 0.7), v(0.1, 0.0, 0.0), [0.50, 0.36, 0.22], MaterialId::Wood, "scene boot crate");
            name = "Boot";
            actors = vec![who(2, at, -FRAC_PI_2)];
            beats = vec![beat(0, 0.0, 9.0, Boot), beat(0, 10.0, 3.0, Stretch)];
            (loop_s, gap_s, opening, why) = (13.0, 20.0, [1.0, 9.0], "one boot off, his back to the mangroves: he cannot chase");
        }
        4 => {
            let d = floor(k, 4);
            let (a, b) = (v(0.0, d, -18.0), v(1.1, d, -17.8));
            name = "The toast";
            actors = vec![who(4, a, face(a, b) - 0.5), who(5, b, face(b, a) + 0.5)];
            beats = vec![hand(0, 0.0, 3.0, Mouth, Some(SceneProp::Glass)), beat(1, 0.0, 12.0, Talk), hand(0, 4.0, 3.0, Mouth, Some(SceneProp::Cigar)), beat(1, 4.2, 3.4, LightUp), beat(0, 8.0, 4.0, Talk)];
            (loop_s, gap_s, opening, why) = (12.0, 20.0, [4.5, 10.5], "the lighter blinds both for 3 s");
        }
        5 => {
            let (a, b) = (v(-4.0, 0.0, -71.0), v(-3.0, 0.0, -70.5));
            name = "One match";
            actors = vec![who(7, a, face(a, b) + 0.4), who(6, b, face(b, a) - 0.4)];
            beats = vec![beat(0, 0.0, 10.0, Talk), hand(0, 1.5, 3.0, Chest, Some(SceneProp::Match)), beat(1, 1.0, 4.6, LightUp), beat(1, 7.0, 1.6, Smoke), beat(1, 11.0, 1.6, Smoke)];
            (loop_s, gap_s, opening, why) = (13.0, 16.0, [2.4, 8.6], "one flame, two faces, then red dots that show where they stand");
        }
        6 => {
            let d = floor(k, 6);
            // At the west rail, so the quay below can see him (from his old post in mid deck nobody could).
            let (a, b) = (v(55.7, d, 0.5), v(56.2, d, -3.5));
            name = "The dealer's hat";
            actors = vec![who(6, a, FRAC_PI_2), who(7, b, 0.0)];
            beats = vec![hand(0, 0.0, 7.0, Chest, Some(SceneProp::Notes)), beat(1, 0.0, 6.0, Lean), beat(0, 7.0, 6.0, HatOff), beat(1, 7.5, 7.0, Talk)];
            (loop_s, gap_s, opening, why) = (15.0, 25.0, [7.5, 14.5], "the guard runs for the hat, the dealer stands alone");
        }
        7 => {
            // The sentry shelters against the earth ridge; the player comes down the steps 8 m behind his shoulder.
            let at = v(-8.0, 0.0, 13.9);
            for dx in [-1.1f32, 1.1] {
                k.prop(Cylinder, v(at.x + dx, 1.1, 12.9), v(0.09, 2.2, 0.09), Vec3::ZERO, [0.42, 0.32, 0.20], MaterialId::Wood, "scene lean-to post");
            }
            k.prop(Box, v(at.x, 2.3, 13.9), v(2.8, 0.12, 2.4), v(0.0, 0.16, 0.0), [0.58, 0.50, 0.28], MaterialId::Fabric, "scene lean-to thatch");
            // The colonel shaves at a mirror on the north wall of his veranda room.
            let (glass, b) = (v(1.2, 1.55, -49.62), v(1.2, 0.0, -49.05));
            k.prop(Box, glass, v(0.42, 0.55, 0.05), Vec3::ZERO, [0.72, 0.82, 0.86], MaterialId::Glass, "scene shaving mirror");
            name = "Under the eaves";
            actors = vec![who(1, at, 0.7), who(5, b, 0.0)];
            beats = vec![hand(0, 0.0, 2.5, Chest, Some(SceneProp::Cap)), hand(0, 3.0, 1.2, Crown, Some(SceneProp::Cap)), beat(0, 6.0, 6.0, Lean), hand(1, 0.0, 11.0, Mouth, Some(SceneProp::Razor))];
            (loop_s, gap_s, opening, why) = (12.0, 18.0, [0.5, 11.0], "back to the ridge; the colonel sees only what his mirror shows");
        }
        8 => {
            let vent = v(3.0, 0.0, 34.9);
            k.prop(Box, vent + Vec3::Y * 0.02, v(1.1, 0.05, 0.8), Vec3::ZERO, [0.16, 0.16, 0.17], MaterialId::Steel, "scene steam vent");
            let (a, b) = (v(3.0, 0.0, 34.1), v(0.0, 0.0, -11.4));
            name = "Night shift";
            actors = vec![who(0, a, PI), who(1, b, PI)];
            beats = vec![beat(0, 0.0, 12.0, WarmHands), beat(1, 0.0, 6.0, Lean), beat(1, 8.0, 3.0, Stretch)];
            (loop_s, gap_s, opening, why) = (12.0, 18.0, [1.0, 11.0], "steam between him and the plaza");
        }
        9 => {
            // Shop awning on the mall front, full of rain.
            for i in 0..4 {
                let col = if i % 2 == 0 { [0.80, 0.16, 0.14] } else { [0.92, 0.88, 0.78] };
                k.prop(Box, v(-12.9 + i as f32 * 0.6, 2.35, 30.85), v(0.6, 0.06, 1.7), v(0.0, 0.22, 0.0), col, MaterialId::Fabric, "scene awning");
            }
            k.prop(Sphere, v(-12.0, 2.22, 31.1), v(1.5, 0.45, 1.0), Vec3::ZERO, [0.86, 0.60, 0.52], MaterialId::Fabric, "scene awning belly");
            let (a, b) = (v(-12.0, 0.0, 31.4), v(-9.6, 0.0, 31.9));
            name = "Awning";
            actors = vec![who(0, a, 0.0), who(1, b, face(b, a))];
            beats = vec![hand(0, 0.0, 2.0, At(v(-12.0, 1.98, 31.1)), None), hand(0, 2.6, 4.0, Mouth, None), beat(1, 2.8, 4.0, Talk)];
            (loop_s, gap_s, opening, why) = (8.0, 26.0, [2.4, 6.6], "wipes the water out of his eyes");
            word = Some((2.1, "FL(A)TCH".to_string()));
        }
        10 => {
            let at = v(31.0, 0.0, -31.0);
            let tray = v(31.0, 0.86, -31.62);
            k.prop(Cylinder, tray - Vec3::Y * 0.43, v(0.07, 0.86, 0.07), Vec3::ZERO, [0.30, 0.24, 0.16], MaterialId::Wood, "scene tea stand");
            k.prop(Cylinder, tray, v(0.62, 0.04, 0.62), Vec3::ZERO, [0.82, 0.66, 0.28], MaterialId::Steel, "scene tea tray");
            for (dx, dz) in [(-0.16f32, 0.05f32), (0.02, -0.14), (0.17, 0.06)] {
                k.prop(Cylinder, tray + v(dx, 0.08, dz), v(0.07, 0.12, 0.07), Vec3::ZERO, [0.42, 0.62, 0.30], MaterialId::Glass, "scene tea glass");
            }
            name = "Mint tea";
            actors = vec![who(10, at, 0.0)];
            beats = vec![hand(0, 0.0, 6.0, At(v(31.0, 1.5, -31.55)), Some(SceneProp::Teapot)), hand(0, 7.0, 2.5, Mouth, Some(SceneProp::Glass))];
            (loop_s, gap_s, opening, why) = (10.0, 12.0, [0.5, 9.5], "both hands busy, weapon slung");
            word = Some((0.8, "GL(OO)".to_string()));
        }
        11 => {
            let at = v(3.9, 0.0, -64.6);
            k.sign("NO SMOKING", v(4.6, 2.3, -61.12), PI, 0.2, [0.95, 0.95, 0.95], [0.70, 0.08, 0.08], None, "scene sign");
            name = "No smoking";
            actors = vec![who(10, at, -FRAC_PI_2)];
            beats = vec![beat(0, 0.0, 4.6, LightUp), beat(0, 6.0, 1.6, Smoke), hand(0, 8.0, 1.0, Chest, Some(SceneProp::Cigarette)), beat(0, 12.0, 1.6, Smoke)];
            (loop_s, gap_s, opening, why) = (15.0, 10.0, [2.4, 6.6], "night-blind from his own flame, looking at the water");
            word = Some((10.0, "CRR(I)".to_string()));
        }
        _ => return,
    }
    k.l.scenes.push(SceneDef { id: m * 10 + 1, name: name.into(), actors, beats, loop_s, gap_s, opening, why: why.into(), word });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{WalkGrid, EYE};
    use crate::maps::level;
    use co_core::Rank;

    #[test]
    fn scenes_stand_on_the_floor_and_can_be_played() {
        let mut bad = vec![];
        for id in 0..=11u32 {
            let l = level(id).unwrap();
            assert_eq!(l.scenes.len(), 1, "M{id}");
            let s = &l.scenes[0];
            let g = WalkGrid::build(&l);
            let reach = g.flood(g.nearest(l.player_spawn).unwrap());
            for (i, a) in s.actors.iter().enumerate() {
                let b = &l.bots[a.bot];
                let n = g.nearest(a.at).unwrap();
                let off = g.pos(n).distance(a.at);
                if !reach[n as usize] || off > 0.75 {
                    bad.push(format!("M{id} actor {i}: spot {:?} is {off:.2} m from the walk grid", a.at));
                }
                match g.astar(g.nearest(b.pos).unwrap(), n) {
                    Some((_, len)) if len < 45.0 => println!("M{id:>2} {} actor {i} bot {} ({} {:?}) walks {len:.0} m", s.name, a.bot, b.role, b.rank),
                    other => bad.push(format!("M{id} actor {i}: no short way from his post: {:?}", other.map(|o| o.1))),
                }
                for (j, c) in s.actors.iter().enumerate().take(i) {
                    if a.at.distance(c.at) < 0.9 {
                        bad.push(format!("M{id}: actors {j} and {i} stand inside each other"));
                    }
                }
            }
            for b in &s.beats {
                let a = &s.actors[b.actor];
                assert!(b.t + b.dur <= s.loop_s + 0.01, "M{id} beat {:?} runs past the loop", b.act);
                if matches!(b.act, Smoke | LightUp | Stretch) && l.bots[a.bot].rank == Rank::Elite {
                    bad.push(format!("M{id}: a Veteran plays {:?}", b.act));
                }
                assert_eq!(b.act == HandTo, b.hand.is_some(), "M{id}");
                if let Some(At(p)) = b.hand {
                    let d = p.distance(a.at + Vec3::Y * 1.42);
                    if d > 0.78 {
                        bad.push(format!("M{id}: hand point {p:?} is {d:.2} m from the shoulders"));
                    }
                }
            }
            assert!(s.opening[0] < s.opening[1] && s.opening[1] <= s.loop_s);
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// Seconds (at a 1.25 m/s sneak) of the scripted route that see each actor within 60 m, and how much of it lies behind him.
    #[test]
    fn scenes_can_be_seen_from_the_route() {
        for id in 1..=11u32 {
            let l = level(id).unwrap();
            let g = WalkGrid::build(&l);
            let route = crate::maps::tests::run_route(id);
            for (i, a) in l.scenes[0].actors.iter().enumerate() {
                let (mut seen, mut behind, mut near) = (0.0f32, 0.0f32, f32::MAX);
                let f = Vec3::new(-a.yaw.sin(), 0.0, -a.yaw.cos());
                for w in route.windows(2) {
                    let n = (w[0].distance(w[1]) / 0.5).ceil().max(1.0) as usize;
                    for k in 0..n {
                        let p = w[0].lerp(w[1], k as f32 / n as f32);
                        let d = p.distance(a.at);
                        if d < 60.0 && g.visible(p + Vec3::Y * EYE, a.at + Vec3::Y * 1.5) {
                            let step = w[0].distance(w[1]) / n as f32;
                            seen += step;
                            near = near.min(d);
                            if (p - a.at).dot(f) < 0.0 {
                                behind += step;
                            }
                        }
                    }
                }
                assert!(seen / 1.25 >= 6.0, "M{id} actor {i}: the route sees him for {:.1} s only", seen / 1.25);
                println!("M{id:>2} {:<18} actor {i}: seen {:>5.0} s, from behind {:>5.0} s, nearest {near:.0} m", l.scenes[0].name, seen / 1.25, behind / 1.25);
            }
        }
    }
}
