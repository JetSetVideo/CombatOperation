//! COMBAT lane (client side). Weapons, loadout, switching, reticle spread/sway,
//! firing (emits `ShotFired`), damage application, health regeneration and
//! stress. Wave 1 swaps the tables and formulas for `co_combat`.
use crate::state::*;
use bevy::prelude::*;
use co_core::{Caliber, EntityId, GameEvent, Ray, Rng};

pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(CombatRng(Rng::new(42)))
            .add_systems(PostStartup, equip_player)
            .add_systems(Update, (weapons, fire).chain().in_set(CoSet::Combat))
            .add_systems(Update, (apply_damage, regen_and_stress).chain().in_set(CoSet::Damage));
    }
}

#[derive(Resource)]
pub struct CombatRng(pub Rng);

#[derive(Clone, Debug)]
pub struct WeaponDef {
    pub name: &'static str,
    pub caliber: Caliber,
    pub rpm: f32,
    pub mag: u32,
    pub mass: f32,
    pub bulk: f32,
    pub draw_s: f32,
    pub holster_s: f32,
    pub base_spread_deg: f32,
    pub recoil_deg: f32,
    pub auto: bool,
    pub suppressed: bool,
}

pub fn armory() -> Vec<WeaponDef> {
    let w = |name, caliber, rpm, mag, mass, bulk, draw_s, holster_s, base_spread_deg, recoil_deg, auto, suppressed| WeaponDef {
        name, caliber, rpm, mag, mass, bulk, draw_s, holster_s, base_spread_deg, recoil_deg, auto, suppressed,
    };
    vec![
        w("Silenced .22 pistol", Caliber::Lr22, 400.0, 10, 1.0, 0.05, 0.30, 0.25, 1.2, 0.6, false, true),
        w("9mm SMG", Caliber::Para9, 750.0, 32, 3.2, 0.25, 0.55, 0.45, 2.0, 0.7, true, false),
        w("7.62 battle rifle", Caliber::Nato762, 600.0, 20, 4.4, 0.45, 0.85, 0.70, 1.0, 1.6, true, false),
        w("12ga shotgun", Caliber::Gauge12, 70.0, 6, 3.6, 0.40, 0.80, 0.65, 3.5, 3.0, false, false),
        w(".338 sniper rifle", Caliber::Lapua338, 45.0, 5, 6.8, 0.85, 1.40, 1.15, 0.15, 4.0, false, false),
    ]
}

#[derive(Component)]
pub struct Weapons {
    pub defs: Vec<WeaponDef>,
    pub mags: Vec<u32>,
    pub active: usize,
    pub pending: Option<usize>,
    pub switch_left: f32,
    pub cooldown: f32,
    pub bloom: f32,
    pub reload_left: f32,
    pub t: f32,
}

fn equip_player(mut commands: Commands, q: Query<Entity, With<Player>>) {
    let defs = armory();
    let mags: Vec<u32> = defs.iter().map(|d| d.mag).collect();
    for e in &q {
        commands.entity(e).insert(Weapons { defs: defs.clone(), mags: mags.clone(), active: 1, pending: None, switch_left: 0.0, cooldown: 0.0, bloom: 0.0, reload_left: 0.0, t: 0.0 });
    }
}

