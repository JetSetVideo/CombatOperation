//! ARMS lane (wave 5b). B4 barrel heat — writes `state::WeaponHeat` on every actor.
//!
//! * `attach`: every new `Actor` gets `WeaponHeat` (ambient = `LevelDef::ambient_c`) + the private per-slot barrels.
//! * `gate` (between CoSet::Script and CoSet::Combat): an over-heated active barrel clears the player's fire intent
//!   (COMBAT's fire() never sees the trigger) — the forced cool-down.
//! * `shots_and_cooling` (after CoSet::Combat): every `ShotFired` heats the shooter's barrel (player: active slot; bots:
//!   slot 0, spec from the calibre); every barrel cools (Newton + radiation toward ambient, sun, rain/snow, wind:
//!   `co_combat::heat`); publishes `heat01 / overheated / cooldown_s / temp_c`; the player's reticle cone grows by
//!   `heat_spread_deg` (ballistics.rs adds the same cone to the round) and each shot kicks `recoil_mult - 1` more.
//! * Telemetry `arms_heat01`, `arms_heat_c`, `arms_overheated`, `arms_heat_spread_deg`, `arms_heat_lockouts`,
//!   `arms_ambient_c`, `arms_cool_mult`, `arms_sun_w_m2`, `arms_heat_us`.
//! * QA: `CO_ARMS_TEST_HEAT=<shots/s>` adds that many virtual shots per second to the player's active barrel (heat path
//!   only, no rounds) — proves lockout/cooling in any scenario.
//! Kill switch: `CO_ARMS_OFF=1` (no component, no gate, nothing).
use crate::state::*;
use bevy::prelude::*;
use co_combat::heat::{self as h, BarrelHeat, BarrelSpec, Climate};

pub struct HeatPlugin;

impl Plugin for HeatPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("CO_ARMS_OFF").is_ok_and(|v| v == "1") {
            return;
        }
        let test_rate = std::env::var("CO_ARMS_TEST_HEAT").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        app.insert_resource(HeatCfg { climate: None, test_rate, test_acc: 0.0, lockouts: 0 })
            .add_systems(Update, (attach, gate).chain().after(CoSet::Script).before(CoSet::Combat))
            .add_systems(Update, shots_and_cooling.after(CoSet::Combat).before(CoSet::Ballistics));
    }
}

#[derive(Resource)]
struct HeatCfg {
    climate: Option<Climate>,
    test_rate: f32,
    test_acc: f32,
    lockouts: u32,
}

/// Private per-slot barrel state (WeaponHeat is the public view).
#[derive(Component)]
pub struct ArmsBarrels {
    barrels: [BarrelHeat; 5],
    specs: [Option<BarrelSpec>; 5],
    /// Calibre of each slot (for the heat cone), None = unknown / launcher.
    calibers: [Option<co_core::Caliber>; 5],
    recoil_v: [f32; 5],
    recovery: [f32; 5],
    /// Extra recoil offset (deg) still to recover, player only.
    extra_kick: f32,
    /// Cached lockout ETA (s) and its age: the ETA is a simulated cool-down (hundreds of sub-steps), so it is re-solved
    /// every 0.5 s and counted down in between (REVIEW FRONT nit: 55-250 us while locked).
    eta: f32,
    eta_age: f32,
}

fn level_climate(level: &LevelInfo) -> Climate {
    let id = level.mission_id;
    let ambient = co_world::maps::level(id).map(|l| l.ambient_c).unwrap_or(18.0);
    let canon = co_world::CANON.iter().find(|c| c.0 == id);
    let weather = canon.map(|c| format!("{:?}", c.7).to_lowercase()).unwrap_or_else(|| "clear".into());
    let tod = if level.is_night { "night".to_string() } else { canon.map(|c| format!("{:?}", c.6).to_lowercase()).unwrap_or_else(|| "day".into()) };
    Climate::from_level(ambient, &weather, &tod)
}

fn attach(mut commands: Commands, mut cfg: ResMut<HeatCfg>, level: Option<Res<LevelInfo>>, q: Query<Entity, (With<Actor>, Without<WeaponHeat>)>, mut tel: ResMut<Telemetry>) {
    if q.is_empty() {
        return;
    }
    let cl = *cfg.climate.get_or_insert_with(|| level.as_deref().map(level_climate).unwrap_or(Climate::dry(18.0)));
    tel.set("arms_ambient_c", cl.ambient_c as f64);
    tel.set("arms_cool_mult", cl.convection_mult() as f64);
    tel.set("arms_sun_w_m2", cl.sun_w_m2 as f64);
    for e in &q {
        commands.entity(e).insert((
            WeaponHeat { temp_c: [cl.ambient_c; 5], ambient_c: cl.ambient_c, heat01: 0.0, overheated: false, cooldown_s: 0.0 },
            ArmsBarrels { barrels: [BarrelHeat::at_ambient(cl.ambient_c); 5], specs: [None; 5], calibers: [None; 5], recoil_v: [0.0; 5], recovery: [8.0; 5], extra_kick: 0.0, eta: 0.0, eta_age: 1.0 },
        ));
    }
}

