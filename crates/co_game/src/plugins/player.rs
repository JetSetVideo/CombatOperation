//! MOTION lane (client side). Player character controller: look, stance (stand / crouch /
//! prone toggles), lean, gait, gravity + jump with a takeoff wind-up, landing, collision
//! against `WorldSolids`, stealth signature. Speeds, acceleration and jump height come from
//! `co_motion::MotionParams` (proportions + `LoadoutView.total_mass/bulk`): heavier kit =
//! slower, shorter strides, lower jumps. `Kinematics.foot_contact/balance` are written by
//! the animation system (co_motion's foot IK) right after this one, same frame.
//!
//! MOTION6 (wave 5b): `drive_actions` runs the player's ACTION clocks (`co_motion::action::Driver` in
//! `Controller.driver`; animation.rs poses them): reload per weapon class mirrored from COMBAT's own rule
//! (same intent, same `LoadoutView`, same `WeaponDef::reload_s()`), weapon swap on COMBAT's
//! `switch_phase/progress`, pickup on `interact_pressed` next to a document / item (interactive
//! `Document`), kick on [G] (interim key until INPUT adds a binding) with a 0.9 s cooldown. `kick_hits`
//! tests the kick's hit volume at the contact frame and emits `state::KickHit` (actors / props / doors) +
//! a `Noise`. Kill switch `CO_MOTION6_OFF=1`. QA hooks: `CO_MOTION6_TEST_KICK=<t0>[,period]`,
//! `CO_MOTION6_TEST_PICKUP=<t0>[,period]`, `CO_MOTION6_TEST_RELOAD=<t0>[,period]` (sim seconds).
use crate::state::*;
use bevy::prelude::*;
use co_core::EntityId;
use co_input::context::Target;
use co_motion::{Gait as MGait, MotionParams, Stance as MStance};

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_player).add_systems(Update, (sync_cast, apply_look, drive_actions, move_player, roll_blocks, kick_hits).chain().in_set(CoSet::Movement));
    }
}

pub const RADIUS: f32 = 0.35;
pub const PLAYER_ID: EntityId = EntityId(1);
pub const HEIGHT: f32 = 1.8;

/// Player-only controller memory (MOTION-owned).
#[derive(Component, Default)]
pub struct Controller {
    /// Seconds left before the jump launches (takeoff crouch), 0 = none pending.
    pub windup: f32,
    /// Where this controller left the player last frame (detects other writers of the Transform).
    pub last_set: Option<Vec3>,
    /// MOTION6: action clocks (reload / swap / pickup / kick); animation.rs poses a copy every frame.
    pub driver: co_motion::Driver,
    /// MOTION6: cues crossed this frame (kick contact -> `kick_hits`).
    pub cues: Vec<co_motion::Cue>,
    /// MOTION6: magazine count when the mirrored reload started (COMBAT refills at its end).
    pub reload_ammo: u32,
    /// MOTION6: COMBAT loaded rounds one at a time during this reload (interruptible gameplay seen).
    pub per_round_seen: bool,
    /// MOTION6: body yaw the kick goes out on (the aim yaw at the kick press).
    pub kick_yaw: f32,
    /// MOTION7: the aim yaw the body draws (rate-limited, `turn.rs`): hips, girdle and gun all follow this one, so the hips
    /// never lead the gun. Shots and camera keep `AimState.yaw`.
    pub drawn_aim: Option<f32>,
    /// Seconds since he aimed or fired.
    pub cold_t: f32,
    /// MOTION7 (B2): dodge roll under way, and seconds until the next one may start.
    pub roll: Option<Rolling>,
    pub roll_wait: f32,
    /// MOTION7 (B3): thrown by a blast or a drum and not down yet.
    pub flight: Option<Flight>,
    /// Wave 8 (A2): weight of the gun in his hands, kg.
    pub gun_kg: f32,
}

impl Controller {
    /// PUBLIC (JOIN, PAGE): the agent is in a dodge roll now, from its first frame to the end of the rise (0.65 s). Same value in
    /// telemetry `motion7.rolling` (0 / 1). Written in `CoSet::Movement`.
    pub fn rolling(&self) -> bool {
        self.roll.is_some()
    }
}

/// MOTION7 (B3): the agent in the air: seconds since the blast, seconds until he touches down, and where he goes.
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub t: f32,
    pub left: f32,
    pub dir: Vec3,
    pub stood: bool,
}

/// A flight never lasts longer (off the edge of a roof he falls like anybody).
const FLIGHT_MAX_S: f32 = 1.6;

/// MOTION7: one dodge roll of the player (`co_motion::roll`).
#[derive(Clone, Copy, Debug)]
pub struct Rolling {
    pub t: f32,
    pub dir: Vec3,
    pub entry: f32,
    /// He stands up again at the end (thrown on his feet); a dodge ends in a crouch.
    pub stand: bool,
    /// Metres covered, and metres the walls took.
    pub done_m: f32,
}

/// MOTION7: nobody shoots, aims, reloads or kicks in the tuck; what is pressed after `FREE_S` hurries the rise and then works.
fn roll_blocks(mut intent: ResMut<PlayerIntent>, q: Query<&Controller, With<Player>>) {
    if q.single().is_ok_and(|c| c.roll.is_some() || c.flight.is_some()) {
        intent.fire_held = false;
        intent.fire_pressed = false;
        intent.aim_held = false;
        intent.reload_pressed = false;
    }
}

/// MOTION6 QA hook `CO_MOTION6_TEST_<X>=<t0>[,period]`: fires at sim t0, then every period.
#[derive(Default)]
pub struct TestTimer {
    cfg: Option<Option<(f32, f32)>>,
    next: u32,
}

