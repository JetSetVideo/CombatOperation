use super::*;
use crate::analysis::WalkGrid;
use crate::def::InteractiveKind;
use crate::maps::{all_level_ids, level, switches8};
use co_core::Ray;

fn bx(s: &SolidDef) -> Aabb {
    Aabb::from_center_half(s.center, s.size * 0.5)
}

fn all() -> impl Iterator<Item = (LevelDef, Secret8)> {
    all_level_ids().into_iter().filter_map(|id| level(id)).filter_map(|l| secret(&l).map(|s| (l, s)))
}

/// The level as the game has it: with the room, the panel shut or gone.
fn with(l: &LevelDef, s: &Secret8, shut: bool) -> LevelDef {
    let mut l = l.clone();
    l.solids.extend(s.solids.iter().cloned());
    if shut {
        l.solids.push(s.panel.solid.clone());
    }
    l
}

struct Walk {
    g: WalkGrid,
    f: Vec<bool>,
}

impl Walk {
    fn new(l: &LevelDef) -> Self {
        let g = WalkGrid::build(l);
        // `flood` lets a walker fall through a floor slab; nobody does that here.
        let covers: Vec<Aabb> = l.solids.iter().map(bx).collect();
        let falls_through = |a: Vec3, b: Vec3| a.y - b.y > 0.6 && covers.iter().any(|c| b.x > c.min.x && b.x < c.max.x && b.z > c.min.z && b.z < c.max.z && c.min.y > b.y + 0.5 && c.max.y < a.y + 0.05);
        let first = g.nearest(l.player_spawn).unwrap();
        let (mut f, mut stack, mut nb) = (vec![false; g.nodes.len()], vec![first], vec![]);
        f[first as usize] = true;
        while let Some(n) = stack.pop() {
            g.neighbours(n, &mut nb);
            for &(k, _) in &nb {
                if !f[k as usize] && !falls_through(g.pos(n), g.pos(k)) {
                    f[k as usize] = true;
                    stack.push(k);
                }
            }
        }
        Self { g, f }
    }
    fn reached(&self) -> impl Iterator<Item = Vec3> + '_ {
        (0..self.g.nodes.len()).filter(|n| self.f[*n]).map(|n| self.g.pos(n as u32))
    }
    /// A reached place from which a hand gets to `p`: the rule of `plugins/switches.rs`.
    fn hand(&self, l: &LevelDef, p: Vec3) -> Option<Vec3> {
        self.reached().find(|q| (p - *q).with_y(0.0).length() <= 1.5 && (0.2..2.2).contains(&(p.y - q.y)) && sees(l, *q + Vec3::Y * 1.62, p, 0.15))
    }
}

fn sees(l: &LevelDef, eye: Vec3, p: Vec3, spare: f32) -> bool {
    let d = p - eye;
    let ray = Ray::new(eye, d.normalize());
    !l.solids.iter().filter(|s| s.material != M::Glass).any(|s| bx(s).ray(&ray, (d.length() - spare).max(0.0)).is_some())
}

#[test]
fn one_secret_per_level_and_none_on_the_range() {
    let ids: Vec<u32> = all().map(|(_, s)| s.mission).collect();
    assert_eq!(ids, (0..=11).collect::<Vec<_>>());
    assert!(secret(&level(12).unwrap()).is_none());
}

/// Nobody gets in before the panel goes, everybody after, and the find is in reach of a hand.
#[test]
fn reachable_after_opening_and_not_before() {
    for (l, s) in all() {
        let m = s.mission;
        let inside = |p: Vec3| p.x > s.room.min.x && p.x < s.room.max.x && p.z > s.room.min.z && p.z < s.room.max.z && (p.y - s.room.min.y).abs() < 0.6;
        let shut = with(&l, &s, true);
        let w = Walk::new(&shut);
        assert!(!w.reached().any(inside), "M{m}: the room is open before anybody opened it");
        assert!(w.hand(&shut, s.latch).is_some(), "M{m}: nobody can reach the latch at {}", s.latch);
        assert!(w.hand(&shut, s.find.at).is_none(), "M{m}: the find can be taken through the wall");
        let open = with(&l, &s, false);
        let w = Walk::new(&open);
        assert!(w.reached().filter(|p| inside(*p)).count() >= 4, "M{m}: no room to stand inside, {}", w.reached().filter(|p| inside(*p)).count());
        let at = w.hand(&open, s.find.at).unwrap_or_else(|| panic!("M{m}: the find is out of reach"));
        assert!(inside(at) || (at - s.find.at).length() < 1.6, "M{m}");
    }
}