fn gate(mut intent: ResMut<PlayerIntent>, q: Query<&WeaponHeat, With<Player>>) {
    if q.single().is_ok_and(|w| w.overheated) {
        intent.fire_held = false;
        intent.fire_pressed = false;
    }
}

#[allow(clippy::type_complexity)]
fn shots_and_cooling(
    time: Res<Time>,
    mut cfg: ResMut<HeatCfg>,
    mut ev: EventReader<SimEvent>,
    mut q: Query<(&Actor, &mut WeaponHeat, &mut ArmsBarrels, Option<&LoadoutView>, Option<&mut AimState>, Has<Player>)>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs().min(0.25);
    let Some(cl) = cfg.climate else {
        ev.clear();
        return;
    };
    let mut shots: Vec<(co_core::EntityId, co_core::Caliber)> = Vec::new();
    for e in ev.read() {
        if let co_core::GameEvent::ShotFired { shooter, caliber, .. } = e.0 {
            shots.push((shooter, caliber));
        }
    }
    // QA: virtual shots on the player's active barrel.
    let mut test_shots = 0u32;
    if cfg.test_rate > 0.0 {
        cfg.test_acc += cfg.test_rate * dt;
        while cfg.test_acc >= 1.0 {
            cfg.test_acc -= 1.0;
            test_shots += 1;
        }
    }
    let fallback = h::barrel_spec_for_caliber(co_core::Caliber::Para9);
    let mut new_lockouts = 0;
    for (actor, mut wh, mut b, lo, aim, is_player) in &mut q {
        let slot = if is_player { lo.map(|l| (l.active_slot as usize).min(4)).unwrap_or(0) } else { 0 };
        // Player: the active slot's catalogue weapon defines its barrel.
        if is_player && b.specs[slot].is_none() {
            if let Some(d) = lo.and_then(|l| co_combat::weapons::by_name(&l.weapon_name)) {
                b.specs[slot] = Some(h::barrel_spec(&d));
                b.calibers[slot] = d.caliber;
                b.recoil_v[slot] = d.recoil.vertical_deg;
                b.recovery[slot] = d.recoil.recovery_per_s;
            }
        }
        let mut fired = 0u32;
        for &(who, cal) in &shots {
            if who != actor.id {
                continue;
            }
            if b.specs[slot].is_none() || (!is_player && b.calibers[slot] != Some(cal)) {
                b.specs[slot] = Some(h::barrel_spec_for_caliber(cal));
                b.calibers[slot] = Some(cal);
            }
            fired += 1;
        }
        let real = fired;
        if is_player && !b.barrels[slot].overheated {
            fired += test_shots;
        }
        for _ in 0..fired {
            let spec = b.specs[slot].unwrap_or(fallback);
            if b.barrels[slot].shot(&spec) {
                new_lockouts += 1;
            }
        }
        // Cool every barrel (holstered ones too).
        for s in 0..5 {
            let spec = b.specs[s].unwrap_or(fallback);
            b.barrels[s].step(&spec, &cl, dt);
            wh.temp_c[s] = b.barrels[s].temp_c;
        }
        let bh = b.barrels[slot];
        let h01 = bh.heat01(cl.ambient_c);
        wh.ambient_c = cl.ambient_c;
        wh.heat01 = h01;
        wh.overheated = bh.overheated;
        if !bh.overheated {
            b.eta = 0.0;
            b.eta_age = 1.0;
        } else if b.eta_age >= 0.5 {
            b.eta = bh.lockout_left_s(&b.specs[slot].unwrap_or(fallback), &cl);
            b.eta_age = 0.0;
        } else {
            b.eta = (b.eta - dt).max(0.0);
            b.eta_age += dt;
        }
        wh.cooldown_s = b.eta;
        if !is_player {
            continue;
        }
        if let Some(mut aim) = aim {
            // Recoil: each real shot kicks (recoil_mult - 1) x the weapon's vertical kick more; recovered like COMBAT's.
            if real > 0 {
                let extra = b.recoil_v[slot] * (h::recoil_mult(h01) - 1.0) * real as f32;
                aim.pitch += extra.to_radians();
                b.extra_kick += extra;
                tel.set("arms_heat_extra_kick_deg", extra as f64);
            }
            if b.extra_kick > 1e-4 {
                let back = b.extra_kick * (1.0 - (-b.recovery[slot] * dt).exp());
                b.extra_kick -= back;
                aim.pitch -= (back * 0.8).to_radians();
            }
            // Reticle: COMBAT's cone + the heat cone (the round gets the same cone in ballistics.rs).
            let extra = b.calibers[slot].map(|c| h::heat_spread_deg(h01, c)).unwrap_or(0.0);
            aim.spread_deg += extra;
            tel.set("arms_heat_spread_deg", extra as f64);
        }
        tel.set("arms_heat01", h01 as f64);
        tel.set("arms_heat_c", bh.temp_c as f64);
        tel.set("arms_overheated", if bh.overheated { 1.0 } else { 0.0 });
        tel.set("arms_heat_cooldown_s", wh.cooldown_s as f64);
        tel.set("arms_heat_slot", slot as f64 + 1.0);
    }
    cfg.lockouts += new_lockouts;
    tel.set("arms_heat_lockouts", cfg.lockouts as f64);
    tel.set("arms_heat_us", t0.elapsed().as_secs_f64() * 1e6);
}
