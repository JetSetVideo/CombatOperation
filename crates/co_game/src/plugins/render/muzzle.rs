//! Light of a muzzle flash (wave 6, C1 + C3): colour, length and reach come from `co_combat::flash` per weapon and weather,
//! a burst is ONE flash and then a held glow, and at night the most important shooter's flash is a spot with a shadow map,
//! so bodies in front of it throw a hard silhouette. With C1 / C3 off this is the wave-5 light, value for value.
use super::*;
use co_combat::flash::{flash_of, Air, FlashAir, FlashKind, FlashSpec};

/// Half-angle of the shadow-casting flash, radians (about 70 degrees: one shadow view instead of a cube's six).
const CASTER_ANGLE: f32 = 1.22;
/// Fewest rendered frames the caster burns, so its shadow can be seen at any frame rate.
const CASTER_FRAMES: u8 = 3;
/// What is left of the shooter's own point light while the caster burns: an equal light beside it would fill the shadow.
const FILL: f32 = 0.35;

#[derive(Component)]
pub struct MuzzleLight;

#[derive(Component)]
pub struct FlashCaster;

#[derive(Clone, Copy)]
pub struct Slot {
    light: Entity,
    age: f32,
    who: Option<Entity>,
    player: bool,
    /// Lumens at the peak.
    peak: f32,
    frames: u8,
    len: f32,
    range: f32,
    /// Shots less than `BURST_GAP_S` apart: the glow holds until this age.
    hold: f32,
    at: Vec3,
    dir: Vec3,
    /// Spill colour, linear.
    pub col: Vec3,
    /// 0..1.5, what the page shows of it this frame.
    pub lit: f32,
}

#[derive(Resource, Default)]
pub struct MuzzleLights {
    pub slots: Vec<Slot>,
    caster: Option<Entity>,
    pub fired: u32,
}

impl MuzzleLights {
    /// (position, pulse, colour, radius) of the burning flashes, for the grade's spill.
    pub fn spill(&self) -> impl Iterator<Item = (Vec3, f32, Vec3, f32)> + '_ {
        self.slots.iter().filter(|s| s.lit > 0.0).map(|s| (s.at, s.lit, s.col, 3.5 * (s.range / 6.0).clamp(0.8, 1.8)))
    }
}

/// Colour of every flash before wave 6.
const OLD_COL: [f32; 3] = [1.0, 0.72, 0.35];

pub fn air_of(w: co_world::Weather) -> Air {
    use co_world::Weather as W;
    match w {
        W::Rain | W::Storm => Air::Rain,
        W::Fog => Air::Fog,
        W::Snow => Air::Snow,
        W::Clear | W::Overcast => Air::Dry,
    }
}

pub fn spawn_muzzle_lights(mut commands: Commands, mut pool: ResMut<MuzzleLights>) {
    let park = Transform::from_xyz(0.0, -500.0, 0.0);
    for i in 0..MUZZLE_LIGHTS {
        let light = commands
            .spawn((PointLight { intensity: 0.0, range: 9.0, color: Color::srgb(1.0, 0.72, 0.35), shadows_enabled: false, ..default() }, park, MuzzleLight, Name::new(format!("RenderMuzzleLight{i}"))))
            .id();
        pool.slots.push(Slot { light, age: 99.0, who: None, player: false, peak: 0.0, frames: 9, len: MUZZLE_PULSE_S, range: 9.0, hold: 0.0, at: Vec3::ZERO, dir: Vec3::NEG_Z, col: Vec3::ONE, lit: 0.0 });
    }
    pool.caster = Some(
        commands
            .spawn((SpotLight { intensity: 0.0, range: 0.01, shadows_enabled: false, inner_angle: CASTER_ANGLE - 0.2, outer_angle: CASTER_ANGLE, ..default() }, park, FlashCaster, MuzzleLight, Name::new("RenderFlashCaster")))
            .id(),
    );
}

/// Share 0..1 of the peak at `age`: the wave-5 pulse with its two-frame floor, but never below the held glow inside a burst.
pub fn glow(age: f32, len: f32, frames: u8, hold: f32) -> f32 {
    let k = muzzle_pulse_frames(age, len, frames);
    if age < hold { k.max(co_combat::flash::BURST_HOLD) } else { k }
}

