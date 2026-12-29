//! Gate 8.2, R-SETS. What makes a painted oval a puddle: at most two metres long, an uneven edge, now and then a small one
//! beside it, never two on top of each other. The level's painted discs and neon bars are not drawn any more (`is_painted`).
use super::find::{Found, Pool};
use bevy::prelude::*;
use co_core::water::hash01;
use co_core::MaterialId;
use co_world::{LevelDef, PropDef};

/// Longest half axis of a puddle, m.
pub const HALF_M: f32 = 1.0;

/// Props the water material draws instead (row R3): flat discs of water, and the neon bars that lay on them.
pub fn is_painted(p: &PropDef) -> bool {
    let word = |w: &str| p.tag.split(|c: char| !c.is_alphanumeric()).any(|t| t == w);
    p.size.y < 0.1 && (p.material == MaterialId::Water && word("puddle") || p.tag == "neon reflection")
}

fn round(p: &Pool) -> bool {
    !p.flat
}

/// Free of each other along the line between them.
fn apart(a: &Pool, b: &Pool) -> bool {
    let d = (b.at - a.at).with_y(0.0);
    let reach = |p: &Pool| {
        let q = p.local(p.at + d.normalize_or(Vec3::X));
        p.ab.x * p.ab.y / Vec2::new(p.ab.y * q.x, p.ab.x * q.y).length().max(1e-4)
    };
    (a.at.y - b.at.y).abs() > 0.2 || d.length() > (reach(a) + reach(b)) * 0.95
}

pub fn tidy(f: &mut Found) {
    let mut new: Vec<Pool> = f.pools.iter().filter(|p| !round(p)).copied().collect();
    let mut old: Vec<Pool> = f.pools.iter().filter(|p| round(p)).copied().collect();
    // the largest first: of two that overlap the smaller one goes
    old.sort_by(|a, b| (b.ab.x * b.ab.y).total_cmp(&(a.ab.x * a.ab.y)));
    let mut small = vec![];
    for p in &mut old {
        let k = (HALF_M / p.ab.max_element()).min(1.0);
        p.ab *= k;
        p.seed = p.seed.abs().max(0.001);
        if k < 1.0 {
            // a lens of water in the next hollow, off the long side
            let a = std::f32::consts::TAU * hash01((p.seed * 1e5) as u32, 21);
            let ab = Vec2::new(0.24 + 0.14 * p.seed, 0.15 + 0.06 * hash01((p.seed * 1e5) as u32, 22));
            let q = Vec2::from_angle(a) * (p.ab + ab + 0.12);
            small.push(Pool { at: p.world(q), ab, seed: (p.seed * 7.3).fract().max(0.001), ..*p });
        }
    }
    for p in old.into_iter().chain(small) {
        if new.iter().filter(|o| round(o)).all(|o| apart(o, &p)) {
            new.push(p);
        }
    }
    f.pools = new;
    f.in_pool = f.drips.iter().map(|d| f.pools.iter().position(|p| p.has(d.at.with_y(d.land_y), if p.fills { 0.72 } else { 0.8 })).map(|i| i as u16)).collect();
}

/// The colour of a neon sign that mirrors in this pool, as a direction in rgb. `Vec3::Y` = none.
pub fn neon(def: &LevelDef, p: &Pool) -> Vec3 {
    let bar = def.props.iter().find(|q| q.tag == "neon reflection" && (q.center - p.at).with_y(0.0).length() < 0.6);
    bar.map_or(Vec3::Y, |b| (Vec3::from(b.color) + 0.02).normalize_or(Vec3::Y))
}

#[cfg(test)]
mod tests {
    use super::super::find::survey;
    use super::*;
    use co_core::water::WaterLaw;

    /// Gate 8.2 row 4: M9's were 4.2 m across and lay on each other.
    #[test]
    fn water_puddles_are_small_and_lie_apart() {
        let mut seen = 0;
        for id in [7, 9, 11] {
            let def = co_world::maps::level(id).unwrap();
            let mut f = survey(&def, &WaterLaw::default(), 60.0, 1.0);
            let before: Vec<Pool> = f.pools.iter().filter(|p| round(p)).copied().collect();
            let big = before.iter().filter(|p| p.ab.max_element() > HALF_M + 0.16).count();
            tidy(&mut f);
            let after: Vec<Pool> = f.pools.iter().filter(|p| round(p)).copied().collect();
            seen += big;
            println!("M{id}: {} puddles, {big} too large -> {} puddles", before.len(), after.len());
            for (i, p) in after.iter().enumerate() {
                assert!(p.ab.max_element() <= HALF_M + 1e-4 && p.seed > 0.0, "M{id} {p:?}");
                assert!(after[..i].iter().all(|q| apart(p, q)), "M{id} {p:?} lies on another one");
            }
            assert!(f.in_pool.iter().flatten().all(|i| (*i as usize) < f.pools.len()) && f.in_pool.len() == f.drips.len());
            assert!(f.in_pool.iter().flatten().count() > 0, "M{id}: drops still make rings");
        }
        assert!(seen > 5, "{seen}: the test looks at levels that had the fault");
    }

    #[test]
    fn water_the_painted_discs_are_named() {
        let n = |id: u32| co_world::maps::level(id).unwrap().props.iter().filter(|p| is_painted(p)).count();
        assert!(n(7) >= 12 && n(9) >= 10 && n(1) == 0, "{} {} {}", n(7), n(9), n(1));
        let def = co_world::maps::level(9).unwrap();
        let mut f = survey(&def, &WaterLaw::default(), 60.0, 1.0);
        tidy(&mut f);
        assert_eq!(f.pools.iter().filter(|p| neon(&def, p) != Vec3::Y).count(), 5, "five signs mirror in the street");
    }
}