/// Two clues or more, of different kinds, each in plain sight of ground everybody can stand on before the secret is open.
#[test]
fn clues_are_honest() {
    for (l, s) in all() {
        let m = s.mission;
        let shut = with(&l, &s, true);
        let w = Walk::new(&shut);
        let mut kinds: Vec<_> = s.clues.iter().map(|c| c.kind as u8).collect();
        kinds.sort_unstable();
        kinds.dedup();
        assert!(kinds.len() >= 2, "M{m}: {:?}", s.clues);
        for c in &s.clues {
            assert!(!s.room.contains(c.at), "M{m}: {c:?} is inside");
            let n = w.reached().filter(|q| (1.0..8.0).contains(&q.distance(c.at)) && sees(&shut, *q + Vec3::Y * 1.62, c.at, 0.06)).count();
            assert!(n >= 6, "M{m}: {c:?} seen from {n} places");
            // Something is drawn there.
            let near = s.props.iter().chain(&s.before).any(|p| p.center.distance(c.at) < p.size.length() * 0.5 + 0.35);
            assert!(near, "M{m}: nothing is drawn at {c:?}");
        }
    }
}

/// Flat linear colour of a solid; without its own colour that of its material (`plugins/world.rs::material_color`).
fn flat(m: M, c: Option<[f32; 3]>) -> [f32; 3] {
    c.unwrap_or(match m {
        M::Wood | M::Plywood => srgb(0.72, 0.48, 0.26),
        M::Drywall | M::Plaster => srgb(0.92, 0.89, 0.80),
        M::Brick => srgb(0.70, 0.30, 0.22),
        M::Concrete | M::ReinforcedConcrete => srgb(0.66, 0.67, 0.66),
        M::Steel | M::SheetMetal => srgb(0.38, 0.45, 0.52),
        M::Sand => srgb(0.90, 0.80, 0.55),
        M::Dirt => srgb(0.55, 0.47, 0.33),
        _ => srgb(0.8, 0.8, 0.8),
    })
}

/// Colour of what stands behind `p`, seen along `d`: soot or enamel, else the nearest solid, else the ground.
fn behind(l: &LevelDef, s: &Secret8, p: Vec3, d: Vec3) -> Option<[f32; 3]> {
    let on = |x: &PropDef| (x.tag == "secret soot" || x.tag == "secret plate") && {
        let back = x.center - p;
        let side = back - d * back.dot(d);
        back.dot(d) > -0.03 && back.dot(d) < 0.25 && side.y.abs() < x.size.y * 0.5 && side.with_y(0.0).length() < x.size.x.max(x.size.z) * 0.5
    };
    if let Some(x) = s.props.iter().find(|x| on(x)) {
        return Some(x.color);
    }
    let ray = Ray::new(p - d * 0.03, d);
    // The boards of a floor and the mat under a cable are pieces, not solids.
    let mats = l.props.iter().filter(|x| x.shape == S::Box && x.rot == Vec3::ZERO).map(|x| (x.center, x.size, x.color));
    let mats = mats.chain(s.props.iter().filter(|x| x.tag == "secret mat").map(|x| {
        let [a, b] = ends(x);
        ((a + b) * 0.5, (b - a).abs().max(Vec3::new(if x.size.x > 0.2 && (b - a).x.abs() < 0.1 { 0.3 } else { 0.02 }, 0.02, 0.02)), x.color)
    }));
    let mats = mats.filter_map(|(c, size, col)| Aabb::from_center_half(c, size * 0.5).ray(&ray, 0.25).map(|h| (h.t_enter, col)));
    let hit = l.solids.iter().filter(|x| x.material != M::Glass).filter_map(|x| bx(x).ray(&ray, 0.25).map(|h| (h.t_enter, flat(x.material, x.color)))).chain(mats).min_by(|a, b| a.0.total_cmp(&b.0));
    hit.map(|h| h.1).or((d.y < -0.9 && p.y < 0.2).then_some(l.ground_color))
}

/// Two ends of a straight piece.
fn ends(p: &PropDef) -> [Vec3; 2] {
    let h = Quat::from_rotation_y(p.rot.x) * Quat::from_rotation_x(p.rot.y) * Quat::from_rotation_z(p.rot.z) * Vec3::Y * p.size.y * 0.5;
    [p.center - h, p.center + h]
}

