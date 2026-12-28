//! The laws of size: what you could hear is what you see (LETTER-3, -4, -5, -14).
use super::{CueId, Surface};

/// Metres of cap height for loudness 1 at 4 m or nearer.
pub const CAP_M: f32 = 0.17;
/// Cap height limits at 1080 rows: legible, ordinary, blast.
pub const PX_MIN: f32 = 14.0;
pub const PX_MAX: f32 = 170.0;
pub const PX_BLAST: f32 = 300.0;
/// Memory of gunfire in the ear.
pub const FIRE_FADE_S: f32 = 2.5;
/// The ear saturates: a long burst covers a run (L 0.30) for at most 5.5 s, a single shot for about 2.5 s.
pub const FIRE_SUM_MAX: f32 = 2.4;

/// Gunfire part of the page's noise floor: `sum(L exp(-age / 2.5 s))`, half of it counts.
#[derive(Clone, Copy, Debug, Default)]
pub struct FireNoise {
    sum: f32,
}

impl FireNoise {
    /// A shot or blast of loudness `l` that reached the ear with strength `near01` (1 = at the ear).
    pub fn add(&mut self, l: f32, near01: f32) {
        self.sum = (self.sum + l.max(0.0) * near01.clamp(0.0, 1.0)).min(FIRE_SUM_MAX);
    }
    pub fn tick(&mut self, dt: f32) {
        self.sum *= (-dt.max(0.0) / FIRE_FADE_S).exp();
    }
    /// Noise floor of the page: weather, wind and machines + gunfire.
    pub fn floor(&self, weather: f32) -> f32 {
        weather.max(1e-3) + 0.5 * self.sum
    }
}

/// Can a sound of loudness `l` be made out over the floor `n`?
pub fn stands_out(l: f32, n: f32) -> bool {
    l >= 2.0 * n
}

/// Quiet makes small sounds big: 0.6 (din) .. 1.5 (snow night).
pub fn quiet_gain(n: f32) -> f32 {
    (0.05 / n.max(1e-4)).powf(0.25).clamp(0.6, 1.5)
}

/// Loudness as the eye should read it: in silence small sounds gain more than large ones (a sneak on a snow night is twice as
/// large as `sqrt` gives, a shot unchanged). Without this every step sits at the smallest legible size.
pub fn felt(l: f32, n: f32) -> f32 {
    let silence = ((0.05 / n.max(1e-4)).ln() / 5.0f32.ln()).clamp(0.0, 1.0);
    if l >= 1.0 { l } else { l.max(1e-4).powf(1.0 - 0.4 * silence) }
}

/// Cap height in metres of a word: `gain` of the row, loudness, quiet gain, metres from the camera. Half of the perspective
/// shrink beyond 4 m is given back, as comics do.
pub fn cap_world(gain: f32, l: f32, q: f32, d_cam: f32) -> f32 {
    CAP_M * gain * l.max(0.0).sqrt() * q * (d_cam.max(4.0) / 4.0).sqrt()
}

/// Height on screen, pixels, of `h` metres at `d` metres (`tan_half` = tan of half the vertical field of view).
pub fn px_of(h: f32, d: f32, tan_half: f32, rows: f32) -> f32 {
    h / (2.0 * tan_half * d.max(0.3)) * rows
}

/// Cap height on screen after the limits (which scale with the rows).
pub fn cap_px(gain: f32, l: f32, q: f32, d_cam: f32, tan_half: f32, rows: f32, blast: bool) -> f32 {
    let k = rows / 1080.0;
    px_of(cap_world(gain, l, q, d_cam), d_cam, tan_half, rows).clamp(PX_MIN * k, if blast { PX_BLAST } else { PX_MAX } * k)
}

// ---------------------------------------------------------------- repeats (LETTER-5)

