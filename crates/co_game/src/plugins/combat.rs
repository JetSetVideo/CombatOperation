//! COMBAT lane (client side). Wires `co_combat` (pure rules) to the ECS:
//! loadout (5 era slots, keys 1..5), switching (holster + stow + draw), ADS with
//! weapon-derived times, breath hold (sprint while aiming), reticle stability ->
//! `AimState.{ads, spread_deg, sway_deg, target_point}` + recoil pitch/yaw kick,
//! firing (`ShotFired` + `Noise`), throwables, damage for every actor from
//! `BodyHit` (part -> region injuries), health regen with a decaying cap,
//! stress + state of mind, and the camera-FX drive (`CameraFx.trauma/suppression/
//! fov_kick/flash`). `CO_COMBAT_SELFTEST=1` scripts damage on the player.
//! Formulas live in `crates/co_combat/src/*.rs` (documented there).
use crate::state::*;
use bevy::prelude::*;
use co_combat::{self as cc, Breath, CameraFxDrive, Injuries, Loadout, Mind, RecoilState, RegenConfig, StabilityInput, StanceK, StressModel, Throwable, VitalEvent, Vitals};
use co_core::events::NoiseKind;
use co_core::{BodyPart, EntityId, GameEvent, Ray, Rng};
use std::sync::atomic::{AtomicU64, Ordering};

mod ammo7;

pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        let selftest = std::env::var("CO_COMBAT_SELFTEST").map(|v| v == "1").unwrap_or(false);
        app.insert_resource(CombatRng(Rng::new(42)))
            .insert_resource(RegenCfg(RegenConfig::default()))
            .insert_resource(PlayerFxDrive::default())
            .insert_resource(SelfTest { on: selftest, t: 0.0, next: 0, near_acc: 0.0 })
            .init_resource::<Throws>()
            .add_systems(PostStartup, equip_player)
            .add_systems(Update, (attach_body, weapons, fire, throws, weapon_prop).chain().in_set(CoSet::Combat))
            .add_systems(Update, (self_test, apply_damage, regen_and_stress).chain().in_set(CoSet::Damage));
        ammo7::build(app);
    }
}

#[derive(Resource)]
pub struct CombatRng(pub Rng);

#[derive(Resource, Clone, Copy)]
pub struct RegenCfg(pub RegenConfig);

/// Player camera-FX accumulator (intensity x duration -> trauma/vignette/desat/fov).
#[derive(Resource, Default)]
pub struct PlayerFxDrive(pub CameraFxDrive);

#[derive(Resource)]
pub struct SelfTest {
    pub on: bool,
    pub t: f32,
    pub next: usize,
    pub near_acc: f32,
}

/// The player's weapons. Slot index 0..=4 == keys 1..5.
#[derive(Component)]
pub struct Weapons {
    pub loadout: Loadout,
    pub mags: Vec<u32>,
    pub pending: Option<usize>,
    pub switch_total: f32,
    pub switch_left: f32,
    pub switch_elapsed: f32,
    pub switch_from: usize,
    pub cooldown: f32,
    pub reload_left: f32,
    pub recoil: RecoilState,
    pub breath: Breath,
    pub phase: f32,
}

/// Per-actor combat body state (every actor with `Health`).
#[derive(Component, Default)]
pub struct CombatBody {
    pub injuries: Injuries,
    pub mind: Mind,
    pub healed_run: f32,
}

struct Thrown {
    kind: Throwable,
    owner: EntityId,
    pos: Vec3,
    vel: Vec3,
    fuse: f32,
}

#[derive(Resource, Default)]
struct Throws(Vec<Thrown>);

static COMBAT_NS: AtomicU64 = AtomicU64::new(0);

/// Adds the lifetime of the enclosing system run to `COMBAT_NS` (works across early returns).
struct Span(std::time::Instant);

impl Span {
    fn start() -> Self {
        Span(std::time::Instant::now())
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        COMBAT_NS.fetch_add(self.0.elapsed().as_nanos() as u64, Ordering::Relaxed);
    }
}

/// Telemetry set without allocating a key when it already exists.
fn tset(tel: &mut Telemetry, k: &str, v: f64) {
    if let Some(x) = tel.counters.get_mut(k) {
        *x = v;
    } else {
        tel.set(k, v);
    }
}

fn tadd(tel: &mut Telemetry, k: &str, v: f64) {
    if let Some(x) = tel.counters.get_mut(k) {
        *x += v;
    } else {
        tel.set(k, v);
    }
}

fn stance_k(s: Stance) -> StanceK {
    match s {
        Stance::Stand => StanceK::Stand,
        Stance::Crouch => StanceK::Crouch,
        Stance::Prone => StanceK::Prone,
    }
}

/// Visible stand-in for the weapon in hand / on the sling (one entity, meshes cached per slot).
#[derive(Component)]
pub struct WeaponProp {
    meshes: Vec<Handle<Mesh>>,
}

/// The drawn round of a weapon: its calibre, or its own id where it has none (darts, 40 mm). Throwables have none.
fn cartridge_of(def: &cc::WeaponDef) -> &'static str {
    let id = def.caliber.map_or_else(|| def.id.to_string(), |c| format!("{c:?}"));
    co_law::ammo::CARTRIDGES.iter().find(|c| c.id == id).map_or("", |c| c.id)
}

