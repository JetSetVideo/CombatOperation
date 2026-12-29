//! The rules: one press starts an act, the clock runs, the result is written once. Runs after the tag is picked.
use super::find::*;
use super::*;
use co_core::{events::NoiseKind, BodyPart, EntityId, GameEvent};
use co_input::context::Strike;

/// All the ways out of here.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Out<'w> {
    cond: EventWriter<'w, ConditionRequest>,
    kick: EventWriter<'w, KickHit>,
    bus: EventWriter<'w, SimEvent>,
    cue: EventWriter<'w, SoundCue>,
    tel: ResMut<'w, Telemetry>,
}

impl Out<'_> {
    fn ask(&mut self, victim: EntityId, kind: CondKind, by: EntityId) {
        self.cond.write(ConditionRequest { victim, kind, seconds: 0.0, by: Some(by) });
    }
}

/// Hands busy: what the player may still do. The camera always stays his.
fn limit(i: &mut PlayerIntent, holding: bool) {
    (i.sprint_held, i.jump_pressed, i.crouch_toggle, i.prone_toggle, i.reload_pressed) = (false, false, false, false, false);
    if holding {
        i.move_axis = i.move_axis.clamp_length_max(HOLD_AXIS);
    } else {
        i.move_axis = Vec2::ZERO;
        (i.fire_held, i.fire_pressed, i.aim_held, i.weapon_slot, i.weapon_cycle, i.lean) = (false, false, false, None, 0, 0.0);
    }
}

type Men<'w, 's, 'a> = Query<'w, 's, (Man<'a>, Option<&'a Puppet>), (With<Bot>, Without<Player>)>;

/// A blast took him out of the agent's hands. The string goes, unless MOTION has already put its own in its place: `brain` skips
/// every `Puppet`, and one that nobody takes off leaves him frozen for ever.
fn blown_away(men: &Men, m: Entity, commands: &mut Commands, tel: &mut Telemetry) -> bool {
    let Ok((man, string)) = men.get(m) else { return false };
    let away = man.5.is_some_and(|c| c.kind == CondKind::Thrown);
    if away {
        if string.is_some_and(|p| p.by == PuppetBy::Hostage) {
            commands.entity(m).remove::<Puppet>();
        }
        tel.add("arms6_blown_away", 1.0);
    }
    away
}

/// Free floor between his feet and what lies there; < 0 = he stands in it.
pub fn gap(hb: &HitboxSet, feet: Vec3) -> f32 {
    let at = feet.with_y(0.0);
    let low = hb.parts.iter().filter(|p| p.1.a.y.min(p.1.b.y) - p.1.radius < feet.y + 0.35);
    low.map(|(_, c)| {
        let (a, ab) = (c.a.with_y(0.0), (c.b - c.a).with_y(0.0));
        let u = if ab.length_squared() < 1e-6 { 0.0 } else { ((at - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) };
        (a + ab * u).distance(at) - c.radius
    })
    .fold(f32::INFINITY, f32::min)
}

/// Half a pace to where most floor is free of him (of eight ways, the straight one back a little preferred), never into a wall or
/// over an edge.
fn way_out(solids: &WorldSolids, hb: &HitboxSet, feet: Vec3, back: Vec3) -> Option<Vec3> {
    let free = |p: Vec3| !blocked(solids, p) && (solids.ground_height(p.x, p.z, feet.y + 0.3) - feet.y).abs() < 0.2;
    let score = |d: &Vec3| gap(hb, feet + *d * 0.45) + 0.04 * d.dot(back);
    (0..8).map(|i| Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_4) * back).filter(|d| free(feet + *d * 0.45)).max_by(|a, b| score(a).total_cmp(&score(b)))
}

