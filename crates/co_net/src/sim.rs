//! Deterministic player movement shared by the server (authority) and the client
//! (prediction). Mirrors MOTION's controller (`plugins/player.rs`): speeds from
//! `co_motion::MotionParams` for the default 1.8 m body (no load), exponential
//! acceleration toward the wish velocity, gravity, jump, cylinder-vs-AABB
//! collision and step-up ground snapping. The state is quantised after every
//! step (1 cm, 1 cm/s) so a client replaying the same inputs from a snapshot
//! lands on exactly the server's numbers.
use crate::msg::{btn, q, InputCmd};
use co_core::{Aabb, Vec3};

pub const RADIUS: f32 = 0.35;
pub const HEIGHT: f32 = 1.8;
/// Eye height above the feet per stance (shot origin on the server).
pub const EYE: [f32; 3] = [1.62, 1.1, 0.35];
/// Longest frame the server simulates for one input (s).
pub const MAX_DT: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveParams {
    pub sneak: f32,
    pub walk: f32,
    pub run: f32,
    pub sprint: f32,
    pub crouch: f32,
    pub crawl: f32,
    pub accel: f32,
    pub air_accel: f32,
    pub jump_speed: f32,
    pub gravity: f32,
}

impl Default for MoveParams {
    /// co_motion::MotionParams for leg 0.9 m (Froude factor 1), load 0.
    fn default() -> Self {
        Self { sneak: 1.5, walk: 2.6, run: 4.6, sprint: 6.8, crouch: 1.9, crawl: 0.65, accel: 14.0, air_accel: 2.5, jump_speed: 4.6, gravity: -co_core::GRAVITY.y.abs() }
    }
}

