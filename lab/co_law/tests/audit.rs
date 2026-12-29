//! VERIFY: every `tunable!` struct of every lane, audited in one place, plus a scan of the source for structs nobody registered.
//! A new struct: add one line to `all()`. `cargo test --offline --test audit -- --nocapture` prints the table.
use co_law::param::{audit, Param, Tunable};
use std::collections::{BTreeMap, BTreeSet};

type Row = (&'static str, Vec<Param>, Vec<String>);

/// Defaults, bounds and the behaviour of `set` for one struct.
fn one<T: Tunable>(name: &'static str) -> Row {
    let list = T::default().list();
    let mut bad = audit(&list);
    if list.is_empty() {
        bad.push(format!("{name}: empty"));
    }
    for (i, q) in list.iter().enumerate() {
        if q.unit.is_empty() {
            bad.push(format!("{}: no unit", q.id));
        }
        for (ask, want) in [(q.lo - 1.0 - q.lo.abs(), q.lo), (q.hi + 1.0 + q.hi.abs(), q.hi), (q.v, q.v)] {
            let mut t = T::default();
            if !t.set(q.id, ask) || t.list()[i].v != want {
                bad.push(format!("{}: set({ask}) gave {}, not {want}", q.id, t.list()[i].v));
            }
            if t.list().iter().enumerate().any(|(j, o)| j != i && o.v != list[j].v) {
                bad.push(format!("{}: set moved another field", q.id));
            }
        }
        for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut t = T::default();
            if t.set(q.id, v) || t.list()[i].v != q.v {
                bad.push(format!("{}: accepted {v}", q.id));
            }
        }
    }
    if T::default().set("nobody.nothing", 1.0) {
        bad.push(format!("{name}: accepts an unknown id"));
    }
    (name, list, bad)
}

macro_rules! reg { ($($t:path),+ $(,)?) => { vec![$(one::<$t>(stringify!($t))),+] } }

fn all() -> Vec<Row> {
    reg![
        co_law::alert::AlertLaw,
        co_law::alert::PressureLaw,
        co_law::alert::GuardLaw,
        co_law::alert::ContagionLaw,
        co_law::alert::ConeLaw,
        co_law::ammo::AmmoLaw,
        co_law::fire::OilLaw,
        co_law::fire::FlameLaw,
        co_law::fire::AirLaw,
        co_law::ground::GroundLaw,
        co_law::ground::FlagLaw,
        co_law::ground::SignLaw,
        co_law::hazard::HazardLaw,
        co_law::hazard::LeashLaw,
        co_law::ink::InkLaw,
        co_law::ink::SkyLaw,
        co_law::ink::LampLaw,
        co_law::joints::JointLaw,
        co_law::mission::ClockLaw,
        co_law::mission::HostageLaw,
        co_law::mission::IntelLaw,
        co_law::mission::SecretLaw,
        co_law::radar::RadarLaw,
        co_law::style::StyleLaw,
        co_law::vitals::VitalsLaw,
        co_law::words::WordsLaw,
    ]
}

/// "module::Struct" of each `tunable!(` and each hand-written `impl Tunable for` in src/, outside param.rs.
fn declared() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let path = f.unwrap().path();
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        if path.extension().map_or(true, |e| e != "rs") || stem == "param" {
            continue;
        }
        for n in names(&std::fs::read_to_string(&path).unwrap()) {
            out.insert(format!("{stem}::{n}"));
        }
    }
    out
}

fn names(src: &str) -> Vec<String> {
    // Strings, line comments and block comments go first, so that text about the macro is not read as a name.
    let (mut code, mut it) = (String::new(), src.chars().peekable());
    while let Some(c) = it.next() {
        match (c, it.peek().copied()) {
            ('/', Some('/')) => while it.next().is_some_and(|c| c != '\n') {},
            ('/', Some('*')) => {
                let mut last = ' ';
                it.next();
                while let Some(c) = it.next() {
                    if last == '*' && c == '/' { break }
                    last = c;
                }
            }
            // A quote character in Rust source: '"' and '\\"'.
            ('\'', Some('"')) => { it.next(); }
            ('"', _) => while let Some(c) = it.next() {
                if c == '\\' { it.next(); } else if c == '"' { break }
            },
            _ => code.push(c),
        }
        if c == '/' && !code.ends_with(char::is_whitespace) { code.push(' '); }
    }
    let ident = |s: &str| s.trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>();
    let mut out = vec![];
    for cut in ["tunable!", "Tunable for "] {
        for part in code.split(cut).skip(1) {
            let mut rest = part.trim_start().trim_start_matches(['(', '[', '{']).trim_start();
            while rest.starts_with("#[") {
                rest = rest.split_once(']').map_or("", |x| x.1).trim_start();
            }
            out.push(ident(rest));
        }
    }
    out
}

