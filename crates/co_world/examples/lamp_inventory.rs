//! Wave 6, F2: writes `docs/wave6/LAMPS.md`, every light of every level and every glowing lamp prop without a light.
//! `cargo run -p co_world --example lamp_inventory`
use co_world::{maps, InteractiveKind, LevelDef, PropDef};
use std::fmt::Write;

const FIXTURE_WORDS: [&str; 9] = ["lamp", "lantern", "flood", "bulb", "spotlight", "searchlight", "fluorescent", "chandelier", "sconce"];

fn is_fixture(p: &PropDef) -> bool {
    p.emissive > 0.0 && FIXTURE_WORDS.iter().any(|w| p.tag.contains(w))
}

/// Highest solid top (or the ground) straight under the lamp.
fn height(l: &LevelDef, p: co_core::Vec3) -> f32 {
    let top = l.solids.iter().filter(|s| (s.center.x - p.x).abs() <= s.size.x * 0.5 && (s.center.z - p.z).abs() <= s.size.z * 0.5).map(|s| s.center.y + s.size.y * 0.5).filter(|t| *t <= p.y).fold(0.0, f32::max);
    p.y - top
}

fn main() {
    let mut out = String::from("# Lamp inventory (generated, do not edit)\n\n`cargo run -p co_world --example lamp_inventory`. One line per `LevelDef.lights` entry, in that order (= the first entries of\n`WorldLights.lights`). h = metres above the floor below it. Fixture = the glowing lamp prop within 1.2 m. Switch = the lamp hangs on a switch\nor generator. In solid = the lamp point lies inside a solid, so its own rays start blocked.\n");
    let mut sum = String::from("\n## Totals\n\n| M | lights | spots | points | with fixture prop | no switch | in solid | glowing lamp props without a light |\n|---|---|---|---|---|---|---|---|\n");
    for id in maps::all_level_ids() {
        let l = maps::level(id).unwrap();
        write!(out, "\n## M{id} {}\n\n| # | pos | h | kind | range | intensity | id | fixture prop | switch | in solid |\n|---|---|---|---|---|---|---|---|---|---|\n", l.name).unwrap();
        let (mut fixt, mut noswitch, mut inside) = (0, 0, 0);
        for (i, li) in l.lights.iter().enumerate() {
            let near = l.props.iter().filter(|p| p.emissive > 0.0 && p.center.distance(li.pos) < 1.2).min_by(|a, b| a.center.distance(li.pos).total_cmp(&b.center.distance(li.pos)));
            let sw = li.powered_by.is_some_and(|k| l.interactives.iter().any(|x| matches!(x.kind, InteractiveKind::LightSwitch | InteractiveKind::Generator) && x.links.contains(&k)));
            let ins = l.solids.iter().find(|s| (li.pos - s.center).abs().cmplt(s.size * 0.5).all());
            fixt += near.is_some() as u32;
            noswitch += !sw as u32;
            inside += ins.is_some() as u32;
            let kind = li.spot_dir.map_or("point".to_string(), |d| format!("spot {:.0} deg, dir ({:.1}, {:.1}, {:.1})", li.cone_deg, d.x, d.y, d.z));
            writeln!(out, "| {i} | ({:.1}, {:.1}, {:.1}) | {:.1} | {kind} | {:.0} | {:.0} | {} | {} | {} | {} |", li.pos.x, li.pos.y, li.pos.z, height(&l, li.pos), li.range, li.intensity, li.powered_by.map_or("-".into(), |k| k.to_string()), near.map_or("-", |p| p.tag.as_str()), if sw { "yes" } else { "no" }, ins.map_or("-", |s| s.tag.as_str())).unwrap();
        }
        let dark: Vec<&PropDef> = l.props.iter().filter(|p| is_fixture(p) && !l.lights.iter().any(|x| x.pos.distance(p.center) < 2.5)).collect();
        let mut by: std::collections::BTreeMap<&str, Vec<String>> = Default::default();
        for p in &dark {
            by.entry(&p.tag).or_default().push(format!("({:.0}, {:.1}, {:.0})", p.center.x, p.center.y, p.center.z));
        }
        for (tag, at) in &by {
            writeln!(out, "\nGlows, no light: {} x `{tag}` at {}{}", at.len(), at[..at.len().min(12)].join(" "), if at.len() > 12 { " ..." } else { "" }).unwrap();
        }
        let spots = l.lights.iter().filter(|x| x.spot_dir.is_some()).count();
        writeln!(sum, "| {id} | {} | {spots} | {} | {fixt} | {noswitch} | {inside} | {} |", l.lights.len(), l.lights.len() - spots, dark.len()).unwrap();
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/wave6/LAMPS.md");
    std::fs::write(path, out + &sum).unwrap();
    print!("{sum}");
}