pub fn run(
    mut commands: Commands,
    time: Res<Time>,
    ctx: Res<ContextAction>,
    level: Res<LevelDefC>,
    mut act: ResMut<Acting>,
    mut intent: ResMut<PlayerIntent>,
    mut things: Query<(&mut InteractiveC, &GlobalTransform)>,
    player: Query<(&Actor, &Transform, &Kinematics, &Health, &super::super::combat::Weapons, Option<&ConditionC>, &AimState), With<Player>>,
    solids: Res<WorldSolids>,
    men: Men,
    mut o: Out,
) {
    let dt = time.delta_secs();
    let Ok((me, tf, k, my_hp, guns, mine, aim)) = player.single() else { return };
    let act = &mut *act;
    let hurt = std::mem::take(&mut act.hurt);
    let one_hand = |s: usize| guns.loadout.slots.get(s).is_some_and(|d| !d.is_long_gun() && d.throwable.is_none());
    if w6_off("E1") || dt <= 0.0 {
        return;
    }
    // Dead, or off his feet himself: whoever he had hold of is free.
    if !my_hp.alive || mine.is_some_and(|c| c.kind >= CondKind::Down) {
        if let Some(m) = act.hold.take().map(|h| h.man).or(act.run.take().and_then(|r| r.man)) {
            commands.entity(m).remove::<Puppet>();
            if let Ok(((_, a, ..), _)) = men.get(m) {
                o.ask(a.id, CondKind::Fine, me.id);
            }
        }
        return;
    }
    act.rest = (act.rest - dt).max(0.0);
    act.tired.iter_mut().for_each(|x| x.2 += dt);
    act.tired.retain(|x| x.2 < REST_S);
    // ---- a running act
    if let Some(mut r) = act.run {
        let work = matches!(r.act, Act::RopeCut | Act::Defuse);
        let before = r.t;
        r.t += dt;
        if work {
            // One press, then stay. Leaving, firing or a second press stops it; the work done is kept.
            let quit = intent.move_axis.length() > 0.3 || intent.fire_pressed || ctx.hand_pressed;
            if hurt {
                r.t = (r.t - 0.5).max(r.work().0.min(r.t));
                o.tel.add("arms6_work_hurt", 1.0);
            }
            let (to, done) = (r.work().1, r.work_done());
            o.tel.set("arms6_work_s", done as f64);
            if r.t >= to && before < to {
                if let Some((mut it, _)) = things.iter_mut().find(|t| Target::Interactive(t.0.id) == r.target) {
                    it.on = false;
                }
                act.kept.retain(|x| x.0 != r.target);
                o.tel.add(if r.act == Act::Defuse { "arms6_defused" } else { "arms6_ropes_cut" }, 1.0);
            } else if quit && r.t < to {
                act.kept.retain(|x| x.0 != r.target);
                act.kept.push((r.target, done));
                o.tel.add("arms6_work_stopped", 1.0);
                act.run = None;
                return;
            }
        }
        limit(&mut intent, false);
        if let Some(m) = r.man {
            let Ok(((_, a, _, h, ..), _)) = men.get(m) else {
                act.run = None;
                return;
            };
            let id = a.id;
            if !h.alive {
                // Somebody shot him first.
                commands.entity(m).remove::<Puppet>();
                act.run = None;
                return;
            }
            if blown_away(&men, m, &mut commands, &mut o.tel) {
                act.run = None;
                return;
            }
            let strike = if r.act == Act::KillSleeper { pair::SLEEPER_STRIKE } else { pair::KILL_STRIKE };
            if r.act != Act::Grab && before < strike && r.t >= strike {
                o.bus.write(SimEvent(GameEvent::Noise { pos: tf.translation + Vec3::Y, loudness: KNIFE_LOUD, kind: NoiseKind::Impact, source: me.id }));
            }
            if r.t >= r.total() {
                if r.act == Act::Grab {
                    let rank = men.get(m).ok().and_then(|x| x.0 .6).map_or(level.0.as_ref().and_then(|l| l.bots.get(id.0.checked_sub(100)? as usize)).map_or(co_core::Rank::Regular, |b| b.rank), |r| r.0);
                    act.hold = Some(Hold { man: m, left: act.tired.iter().find(|x| x.0 == id).map_or(hold_s(rank), |x| x.1), mercy: r.mercy, last: None, speed: 0.0 });
                    o.tel.add("arms6_grabs", 1.0);
                } else {
                    // Never a `BodyHit`: that would wake the block (CRITIC-13). The body goes limp where the arm let it down.
                    act.dead = Some(m);
                    act.clear_of = Some((m, 0.0));
                    commands.entity(m).remove::<Puppet>();
                    o.bus.write(SimEvent(GameEvent::Killed { victim: id, killer: me.id, part: BodyPart::MiddleBack }));
                    // Finger on the lips. Only the page hears it.
                    o.cue.write(SoundCue { cue: co_core::CueId::Hush, pos: tf.translation + Vec3::Y * 1.7, normal: None, vel: Vec3::ZERO, loud: 0.0, dur_s: 0.0, surface: co_core::Surface::Stone, source: me.id, hold: None });
                    o.tel.add("arms6_knife_kills", 1.0);
                }
            }
        }
        act.run = (r.t < r.total()).then_some(r);
        return;
    }
    // ---- holding a man
    let strike = ctx.strike_pressed && ctx.tag.is_some_and(|t| t.strike == Strike::Knife);
    if let Some(mut h) = act.hold.take() {
        let Ok(((_, a, t, his, ..), _)) = men.get(h.man) else { return };
        let (id, his_at) = (a.id, t.translation);
        if !his.alive {
            commands.entity(h.man).remove::<Puppet>();
            o.tel.add("arms6_shield_died", 1.0);
            return;
        }
        if blown_away(&men, h.man, &mut commands, &mut o.tel) {
            return;
        }
        if men.get(h.man).is_ok_and(|m| m.0 .5.is_some_and(|c| c.kind > CondKind::Held)) {
            // Asleep: the arm lets him go, `darts::sleep` has him and frees him when he wakes.
            return;
        }
        h.left -= dt;
        o.tel.set("arms6_hold_left_s", h.left.max(0.0) as f64);
        o.tel.set("arms6_hold_speed", h.speed as f64);
        if ctx.hand_pressed || h.left <= 0.0 {
            act.tired.retain(|x| x.0 != id);
            act.tired.push((id, h.left.max(0.0), 0.0));
            act.rest = EMPTY_HANDS_S;
            commands.entity(h.man).remove::<Puppet>();
            // He tore himself loose, or the agent let him go: a prisoner's thanks depend on it (BRAIN).
            o.ask(id, CondKind::Fine, if h.left <= 0.0 && !ctx.hand_pressed { id } else { me.id });
            // The shove: he staggers and knows where the agent is (BRAIN's kick reaction, small impulse).
            o.kick.write(KickHit { by: me.id, target: KickTarget::Actor(id), pos: his_at + Vec3::Y, dir: yaw_fwd(k.body_yaw), impulse: SHOVE_NS });
            o.tel.add(if h.left <= 0.0 { "arms6_broke_free" } else { "arms6_let_go" }, 1.0);
            return;
        }
        if strike {
            // The arm is already round him: the act starts at the grip.
            let at = pair::KILL_GRIP;
            act.run = Some(Run { act: Act::Kill, t: at, t0: at, man: Some(h.man), from: tf.translation, from_yaw: k.body_yaw, root: tf.translation, yaw: k.body_yaw, man_from: his_at, man_yaw: k.body_yaw, ..Run::new(ctx.tag.map_or(Target::Actor(id.0), |t| t.target)) });
            limit(&mut intent, false);
            return;
        }
        limit(&mut intent, true);
        if intent.weapon_slot.is_some_and(|s| !one_hand(s as usize)) {
            intent.weapon_slot = None;
        }
        intent.weapon_cycle = 0;
        act.hold = Some(h);
        return;
    }
    // ---- out of the man at his feet, as long as the player has no way of his own
    if let Some((m, t)) = act.clear_of.take().filter(|c| c.1 < CLEAR_S && intent.move_axis.length() < 0.3) {
        if let Some(hb) = men.get(m).ok().and_then(|x| x.0 .7) {
            let gap = gap(hb, tf.translation);
            o.tel.set("arms6_feet_gap_cm", (gap * 100.0) as f64);
            if gap < CLEAR_M {
                if let Some(to) = way_out(&solids, hb, tf.translation, -yaw_fwd(k.body_yaw)) {
                    let f = yaw_fwd(aim.yaw);
                    intent.move_axis = Vec2::new(to.dot(Vec3::new(-f.z, 0.0, f.x)), to.dot(f));
                    (intent.sneak_held, intent.sprint_held) = (true, false);
                }
            }
            act.clear_of = Some((m, t + dt));
        }
    }
    // ---- a new press
    let Some(tag) = ctx.tag else { return };
    let mut r = Run { from: tf.translation, from_yaw: k.body_yaw, ..Run::new(tag.target) };
    match (tag.target, tag.hand) {
        (Target::Actor(id), hand) if strike || ctx.hand_pressed && matches!(hand, Hand::Grab | Hand::GrabFront | Hand::GrabAlive) => {
            let Some(((e, a, t, _, _, c, _, hb), _)) = men.iter().find(|m| m.0 .1.id.0 == id) else { return };
            let kind = c.map_or(CondKind::Fine, |c| c.kind);
            let (his, (yaw, _, _)) = (t.translation, t.rotation.to_euler(EulerRot::YXZ));
            let to = (his - tf.translation).with_y(0.0);
            let rear = to.normalize_or_zero().dot(yaw_fwd(yaw)) >= 0.5;
            (r.man, r.man_from, r.man_yaw, r.mercy) = (Some(e), his, yaw, kind == CondKind::Surrendered);
            if strike && kind == CondKind::Asleep {
                r.act = Act::KillSleeper;
                r.point = hb.and_then(|h| h.parts.iter().find(|p| p.0 == BodyPart::Chest)).map_or(his + Vec3::Y * 0.2, |p| (p.1.a + p.1.b) * 0.5);
                r.stand_at(tf.translation);
            } else {
                r.act = if strike { Act::Kill } else { Act::Grab };
                r.yaw = if rear { yaw } else { (-to.x).atan2(-to.z) };
                r.root = if rear { his - yaw_fwd(yaw) * pair::KILL_AHEAD } else { tf.translation };
                commands.entity(e).insert(Puppet { by: PuppetBy::Hostage });
                o.ask(a.id, CondKind::Held, me.id);
                if !strike && !one_hand(guns.loadout.active) {
                    intent.weapon_slot = (0..guns.loadout.slots.len()).find(|s| one_hand(*s)).map(|s| s as u8);
                }
            }
            o.tel.add("arms6_acts", 1.0);
        }
        (Target::Interactive(_), Hand::CutRope | Hand::Defuse) if ctx.hand_pressed => {
            r.act = if tag.hand == Hand::Defuse { Act::Defuse } else { Act::RopeCut };
            r.point = tag.pos;
            r.done = act.kept.iter().find(|x| x.0 == tag.target).map_or(0.0, |x| x.1);
            // Kept work shortens the clock: the pose picks up where the hands were.
            r.t0 = if r.act == Act::RopeCut { r.done } else { 0.0 };
            r.t = r.t0;
            r.stand_at(tf.translation);
            o.tel.add("arms6_acts", 1.0);
        }
        _ => return,
    }
    let slot = intent.weapon_slot;
    limit(&mut intent, false);
    intent.weapon_slot = slot;
    act.run = Some(r);
}

/// The one write of `Health` for a knife kill (its own system: `run` reads every man's health).
pub fn finish(mut act: ResMut<Acting>, mut hp: Query<&mut Health, With<Bot>>) {
    if let Some(mut h) = act.dead.take().and_then(|m| hp.get_mut(m).ok()) {
        (h.hp, h.alive) = (0.0, false);
    }
}

/// Was the player hit since last frame? (Its own system: `run` writes the same bus.)
pub fn hurt(mut act: ResMut<Acting>, mut hits: EventReader<SimEvent>, player: Query<&Actor, With<Player>>) {
    if let Ok(me) = player.single() {
        act.hurt |= hits.read().any(|e| matches!(e.0, GameEvent::BodyHit { victim, .. } if victim == me.id));
    }
}
