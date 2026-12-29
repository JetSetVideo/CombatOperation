//! Wave 6: do the player and the guards see the same things? `cargo run --release -p co_world --example one_sight -- [mission] [ring] [all]`
//! Every sight line from the scripted route (one eye per metre) to every guard's post and patrol points that no SOLID blocks is
//! walked again through the drawn props. A prop has no collider: the guard looks through it, the player does not.
//! Prints per level how many of these lines a backdrop piece (`layer:sky`, `layer:mid`) cuts, `all` = the ten worst props of any kind.
use co_core::Vec3;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let only: Option<u32> = a.first().and_then(|s| s.parse().ok());
    let (ring, all) = (a.iter().any(|s| s == "ring"), a.iter().any(|s| s == "all"));
    for id in (1..=11u32).filter(|i| only.is_none_or(|o| o == *i)) {
        let l = co_world::maps::level_with(id, true, true, true, true, ring).unwrap();
        let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("crates/co_game/scenarios/mission_{id}_run.json")).unwrap()).unwrap();
        let mut route = vec![l.player_spawn];
        route.extend(j["keys"].as_array().unwrap().iter().filter_map(|k| k.get("goto")).map(|g| Vec3::from_array([0, 1, 2].map(|i| g[i].as_f64().unwrap() as f32))));
        let (n, cut) = co_world::analysis::sight_lines_cut(&l, &route);
        let back: usize = cut.iter().filter(|(t, _)| t.contains("layer:sky") || t.contains("layer:mid")).map(|c| c.1).sum();
        println!("M{id:<2} {n:>6} open lines, {back:>5} cut by a backdrop piece");
        if all {
            for (t, c) in cut.iter().take(10) {
                println!("      {c:>5}  {t}");
            }
        }
    }
}