fn weapons(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    mut q: Query<(&Actor, &mut Weapons, &mut LoadoutView, &mut AimState, &Kinematics, &Stress), With<Player>>,
    mut events: EventWriter<SimEvent>,
) {
    let dt = time.delta_secs();
    let Ok((actor, mut w, mut lo, mut aim, k, st)) = q.single_mut() else { return };
    w.t += dt;
    // Switching: holster the current weapon, then draw the next. Both times count.
    let req = intent.weapon_slot.map(|s| s as usize).or_else(|| (intent.weapon_cycle != 0).then(|| (w.active as i32 + intent.weapon_cycle as i32).rem_euclid(w.defs.len() as i32) as usize));
    if let Some(next) = req {
        if next < w.defs.len() && next != w.active && w.pending.is_none() {
            let secs = w.defs[w.active].holster_s + w.defs[next].draw_s;
            events.write(SimEvent(GameEvent::WeaponSwitched { who: actor.id, from: w.active as u8, to: next as u8, seconds: secs }));
            w.pending = Some(next);
            w.switch_left = secs;
            w.reload_left = 0.0;
        }
    }
    if let Some(next) = w.pending {
        w.switch_left -= dt;
        // Halfway through, the new weapon becomes the one in hand.
        let half = w.defs[next].draw_s;
        if w.switch_left <= half && w.active != next {
            w.active = next;
        }
        if w.switch_left <= 0.0 {
            w.pending = None;
            w.switch_left = 0.0;
        }
    }
    if intent.reload_pressed && w.reload_left <= 0.0 && w.pending.is_none() {
        w.reload_left = 1.2 + w.defs[w.active].bulk;
    }
    if w.reload_left > 0.0 {
        w.reload_left -= dt;
        if w.reload_left <= 0.0 {
            let a = w.active;
            w.mags[a] = w.defs[a].mag;
        }
    }
    w.cooldown = (w.cooldown - dt).max(0.0);
    w.bloom = (w.bloom - dt * 3.0).max(0.0);
    let def = w.defs[w.active].clone();
    // ADS easing.
    let target = if intent.aim_held && w.pending.is_none() { 1.0 } else { 0.0 };
    aim.ads += (target - aim.ads) * (dt * (9.0 - def.bulk * 4.0)).min(1.0);
    // Spread: weapon base x posture x motion x balance x stress, minus ADS.
    let speed = Vec2::new(k.velocity.x, k.velocity.z).length();
    let stance = match k.stance { Stance::Stand => 1.0, Stance::Crouch => 0.7, Stance::Prone => 0.45 };
    let motion = 1.0 + speed * 0.35 + if k.grounded { 0.0 } else { 2.5 };
    let balance = 1.0 + (1.0 - k.balance) * 1.5;
    let stress = 1.0 + st.suppression * 0.8 + st.pain * 0.6 + st.fatigue * 0.4;
    aim.spread_deg = (def.base_spread_deg * stance * motion * balance * stress + w.bloom) * (1.0 - aim.ads * 0.65) + 0.05;
    // Sway: breathing Lissajous, bigger with fatigue/pain and heavy weapons.
    let amp = (0.15 + def.mass * 0.03) * (1.0 + st.fatigue * 2.0 + st.pain) * (1.0 - aim.ads * 0.4);
    aim.sway_deg = Vec2::new((w.t * 1.1).sin() * amp, (w.t * 2.2).sin() * amp * 0.6);
    lo.total_mass = w.defs.iter().map(|d| d.mass).sum::<f32>() * 0.5 + def.mass * 0.5 + 6.0;
    lo.bulk = def.bulk;
    lo.active_slot = w.active as u8;
    lo.switching = w.switch_left;
    lo.ammo_in_mag = w.mags[w.active];
    lo.ammo_reserve = 999;
    lo.weapon_name = def.name.to_string();
}

#[allow(clippy::too_many_arguments)]
fn fire(
    intent: Res<PlayerIntent>,
    solids: Res<WorldSolids>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    mut q: Query<(&Actor, &Transform, &mut Weapons, &mut AimState, &Health), With<Player>>,
    mut rng: ResMut<CombatRng>,
    mut events: EventWriter<SimEvent>,
    mut fx: ResMut<CameraFx>,
) {
    let Ok((actor, tf, mut w, mut aim, hp)) = q.single_mut() else { return };
    // Reticle target: the camera ray along the aim direction.
    let (sy, cy) = aim.yaw.sin_cos();
    let (sp, cp) = aim.pitch.sin_cos();
    let aim_dir = Vec3::new(-sy * cp, sp, -cy * cp);
    let cam_pos = cam.single().map(|g| g.translation()).unwrap_or(tf.translation + Vec3::Y * 1.7);
    let ray = Ray::new(cam_pos, aim_dir);
    aim.target_point = solids.raycast(&ray, 400.0).map(|(_, h)| ray.at(h.t_enter)).unwrap_or(cam_pos + aim_dir * 400.0);
    if !hp.alive || w.pending.is_some() || w.reload_left > 0.0 || w.cooldown > 0.0 {
        return;
    }
    let a = w.active;
    let def = w.defs[a].clone();
    let trigger = if def.auto { intent.fire_held } else { intent.fire_pressed };
    if !trigger || w.mags[a] == 0 {
        return;
    }
    w.mags[a] -= 1;
    w.cooldown = 60.0 / def.rpm;
    let right = Vec3::new(cy, 0.0, -sy);
    let muzzle = tf.translation + Vec3::Y * 1.42 + right * 0.22 * aim.shoulder + Vec3::new(-sy, 0.0, -cy) * 0.55;
    let to_target = (aim.target_point - muzzle).normalize_or_zero();
    // Cone sample (spread) + sway offset.
    let r = rng.0.f32().sqrt() * aim.spread_deg.to_radians();
    let th = rng.0.f32() * std::f32::consts::TAU;
    let up = right.cross(to_target).normalize_or_zero();
    let dir = (to_target + right * (r * th.cos() + aim.sway_deg.x.to_radians()) + up * (r * th.sin() + aim.sway_deg.y.to_radians())).normalize();
    events.write(SimEvent(GameEvent::ShotFired { shooter: actor.id, origin: muzzle, dir, caliber: def.caliber, suppressed: def.suppressed }));
    let loud = def.caliber.props().loudness * if def.suppressed { 0.15 } else { 1.0 };
    events.write(SimEvent(GameEvent::Noise { pos: muzzle, loudness: loud, kind: if def.suppressed { co_core::events::NoiseKind::SuppressedShot } else { co_core::events::NoiseKind::Gunshot }, source: actor.id }));
    // Recoil: kick the view and bloom the cone.
    aim.pitch += (def.recoil_deg * (1.0 - aim.ads * 0.3)).to_radians() * 0.5;
    w.bloom += def.recoil_deg * 0.35;
    fx.trauma = (fx.trauma + def.recoil_deg * 0.04).min(1.0);
}

