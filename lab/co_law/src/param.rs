//! Parameters and coefficients. Owner: VERIFY (contract written by PARENT).
//!
//! A PARAMETER has a unit (metres, seconds, hp). A COEFFICIENT (`k_*`, unit "x") multiplies a parameter and is 1.0 by default:
//! at 1.0 the law gives exactly its base value, so every coefficient can ship before anyone tunes it, and a level can change it.
//! Every law must stay finite and inside its stated output range for EVERY value in `lo..=hi`, not only for the default.

#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    /// "alert.k_decay": module, dot, field name.
    pub id: &'static str,
    pub v: f32,
    pub lo: f32,
    pub hi: f32,
    pub unit: &'static str,
    /// What the player notices when it goes up.
    pub up: &'static str,
}

pub fn p(id: &'static str, v: f32, lo: f32, hi: f32, unit: &'static str, up: &'static str) -> Param {
    Param { id, v, lo, hi, unit, up }
}

/// A law's tunable numbers. `set` clamps to the bounds and returns false for an unknown id.
pub trait Tunable: Default {
    fn list(&self) -> Vec<Param>;
    fn set(&mut self, id: &str, v: f32) -> bool;
}

/// Declares a parameter struct once: fields, defaults, bounds, `list` and `set` can never disagree.
#[macro_export]
macro_rules! tunable {
    ($(#[$m:meta])* $name:ident, $module:literal, { $($f:ident = $v:expr, $lo:expr, $hi:expr, $unit:literal, $up:literal;)+ }) => {
        $(#[$m])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name { $(pub $f: f32,)+ }
        impl Default for $name {
            fn default() -> Self { Self { $($f: $v,)+ } }
        }
        impl $crate::param::Tunable for $name {
            fn list(&self) -> Vec<$crate::param::Param> {
                vec![$($crate::param::p(concat!($module, ".", stringify!($f)), self.$f, $lo, $hi, $unit, $up),)+]
            }
            fn set(&mut self, id: &str, v: f32) -> bool {
                if !v.is_finite() { return false; }
                $(if id == concat!($module, ".", stringify!($f)) { self.$f = v.clamp($lo, $hi); return true; })+
                false
            }
        }
    };
}

/// Problems in a parameter list: defaults outside bounds, coefficients that are not neutral, empty notes, double ids.
pub fn audit(list: &[Param]) -> Vec<String> {
    let mut bad = vec![];
    for (i, q) in list.iter().enumerate() {
        if !(q.lo.is_finite() && q.hi.is_finite() && q.lo < q.hi) {
            bad.push(format!("{}: bad bounds {}..{}", q.id, q.lo, q.hi));
        }
        if !(q.v >= q.lo && q.v <= q.hi) {
            bad.push(format!("{}: default {} outside {}..{}", q.id, q.v, q.lo, q.hi));
        }
        let name = q.id.rsplit('.').next().unwrap_or("");
        if name.starts_with("k_") != (q.unit == "x") {
            bad.push(format!("{}: k_ names and unit \"x\" go together", q.id));
        }
        if name.starts_with("k_") && q.v != 1.0 {
            bad.push(format!("{}: a coefficient ships at 1.0, not {}", q.id, q.v));
        }
        if q.up.trim().is_empty() {
            bad.push(format!("{}: say what the player notices", q.id));
        }
        if list[..i].iter().any(|o| o.id == q.id) {
            bad.push(format!("{}: declared twice", q.id));
        }
    }
    bad
}

/// Runs `check` with the shipped values, then each parameter at its low bound, middle and high bound (one at a time), then all low and
/// all high.
pub fn sweep<T: Tunable>(mut check: impl FnMut(&T, &str)) {
    check(&T::default(), "default");
    let list = T::default().list();
    for q in &list {
        for v in [q.lo, 0.5 * (q.lo + q.hi), q.hi] {
            let mut t = T::default();
            assert!(t.set(q.id, v), "{} is listed but cannot be set", q.id);
            check(&t, &format!("{}={v}", q.id));
        }
    }
    for high in [false, true] {
        let mut t = T::default();
        for q in &list {
            t.set(q.id, if high { q.hi } else { q.lo });
        }
        check(&t, if high { "all high" } else { "all low" });
    }
}

/// Inputs a law may meet when another system is broken. A law must answer all of them with a finite value in its stated range.
pub const HOSTILE: [f32; 14] = [
    f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX, f32::MIN, f32::MIN_POSITIVE, 1e-45, 0.0, -0.0, -1.0, 1.0, -1e6, 1e6, 0.5,
];

/// One step of a small repeatable random generator (splitmix64), 0..1 with 1 excluded.
pub fn rand01(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *seed;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// `sweep` moves one parameter at a time; this moves ALL of them, `n` times. A third of the values sit exactly on a bound,
/// because laws break where two extremes meet. Repeatable: the same `seed` gives the same parameters.
pub fn storm<T: Tunable>(n: usize, seed: u64, mut check: impl FnMut(&T, &str)) {
    check(&T::default(), "default");
    let list = T::default().list();
    let mut s = seed;
    for i in 0..n {
        let mut t = T::default();
        for q in &list {
            let (pick, r) = (rand01(&mut s), rand01(&mut s));
            let v = if pick < 0.167 { q.lo } else if pick < 0.333 { q.hi } else { q.lo + r * (q.hi - q.lo) };
            assert!(t.set(q.id, v), "{} is listed but cannot be set", q.id);
        }
        check(&t, &format!("storm seed {seed} round {i}"));
    }
}
