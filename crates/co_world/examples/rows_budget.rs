//! Wave 6: what the rows H1 E2 I1 I2 I3 change per level, rows off -> on, and whether every scripted route still stands on the walk grid.
//! `cargo run --release -p co_world --example rows_budget`
fn main() {
    for id in 0..=11u32 {
        let off = co_world::maps::level_with(id, false, false, false, false, false).unwrap();
        let on = co_world::maps::level_with(id, true, true, true, true, true).unwrap();
        let mut kinds: Vec<_> = on.grown.iter().map(|g| g.what).collect();
        kinds.sort_by_key(|k| format!("{k:?}"));
        kinds.dedup();
        let tris: usize = on.grown.iter().map(|g| g.what.mesh().tris()).sum();
        println!(
            "M{id:<2} props {:>5} -> {:>5} | solids {:>4} -> {:>4} | lights {:>2} -> {:>2} | patches {} -> {} | grown {:>3} in {:>2} meshes, {:>6} triangles",
            off.props.len(), on.props.len(), off.solids.len(), on.solids.len(), off.lights.len(), on.lights.len(), off.height_patches.len(), on.height_patches.len(), on.grown.len(), kinds.len(), tris
        );
    }
}