fn equip_player(
    mut commands: Commands,
    level: Option<Res<LevelInfo>>,
    q: Query<Entity, With<Player>>,
    mut tel: ResMut<Telemetry>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let year = level.as_ref().map(|l| l.era_year).unwrap_or(1965);
    let mission = level.as_ref().map(|l| l.mission_id);
    let from_mission: Option<Vec<cc::WeaponDef>> = mission
        .and_then(|id| co_world::missions::missions().into_iter().find(|m| m.id == id))
        .map(|m| m.loadout.iter().filter_map(|n| cc::weapons::by_name(n)).collect::<Vec<_>>())
        .filter(|v| v.len() == 5);
    let used_mission = from_mission.is_some();
    let defs = from_mission.unwrap_or_else(|| cc::era_loadout(year).iter().filter_map(|id| cc::by_id(id)).collect());
    let mut loadout = Loadout::new(defs);
    // E6: the dart pistol takes the place of the louder sidearm on M4, M5 and M10.
    // QA: `CO_ARMS6_DARTS=<weapon id it replaces>,<darts>` issues it anywhere.
    let test = std::env::var("CO_ARMS6_DARTS").ok();
    let test = test.as_ref().and_then(|v| v.split_once(',')).and_then(|(id, n)| Some((id, n.trim().parse::<u32>().ok()?)));
    if let (false, Some((out, n))) = (w6_off("E6"), test.or(mission.and_then(cc::dart::issue))) {
        let ok = loadout.issue_darts(out, n);
        tset(&mut tel, "arms6_darts_issued", if ok { n as f64 } else { -1.0 });
    }
    // After the darts: the pistol they replace must not leave its magazine behind.
    let mags: Vec<u32> = loadout.slots.iter().map(|d| d.mag).collect();
    loadout.active = 1.min(loadout.slots.len().saturating_sub(1));
    tset(&mut tel, "loadout_from_mission", if used_mission { 1.0 } else { 0.0 });
    tset(&mut tel, "loadout_mass_kg", loadout.total_mass() as f64);
    let prop_meshes: Vec<Handle<Mesh>> = loadout
        .slots
        .iter()
        .map(|d| if d.throwable.is_some() { meshes.add(Sphere::new(0.055)) } else { meshes.add(Cuboid::new(0.05, 0.09 + 0.012 * d.mass_kg.min(6.0), d.length_m)) })
        .collect();
    let mat = mats.add(StandardMaterial { base_color: Color::srgb(0.12, 0.12, 0.14), perceptual_roughness: 0.6, ..default() });
    commands.spawn((Name::new("WeaponProp"), Mesh3d(prop_meshes[loadout.active].clone()), MeshMaterial3d(mat), Transform::default(), Visibility::default(), WeaponProp { meshes: prop_meshes }));
    for e in &q {
        commands.entity(e).insert(Weapons {
            loadout: loadout.clone(),
            mags: mags.clone(),
            pending: None,
            switch_total: 0.0,
            switch_left: 0.0,
            switch_elapsed: 0.0,
            switch_from: 0,
            cooldown: 0.0,
            reload_left: 0.0,
            recoil: RecoilState::default(),
            breath: Breath::default(),
            phase: 0.0,
        });
    }
}

fn attach_body(mut commands: Commands, q: Query<Entity, (With<Health>, Without<CombatBody>)>, mut tel: ResMut<Telemetry>) {
    // CPU cost of this plugin's systems during the PREVIOUS frame, microseconds (perf budget).
    tset(&mut tel, "combat_us", COMBAT_NS.swap(0, Ordering::Relaxed) as f64 / 1000.0);
    for e in &q {
        commands.entity(e).insert(CombatBody::default());
    }
}

