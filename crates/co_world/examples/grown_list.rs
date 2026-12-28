//! Prints every grown thing of a level: `cargo run -p co_world --example grown_list -- <mission>`
fn main() {
    let id: u32 = std::env::args().nth(1).unwrap().parse().unwrap();
    for g in &co_world::maps::level(id).unwrap().grown {
        println!("{:?} at {:?} rot {:?} scale {:.2}", g.what, g.pos, g.rot, g.scale);
    }
}
