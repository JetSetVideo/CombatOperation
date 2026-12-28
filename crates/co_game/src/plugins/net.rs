//! NET lane (client side). Multiplayer over `co_net`:
//! * `--host PORT`: authoritative server inside this game. The local player is
//!   client 0 (net id 1, moved by MOTION, zero latency). Remote clients' inputs are
//!   simulated by `co_net::sim` and drive `RemotePlayer` actors (rigged + animated
//!   by the normal pipeline, not driven by AI: they carry no `Bot`). Their shots are
//!   validated with lag compensation (`HitboxHistoryRes` rewound by the client's
//!   measured latency, capped 200 ms, walls re-traced) and then fired as a normal
//!   `ShotFired` aimed at where the rewound hit part is NOW, so BALLISTICS applies
//!   the damage with armour/penetration and nothing is counted twice.
//! * `--join IP:PORT`: remote player. The local `Player` is predicted with
//!   `co_net::sim` and reconciled against the server (replay of unacked inputs);
//!   remote actors are interpolated 100 ms in the past.
//! * `--netsim LAT_MS,LOSS_PCT`: wraps this process' UDP link.
//! Telemetry: net_rtt_ms, net_bytes_per_tick_up/down, net_pred_error_cm,
//! net_rejected_inputs, net_us (own cost) + a few extras.
use crate::cli::Args;
use crate::state::*;
use bevy::prelude::*;
use co_core::{EntityId, GameEvent};
use co_net::lagcomp::{validate_shot, ShotVerdict, TickClock};
use co_net::link::{Link, LinkCfg, UdpLink};
use co_net::msg::{btn, q, ActorState, InputCmd, NetEvent, ProjState};
use co_net::{Client, Server, ServerCfg};
use std::collections::HashMap;

pub struct NetPlugin;

/// Marks an actor that a network peer controls. `net_id` = id on the wire.
#[derive(Component, Clone, Copy, Debug)]
pub struct RemotePlayer {
    pub net_id: u32,
}

/// Actor id offset for remote actors on a joining client (avoids clashing with the
/// local player's `EntityId(1)` in the local hit-box history).
pub const JOIN_ID_OFFSET: u32 = 1000;
/// Net id of the host's own player.
pub const HOST_PLAYER_NET_ID: u32 = 1;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum NetSet {
    /// Host: receive inputs, drive remote players (before MOTION/animation).
    Pre,
    /// Join: receive snapshots, predict + reconcile the local player, interpolate remotes.
    Post,
    /// Host: snapshots out (after damage).
    Send,
}

enum Mode {
    Host { server: Box<Server>, link: UdpLink, clock: TickClock, ents: HashMap<u32, Entity> },
    Join { client: Box<Client>, link: UdpLink, ents: HashMap<u32, Entity> },
}

#[derive(Resource)]
struct Net {
    mode: Mode,
    t0: std::time::Instant,
    solids: Vec<co_core::Aabb>,
    solids_len: usize,
    solids_alive: usize,
    log_at: f64,
}

