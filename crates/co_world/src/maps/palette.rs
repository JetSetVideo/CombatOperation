//! Era palettes (paper / ink / 3 accents) and sky presets per time of day + weather.
use super::kit::{srgb, v, Kit};
use crate::def::{TimeOfDay, Weather, CANON};

/// Comic palette per era: 50s muted warm, 60s pop, 70s brown/orange, 80s neon,
/// 90s teal/orange, 2010 desaturated. Returned colours are LINEAR.
pub fn era_palette(year: u32) -> ([f32; 3], [f32; 3], [[f32; 3]; 3]) {
    let (p, i, a) = match year {
        0..=1959 => ((0.93, 0.88, 0.76), (0.13, 0.10, 0.08), [(0.70, 0.27, 0.20), (0.82, 0.66, 0.32), (0.32, 0.42, 0.46)]),
        1960..=1969 => ((0.98, 0.95, 0.86), (0.05, 0.05, 0.08), [(0.95, 0.20, 0.25), (1.00, 0.80, 0.10), (0.10, 0.55, 0.85)]),
        1970..=1979 => ((0.92, 0.85, 0.70), (0.16, 0.10, 0.06), [(0.86, 0.45, 0.10), (0.55, 0.33, 0.15), (0.76, 0.66, 0.25)]),
        1980..=1989 => ((0.90, 0.90, 0.95), (0.06, 0.04, 0.12), [(1.00, 0.15, 0.60), (0.10, 0.95, 0.95), (0.60, 0.20, 1.00)]),
        1990..=1999 => ((0.93, 0.92, 0.88), (0.05, 0.08, 0.09), [(0.00, 0.60, 0.60), (1.00, 0.50, 0.10), (0.15, 0.25, 0.35)]),
        _ => ((0.88, 0.87, 0.85), (0.10, 0.10, 0.10), [(0.55, 0.38, 0.32), (0.45, 0.50, 0.55), (0.74, 0.70, 0.60)]),
    };
    let c = |t: (f32, f32, f32)| srgb(t.0, t.1, t.2);
    (c(p), c(i), [c(a[0]), c(a[1]), c(a[2])])
}

/// Year of a CANON mission (0 = proving ground, 1965).
pub fn year_of(mission: u32) -> u32 {
    CANON.iter().find(|c| c.0 == mission).map(|c| c.1).unwrap_or(1965)
}

/// Apply era palette + sun/ambient/fog presets from CANON to the level.
pub fn apply_canon(k: &mut Kit) {
    let id = k.l.mission_id;
    let (tod, weather) = CANON.iter().find(|c| c.0 == id).map(|c| (c.6, c.7)).unwrap_or((TimeOfDay::Day, Weather::Clear));
    let (paper, ink, acc) = era_palette(year_of(id));
    k.l.paper = paper;
    k.l.ink = ink;
    k.l.accents = acc;
    apply_sky(k, tod, weather);
    // Per-set overrides (SETS-A, wave 2): the landmark must read from the start zone.
    if id == 1 {
        // Werfen: snow-night fog 25/130 hid the castle 105-150 m from the start; keep a long, clear night.
        k.l.fog_start = 60.0;
        k.l.fog_end = 520.0;
    }
}

pub fn apply_sky(k: &mut Kit, tod: TimeOfDay, weather: Weather) {
    let l = &mut k.l;
    let (dir, lux, sun, amb, amb_c, fog_c) = match tod {
        TimeOfDay::Day => (v(-0.4, -1.0, -0.3), 11000.0, (1.0, 0.96, 0.88), 450.0, (0.90, 0.92, 1.00), (0.78, 0.84, 0.92)),
        TimeOfDay::Dusk => (v(-0.85, -0.28, 0.35), 3800.0, (1.0, 0.62, 0.36), 230.0, (0.78, 0.62, 0.82), (0.86, 0.58, 0.50)),
        TimeOfDay::Dawn => (v(0.85, -0.30, -0.25), 2600.0, (1.0, 0.78, 0.62), 210.0, (0.70, 0.76, 0.92), (0.80, 0.74, 0.72)),
        TimeOfDay::Night => (v(0.3, -0.8, 0.4), 6.0, (0.55, 0.65, 1.0), 80.0, (0.45, 0.52, 0.80), (0.05, 0.06, 0.11)),
    };
    let (lux_k, amb_k, f0, f1) = match weather {
        Weather::Clear => (1.0, 1.0, 90.0, 420.0),
        Weather::Overcast => (0.45, 1.25, 60.0, 260.0),
        Weather::Rain => (0.35, 1.1, 30.0, 160.0),
        Weather::Snow => (0.5, 1.2, 25.0, 130.0),
        Weather::Fog => (0.3, 1.0, 6.0, 55.0),
        Weather::Storm => (0.25, 0.9, 20.0, 110.0),
    };
    let fog_c = match (weather, tod) {
        (Weather::Overcast, TimeOfDay::Day) => (0.70, 0.72, 0.74),
        (Weather::Rain, TimeOfDay::Dawn) => (0.62, 0.66, 0.66),
        (Weather::Rain, TimeOfDay::Dusk) => (0.42, 0.40, 0.48),
        (Weather::Fog, TimeOfDay::Night) => (0.16, 0.17, 0.20),
        (Weather::Snow, TimeOfDay::Night) => (0.12, 0.14, 0.22),
        _ => fog_c,
    };
    l.sun_dir = dir.normalize();
    l.sun_lux = lux * lux_k;
    l.sun_color = srgb(sun.0, sun.1, sun.2);
    l.ambient = amb * amb_k;
    l.ambient_color = srgb(amb_c.0, amb_c.1, amb_c.2);
    l.fog_color = srgb(fog_c.0, fog_c.1, fog_c.2);
    l.fog_start = f0;
    l.fog_end = f1;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eras_differ_and_are_linear() {
        let a = era_palette(1954);
        let b = era_palette(1988);
        assert_ne!(a.2, b.2);
        for c in a.2.iter().chain(b.2.iter()) {
            assert!(c.iter().all(|x| (0.0..=1.0).contains(x)));
        }
        // sRGB 0.5 -> linear ~0.214
        assert!((srgb(0.5, 0.5, 0.5)[0] - 0.214).abs() < 0.01);
    }
}