impl MoveParams {
    /// Fastest legal horizontal speed (m/s): the anti-speed-hack envelope.
    pub fn top(&self) -> f32 {
        self.sprint
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PlayerSim {
    pub pos: Vec3,
    pub vel: Vec3,
    pub grounded: bool,
    /// 0 stand, 1 crouch, 2 prone
    pub stance: u8,
    /// state::Gait order: 0 idle 1 sneak 2 walk 3 run 4 sprint 5 airborne 6 landing
    pub gait: u8,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_buttons: u16,
}

impl PlayerSim {
    pub fn at(pos: Vec3, yaw: f32) -> Self {
        let mut s = Self { pos, yaw, grounded: true, ..Default::default() };
        s.quantize();
        s
    }
    pub fn quantize(&mut self) {
        for i in 0..3 {
            self.pos[i] = q::unpos(q::pos(self.pos[i]));
            self.vel[i] = q::unvel(q::vel(self.vel[i]));
        }
    }
    pub fn eye(&self) -> Vec3 {
        self.pos + Vec3::Y * EYE[self.stance.min(2) as usize]
    }
    /// Unit aim direction from yaw/pitch (yaw 0 = -Z, positive yaw turns left like `AimState`).
    pub fn aim_dir(&self) -> Vec3 {
        aim_dir(self.yaw, self.pitch)
    }
}

pub fn aim_dir(yaw: f32, pitch: f32) -> Vec3 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    Vec3::new(-sy * cp, sp, -cy * cp)
}

/// Push a vertical cylinder out of every overlapping box (player.rs `collide`).
pub fn collide(solids: &[Aabb], mut p: Vec3, radius: f32, height: f32) -> Vec3 {
    for b in solids {
        if b.max.y <= p.y + 0.55 || b.min.y >= p.y + height {
            continue;
        }
        let cx = p.x.clamp(b.min.x, b.max.x);
        let cz = p.z.clamp(b.min.z, b.max.z);
        let dx = p.x - cx;
        let dz = p.z - cz;
        let dist = (dx * dx + dz * dz).sqrt();
        if dist < radius {
            if dist > 1e-5 {
                p.x += dx / dist * (radius - dist);
                p.z += dz / dist * (radius - dist);
            } else {
                let opts = [(b.min.x - radius - p.x, 0.0), (b.max.x + radius - p.x, 0.0), (0.0, b.min.z - radius - p.z), (0.0, b.max.z + radius - p.z)];
                let mut best = opts[0];
                for o in opts {
                    if o.0.abs() + o.1.abs() < best.0.abs() + best.1.abs() {
                        best = o;
                    }
                }
                p.x += best.0;
                p.z += best.1;
            }
        }
    }
    p
}

pub fn ground_height(solids: &[Aabb], x: f32, z: f32, y_from: f32) -> f32 {
    let mut g: f32 = 0.0;
    for b in solids {
        if x >= b.min.x && x <= b.max.x && z >= b.min.z && z <= b.max.z && b.max.y <= y_from + 0.55 {
            g = g.max(b.max.y);
        }
    }
    g
}

/// Advances `s` by one input. Pure function of (state, cmd, params, solids).
pub fn step(s: &mut PlayerSim, cmd: &InputCmd, p: &MoveParams, solids: &[Aabb]) {
    let dt = cmd.dt_s().clamp(0.0, MAX_DT);
    let pressed = |b: u16| cmd.has(b) && s.prev_buttons & b == 0;
    s.yaw = q::unyaw(cmd.yaw);
    s.pitch = q::unpitch(cmd.pitch).clamp(-1.35, 1.25);
    if pressed(btn::CROUCH_TOGGLE) {
        s.stance = if s.stance == 1 { 0 } else { 1 };
    }
    if pressed(btn::PRONE_TOGGLE) {
        s.stance = if s.stance == 2 { 0 } else { 2 };
    }
    let (mx, my) = cmd.axis();
    let len = (mx * mx + my * my).sqrt();
    let moving = len > 0.05;
    let aiming = cmd.has(btn::AIM);
    let gait = if !s.grounded {
        5
    } else if !moving {
        0
    } else if cmd.has(btn::SNEAK) || s.stance != 0 {
        1
    } else if cmd.has(btn::SPRINT) && my > 0.5 && !aiming {
        4
    } else if len > 0.6 {
        3
    } else {
        2
    };
    let top = match (s.stance, gait) {
        (2, _) => p.crawl,
        (1, 1) if cmd.has(btn::SNEAK) => p.sneak * 0.8,
        (1, _) => p.crouch,
        (_, 1) => p.sneak,
        (_, 4) => p.sprint,
        (_, 3) | (_, 5) => p.run,
        _ => p.walk,
    };
    let dir_mult = if len > 1e-3 { 1.0 - 0.15 * (mx / len).abs() - 0.3 * (-(my / len)).max(0.0) } else { 1.0 };
    let top = top * dir_mult * if aiming { 0.6 } else { 1.0 };
    let (sy, cy) = s.yaw.sin_cos();
    let fwd = Vec3::new(-sy, 0.0, -cy);
    let right = Vec3::new(cy, 0.0, -sy);
    let wish = (fwd * my + right * mx).normalize_or_zero() * top * len.min(1.0);
    let accel = if s.grounded { p.accel } else { p.air_accel };
    let h = Vec3::new(s.vel.x, 0.0, s.vel.z);
    let nh = h + (wish - h) * (accel * dt).min(1.0);
    s.vel.x = nh.x;
    s.vel.z = nh.z;
    if s.grounded && pressed(btn::JUMP) && s.stance == 0 {
        s.vel.y = p.jump_speed;
        s.grounded = false;
    }
    s.vel.y += p.gravity * dt;
    let height = [HEIGHT, 1.2, 0.5][s.stance.min(2) as usize];
    let mut np = s.pos + s.vel * dt;
    np = collide(solids, np, RADIUS, height);
    let ground = ground_height(solids, np.x, np.z, s.pos.y.max(np.y));
    if np.y <= ground {
        np.y = ground;
        s.vel.y = 0.0;
        s.grounded = true;
    } else if np.y > ground + 0.05 {
        s.grounded = false;
    } else if s.grounded {
        np.y = ground;
        s.vel.y = 0.0;
    }
    s.pos = np;
    s.gait = if s.grounded { gait } else { 5 };
    s.prev_buttons = cmd.buttons;
    s.quantize();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(seq: u32, my: f32, buttons: u16) -> InputCmd {
        InputCmd { seq, dt: q::dt(1.0 / 60.0), move_x: 0, move_y: q::axis(my), yaw: 0, pitch: 0, buttons, slot: 0xff, view_ms: 0 }
    }

    #[test]
    fn sprint_reaches_top_and_never_exceeds() {
        let p = MoveParams::default();
        let mut s = PlayerSim::at(Vec3::ZERO, 0.0);
        let mut max_v: f32 = 0.0;
        for i in 0..240 {
            step(&mut s, &cmd(i, 1.0, btn::SPRINT), &p, &[]);
            max_v = max_v.max(Vec3::new(s.vel.x, 0.0, s.vel.z).length());
        }
        assert!((max_v - p.sprint).abs() < 0.05, "{max_v}");
        assert!(s.pos.z < -20.0, "moved forward (-Z) {:?}", s.pos);
    }

    #[test]
    fn wall_blocks_and_ground_snaps() {
        let p = MoveParams::default();
        let wall = Aabb::new(Vec3::new(-5.0, 0.0, -3.0), Vec3::new(5.0, 3.0, -2.0));
        let mut s = PlayerSim::at(Vec3::ZERO, 0.0);
        for i in 0..200 {
            step(&mut s, &cmd(i, 1.0, 0), &p, &[wall]);
        }
        assert!(s.pos.z >= -2.0 + RADIUS - 0.02, "stopped by the wall: {}", s.pos.z);
        assert!(s.grounded);
    }

    #[test]
    fn jump_lands() {
        let p = MoveParams::default();
        let mut s = PlayerSim::at(Vec3::ZERO, 0.0);
        step(&mut s, &cmd(0, 0.0, btn::JUMP), &p, &[]);
        assert!(!s.grounded && s.vel.y > 4.0);
        for i in 1..120 {
            step(&mut s, &cmd(i, 0.0, 0), &p, &[]);
        }
        assert!(s.grounded && s.pos.y == 0.0);
    }

    #[test]
    fn deterministic_replay() {
        let p = MoveParams::default();
        let cmds: Vec<InputCmd> = (0..100).map(|i| InputCmd { yaw: (i * 300) as u16, ..cmd(i, 0.8, if i % 30 == 0 { btn::JUMP } else { 0 }) }).collect();
        let run = || {
            let mut s = PlayerSim::at(Vec3::new(1.0, 0.0, 2.0), 0.3);
            for c in &cmds {
                step(&mut s, c, &p, &[]);
            }
            s
        };
        assert_eq!(run(), run());
    }
}