impl TestTimer {
    fn due(&mut self, var: &str, t: f32) -> bool {
        let cfg = *self.cfg.get_or_insert_with(|| {
            let v = std::env::var(var).ok()?;
            let mut it = v.split(',').map(|x| x.trim().parse::<f32>().ok());
            let t0 = it.next()??;
            Some((t0, it.next().flatten().unwrap_or(0.0)))
        });
        let Some((t0, per)) = cfg else { return false };
        let at = t0 + per * self.next as f32;
        if t >= at && (self.next == 0 || per > 0.0) {
            self.next += 1;
            return true;
        }
        false
    }
}

/// MOTION6: player action clocks (see the module doc).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn drive_actions(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    ctx: Res<ContextAction>,
    mut q: Query<(&Transform, &Kinematics, &AimState, &LoadoutView, &Health, &mut Controller), With<Player>>,
    items: Query<(&InteractiveC, &GlobalTransform)>,
    mut tele: ResMut<Telemetry>,
    mut off: Local<Option<bool>>,
    mut clock: Local<f32>,
    mut timers: Local<(TestTimer, TestTimer, TestTimer)>,
    mut cat: Local<(String, Option<co_combat::WeaponDef>)>,
) {
    if *off.get_or_insert_with(|| std::env::var("CO_MOTION6_OFF").is_ok_and(|v| v == "1")) {
        return;
    }
    if time.delta_secs() <= 0.0 {
        return;
    }
    let dt = time.delta_secs().clamp(1e-4, 0.25);
    *clock += dt;
    let Ok((tf, k, aim, lo, hp, mut ctl)) = q.single_mut() else { return };
    let ctl = &mut *ctl;
    ctl.cues.clear();
    if !hp.alive {
        ctl.driver = co_motion::Driver::default();
        return;
    }
    let d = &mut ctl.driver;
    // ---- swap: COMBAT's switch clock (holster then draw, per-weapon seconds) ---------------------
    let was_swapping = d.swap.is_some();
    d.swap = (lo.switch_phase != 0).then_some((lo.switch_phase, lo.switch_progress));
    if d.swap.is_some() && !was_swapping {
        d.cancel_reload(); // COMBAT zeroes its reload when a switch starts
        tele.add("motion6.swaps", 1.0);
    }
    // ---- reload: COMBAT's rule, same frame (it runs after us in CoSet::Combat) ---------------------
    if cat.0 != lo.weapon_name {
        cat.0 = lo.weapon_name.clone();
        cat.1 = co_combat::catalogue().into_iter().find(|w| w.name == lo.weapon_name);
    }
    let def = cat.1.clone();
    ctl.gun_kg = def.as_ref().filter(|d| d.throwable.is_none()).map_or(0.0, |d| d.mass_kg);
    let d = &mut ctl.driver;
    let test_reload = timers.2.due("CO_MOTION6_TEST_RELOAD", *clock);
    if let Some(def) = def.as_ref() {
        let want = intent.reload_pressed || (intent.fire_pressed && lo.ammo_in_mag == 0) || test_reload;
        if want && d.reload.is_none() && lo.switch_phase == 0 && lo.ammo_in_mag < def.mag && lo.ammo_reserve > 0 && def.throwable.is_none() {
            let class = co_motion::ReloadClass::classify(def.id, def.name, def.length_m, def.mag, def.mode == co_combat::FireMode::Manual);
            let need = (def.mag - lo.ammo_in_mag).min(lo.ammo_reserve);
            if d.start_reload(co_motion::ReloadPlan::new(class, def.reload_s(), need)) {
                ctl.reload_ammo = lo.ammo_in_mag;
                ctl.per_round_seen = false;
                tele.add("motion6.reloads_started", 1.0);
                tele.set("motion6.reload_class", class.code() as f64);
                tele.set("motion6.reload_total_s", def.reload_s() as f64);
            }
        }
    }
    if let Some(r) = ctl.driver.reload {
        let shell = r.plan.class.shell_by_shell();
        if lo.ammo_in_mag > ctl.reload_ammo {
            if shell && r.t < r.post_at - 0.05 && lo.ammo_in_mag < ctl.reload_ammo + r.plan.shells {
                ctl.per_round_seen = true; // COMBAT loads per round (ARMS): fire may interrupt
            } else if shell {
                ctl.driver.interrupt_reload(); // COMBAT finished: close the action now
            }
            ctl.reload_ammo = lo.ammo_in_mag;
        }
        let test_int = std::env::var("CO_MOTION6_INTERRUPT").is_ok_and(|v| v == "1");
        if shell && intent.fire_pressed && (ctl.per_round_seen || test_int) && r.strokes_done(r.t) >= 1 && ctl.driver.interrupt_reload() {
            tele.add("motion6.reload_interrupts", 1.0);
        }
    }
    let d = &mut ctl.driver;
    // ---- kick: PlayerIntent.kick_pressed / QA hook -----------------------------------------------------------
    let test_kick = timers.0.due("CO_MOTION6_TEST_KICK", *clock);
    if (ctx.kick() || test_kick) && k.grounded && k.stance != Stance::Prone && d.start_kick() {
        ctl.kick_yaw = aim.yaw;
        tele.add("motion6.kicks_started", 1.0);
    }
    // ---- pickup: interact next to a document / item, or the QA hook ------------------------------
    let root = tf.translation;
    let mut pick: Option<Vec3> = None;
    // The document on the tag, or the one that lies at the objective on the tag (same single action).
    let doc = |id: u32, p: Vec3| match ctx.tag {
        Some(t) if ctx.hand_pressed => t.target == Target::Interactive(id) || matches!(t.target, Target::Objective(_)) && (t.pos - p).with_y(0.0).length() < 0.6,
        _ => false,
    };
    if ctx.hand_pressed {
        let mut best = 1.6f32;
        for (it, gt) in &items {
            if it.kind != co_world::InteractiveKind::Document || !it.on || !doc(it.id, gt.translation()) {
                continue;
            }
            let p = gt.translation();
            let dist = (p - root).with_y(0.0).length();
            if dist < best && (p.y - root.y).abs() < 1.6 {
                best = dist;
                pick = Some(p);
            }
        }
    }
    if timers.1.due("CO_MOTION6_TEST_PICKUP", *clock) {
        let (fwd, right) = co_motion::basis(k.body_yaw);
        pick = Some(root + fwd * 0.55 - right * 0.15 + Vec3::Y * 0.10);
    }
    if let Some(p) = pick {
        if k.grounded && k.stance != Stance::Prone && ctl.driver.start_pickup(p, co_motion::Driver::pickup_low(p.y, root.y)) {
            tele.add("motion6.pickups_started", 1.0);
        }
    }
    let mut cues = std::mem::take(&mut ctl.cues);
    ctl.driver.advance(dt, &mut cues);
    ctl.cues = cues;
}

