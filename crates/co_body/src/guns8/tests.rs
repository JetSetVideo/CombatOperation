use super::*;
use crate::gear::{gun_spec, GunBox, PartMat, Shape};

/// Catalogue as in `co_combat` (which depends on this crate, so it cannot be read here): id, length, can, first year.
pub const ALL: [(&str, f32, bool, u16); 24] = [
    ("dart", 0.34, true, 1960), ("p22s", 0.30, true, 1950), ("p765", 0.17, false, 1950), ("p9", 0.20, false, 1950), ("p45", 0.22, false, 1950),
    ("r357", 0.28, false, 1955), ("r357s", 0.18, false, 1960), ("smg9s", 0.62, false, 1950), ("smg45", 0.85, false, 1950), ("smg9c", 0.55, false, 1965),
    ("br762", 1.05, false, 1950), ("ar762", 0.88, false, 1955), ("ar556", 0.99, false, 1965), ("cb556", 0.80, false, 1995), ("sg12p", 1.0, false, 1950),
    ("sg12d", 0.65, false, 1950), ("sn762", 1.12, false, 1955), ("sn338", 1.25, false, 1990), ("am50", 1.45, false, 1985), ("xbow", 0.80, false, 1950),
    ("gl40", 0.73, false, 1961), ("frag", 0.12, false, 1950), ("flash", 0.12, false, 1977), ("smoke", 0.12, false, 1950),
];

fn specs() -> Vec<(&'static str, GunSpec)> {
    ALL.iter().map(|(id, l, can, y)| (*id, gun_spec(GunFamily::from_id(id).unwrap(), *l, *can, *y))).collect()
}
fn spec(id: &str) -> GunSpec {
    specs().into_iter().find(|s| s.0 == id).unwrap().1
}

/// Distance from `p` to the nearest part of the contract model, 0 inside.
fn outside(spec: &GunSpec, p: Vec3) -> f32 {
    spec.parts.iter().map(|q| {
        let v = q.rot.inverse() * (p - q.center);
        let h = q.size * 0.5;
        match q.shape {
            Shape::Cyl => {
                let r = Vec2::new(v.x, v.y).length() - h.x;
                Vec2::new(r.max(0.0), (v.z.abs() - h.z).max(0.0)).length()
            }
            _ => (v.abs() - h).max(Vec3::ZERO).length(),
        }
    }).fold(f32::MAX, f32::min)
}