/// Paint that marks the way stands out from what it is on, and the chalk is read from 4 m: big, in sight, without a glow.
#[test]
fn marks_stand_out() {
    let mut faults = vec![];
    for (l, s) in all() {
        let m = s.mission;
        let shut = with(&l, &s, true);
        let w = Walk::new(&shut);
        let mut seen = std::collections::BTreeMap::<&str, f32>::new();
        for p in s.props.iter().chain(&s.before) {
            let tag = p.tag.split(" sign:").next().unwrap();
            // Contrast at least: chalk and figures 4.5, traces on the floor 1.8, cables 2.
            let (min, dirs) = match tag {
                "secret chalk" => (4.5, vec![-s.latch_out]),
                "secret figure" => (4.5, vec![-(Quat::from_rotation_y(p.rot.x) * Vec3::Z)]),
                "secret print" | "secret scratch" | "secret groove" | "secret water" => (1.8, vec![Vec3::NEG_Y]),
                "secret cable" => (2.0, vec![Vec3::NEG_Y, Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]),
                _ => continue,
            };
            for d in dirs {
                // Ends of a cable go into things on purpose: only its middle is asked.
                let Some(on) = behind(&shut, &s, p.center, d) else { continue };
                let c = contrast(luminance(p.color), luminance(on));
                let e = seen.entry(tag).or_insert(f32::MAX);
                *e = e.min(c);
                if c < min {
                    faults.push(format!("M{m}: {tag} at {:.2} has contrast {c:.2} on {on:.2?}, wanted {min}", p.center));
                }
            }
        }
        println!("M{m} {seen:.1?}");
        assert!(seen.contains_key("secret chalk"), "M{m}: the chalk hangs in the air");
        let chalk: Vec<_> = s.props.iter().filter(|p| p.tag == "secret chalk").collect();
        assert_eq!(chalk.len(), 3, "M{m}");
        assert!(chalk.iter().all(|p| p.emissive == 0.0 && p.size.x >= 0.05), "M{m}: the chalk glows or is thin");
        assert!(chalk[..2].iter().all(|p| p.size.y >= 0.28), "M{m}");
        // At least three places 3.5 to 5 m away, out of reach of the tag (1.6 m), from which the whole mark is free.
        let far = w.reached().filter(|q| (3.5..5.0).contains(&(*q - chalk[0].center).with_y(0.0).length()) && chalk.iter().all(|c| sees(&shut, *q + Vec3::Y * 1.62, c.center + s.latch_out * 0.02, 0.0))).count();
        assert!(far >= 3, "M{m}: the chalk is seen from {far} places 4 m away");
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Every cable that is a clue is ONE run from the thing that is worked (or its lamp) to what it moves. M5: from lever 7 to the hut.
#[test]
fn cables_join_both_ends() {
    let near = |p: Vec3, [a, b]: [Vec3; 2]| {
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a.lerp(b, t))
    };
    // Pieces that hang together with the piece at `from`.
    let run = |rods: &[[Vec3; 2]], from: Vec3| -> Vec<[Vec3; 2]> {
        let mut got: Vec<_> = rods.iter().filter(|r| near(from, **r) < 0.6).copied().collect();
        while let Some(n) = rods.iter().find(|r| !got.contains(r) && got.iter().any(|g| r.iter().any(|p| near(*p, *g) < 0.03) || g.iter().any(|p| near(*p, **r) < 0.03))) {
            got.push(*n);
        }
        got
    };
    let mut done = vec![];
    for (l, s) in all() {
        let m = s.mission;
        let rods: Vec<_> = s.props.iter().filter(|p| p.tag == "secret cable").map(ends).collect();
        if rods.is_empty() {
            continue;
        }
        let p = &s.panel.solid;
        // Where it has to arrive: M8's comes from the street into the box, the others go from the hand to the panel.
        let to = |q: Vec3| q.distance(q.clamp(p.center - p.size * 0.5, p.center + p.size * 0.5));
        let joined = |rods: &[[Vec3; 2]]| {
            let r = run(rods, s.latch);
            let hand = r.iter().any(|x| near(s.latch, *x) < 0.6);
            let end = if m == 8 { r.iter().flatten().any(|q| q.distance(v(14.6, 18.95, -5.3)) < 0.1) } else { r.iter().flatten().any(|q| to(*q) < 0.6) };
            hand && end
        };
        assert!(joined(&rods), "M{m}: the cable does not join both ends");
        // Control: one piece out of the middle is missed.
        if m == 5 {
            for i in 1..rods.len() - 1 {
                let mut cut = rods.clone();
                cut.remove(i);
                assert!(!joined(&cut), "M5: nobody misses piece {i}");
            }
            // Out of doors and at the lever it is in sight.
            let shut = with(&l, &s, true);
            let w = Walk::new(&shut);
            for [a, b] in &rods {
                let mid = a.lerp(*b, 0.5);
                let n = w.reached().filter(|q| q.distance(mid) < 9.0 && sees(&shut, *q + Vec3::Y * 1.62, mid, 0.08)).count();
                assert!(n >= 6, "M5: piece at {mid} seen from {n} places");
            }
            // And a 7 stands at both ends.
            let sevens: Vec<_> = s.props.iter().filter(|p| p.tag.ends_with("sign:7")).map(|p| p.center).collect();
            assert!(sevens.iter().any(|q| q.distance(s.latch) < 1.0) && sevens.iter().any(|q| s.room.center().distance(*q) < 3.0));
        }
        done.push(m);
    }
    assert_eq!(done, [2, 5, 8, 11]);
}

/// M11: from one place 3.5 to 5 m away he sees dial, chalk, and both hoses at the safe and on the wall, and the lamp hangs clear of them.
#[test]
fn the_safe_and_the_panel_are_seen_together() {
    let l = level(11).unwrap();
    let s = secret(&l).unwrap();
    let shut = with(&l, &s, true);
    let mut marks: Vec<Vec3> = s.props.iter().filter(|p| p.tag == "secret chalk").map(|p| p.center + s.latch_out * 0.02).collect();
    assert!(s.props.iter().filter(|p| p.tag == "secret chalk").all(|p| p.center.y - p.size.y * 0.5 > 0.0), "the chalk is in the floor");
    let lamp = s.lamp_before.unwrap().pos;
    assert!(marks.iter().chain([&s.latch]).all(|p| p.distance(lamp) > 0.6), "the halo of the lamp covers the dial or the chalk");
    marks.push(s.latch + s.latch_out * 0.05);
    let hoses: Vec<_> = s.props.iter().filter(|p| p.tag == "secret cable").map(|p| p.center).collect();
    let n = Walk::new(&shut).reached().filter(|q| {
        let eye = *q + Vec3::Y * 1.62;
        let part = |at: &dyn Fn(Vec3) -> bool| hoses.iter().filter(|h| at(**h) && sees(&shut, eye, **h, 0.08)).count() >= 2;
        (3.5..5.0).contains(&(*q - s.latch).with_y(0.0).length()) && marks.iter().all(|m| sees(&shut, eye, *m, 0.0)) && part(&|h| h.y < 0.3) && part(&|h| h.y > 1.0)
    }).count();
    assert!(n >= 2, "seen together from {n} places");
}

/// Does the way from `a` to `b` pass within 0.8 m of `s`?
fn seg(a: Vec3, b: Vec3, s: &SolidDef) -> bool {
    let c = bx(s);
    (0..=400).any(|i| {
        let q = a.lerp(b, i as f32 / 400.0) + Vec3::Y * 0.9;
        q.distance(q.clamp(c.min, c.max)) < 0.8
    })
}

/// Every leg of the scripted run and of the patrols.
fn legs(l: &LevelDef) -> Vec<(Vec3, Vec3)> {
    let mut legs: Vec<(Vec3, Vec3)> = crate::maps::tests::run_route(l.mission_id).windows(2).map(|w| (w[0], w[1])).collect();
    for b in &l.bots {
        let mut p = vec![b.pos];
        p.extend(&b.patrol);
        p.push(b.patrol.first().copied().unwrap_or(b.pos));
        legs.extend(p.windows(2).map(|w| (w[0], w[1])));
    }
    legs
}

/// Controls: the checks of this file object to a secret that is wrong.
#[test]
fn the_checks_see_a_fault() {
    let l = level(1).unwrap();
    let s = secret(&l).unwrap();
    // A wall forgotten: he walks in with the panel shut.
    let mut open = s.clone();
    open.solids.remove(open.solids.iter().position(|x| x.size.z > 2.0 && x.tag == "secret wall").unwrap());
    let inside = |p: Vec3| p.x > s.room.min.x && p.x < s.room.max.x && p.z > s.room.min.z && p.z < s.room.max.z && p.y < 0.6;
    assert!(Walk::new(&with(&l, &open, true)).reached().any(inside), "a missing wall goes unseen");
    // A clue behind the panel: nobody sees it from outside.
    let shut = with(&l, &s, true);
    let seen = |at: Vec3| Walk::new(&shut).reached().filter(|q| q.distance(at) < 8.0 && sees(&shut, *q + Vec3::Y * 1.62, at, 0.06)).count();
    assert_eq!(seen(s.room.center()), 0, "a clue inside counts as seen");
    assert!(seen(s.clues[0].at) > 0);
    // The room on the first leg of the scripted run.
    let (a, b) = legs(&l)[0];
    let moved = SolidDef { center: a.lerp(b, 0.5) + Vec3::Y, ..s.solids[0].clone() };
    assert!(seg(a, b, &moved) && !seg(a, b, &s.solids[0]));
}

/// Never on or across a scripted route or a patrol, and nobody loses a way because of it.
#[test]
fn routes_and_patrols_do_not_notice() {
    for (l, s) in all() {
        let m = s.mission;
        let legs = legs(&l);
        for x in s.solids.iter().chain([&s.panel.solid]) {
            for (a, b) in &legs {
                assert!(!seg(*a, *b, x), "M{m}: {} at {} is in the way of {a} .. {b}", x.tag, x.center);
            }
        }
        for e in l.entrances.iter().chain(&crate::missions::entrances_for(&l)) {
            assert!(s.room.center().distance(e.pos) > 3.5, "M{m}: {:?} lands on it", e.kind);
        }
        for o in &l.objectives {
            assert!(!s.room.contains(o.pos + Vec3::Y * 0.5), "M{m}: objective {} is locked in", o.id);
        }
        // Whoever could be reached before is reached with the room there, shut.
        let (before, after) = (Walk::new(&l), Walk::new(&with(&l, &s, true)));
        let marks = l.objectives.iter().map(|o| o.pos).chain(l.bots.iter().flat_map(|b| b.patrol.iter().copied().chain([b.pos]))).chain([l.end_zone.center().with_y(l.end_zone.min.y)]);
        for p in marks {
            let at = |w: &Walk| w.reached().any(|q| q.distance(p) < 1.2);
            assert!(!at(&before) || at(&after), "M{m}: {p} is cut off");
        }
    }
}

/// The room stands in free air: no wall of the level in it, no window, door, box, barrel or lamp swallowed by it.
#[test]
fn it_stands_in_free_air() {
    for (l, s) in all() {
        let m = s.mission;
        let air = Aabb::new(s.room.min + Vec3::splat(0.03), s.room.max - Vec3::splat(0.03));
        for x in &l.solids {
            assert!(!bx(x).intersects(&air), "M{m}: {} {}..{} stands in the room", x.tag, bx(x).min, bx(x).max);
        }
        for x in s.solids.iter().chain([&s.panel.solid]) {
            let b = Aabb::from_center_half(x.center, x.size * 0.5 - Vec3::splat(0.02));
            for i in l.interactives.iter().filter(|i| i.kind != InteractiveKind::Water) {
                assert!(!Aabb::from_center_half(i.center, i.size * 0.5).intersects(&b), "M{m}: {} covers {:?} {}", x.tag, i.kind, i.center);
            }
            for i in switches8::boxes(&l) {
                assert!(!Aabb::from_center_half(i.pos + i.out * 0.3, Vec3::splat(0.3)).intersects(&b), "M{m}: {} covers {i:?}", x.tag);
            }
            for i in switches8::doors(&l) {
                assert!(!Aabb::from_center_half(i.center, i.size * 0.5 + Vec3::new(0.7, 0.0, 0.7)).intersects(&b), "M{m}: {} blocks {i:?}", x.tag);
            }
            for i in &l.phys_props {
                assert!(x.center.distance(i.pos) > x.size.length() * 0.5 || !Aabb::from_center_half(i.pos + Vec3::Y * 0.5, Vec3::splat(0.6)).intersects(&b), "M{m}: {} on {:?}", x.tag, i.kind);
            }
        }
        // And the latch does not fight with another thing for the same hand.
        for i in l.interactives.iter().filter(|i| matches!(i.kind, InteractiveKind::LightSwitch | InteractiveKind::Door | InteractiveKind::Alarm | InteractiveKind::Document)) {
            assert!(i.center.distance(s.latch) > 1.2, "M{m}: {:?} beside the latch", i.kind);
        }
    }
}

/// The panel fills its gap when shut, and leaves it when open.
#[test]
fn the_panel_goes_where_it_should() {
    for (l, s) in all() {
        let (m, p) = (l.mission_id, &s.panel);
        assert_eq!(p.pose(0.0).0, p.solid.center, "M{m}");
        let half = |k: f32| {
            let (c, q, sc) = p.pose(k);
            let h = p.solid.size * sc * 0.5;
            (c, (q * Vec3::X * h.x).abs() + (q * Vec3::Y * h.y).abs() + (q * Vec3::Z * h.z).abs())
        };
        let (c, h) = half(1.0);
        let gap = Aabb::from_center_half(p.solid.center - Vec3::Y * 0.1, Vec3::new(0.25, 0.8, 0.25));
        assert!(!Aabb::from_center_half(c, h).intersects(&gap), "M{m}: open panel at {c} still fills the gap");
        // It never sinks into the floor.
        for i in 0..=20 {
            let (c, h) = half(i as f32 / 20.0);
            assert!(c.y - h.y > s.room.min.y - 0.02, "M{m} at {i}");
        }
    }
}

/// Words fit the card and the page, and the font has every letter. The year is the year of the mission.
#[test]
fn texts_are_short_and_of_their_year() {
    let mut titles = vec![];
    for (_, s) in all() {
        let (m, f) = (s.mission, &s.find);
        let year = crate::def::CANON.iter().find(|c| c.0 == m).map_or(1965, |c| c.1);
        assert_eq!(f.year, year, "M{m}");
        assert!(f.title.len() <= 22 && f.text.len() <= 130 && s.word.len() <= 12, "M{m}: {} {} {}", f.title.len(), f.text.len(), s.word.len());
        assert!((f.title.to_string() + f.text + s.word).is_ascii(), "M{m}");
        // The thread that joins the twelve.
        assert!(["A.V.", "Voss", "Alaric"].iter().any(|w| f.text.contains(w)), "M{m}");
        titles.push((f.title, s.word));
    }
    titles.sort_unstable();
    titles.dedup_by_key(|t| t.0);
    assert_eq!(titles.len(), 12);
}

/// The bonus counts once, moves no other number, and a perfect mission is an S without it.
#[test]
fn the_bonus_counts_once() {
    use crate::scoring::{score, ObjectiveResult, RunStats};
    let l = level(1).unwrap();
    let s = secret(&l).unwrap();
    let stats = RunStats { completed: true, elapsed_s: 300.0, par_time_s: 300.0, objectives: vec![ObjectiveResult { id: 1, score: 1000, optional: false, done: true }], ..Default::default() };
    let plain = score(&stats);
    assert_eq!(plain.grade, 'S');
    let mut card = plain.clone();
    for _ in 0..3 {
        s.pay(&mut card, true);
    }
    assert_eq!((card.total, card.style, card.style_lines.len()), (plain.total + PTS_SECRET, plain.style + PTS_SECRET, plain.style_lines.len() + 1));
    assert!((card.percent - card.total as f32 / (plain.total as f32 / plain.percent)).abs() < 1e-5);
    assert_eq!(card.total, card.objectives + card.speed + card.accuracy + card.style);
    // A run that failed stays an F, whatever he found.
    let mut dead = score(&RunStats { completed: false, ..stats });
    s.pay(&mut dead, false);
    assert_eq!(dead.grade, 'F');
    let mut none = score(&RunStats::default());
    s.pay(&mut none, false);
    assert!(none.percent.is_finite() && none.total == PTS_SECRET);
}

/// Cheap: a handful of solids, a budget of pieces.
#[test]
fn budgets() {
    for (_, s) in all() {
        let n = s.props.len() + s.before.len() + s.after.len() + s.panel.look.len();
        assert!(s.solids.len() <= 12 && n <= 260, "M{}: {} solids, {n} pieces", s.mission, s.solids.len());
        println!("M{} {} solids {n} pieces, {} clues", s.mission, s.solids.len(), s.clues.len());
    }
}
