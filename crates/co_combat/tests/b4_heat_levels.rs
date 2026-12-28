//! B4 proof (ARMS, wave 5b): the same hot barrel cools measurably faster on the coldest level than on the hottest.
//! Levels and their data come from co_world (`maps::climate` = `LevelDef.ambient_c` seed, `CANON` weather).
//! `cargo test -p co_combat --test b4_heat_levels -- --nocapture` prints the table.
use co_combat::heat::{barrel_spec, time_to_cool, Climate};
use co_combat::weapons::by_id;

fn level_climate(id: u32) -> (String, Climate) {
    let l = co_world::maps::level(id).expect("level");
    let canon = co_world::CANON.iter().find(|c| c.0 == id);
    let weather = canon.map(|c| format!("{:?}", c.7).to_lowercase()).unwrap_or_else(|| "clear".into());
    let tod = canon.map(|c| format!("{:?}", c.6).to_lowercase()).unwrap_or_else(|| "day".into());
    (format!("M{id} {} ({weather}, {tod})", l.name), Climate::from_level(l.ambient_c, &weather, &tod))
}

#[test]
fn coldest_level_cools_faster_than_hottest() {
    let ids = co_world::maps::all_level_ids();
    let mut rows: Vec<(u32, f32, String, Climate)> = ids
        .iter()
        .map(|&id| {
            let (n, c) = level_climate(id);
            (id, c.ambient_c, n, c)
        })
        .collect();
    rows.sort_by(|a, b| a.1.total_cmp(&b.1));
    let spec = barrel_spec(&by_id("ar556").unwrap());
    println!("| level | ambient C | wet | wind m/s | sun W/m2 | 1.0->0.2 still dry air s | 1.0->0.2 level climate s |");
    for (_, amb, n, c) in &rows {
        let dry = time_to_cool(&spec, &Climate::dry(*amb), 1.0, 0.2);
        let lvl = time_to_cool(&spec, c, 1.0, 0.2);
        println!("| {n} | {amb:.0} | {:.2} | {:.0} | {:.0} | {dry:.1} | {lvl:.1} |", c.wet, c.wind_ms, c.sun_w_m2);
    }
    let cold = &rows.first().unwrap();
    let hot = &rows.last().unwrap();
    assert!(cold.1 < 0.0 && hot.1 > 30.0, "coldest {} hottest {}", cold.1, hot.1);
    // 1) Ambient alone (same still dry air, no sun): small but real (denser cold air vs more radiation when hot).
    let t_cold = time_to_cool(&spec, &Climate::dry(cold.1), 1.0, 0.2);
    let t_hot = time_to_cool(&spec, &Climate::dry(hot.1), 1.0, 0.2);
    // 2) The levels as shipped (ambient + weather).
    let l_cold = time_to_cool(&spec, &cold.3, 1.0, 0.2);
    let l_hot = time_to_cool(&spec, &hot.3, 1.0, 0.2);
    std::fs::create_dir_all(concat!(env!("CARGO_MANIFEST_DIR"), "/../../artifacts/qa-wave5/ARMS")).ok();
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../artifacts/qa-wave5/ARMS/b4_cooling.txt"), format!("ar556 1.0->0.2: {} still dry {t_cold:.1}s level {l_cold:.1}s | {} still dry {t_hot:.1}s level {l_hot:.1}s\n", cold.2, hot.2)).ok();
    println!("ar556 cool 1.0->0.2: dry air {} {t_cold:.1}s vs {} {t_hot:.1}s ({:+.0}%), with level weather {l_cold:.1}s vs {l_hot:.1}s ({:+.0}%)", cold.2, hot.2, (t_hot / t_cold - 1.0) * 100.0, (l_hot / l_cold - 1.0) * 100.0);
    assert!(t_hot > t_cold * 1.02, "ambient effect {t_cold} vs {t_hot}");
    assert!(l_hot > l_cold * 1.5, "level effect {l_cold} vs {l_hot}");
    // Every rifle-class weapon shows the same ordering.
    for id in ["p9", "smg9c", "br762", "sn338", "sg12p"] {
        let s = barrel_spec(&by_id(id).unwrap());
        assert!(time_to_cool(&s, &hot.3, 1.0, 0.2) > time_to_cool(&s, &cold.3, 1.0, 0.2), "{id}");
    }
}
