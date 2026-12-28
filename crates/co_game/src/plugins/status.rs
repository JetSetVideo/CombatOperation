//! Wave 6, lane ARMS: the ONE writer of `ConditionC` (gate 6.0 lands the clock and the priority; the effects come with the
//! rows that need them; row E5 = stun). Requests come in as `ConditionRequest`; death comes from `Health`.
//! QA: `CO_W6_CONDITION=<stunned|down|surrendered|held|asleep|thrown>@<s>[,<seconds>]` asks for it at sim time <s> on the bot
//! nearest the agent (`asleep`: on the bot with the closest colleague, so that somebody can find him); from `held` upwards he also becomes a `Puppet`, as the real drivers will do. Telemetry `w6_cond_<kind>` = live count, `w6_cond_changes`.
use crate::state::*;
use bevy::prelude::*;
use co_combat::stun::{StunMemory, ENEMY_STUN_S, PLAYER_STUN_SPEED};

/// Who was stunned when (row E5: full, half, immune). Lives beside `ConditionC`.
#[derive(Component, Default)]
struct StunMem(StunMemory, f32);

/// Longest flight (1.0 s) plus settling, with room.
const THROWN_MAX_S: f32 = 4.0;

/// A flashbang this close with a clear line stuns; weaker flashes (muzzles, blasts) never do.
const FLASH_STUN_M: f32 = 8.0;
const FLASH_STUN_MIN: f32 = 0.95;
/// "Near" blast: this share of its radius.
const BLAST_STUN: f32 = 0.5;

pub struct StatusPlugin;

impl Plugin for StatusPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (test_condition, stun_sources, conditions, stunned_player).chain().after(ContextSet::Pick).in_set(CoSet::Script));
    }
}

type NewActor = (With<Actor>, Without<ConditionC>);

fn conditions(mut commands: Commands, time: Res<Time>, mut asks: EventReader<ConditionRequest>, fresh: Query<Entity, NewActor>, mut q: Query<(&Actor, &mut ConditionC, &mut StunMem, Option<&Health>, Has<Player>)>, mut tel: ResMut<Telemetry>) {
    for e in &fresh {
        commands.entity(e).insert((ConditionC::default(), StunMem::default()));
    }
    let asks: Vec<ConditionRequest> = asks.read().copied().collect();
    let dt = time.delta_secs();
    let mut counts = [0u32; CondKind::ALL.len()];
    let now = time.elapsed_secs();
    for (a, mut c, mut mem, hp, is_player) in &mut q {
        let before = *c;
        let mut next = before;
        if dt > 0.0 {
            next.tick(dt);
        }
        // Nobody landed him (no throw in MOTION, or he left the map): never leave a man hanging in the word.
        mem.1 = if next.kind == CondKind::Thrown { mem.1 + dt } else { 0.0 };
        if mem.1 > THROWN_MAX_S {
            next = ConditionC { kind: CondKind::Down, left_s: DOWN_AFTER_THROW_S, total_s: DOWN_AFTER_THROW_S, by: next.by, pose_ready: true };
            tel.add("arms6_thrown_timeouts", 1.0);
        }
        for r in asks.iter().filter(|r| r.victim == a.id) {
            let mut seconds = r.seconds;
            if r.kind == CondKind::Stunned {
                // Refused while something worse already has him, and by the row switch.
                seconds = if w6_off("E5") || next.kind > CondKind::Stunned { 0.0 } else { mem.0.ask(now, r.seconds, is_player) };
                tel.add(if seconds > 0.0 { "arms6_stuns" } else { "arms6_stuns_refused" }, 1.0);
                if seconds <= 0.0 {
                    continue;
                }
                tel.set("arms6_stun_last_s", seconds as f64);
            }
            if next.apply(r.kind, seconds, r.by) && r.kind == CondKind::Thrown {
                mem.0.lost_control(now, DOWN_AFTER_THROW_S);
            }
        }
        match hp {
            Some(h) if !h.alive => {
                next.apply(CondKind::Dead, 0.0, None);
            }
            // A respawned player (range, net) starts fresh.
            Some(_) if next.kind == CondKind::Dead => next = ConditionC::default(),
            _ => {}
        }
        counts[next.kind as usize] += 1;
        if next != before {
            if next.kind != before.kind {
                tel.add("w6_cond_changes", 1.0);
            }
            *c = next;
        }
    }
    const KEYS: [&str; CondKind::ALL.len()] = ["w6_cond_fine", "w6_cond_stunned", "w6_cond_down", "w6_cond_surrendered", "w6_cond_held", "w6_cond_asleep", "w6_cond_thrown", "w6_cond_dead"];
    for (k, n) in KEYS.iter().zip(counts) {
        tel.set(k, n as f64);
    }
}