#[test]
fn audit_all() {
    let rows = all();
    let mut bad = vec![];
    let mut ids = BTreeSet::new();
    let mut count: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for (name, list, b) in &rows {
        bad.extend(b.iter().cloned());
        let module = name.split("::").nth(1).unwrap_or("").to_string();
        for q in list {
            if !ids.insert(q.id) {
                bad.push(format!("{}: the same id in two structs", q.id));
            }
            // The prefix may be the subject ("oil.") instead of the file ("fire."); ids must still name one number in the whole crate.
            if !q.id.contains('.') {
                bad.push(format!("{}: no prefix", q.id));
            }
            let c = count.entry(module.clone()).or_default();
            c.0 += 1;
            c.1 += (q.unit == "x") as usize;
        }
    }
    for (m, (n, k)) in &count {
        println!("AUDIT {m}: {n} numbers, {k} of them coefficients");
    }
    println!("AUDIT total: {} structs, {} numbers", rows.len(), ids.len());
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
}

/// A struct missing from `all()` fails.
#[test]
fn every_tunable_struct_is_registered() {
    let known: BTreeSet<String> = all().iter().map(|r| r.0.trim_start_matches("co_law::").to_string()).collect();
    let missing: Vec<_> = declared().difference(&known).cloned().collect();
    println!("AUDIT unregistered: {missing:?}");
    assert!(missing.is_empty(), "not in all(): {missing:?}");
}

/// The tools above can fail: each planted fault is found.
#[test]
fn the_audit_catches_planted_faults() {
    let q = |id, v, lo, hi, unit, up| co_law::param::p(id, v, lo, hi, unit, up);
    let has = |l: &[Param], s: &str| assert!(audit(l).iter().any(|b| b.contains(s)), "missed: {s}");
    has(&[q("a.k_b", 1.2, 0.5, 2.0, "x", "u")], "ships at 1.0");
    has(&[q("a.b", 3.0, 0.5, 2.0, "s", "u")], "outside");
    has(&[q("a.b", f32::NAN, 0.5, 2.0, "s", "u")], "outside");
    has(&[q("a.b", 1.0, 2.0, 0.5, "s", "u")], "bad bounds");
    has(&[q("a.b", 1.0, 0.5, 2.0, "x", "u")], "go together");
    has(&[q("a.b", 1.0, 0.5, 2.0, "s", "")], "notices");
    has(&[q("a.b", 1.0, 0.5, 2.0, "s", "u"), q("a.b", 1.0, 0.5, 2.0, "s", "u")], "twice");
    assert!(audit(&[q("a.k_b", 1.0, 0.5, 2.0, "x", "u")]).is_empty());
    let src = "// tunable!(Ghost, \"g\")\ntunable!(\n /// doc\n #[allow(dead_code)]\n Real, \"r\", {});\nimpl Tunable for Hand {}";
    assert_eq!(names(src), ["Real", "Hand"]);
    let odd = "let u = \"http://x\"; tunable! (Spaced, \"s\", {});\ntunable![Square, \"q\", {}];\n/* tunable!(Ghost) */ let q = '\"'; tunable!{Brace, \"b\", {}}";
    assert_eq!(names(odd), ["Spaced", "Square", "Brace"]);
    has(&[q("a.b", 1.0, 0.5, 2.0, "s", " ")], "notices");
    let mut seen = vec![];
    co_law::param::sweep::<co_law::alert::AlertLaw>(|l, who| seen.push((l.clone(), who.to_string())));
    assert!(seen[0].0 == Default::default() && seen.len() == 3 * co_law::alert::AlertLaw::default().list().len() + 3);
}
