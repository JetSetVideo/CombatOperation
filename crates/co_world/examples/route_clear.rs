//! Does a scripted route walk through a solid? `cargo run -p co_world --example route_clear -- 10 11`: every leg, 0.3 m body, 0.6 to 1.7 m above the line.
use co_core::Vec3;
fn main() {
    for id in std::env::args().skip(1).map(|a| a.parse::<u32>().unwrap()) {
        let l = co_world::maps::level(id).unwrap();
        let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("crates/co_game/scenarios/mission_{id}_run.json")).unwrap()).unwrap();
        let mut pts = vec![l.player_spawn];
        for g in j["keys"].as_array().unwrap().iter().filter_map(|k| k.get("goto")) {
            let q = Vec3::from_array([0, 1, 2].map(|i| g[i].as_f64().unwrap() as f32));
            if pts.last() != Some(&q) {
                pts.push(q);
            }
        }
        let mut n = 0;
        for w in pts.windows(2) {
            for s in &l.solids {
                let steps = (w[0].distance(w[1]) / 0.1).ceil().max(1.0) as usize;
                let hit = (0..=steps).map(|i| w[0].lerp(w[1], i as f32 / steps as f32)).find(|p| {
                    let h = s.size * 0.5;
                    (p.x - s.center.x).abs() < h.x + 0.3 && (p.z - s.center.z).abs() < h.z + 0.3 && s.center.y - h.y < p.y + 1.7 && s.center.y + h.y > p.y + 0.6
                });
                if let Some(p) = hit {
                    n += 1;
                    println!("M{id} {:?} -> {:?} meets {} at {p:?}", w[0], w[1], s.tag);
                }
            }
        }
        println!("M{id}: {} legs, {n} meetings", pts.len() - 1);
    }
}