/// Which burning flash casts: an enemy's near the agent, then the agent's own, then the nearest. (slot, is player, distance)
pub fn pick_caster(burning: &[(usize, bool, f32)]) -> Option<usize> {
    let rank = |b: &(usize, bool, f32)| if !b.1 && b.2 < 25.0 { 0 } else if b.1 { 1 } else { 2 };
    burning.iter().min_by(|a, b| rank(a).cmp(&rank(b)).then(a.2.total_cmp(&b.2))).map(|b| b.0)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn muzzle_lights(
    time: Res<Time>,
    real: Res<Time<Real>>,
    (look, env, mut budget): (Res<RenderLook>, Res<Environment>, ResMut<FlashBudget>),
    mut pool: ResMut<MuzzleLights>,
    mut ev: EventReader<SimEvent>,
    shooters: Query<(Entity, &Actor, Option<&WeaponGrip>, Has<Player>)>,
    grips: Query<&WeaponGrip>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    mut lights: Query<(&mut PointLight, &mut Transform), (With<MuzzleLight>, Without<FlashCaster>)>,
    mut caster: Query<(&mut SpotLight, &mut Transform), With<FlashCaster>>,
    mut tel: ResMut<Telemetry>,
    mut knobs: Local<Option<(Option<f32>, Option<&'static FlashSpec>, bool)>>,
    mut frames: Local<u32>,
) {
    let warm = *frames;
    *frames = warm.saturating_add(1);
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs();
    let (c1, c3) = (!w6_off("C1"), !w6_off("C3"));
    // CO_RENDER_MUZZLE_S: longer pulse for captures. CO_LIGHT_FLASH=<weapon id>: every shot flashes like that weapon.
    let (len_env, spec_env, flat) = *knobs.get_or_insert_with(|| {
        let id = std::env::var("CO_LIGHT_FLASH").ok().and_then(|v| co_combat::flash::FLASHES.iter().find(|f| f.id == v));
        (std::env::var("CO_RENDER_MUZZLE_S").ok().and_then(|v| v.parse().ok()), id, std::env::var("CO_LIGHT_CASTER").is_ok_and(|v| v == "flat"))
    });
    let eye = cam.single().map_or(Vec3::ZERO, |c| c.translation());
    for e in ev.read() {
        let co_core::GameEvent::ShotFired { shooter, origin, dir, suppressed, .. } = &e.0 else { continue };
        if pool.slots.is_empty() {
            break;
        }
        pool.fired += 1;
        let who = shooters.iter().find(|w| w.1.id == *shooter);
        let ent = who.map(|w| w.0);
        let grip = who.and_then(|w| w.2);
        let at = grip.map(|g| g.muzzle_world).filter(|m| *m != Vec3::ZERO).unwrap_or(*origin);
        let id = grip.and_then(|g| co_combat::weapons::by_name(&g.name)).map_or("p9", |d| d.id);
        let spec = spec_env.unwrap_or(flash_of(id));
        // one light per shooter: a burst keeps its light, a new shooter takes the oldest
        let i = pool.slots.iter().position(|s| ent.is_some() && s.who == ent).unwrap_or_else(|| (0..pool.slots.len()).max_by(|a, b| pool.slots[*a].age.total_cmp(&pool.slots[*b].age)).unwrap_or(0));
        let burst = c1 && pool.slots[i].who == ent && pool.slots[i].age < co_combat::flash::BURST_GAP_S;
        let night = if look.night { 140_000.0 } else { 120_000.0 };
        let (peak, len, range, col) = if c1 {
            let air = FlashAir::of(air_of(env.weather), env.temp_c);
            let quiet = if *suppressed { 0.0 } else { 1.0 };
            // a flash close to the eye fills the frame: ask the page's one limiter
            let area = if look.night && at.distance(eye) < 12.0 { 0.5 } else { 0.05 };
            let k = if spec.light_lm > 0.0 && quiet > 0.0 { budget.ask(FlashKind::Muzzle, area, real.elapsed_secs()) } else { 0.0 };
            let c = air.colours(spec).1;
            tel.set("flash_id", co_combat::flash::FLASHES.iter().position(|f| f.id == spec.id).unwrap_or(0) as f64);
            tel.set("flash_hue", hue_deg(Vec3::from(c)) as f64);
            (spec.light_lm * quiet * k, spec.light_ms * 0.001, spec.range_m * air.range, srgb3(c[0], c[1], c[2]))
        } else {
            (if *suppressed { 0.25 } else { 1.0 } * night, MUZZLE_PULSE_S, if look.night { 7.0 } else { 9.0 }, srgb3(OLD_COL[0], OLD_COL[1], OLD_COL[2]))
        };
        let s = &mut pool.slots[i];
        *s = Slot { light: s.light, age: 0.0, who: ent, player: who.is_some_and(|w| w.3), peak, frames: 0, len: len_env.unwrap_or(len), range, hold: if burst { 0.12 } else { 0.0 }, at, dir: dir.normalize_or(Vec3::NEG_Z), col, lit: 0.0 };
    }

    let mut burning: Vec<(usize, bool, f32)> = vec![];
    for (i, s) in pool.slots.iter_mut().enumerate() {
        // at least two rendered frames per shot whatever the frame time; three where a shadow has to be seen
        let mut k = glow(s.age, s.len, s.frames, s.hold);
        if c3 && look.night && s.frames < CASTER_FRAMES {
            k = k.max(0.6);
        }
        s.lit = if s.peak > 0.0 { (s.peak / 120_000.0).min(1.5) * k } else { 0.0 };
        if s.lit > 0.0 {
            s.frames = s.frames.saturating_add(1);
            if let Some(m) = s.who.and_then(|w| grips.get(w).ok()).map(|g| g.muzzle_world).filter(|m| *m != Vec3::ZERO) {
                s.at = m;
            }
            burning.push((i, s.player, s.at.distance(eye)));
        }
    }
    let cast = if c3 && look.night { pick_caster(&burning) } else { None };
    for (i, s) in pool.slots.iter_mut().enumerate() {
        let Ok((mut pl, mut tf)) = lights.get_mut(s.light) else { continue };
        if s.lit > 0.0 {
            let lm = s.lit * 120_000.0;
            pl.intensity = if cast == Some(i) { lm * FILL } else { lm };
            pl.range = s.range;
            pl.color = Color::linear_rgb(s.col.x, s.col.y, s.col.z);
            tf.translation = s.at;
            tel.set("render.muzzle_light_x", s.at.x as f64);
            tel.set("render.muzzle_light_y", s.at.y as f64);
            tel.set("render.muzzle_light_z", s.at.z as f64);
            tel.set("render.muzzle_light_lm", lm as f64);
            tel.set("flash_frames", s.frames as f64);
        } else if pl.intensity != 0.0 {
            // idle: zero intensity + tiny range far below the map (a light whose Visibility was toggled did not light again)
            pl.intensity = 0.0;
            pl.range = 0.01;
            tf.translation = Vec3::new(0.0, -500.0, 0.0);
        }
        s.age += dt;
    }
    if let Some((mut sl, mut tf)) = pool.caster.and_then(|e| caster.get_mut(e).ok()) {
        match cast.map(|i| pool.slots[i]) {
            Some(s) => {
                sl.intensity = s.lit * 120_000.0 * 1.6;
                sl.range = s.range * 1.6;
                sl.color = Color::linear_rgb(s.col.x, s.col.y, s.col.z);
                // CO_LIGHT_CASTER=flat: the same light without its shadow (A/B proof only)
                sl.shadows_enabled = !flat;
                *tf = Transform::from_translation(s.at + s.dir * 0.08).looking_to(s.dir, if s.dir.y.abs() > 0.99 { Vec3::X } else { Vec3::Y });
            }
            // the shadow view of the first flash is prepared while the level boots, far under the map
            None if c3 && look.night && warm < crate::plugins::fx::warm::WARM_FRAMES && crate::plugins::fx::warm::warm_on() => {
                (sl.intensity, sl.range, sl.shadows_enabled) = (1.0, 2.0, true);
                *tf = Transform::from_xyz(0.0, -500.0, 0.0);
            }
            None if sl.intensity > 0.0 => {
                (sl.intensity, sl.range, sl.shadows_enabled) = (0.0, 0.01, false);
                tf.translation = Vec3::new(0.0, -500.0, 0.0);
            }
            None => {}
        }
    }
    tel.set("flash_casters", cast.is_some() as u32 as f64);
    tel.set("render.muzzle_lights_lit", burning.len() as f64);
    tel.set("render.muzzle_shots", pool.fired as f64);
    tel.set("render2_muzzle_us", t0.elapsed().as_secs_f64() * 1e6);
}

#[cfg(test)]
mod tests {
    use super::*;
    use co_combat::flash::FLASHES;

    /// LIGHT-7: no weapon may flash in the colour that means "enemy" on that page, in any weather.
    #[test]
    fn no_flash_wears_the_enemy_colour() {
        for m in 0..=12 {
            for night in [false, true] {
                let rim = hue_deg(script_for(m, night).enemy_rim);
                for f in FLASHES.iter().filter(|f| f.light_lm > 0.0) {
                    for air in [Air::Dry, Air::Rain, Air::Fog, Air::Snow] {
                        let c = FlashAir::of(air, 5.0).colours(f).0;
                        // hues are compared as the council did: on the sRGB colour
                        let srgb = |v: Vec3| { let c = Color::linear_rgb(v.x, v.y, v.z).to_srgba(); Vec3::new(c.red, c.green, c.blue) };
                        let r = hue_deg(srgb(script_for(m, night).enemy_rim));
                        let d = (hue_deg(Vec3::from(c)) - r).abs();
                        assert!(d.min(360.0 - d) >= 18.0, "M{m} night {night} {} in {air:?}: {d:.1} deg from the rim ({rim:.0})", f.id);
                    }
                }
            }
        }
    }

    #[test]
    fn a_burst_glows_instead_of_strobing() {
        // 750 rpm: 80 ms between shots. From the second shot on the room never drops under the held glow.
        for i in 0..8 {
            assert!(glow(i as f32 * 0.01, 0.04, 2 + i, 0.12) >= co_combat::flash::BURST_HOLD);
        }
        assert_eq!(glow(0.2, 0.04, 9, 0.12), 0.0);
        assert_eq!(glow(0.05, 0.04, 9, 0.0), 0.0, "a single shot is short");
    }

    #[test]
    fn the_enemy_who_shoots_at_us_casts_first() {
        assert_eq!(pick_caster(&[(0, true, 3.0), (1, false, 15.0), (2, false, 9.0)]), Some(2));
        assert_eq!(pick_caster(&[(0, true, 3.0), (1, false, 40.0)]), Some(0));
        assert_eq!(pick_caster(&[]), None);
    }
}