/// MOTION6 C1: at the kick's contact frame, test the hit volume (sphere ahead of the hips) against bots'
/// hit capsules, small level solids (PROPS' physical props: `Solid.entity`) and doors; emit `KickHit`.
#[allow(clippy::type_complexity)]
fn kick_hits(
    q: Query<(&Transform, &Actor, &Controller), With<Player>>,
    bots: Query<(&Actor, &Transform, Option<&HitboxSet>, Option<&Health>), Without<Player>>,
    doors: Query<(&InteractiveC, &GlobalTransform)>,
    solids: Res<WorldSolids>,
    mut kick: EventWriter<KickHit>,
    mut sim: EventWriter<SimEvent>,
    mut tele: ResMut<Telemetry>,
) {
    let Ok((tf, me, ctl)) = q.single() else { return };
    if !ctl.cues.contains(&co_motion::Cue::KickContact) {
        return;
    }
    use co_motion::action::{KICK_HEIGHT, KICK_IMPULSE, KICK_RADIUS, KICK_REACH};
    let (fwd, _) = co_motion::basis(ctl.kick_yaw);
    let c = tf.translation + fwd * KICK_REACH + Vec3::Y * KICK_HEIGHT;
    let mut n = 0u32;
    // Actors: nearest point of any hit capsule within the sphere.
    for (a, btf, hb, hp) in &bots {
        if hp.is_some_and(|h| !h.alive) {
            continue;
        }
        let near = match hb {
            Some(h) if !h.parts.is_empty() => h
                .parts
                .iter()
                .map(|(_, cap)| {
                    let ab = cap.b - cap.a;
                    let t = ((c - cap.a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    let p = cap.a + ab * t;
                    (p, (p - c).length() - cap.radius)
                })
                .min_by(|x, y| x.1.total_cmp(&y.1)),
            _ => {
                let p = btf.translation + Vec3::Y * KICK_HEIGHT;
                Some((p, (p - c).length() - 0.3))
            }
        };
        if let Some((p, dist)) = near {
            if dist < KICK_RADIUS {
                kick.write(KickHit { by: me.id, target: KickTarget::Actor(a.id), pos: p, dir: fwd, impulse: KICK_IMPULSE });
                n += 1;
                tele.add("motion6.kick_hits_actor", 1.0);
            }
        }
    }
    // Physical props / small solids (nearest one only).
    let mut best: Option<(f32, Entity, Vec3)> = None;
    for s in solids.solids.iter().filter(|s| s.alive) {
        let Some(e) = s.entity else { continue };
        let sz = s.aabb.max - s.aabb.min;
        if sz.x > 2.5 || sz.z > 2.5 || sz.y > 2.6 || sz.x * sz.y * sz.z > 3.0 {
            continue; // walls, floors, buildings
        }
        let p = c.clamp(s.aabb.min, s.aabb.max);
        let dist = (p - c).length();
        if dist < KICK_RADIUS && best.is_none_or(|b| dist < b.0) {
            best = Some((dist, e, p));
        }
    }
    if let Some((_, e, p)) = best {
        kick.write(KickHit { by: me.id, target: KickTarget::Prop(e), pos: p, dir: fwd, impulse: KICK_IMPULSE });
        n += 1;
        tele.add("motion6.kick_hits_prop", 1.0);
    }
    for (it, gt) in &doors {
        if it.kind != co_world::InteractiveKind::Door {
            continue;
        }
        let p = gt.translation();
        if (p - c).with_y(0.0).length() < KICK_RADIUS + 0.8 && (p.y - c.y).abs() < 1.6 {
            kick.write(KickHit { by: me.id, target: KickTarget::Door(it.id), pos: c, dir: fwd, impulse: KICK_IMPULSE });
            n += 1;
            tele.add("motion6.kick_hits_door", 1.0);
        }
    }
    if n > 0 {
        sim.write(SimEvent(co_core::GameEvent::Noise { pos: c, loudness: 0.35, kind: co_core::events::NoiseKind::Impact, source: me.id }));
    } else {
        tele.add("motion6.kick_whiffs", 1.0);
    }
    tele.add("motion6.kick_contacts", 1.0);
    tele.set("motion6.kick_vol_x", c.x as f64);
    tele.set("motion6.kick_vol_y", c.y as f64);
    tele.set("motion6.kick_vol_z", c.z as f64);
    tele.set("motion6.kick_last_hits", n as f64);
}

fn spawn_player(mut commands: Commands, spawns: Res<SpawnPoints>) {
    let rig = NeedsRig { outfit: Color::srgb(0.18, 0.26, 0.42), ..default() };
    // Same rule BODY's rig uses, published so BODY + MOTION share one silhouette.
    let props = co_body::Archetype::derive_cast(rig.height, rig.build, rig.archetype, 1, true).2;
    commands.spawn((
        Name::new("Player"),
        Player,
        Actor { id: EntityId(1), team: 0 },
        Transform::from_translation(spawns.player).with_rotation(Quat::from_rotation_y(spawns.player_yaw)),
        Visibility::default(),
        Kinematics { body_yaw: spawns.player_yaw, grounded: true, foot_contact: 1.0, balance: 1.0, ..default() },
        AimState { yaw: spawns.player_yaw, ..default() },
        Health::default(),
        Stress::default(),
        LoadoutView::default(),
        StealthSignature::default(),
        ProportionsC(props),
        Controller::default(),
        rig,
    ));
}

/// Casting (CAMPAIGN sets `NeedsRig.archetype` for the mission agent in PostStartup): keep the
/// player's `ProportionsC` = `co_body::Archetype::derive_cast(..)`, the same rule as the rig, so
/// BODY and MOTION share one silhouette (animation.rs re-syncs its skeleton on change).
fn sync_cast(mut q: Query<(&NeedsRig, &mut ProportionsC), (With<Player>, Changed<NeedsRig>)>) {
    for (nr, mut pc) in &mut q {
        let p = co_body::Archetype::derive_cast(nr.height, nr.build, nr.archetype, 1, true).2;
        if pc.0 != p {
            pc.0 = p;
        }
    }
}

fn apply_look(intent: Res<PlayerIntent>, mut q: Query<&mut AimState, With<Player>>) {
    let Ok(mut aim) = q.single_mut() else { return };
    aim.yaw -= intent.look_delta.x;
    aim.pitch = (aim.pitch + intent.look_delta.y).clamp(-1.35, 1.25);
    if intent.shoulder_swap_pressed {
        aim.shoulder = -aim.shoulder;
    }
}

/// Push a vertical cylinder (feet at `p.y`) out of every solid it overlaps on XZ.
pub fn collide(solids: &WorldSolids, mut p: Vec3, radius: f32, height: f32) -> Vec3 {
    for s in solids.solids.iter().filter(|s| s.alive) {
        let b = &s.aabb;
        if b.max.y <= p.y + 0.55 || b.min.y >= p.y + height {
            continue; // step-able or overhead
        }
        let cx = p.x.clamp(b.min.x, b.max.x);
        let cz = p.z.clamp(b.min.z, b.max.z);
        let d = Vec2::new(p.x - cx, p.z - cz);
        let dist = d.length();
        if dist < radius {
            if dist > 1e-5 {
                let push = d / dist * (radius - dist);
                p.x += push.x;
                p.z += push.y;
            } else {
                // Centre inside the box: leave by the nearest face.
                let opts = [(b.min.x - radius - p.x, 0.0), (b.max.x + radius - p.x, 0.0), (0.0, b.min.z - radius - p.z), (0.0, b.max.z + radius - p.z)];
                let best = opts.iter().min_by(|a, c| (a.0.abs() + a.1.abs()).partial_cmp(&(c.0.abs() + c.1.abs())).unwrap()).unwrap();
                p.x += best.0;
                p.z += best.1;
            }
        }
    }
    p
}

/// Row B1A (gate 6.1, always on): `CO_W6_OFF=B1A` brings the wave-5 strafe back.
pub fn old_strafe() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| w6_off("B1A"))
}

