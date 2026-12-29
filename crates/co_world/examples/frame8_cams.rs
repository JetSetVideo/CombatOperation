//! Lane FRAME: writes `co_game/scenarios/frame8_m<id>.json`: close cameras on a door, a window from both sides, a ceiling corner,
//! a roof edge and an outer corner of every level. `cargo run -p co_world --example frame8_cams`
use co_core::{Aabb, Ray, Vec3};
use co_world::maps::kit_f::{eaves, openings};

fn main() {
    for id in co_world::maps::all_level_ids() {
        let l = co_world::maps::level(id).unwrap();
        let boxes: Vec<Aabb> = l.solids.iter().filter(|s| s.tag != "window").map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).collect();
        let big: Vec<Aabb> = l.props.iter().filter(|p| p.size.min_element() > 0.25).map(|p| Aabb::from_center_half(p.center, p.size * 0.5)).collect();
        let see = |a: Vec3, b: Vec3| {
            let d = b - a;
            let len = d.length();
            let r = Ray::new(a, d / len);
            a.y > 0.2 && !boxes.iter().chain(&big).any(|x| x.contains(a) || x.ray(&r, len - 0.35).is_some_and(|h| h.t_enter < len - 0.35 && h.t_exit > 0.0))
        };
        let mut cams: Vec<(String, Vec3, Vec3)> = vec![];
        let mut holes = openings(&l);
        let leaves: Vec<Vec3> = l.interactives.iter().filter(|i| i.kind == co_world::InteractiveKind::Door).map(|i| i.center).collect();
        holes.sort_by_key(|o| !leaves.iter().any(|c| c.distance(o.c + Vec3::Y * 1.1) < 0.6));
        for (door, inside, name) in [(true, false, "door outside"), (true, true, "door inside"), (false, false, "window outside"), (false, true, "window inside")] {
            let mut n = 0;
            for o in holes.iter().filter(|o| o.door == door && o.w < 3.0) {
                let (u, nn) = o.axes();
                for (k, side) in [1.0f32, -1.0].into_iter().enumerate() {
                    if o.inside[k] != inside || n >= 2 {
                        continue;
                    }
                    let mid = o.c + Vec3::Y * ((o.y1 - o.y0) * 0.5);
                    let at = [(0.9f32, 2.9f32), (-0.9, 2.9), (0.5, 2.2), (-0.5, 1.8)].into_iter().map(|(a, d)| mid + u * a + nn * (side * d) + Vec3::Y * 0.25).find(|p| see(*p, mid + nn * (side * (o.thick * 0.5 + 0.4))));
                    if let Some(p) = at {
                        cams.push((format!("{name} {n}"), p, mid));
                        n += 1;
                    }
                }
            }
        }
        // the corner over a window or door, inside
        for (o, side) in holes.iter().flat_map(|o| [(o, 0usize), (o, 1)]).filter(|(o, k)| o.inside[*k]).take(40) {
            let (u, nn) = o.axes();
            let n = nn * if side == 0 { 1.0 } else { -1.0 };
            let look = o.c.with_y(o.wall_top - 0.1) + u * (o.w * 0.5 + 0.8) + n * (o.thick * 0.5);
            let p = look + n * 2.0 - u * 0.8 - Vec3::Y * 1.1;
            if see(p, look + n * 0.4) {
                cams.push(("ceiling corner".into(), p, look));
                break;
            }
        }
        for (n, e) in eaves(&l).into_iter().filter(|e| e.a.distance(e.b) > 3.0).enumerate().filter(|(n, _)| n % 3 == 0).take(9) {
            let look = e.b.with_y(e.y);
            let u = (e.b - e.a).normalize();
            if let Some(p) = [(3.0f32, 1.0f32, -1.6f32), (3.0, -1.5, -1.6), (2.5, 0.5, 1.0)].into_iter().map(|(d, a, y)| look + e.out * d + u * a + Vec3::Y * y).find(|p| see(*p, look + e.out * 0.6)) {
                cams.push((format!("eave {n}"), p, look - u * 0.6 - Vec3::Y * 0.4));
                if cams.iter().filter(|c| c.0.starts_with("eave")).count() >= 2 {
                    break;
                }
            }
        }
        let f = |v: Vec3| format!("[{:.2}, {:.2}, {:.2}]", v.x, v.y, v.z);
        let step = 0.8;
        let keys: Vec<String> = cams.iter().enumerate().map(|(i, (n, p, q))| format!("{{\"t\": {:.1}, \"label\": \"{n}\", \"cam\": {{\"pos\": {}, \"look_at\": {}, \"fov\": 58}}}}", 2.0 + i as f32 * step, f(*p), f(*q))).collect();
        let shots: Vec<String> = (0..cams.len()).map(|i| format!("{:.2}", 3.4 + i as f32 * step)).collect();
        let j = format!("{{\"duration\": {:.1}, \"mission\": {id}, \"god\": true, \"shot_every\": 0, \"shots_at\": [{}],\n \"keys\": [\n  {}]}}\n", cams.len() as f32 * step + 3.2, shots.join(", "), keys.join(",\n  "));
        std::fs::write(format!("{}/../co_game/scenarios/frame8_m{id}.json", env!("CARGO_MANIFEST_DIR")), j).unwrap();
        println!("M{id}: {}", cams.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join(", "));
    }
}