#[test]
fn every_gun_is_closed_lawful_and_inside_its_budget() {
    let mut bad = vec![];
    for (id, s) in specs() {
        for lod in [Lod::Near, Lod::Far] {
            let mut most = 0;
            for seed in 0..12 {
                for year in [1954, 1975, 1995, 2014] {
                    let g = model(&s, &Look::new(seed, year), lod);
                    most = most.max(g.tris());
                    if seed < 2 {
                        for (n, m) in std::iter::once(("base".to_string(), &g.base)).chain(g.parts.iter().map(|p| (format!("{:?}", p.moving), &p.mesh))) {
                            let r = m.check();
                            if !r.solid() || !r.lawful() {
                                bad.push(format!("{id} {lod:?} {n}: {r:?}"));
                            }
                        }
                    }
                }
            }
            println!("{id} {lod:?} {most}");
            if most > if lod == Lod::Near { MAX_TRIS } else { MAX_TRIS_FAR } {
                bad.push(format!("{id} {lod:?}: {most} triangles"));
            }
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.join("\n"));
}

/// Hands, shoulder, muzzle: the drawn gun is where MOTION, the flash and the disarm box think it is.
#[test]
fn the_drawn_gun_keeps_the_points_of_the_contract() {
    let mut bad = vec![];
    for (id, s) in specs().into_iter().filter(|s| !s.1.family.is_grenade()) {
        for seed in 0..10 {
            for lod in [Lod::Near, Lod::Far] {
                let m = model(&s, &Look::new(seed, 1995), lod).whole();
                let (lo, hi) = m.bounds();
                let mut say = |t: String| bad.push(format!("{id} {lod:?}: {t}"));
                if (-lo.z - s.length).abs() > 0.004 {
                    say(format!("muzzle at {:.3} of {:.3}", -lo.z, s.length));
                }
                if s.long_gun && hi.z.abs() > 0.004 {
                    say(format!("butt at {:.3}", hi.z));
                }
                // The palm closes around something solid.
                let g = s.grip_point();
                // (A revolver's palm point lies in front of its slanted handle, in the contract too: 1.2 cm.)
                let near = |r: f32| (0..26).any(|i| m.winding(g + Vec3::new(0.0, (i as f32).cos(), (i as f32).sin()) * r) > 0.5);
                if m.winding(g) < 0.5 && !(s.family == GunFamily::Revolver && near(0.012)) {
                    say(format!("no handle at the grip {g}"));
                }
                // The support palm lies on steel or wood, not on air: a surface within 2.2 cm of its point.
                if s.long_gun {
                    let f = s.foregrip_point();
                    let d = m.triangles().iter().map(|t| {
                        let p = t.map(|i| m.pos[i as usize]);
                        (0..=8).flat_map(|i| (0..=8 - i).map(move |j| (i as f32 / 8.0, j as f32 / 8.0))).map(|(u, v)| (p[0] + (p[1] - p[0]) * u + (p[2] - p[0]) * v).distance(f)).fold(f32::MAX, f32::min)
                    }).fold(f32::MAX, f32::min);
                    if d > 0.022 {
                        say(format!("fore-grip {:.1} cm off", d * 100.0));
                    }
                }
                // Behind the firing hand nothing sticks out of the shape that was fitted to cheek, shoulder and chest.
                // The slack sling is cloth and gives way.
                let bare = model(&s, &Look { sling: false, ..Look::new(seed, 1995) }, lod).whole();
                let out = bare.pos.iter().filter(|p| -p.z < s.grip_from_butt - 0.03).map(|p| (outside(&s, *p), *p)).fold((0.0, Vec3::ZERO), |a, b| if b.0 > a.0 { b } else { a });
                if s.long_gun && out.0 > 0.012 {
                    say(format!("butt {:.1} cm outside the fitted shape at {}", out.0 * 100.0, out.1));
                }
                let b = GunBox::of(&s, (Vec3::ZERO, Quat::IDENTITY));
                let far = m.pos.iter().map(|p| ((*p - b.centre).abs() - b.half).max_element()).fold(f32::MIN, f32::max);
                if far > 0.02 {
                    say(format!("{:.1} cm outside the disarm box", far * 100.0));
                }
            }
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.join("\n"));
}

/// A finger fits through every trigger guard: the middle of the opening is air, the bar under it is steel.
#[test]
fn trigger_guards_have_a_hole() {
    for (id, s) in specs().into_iter().filter(|s| !s.1.family.is_grenade()) {
        let m = model(&s, &Look::plain(1965), Lod::Near).whole();
        let tris: Vec<[Vec3; 3]> = m.triangles().iter().map(|t| t.map(|i| m.pos[i as usize])).collect();
        // Look through the gun from the side, on a 2 mm grid in front of the hand.
        let hit = |z: f32, y: f32| {
            tris.iter().any(|t| {
                let p = t.map(|v| Vec2::new(v.z - z, v.y - y));
                let (a, b, c) = (p[0].perp_dot(p[1]), p[1].perp_dot(p[2]), p[2].perp_dot(p[0]));
                (a > 0.0 && b > 0.0 && c > 0.0) || (a < 0.0 && b < 0.0 && c < 0.0)
            })
        };
        // Air with steel below it and in front of it.
        let holes = (0..40).flat_map(|i| (0..40).map(move |j| (i, j))).filter(|(i, j)| {
            let (sx, y) = (s.grip_from_butt + 0.012 + *i as f32 * 0.002, -0.024 - *j as f32 * 0.0015);
            !hit(-sx, y) && (1..14).any(|k| hit(-sx, y - k as f32 * 0.002)) && (1..24).any(|k| hit(-(sx + k as f32 * 0.002), y)) && (1..24).any(|k| hit(-sx, y + k as f32 * 0.002))
        }).count();
        // 3 mm2 per cell.
        assert!(holes * 3 > 250, "{id}: opening {} mm2", holes * 3);
    }
}

/// Every moving part really moves, by what the eye can follow, ends where it began, and never leaves on a bad number.
#[test]
fn moving_parts_travel_and_come_home() {
    for (id, s) in specs().into_iter().filter(|s| !s.1.family.is_grenade()) {
        let g = model(&s, &Look::plain(1995), Lod::Near);
        let must: &[Moving] = match s.family {
            GunFamily::Pistol => &[Moving::Slide, Moving::Hammer, Moving::Magazine, Moving::Safety],
            GunFamily::Revolver => &[Moving::Hammer, Moving::Cylinder],
            GunFamily::DartGun => &[Moving::Break],
            GunFamily::PumpShotgun => &[Moving::Pump, Moving::Slide],
            GunFamily::DoubleShotgun => &[Moving::Hammer, Moving::Break],
            GunFamily::BoltSniper => &[Moving::BoltHandle],
            GunFamily::Launcher => &[Moving::Break],
            GunFamily::Crossbow => &[],
            GunFamily::ModernAssault | GunFamily::Carbine => &[Moving::Slide, Moving::Magazine, Moving::Cover],
            _ => &[Moving::Slide, Moving::Magazine],
        };
        for m in must {
            let p = g.part(*m).unwrap_or_else(|| panic!("{id} has no {m:?}"));
            assert!(!p.mesh.faces.is_empty(), "{id} {m:?} is empty");
        }
        assert!(g.parts.len() <= 5, "{id}: {} moving parts, GEAR has five places", g.parts.len());
        for p in &g.parts {
            let way = |t: f32| { let (o, q) = p.travel.at(t); p.mesh.pos.iter().map(|v| (o + q * *v).distance(*v)).fold(0.0, f32::max) };
            assert!(way(0.0) < 1e-5 && way(f32::NAN) < 1e-5 && way(-3.0) < 1e-5, "{id} {:?} does not rest", p.moving);
            assert!((0.004..0.5).contains(&way(1.0)), "{id} {:?} moves {} m", p.moving, way(1.0));
            assert!((way(9.0) - way(1.0)).abs() < 1e-5);
            // No jump on the way: 100 steps, none longer than a tenth of the whole.
            let mut last = p.travel.at(0.0);
            for i in 1..=100 {
                let now = p.travel.at(i as f32 / 100.0);
                let v = p.mesh.pos[0];
                assert!((now.0 + now.1 * v).distance(last.0 + last.1 * v) < 0.02, "{id} {:?} jumps", p.moving);
                last = now;
            }
            // Slides and bolts run to the rear, never past the butt line of a shouldered gun by more than their knob.
            if matches!(p.moving, Moving::Slide | Moving::Pump) {
                assert!(p.travel.shift.z > 0.02 && p.travel.shift.z < 0.09, "{id}");
            }
        }
    }
}

/// F3: same seed, same gun; neighbours differ to the eye; any seed and year stays in bounds.
#[test]
fn looks_are_seeded_and_bounded() {
    for year in [1954u16, 1965, 1972, 1988, 1997, 2010] {
        for seed in (0..400).chain([u32::MAX - 1, u32::MAX, 1 << 31]) {
            let l = Look::new(seed, year);
            assert_eq!(l, Look::new(seed, year));
            assert!((0.15..=1.0).contains(&l.wear), "{l:?}");
            for k in 0..3 {
                assert!((WALNUT[k].min(BEECH[k])..=WALNUT[k].max(BEECH[k])).contains(&l.wood[k]), "{l:?}");
            }
            assert!(year >= 1972 || l.sight == SightKind::Iron, "a white dot in {year}");
            assert!(year >= 1990 || !matches!(l.sight, SightKind::Tube | SightKind::Window), "a red dot in {year}");
        }
        for a in 0..LOOKS {
            let (x, y) = (Look::new(a, year), Look::new((a + 1) % LOOKS, year));
            let tone = (0..3).map(|k| (x.wood[k] as f32 - y.wood[k] as f32).abs()).sum::<f32>();
            assert!(tone > 25.0 || x.sling != y.sling || x.tape != y.tape, "{a} and its neighbour look alike: {tone} {x:?} {y:?}");
        }
    }
    let s = spec("ar762");
    let g = |seed| model(&s, &Look::new(seed, 1965), Lod::Near).whole();
    assert_eq!(g(3), g(3));
    assert_ne!(g(3), g(4));
}

/// Outlines of different weapons differ: overlap of the filled side views, both laid butt to butt.
#[test]
fn no_two_weapons_share_an_outline() {
    let ids = ["p765", "p9", "p45", "p22s", "r357", "smg9s", "smg45", "smg9c", "br762", "ar762", "ar556", "cb556", "sg12p", "sn762", "sn338", "am50", "xbow", "gl40"];
    let shot = |id: &str| {
        let s = spec(id);
        // Scaled to the same length: size alone must not carry it.
        let m = model(&s, &Look::plain(1965), Lod::Near).whole();
        let mut on = vec![false; 160 * 80];
        for t in m.triangles() {
            let p = t.map(|i| { let v = m.pos[i as usize] / s.length; Vec2::new(-v.z * 150.0 + 5.0, v.y * 150.0 + 50.0) });
            let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
            for y in lo.y.max(0.0) as usize..=(hi.y as usize).min(79) {
                for x in lo.x.max(0.0) as usize..=(hi.x as usize).min(159) {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let e = [(p[1] - p[0]).perp_dot(q - p[0]), (p[2] - p[1]).perp_dot(q - p[1]), (p[0] - p[2]).perp_dot(q - p[2])];
                    if e.iter().all(|v| *v >= 0.0) || e.iter().all(|v| *v <= 0.0) {
                        on[y * 160 + x] = true;
                    }
                }
            }
        }
        on
    };
    let all: Vec<_> = ids.iter().map(|i| shot(i)).collect();
    let mut worst = (0.0f32, "", "");
    for a in 0..ids.len() {
        for b in a + 1..ids.len() {
            let both = all[a].iter().zip(&all[b]).filter(|p| *p.0 && *p.1).count() as f32;
            let any = all[a].iter().zip(&all[b]).filter(|p| *p.0 || *p.1).count() as f32;
            if both / any > worst.0 {
                worst = (both / any, ids[a], ids[b]);
            }
        }
    }
    println!("most alike: {worst:?}");
    assert!(worst.0 < 0.88, "{worst:?}");
}

/// Every shot is seen as one stroke, at every rate of fire and frame rate in the game, and the part is home before the next.
#[test]
fn a_shot_works_the_action_once() {
    let base = WorkIn { dt: 0.0, shot: false, empty: false, cycle_s: 0.1, open01: 0.0, rack01: 0.0, aiming: false };
    for rpm in [35.0f32, 45.0, 60.0, 180.0, 420.0, 600.0, 800.0] {
        for fps in [30.0f32, 60.0, 120.0] {
            let cycle = 60.0 / rpm;
            for (a, m) in [(Action8::SelfLoading, Moving::Slide), (Action8::Manual, Moving::Pump), (Action8::Manual, Moving::BoltHandle)] {
                if a == Action8::Manual && rpm > 60.0 {
                    continue;
                }
                let (mut w, mut peak, mut home, mut t, mut next) = (Work::default(), 0.0f32, 1.0f32, 0.0f32, 0.0f32);
                for _ in 0..(cycle * fps * 6.0) as usize + 12 {
                    let shot = t >= next;
                    if shot {
                        home = home.min(1.0 - w.t(m, a));
                        next += cycle;
                    }
                    w.step(WorkIn { dt: 1.0 / fps, shot, cycle_s: cycle, ..base });
                    let v = w.t(m, a);
                    assert!((0.0..=1.0).contains(&v));
                    peak = peak.max(v);
                    t += 1.0 / fps;
                }
                assert!(peak > 0.55, "{m:?} {rpm} rpm at {fps} fps: seen {peak}");
                if fps > 100.0 {
                    assert!(home > 0.75, "{m:?} {rpm} rpm: still {} open at the next shot", 1.0 - home);
                }
            }
        }
    }
    // Nonsense in, nothing out of range.
    use Moving::*;
    let mut w = Work::default();
    for v in [f32::NAN, f32::INFINITY, -5.0, 1e9] {
        w.step(WorkIn { dt: v, cycle_s: v, open01: v, rack01: v, aiming: true, ..base });
        for m in [Slide, Hammer, Magazine, Safety, BoltHandle, Pump, Cylinder, Break, Cover] {
            for a in [Action8::SelfLoading, Action8::Manual, Action8::Revolver] {
                assert!((0.0..=1.0).contains(&w.t(m, a)), "{m:?} {v}");
            }
        }
    }
    // Empty pistol: the slide stays back until there are rounds again.
    w = Work::default();
    w.step(WorkIn { empty: true, ..base });
    assert!(w.t(Slide, Action8::SelfLoading) > 0.9);
    w.step(base);
    assert!(w.t(Slide, Action8::SelfLoading) < 0.01);
}

/// Gate 8.2: a shot in every frame must not freeze the bolt, neither shut nor open.
#[test]
fn the_bolt_moves_at_any_frame_rate() {
    for rpm in [400.0f32, 600.0, 800.0, 1100.0] {
        for fps in [4.0f32, 6.0, 8.0, 10.0, 12.0, 13.4, 15.0, 20.0, 30.0, 60.0, 144.0] {
            let (cycle, dt) = (60.0 / rpm, 1.0 / fps);
            // The clock of `combat.rs`: at most one shot a frame, the rest of a long frame is lost.
            let (mut w, mut wait, mut seen) = (Work::default(), 0.0f32, vec![]);
            for _ in 0..(fps * 2.0) as usize {
                wait = (wait - dt).max(0.0);
                let shot = wait <= 0.0;
                if shot {
                    wait = cycle;
                }
                w.step(WorkIn { dt, shot, empty: false, cycle_s: cycle, open01: 0.0, rack01: 0.0, aiming: true });
                seen.push(w.t(Moving::Slide, Action8::SelfLoading));
            }
            // In every stretch of two shots (and three frames at least) it is seen back and seen home.
            let n = ((2.0 * cycle / dt).ceil() as usize + 1).max(3);
            for s in seen.windows(n) {
                let (lo, hi) = s.iter().fold((1.0f32, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
                assert!(hi > 0.6 && lo < 0.35, "{rpm} rpm at {fps} fps: bolt between {lo:.2} and {hi:.2}");
            }
        }
    }
}

#[test]
fn a_contract_gun_still_has_its_materials() {
    // The old boxes stay complete for `CO_W8_OFF=G1`, the codex and the range.
    for (id, s) in specs() {
        assert!(s.parts.iter().any(|p| p.mat != PartMat::Accent), "{id}");
    }
}

#[test]
fn a_broken_gun_hangs_and_stays_near_its_size() {
    for (id, s) in specs().into_iter().filter(|s| s.1.long_gun) {
        let m = model(&s, &Look::plain(1965), Lod::Near).whole();
        let b = broken(&m, &s);
        let (lo, _) = b.bounds();
        assert!(lo.y < -0.09 && b.triangles().len() < 2 * MAX_TRIS, "{id} {lo}");
        assert!(b.pos.iter().all(|p| p.is_finite()));
    }
}