fn apply_damage(
    mut bus: SimBus,
    mut q: Query<(&Actor, &mut Health, &mut Stress, Has<Player>)>,
    mut fx: ResMut<CameraFx>,
    mut tel: ResMut<Telemetry>,
) {
    let evs = bus.read_new();
    for e in evs {
        match e {
            GameEvent::BodyHit { victim, shooter, part, damage, .. } => {
                for (a, mut hp, mut st, is_player) in &mut q {
                    if a.id != victim || !hp.alive {
                        continue;
                    }
                    hp.hp -= damage;
                    hp.since_damage = 0.0;
                    st.pain = (st.pain + damage / 60.0).min(1.0);
                    if is_player {
                        fx.trauma = (fx.trauma + damage / 50.0).min(1.0);
                        fx.fov_kick += 4.0;
                    }
                    tel.add("body_hits", 1.0);
                    tel.add(&format!("hit_{part:?}"), 1.0);
                    if hp.hp <= 0.0 {
                        hp.hp = 0.0;
                        hp.alive = false;
                        tel.add("kills", 1.0);
                        bus.emit(GameEvent::Killed { victim, killer: shooter, part });
                    }
                }
            }
            GameEvent::NearMiss { victim, distance, .. } => {
                for (a, _, mut st, is_player) in &mut q {
                    if a.id == victim {
                        st.suppression = (st.suppression + 0.35 / (distance + 0.3)).min(1.0);
                        if is_player {
                            fx.suppression = st.suppression;
                            fx.trauma = (fx.trauma + 0.08).min(1.0);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let _ = EntityId(0);
}

fn regen_and_stress(time: Res<Time>, mut q: Query<(&mut Health, &mut Stress, Option<&Kinematics>, Has<Player>)>, mut fx: ResMut<CameraFx>) {
    let dt = time.delta_secs();
    for (mut hp, mut st, k, is_player) in &mut q {
        hp.since_damage += dt;
        if hp.alive && hp.since_damage > 5.0 && hp.hp < hp.regen_cap {
            hp.hp = (hp.hp + 8.0 * dt).min(hp.regen_cap);
            if hp.hp >= hp.regen_cap {
                // Each full recovery leaves a little less to recover next time.
                hp.regen_cycles += 1;
                hp.regen_cap = (hp.regen_cap - hp.max * 0.06).max(hp.max * 0.4);
            }
        }
        st.suppression = (st.suppression - dt * 0.35).max(0.0);
        st.pain = (st.pain - dt * 0.2).max(0.0);
        let sprinting = k.is_some_and(|k| k.gait == Gait::Sprint);
        st.fatigue = (st.fatigue + if sprinting { dt * 0.08 } else { -dt * 0.05 }).clamp(0.0, 1.0);
        if is_player {
            fx.suppression = st.suppression;
        }
    }
    fx.trauma = (fx.trauma - dt * 1.4).max(0.0);
    fx.fov_kick *= (1.0 - dt * 6.0).max(0.0);
}
