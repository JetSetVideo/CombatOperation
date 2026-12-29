//! Wave 6, lane ARMS: sleep darts (row E6) and the gun shot out of a hand (row E3). Both are quiet: `Sedated` and
//! `Disarmed`, never a `BodyHit`, so the block does not wake up (CRITIC-13).
//!
//! COMBAT's `fire` pushes into `Darts`. Telemetry `arms6_darts_fired`, `_darts_in`, `_darts_stopped`, `_asleep`, `_woke`,
//! `_dart_left_s`, `_disarms`, `_gun_jolts`.
use super::*;
use co_ballistics::dart::{Dart, DartHit};
use co_combat::dart::{Dose, SLEEP_S};
use co_combat::disarm::{DisarmMemory, Outcome};

/// The dogs' actor ids (`dogs.rs`): no `Bot`, no `Health`, so `men` never finds them.
const DOG_IDS: std::ops::Range<u32> = super::super::dogs::DOG_ID..super::super::dogs::DOG_ID + 50;
/// What a dog needs, shoulder or ham (`Hurt::Dart`: sways, sits, lies on its side).
const DOG_SLEEP_S: f32 = 3.0;
/// A long gun jolted by a pistol round: so long he stands and shakes his hand (inside `SECOND_HIT_S`).
const JOLT_S: f32 = 1.2;
const WRIST_M: f32 = 0.08;

/// Darts in the air: (dart, drawn needle).
#[derive(Resource, Default)]
pub struct Darts(pub Vec<Dart>);

/// What is in him.
#[derive(Component, Default)]
pub struct DoseC(Dose, Option<EntityId>);

#[derive(Component, Default)]
pub struct DisarmC(DisarmMemory);

/// Drawn darts: a short ink needle.
pub(super) fn draw(darts: Res<Darts>, mut gizmos: Gizmos<ArmsTracerGizmos>) {
    for d in &darts.0 {
        gizmos.line(d.pos, d.pos - d.vel.normalize_or_zero() * 0.35, Color::srgb(0.95, 0.45, 0.10));
    }
}

fn heavy(level: Option<&co_world::LevelDef>, id: EntityId) -> bool {
    id.0.checked_sub(100).and_then(|i| level?.bots.get(i as usize)).is_some_and(|b| b.role == "heavy")
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn fly(
    mut commands: Commands,
    time: Res<Time>,
    mut darts: ResMut<Darts>,
    solids: Res<WorldSolids>,
    hist: Res<BallisticHistory>,
    info: Option<Res<LevelInfo>>,
    mut men: Query<(Entity, &Actor, &Health, &Awareness, Option<&mut DoseC>), With<Bot>>,
    mut sting: EventWriter<Sedated>,
    mut out: EventWriter<SimEvent>,
    mut tel: ResMut<Telemetry>,
) {
    if darts.0.is_empty() {
        return;
    }
    let world = ClientWorld { solids: &solids, frame: hist.history.latest() };
    for d in darts.0.iter_mut() {
        let hit = d.step(time.delta_secs().min(0.05), &world);
        let (pos, material) = match hit {
            Some(DartHit::Solid { pos, .. }) => (pos, "arms6_darts_missed"),
            Some(DartHit::Body { pos, armoured: true, .. }) => (pos, "arms6_darts_stopped"),
            Some(DartHit::Body { victim, part, pos, .. }) => {
                if let Some((e, _, _, aw, dose)) = men.iter_mut().find(|m| m.1.id == victim && m.2.alive) {
                    let level = info.as_ref().and_then(|i| co_world::maps::level(i.mission_id));
                    let mut now = dose.as_ref().map(|d| d.0).unwrap_or_default();
                    let left = now.dart(part.region(), aw.state == AlertState::Combat, heavy(level.as_ref(), victim));
                    commands.entity(e).insert(DoseC(now, Some(d.shooter)));
                    sting.write(Sedated { victim, by: d.shooter, part, seconds_to_sleep: left.unwrap_or(f32::INFINITY) });
                    tel.set("arms6_dart_left_s", left.unwrap_or(-1.0) as f64);
                } else if DOG_IDS.contains(&victim.0) {
                    sting.write(Sedated { victim, by: d.shooter, part, seconds_to_sleep: DOG_SLEEP_S });
                    tel.add("arms6_dogs_darted", 1.0);
                }
                (pos, "arms6_darts_in")
            }
            None => continue,
        };
        tel.add(material, 1.0);
        out.write(SimEvent(GameEvent::Noise { pos, loudness: 0.05, kind: NoiseKind::Impact, source: d.shooter }));
    }
    darts.0.retain(|d| d.alive);
}

/// The clock from sting to sleep, and the end of sleep. The word follows the driver: `Puppet` while he sleeps.
#[allow(clippy::type_complexity)]
pub(super) fn sleep(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &Actor, &Health, Option<&mut DoseC>, &ConditionC, Option<&Puppet>), With<Bot>>, mut ask: EventWriter<ConditionRequest>, mut was: Local<Vec<Entity>>, mut tel: ResMut<Telemetry>) {
    let dt = time.delta_secs();
    for (e, a, hp, dose, c, puppet) in &mut q {
        if let Some(mut d) = dose {
            if !hp.alive {
                commands.entity(e).remove::<DoseC>();
            } else if d.0.tick(dt) {
                ask.write(ConditionRequest { victim: a.id, kind: CondKind::Asleep, seconds: SLEEP_S, by: d.1 });
                commands.entity(e).remove::<DoseC>().insert(Puppet { by: PuppetBy::Asleep });
                tel.add("arms6_asleep", 1.0);
            }
        }
        let asleep = c.kind == CondKind::Asleep;
        if asleep && !was.contains(&e) {
            was.push(e);
        } else if !asleep && was.contains(&e) {
            was.retain(|x| *x != e);
            if puppet.is_some_and(|p| p.by == PuppetBy::Asleep) {
                commands.entity(e).remove::<Puppet>();
            }
            tel.add("arms6_woke", 1.0);
        }
    }
}

