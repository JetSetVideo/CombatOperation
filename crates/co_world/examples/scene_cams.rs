//! Wave 6, H1: writes `world6_scene_m<id>[b].json`, a fixed camera on every idle scene (two files when the actors stand apart).
//! `cargo run -p co_world --example scene_cams`; play with `CO_W6_ON=H1 CO_AI_PASSIVE=1 ... --no-hud`.
use co_core::Vec3;
use co_world::analysis::WalkGrid;
fn main() {
    for id in 0..=11u32 {
        let l = co_world::maps::level(id).unwrap();
        let g = WalkGrid::build(&l);
        let s = &l.scenes[0];
        let apart = s.actors.len() == 2 && s.actors[0].at.distance(s.actors[1].at) > 6.0;
        let groups: Vec<Vec<_>> = if apart { s.actors.iter().map(|a| vec![a]).collect() } else { vec![s.actors.iter().collect()] };
        for (gi, a) in groups.iter().enumerate() {
            let mid = a.iter().map(|x| x.at).sum::<Vec3>() / a.len() as f32;
            let f: Vec3 = a.iter().map(|x| Vec3::new(-x.yaw.sin(), 0.0, -x.yaw.cos())).sum::<Vec3>().normalize_or(Vec3::Z);
            let spread = a.iter().map(|x| x.at.distance(mid)).fold(0.0, f32::max);
            let mut best = (f32::MIN, Vec3::ZERO);
            for i in 0..36 {
                for r in [2.8f32, 3.4, 4.2] {
                    let t = i as f32 / 36.0 * std::f32::consts::TAU;
                    let d = Vec3::new(t.sin(), 0.0, t.cos());
                    let p = mid + d * (r + spread) + Vec3::Y * 1.65;
                    let ok = a.iter().all(|x| [0.4f32, 1.0, 1.6].iter().all(|h| g.visible(p, x.at + Vec3::Y * *h)));
                    // three quarters from the front, with free room round the lens
                    let room = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z].iter().filter(|e| g.visible(p, p + **e * 0.6)).count() as f32;
                    let prop = l.props.iter().any(|q| q.size.max_element() > 0.6 && !q.tag.contains("layer:near") && (p - q.center).abs().cmplt(q.size * 0.5 + 0.3).all());
                    // nobody stands in front of the other
                    let hides = a.len() == 2 && {
                        let q = [0, 1].map(|k| (a[k].at - p).with_y(0.0).normalize());
                        q[0].dot(q[1]) > 0.97
                    };
                    let score = -(d.dot(f) - 0.72).abs() * 4.0 - (r - 3.4).abs() * 0.4 + room * 0.3 - if ok { 0.0 } else { 20.0 } - if prop { 10.0 } else { 0.0 } - if hides { 5.0 } else { 0.0 };
                    if score > best.0 {
                        best = (score, p);
                    }
                }
            }
            let (p, at) = (best.1, mid + Vec3::Y * 1.05);
            let tag = if gi == 1 { "b" } else { "" };
            let cam = serde_json::json!({"pos": [p.x, p.y, p.z], "look_at": [at.x, at.y, at.z], "fov": 46});
            let who: Vec<_> = a.iter().map(|x| x.bot).collect();
            let sc = serde_json::json!({"_comment": format!("H1 '{}' (bots {who:?}). CO_W6_ON=H1 CO_AI_PASSIVE=1", s.name), "duration": 48, "shot_every": 2.0, "mission": id, "god": true,
                "keys": [{"t": 0, "cam": cam, "label": s.name}, {"t": 47, "cam": cam, "label": "end"}]});
            std::fs::write(format!("crates/co_game/scenarios/world6_scene_m{id}{tag}.json"), serde_json::to_string_pretty(&sc).unwrap()).unwrap();
            println!("M{id}{tag} {:<18} cam {p:.1} score {:.1}", s.name, best.0);
        }
    }
}