/// What stuns (CRITIC-8): a kick, a flashbang, a near blast. Drums send their own request. No bullet does.
#[allow(clippy::type_complexity)]
fn stun_sources(mut kicks: EventReader<KickHit>, mut booms: EventReader<Explosion>, mut bus: EventReader<SimEvent>, solids: Res<WorldSolids>, actors: Query<(&Actor, &Transform, &Health, Has<Player>)>, mut out: EventWriter<ConditionRequest>) {
    if w6_off("E5") {
        kicks.clear();
        booms.clear();
        bus.clear();
        return;
    }
    let mut ask = |victim, by| {
        out.write(ConditionRequest { victim, kind: CondKind::Stunned, seconds: ENEMY_STUN_S, by });
    };
    for k in kicks.read() {
        if let KickTarget::Actor(id) = k.target {
            ask(id, Some(k.by));
        }
    }
    let clear = |from: Vec3, to: Vec3| solids.raycast(&co_core::Ray::new(from, (to - from).normalize_or(Vec3::Y)), from.distance(to) - 0.2).is_none();
    let near = |at: Vec3, reach: f32| -> Vec<co_core::EntityId> {
        let head = |t: &Transform| t.translation + Vec3::Y * 1.5;
        actors.iter().filter(|(_, t, h, _)| h.alive && head(t).distance(at) < reach && clear(at + Vec3::Y * 0.15, head(t))).map(|(a, ..)| a.id).collect()
    };
    for e in booms.read() {
        near(e.pos, e.radius * BLAST_STUN).into_iter().for_each(|v| ask(v, Some(e.by)));
    }
    for SimEvent(e) in bus.read() {
        if let co_core::GameEvent::Flash { pos, intensity } = *e {
            if intensity >= FLASH_STUN_MIN {
                near(pos, FLASH_STUN_M).into_iter().for_each(|v| ask(v, None));
            }
        }
    }
}

/// The stunned player keeps the camera, walks at half speed and cannot fire. Nothing else is taken from him.
fn stunned_player(q: Query<&ConditionC, With<Player>>, mut intent: ResMut<PlayerIntent>) {
    if q.single().is_ok_and(|c| c.kind == CondKind::Stunned) {
        intent.move_axis *= PLAYER_STUN_SPEED;
        intent.sprint_held = false;
        (intent.fire_held, intent.fire_pressed) = (false, false);
    }
}

/// "asleep@4,20" -> (Asleep, at 4 s, for 20 s).
fn parse_test(v: &str) -> Option<(CondKind, f32, f32)> {
    let (name, rest) = v.split_once('@')?;
    let kind = CondKind::ALL.into_iter().find(|k| format!("{k:?}").eq_ignore_ascii_case(name.trim()))?;
    let mut n = rest.split(',').map(|x| x.trim().parse::<f32>().ok());
    Some((kind, n.next()??, n.next().flatten().unwrap_or(8.0)))
}

#[allow(clippy::type_complexity)]
fn test_condition(mut commands: Commands, time: Res<Time>, mut st: Local<Option<Option<(CondKind, f32, f32)>>>, mut out: EventWriter<ConditionRequest>, player: Query<&Transform, With<Player>>, bots: Query<(&Actor, &Transform, &Health, Entity), (With<Bot>, Without<Player>)>) {
    let test = st.get_or_insert_with(|| std::env::var("CO_W6_CONDITION").ok().and_then(|v| parse_test(&v)));
    let (Some((kind, at, seconds)), Ok(p)) = (*test, player.single()) else { return };
    if time.elapsed_secs() < at {
        return;
    }
    *test = None;
    let live: Vec<_> = bots.iter().filter(|b| b.2.alive).collect();
    let colleague = |v: Entity, at: Vec3| live.iter().filter(|o| o.3 != v).map(|o| o.1.translation.distance(at)).fold(f32::INFINITY, f32::min);
    let key = |b: &(&Actor, &Transform, &Health, Entity)| if kind == CondKind::Asleep { colleague(b.3, b.1.translation) } else { b.1.translation.distance(p.translation) };
    if let Some(&(a, _, _, e)) = live.iter().min_by(|a, b| key(a).total_cmp(&key(b))) {
        out.write(ConditionRequest { victim: a.id, kind, seconds, by: None });
        if kind >= CondKind::Held {
            commands.entity(e).insert(Puppet { by: if kind == CondKind::Thrown { PuppetBy::Thrown } else if kind == CondKind::Asleep { PuppetBy::Asleep } else { PuppetBy::Hostage } });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systems_have_no_conflicts() {
        let mut w = World::new();
        macro_rules! ok { ($($s:expr),*) => { $( IntoSystem::into_system($s).initialize(&mut w); )* } }
        ok!(test_condition, stun_sources, conditions, stunned_player);
    }

    #[test]
    fn parses_the_test_hook() {
        assert_eq!(parse_test("asleep@4,20"), Some((CondKind::Asleep, 4.0, 20.0)));
        assert_eq!(parse_test("Stunned@2.5"), Some((CondKind::Stunned, 2.5, 8.0)));
        assert_eq!((parse_test("nope@1"), parse_test("asleep")), (None, None));
    }
}
