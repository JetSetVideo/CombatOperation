//! Wave 6, lane ARMS: the ONE writer of `ConditionC` (gate 6.0 lands the clock and the priority; the effects come with the
//! rows that need them). Requests come in as `ConditionRequest`; death comes from `Health`.
//! QA: `CO_W6_CONDITION=<stunned|down|surrendered|held|asleep|thrown>@<s>[,<seconds>]` asks for it at sim time <s> on the bot
//! nearest the agent (`asleep`: on the bot with the closest colleague, so that somebody can find him); from `held` upwards he also becomes a `Puppet`, as the real drivers will do. Telemetry `w6_cond_<kind>` = live count, `w6_cond_changes`.
use crate::state::*;
use bevy::prelude::*;

pub struct StatusPlugin;

impl Plugin for StatusPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (test_condition, conditions).chain().in_set(CoSet::Script));
    }
}

type NewActor = (With<Actor>, Without<ConditionC>);

fn conditions(mut commands: Commands, time: Res<Time>, mut asks: EventReader<ConditionRequest>, fresh: Query<Entity, NewActor>, mut q: Query<(&Actor, &mut ConditionC, Option<&Health>)>, mut tel: ResMut<Telemetry>) {
    for e in &fresh {
        commands.entity(e).insert(ConditionC::default());
    }
    let asks: Vec<ConditionRequest> = asks.read().copied().collect();
    let dt = time.delta_secs();
    let mut counts = [0u32; CondKind::ALL.len()];
    for (a, mut c, hp) in &mut q {
        let before = *c;
        let mut next = before;
        if dt > 0.0 {
            next.tick(dt);
        }
        for r in asks.iter().filter(|r| r.victim == a.id) {
            next.apply(r.kind, r.seconds, r.by);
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
    fn parses_the_test_hook() {
        assert_eq!(parse_test("asleep@4,20"), Some((CondKind::Asleep, 4.0, 20.0)));
        assert_eq!(parse_test("Stunned@2.5"), Some((CondKind::Stunned, 2.5, 8.0)));
        assert_eq!((parse_test("nope@1"), parse_test("asleep")), (None, None));
    }
}