pub fn grip_input(g: &WeaponGrip) -> co_motion::GripInput {
    co_motion::GripInput { held: g.held, two_handed: g.two_handed, length_m: g.length_m, grip_from_butt: g.grip_from_butt, foregrip_from_butt: g.foregrip_from_butt }
}

fn long_gun(g: &WeaponGrip) -> bool {
    grip_input(g).long_gun()
}

/// Standing room needed to leave a low stance (no solid between y+0.3 and y+h over the feet).
fn headroom(solids: &WorldSolids, p: Vec3, h: f32) -> bool {
    !solids.solids.iter().filter(|s| s.alive).any(|s| {
        let b = &s.aabb;
        p.x + 0.25 > b.min.x && p.x - 0.25 < b.max.x && p.z + 0.25 > b.min.z && p.z - 0.25 < b.max.z && b.min.y < p.y + h && b.max.y > p.y + 0.6
    })
}

/// Highest step he walks down without leaving the ground (`collide` climbs 0.5 m, `ground_height` looks 0.55 m up).
const STEP_DOWN_M: f32 = 0.55;

#[allow(clippy::type_complexity)]
fn move_player(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    solids: Res<WorldSolids>,
    mut q: Query<(&mut Transform, &mut Kinematics, &AimState, &LoadoutView, &mut StealthSignature, &Health, &ProportionsC, &mut Controller, Option<&WeaponGrip>), With<Player>>,
    mut bus: SimBus,
    mut tele: ResMut<Telemetry>,
    level: Option<Res<LevelInfo>>,
    mut water: Local<(Option<u32>, Vec<co_core::Aabb>)>,
    mut thrown: EventReader<Launched>,
    bitten: Query<&super::animation::DogHold, With<Player>>,
    hand_work: Option<Res<HandWork>>,
) {
    if time.delta_secs() <= 0.0 {
        return; // sim paused (briefing / pause menu): no drift
    }
    // Real frame time (<= 0.25 s hitch): under heavy load the frame can take 0.1-0.2 s and a 0.05 s
    // clamp made the player cover only 25-50 % of its reported speed (BUG-011). Translation +
    // collision run in <= 0.05 s substeps so thin walls are never tunnelled.
    let dt = time.delta_secs().clamp(1e-4, 0.25);
    let hits: Vec<(Vec3, f32)> = bus
        .read_new()
        .into_iter()
        .filter_map(|e| match e {
            co_core::GameEvent::BodyHit { victim, dir, energy_j, .. } if victim == PLAYER_ID => Some((dir, energy_j)),
            _ => None,
        })
        .collect();
    let Ok((mut tf, mut k, aim, lo, mut sig, hp, props, mut ctl, grip)) = q.single_mut() else { return };
    if !hp.alive {
        k.velocity = Vec3::ZERO;
        return;
    }
    // Loadout: COMBAT's published multipliers replace co_motion's private factors when filled
    // (LoadoutView.*_mult, 0 = unset); load (spring/absorb/noise) still from mass + bulk.
    let mults = co_motion::LoadMults { speed: lo.speed_mult, accel: lo.accel_mult, jump: lo.jump_mult, stride: lo.stride_mult };
    let prm = MotionParams::new(&props.0, lo.total_mass, lo.bulk).with_mults(mults);
    // Hit push: a small horizontal root impulse along the shot (game-tuned, <= 1.2 m/s).
    for (dir, e) in hits {
        let h = Vec3::new(dir.x, 0.0, dir.z).normalize_or_zero();
        let dv = (e.max(0.0).sqrt() * 0.02).min(1.2);
        k.velocity += h * dv;
        tele.add("motion2.player_pushes", 1.0);
        tele.set("motion2.last_push_mps", dv as f64);
    }
    // ---- MOTION7 (B3): a blast takes him off his feet; he flies without steering and lands in the roll ----
    if let Some(l) = thrown.read().filter(|l| l.victim == PLAYER_ID && !l.lethal && !w6_off("B3")).last() {
        k.velocity = l.velocity;
        let stood = k.stance == Stance::Stand || ctl.flight.is_some_and(|f| f.stood);
        (k.grounded, k.stance) = (false, Stance::Crouch);
        tf.translation.y += 0.02;
        ctl.flight = Some(Flight { t: 0.0, left: 1.0, dir: l.velocity.with_y(0.0).normalize_or(co_motion::basis(k.body_yaw).0), stood });
        (ctl.roll, ctl.windup) = (None, 0.0);
        ctl.driver.cancel_reload();
        tele.add("motion7.player_throws", 1.0);
    }
    if let Some(f) = ctl.flight.as_mut() {
        let h = (tf.translation.y - solids.ground_height(tf.translation.x, tf.translation.z, tf.translation.y + 0.1)).max(0.0);
        let g = -co_core::GRAVITY.y;
        f.t += dt;
        f.left = (k.velocity.y + (k.velocity.y * k.velocity.y + 2.0 * g * h).sqrt()) / g;
        if k.grounded || f.t > FLIGHT_MAX_S {
            // The roll takes him where the flight ends (`thrown::TOUCH_ROLL_S`), at the speed he has.
            let entry = k.velocity.with_y(0.0).length();
            let (dir, stand) = (f.dir, f.stood);
            ctl.flight = None;
            if k.grounded {
                ctl.roll = Some(Rolling { t: co_motion::thrown::TOUCH_ROLL_S, dir, entry, stand, done_m: 0.0 });
            }
        }
    }
    let flying = ctl.flight;
    // ---- MOTION7 dodge roll (B2): crouch pressed while the sprint KEY is down, in any direction but straight back ----
    ctl.roll_wait = (ctl.roll_wait - dt).max(0.0);
    let view = Quat::from_rotation_y(aim.yaw) * Vec3::new(intent.move_axis.x, 0.0, -intent.move_axis.y);
    let started = intent.crouch_toggle && intent.sprint_held && intent.move_axis.length() > 0.3 && k.grounded && k.stance != Stance::Prone && ctl.roll.is_none() && ctl.roll_wait <= 0.0 && ctl.driver.kick.is_none() && ctl.driver.pickup.is_none() && !w6_off("B2") && intent.move_axis.y / intent.move_axis.length() > -0.342;
    if started {
        let dir = view.normalize_or(co_motion::basis(aim.yaw).0);
        ctl.roll = Some(Rolling { t: 0.0, dir, entry: k.velocity.with_y(0.0).length(), stand: false, done_m: 0.0 });
        ctl.driver.cancel_reload();
        k.stance = Stance::Crouch;
        tele.add("motion7.rolls", 1.0);
    }
    if let Some(r) = ctl.roll.as_mut() {
        // Early: a jump press ends it in a crouch. Late: fire, aim or a fresh move hurry the rise.
        let hurry = r.t > co_motion::roll::FREE_S && (intent.fire_held || intent.aim_held || intent.move_axis.length() > 0.3);
        r.t += dt * if hurry { 1.5 } else { 1.0 };
        let cancel = r.t < co_motion::roll::CANCEL_S && intent.jump_pressed;
        let edge = solids.ground_height(tf.translation.x + r.dir.x * 0.6, tf.translation.z + r.dir.z * 0.6, tf.translation.y + 0.3) < tf.translation.y - 1.0;
        if cancel || edge || !k.grounded || r.t >= co_motion::roll::TOTAL_S {
            tele.set("motion7.roll_len_m", r.done_m as f64);
            if edge {
                tele.add("motion7.roll_edge_stops", 1.0);
                k.velocity = Vec3::ZERO;
            }
            if r.stand && !cancel && headroom(&solids, tf.translation, HEIGHT) {
                k.stance = Stance::Stand;
            }
            ctl.roll = None;
            ctl.roll_wait = co_motion::roll::NEXT_S;
        }
    }
    let rolling = ctl.roll;
    // ---- stance toggles (crouch <-> stand, prone <-> stand; crouch from prone = crouch) ----
    if intent.crouch_toggle && !started && rolling.is_none() && flying.is_none() {
        k.stance = match k.stance {
            Stance::Crouch if headroom(&solids, tf.translation, HEIGHT) => Stance::Stand,
            Stance::Crouch => Stance::Crouch,
            _ => Stance::Crouch,
        };
    }
    if intent.prone_toggle && rolling.is_none() && flying.is_none() {
        k.stance = match k.stance {
            Stance::Prone if headroom(&solids, tf.translation, HEIGHT) => Stance::Stand,
            Stance::Prone => Stance::Crouch,
            _ => Stance::Prone,
        };
    }
    // Water volumes of the level (InteractiveKind::Water), cached per mission (BUG-007).
    let mission = level.as_ref().map_or(0, |l| l.mission_id);
    if water.0 != Some(mission) {
        water.0 = Some(mission);
        water.1.clear();
        if let Some(def) = co_world::maps::level(mission) {
            for i in def.interactives.iter().filter(|i| i.kind == co_world::InteractiveKind::Water) {
                water.1.push(co_core::Aabb::new(i.center - i.size * 0.5, i.center + i.size * 0.5));
            }
        }
    }
    let here = tf.translation;
    let depth = water
        .1
        .iter()
        .filter(|w| here.x >= w.min.x && here.x <= w.max.x && here.z >= w.min.z && here.z <= w.max.z && here.y < w.max.y && here.y > w.min.y - 0.3)
        .map(|w| w.max.y - here.y)
        .fold(0.0f32, f32::max);
    // Wading: speed x (1 - 0.55 min(depth / 0.9 m, 1)), no sprint above knee depth (0.45 m), louder (splashes).
    let wade = 1.0 - 0.55 * (depth / 0.9).min(1.0);
    let mv = intent.move_axis;
    let moving = mv.length() > 0.05;
    let gait = if !k.grounded {
        Gait::Airborne
    } else if !moving {
        Gait::Idle
    } else if intent.sneak_held || k.stance != Stance::Stand {
        Gait::Sneak
    } else if intent.sprint_held && mv.y > 0.5 && aim.ads < 0.5 && depth < 0.45 {
        Gait::Sprint
    } else if mv.length() > 0.6 {
        Gait::Run
    } else {
        Gait::Walk
    };
    let mgait = match gait {
        Gait::Sneak if k.stance == Stance::Stand || intent.sneak_held => MGait::Sneak,
        Gait::Sneak => MGait::Walk,
        Gait::Sprint => MGait::Sprint,
        Gait::Walk => MGait::Walk,
        Gait::Idle => MGait::Idle,
        _ => MGait::Run,
    };
    let mstance = match k.stance {
        Stance::Stand => MStance::Stand,
        Stance::Crouch => MStance::Crouch,
        Stance::Prone => MStance::Prone,
    };
    // Sideways / backward movement is slower than forward (shorter, quicker steps).
    let dir_mult = if mv.length() > 1e-3 {
        let n = mv.normalize();
        1.0 - 0.15 * n.x.abs() - 0.3 * (-n.y).max(0.0)
    } else {
        1.0
    };
    // Leg injury limp from COMBAT (0 = not filled yet = healthy).
    let limp = if lo.limp > 0.0 { lo.limp } else { 1.0 };
    // MOTION6: a kick slows the agent to 30 % (planted on the support leg), a pickup stops him.
    let act_mult = if ctl.driver.pickup.is_some() { 0.0 } else if ctl.driver.kick.is_some() { 0.3 } else { 1.0 };
    let top = prm.top_speed(if moving { mgait } else { MGait::Walk }, mstance) * dir_mult * limp * wade * if aim.ads > 0.5 { 0.6 } else { 1.0 } * act_mult;
    // MOTION7 (E7): with a dog on his arm he drags himself along.
    let top = if bitten.single().is_ok_and(|d| d.age < 0.12 && matches!(d.hold, co_motion::dogfolk::Hold::Bitten { .. })) { top.min(co_motion::dogfolk::BITTEN_MS) } else { top };
    // Wave 8 (A2): nobody runs with an anti-materiel rifle as with a carbine.
    let top = if matches!(mgait, MGait::Run | MGait::Sprint) && !w8_off("A2") { top * super::animation::hands8::law().slow(ctl.gun_kg) } else { top };
    // Wave 8 (A1): the thing his hand works on, while he stands to it.
    let work = hand_work.as_deref().copied().filter(|w| w.act != HandAct::None && !moving && k.grounded && k.stance != Stance::Prone && rolling.is_none() && flying.is_none() && !w8_off("A1"));
    let (sy, cy) = aim.yaw.sin_cos();
    let fwd = Vec3::new(-sy, 0.0, -cy);
    let right = Vec3::new(cy, 0.0, -sy);
    let wish = (fwd * mv.y + right * mv.x).normalize_or_zero() * top * mv.length().min(1.0);
    // Out of reach he steps up to it before the hand arrives; the arm does not grow.
    let step_to = work.filter(|w| w.t01 < 0.5).and_then(|w| co_motion::interact::want_root(tf.translation, w.at, props.0.height / 1.8));
    let wish = step_to.map_or(wish, |p| ((p - tf.translation).with_y(0.0) * 9.0).clamp_length_max(1.7));
    if step_to.is_some() {
        tele.add("gait8.step_frames", 1.0);
    }
    let accel = if k.grounded { prm.accel } else { prm.air_accel };
    let horiz = Vec3::new(k.velocity.x, 0.0, k.velocity.z);
    let new_h = if flying.is_some() { horiz } else { horiz + (wish - horiz) * (accel * dt).min(1.0) };
    k.velocity.x = new_h.x;
    k.velocity.z = new_h.z;
    if let Some(r) = rolling {
        let v = r.dir * co_motion::roll::speed(r.t, r.entry);
        (k.velocity.x, k.velocity.z) = (v.x, v.z);
    }
    // ---- jump: takeoff wind-up (co_motion::JUMP_WINDUP), then launch ------------------------
    if k.grounded && intent.jump_pressed && ctl.windup <= 0.0 && rolling.is_none() {
        if k.stance == Stance::Stand {
            ctl.windup = co_motion::JUMP_WINDUP;
        } else if headroom(&solids, tf.translation, HEIGHT) {
            k.stance = Stance::Stand; // jump from a low stance = stand up
        }
    }
    if ctl.windup > 0.0 {
        ctl.windup -= dt;
        if ctl.windup <= 0.0 && k.grounded {
            k.velocity.y = prm.jump_speed;
            k.grounded = false;
        }
    }
    // C7: no gravity while standing on the ground. On slow frames (0.1-0.3 s) gravity
    // dipped the feet 0.1-0.9 m below the step top before `collide`, so 0.5 m steps and
    // 1.2 m platforms turned into walls. Walking off a ledge clears `grounded` below.
    if !k.grounded {
        k.velocity.y += co_core::GRAVITY.y * dt;
    }
    let height = match k.stance {
        Stance::Stand => HEIGHT,
        Stance::Crouch if rolling.is_some() => co_motion::roll::HEIGHT_M,
        Stance::Crouch => 1.2,
        Stance::Prone => 0.5,
    };
    if let Some(last) = ctl.last_set {
        let ext = (tf.translation - last).length();
        tele.set("motion2.external_move_cm", (ext * 100.0) as f64);
        if ext > 1e-4 {
            tele.add("motion2.external_moves", 1.0);
        }
    }
    let n_sub = (dt / 0.05).ceil().max(1.0) as usize;
    let mut p = tf.translation;
    let mut push = 0.0;
    for _ in 0..n_sub {
        p += k.velocity * (dt / n_sub as f32);
        // The rim of a hole is a wall from below, like any step over 0.55 m.
        let (last, too_high) = (p - k.velocity * (dt / n_sub as f32), |x: f32, z: f32, y: f32| solids.terrain.base(x, z) > y + 0.55);
        if !solids.terrain.is_flat() && too_high(p.x, p.z, p.y) {
            if !too_high(p.x, last.z, p.y) {
                p.z = last.z;
            } else if !too_high(last.x, p.z, p.y) {
                p.x = last.x;
            } else {
                (p.x, p.z) = (last.x, last.z);
            }
        }
        let before = p;
        p = collide(&solids, p, RADIUS, height);
        // Feet stay on the stairs going down as they do going up: a step no higher than the one he climbs without a jump is
        // a step, not a fall. (Each 0.4 m tread was a flight with a landing louder than a sprint; guards 24 m away heard it.)
        if k.grounded {
            let floor = solids.ground_height(p.x, p.z, p.y);
            if (0.0..=STEP_DOWN_M).contains(&(p.y - floor)) {
                p.y = floor;
            }
        }
        push += Vec2::new(p.x - before.x, p.z - before.z).length();
    }
    tele.set("motion2.collide_push_cm", (push * 100.0) as f64);
    if let Some(r) = ctl.roll.as_mut() {
        let step = (p - tf.translation).with_y(0.0).length();
        r.done_m += step;
        // A wall in the first tenth: no roll, he ends in a crouch against it.
        if r.t < co_motion::roll::CANCEL_S && dt < 0.05 && step < 0.3 * co_motion::roll::speed(r.t, r.entry) * dt {
            ctl.roll = None;
            ctl.roll_wait = 0.3;
            tele.add("motion7.roll_wall_stops", 1.0);
        }
    }
    let ground = solids.ground_height(p.x, p.z, tf.translation.y.max(p.y));
    let was_grounded = k.grounded;
    if p.y <= ground {
        if !was_grounded {
            k.landing_speed = -k.velocity.y;
            k.since_landed = 0.0;
            // Landing noise: emitted by animation.rs (co_motion footfall + ground material).
        }
        p.y = ground;
        k.velocity.y = 0.0;
        k.grounded = true;
    } else if p.y > ground + 0.05 {
        k.grounded = false;
    } else if k.grounded {
        // Walking down a small step / slope: stay glued to the ground.
        p.y = ground;
        k.velocity.y = 0.0;
    }
    k.since_landed += dt;
    k.gait = if k.grounded && k.since_landed < 0.25 && k.landing_speed > 3.0 { Gait::Landing } else { gait };
    tf.translation = p;
    ctl.last_set = Some(p);
    tele.set("motion7.rolling", ctl.rolling() as u8 as f64);
    tele.set("motion7.player_flight_t", ctl.flight.map_or(-1.0, |f| f.t as f64));
    // Body turns toward movement, snaps to aim when aiming/firing/strafing slowly.
    let target_yaw = if ctl.driver.kick.is_some() {
        ctl.kick_yaw // the kick goes out where the agent looked when it was pressed
    } else if let Some(w) = work.filter(|w| w.t01 < 0.85) {
        // He faces what he works on, as far as his neck lets him keep his eyes on the aim.
        let d = w.at - tf.translation;
        aim.yaw + co_motion::ang_diff((-d.x).atan2(-d.z), aim.yaw).clamp(-1.0, 1.0)
    } else if !old_strafe() {
        // MOTION7 (ANIM-1): with a gun in the hands the hips follow the travel only as far as the spine can turn.
        let blade = grip.filter(|g| g.held && g.length_m > 0.0).map(|g| if long_gun(g) { co_motion::turn::BLADE_LONG } else { 0.0 });
        let on_aim = aim.ads > 0.1 || intent.fire_held || !moving || k.stance == Stance::Prone;
        co_motion::turn::body_yaw((-wish.x).atan2(-wish.z), aim.yaw, blade, k.gait == Gait::Sprint, on_aim || blade.is_none() && mv.y < -0.2)
    } else if aim.ads > 0.1 || intent.fire_held || !moving || mv.y < -0.2 || k.stance == Stance::Prone {
        aim.yaw
    } else {
        (-wish.x).atan2(-wish.z)
    };
    ctl.cold_t = if aim.ads > 0.1 || intent.fire_held || intent.fire_pressed { 0.0 } else { ctl.cold_t + dt };
    let drawn = if old_strafe() {
        aim.yaw
    } else {
        let rate = if ctl.cold_t < 0.6 { co_motion::turn::AIMING_DEG_S } else { co_motion::turn::GIRDLE_DEG_S };
        ctl.drawn_aim.map_or(aim.yaw, |y| co_motion::track(y, aim.yaw, rate, dt))
    };
    ctl.drawn_aim = Some(drawn);
    let target_yaw = target_yaw + co_motion::ang_diff(drawn, aim.yaw);
    let dy = co_motion::ang_diff(target_yaw, k.body_yaw);
    let (dy, turn_rate) = match rolling {
        _ if flying.is_some() => (co_motion::ang_diff(flying.map_or(0.0, |f| (-f.dir.x).atan2(-f.dir.z)), k.body_yaw), 30.0),
        // He turns into the roll in the first 0.08 s and back to the aim when he is up.
        Some(r) if r.t < co_motion::roll::FREE_S => (co_motion::ang_diff((-r.dir.x).atan2(-r.dir.z), k.body_yaw), 40.0),
        _ => (dy, if k.stance == Stance::Prone { 3.0 } else { 12.0 }),
    };
    k.body_yaw += dy * (dt * turn_rate).min(1.0);
    tf.rotation = Quat::from_rotation_y(k.body_yaw);
    // Stealth: noise from gait (louder with load), visibility from stance and speed.
    let base_noise = match k.gait {
        Gait::Sneak => 0.05,
        Gait::Walk => 0.2,
        Gait::Run => 0.45,
        Gait::Sprint => 0.7,
        Gait::Landing => 0.6,
        _ => 0.0,
    };
    let stance_noise = match k.stance {
        Stance::Stand => 1.0,
        Stance::Crouch => 0.7,
        Stance::Prone => 0.5,
    };
    sig.noise = base_noise * stance_noise * (1.0 + 0.5 * prm.load) * if depth > 0.05 { 1.8 } else { 1.0 };
    tele.set("motion2.water_depth", depth as f64);
    let stance_vis = match k.stance {
        Stance::Stand => 1.0,
        Stance::Crouch => 0.55,
        Stance::Prone => 0.25,
    };
    sig.visibility = stance_vis * (0.6 + 0.4 * (k.velocity.length() / prm.top_sprint.max(1.0)).min(1.0)) * (1.0 + 0.15 * lo.bulk.clamp(0.0, 1.0));
    tele.set("motion.speed", Vec2::new(k.velocity.x, k.velocity.z).length() as f64);
    tele.set("motion.top_speed", top as f64);
    tele.set("motion.stance", k.stance as u8 as f64);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (times his feet left the ground, hardest landing in m/s, where he stands) after walking -Z from `from` for `seconds`.
    fn walk(boxes: &[co_core::Aabb], from: Vec3, seconds: f32, frame: f32, set: impl Fn(&mut PlayerIntent)) -> (u32, f32, Vec3) {
        let mut w = World::new();
        w.init_resource::<Time>();
        w.init_resource::<Events<SimEvent>>();
        w.init_resource::<Events<Launched>>();
        w.init_resource::<Telemetry>();
        w.insert_resource(SpawnPoints { player: from, player_yaw: 0.0, bots: vec![] });
        let mut ws = WorldSolids::default();
        ws.solids.extend(boxes.iter().map(|b| Solid { aabb: *b, material: co_core::MaterialId::Wood, chunk: u32::MAX, alive: true, entity: None, surface: co_core::Surface::Wood }));
        w.insert_resource(ws);
        let mut i = PlayerIntent { move_axis: Vec2::Y, ..default() };
        set(&mut i);
        w.insert_resource(i);
        let mut start = Schedule::default();
        start.add_systems(spawn_player);
        start.run(&mut w);
        let mut sys = Schedule::default();
        sys.add_systems(move_player);
        let (mut flights, mut hardest, mut was) = (0, 0.0f32, true);
        for _ in 0..(seconds / frame) as u32 {
            w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(frame));
            sys.run(&mut w);
            let k = w.query::<&Kinematics>().single(&w).unwrap();
            flights += (was && !k.grounded) as u32;
            was = k.grounded;
            hardest = hardest.max(k.landing_speed);
        }
        (flights, hardest, w.query_filtered::<&Transform, With<Player>>().single(&w).unwrap().translation)
    }

    /// Five treads of 0.4 m from a deck 2 m up, going down along -Z.
    fn stairs() -> Vec<co_core::Aabb> {
        let b = |z1: f32, z0: f32, h: f32| co_core::Aabb::new(Vec3::new(-1.5, 0.0, z0), Vec3::new(1.5, h, z1));
        let mut v = vec![b(4.0, 0.0, 2.0)];
        v.extend((1..5).map(|i| b(-0.4 * (i - 1) as f32, -0.4 * i as f32, 2.0 - 0.4 * i as f32)));
        v
    }

    #[test]
    fn he_walks_down_stairs_instead_of_falling_down_them() {
        for frame in [1.0 / 60.0, 0.12] {
            for (name, sprint, sneak) in [("sneak", false, true), ("run", false, false), ("sprint", true, false)] {
                let r = walk(&stairs(), Vec3::new(0.0, 2.0, 2.0), if sneak { 6.0 } else { 3.0 }, frame, |i| (i.sprint_held, i.sneak_held) = (sprint, sneak));
                println!("STAIRS {name} at {frame:.3} s: {} flights, hardest landing {:.1} m/s, ends {:.1}", r.0, r.1, r.2);
                assert!(r.0 == 0 && r.1 == 0.0 && r.2.y == 0.0 && r.2.z < -2.0, "{name}: {r:?}");
            }
        }
    }

    #[test]
    fn a_ledge_is_still_a_fall() {
        let deck = [co_core::Aabb::new(Vec3::new(-1.5, 0.0, 0.0), Vec3::new(1.5, 1.2, 4.0))];
        let r = walk(&deck, Vec3::new(0.0, 1.2, 2.0), 3.0, 1.0 / 60.0, |_| {});
        assert!(r.0 == 1 && (4.5..5.2).contains(&r.1) && r.2.y == 0.0, "{r:?}");
    }
}