/// Row E3: before the rounds move, does one of the player's meet a gun or the hand on it? Then it goes no further.
#[allow(clippy::type_complexity)]
pub(super) fn gun_hits(
    mut commands: Commands,
    time: Res<Time>,
    mut pj: ResMut<Projectiles>,
    solids: Res<WorldSolids>,
    player: Query<&Actor, With<Player>>,
    men: Query<(Entity, &Actor, &Health, &HitboxSet, &WeaponGrip, Option<&super::super::gear::ground::WeaponBox>, Option<&DisarmC>, Option<&ConditionC>), With<Bot>>,
    (mut gone, mut sting): (EventWriter<Disarmed>, EventWriter<ConditionRequest>),
    mut out: EventWriter<SimEvent>,
    mut tel: ResMut<Telemetry>,
) {
    if w6_off("E3") || pj.list.is_empty() {
        return;
    }
    let Ok(me) = player.single() else { return };
    let (dt, now) = (time.delta_secs().min(0.05), time.elapsed_secs());
    for t in pj.list.iter_mut().filter(|t| t.p.alive && t.p.shooter == me.id && !matches!(t.p.kind, ProjectileKind::Fragment(_))) {
        let ray = co_core::Ray::new(t.p.pos, t.p.vel.normalize_or_zero());
        let reach = t.p.vel.length() * dt;
        let wall = solids.raycast(&ray, reach).map_or(reach, |(_, h)| h.t_enter);
        // The nearest thing on the line, over ALL men: a rifle round covers 14 m in a frame, and the gun of the man behind is
        // not to be had through the man in front. (distance, whose gun or None = a body)
        let mut first: (f32, Option<Entity>) = (f32::INFINITY, None);
        for (e, _, hp, hb, grip, gun, _, cond) in &men {
            use co_core::BodyPart as P;
            let near = |c: &co_core::Capsule| c.ray(&ray, wall).map(|h| h.t_enter).filter(|t| *t >= 0.0);
            if !hp.alive {
                // Rounds pass the dead (`record_hitboxes`).
                continue;
            }
            // A hostage or a sleeper loses no gun, but his body is still in the way.
            let armed = grip.held && !cond.is_some_and(|c| c.kind >= CondKind::Held);
            let holds = |p: P| armed && (matches!(p, P::HandR | P::FingersR) || grip.two_handed && matches!(p, P::HandL | P::FingersL));
            let hand = hb.parts.iter().filter(|p| holds(p.0)).filter_map(|p| near(&p.1)).fold(f32::INFINITY, f32::min);
            // GEAR's shape of the very model he holds.
            let at = hand.min(gun.filter(|g| armed && g.on).and_then(|g| g.shape.hit(ray.origin, ray.dir, wall)).unwrap_or(f32::INFINITY));
            // The forearm's capsule ends inside the hand: a round that goes on into the hand within a wrist's width is a hit on the hand
            // (seen on M5: reticle on the hand, "WINGED!").
            let wrist = |p: P| armed && (p == P::LowerArmR || grip.two_handed && p == P::LowerArmL);
            let flesh = hb.parts.iter().filter(|p| !holds(p.0)).filter_map(|p| near(&p.1).map(|t| if wrist(p.0) && at > t && at - t < WRIST_M { at } else { t })).fold(f32::INFINITY, f32::min);
            // (at 0 the round starts inside the box: it was counted last frame)
            if at > 1e-4 && at <= flesh && at < first.0 {
                first = (at, Some(e));
            }
            if flesh < first.0 {
                first = (flesh, None);
            }
        }
        if let (at, Some(Ok((e, a, _, _, grip, _, mem, _)))) = (first.0, first.1.map(|e| men.get(e))) {
            let mut m = mem.map(|m| m.0).unwrap_or_default();
            let res = m.hit(now, t.p.caliber, grip.length_m >= co_combat::weapons::LONG_GUN_M);
            if res == Outcome::None {
                continue;
            }
            commands.entity(e).insert(DisarmC(m));
            let pos = ray.at(at);
            // Steel stops it, jolt or drop: MIL-14, a hit on the gun is body damage 0, and never a `BodyHit`.
            t.p.alive = false;
            t.p.pos = pos;
            let energy_j = 0.5 * t.p.mass * t.p.vel.length_squared();
            out.write(SimEvent(GameEvent::Impact { projectile: t.p.id, pos, normal: -ray.dir, material: MaterialId::Steel, energy_j }));
            out.write(SimEvent(GameEvent::Noise { pos, loudness: 0.3, kind: NoiseKind::Impact, source: me.id }));
            if let Outcome::Drop { broken } = res {
                let weapon = co_combat::weapons::by_name(&grip.name).map_or(grip.name.clone(), |d| d.id.to_string());
                gone.write(Disarmed { victim: a.id, by: me.id, pos, dir: ray.dir, weapon, broken });
                tel.add("arms6_disarms", 1.0);
                tel.set("arms6_disarm_broken", broken as u8 as f64);
            } else {
                // His hands are stung: a moment in which the second round can be aimed. Without it he was gone at 4 m/s, and no
                // player could take a long gun with a pistol.
                sting.write(ConditionRequest { victim: a.id, kind: CondKind::Stunned, seconds: JOLT_S, by: Some(me.id) });
                tel.add("arms6_gun_jolts", 1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests;
