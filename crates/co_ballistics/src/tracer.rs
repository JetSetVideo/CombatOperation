//! B5 (ARMS, wave 5b): tracer every Nth round, per calibre.
//!
//! Rule: `n = tracer_every(caliber)`; a shooter's k-th round (0-based, counted per shooter) is a tracer when
//! `n > 0 && k % n == n - 1` (a fresh belt/mag starts with ball rounds). Rifle/MG calibres 1-in-4, long-range 1-in-5,
//! pistol-calibre SMG loads 1-in-6; .22, shot and bolts never.
use co_core::Caliber;

pub fn tracer_every(c: Caliber) -> u32 {
    use Caliber::*;
    match c {
        Nato556 | Soviet762x39 | Nato762 => 4,
        Lapua338 | Bmg50 => 5,
        Para9 | Acp45 | Acp32 | Magnum357 => 6,
        Lr22 | Gauge12 | Bolt => 0,
    }
}

pub fn is_tracer(c: Caliber, round_index: u64) -> bool {
    let n = tracer_every(c) as u64;
    n > 0 && round_index % n == n - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_nth_round() {
        let k: Vec<u64> = (0..20).filter(|&i| is_tracer(Caliber::Nato556, i)).collect();
        assert_eq!(k, vec![3, 7, 11, 15, 19]);
        assert_eq!((0..30).filter(|&i| is_tracer(Caliber::Para9, i)).count(), 5);
        assert!((0..100).all(|i| !is_tracer(Caliber::Gauge12, i) && !is_tracer(Caliber::Lr22, i)));
    }
}
