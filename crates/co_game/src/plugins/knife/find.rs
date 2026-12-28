//! What the hands could do right now: guards to grab or knife, the man already held. Ropes and bombs submit themselves.
use super::*;

/// Everything the rules ask about one man.
pub type Man<'a> = (Entity, &'a Actor, &'a Transform, &'a Health, &'a Awareness, Option<&'a ConditionC>, Option<&'a RankC>, Option<&'a HitboxSet>);

/// "guard", "heavy", "civilian"... Placed bots are actor 100 + index of the level's list; squads are plain guards.
pub fn role_of(level: Option<&co_world::LevelDef>, id: co_core::EntityId) -> &str {
    let i = id.0.checked_sub(100).map(|i| i as usize);
    level.and_then(|l| l.bots.get(i?)).map_or("guard", |b| b.role.as_str())
}

pub fn yaw_fwd(yaw: f32) -> Vec3 {
    Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
}

/// CRITIC-4 / 5, pure: which verb a man in reach offers. `rear` = the agent stands in his rear 120 deg.
pub fn verb(role: &str, kind: CondKind, alert: AlertState, rear: bool) -> Option<Hand> {
    if matches!(role, "civilian" | "dog") {
        return None;
    }
    let calm = matches!(alert, AlertState::Unaware | AlertState::Suspicious);
    let heavy = role == "heavy";
    match kind {
        CondKind::Asleep => Some(Hand::KnifeOnly),
        CondKind::Surrendered => (!heavy).then_some(Hand::GrabAlive),
        CondKind::Stunned if !(rear && calm) => (!heavy).then_some(Hand::GrabFront),
        CondKind::Fine | CondKind::Stunned if rear && calm => Some(if heavy { Hand::KnifeOnly } else { Hand::Grab }),
        _ => None,
    }
}

/// The agent's spot is free, level with him, and no stair begins within a metre.
fn floor_ok(solids: &WorldSolids, at: Vec3, his: Vec3) -> bool {
    let g = |x: f32, z: f32| solids.ground_height(x, z, his.y + 0.3);
    let flat = (0..8).map(|i| i as f32 * std::f32::consts::FRAC_PI_4).all(|a| (g(his.x + a.cos(), his.z + a.sin()) - his.y).abs() < 0.2 || blocked(solids, his + Vec3::new(a.cos(), 0.0, a.sin())));
    flat && (g(at.x, at.z) - his.y).abs() < 0.2 && !blocked(solids, at)
}

pub fn blocked(solids: &WorldSolids, p: Vec3) -> bool {
    collide(solids, p, 0.28, 1.7).distance_squared(p) > 1e-6
}

/// Clear line from the eye to `p`.
pub fn clear(solids: &WorldSolids, eye: Vec3, p: Vec3) -> bool {
    let d = p - eye;
    solids.raycast(&co_core::Ray::new(eye, d.normalize_or(Vec3::NEG_Y)), d.length() - 0.15).is_none()
}

pub fn submit(
    act: Res<Acting>,
    level: Res<LevelDefC>,
    solids: Res<WorldSolids>,
    player: Query<(&Transform, &Kinematics), With<Player>>,
    bots: Query<Man, (With<Bot>, Without<Player>)>,
    mut out: ResMut<ContextCandidates>,
) {
    if w6_off("E1") {
        return;
    }
    let Ok((me, k)) = player.single() else { return };
    let (root, eye) = (me.translation, me.translation + Vec3::Y * EYE_M);
    if let Some(h) = &act.hold {
        if let Ok((_, a, t, ..)) = bots.get(h.man) {
            let hand = if h.mercy { Hand::LetGoAlive } else { Hand::LetGo };
            out.0.push(Candidate { hand, target: Target::Actor(a.id.0), pos: t.translation + Vec3::Y * 0.85, range: 9.0, dist: 0.4, clear: true, any_angle: true, word: hand.word() });
        }
        return;
    }
    if act.run.is_some() || act.rest > 0.0 || !k.grounded || k.stance == Stance::Prone {
        return;
    }
    for (_, a, t, hp, aw, c, _, hb) in &bots {
        let his = t.translation;
        let to = (root - his).with_y(0.0);
        if !hp.alive || to.length() > GRAB_M || (his.y - root.y).abs() > 0.2 {
            continue;
        }
        let kind = c.map_or(CondKind::Fine, |c| c.kind);
        let (yaw, _, _) = t.rotation.to_euler(EulerRot::YXZ);
        let rear = to.normalize_or_zero().dot(-yaw_fwd(yaw)) >= 0.5;
        let Some(mut hand) = verb(role_of(level.0.as_ref(), a.id), kind, aw.state, rear) else { continue };
        // The seconds a man can be held are his, not the grab's: no fresh clock by letting go and grabbing again.
        if act.tired.iter().any(|x| x.0 == a.id && x.1 < 1.0) {
            if hand != Hand::Grab {
                continue;
            }
            hand = Hand::KnifeOnly;
        }
        let stand = if rear { his - yaw_fwd(yaw) * pair::KILL_AHEAD } else { root };
        if kind != CondKind::Asleep && !floor_ok(&solids, stand, his) {
            continue;
        }
        let chest = hb.and_then(|h| h.parts.iter().find(|p| p.0 == co_core::BodyPart::Chest)).map_or(his + Vec3::Y * 1.3, |p| (p.1.a + p.1.b) * 0.5);
        out.0.push(Candidate { hand, target: Target::Actor(a.id.0), pos: chest, range: GRAB_M, dist: to.length(), clear: clear(&solids, eye, chest), any_angle: false, word: hand.word() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_may_be_grabbed_or_knifed() {
        use AlertState::*;
        let v = |role, kind, alert, rear| verb(role, kind, alert, rear);
        assert_eq!(v("guard", CondKind::Fine, Unaware, true), Some(Hand::Grab));
        assert_eq!(v("guard", CondKind::Fine, Unaware, false), None, "from the front G is the kick");
        for a in [Searching, Alerted, Combat] {
            assert_eq!(v("guard", CondKind::Fine, a, true), None, "he is looking for you");
        }
        assert_eq!(v("heavy", CondKind::Fine, Suspicious, true), Some(Hand::KnifeOnly));
        assert_eq!(v("guard", CondKind::Stunned, Combat, false), Some(Hand::GrabFront));
        assert_eq!(v("guard", CondKind::Surrendered, Alerted, false), Some(Hand::GrabAlive));
        assert_eq!(v("guard", CondKind::Asleep, Unaware, false), Some(Hand::KnifeOnly));
        for k in CondKind::ALL {
            assert_eq!((v("civilian", k, Unaware, true), v("dog", k, Unaware, true)), (None, None));
        }
        assert!([CondKind::Down, CondKind::Held, CondKind::Thrown, CondKind::Dead].iter().all(|k| v("guard", *k, Unaware, true).is_none()));
    }
}
