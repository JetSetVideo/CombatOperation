//! Writes artifacts/ballistics/penetration_table.md from the crate's own rules.
fn main() {
    match co_ballistics::table::write_artifact() {
        Ok(p) => println!("wrote {}", p.display()),
        Err(e) => {
            eprintln!("failed: {e}");
            std::process::exit(1);
        }
    }
}