/// Same source, same word, gaps under 1.2 s: the k-th one (1, 2, ...) is drawn at this size.
pub fn repeat_scale(k: u32) -> f32 {
    0.92f32.powi(k.saturating_sub(1) as i32).max(0.70)
}
/// From the sixth on only every second one is written.
pub fn repeat_written(k: u32) -> bool {
    k < 6 || k % 2 == 0
}
pub const REPEAT_GAP_S: f32 = 1.2;

/// Contact time of a foot by speed (m/s): a slow foot writes a small long word, a run a short one.
pub fn foot_contact_s(speed: f32) -> f32 {
    match speed {
        v if v < 1.0 => 0.45,
        v if v < 2.4 => 0.25,
        v if v < 5.0 => 0.12,
        _ => 0.08,
    }
}

/// Echo that lengthens a loud sound: `mean` = mean of 6 free ray lengths, a ray that meets nothing counts 0.
pub fn echo_s(mean: f32) -> f32 {
    (0.03 * (mean - 3.0)).clamp(0.0, 0.9)
}

// ---------------------------------------------------------------- the bomb (LETTER-14)

pub const TICK_NEAR_M: f32 = 1.5;
pub const TICK_FAR_M: f32 = 25.0;

/// Cap height of a tick, pixels at 1080 rows: nearness 65 %, urgency 35 %, on a geometric scale from 18 to 150.
pub fn tick_px(r_m: f32, left_s: f32) -> f32 {
    let c = 1.0 - ((r_m - TICK_NEAR_M) / (TICK_FAR_M - TICK_NEAR_M)).clamp(0.0, 1.0);
    let u = 1.0 - (left_s / 60.0).clamp(0.0, 1.0);
    18.0 * (150.0f32 / 18.0).powf(0.65 * c + 0.35 * u)
}

/// Seconds between two ticks: 1.0 until 30 s are left, then down to 0.34.
pub fn tick_period(left_s: f32) -> f32 {
    0.34 + 0.66 * (left_s.max(0.0) / 30.0).min(1.0).powf(0.8)
}

/// Contour of a tick as a share of its height, thicker with urgency.
pub fn tick_contour(left_s: f32) -> f32 {
    0.06 + 0.08 * (1.0 - (left_s / 60.0).clamp(0.0, 1.0))
}

// ---------------------------------------------------------------- brass (LETTER-13)

/// Loudness of a casing that meets this floor; each later contact is drawn at 0.6 of the last.
pub fn casing_loudness(s: Surface) -> f32 {
    use Surface::*;
    0.10 * match s {
        Metal => 1.6,
        Ice | Glass => 1.4,
        Stone => 1.2,
        Wood => 1.0,
        Water | Gravel => 0.6,
        _ => 0.4,
    }
}

/// Sounds that gunfire can cover on the page. A shot, its impact or a danger is never hidden by the last shot.
pub fn can_be_covered(cue: CueId) -> bool {
    cue.sound().voice == super::Voice::Mood
}

#[cfg(test)]
mod tests {
    use super::*;
    const TAN: f32 = 0.487_732_6; // half of 52 degrees

    #[test]
    fn the_same_footstep_is_large_in_silence_and_vanishes_in_gunfire() {
        // One run step on concrete: L 0.30, 3.5 m from the camera, a calm town by day (floor 0.020).
        let (l, weather) = (0.30, 0.020);
        let mut fire = FireNoise::default();
        let px = |f: &FireNoise| {
            let n = f.floor(weather);
            stands_out(l, n).then(|| cap_px(CueId::Step.sound().gain, felt(l, n), quiet_gain(n), 3.5, TAN, 1080.0, false))
        };
        let calm = px(&fire).expect("audible in silence");
        assert!((38.0..46.0).contains(&calm), "council model 37 px, + 15 % by `felt`: {calm}");
        fire.add(0.8, 1.0); // one pistol shot at the ear
        assert_eq!(px(&fire), None, "covered");
        let (mut t, mut back) = (0.0, None);
        let mut last = 0.0;
        while t < 16.0 {
            t += 0.1;
            fire.tick(0.1);
            if let Some(p) = px(&fire) {
                back.get_or_insert((t, p));
                assert!(p >= last, "it only grows back");
                last = p;
            }
        }
        let (t_back, p_back) = back.expect("comes back");
        assert!((2.0..4.0).contains(&t_back), "about 3 s: {t_back}");
        assert!(p_back < calm * 0.8 && last > calm * 0.95, "smaller at first: {p_back}, then {last} of {calm}");
    }

