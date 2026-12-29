//! Writes `crates/co_game/scenarios/secret8_m<id>.json`: the clues, the closed panel, the hand, the open room, the find and its
//! card. Prints `<id> x,y,z,yaw` for `CO_LIGHT_SPAWN`. `cargo run -p co_world --example secret8_cams`
use co_core::{Aabb, Ray, Vec3};
use co_world::maps::{level, secrets8::secret};

fn main() {
    for id in 0..=11u32 {
        let l = level(id).unwrap();
        let s = secret(&l).unwrap();
        let p = |v: Vec3| [v.x, v.y, v.z].map(|x| (x * 100.0).round() / 100.0);
        let boxes: Vec<Aabb> = l.solids.iter().chain(&s.solids).chain([&s.panel.solid]).map(|b| Aabb::from_center_half(b.center, b.size * 0.5)).collect();
        // How far one can go from `a` along `d` before a wall, at most `max`.
        let free = |a: Vec3, d: Vec3, max: f32| boxes.iter().filter_map(|b| b.ray(&Ray::new(a, d), max)).map(|h| h.t_enter - 0.25).fold(max, f32::min).max(0.3);
        // The clue nearest to the panel, from the side.
        let floor = s.room.min.y;
        let (c, o, a) = (s.panel.solid.center, s.panel.out, s.panel.along());
        let lean = (s.latch - c).dot(a).signum();
        let eye = |look: Vec3, dir: Vec3, max: f32| look + dir.normalize() * free(look + dir.normalize() * 0.15, dir.normalize(), max);
        let shut = eye(c + o * 0.3, o + a * lean * 0.45 + Vec3::Y * 0.12, 5.0);
        let clue = eye(Vec3::new(c.x, floor + 0.35, c.z) + o * 0.4, o * 0.8 - a * lean * 0.35 + Vec3::Y * 0.75, 3.6);
        let inside = s.panel.solid.center + o * 1.1 + Vec3::Y * 0.5;
        let cam = |pos: Vec3, at: Vec3, fov: u32| serde_json::json!({"pos": p(pos), "look_at": p(at), "fov": fov});
        let latch_floor = if id == 5 { 3.2 } else { floor };
        let stand = (s.latch + s.latch_out * 1.15).with_y(latch_floor);
        // `aim_at` steers from the lens: a point behind the wall keeps his view square to it.
        let point = |q: Vec3| {
            let q = if q == s.latch { q - s.latch_out * 3.0 } else { q };
            format!("point:{:.2},{:.2},{:.2}", q.x, q.y, q.z)
        };
        let clue_cam = cam(clue, Vec3::new(c.x, floor + 0.3, c.z) + o * 0.3, 60);
        let shut_cam = cam(shut, c, 62);
        let open_cam = cam(inside + o * 0.4, s.find.at + Vec3::Y * 0.2, 66);
        let keys = serde_json::json!([
            {"t": 0, "aim_at": point(s.latch), "cam": clue_cam, "label": "clue"},
            {"t": 2.0, "aim_at": point(s.latch), "cam": shut_cam, "label": "closed"},
            {"t": 4.0, "aim_at": point(s.latch), "label": "tag"},
            {"t": 5.5, "interact": true, "aim_at": point(s.latch), "label": "hand"},
            {"t": 6.1, "aim_at": point(s.latch), "cam": shut_cam, "label": "opening"},
            {"t": 8.5, "aim_at": point(s.latch), "cam": open_cam, "label": "open"},
        ]);
        let j = serde_json::json!({"mission": id, "duration": 13.5, "shot_every": 0, "god": true, "shots_at": [2.6, 5.0, 6.2, 7.6, 9.2, 11.8], "keys": keys});
        std::fs::write(format!("crates/co_game/scenarios/secret8_m{id}.json"), serde_json::to_string(&j).unwrap()).unwrap();
        // Second run: he stands inside, takes the find, reads the card; the debrief is forced after it.
        let take = (s.find.at + o * 0.85).with_y(floor);
        // M5: down the stairs, out of the box and round to the hut. M11: round the corner of the room.
        let mut way: Vec<Vec3> = match id {
            5 => [[44.0, 3.2, -5.4], [38.1, 3.2, -5.4], [38.1, 1.4, -3.0], [38.1, 0.0, -1.0], [42.0, 0.0, -1.2], [42.0, 0.0, 1.2], [51.0, 0.0, 1.2], [51.0, 0.0, -5.0]].map(Vec3::from).to_vec(),
            11 => vec![Vec3::new(-20.1, 0.0, -4.1)],
            _ => vec![],
        };
        way.push(c.with_y(floor) + o * 0.9);
        way.push(take);
        let mut keys = vec![
            serde_json::json!({"t": 0, "aim_at": point(s.latch), "label": "latch"}),
            serde_json::json!({"t": 2.0, "interact": true, "aim_at": point(s.latch), "label": "hand"}),
            serde_json::json!({"t": 2.6, "aim_at": point(s.latch), "label": "wait"}),
        ];
        let mut t = 4.5;
        for q in &way {
            let to = Vec3::new(q.x, q.y + 1.2, q.z) + (*q - c).with_y(0.0).normalize_or(o) * 0.01;
            let look = if way.len() < 4 || *q == take { point(s.find.at) } else { point(to) };
            keys.push(serde_json::json!({"t": t, "goto": p(*q), "wait": true, "wait_max": 14, "aim_at": look, "label": "walk"}));
            t += 0.2;
        }
        keys.push(serde_json::json!({"t": t + 0.2, "aim_at": point(s.find.at), "label": "before the desk"}));
        keys.push(serde_json::json!({"t": t + 1.2, "interact": true, "aim_at": point(s.find.at), "label": "take"}));
        keys.push(serde_json::json!({"t": t + 1.8, "aim_at": point(s.find.at), "label": "card"}));
        // M11: a guard stands in the bunker. In a fight the tag wants the reticle on it (wave 6), so he tries again after it.
        for i in 0..if id == 11 { 4 } else { 0 } {
            let at = t + 6.0 + i as f32 * 2.0;
            keys.push(serde_json::json!({"t": at, "interact": true, "aim_at": point(s.find.at), "label": "take again"}));
            keys.push(serde_json::json!({"t": at + 0.6, "aim_at": point(s.find.at), "label": "card"}));
        }
        let j = serde_json::json!({"mission": id, "duration": if id == 5 { 46 } else if id == 11 { 34 } else { 25 }, "shot_every": 1.0, "god": true, "keys": keys});
        std::fs::write(format!("crates/co_game/scenarios/secret8_take_m{id}.json"), serde_json::to_string(&j).unwrap()).unwrap();
        let d = -s.latch_out;
        println!("{id} {:.2},{:.2},{:.2},{:.0}", stand.x, stand.y, stand.z, (-d.x).atan2(-d.z).to_degrees());
    }
}