#[allow(clippy::type_complexity)]
fn weapons(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    mut q: Query<(&Actor, &mut Weapons, &mut LoadoutView, &mut AimState, &Kinematics, &Stress, &CombatBody), With<Player>>,
    mut events: EventWriter<SimEvent>,
    mut tel: ResMut<Telemetry>,
    mut queued: Local<Option<usize>>,
) {
    let _span = Span::start();
    let dt = time.delta_secs();
    let Ok((actor, mut w, mut lo, mut aim, k, st, body)) = q.single_mut() else { return };
    let n = w.loadout.slots.len();
    if n == 0 {
        return;
    }
    // --- switching: holster(from) + stow(from, long guns) + draw(to); both directions count.
    let active = w.loadout.active;
    let mut req = intent
        .weapon_slot
        .map(|s| s as usize)
        .or_else(|| (intent.weapon_cycle != 0).then(|| (active as i32 + intent.weapon_cycle as i32).rem_euclid(n as i32) as usize));
    // BUG-001: a request made during a switch is queued (latest wins) and starts when it ends.
    if w.pending.is_some() {
        if let Some(r) = req.filter(|&r| r < n) {
            *queued = Some(r);
        }
        req = None;
    } else if req.is_none() {
        req = queued.take();
    } else {
        *queued = None;
    }
    if let Some(next) = req {
        if next < n && next != active && w.pending.is_none() {
            let secs = cc::switch_time(&w.loadout.slots[active], &w.loadout.slots[next]);
            events.write(SimEvent(GameEvent::WeaponSwitched { who: actor.id, from: active as u8, to: next as u8, seconds: secs }));
            tset(&mut tel, "switch_time_last", secs as f64);
            tset(&mut tel, "switch_from_slot", active as f64 + 1.0);
            tset(&mut tel, "switch_to_slot", next as f64 + 1.0);
            tadd(&mut tel, "switches", 1.0);
            // One key per ordered pair (allocates only when a switch starts).
            tel.set(&format!("switch_s{}_s{}", active + 1, next + 1), secs as f64);
            w.switch_from = active;
            w.pending = Some(next);
            w.switch_total = secs;
            w.switch_left = secs;
            w.switch_elapsed = 0.0;
            w.reload_left = 0.0;
        }
    }
    if let Some(next) = w.pending {
        w.switch_left -= dt;
        w.switch_elapsed += dt;
        // The new weapon is in hand once only its draw time remains.
        if w.switch_left <= w.loadout.slots[next].draw_s() && w.loadout.active != next {
            w.loadout.active = next;
        }
        if w.switch_left <= 0.0 {
            w.pending = None;
            w.switch_left = 0.0;
            let el = w.switch_elapsed;
            tset(&mut tel, "switch_measured_last", el as f64);
            tel.set(&format!("switchm_s{}_s{}", w.switch_from + 1, next + 1), el as f64);
        }
    }
    let a = w.loadout.active;
    let def = w.loadout.slots[a].clone();
    // --- reload (manual or empty+trigger) from reserve.
    let want_reload = intent.reload_pressed || (intent.fire_pressed && w.mags[a] == 0);
    if want_reload && w.reload_left <= 0.0 && w.pending.is_none() && w.mags[a] < def.mag && w.loadout.reserve[a] > 0 && def.throwable.is_none() {
        w.reload_left = def.reload_s();
    }
    if w.reload_left > 0.0 {
        w.reload_left -= dt;
        if w.reload_left <= 0.0 {
            let need = def.mag - w.mags[a];
            let take = need.min(w.loadout.reserve[a]);
            w.mags[a] += take;
            w.loadout.reserve[a] -= take;
        }
    }
    w.cooldown = (w.cooldown - dt).max(0.0);
    // Throwables: the next one comes to hand when the throw cycle ends.
    if def.throwable.is_some() && w.mags[a] == 0 && w.cooldown <= 0.0 && w.loadout.reserve[a] > 0 {
        w.mags[a] = 1;
        w.loadout.reserve[a] -= 1;
    }
    // --- ADS: linear over the weapon's derived ads time.
    let busy = w.pending.is_some() || w.reload_left > 0.0;
    let target = if intent.aim_held && !busy { 1.0 } else { 0.0 };
    let step = dt / def.ads_s().max(0.05);
    aim.ads = if aim.ads < target { (aim.ads + step).min(target) } else { (aim.ads - step).max(target) };
    // --- breath hold: sprint key while aiming.
    let want_hold = intent.sprint_held && aim.ads > 0.5;
    w.breath.step(want_hold, st.fatigue, dt);
    // --- recoil recovery (returns 80% of the kick to the view).
    let (dp, dyaw) = w.recoil.recover(def.recoil.recovery_per_s, dt);
    aim.pitch -= dp.to_radians();
    aim.yaw += dyaw.to_radians();
    // --- reticle stability from body + mind + gear.
    let speed = Vec2::new(k.velocity.x, k.velocity.z).length();
    let landing_tension = if k.grounded { (k.landing_speed / 8.0).clamp(0.0, 1.0) * (1.0 - k.since_landed / 0.5).clamp(0.0, 1.0) } else { 0.0 };
    let mods = w.loadout.modifiers();
    let input = StabilityInput {
        stance: stance_k(k.stance),
        speed,
        airborne: !k.grounded,
        landing_tension,
        balance: k.balance,
        foot_contact: k.foot_contact,
        fatigue: st.fatigue,
        pain: st.pain,
        suppression: st.suppression,
        adrenaline: st.adrenaline,
        arm_injury: body.injuries.arm,
        hand_injury: body.injuries.hand,
        breath: w.breath.stamina,
        holding_breath: w.breath.holding,
        ads: aim.ads,
        bloom_deg: w.recoil.bloom_deg,
        mind: body.mind.state,
        load_sway: mods.sway,
        ..StabilityInput::default()
    }
    .with_weapon(&def);
    let s = cc::stability(&input);
    let not_ready = if busy { 1.5 } else { 1.0 };
    aim.spread_deg = s.spread_deg * not_ready;
    w.phase = (w.phase + std::f32::consts::TAU * s.sway_freq_hz * dt) % (std::f32::consts::TAU * 100.0);
    let (sx, sy) = cc::stability::sway_offset(w.phase, s.sway_amp_deg);
    aim.sway_deg = Vec2::new(sx, sy);
    // --- LoadoutView for MOTION/HUD.
    lo.total_mass = w.loadout.total_mass();
    lo.bulk = w.loadout.bulk();
    lo.active_slot = a as u8;
    lo.switching = w.switch_left;
    lo.ammo_in_mag = w.mags[a];
    lo.ammo_reserve = w.loadout.reserve[a];
    if lo.weapon_name != def.name {
        lo.weapon_name = def.name.to_string();
        (lo.mag_size, lo.cartridge) = (def.mag, cartridge_of(&def));
    }
    lo.speed_mult = mods.speed;
    lo.accel_mult = mods.accel;
    lo.jump_mult = mods.jump;
    lo.stride_mult = mods.stride;
    lo.sway_mult = mods.sway;
    lo.limp = body.injuries.limp_speed();
    (lo.switch_phase, lo.switch_progress) = match w.pending {
        Some(next) => {
            let draw = w.loadout.slots[next].draw_s();
            if w.switch_left > draw {
                let hol = (w.switch_total - draw).max(1e-3);
                (1, (1.0 - (w.switch_left - draw) / hol).clamp(0.0, 1.0))
            } else {
                (2, (1.0 - w.switch_left / draw.max(1e-3)).clamp(0.0, 1.0))
            }
        }
        None => (0, 0.0),
    };
    tset(&mut tel, "spread", s.spread_deg as f64);
    tset(&mut tel, "sway_amp", s.sway_amp_deg as f64);
    tset(&mut tel, "sway_freq", s.sway_freq_hz as f64);
    tset(&mut tel, "ads", aim.ads as f64);
    tset(&mut tel, "breath", w.breath.stamina as f64);
    tset(&mut tel, "breath_holding", if w.breath.holding { 1.0 } else { 0.0 });
    tset(&mut tel, "landing_tension", landing_tension as f64);
    tset(&mut tel, "active_slot", a as f64 + 1.0);
    tset(&mut tel, "move_speed_mult", (mods.speed * body.injuries.limp_speed()) as f64);
    tset(&mut tel, "loadout_mass_kg", lo.total_mass as f64);
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn fire(
    intent: Res<PlayerIntent>,
    solids: Res<WorldSolids>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    cam_override: Res<CameraOverride>,
    mut q: Query<(&Actor, &Transform, &mut Weapons, &mut AimState, &Health, &Kinematics, &CombatBody), With<Player>>,
    mut rng: ResMut<CombatRng>,
    mut events: EventWriter<SimEvent>,
    mut drive: ResMut<PlayerFxDrive>,
    mut throws: ResMut<Throws>,
    mut darts: ResMut<super::ballistics::darts::Darts>,
    mut cues: EventWriter<SoundCue>,
    mut tel: ResMut<Telemetry>,
    others: Query<(&HitboxSet, &Health, Option<&Puppet>, Option<&super::gear::ground::WeaponBox>, Option<&WeaponGrip>), Without<Player>>,
    time: Res<Time>,
    mut careful: Local<cc::disarm::Careful>,
) {
    let _span = Span::start();
    let Ok((actor, tf, mut w, mut aim, hp, k, body)) = q.single_mut() else { return };
    // Reticle target: camera ray along the aim direction.
    let (sy, cy) = aim.yaw.sin_cos();
    let (sp, cp) = aim.pitch.sin_cos();
    let aim_dir = Vec3::new(-sy * cp, sp, -cy * cp);
    // Scripted cameras (harness `cam`) must not steer the aim: use the over-shoulder pivot then.
    let pivot = tf.translation + Vec3::Y * 1.65 + Vec3::new(cy, 0.0, -sy) * 0.35 * aim.shoulder;
    let cam_pos = if cam_override.0.is_some() { pivot } else { cam.single().map(|g| g.translation()).unwrap_or(pivot) };
    let ray = Ray::new(cam_pos, aim_dir);
    let mut t_hit = solids.raycast(&ray, 400.0).map(|(_, h)| h.t_enter).unwrap_or(400.0);
    // Gate 3: the reticle ray must also stop on BODIES. With solids only, a reticle on an enemy
    // put the target point on the wall/ground behind him, and the round fired from the shoulder
    // converged there and passed beside him (third-person parallax): 0 hits on 13-35 pistol shots
    // on M3/M6/M9 in jury V2+V3, most rounds landing in dirt.
    let guns = !w6_off("E3");
    // What is under it first: a gun, or the hand on it?
    let mut on_gun = false;
    // The gun the reticle passes closest to: (how far it misses, how far away, its middle).
    let mut by_gun: Option<(f32, f32, Vec3)> = None;
    for (hb, ohp, puppet, gun, grip) in &others {
        // The man held as a shield is not what the reticle is on.
        if !ohp.alive || puppet.is_some_and(|p| p.by == PuppetBy::Hostage) {
            continue;
        }
        // E3: aiming at a gun means the gun, not the scenery behind it (same parallax as for bodies).
        if let Some(g) = gun.filter(|g| guns && g.on && grip.is_some_and(|x| x.held)) {
            let along = (g.shape.centre - ray.origin).dot(ray.dir);
            let miss = ray.at(along).distance(g.shape.centre);
            if along > 0.5 && by_gun.is_none_or(|b| miss < b.0) {
                by_gun = Some((miss, along, g.shape.centre));
            }
        }
        if let Some(t) = gun.filter(|g| guns && g.on).and_then(|g| g.shape.hit(ray.origin, ray.dir, t_hit)) {
            if t > 0.5 {
                (t_hit, on_gun) = (t, true);
            }
        }
        for (part, cap) in &hb.parts {
            if let Some(h) = cap.ray(&ray, t_hit) {
                if h.t_enter > 0.5 && h.t_enter < t_hit {
                    t_hit = h.t_enter;
                    on_gun = grip.is_some_and(|g| guns && g.held && (matches!(part, BodyPart::HandR | BodyPart::FingersR) || g.two_handed && matches!(part, BodyPart::HandL | BodyPart::FingersL)));
                }
            }
        }
    }
    aim.target_point = ray.at(t_hit);
    // E3: who takes his time over a gun hits it (`disarm::Careful`); the reticle closes when he may.
    let steady = careful.step(on_gun, aim.ads, k.velocity.with_y(0.0).length(), time.delta_secs()) && guns;
    if let Some((_, _, middle)) = by_gun.filter(|b| steady && !on_gun && b.0 < cc::disarm::CAREFUL_NEAR_M && b.1 < t_hit + 0.25) {
        aim.target_point = middle;
    }
    if steady {
        aim.spread_deg = aim.spread_deg.min(cc::disarm::CAREFUL_DEG);
        aim.sway_deg *= cc::disarm::CAREFUL_SWAY;
    }
    if guns {
        tset(&mut tel, "arms6_careful01", steady as u8 as f64);
    }
    if !hp.alive || w.pending.is_some() || w.reload_left > 0.0 || w.cooldown > 0.0 {
        return;
    }
    let a = w.loadout.active;
    let def = w.loadout.slots[a].clone();
    let trigger = if def.mode == cc::FireMode::Auto { intent.fire_held } else { intent.fire_pressed };
    if !trigger || w.mags[a] == 0 {
        return;
    }
    if guns {
        // Was it a careful one? Only this can tell a rule from luck in a capture.
        tset(&mut tel, "arms6_shot_careful01", steady as u8 as f64);
    }
    careful.fired();
    w.mags[a] -= 1;
    w.cooldown = def.cycle_s();
    let right = Vec3::new(cy, 0.0, -sy);
    let muzzle = tf.translation + Vec3::Y * 1.42 + right * 0.22 * aim.shoulder + Vec3::new(-sy, 0.0, -cy) * 0.55;
    let to_target = (aim.target_point - muzzle).normalize_or_zero();
    if let Some(kind) = def.throwable {
        // Lob toward the reticle; distance-limited arc.
        let flat = Vec3::new(to_target.x, 0.0, to_target.z).normalize_or_zero();
        let dist = (aim.target_point - muzzle).length().clamp(4.0, 28.0);
        let v = (dist * 9.81 / (2.0f32 * 0.6).sin()).sqrt().min(18.0);
        throws.0.push(Thrown { kind, owner: actor.id, pos: muzzle, vel: flat * v * 0.6f32.cos() + Vec3::Y * v * 0.6f32.sin(), fuse: match kind { Throwable::Frag => 2.2, Throwable::Flash => 1.4, Throwable::Smoke => 1.2 } });
        w.cooldown = 1.0;
        events.write(SimEvent(GameEvent::Noise { pos: muzzle, loudness: 0.1, kind: NoiseKind::Voice, source: actor.id }));
        tadd(&mut tel, "throws", 1.0);
        return;
    }
    if def.is_dart() {
        darts.0.push(co_ballistics::dart::Dart::new(actor.id, muzzle, to_target));
        events.write(SimEvent(GameEvent::Noise { pos: muzzle, loudness: def.loudness(), kind: NoiseKind::Impact, source: actor.id }));
        cues.write(SoundCue { cue: co_core::CueId::SoftShot, pos: muzzle, normal: None, vel: Vec3::ZERO, loud: def.loudness(), dur_s: 0.0, surface: co_core::Surface::Stone, source: actor.id, hold: None });
        tadd(&mut tel, "arms6_darts_fired", 1.0);
        return;
    }
    let Some(caliber) = def.caliber else { return };
    // Cone sample (spread) + current sway offset.
    let r = rng.0.f32().sqrt() * aim.spread_deg.to_radians();
    let th = rng.0.f32() * std::f32::consts::TAU;
    let up = right.cross(to_target).normalize_or_zero();
    let dir = (to_target + right * (r * th.cos() + aim.sway_deg.x.to_radians()) + up * (r * th.sin() + aim.sway_deg.y.to_radians())).normalize();
    events.write(SimEvent(GameEvent::ShotFired { shooter: actor.id, origin: muzzle, dir, caliber, suppressed: def.suppressed }));
    events.write(SimEvent(GameEvent::Noise { pos: muzzle, loudness: def.loudness(), kind: if def.suppressed { NoiseKind::SuppressedShot } else { NoiseKind::Gunshot }, source: actor.id }));
    let (dv, dh) = w.recoil.kick(&def.recoil, aim.ads, body.injuries.arm, stance_k(k.stance));
    aim.pitch += dv.to_radians();
    aim.yaw -= dh.to_radians();
    drive.0.recoil(dv);
    tadd(&mut tel, "player_shots", 1.0);
    tset(&mut tel, "recoil_kick_last", dv as f64);
}

/// Hand grenade as a charge for the one blast path: a little more than the 40 mm round, same 7 m as before.
const FRAG_TNT_KG: f32 = 0.06;
const FRAG_RADIUS_M: f32 = 7.0;

/// Thrown objects: simple arc, stop on the ground, effect on fuse.
fn throws(
    time: Res<Time>,
    solids: Res<WorldSolids>,
    mut list: ResMut<Throws>,
    actors: Query<(&Actor, &GlobalTransform, &Health)>,
    mut events: EventWriter<SimEvent>,
    mut booms: EventWriter<Explosion>,
    mut tel: ResMut<Telemetry>,
) {
    if list.0.is_empty() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    for t in list.0.iter_mut() {
        t.vel += co_core::GRAVITY * dt;
        let next = t.pos + t.vel * dt;
        let seg = next - t.pos;
        let len = seg.length();
        if len > 1e-5 {
            let ray = Ray::new(t.pos, seg / len);
            if let Some((_, h)) = solids.raycast(&ray, len) {
                t.pos = ray.at((h.t_enter - 0.05).max(0.0));
                t.vel = Vec3::ZERO;
            } else {
                t.pos = next;
            }
        }
        let g = solids.ground_height(t.pos.x, t.pos.z, t.pos.y + 0.3);
        if t.pos.y <= g + 0.05 {
            t.pos.y = g + 0.05;
            t.vel = Vec3::ZERO;
        }
        t.fuse -= dt;
    }
    let mut i = 0;
    while i < list.0.len() {
        if list.0[i].fuse > 0.0 {
            i += 1;
            continue;
        }
        let t = list.0.swap_remove(i);
        match t.kind {
            Throwable::Frag => {
                events.write(SimEvent(GameEvent::Noise { pos: t.pos, loudness: 1.5, kind: NoiseKind::Explosion, source: t.owner }));
                events.write(SimEvent(GameEvent::Flash { pos: t.pos, intensity: 0.6 }));
                tadd(&mut tel, "frag_detonations", 1.0);
                if !w6_off("B3") {
                    // One blast path (ARCH-7): the damage and the push are `launcher.rs::blasts`.
                    booms.write(Explosion { pos: t.pos, radius: FRAG_RADIUS_M, energy_j: FRAG_TNT_KG * co_ballistics::blast::TNT_J_PER_KG, source: ExplosionSource::Grenade, by: t.owner });
                    continue;
                }
                for (a, gt, hp) in &actors {
                    if !hp.alive {
                        continue;
                    }
                    let chest = gt.translation() + Vec3::Y * 1.2;
                    let d = chest.distance(t.pos);
                    if d > 15.0 {
                        continue;
                    }
                    let dir = (chest - t.pos).normalize_or_zero();
                    let ray = Ray::new(t.pos + Vec3::Y * 0.1, dir);
                    if solids.raycast(&ray, d).is_some() {
                        continue; // cover blocks the blast
                    }
                    if d < 7.0 {
                        let dmg = 120.0 * (1.0 - d / 7.0).powi(2);
                        events.write(SimEvent(GameEvent::BodyHit { victim: a.id, shooter: t.owner, part: BodyPart::Abdomen, pos: chest, dir, damage: dmg, energy_j: dmg * 10.0, projectile: None }));
                    } else {
                        events.write(SimEvent(GameEvent::NearMiss { victim: a.id, shooter: t.owner, distance: d - 7.0, pos: t.pos }));
                    }
                }
            }
            Throwable::Flash => {
                events.write(SimEvent(GameEvent::Noise { pos: t.pos, loudness: 1.2, kind: NoiseKind::Explosion, source: t.owner }));
                events.write(SimEvent(GameEvent::Flash { pos: t.pos, intensity: 1.0 }));
                tadd(&mut tel, "flash_detonations", 1.0);
            }
            Throwable::Smoke => {
                events.write(SimEvent(GameEvent::Noise { pos: t.pos, loudness: 0.3, kind: NoiseKind::Impact, source: t.owner }));
                events.write(SimEvent(GameEvent::SmokeDeployed { pos: t.pos, radius: 3.0, seconds: 8.0 }));
                tadd(&mut tel, "smoke_deployed", 1.0);
            }
        }
    }
}

/// `CO_COMBAT_SELFTEST=1`: scripted incoming fire + hits on the player so regen,
/// the decaying cap, injuries, state of mind and camera FX can be screenshotted.
/// 1-5 s near misses every 0.25 s; hits at 2/3/4 s (leg, arm, chest) -> regen ~9-14 s
/// (cycle 1); 16 s abdomen (cycle 2 ~21-24 s); 26 s hand (cycle 3 ~31-34 s).
fn self_test(time: Res<Time>, mut st: ResMut<SelfTest>, player: Query<(&Actor, &GlobalTransform), With<Player>>, mut events: EventWriter<SimEvent>, mut tel: ResMut<Telemetry>) {
    let _span = Span::start();
    if !st.on {
        return;
    }
    let Ok((actor, gt)) = player.single() else { return };
    let dt = time.delta_secs();
    st.t += dt;
    let t = st.t;
    let me = actor.id;
    let pos = gt.translation() + Vec3::Y * 1.5;
    if (1.0..5.0).contains(&t) {
        st.near_acc += dt;
        while st.near_acc >= 0.25 {
            st.near_acc -= 0.25;
            events.write(SimEvent(GameEvent::NearMiss { victim: me, shooter: EntityId(0), distance: 0.6, pos }));
        }
    }
    const HITS: [(f32, BodyPart, f32); 5] = [
        (2.0, BodyPart::UpperLegFrontL, 15.0),
        (3.0, BodyPart::UpperArmR, 15.0),
        (4.0, BodyPart::Chest, 20.0),
        (16.0, BodyPart::Abdomen, 30.0),
        (26.0, BodyPart::HandR, 30.0),
    ];
    while st.next < HITS.len() && t >= HITS[st.next].0 {
        let (_, part, dmg) = HITS[st.next];
        events.write(SimEvent(GameEvent::BodyHit { victim: me, shooter: EntityId(0), part, pos, dir: Vec3::NEG_Z, damage: dmg, energy_j: dmg * 10.0, projectile: None }));
        st.next += 1;
    }
    tset(&mut tel, "selftest_t", t as f64);
}

#[allow(clippy::type_complexity)]
fn apply_damage(
    mut bus: SimBus,
    mut q: Query<(&Actor, &GlobalTransform, &mut Health, &mut Stress, &mut CombatBody, Has<Player>)>,
    mut drive: ResMut<PlayerFxDrive>,
    mut fx: ResMut<CameraFx>,
    mut budget: ResMut<FlashBudget>,
    real: Res<Time<Real>>,
    mut tel: ResMut<Telemetry>,
) {
    let _span = Span::start();
    for e in bus.read_new() {
        match e {
            GameEvent::BodyHit { victim, shooter, part, damage, .. } => {
                for (a, _, mut hp, mut st, mut body, is_player) in &mut q {
                    if a.id != victim || !hp.alive {
                        continue;
                    }
                    body.injuries.hit(part, damage);
                    let mut sm = StressModel { suppression: st.suppression, pain: st.pain, adrenaline: st.adrenaline, fatigue: st.fatigue };
                    sm.hit(damage);
                    (st.suppression, st.pain, st.adrenaline, st.fatigue) = (sm.suppression, sm.pain, sm.adrenaline, sm.fatigue);
                    let mut v = Vitals { hp: hp.hp, max: hp.max, regen_cap: hp.regen_cap, regen_cycles: hp.regen_cycles, since_damage: hp.since_damage, alive: hp.alive, healed_this_run: body.healed_run };
                    let ev = v.damage(damage);
                    (hp.hp, hp.since_damage, hp.alive) = (v.hp, v.since_damage, v.alive);
                    body.healed_run = v.healed_this_run;
                    if is_player {
                        drive.0.hit(damage);
                        tadd(&mut tel, "player_hits_taken", 1.0);
                    }
                    // BUG-003: BALLISTICS owns `body_hits` (bullets only); this counts every applied hit
                    // (bullets, blasts, self-test) and splits parts by victim.
                    tadd(&mut tel, "body_hits_applied", 1.0);
                    if is_player {
                        tel.add(&format!("hit_taken_{part:?}"), 1.0);
                    } else {
                        tel.add(&format!("hit_{part:?}"), 1.0);
                    }
                    if ev == VitalEvent::Died {
                        tadd(&mut tel, "kills", 1.0);
                        bus.emit(GameEvent::Killed { victim, killer: shooter, part });
                    }
                }
            }
            GameEvent::NearMiss { victim, distance, .. } => {
                for (a, _, _, mut st, _, is_player) in &mut q {
                    if a.id != victim {
                        continue;
                    }
                    let mut sm = StressModel { suppression: st.suppression, pain: st.pain, adrenaline: st.adrenaline, fatigue: st.fatigue };
                    sm.near_miss(distance);
                    (st.suppression, st.adrenaline) = (sm.suppression, sm.adrenaline);
                    if is_player {
                        drive.0.near_miss(distance);
                        tadd(&mut tel, "player_near_misses", 1.0);
                    }
                }
            }
            GameEvent::Flash { pos, intensity } if intensity >= 0.5 => {
                // Flash blindness: strong flashes within 30 m, falling off with distance.
                for (_, gt, _, _, _, is_player) in &q {
                    if is_player {
                        let d = gt.translation().distance(pos);
                        let f = intensity * (1.0 - d / 30.0).clamp(0.0, 1.0).powf(1.5);
                        // Already white = no new flash; else the page-wide limiter decides.
                        if f > 0.05 && f > fx.flash {
                            let allowed = budget.ask(co_combat::flash::FlashKind::Blast, 1.0, real.elapsed_secs());
                            tset(&mut tel, "w6_flash_refused", budget.refused as f64);
                            fx.flash = fx.flash.max(f.min(1.0) * allowed);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

#[allow(clippy::type_complexity)]
fn regen_and_stress(
    time: Res<Time>,
    cfg: Res<RegenCfg>,
    mut q: Query<(&mut Health, &mut Stress, Option<&Kinematics>, Option<&LoadoutView>, &mut CombatBody, Has<Player>)>,
    mut drive: ResMut<PlayerFxDrive>,
    mut fx: ResMut<CameraFx>,
    mut tel: ResMut<Telemetry>,
) {
    let _span = Span::start();
    let dt = time.delta_secs();
    for (mut hp, mut st, k, lo, mut body, is_player) in &mut q {
        let mut v = Vitals { hp: hp.hp, max: hp.max, regen_cap: hp.regen_cap, regen_cycles: hp.regen_cycles, since_damage: hp.since_damage, alive: hp.alive, healed_this_run: body.healed_run };
        let regenerating = v.regenerating(&cfg.0);
        let ev = v.step(&cfg.0, dt);
        (hp.hp, hp.regen_cap, hp.regen_cycles, hp.since_damage) = (v.hp, v.regen_cap, v.regen_cycles, v.since_damage);
        body.healed_run = v.healed_this_run;
        if regenerating {
            body.injuries.heal(cfg.0.injury_heal_per_s, dt);
        }
        let sprinting = k.is_some_and(|k| k.gait == Gait::Sprint);
        let load = lo.map(|l| ((l.total_mass - co_combat::loadout::FREE_KG) / co_combat::loadout::LOAD_SPAN_KG).clamp(0.0, 1.0)).unwrap_or(0.0);
        let mut sm = StressModel { suppression: st.suppression, pain: st.pain, adrenaline: st.adrenaline, fatigue: st.fatigue };
        sm.step(sprinting, load, dt);
        (st.suppression, st.pain, st.adrenaline, st.fatigue) = (sm.suppression, sm.pain, sm.adrenaline, sm.fatigue);
        let mind = body.mind.step(sm.drive(), dt);
        if is_player {
            if ev == VitalEvent::CycleComplete {
                tset(&mut tel, "regen_cycles", v.regen_cycles as f64);
            }
            tset(&mut tel, "hp", v.hp as f64);
            tset(&mut tel, "regen_cap", v.regen_cap as f64);
            tset(&mut tel, "regenerating", if regenerating { 1.0 } else { 0.0 });
            tset(&mut tel, "state_of_mind", mind.index() as f64);
            tset(&mut tel, "mind_arousal", body.mind.arousal as f64);
            tset(&mut tel, "injury_leg", body.injuries.leg as f64);
            tset(&mut tel, "injury_arm", body.injuries.arm as f64);
            tset(&mut tel, "injury_hand", body.injuries.hand as f64);
            tset(&mut tel, "limp_speed", body.injuries.limp_speed() as f64);
        }
    }
    let out = drive.0.step(0.0, dt);
    fx.trauma = out.trauma;
    fx.suppression = out.suppression;
    fx.fov_kick = out.fov_kick;
    fx.desaturation = out.desaturation;
    fx.flash = (fx.flash - 0.5 * dt).max(0.0);
    tset(&mut tel, "fx_dose", drive.0.dose as f64);
    tset(&mut tel, "fx_desaturation", out.desaturation as f64);
    tset(&mut tel, "fx_fov_kick", out.fov_kick as f64);
}

/// Place the weapon prop: in the right hand along the aim while ready; during a
/// switch it travels hands -> carry spot (holster/stow) then carry spot -> hands
/// (draw) on the same timeline as `switch_time`, so bigger guns visibly take longer.
#[allow(clippy::type_complexity)]
fn weapon_prop(
    gear: Option<Res<GearActive>>,
    player: Query<(&Transform, &AimState, &Weapons, Option<&PoseC>), With<Player>>,
    mut prop: Query<(&mut Transform, &mut Mesh3d, &mut Visibility, &WeaponProp), Without<Player>>,
) {
    let _span = Span::start();
    let (Ok((tf, aim, w, pose)), Ok((mut ptf, mut mesh, mut vis, wp))) = (player.single(), prop.single_mut()) else { return };
    // GEAR draws real weapon models: hide the placeholder bar.
    if gear.is_some() {
        *vis = Visibility::Hidden;
        return;
    }
    let right = tf.rotation * Vec3::X;
    let back = tf.rotation * Vec3::Z;
    let wrist = pose
        .map(|p| (p.pose.joints[co_body::Joint::WristR as usize], p.ragdoll))
        .filter(|(j, _)| j.length_squared() > 1e-6)
        .map(|(j, rag)| if rag { j } else { tf.transform_point(j) })
        .unwrap_or(tf.translation + Vec3::Y * 1.3 + right * 0.22 * aim.shoulder);
    let aim_rot = Quat::from_euler(EulerRot::YXZ, aim.yaw, aim.pitch, 0.0);
    let hands = |len: f32| (wrist + aim_rot * Vec3::NEG_Z * (len * 0.3), aim_rot);
    let carry = |d: &cc::WeaponDef| {
        if d.throwable.is_some() {
            (tf.translation + Vec3::Y * 0.95 - back * 0.16 - right * 0.1, tf.rotation)
        } else if d.is_long_gun() {
            (tf.translation + Vec3::Y * 1.25 + back * 0.2, tf.rotation * Quat::from_rotation_z(0.7) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
        } else {
            (tf.translation + Vec3::Y * 0.92 + right * 0.24, tf.rotation * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
        }
    };
    let (slot, u) = match w.pending {
        Some(next) => {
            let draw = w.loadout.slots[next].draw_s();
            if w.switch_left > draw {
                let hol = (w.switch_total - draw).max(1e-3);
                (w.switch_from, (1.0 - (w.switch_left - draw) / hol).clamp(0.0, 1.0))
            } else {
                (next, (w.switch_left / draw.max(1e-3)).clamp(0.0, 1.0))
            }
        }
        None => (w.loadout.active, 0.0),
    };
    let d = &w.loadout.slots[slot];
    let (hp, hr) = hands(d.length_m);
    let (cp, cr) = carry(d);
    let e = u * u * (3.0 - 2.0 * u);
    ptf.translation = hp.lerp(cp, e);
    ptf.rotation = hr.slerp(cr, e);
    if mesh.0 != wp.meshes[slot] {
        mesh.0 = wp.meshes[slot].clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systems_have_no_conflicts() {
        let mut w = World::new();
        macro_rules! ok { ($($s:expr),*) => { $( IntoSystem::into_system($s).initialize(&mut w); )* } }
        ok!(equip_player, weapons, fire, throws, apply_damage);
    }

    /// C6: every gun knows its drawn round; what is thrown has none.
    #[test]
    fn every_gun_has_its_cartridge() {
        for def in cc::weapons::catalogue().into_iter().chain([cc::by_id("dart").unwrap()]) {
            assert_eq!(cartridge_of(&def).is_empty(), def.throwable.is_some(), "{}", def.id);
        }
    }

    /// The real `fire`: a standing agent with a pistol, sights on the hand of a guard `d` m away for `wait` seconds, one press.
    /// Returns how many of `n` rounds go to the gun or the hand.
    fn takes_the_gun(d: f32, wait: f32, n: u64, walks: bool) -> usize {
        use super::super::gear::ground::WeaponBox;
        use co_core::Capsule;
        let mut hits = 0;
        for seed in 0..n {
            let mut w = World::new();
            w.init_resource::<Time>();
            w.init_resource::<PlayerIntent>();
            w.init_resource::<WorldSolids>();
            w.init_resource::<CameraOverride>();
            w.insert_resource(CombatRng(Rng::new(seed)));
            w.init_resource::<PlayerFxDrive>();
            w.init_resource::<Throws>();
            w.init_resource::<super::super::ballistics::darts::Darts>();
            w.init_resource::<Telemetry>();
            w.init_resource::<Events<SimEvent>>();
            w.init_resource::<Events<SoundCue>>();
            let (hand, eye) = (Vec3::new(0.3, 1.15, -d), Vec3::new(0.35, 1.65, 1.8));
            let look = (hand - eye).normalize();
            let aim = AimState { yaw: (-look.x).atan2(-look.z), pitch: look.y.asin(), ads: 1.0, ..default() };
            let loadout = Loadout::new(vec![cc::by_id("p9").unwrap()]);
            let guns = Weapons { loadout, mags: vec![8], pending: None, switch_total: 0.0, switch_left: 0.0, switch_elapsed: 0.0, switch_from: 0, cooldown: 0.0, reload_left: 0.0, recoil: default(), breath: default(), phase: 0.0 };
            let me = w.spawn((Player, Actor { id: EntityId(1), team: 0 }, Transform::default(), guns, aim, Health::default(), Kinematics { grounded: true, ..default() }, CombatBody::default())).id();
            w.spawn((MainCamera, GlobalTransform::from_translation(eye)));
            let cap = Capsule::new(hand - Vec3::Y * 0.02, hand + Vec3::Y * 0.02, 0.04);
            let parts = vec![(BodyPart::HandR, cap), (BodyPart::Chest, Capsule::new(Vec3::new(0.0, 1.2, -d - 0.25), Vec3::new(0.0, 1.45, -d - 0.25), 0.16))];
            let gun = co_body::gear::GunBox { centre: hand - Vec3::Z * -0.09, rot: Quat::IDENTITY, half: Vec3::new(0.045, 0.09, 0.13) };
            let (mut gun, mut cap) = (gun, cap);
            let man = w.spawn((Bot, HitboxSet { parts, ..default() }, Health::default(), WeaponBox { on: true, shape: gun }, WeaponGrip { held: true, ..default() })).id();
            let mut frame = Schedule::default();
            frame.add_systems(fire);
            let frames = (wait * 60.0) as u32;
            for k in 0..=frames {
                w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
                // What `weapons` writes every frame: the aimed pistol of a standing man.
                let mut a = w.get_mut::<AimState>(me).unwrap();
                (a.spread_deg, a.sway_deg) = (1.2, Vec2::new(0.12, -0.08));
                if walks && k + 3 > frames {
                    // He sets off, 1.5 m/s, and the player's hand has not followed yet.
                    let by = Vec3::X * 0.025;
                    gun.centre += by;
                    (cap.a, cap.b) = (cap.a + by, cap.b + by);
                    w.get_mut::<WeaponBox>(man).unwrap().shape = gun;
                    for p in &mut w.get_mut::<HitboxSet>(man).unwrap().parts {
                        (p.1.a, p.1.b) = (p.1.a + by, p.1.b + by);
                    }
                }
                w.resource_mut::<PlayerIntent>().fire_pressed = k == frames;
                frame.run(&mut w);
            }
            let shot = w.resource_mut::<Events<SimEvent>>().drain().find_map(|e| if let GameEvent::ShotFired { origin, dir, .. } = e.0 { Some((origin, dir)) } else { None });
            let (from, dir) = shot.expect("one press, one round");
            hits += (gun.hit(from, dir, 40.0).is_some() || cap.ray(&Ray::new(from, dir), 40.0).is_some()) as usize;
        }
        hits
    }

    /// ARMS could not take one pistol in seven tries: the aimed cone is wider than a hand. Who takes a third of a second gets it.
    #[test]
    fn a_careful_pistol_shot_takes_the_gun() {
        if w6_off("E3") {
            println!("SKIPPED: row E3 is off, run with CO_W6_ON=E3");
            return;
        }
        for d in [3.0f32, 5.0, 8.0] {
            let (snap, careful) = (takes_the_gun(d, 0.1, 100, false), takes_the_gun(d, 0.6, 100, false));
            println!("DISARM {d} m: snap shot {snap} %, careful shot {careful} %");
            assert!(careful >= 98 && snap < careful, "{d} m: {snap} {careful}");
            let walking = takes_the_gun(d, 0.6, 100, true);
            println!("DISARM {d} m: he sets off as the shot breaks, careful {walking} %");
            assert!(walking >= 95, "{d} m: {walking}");
        }
        assert!(takes_the_gun(8.0, 0.1, 100, false) < 60, "a snap shot is still luck");
    }
}
