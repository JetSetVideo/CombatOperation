//! Lane FRAME: solids per tag and props per level. `cargo run -p co_world --example frame8_count`
use std::collections::BTreeMap;
fn main() {
    for id in co_world::maps::all_level_ids() {
        let l = co_world::maps::level(id).unwrap();
        let mut t: BTreeMap<String, usize> = BTreeMap::new();
        for s in &l.solids {
            *t.entry(format!("{}/{:?}", s.tag, s.material)).or_default() += 1;
        }
        println!("M{id} solids {} props {} inter {} doors {} windows {}\n   {}", l.solids.len(), l.props.len(), l.interactives.len(),
            l.interactives.iter().filter(|i| i.kind == co_world::InteractiveKind::Door).count(),
            l.interactives.iter().filter(|i| i.kind == co_world::InteractiveKind::Window).count(),
            t.iter().map(|(k, n)| format!("{k}:{n}")).collect::<Vec<_>>().join(" "));
    }
}
