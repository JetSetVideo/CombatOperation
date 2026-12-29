//! R-SETS: door gaps no wider than 1.6 m that have no leaf: is the scripted route in it, who walks nearest. `cargo run -p co_world --example sets82_gaps`
use co_core::Vec3;
use co_world::maps::{all_level_ids, kit_f::openings, level, switches8::doors};
fn main() {
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let d = doors(&l);
        let route: Vec<Vec3> = std::fs::read_to_string(format!("crates/co_game/scenarios/mission_{id}_run.json")).ok().map_or(vec![], |t| {
            let j: serde_json::Value = serde_json::from_str(&t).unwrap();
            std::iter::once(l.player_spawn).chain(j["keys"].as_array().unwrap().iter().filter_map(|k| k.get("goto")).map(|g| Vec3::from_array([0, 1, 2].map(|i| g[i].as_f64().unwrap() as f32)))).collect()
        });
        for o in openings(&l).iter().filter(|o| o.door && o.w < 1.7) {
            let leaf = d.iter().find(|x| (x.center - o.c).with_y(0.0).length() < 0.5 && (x.center.y - 1.1 - o.y0).abs() < 0.6);
            let near = |p: Vec3| ((p - o.c) * Vec3::new(1.0, 0.0, 1.0)).length() < 0.8 && (p.y - o.y0).abs() < 0.8;
            let on = route.windows(2).any(|w| (0..=300).any(|i| near(w[0].lerp(w[1], i as f32 / 300.0))));
            let far = route.windows(2).map(|w| (0..=60).map(|i| w[0].lerp(w[1], i as f32 / 60.0).distance(o.c)).fold(99.0f32, f32::min)).fold(99.0f32, f32::min);
            let mut who: Vec<(f32, usize)> = l.bots.iter().enumerate().map(|(i, b)| (std::iter::once(&b.pos).chain(&b.patrol).map(|p| ((*p - o.c) * Vec3::new(1.0, 4.0, 1.0)).length()).fold(99.0, f32::min), i)).collect();
            who.sort_by(|a, b| a.0.total_cmp(&b.0));
            println!("M{id} {} w {:.1} h {:.1} {} along_x {} inside {:?} leaf {:?} on_route {} route {far:.0} m, bots {:.0?}", o.c, o.w, o.y1 - o.y0, if o.glass { "glass" } else { "" }, o.along_x, o.inside, leaf.map(|x| (x.id, if x.ajar { "ajar" } else if x.locked { "locked" } else { "shut" })), on as u8, &who[..3.min(who.len())]);
        }
    }
}