impl Net {
    fn now(&self) -> f64 {
        self.t0.elapsed().as_secs_f64()
    }
}

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        let args = app.world().resource::<Args>().clone();
        let cfg = args.netsim.map(|(lat, loss)| LinkCfg { latency: lat as f64 / 1000.0, jitter: lat as f64 / 10000.0, loss: loss / 100.0, dup: 0.0 });
        let mode = if let Some(port) = args.host {
            let mut link = match UdpLink::bind(port) {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("[net] cannot bind UDP {port}: {e}");
                    return;
                }
            };
            if let Some(c) = cfg {
                link = link.with_netsim(c, args.seed);
            }
            println!("[net] hosting on UDP {port} (netsim {:?})", args.netsim);
            Mode::Host { server: Box::new(Server::new(ServerCfg::default(), args.seed ^ 0x5EED)), link, clock: TickClock::default(), ents: HashMap::new() }
        } else if let Some(j) = &args.join {
            let addr = match j.parse() {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("[net] bad --join {j}: {e}");
                    return;
                }
            };
            let mut link = match UdpLink::connect(addr) {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("[net] cannot open UDP: {e}");
                    return;
                }
            };
            if let Some(c) = cfg {
                link = link.with_netsim(c, args.seed);
            }
            println!("[net] joining {addr} (netsim {:?})", args.netsim);
            let nonce = (std::process::id() as u64 ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64)) as u32;
            Mode::Join { client: Box::new(Client::new(nonce | 1)), link, ents: HashMap::new() }
        } else {
            return;
        };
        app.insert_resource(Net { mode, t0: std::time::Instant::now(), solids: Vec::new(), solids_len: usize::MAX, solids_alive: 0, log_at: 0.0 })
            .configure_sets(Update, (NetSet::Pre.after(CoSet::Script).before(CoSet::Movement), NetSet::Post.after(CoSet::Movement).before(CoSet::Animation), NetSet::Send.after(CoSet::Damage).before(CoSet::Destruction)))
            .add_systems(Update, host_pre.in_set(NetSet::Pre))
            .add_systems(Update, join_post.in_set(NetSet::Post))
            .add_systems(Update, host_send.in_set(NetSet::Send));
    }
}

fn refresh_solids(net: &mut Net, solids: &WorldSolids) {
    let alive = solids.solids.iter().filter(|s| s.alive).count();
    if solids.solids.len() != net.solids_len || alive != net.solids_alive {
        net.solids.clear();
        net.solids.extend(solids.solids.iter().filter(|s| s.alive).map(|s| s.aabb));
        net.solids_len = solids.solids.len();
        net.solids_alive = alive;
    }
}

fn stance_of(s: u8) -> Stance {
    match s {
        1 => Stance::Crouch,
        2 => Stance::Prone,
        _ => Stance::Stand,
    }
}

fn stance_u8(s: Stance) -> u8 {
    match s {
        Stance::Stand => 0,
        Stance::Crouch => 1,
        Stance::Prone => 2,
    }
}

fn gait_of(g: u8) -> Gait {
    match g {
        1 => Gait::Sneak,
        2 => Gait::Walk,
        3 => Gait::Run,
        4 => Gait::Sprint,
        5 => Gait::Airborne,
        6 => Gait::Landing,
        _ => Gait::Idle,
    }
}

fn gait_u8(g: Gait) -> u8 {
    match g {
        Gait::Idle => 0,
        Gait::Sneak => 1,
        Gait::Walk => 2,
        Gait::Run => 3,
        Gait::Sprint => 4,
        Gait::Airborne => 5,
        Gait::Landing => 6,
    }
}

fn spawn_remote(commands: &mut Commands, actor_id: u32, net_id: u32, team: u8, pos: Vec3, yaw: f32) -> Entity {
    // Loud, team-free colours so a peer never reads as a bot: 1 orange (host), 2 red, 3 magenta, 4 cyan.
    let outfit = [Color::srgb(0.10, 0.75, 0.80), Color::srgb(0.95, 0.50, 0.08), Color::srgb(0.85, 0.08, 0.08), Color::srgb(0.80, 0.10, 0.70)][net_id as usize % 4];
    let rig = NeedsRig { outfit, ..default() };
    let props = co_body::Archetype::derive(rig.height, rig.build, actor_id, true).2;
    commands
        .spawn((
            Name::new(format!("RemotePlayer{net_id}")),
            RemotePlayer { net_id },
            Actor { id: EntityId(actor_id), team },
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
            Kinematics { body_yaw: yaw, grounded: true, foot_contact: 1.0, balance: 1.0, ..default() },
            AimState { yaw, ..default() },
            Health::default(),
            Stress::default(),
            LoadoutView::default(),
            StealthSignature { visibility: 1.0, ..default() },
            ProportionsC(props),
            // GEAR draws this weapon in the hands (same seeding rule AI2 uses for bots).
            WeaponGrip { name: "9mm compact SMG".into(), held: true, ..default() },
            rig,
        ))
        .id()
}

