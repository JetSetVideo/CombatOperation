//! VERIFY wave 3 — G8 world probe: per level, the name, solids/props budgets, and keyword counts over the
//! prop + solid tags (signs, vehicles, CRTs, Christmas, landmarks, cable car, stairs/ladders) + the tag histogram.
//! Prints one JSON line per level. Mission dossier name/city come from co_world::missions (CANON).
use std::collections::BTreeMap;

const GROUPS: &[(&str, &[&str])] = &[
    ("sign", &["sign", "neon", "letter", "banner", "placard", "street plate", "name plate", "number plate", "poster", "lettering"]),
    ("vehicle", &["vehicle", "car", "truck", "trabant", "wartburg", "riva", "runabout", "jeep", "van", "bus", "lorry", "motorbike", "scooter", "tram", "wagon", "loco"]),
    ("crt", &["crt", "terminal"]),
    ("xmas", &["xmas", "christmas", "garland", "string light", "tinsel", "bauble", "wreath", "santa hat"]),
    ("landmark", &["landmark"]),
    ("cablecar", &["cablecar", "cable_car", "gondola"]),
    ("stair", &["stair", "ladder", "steps", "fire_escape"]),
    ("cover", &["cover", "desk", "cubicle"]),
];

fn near(id: u32, q: &str) {
    // QA_NEAR="x,y,z,r": solids / interactives / props whose box comes within r of the point (route-block triage)
    let v: Vec<f32> = q.split(',').filter_map(|s| s.trim().parse().ok()).collect();
    let (p, r) = (glam::Vec3::new(v[0], v[1], v[2]), v[3]);
    let Some(l) = co_world::maps::level(id) else { return };
    let gap = |c: glam::Vec3, s: glam::Vec3| -> f32 {
        let d = (p - c).abs() - s * 0.5;
        d.max(glam::Vec3::ZERO).length()
    };
    for s in &l.solids {
        let g = gap(s.center, s.size);
        if g <= r {
            println!("SOLID gap {g:.2} c {:?} size {:?} tag {}", s.center, s.size, s.tag);
        }
    }
    for i in &l.interactives {
        let g = gap(i.center, i.size);
        if g <= r {
            println!("INTERACTIVE gap {g:.2} id {} {:?} c {:?} size {:?}", i.id, i.kind, i.center, i.size);
        }
    }
}

fn main() {
    let only: Option<u32> = std::env::args().nth(1).and_then(|s| s.parse().ok());
    if let (Some(id), Ok(q)) = (only, std::env::var("QA_NEAR")) {
        near(id, &q);
        return;
    }
    for id in 0..=10u32 {
        if only.is_some() && only != Some(id) {
            continue;
        }
        let Some(l) = co_world::maps::level(id) else { continue };
        let mut hist: BTreeMap<String, usize> = BTreeMap::new();
        let mut groups: BTreeMap<&str, usize> = BTreeMap::new();
        let mut kinds: BTreeMap<&str, std::collections::BTreeSet<String>> = BTreeMap::new();
        let mut tags: Vec<(String, bool)> = l.props.iter().map(|p| (p.tag.to_lowercase(), false)).collect();
        tags.extend(l.solids.iter().map(|s| (s.tag.to_lowercase(), true)));
        for (t, is_solid) in &tags {
            let key = t.split(|c: char| c == ':' || c == '/' || c == '#').next().unwrap_or("").to_string();
            *hist.entry(key).or_default() += 1;
            for (g, kws) in GROUPS {
                let toks: Vec<&str> = t.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|x| !x.is_empty()).collect();
                let hit = kws.iter().any(|k| {
                    if k.contains(' ') {
                        t.contains(k)
                    } else {
                        toks.iter().any(|w| *w == *k || w.strip_suffix('s') == Some(*k) || (k.len() >= 6 && w.contains(k)))
                    }
                });
                let excluded = (*g == "vehicle" && t.contains("rail")) || (*g == "cover" && !*is_solid);
                if hit && !excluded {
                    *groups.entry(g).or_default() += 1;
                    kinds.entry(g).or_default().insert(t.clone());
                }
            }
        }
        // distinct sign texts: tags like "neon:TEXT" / "sign:TEXT"
        let mut texts: Vec<String> = tags
            .iter()
            .filter_map(|(t, _)| {
                let (head, rest) = t.split_once(':')?;
                if GROUPS[0].1.iter().any(|k| head.contains(k)) && !rest.is_empty() {
                    Some(rest.to_string())
                } else {
                    None
                }
            })
            .collect();
        texts.sort();
        texts.dedup();
        let m = co_world::missions::mission(id);
        let mut v: Vec<(String, usize)> = hist.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        v.truncate(40);
        let top: Vec<String> = v.into_iter().map(|(k, n)| format!("{k}={n}")).collect();
        let out = serde_json::json!({
            "mission": id,
            "level_name": l.name,
            "mission_title": m.as_ref().map(|m| m.title.clone()),
            "mission_city": m.as_ref().map(|m| m.city.clone()),
            "solids": l.solids.len(),
            "props": l.props.len(),
            "lights": l.lights.len(),
            "groups": groups,
            "kinds": kinds,
            "sign_texts": texts,
            "tag_hist_top": top,
        });
        println!("{out}");
    }
}
