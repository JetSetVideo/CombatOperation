//! Roots and poses of the running act. `place` runs between Movement and Animation, `pose` between Animation and Rig, so
//! MOTION poses both bodies first and the pair pose is laid over it.
use super::*;
use co_body::Pose;

type Body<'a> = (&'a mut Transform, &'a mut Kinematics, &'a mut AimState);

fn smooth(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn put(tf: &mut Transform, k: &mut Kinematics, at: Vec3, yaw: f32, vel: Vec3) {
    tf.translation = at;
    tf.rotation = Quat::from_rotation_y(yaw);
    k.body_yaw = yaw;
    k.velocity = vel;
    k.grounded = true;
    k.gait = if vel.length() > 0.1 { Gait::Walk } else { Gait::Idle };
}

/// The captive looks where he is turned and points nothing.
fn tame(aim: &mut AimState, yaw: f32) {
    (aim.yaw, aim.pitch, aim.ads) = (yaw, 0.0, 0.0);
}

pub fn place(mut act: ResMut<Acting>, solids: Res<WorldSolids>, time: Res<Time>, props: Query<&ProportionsC>, player: Query<Entity, With<Player>>, mut bodies: Query<Body>) {
    let Ok(me) = player.single() else { return };
    let dt = time.delta_secs();
    let size = |e: Entity| props.get(e).map(|p| p.0).unwrap_or_default();
    if let Some(r) = act.run {
        let u = smooth(r.t / pair::GRAB_STEP);
        let yaw = r.from_yaw + co_motion::ang_diff(r.yaw, r.from_yaw) * u;
        let at = r.from.lerp(r.root, u);
        if let Ok(mut b) = bodies.get_mut(me) {
            put(&mut b.0, &mut b.1, at, yaw, Vec3::ZERO);
        }
        if let (Some(m), true) = (r.man, r.act != Act::KillSleeper) {
            if let Ok(mut b) = bodies.get_mut(m) {
                // A man grabbed from the front is turned round; one taken from behind only gives a few centimetres.
                let ahead = if r.act == Act::Grab { pair::shield_ahead(&size(me), &size(m)) } else { pair::KILL_AHEAD };
                let left = if r.act == Act::Grab { pair::SHIELD_LEFT } else { 0.0 };
                let goal = r.root + Quat::from_rotation_y(r.yaw) * Vec3::new(-left, 0.0, -ahead);
                let y = r.man_yaw + co_motion::ang_diff(r.yaw, r.man_yaw) * u;
                put(&mut b.0, &mut b.1, r.man_from.lerp(goal, u), y, Vec3::ZERO);
                tame(&mut b.2, y);
            }
        }
        return;
    }
    let Some(h) = act.hold.as_mut() else { return };
    let Ok([mut b, mut v]) = bodies.get_many_mut([me, h.man]) else { return };
    let yaw = b.1.body_yaw;
    let off = Quat::from_rotation_y(yaw) * Vec3::new(-pair::SHIELD_LEFT, 0.0, -pair::shield_ahead(&size(me), &size(h.man)));
    // The captive does not go through walls: what pushes him pushes the agent.
    let want = b.0.translation + off;
    let push = (collide(&solids, want, 0.30, 1.7) - want).with_y(0.0);
    b.0.translation += push;
    let at = b.0.translation + off;
    let vel = if dt > 0.0 { (at - h.last.unwrap_or(at)) / dt } else { Vec3::ZERO };
    h.speed = vel.with_y(0.0).length();
    h.last = Some(at);
    put(&mut v.0, &mut v.1, at, yaw, vel.clamp_length_max(2.5));
    v.0.translation.y = b.0.translation.y;
    tame(&mut v.2, yaw);
}

pub fn pose(mut act: ResMut<Acting>, time: Res<Time>, props: Query<&ProportionsC>, player: Query<(Entity, &Transform, &Kinematics, &AimState), With<Player>>, mut poses: Query<&mut PoseC>, mut tel: ResMut<Telemetry>) {
    let t0 = std::time::Instant::now();
    let Ok((me, tf, k, aim)) = player.single() else { return };
    let size = |e: Entity| props.get(e).map(|p| p.0).unwrap_or_default();
    let mine = size(me);
    let base = |e: Entity, poses: &Query<&mut PoseC>| poses.get(e).ok().filter(|p| !p.ragdoll && co_body::pose_is_valid(&p.pose)).map(|p| p.pose.clone());
    let act = &mut *act;
    let mut knife = false;
    let mut now: Option<(pair::Frame, f32, Option<Entity>)> = None;
    if let Some(r) = act.run {
        let point = Quat::from_rotation_y(-k.body_yaw) * (r.point - tf.translation);
        let his = r.man.map_or(mine, size);
        let w = (r.t - r.t0) / pair::BLEND_S;
        if r.act == Act::Grab {
            if let (Some(a), Some(v)) = (base(me, &poses), r.man.and_then(|m| base(m, &poses))) {
                let close = smooth((r.t - 0.10) / (pair::GRAB_S - 0.10));
                now = Some((pair::hold(&a, &mine, &v, &his, &pair::Hold { w: close, ..default() }), 1.0, r.man));
            }
        } else {
            now = Some((pair::frame(r.act, r.t, &mine, &his, point, (r.done, r.tremor)), w, r.man));
        }
    } else if let Some(h) = &act.hold {
        if let (Some(a), Some(v)) = (base(me, &poses), base(h.man, &poses)) {
            // He fights harder in the last two seconds.
            let s = ((2.0 - h.left) / 2.0).clamp(0.0, 1.0);
            let jerk = s * (h.left * 13.0).sin();
            let hold = pair::Hold { aim_pitch: aim.pitch, ads: aim.ads, jerk, w: 1.0 };
            now = Some((pair::hold(&a, &mine, &v, &size(h.man), &hold), 1.0, Some(h.man)));
        }
    }
    if let Some((f, w, man)) = now {
        knife = f.knife;
        tel.set("arms6_palm_miss_cm", (f.miss * 100.0) as f64);
        if let Some(m) = man {
            if let (Some(v), Ok(mut p)) = (&f.victim, poses.get_mut(m)) {
                if !p.ragdoll {
                    let his = size(m);
                    let deep = pair::overlap(&f.agent, &mine, v, &his, f.victim_off).0;
                    tel.set("arms6_overlap_cm", (deep * 100.0) as f64);
                    p.pose = pair::blend(&p.pose, v, w, &his);
                }
            }
        }
        if let Ok(mut p) = poses.get_mut(me) {
            if !p.ragdoll {
                p.pose = pair::blend(&p.pose, &f.agent, w, &mine);
                act.out = Some((p.pose.clone(), 0.0));
            }
        }
    } else if let Some((last, t)) = &mut act.out {
        // Back to MOTION's pose.
        *t += time.delta_secs();
        let u = *t / pair::BLEND_S;
        let from: Pose = last.clone();
        if let Ok(mut p) = poses.get_mut(me) {
            if !p.ragdoll && u < 1.0 {
                p.pose = pair::blend(&from, &p.pose, u, &mine);
            }
        }
        if u >= 1.0 {
            act.out = None;
        }
    }
    // Both hands at work (no gun in them), also between the knife beats.
    let busy = act.run.is_some_and(|r| r.act != Act::Grab);
    tel.set("arms6_hands01", busy as u8 as f64);
    tel.set("arms6_knife01", knife as u8 as f64);
    tel.set("arms6_pair_us", t0.elapsed().as_secs_f64() * 1e6);
}