fn actor_state(id: u32, team: u8, tf: &Transform, k: &Kinematics, aim: Option<&AimState>, hp: Option<&Health>) -> ActorState {
    let p = tf.translation;
    ActorState {
        id,
        team,
        pos: [q::pos(p.x), q::pos(p.y), q::pos(p.z)],
        vel: [q::vel(k.velocity.x), q::vel(k.velocity.y), q::vel(k.velocity.z)],
        yaw: q::yaw(aim.map_or(k.body_yaw, |a| a.yaw)),
        pitch: q::pitch(aim.map_or(0.0, |a| a.pitch)),
        stance: stance_u8(k.stance),
        gait: gait_u8(k.gait),
        hp: q::hp(hp.map_or(100.0, |h| h.hp)),
        alive: hp.is_none_or(|h| h.alive),
        grounded: k.grounded,
    }
}

// ------------------------------------------------------------------ host
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn host_pre(
    mut commands: Commands,
    mut net: ResMut<Net>,
    solids: Res<WorldSolids>,
    spawns: Res<SpawnPoints>,
    hist: Res<HitboxHistoryRes>,
    mut remotes: Query<(&RemotePlayer, &mut Transform, &mut Kinematics, &mut AimState), Without<Player>>,
    mut events: EventWriter<SimEvent>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    refresh_solids(&mut net, &solids);
    let now = net.now();
    let net = &mut *net;
    let Mode::Host { server, link, clock, ents } = &mut net.mode else { return };
    server.spawn = spawns.player;
    server.spawn_yaw = spawns.player_yaw;
    while let Some((from, data)) = link.recv() {
        server.handle(from, &data, now, &net.solids);
    }
    // spawn / despawn remote actors
    for c in &server.conns {
        if !ents.contains_key(&c.actor) {
            let e = spawn_remote(&mut commands, c.actor, c.actor, c.team, c.sim.pos, c.sim.yaw);
            ents.insert(c.actor, e);
            println!("[net] client {} joined from {} -> RemotePlayer{}", c.actor, c.addr, c.actor);
        }
    }
    ents.retain(|id, e| {
        let keep = server.conns.iter().any(|c| c.actor == *id);
        if !keep {
            commands.entity(*e).despawn();
        }
        keep
    });
    // authoritative movement from the server sim
    for (rp, mut tf, mut k, mut aim) in &mut remotes {
        let Some(c) = server.conn(rp.net_id) else { continue };
        let s = &c.sim;
        tf.translation = s.pos;
        k.velocity = s.vel;
        k.grounded = s.grounded;
        k.stance = stance_of(s.stance);
        k.gait = gait_of(s.gait);
        let speed = Vec2::new(s.vel.x, s.vel.z).length();
        let want = if speed > 0.3 && s.stance != 2 { (-s.vel.x).atan2(-s.vel.z) } else { s.yaw };
        let d = co_motion::ang_diff(want, k.body_yaw);
        k.body_yaw += d * 0.25;
        tf.rotation = Quat::from_rotation_y(k.body_yaw);
        aim.yaw = s.yaw;
        aim.pitch = s.pitch;
    }
    // remote shots: lag-compensated validation, then a normal ShotFired
    let latest = hist.tick.wrapping_sub(1);
    clock.record(latest, now);
    for shot in std::mem::take(&mut server.shots) {
        let tick = clock.tick_at(shot.time - shot.rewind).unwrap_or(latest);
        let verdict = validate_shot(&hist.history, tick, shot.origin, shot.dir, &net.solids, EntityId(shot.shooter));
        let mut dir = shot.dir;
        match verdict {
            ShotVerdict::Hit { victim, part, .. } => {
                tel.add("net_lagcomp_hits", 1.0);
                tel.set("net_lagcomp_rewind_ms", shot.rewind * 1000.0);
                // aim the real projectile at where that part is now (if still visible)
                if let Some(now_frame) = hist.history.latest() {
                    if let Some(a) = now_frame.actors.iter().find(|a| a.id == victim) {
                        if let Some((_, cap)) = now_frame.parts[a.start as usize..a.end as usize].iter().find(|(bp, _)| *bp == part) {
                            let to = (cap.a + cap.b) * 0.5 - shot.origin;
                            let len = to.length();
                            let ray = co_core::Ray::new(shot.origin, to / len.max(1e-3));
                            if len > 0.1 && co_net::lagcomp::first_solid(&net.solids, &ray, len).is_none() {
                                dir = to / len;
                            }
                        }
                    }
                }
            }
            ShotVerdict::Wall { .. } => tel.add("net_lagcomp_walls", 1.0),
            ShotVerdict::Miss => tel.add("net_lagcomp_misses", 1.0),
        }
        // muzzle slightly in front of the eye so the shooter's own capsules are not in the way
        let origin = shot.origin + shot.dir * 0.4;
        events.write(SimEvent(GameEvent::ShotFired { shooter: EntityId(shot.shooter), origin, dir, caliber: co_core::Caliber::Para9, suppressed: false }));
    }
    tel.set("net_us", t0.elapsed().as_secs_f64() * 1e6);
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn host_send(
    mut net: ResMut<Net>,
    player: Query<(&Actor, &Transform, &Kinematics, &AimState, &Health), With<Player>>,
    bots: Query<(&Actor, &Transform, &Kinematics, Option<&AimState>, Option<&Health>), With<Bot>>,
    remotes: Query<(&RemotePlayer, &Health)>,
    projectiles: Res<ProjectileView>,
    mut sim_events: EventReader<SimEvent>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let now = net.now();
    let net = &mut *net;
    let Mode::Host { server, link, .. } = &mut net.mode else { return };
    for e in sim_events.read() {
        match &e.0 {
            GameEvent::ShotFired { shooter, origin, dir, .. } => server.push_event(
                NetEvent::Shot { shooter: shooter.0, origin: [q::pos(origin.x), q::pos(origin.y), q::pos(origin.z)], dir: [q::unit(dir.x), q::unit(dir.y), q::unit(dir.z)] },
                now,
            ),
            GameEvent::BodyHit { victim, shooter, part, damage, .. } => server.push_event(NetEvent::Hit { victim: victim.0, shooter: shooter.0, part: part.index() as u8, dmg: damage.clamp(0.0, 255.0) as u8 }, now),
            GameEvent::Killed { victim, killer, part } => server.push_event(NetEvent::Killed { victim: victim.0, killer: killer.0, part: part.index() as u8 }, now),
            _ => {}
        }
    }
    let mut actors: Vec<ActorState> = Vec::with_capacity(32);
    if let Ok((_, tf, k, aim, hp)) = player.single() {
        actors.push(actor_state(HOST_PLAYER_NET_ID, 0, tf, k, Some(aim), Some(hp)));
    }
    for (a, tf, k, aim, hp) in &bots {
        actors.push(actor_state(a.id.0, a.team.max(1), tf, k, aim, hp));
    }
    for (rp, hp) in &remotes {
        // movement fields come from the server sim; only health is ours
        actors.push(ActorState { id: rp.net_id, hp: q::hp(hp.hp), alive: hp.alive, ..Default::default() });
    }
    let projs: Vec<ProjState> = projectiles
        .list
        .iter()
        .filter(|p| p.alive)
        .map(|p| ProjState { id: p.id, pos: [q::pos(p.pos.x), q::pos(p.pos.y), q::pos(p.pos.z)], vel: [(p.vel.x * 10.0) as i16, (p.vel.y * 10.0) as i16, (p.vel.z * 10.0) as i16] })
        .collect();
    let sent = server.snapshot(now, &actors, &projs, &net.solids);
    for (to, b) in server.outbox.drain(..) {
        link.send(Some(to), &b);
    }
    link.pump();
    if sent {
        tel.set("net_bytes_per_tick_down", server.stats.snapshot_bytes_last as f64);
    }
    let n = server.conns.len();
    tel.set("net_clients", n as f64);
    tel.set("net_rejected_inputs", server.stats.rejected_inputs as f64);
    tel.set("net_forged_packets", server.stats.forged as f64);
    tel.set("net_bad_packets", server.stats.bad_packets as f64);
    if n > 0 {
        tel.set("net_rtt_ms", server.conns.iter().map(|c| c.ack.rtt).sum::<f64>() / n as f64 * 1000.0);
        let up: u64 = server.conns.iter().map(|c| c.bytes_up).sum();
        let secs = server.conns.iter().map(|c| c.sim_time).sum::<f64>().max(1e-3);
        tel.set("net_bytes_per_sec_up", up as f64 / secs);
        tel.set("net_bytes_per_tick_up", up as f64 / secs / server.cfg.snapshot_hz);
    }
    tel.set("net_snapshot_tick", server.tick as f64);
    tel.add("net_us", t0.elapsed().as_secs_f64() * 1e6);
    if now - net.log_at > 2.0 {
        net.log_at = now;
        if let Some(c) = server.conns.first() {
            println!("[net] host t={now:.1}s clients={n} rtt={:.0}ms snapshot={}B rejected={} pos(client {})={:?}", c.ack.rtt * 1000.0, server.stats.snapshot_bytes_last, server.stats.rejected_inputs, c.actor, c.sim.pos);
        }
    }
}

// ------------------------------------------------------------------ join
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn join_post(
    mut commands: Commands,
    mut net: ResMut<Net>,
    time: Res<Time>,
    solids: Res<WorldSolids>,
    intent: Res<PlayerIntent>,
    mut player: Query<(&mut Transform, &mut Kinematics, &AimState), (With<Player>, Without<RemotePlayer>)>,
    mut remotes: Query<(&RemotePlayer, &mut Transform, &mut Kinematics, &mut AimState, &mut Health, Option<&HitboxSet>), Without<Player>>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    refresh_solids(&mut net, &solids);
    let now = net.now();
    let dt = time.delta_secs().clamp(1e-4, 0.05);
    // Third-person parallax: the server shoots from the character's EYE, so send the
    // eye -> (what the reticle is over) direction, not the over-the-shoulder camera's.
    let reticle_point = cam.single().ok().map(|c| {
        let o = c.translation();
        let f = c.forward().as_vec3();
        let ray = co_core::Ray::new(o, f);
        let mut best = co_net::lagcomp::first_solid(&net.solids, &ray, 300.0).unwrap_or(300.0);
        for (.., hb) in remotes.iter() {
            for (_, capsule) in hb.map_or(&[][..], |h| &h.parts[..]) {
                if let Some(h) = capsule.ray(&ray, best) {
                    if h.t_enter > 0.5 && h.t_enter < best {
                        best = h.t_enter;
                    }
                }
            }
        }
        o + f * best
    });
    let net = &mut *net;
    let Mode::Join { client, link, ents } = &mut net.mode else { return };
    while let Some((_, data)) = link.recv() {
        client.handle(&data, now, &net.solids);
    }
    client.update(now);
    if let Ok((mut tf, mut k, aim)) = player.single_mut() {
        let mut b = 0u16;
        for (on, bit) in [
            // a click shorter than one frame only sets fire_pressed (co_input keeps sub-frame taps)
            (intent.fire_held || intent.fire_pressed, btn::FIRE),
            (intent.aim_held, btn::AIM),
            (intent.sprint_held, btn::SPRINT),
            (intent.sneak_held, btn::SNEAK),
            (intent.crouch_toggle, btn::CROUCH_TOGGLE),
            (intent.prone_toggle, btn::PRONE_TOGGLE),
            (intent.jump_pressed, btn::JUMP),
            (intent.reload_pressed, btn::RELOAD),
            (intent.interact_pressed, btn::INTERACT),
            (intent.weapon_cycle > 0, btn::CYCLE_NEXT),
            (intent.weapon_cycle < 0, btn::CYCLE_PREV),
        ] {
            if on {
                b |= bit;
            }
        }
        let (mut yaw, mut pitch) = (aim.yaw, aim.pitch);
        if let Some(p) = reticle_point {
            let d = p - client.pred.eye();
            let len = d.length();
            if len > 1.0 {
                yaw = (-d.x).atan2(-d.z);
                pitch = (d.y / len).asin();
            }
        }
        let cmd = InputCmd { seq: 0, dt: q::dt(dt), move_x: q::axis(intent.move_axis.x), move_y: q::axis(intent.move_axis.y), yaw: q::yaw(yaw), pitch: q::pitch(pitch), buttons: b, slot: intent.weapon_slot.unwrap_or(0xff), view_ms: 0 };
        if client.input_frame(cmd, time.delta_secs(), now, &net.solids).is_some() {
            // server-authoritative prediction replaces MOTION's local integration
            tf.translation = client.render_pos(dt);
            k.velocity = client.pred.vel;
            k.grounded = client.pred.grounded;
            k.stance = stance_of(client.pred.stance);
        }
    }
    for b in client.outbox.drain(..) {
        link.send(None, &b);
    }
    link.pump();
    // remote actors (other players; bots stay local on each machine this wave)
    let mine = client.actor;
    let ids: Vec<u32> = client.remote_ids().into_iter().filter(|&id| Some(id) != mine && id < 100).collect();
    for &id in &ids {
        if !ents.contains_key(&id) {
            if let Some(v) = client.interpolate(id, now) {
                let e = spawn_remote(&mut commands, JOIN_ID_OFFSET + id, id, v.team, v.pos, v.yaw);
                ents.insert(id, e);
                println!("[net] remote actor {id} appeared at {:?}", v.pos);
            }
        }
    }
    ents.retain(|id, e| {
        let keep = ids.contains(id);
        if !keep {
            commands.entity(*e).despawn();
        }
        keep
    });
    for (rp, mut tf, mut k, mut aim, mut hp, _) in &mut remotes {
        let Some(v) = client.interpolate(rp.net_id, now) else { continue };
        tf.translation = v.pos;
        k.velocity = v.vel;
        k.grounded = v.grounded;
        k.stance = stance_of(v.stance);
        k.gait = gait_of(v.gait);
        let speed = Vec2::new(v.vel.x, v.vel.z).length();
        let want = if speed > 0.3 && v.stance != 2 { (-v.vel.x).atan2(-v.vel.z) } else { v.yaw };
        k.body_yaw += co_motion::ang_diff(want, k.body_yaw) * 0.25;
        tf.rotation = Quat::from_rotation_y(k.body_yaw);
        aim.yaw = v.yaw;
        aim.pitch = v.pitch;
        hp.hp = v.hp;
        hp.alive = v.alive;
    }
    let events = std::mem::take(&mut client.new_events);
    tel.add("net_events_rx", events.len() as f64);
    let st = client.stats;
    tel.set("net_rtt_ms", client.ack.rtt * 1000.0);
    tel.set("net_bytes_per_tick_up", st.last_packet_bytes_up as f64);
    tel.set("net_bytes_per_tick_down", st.last_snapshot_bytes as f64);
    tel.set("net_pred_error_cm", st.pred_error as f64 * 100.0);
    tel.set("net_pred_error_max_cm", st.pred_error_max as f64 * 100.0);
    tel.set("net_pred_error_mean_cm", if st.reconciliations > 0 { st.pred_error_sum / st.reconciliations as f64 * 100.0 } else { 0.0 });
    tel.set("net_snapshots", st.snapshots as f64);
    tel.set("net_reconciliations", st.reconciliations as f64);
    tel.set("net_pending_inputs", client.pending.len() as f64);
    tel.set("net_reconnects", client.reconnects as f64);
    tel.set("net_decode_errors", st.decode_errors as f64);
    tel.set("net_remote_actors", ids.len() as f64);
    tel.set("net_connected", client.connected() as u8 as f64);
    tel.set("net_rejected_inputs", 0.0);
    tel.set("net_us", t0.elapsed().as_secs_f64() * 1e6);
    if now - net.log_at > 2.0 {
        net.log_at = now;
        println!("[net] join t={now:.1}s actor={:?} snaps={} rtt={:.0}ms pred_err={:.2}cm (max {:.2}) remotes={ids:?} pos={:?}", client.actor, st.snapshots, client.ack.rtt * 1000.0, st.pred_error * 100.0, st.pred_error_max * 100.0, client.pred.pos);
    }
}