    #[test]
    fn a_long_burst_does_not_deafen_for_ever() {
        let mut fire = FireNoise::default();
        for _ in 0..60 {
            fire.add(0.95, 1.0);
        }
        let mut t = 0.0;
        while !stands_out(0.30, fire.floor(0.02)) {
            fire.tick(0.05);
            t += 0.05;
        }
        assert!((4.0..8.0).contains(&t), "steps come back within 8 s: {t}");
    }

    #[test]
    fn size_never_rises_with_distance_nor_falls_with_loudness() {
        for l in [0.05, 0.2, 0.7, 1.5] {
            let h: Vec<f32> = (1..200).map(|d| cap_px(1.0, l, 1.0, d as f32 * 0.5, TAN, 1080.0, false)).collect();
            assert!(h.windows(2).all(|w| w[1] <= w[0]));
        }
        let h: Vec<f32> = (1..60).map(|l| cap_px(1.0, l as f32 * 0.05, 1.0, 8.0, TAN, 1080.0, true)).collect();
        assert!(h.windows(2).all(|w| w[1] >= w[0]));
        // the owner's case: a slow step (sneak, L 0.03) in silent snow is as large as a run in a quiet town was (council: 17 px)
        let sneak = cap_px(1.0, felt(0.03, 0.010), quiet_gain(0.010), 3.5, TAN, 1080.0, false);
        assert!((26.0..34.0).contains(&sneak), "{sneak}");
        assert!((felt(0.03, 0.5) - 0.03).abs() < 1e-6 && felt(1.2, 0.01) == 1.2);
        // council table: own pistol 68 px, pistol at 20 m 26, blast L 1.5 at 10 m 101
        let q = quiet_gain(0.02);
        for (gain, l, d, want) in [(1.0, 1.0, 3.5, 68.0), (1.0, 1.0, 20.0, 26.0), (2.2, 1.5, 10.0, 101.0)] {
            let p = cap_px(gain, l, q, d, TAN, 1080.0, true);
            assert!((p - want).abs() < want * 0.12, "{p} {want}");
        }
    }

    #[test]
    fn the_tick_says_how_near_and_how_long() {
        for t in 0..=60 {
            for r in 2..25 {
                assert!(tick_px(r as f32, t as f32) > tick_px(r as f32 + 1.0, t as f32) - 1e-3);
                assert!(t == 60 || tick_px(r as f32, t as f32) > tick_px(r as f32, t as f32 + 1.0));
            }
            assert!(tick_period(t as f32) <= tick_period(t as f32 + 1.0) && tick_period(t as f32) >= 1.0 / 2.95);
        }
        for (r, t, want) in [(25.0, 60.0, 18.0), (8.0, 30.0, 71.0), (1.5, 1.0, 148.0)] {
            assert!((tick_px(r, t) - want).abs() < 2.0, "{} {want}", tick_px(r, t));
        }
    }

    #[test]
    fn a_walk_wears_its_word_out() {
        assert_eq!((repeat_scale(1), repeat_written(5), repeat_written(7), repeat_written(8)), (1.0, true, false, true));
        assert!(repeat_scale(4) < repeat_scale(3) && repeat_scale(40) == 0.70);
        assert!(foot_contact_s(0.6) > foot_contact_s(1.6) && foot_contact_s(3.5) > foot_contact_s(6.0));
    }
}
