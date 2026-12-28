//! MOTION6 (wave 5b): ACTIONS layered over the locomotion pose — B2 weapon pickup (crouch-reach, grab,
//! check) and weapon swap (holster / draw on COMBAT's switch clock), B3 reload per weapon class (pistol
//! magazine, revolver speed-loader, SMG / rifle magazine, bolt action, shotgun shell by shell —
//! interruptible —, break action incl. the 40 mm grenade launcher) and C1 kick (wind-up / strike /
//! recover, contact cue, cooldown).
//!
//! Pure and deterministic: [`Driver`] holds the clocks (the client advances it once per frame from the
//! player's intent + COMBAT's `LoadoutView`), [`Driver::sample`] gives the [`ActionPose`] that
//! `locomotion::step` resolves in the arm / gun frames (MOTION owns the hands: the firing palm STAYS on
//! the grip during every reload because GEAR places the weapon from it; the support hand does the work).
//! Cues ([`Cue`]) are emitted at fixed shares of the timeline (`plan_cues`): magazine out / drop / in,
//! shells in, rack, break open / close, cases out, kick contact — CHAR5's dropped-magazine prop and FX6's
//! sounds / onomatopoeia key on them (client publishes `motion6.*` telemetry; see `plugins/animation.rs`).
use glam::Vec3;

/// How a weapon is reloaded (B3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReloadClass {
    /// Detachable pistol magazine: thumb release, mag falls free, fresh one from the belt, slide rack.
    PistolMag,
    /// Revolver: cylinder out, muzzle up (cases out), muzzle down, speed-loader, loader drops, close.
    RevolverSpeedLoader,
    /// SMG: support hand strips the magazine (drops it), fresh one, cocking handle.
    SmgMag,
    /// Rifle (battle / assault / carbine / heavy semi sniper): as SMG, charging handle on the receiver.
    RifleMag,
    /// Bolt action (bolt snipers, crossbow): bolt open, single rounds from the belt (interruptible), close.
    BoltAction,
    /// Tube shotgun: shell by shell into the loading port (interruptible), pump rack.
    ShotgunShells,
    /// Break action (double shotgun, 40 mm grenade launcher): barrel drops, cases out, shells in, snap shut.
    BreakAction,
}

impl ReloadClass {
    pub const ALL: [ReloadClass; 7] = [
        ReloadClass::PistolMag,
        ReloadClass::RevolverSpeedLoader,
        ReloadClass::SmgMag,
        ReloadClass::RifleMag,
        ReloadClass::BoltAction,
        ReloadClass::ShotgunShells,
        ReloadClass::BreakAction,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ReloadClass::PistolMag => "pistol_mag",
            ReloadClass::RevolverSpeedLoader => "revolver_speedloader",
            ReloadClass::SmgMag => "smg_mag",
            ReloadClass::RifleMag => "rifle_mag",
            ReloadClass::BoltAction => "bolt_action",
            ReloadClass::ShotgunShells => "shotgun_shells",
            ReloadClass::BreakAction => "break_action",
        }
    }

    /// Telemetry code (`motion6.reload_class`): 1..=7 in `ALL` order, 0 = none.
    pub fn code(self) -> u8 {
        ReloadClass::ALL.iter().position(|c| *c == self).unwrap_or(0) as u8 + 1
    }

    /// Catalogue weapon (co_combat `WeaponDef` id / display name / length / magazine / manual action) ->
    /// reload class. Launchers are recognised by id / name ("gl", "m79", "launcher", "40mm") so ARMS'
    /// new catalogue entry needs no change here.
    pub fn classify(id: &str, name: &str, length_m: f32, mag: u32, manual: bool) -> ReloadClass {
        use co_body::gear::GunFamily as F;
        let (lid, lname) = (id.to_ascii_lowercase(), name.to_ascii_lowercase());
        if lid.starts_with("gl") || lid.contains("m79") || lname.contains("launcher") || lname.contains("40mm") || lname.contains("40 mm") {
            return ReloadClass::BreakAction;
        }
        match F::from_id(id) {
            Some(F::Pistol) => ReloadClass::PistolMag,
            Some(F::Revolver) => ReloadClass::RevolverSpeedLoader,
            Some(F::TubeSmg) | Some(F::DrumSmg) | Some(F::CompactSmg) => ReloadClass::SmgMag,
            Some(F::BattleRifle) | Some(F::ClassicAssault) | Some(F::ModernAssault) | Some(F::Carbine) | Some(F::HeavySniper) => ReloadClass::RifleMag,
            Some(F::PumpShotgun) => ReloadClass::ShotgunShells,
            Some(F::DoubleShotgun) => ReloadClass::BreakAction,
            Some(F::BoltSniper) | Some(F::Crossbow) => ReloadClass::BoltAction,
            _ => {
                if length_m < 0.36 {
                    ReloadClass::PistolMag
                } else if manual && mag <= 2 {
                    ReloadClass::BreakAction
                } else if manual && mag <= 8 {
                    ReloadClass::ShotgunShells
                } else {
                    ReloadClass::RifleMag
                }
            }
        }
    }

    /// The magazine (or the revolver's speed-loader) leaves the weapon and falls: CHAR5's prop.
    pub fn drops_mag(self) -> bool {
        matches!(self, ReloadClass::PistolMag | ReloadClass::SmgMag | ReloadClass::RifleMag | ReloadClass::RevolverSpeedLoader)
    }

    /// Loaded round by round (interruptible).
    pub fn shell_by_shell(self) -> bool {
        matches!(self, ReloadClass::ShotgunShells | ReloadClass::BoltAction)
    }
}

/// Where a hand goes (resolved in `locomotion::step`, character-local).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tgt {
    /// The normal held target (support hand on the fore-end / cupping the pistol grip).
    Hold,
    /// Offset from the FIRING palm in the bore frame: x right, y up, z forward along the bore (m, x scale).
    Gun(Vec3),
    /// The weapon's magazine well (from the GEAR model when known) + an offset in the bore frame.
    Mag(Vec3),
    /// Belt / chest rig: offset from the pelvis in the chest frame (x right, y up, z forward; m, x scale).
    Belt(Vec3),
    /// Offset from the neck in the chest frame (inspection in front of the chest).
    Chest(Vec3),
    /// A world point (pickup target).
    World(Vec3),
    /// Share `f` of the way from the firing palm to the support hand's hold on the fore-end (1 = the fore-end
    /// itself: pump, break-action fore-end), plus an offset in the bore frame. Follows each model's geometry.
    Along(f32, Vec3),
}

/// A timeline key: support-hand target, gun tilt (pitch up / yaw left, rad), gun pull (chest frame x right,
/// y up, z forward; m, x scale), head look-down (rad).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub u: f32,
    pub l: Tgt,
    pub pitch: f32,
    pub yaw: f32,
    pub pull: Vec3,
    pub look: f32,
}

/// Something that happens at an instant of an action (sounds, props, hit volumes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    MagOut,
    /// The magazine / speed-loader leaves the hand or the well and FALLS (CHAR5 drops the prop here).
    MagDrop,
    MagIn,
    ShellIn,
    CasesOut,
    Rack,
    BreakOpen,
    BreakClose,
    CylOut,
    CylIn,
    BoltOpen,
    BoltClose,
    /// Reload finished (or interrupted and closed).
    ReloadDone,
    PickupGrab,
    PickupDone,
    KickContact,
    KickDone,
}

impl Cue {
    /// Telemetry code (`motion6.last_cue`).
    pub fn code(self) -> u8 {
        self as u8 + 1
    }
}

/// Seconds of the kick: wind-up (knee chambers), strike (leg extends, contact at its 2/3), recover.
pub const KICK_WINDUP: f32 = 0.16;
pub const KICK_STRIKE: f32 = 0.12;
pub const KICK_RECOVER: f32 = 0.26;
pub const KICK_TOTAL: f32 = KICK_WINDUP + KICK_STRIKE + KICK_RECOVER;
/// Contact instant (hit volume test, `KickHit`), seconds after the kick starts.
pub const KICK_CONTACT: f32 = KICK_WINDUP + KICK_STRIKE * 0.66;
/// Seconds from one kick start to the next allowed one.
pub const KICK_COOLDOWN: f32 = 0.9;
/// Hit volume: sphere centre ahead of the root (m forward, m up) and radius (x scale).
pub const KICK_REACH: f32 = 0.78;
pub const KICK_HEIGHT: f32 = 0.62;
pub const KICK_RADIUS: f32 = 0.45;
/// Impulse delivered to what the kick connects with, N s (leg + braced body behind a push kick; 80 kg bot: 1.1 m/s
/// = TACTICS4 stagger, knockdown from behind / on the move).
pub const KICK_IMPULSE: f32 = 90.0;

/// Seconds of the pickup: crouch-reach, grab, rise + check, stow.
pub const PICK_REACH: f32 = 0.45;
pub const PICK_GRAB: f32 = 0.15;
pub const PICK_CHECK: f32 = 0.45;
pub const PICK_STOW: f32 = 0.25;
pub const PICK_TOTAL: f32 = PICK_REACH + PICK_GRAB + PICK_CHECK + PICK_STOW;

/// A reload's timeline. Magazine classes: one normalised key list over `total` s. Round-by-round classes:
/// `pre` s, then `shells` strokes of `shell_s`, then `post` s (rack / close).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReloadPlan {
    pub class: ReloadClass,
    pub total: f32,
    pub shells: u32,
    pub pre: f32,
    pub shell_s: f32,
    pub post: f32,
}

impl ReloadPlan {
    /// `total` = COMBAT's `WeaponDef::reload_s()` (the gameplay clock this animation mirrors), `need` =
    /// rounds missing (round-by-round classes load that many strokes).
    pub fn new(class: ReloadClass, total: f32, need: u32) -> ReloadPlan {
        let total = total.max(0.3);
        if class.shell_by_shell() {
            let n = need.max(1);
            let (pre0, post0) = if class == ReloadClass::ShotgunShells { (0.30, 0.40) } else { (0.40, 0.40) };
            let shell_s = ((total - pre0 - post0) / n as f32).clamp(0.18, 0.5);
            let rem = (total - shell_s * n as f32).max(0.2);
            ReloadPlan { class, total, shells: n, pre: rem * pre0 / (pre0 + post0), shell_s, post: rem * post0 / (pre0 + post0) }
        } else {
            ReloadPlan { class, total, shells: 0, pre: 0.0, shell_s: 0.0, post: 0.0 }
        }
    }

    /// Seconds of the whole plan (round-by-round: pre + shells + post).
    pub fn length(&self) -> f32 {
        if self.class.shell_by_shell() {
            self.pre + self.shell_s * self.shells as f32 + self.post
        } else {
            self.total
        }
    }
}

const P0: Vec3 = Vec3::ZERO;

fn k(u: f32, l: Tgt, tilt: (f32, f32, Vec3), look: f32) -> Key {
    Key { u, l, pitch: tilt.0, yaw: tilt.1, pull: tilt.2, look }
}

/// Belt pouch (left front of the belt) and shell carrier (left hip, higher).
pub const POUCH: Vec3 = Vec3::new(-0.11, 0.06, 0.13);
pub const CARRIER: Vec3 = Vec3::new(-0.15, 0.12, 0.06);

/// Firing-palm-relative points (bore frame) of the parts the support hand works on, per class.
pub fn work_points(class: ReloadClass) -> (Vec3, Vec3) {
    // (handle / slide / bolt / cylinder / breech, loading port / magazine well)
    match class {
        ReloadClass::PistolMag => (Vec3::new(0.0, 0.085, 0.01), Vec3::new(0.0, -0.06, -0.005)),
        ReloadClass::RevolverSpeedLoader => (Vec3::new(-0.025, 0.07, 0.05), Vec3::new(-0.025, 0.07, 0.05)),
        ReloadClass::SmgMag => (Vec3::new(-0.04, 0.07, 0.20), Vec3::new(0.0, -0.06, 0.12)),
        ReloadClass::RifleMag => (Vec3::new(0.035, 0.085, 0.10), Vec3::new(0.0, -0.06, 0.13)),
        ReloadClass::BoltAction => (Vec3::new(0.015, 0.095, 0.07), Vec3::new(0.0, 0.08, 0.11)),
        // (pump / break action: resolved on the model's fore-end via `Tgt::Along`, see `fore_tgt`)
        ReloadClass::ShotgunShells => (Vec3::new(0.0, 0.0, 0.30), Vec3::new(0.0, -0.01, 0.10)),
        ReloadClass::BreakAction => (Vec3::new(0.0, 0.0, 0.26), Vec3::new(-0.01, 0.08, 0.10)),
    }
}

/// Break action: the breech sits this share of the way from the grip to the fore-end, the support hand loads
/// from above-left of it (bore frame offset, m).
pub const BREECH: f32 = 0.35;
pub const BREECH_OFF: Vec3 = Vec3::new(-0.01, 0.09, 0.0);
/// Pump: the loading port sits this share of the way from the grip to the pump, under the receiver.
pub const PORT_AT: f32 = 0.33;
pub const PORT_OFF: Vec3 = Vec3::new(0.0, -0.03, 0.0);

/// Normalised key list of a magazine-class reload (u in 0..1 of `total`).
pub fn mag_keys(class: ReloadClass) -> Vec<Key> {
    let (handle, _well) = work_points(class);
    let t0 = (0.0, 0.0, P0);
    match class {
        ReloadClass::PistolMag => {
            // Pistol in to the chest, muzzle up-left so the well faces the support hand.
            let ti = (0.30, 0.35, Vec3::new(-0.07, 0.07, -0.05));
            vec![
                k(0.0, Tgt::Hold, t0, 0.0),
                k(0.10, Tgt::Mag(Vec3::new(-0.05, -0.05, 0.0)), ti, 0.15),
                k(0.38, Tgt::Belt(POUCH), ti, 0.10),
                k(0.46, Tgt::Belt(POUCH + Vec3::Y * 0.03), ti, 0.10),
                k(0.68, Tgt::Mag(Vec3::new(0.0, -0.08, 0.0)), ti, 0.25),
                k(0.76, Tgt::Mag(P0), ti, 0.25),
                k(0.85, Tgt::Gun(handle), ti, 0.15),
                k(0.92, Tgt::Gun(handle - Vec3::Z * 0.05), ti, 0.10),
                k(1.0, Tgt::Hold, t0, 0.0),
            ]
        }
        ReloadClass::RevolverSpeedLoader => {
            let ti = (0.20, 0.40, Vec3::new(-0.08, 0.06, -0.06));
            let up = (1.05, 0.30, Vec3::new(-0.08, 0.10, -0.06));
            let dn = (-0.55, 0.35, Vec3::new(-0.08, 0.04, -0.04));
            vec![
                k(0.0, Tgt::Hold, t0, 0.0),
                k(0.10, Tgt::Gun(handle), ti, 0.20),
                k(0.22, Tgt::Gun(handle + Vec3::new(-0.02, 0.0, 0.0)), up, 0.10),
                k(0.30, Tgt::Gun(handle + Vec3::new(-0.04, -0.02, 0.0)), dn, 0.30),
                k(0.46, Tgt::Belt(POUCH), dn, 0.20),
                k(0.52, Tgt::Belt(POUCH + Vec3::Y * 0.03), dn, 0.20),
                k(0.70, Tgt::Gun(handle + Vec3::new(-0.01, 0.07, -0.01)), dn, 0.40),
                k(0.78, Tgt::Gun(handle), dn, 0.40),
                k(0.88, Tgt::Gun(handle + Vec3::new(0.02, 0.0, 0.0)), ti, 0.20),
                k(1.0, Tgt::Hold, t0, 0.0),
            ]
        }
        ReloadClass::SmgMag | ReloadClass::RifleMag | ReloadClass::BoltAction | ReloadClass::ShotgunShells => {
            // Gun comes off the shoulder a little, muzzle up-left: the well turns toward the support hand.
            let ti = if class == ReloadClass::SmgMag { (0.22, 0.18, Vec3::new(-0.02, 0.04, 0.03)) } else { (0.20, 0.25, Vec3::new(-0.04, 0.03, -0.02)) };
            vec![
                k(0.0, Tgt::Hold, t0, 0.0),
                k(0.12, Tgt::Mag(P0), ti, 0.15),
                k(0.22, Tgt::Mag(Vec3::new(-0.06, -0.17, -0.02)), ti, 0.15),
                k(0.42, Tgt::Belt(POUCH), ti, 0.10),
                k(0.50, Tgt::Belt(POUCH + Vec3::Y * 0.03), ti, 0.10),
                k(0.66, Tgt::Mag(Vec3::new(0.0, -0.10, 0.0)), ti, 0.20),
                k(0.74, Tgt::Mag(P0), ti, 0.20),
                k(0.85, Tgt::Gun(handle), ti, 0.15),
                k(0.92, Tgt::Gun(handle - Vec3::Z * 0.07), ti, 0.10),
                k(1.0, Tgt::Hold, t0, 0.0),
            ]
        }
        ReloadClass::BreakAction => {
            let open = (-0.55, 0.20, Vec3::new(-0.05, 0.02, -0.04));
            let ld = (-0.50, 0.25, Vec3::new(-0.06, 0.04, -0.06));
            vec![
                k(0.0, Tgt::Hold, t0, 0.0),
                k(0.10, Tgt::Along(1.0, Vec3::new(0.0, -0.02, 0.0)), open, 0.15),
                k(0.24, Tgt::Along(1.0, Vec3::new(0.0, -0.04, -0.03)), open, 0.20),
                k(0.42, Tgt::Belt(CARRIER), ld, 0.20),
                k(0.50, Tgt::Belt(CARRIER + Vec3::Y * 0.03), ld, 0.20),
                k(0.66, Tgt::Along(BREECH, BREECH_OFF + Vec3::new(0.0, 0.05, -0.02)), ld, 0.40),
                k(0.72, Tgt::Along(BREECH, BREECH_OFF), ld, 0.40),
                k(0.82, Tgt::Along(1.0, P0), open, 0.20),
                k(0.88, Tgt::Along(1.0, P0), (0.05, 0.0, P0), 0.05),
                k(1.0, Tgt::Hold, t0, 0.0),
            ]
        }
    }
}

/// Round-by-round classes: (pre keys, one stroke, post keys), each normalised 0..1 of its segment.
pub fn shell_keys(class: ReloadClass) -> (Vec<Key>, Vec<Key>, Vec<Key>) {
    let (handle, port) = work_points(class);
    let t0 = (0.0, 0.0, P0);
    if class == ReloadClass::BoltAction {
        let ti = (0.12, 0.20, Vec3::new(-0.03, 0.03, -0.02));
        let pre = vec![k(0.0, Tgt::Hold, t0, 0.0), k(0.55, Tgt::Gun(handle), ti, 0.2), k(1.0, Tgt::Gun(handle - Vec3::Z * 0.08), ti, 0.25)];
        let stroke = vec![
            k(0.0, Tgt::Gun(port + Vec3::new(0.0, 0.04, 0.0)), ti, 0.25),
            k(0.25, Tgt::Belt(POUCH), ti, 0.15),
            k(0.38, Tgt::Belt(POUCH + Vec3::Y * 0.03), ti, 0.15),
            k(0.70, Tgt::Gun(port + Vec3::new(0.0, 0.04, 0.0)), ti, 0.30),
            k(1.0, Tgt::Gun(port + Vec3::new(0.0, 0.04, 0.0)), ti, 0.25),
        ];
        let post = vec![
            k(0.0, Tgt::Gun(port + Vec3::new(0.0, 0.04, 0.0)), ti, 0.25),
            k(0.35, Tgt::Gun(handle - Vec3::Z * 0.08), ti, 0.2),
            k(0.65, Tgt::Gun(handle), ti, 0.15),
            k(1.0, Tgt::Hold, t0, 0.0),
        ];
        (pre, stroke, post)
    } else {
        // Tube shotgun: gun rolled port-side to the support hand, muzzle slightly up.
        let ti = (0.12, 0.30, Vec3::new(-0.04, 0.03, -0.03));
        let _ = (handle, port);
        let near = Tgt::Along(PORT_AT, PORT_OFF + Vec3::new(-0.02, -0.03, 0.0));
        let pre = vec![k(0.0, Tgt::Hold, t0, 0.0), k(1.0, near, ti, 0.2)];
        let stroke = vec![
            k(0.0, near, ti, 0.2),
            k(0.35, Tgt::Belt(CARRIER), ti, 0.1),
            k(0.48, Tgt::Belt(CARRIER + Vec3::Y * 0.03), ti, 0.1),
            k(0.80, Tgt::Along(PORT_AT, PORT_OFF), ti, 0.25),
            k(1.0, near, ti, 0.2),
        ];
        let post = vec![
            k(0.0, near, ti, 0.2),
            k(0.40, Tgt::Along(1.0, P0), ti, 0.1),
            k(0.62, Tgt::Along(1.0, -Vec3::Z * 0.09), (0.05, 0.1, P0), 0.05),
            k(0.80, Tgt::Along(1.0, P0), (0.02, 0.05, P0), 0.0),
            k(1.0, Tgt::Hold, t0, 0.0),
        ];
        (pre, stroke, post)
    }
}

/// Cue shares of a magazine-class timeline (u of `total`).
pub fn mag_cues(class: ReloadClass) -> &'static [(f32, Cue)] {
    match class {
        ReloadClass::PistolMag => &[(0.10, Cue::MagOut), (0.12, Cue::MagDrop), (0.76, Cue::MagIn), (0.92, Cue::Rack)],
        ReloadClass::RevolverSpeedLoader => &[(0.12, Cue::CylOut), (0.24, Cue::CasesOut), (0.78, Cue::MagIn), (0.84, Cue::MagDrop), (0.88, Cue::CylIn)],
        ReloadClass::BreakAction => &[(0.14, Cue::BreakOpen), (0.24, Cue::CasesOut), (0.72, Cue::ShellIn), (0.88, Cue::BreakClose)],
        _ => &[(0.14, Cue::MagOut), (0.22, Cue::MagDrop), (0.74, Cue::MagIn), (0.92, Cue::Rack)],
    }
}

/// Cue shares of the round-by-round segments: (pre, stroke, post).
pub fn shell_cues(class: ReloadClass) -> (&'static [(f32, Cue)], &'static [(f32, Cue)], &'static [(f32, Cue)]) {
    if class == ReloadClass::BoltAction {
        (&[(0.75, Cue::BoltOpen)], &[(0.85, Cue::ShellIn)], &[(0.6, Cue::BoltClose)])
    } else {
        (&[], &[(0.80, Cue::ShellIn)], &[(0.62, Cue::Rack)])
    }
}

/// A running reload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReloadRun {
    pub plan: ReloadPlan,
    pub t: f32,
    /// Round-by-round: the reload was interrupted after this many strokes (then it closes: post).
    pub stop_after: Option<u32>,
    /// Clock offset of the post segment after an interrupt (seconds into the plan it starts).
    pub post_at: f32,
}

impl ReloadRun {
    pub fn new(plan: ReloadPlan) -> Self {
        let post_at = plan.pre + plan.shell_s * plan.shells as f32;
        ReloadRun { plan, t: 0.0, stop_after: None, post_at }
    }

    pub fn end(&self) -> f32 {
        if self.plan.class.shell_by_shell() {
            self.post_at + self.plan.post
        } else {
            self.plan.total
        }
    }

    /// Strokes completed at clock `t` (round-by-round classes).
    pub fn strokes_done(&self, t: f32) -> u32 {
        if !self.plan.class.shell_by_shell() || t <= self.plan.pre {
            return 0;
        }
        let n = (((t - self.plan.pre) / self.plan.shell_s.max(1e-3)) + 0.2).floor().max(0.0) as u32;
        n.min(self.stop_after.unwrap_or(self.plan.shells))
    }

    /// Cues in (t0, t1] with this run's segment layout.
    fn cues(&self, t0: f32, t1: f32, out: &mut Vec<Cue>) {
        let p = &self.plan;
        let mut hit = |at: f32, c: Cue| {
            if at > t0 && at <= t1 {
                out.push(c);
            }
        };
        if p.class.shell_by_shell() {
            let (pre, stroke, post) = shell_cues(p.class);
            for (u, c) in pre {
                hit(u * p.pre, *c);
            }
            let n = self.stop_after.unwrap_or(p.shells);
            for i in 0..n {
                for (u, c) in stroke {
                    hit(p.pre + (i as f32 + u) * p.shell_s, *c);
                }
            }
            for (u, c) in post {
                hit(self.post_at + u * p.post, *c);
            }
        } else {
            for (u, c) in mag_cues(p.class) {
                hit(u * p.total, *c);
            }
        }
        hit(self.end(), Cue::ReloadDone);
    }

    /// Interrupt a round-by-round reload (fire / sprint / switch): the stroke in progress finishes only if
    /// it is past its loading point, then the post segment (rack / bolt close) runs. Magazine classes
    /// cannot be interrupted (returns false).
    pub fn interrupt(&mut self) -> bool {
        let p = self.plan;
        if !p.class.shell_by_shell() || self.stop_after.is_some() || self.t >= self.post_at {
            return false;
        }
        let done = self.strokes_done(self.t);
        self.stop_after = Some(done);
        // Post starts now (hand goes from wherever it is to the pump / bolt: `sample` blends).
        self.post_at = self.t.max(p.pre * 0.5);
        true
    }
}

/// Per-weapon prop state CHAR5 can draw (`motion6.*` telemetry).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PropState {
    /// The magazine is in the weapon (false between MagOut and MagIn).
    pub mag_in: bool,
    /// A fresh magazine / loader / shell is in the support hand.
    pub mag_in_hand: bool,
    /// 0..1 action open: break-action hinge / revolver cylinder / bolt.
    pub open01: f32,
    /// 0..1 pump / slide / charging handle pulled back.
    pub rack01: f32,
}

/// The kick's leg: 0..1 knee chamber and 0..1 extension (strike).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KickPose {
    pub chamber: f32,
    pub extend: f32,
}

/// What the actions ask of the pose this instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActionPose {
    /// Support-hand target: (from, to, blend 0..1). `None` = the normal held target.
    pub left: Option<(Tgt, Tgt, f32)>,
    /// Gun tilt (rad: pitch up, yaw left), pull (chest frame, m x scale), head look-down (rad).
    pub pitch: f32,
    pub yaw: f32,
    pub pull: Vec3,
    pub look: f32,
    /// Swap: hands-on-gun weight (1 held, 0 at the carry spot) replacing the eased `hold`.
    pub hold_w: Option<f32>,
    /// Pickup: extra squat (share of the leg) and trunk lean (rad).
    pub squat: f32,
    pub lean: f32,
    pub kick: Option<KickPose>,
    /// Caps the pose's aim blend (1 = no cap): reloads, pickups and kicks bring the weapon off the eye.
    pub ads_cap: f32,
    pub props: PropState,
}

impl Default for ActionPose {
    fn default() -> Self {
        ActionPose { left: None, pitch: 0.0, yaw: 0.0, pull: Vec3::ZERO, look: 0.0, hold_w: None, squat: 0.0, lean: 0.0, kick: None, ads_cap: 1.0, props: PropState { mag_in: true, ..Default::default() } }
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Keys around `u`: (a, b, eased blend).
pub fn sample_keys(keys: &[Key], u: f32) -> (Key, Key, f32) {
    let u = u.clamp(0.0, 1.0);
    for w in keys.windows(2) {
        if u <= w[1].u {
            let span = (w[1].u - w[0].u).max(1e-4);
            return (w[0], w[1], smooth((u - w[0].u) / span));
        }
    }
    let l = *keys.last().unwrap();
    (l, l, 1.0)
}

fn lerp_key(a: &Key, b: &Key, w: f32) -> (f32, f32, Vec3, f32) {
    (a.pitch + (b.pitch - a.pitch) * w, a.yaw + (b.yaw - a.yaw) * w, a.pull.lerp(b.pull, w), a.look + (b.look - a.look) * w)
}

/// All action clocks of one actor (player). Advance once per frame ([`Driver::advance`]); the pose
/// samples it ([`Driver::sample`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Driver {
    pub reload: Option<ReloadRun>,
    /// COMBAT's switch (phase 1 holster / 2 draw, progress 0..1), copied every frame.
    pub swap: Option<(u8, f32)>,
    /// Seconds since the kick started (None = no kick) and seconds until the next kick is allowed.
    pub kick: Option<f32>,
    pub kick_cd: f32,
    /// Pickup clock, world target point and how low it lies (0 = at chest height / a table, 1 = on the floor).
    pub pickup: Option<(f32, Vec3, f32)>,
    /// Completed counts (telemetry / tests).
    pub reloads: u32,
    pub kicks: u32,
    pub pickups: u32,
    pub interrupts: u32,
}

impl Driver {
    /// Start a reload (ignored while one runs or a swap / pickup is in progress). Returns true if started.
    pub fn start_reload(&mut self, plan: ReloadPlan) -> bool {
        if self.reload.is_some() || self.swap.is_some() || self.pickup.is_some() {
            return false;
        }
        self.reload = Some(ReloadRun::new(plan));
        true
    }

    /// Start a kick if the cooldown allows (any reload keeps running: the hands stay on the gun).
    pub fn start_kick(&mut self) -> bool {
        if self.kick.is_some() || self.kick_cd > 0.0 || self.pickup.is_some() {
            return false;
        }
        self.kick = Some(0.0);
        self.kick_cd = KICK_COOLDOWN;
        true
    }

    /// Start a pickup toward a world point (cancels a magazine reload's animation: COMBAT keeps its own clock).
    pub fn start_pickup(&mut self, target: Vec3, low: f32) -> bool {
        if self.pickup.is_some() || self.kick.is_some() || self.swap.is_some() {
            return false;
        }
        self.pickup = Some((0.0, target, low.clamp(0.0, 1.0)));
        true
    }

    /// How low an item at `item_y` lies for an actor standing at `root_y` (1 = floor, 0 = >= 1.05 m up).
    pub fn pickup_low(item_y: f32, root_y: f32) -> f32 {
        ((1.05 - (item_y - root_y)) / 0.9).clamp(0.0, 1.0)
    }

    /// Interrupt a round-by-round reload (see [`ReloadRun::interrupt`]).
    pub fn interrupt_reload(&mut self) -> bool {
        let ok = self.reload.as_mut().is_some_and(|r| r.interrupt());
        self.interrupts += ok as u32;
        ok
    }

    /// Abort everything that cannot survive (weapon switched away, death).
    pub fn cancel_reload(&mut self) {
        self.reload = None;
    }

    /// Step every clock by `dt`; cues crossed this step are appended to `out`.
    pub fn advance(&mut self, dt: f32, out: &mut Vec<Cue>) {
        if let Some(r) = self.reload.as_mut() {
            let t0 = r.t;
            r.t += dt;
            r.cues(t0, r.t, out);
            if r.t >= r.end() {
                self.reload = None;
                self.reloads += 1;
            }
        }
        self.kick_cd = (self.kick_cd - dt).max(0.0);
        if let Some(t) = self.kick.as_mut() {
            let t0 = *t;
            *t += dt;
            if t0 < KICK_CONTACT && *t >= KICK_CONTACT {
                out.push(Cue::KickContact);
            }
            if *t >= KICK_TOTAL {
                out.push(Cue::KickDone);
                self.kick = None;
                self.kicks += 1;
            }
        }
        if let Some((t, _, _)) = self.pickup.as_mut() {
            let t0 = *t;
            *t += dt;
            let grab = PICK_REACH + PICK_GRAB * 0.5;
            if t0 < grab && *t >= grab {
                out.push(Cue::PickupGrab);
            }
            if *t >= PICK_TOTAL {
                out.push(Cue::PickupDone);
                self.pickup = None;
                self.pickups += 1;
            }
        }
    }

    /// Wind every clock back by `dt` (the client re-runs a frame in substeps from the controller's copy).
    pub fn rewind(&mut self, dt: f32) {
        if let Some(r) = self.reload.as_mut() {
            r.t = (r.t - dt).max(0.0);
        }
        if let Some(t) = self.kick.as_mut() {
            *t = (*t - dt).max(0.0);
        }
        self.kick_cd = (self.kick_cd + dt).min(KICK_COOLDOWN);
        if let Some((t, _, _)) = self.pickup.as_mut() {
            *t = (*t - dt).max(0.0);
        }
    }

    /// Any action using the support hand / the pose right now.
    pub fn busy(&self) -> bool {
        self.reload.is_some() || self.kick.is_some() || self.pickup.is_some() || self.swap.is_some()
    }

    /// What the pose should do this instant.
    pub fn sample(&self) -> ActionPose {
        let mut ap = ActionPose::default();
        if let Some(r) = &self.reload {
            let p = &r.plan;
            let t = r.t;
            let (a, b, w) = if p.class.shell_by_shell() {
                let (pre, stroke, post) = shell_keys(p.class);
                if t >= r.post_at {
                    sample_keys(&post, (t - r.post_at) / p.post.max(1e-3))
                } else if t < p.pre {
                    sample_keys(&pre, t / p.pre.max(1e-3))
                } else {
                    let u = ((t - p.pre) / p.shell_s.max(1e-3)).fract();
                    sample_keys(&stroke, u)
                }
            } else {
                sample_keys(&mag_keys(p.class), t / p.total.max(1e-3))
            };
            let (pitch, yaw, pull, look) = lerp_key(&a, &b, w);
            ap.left = Some((a.l, b.l, w));
            ap.pitch = pitch;
            ap.yaw = yaw;
            ap.pull = pull;
            ap.look = look;
            ap.ads_cap = 0.0;
            ap.props = reload_props(r);
        }
        if let Some((ph, prog)) = self.swap {
            // Holster: hands carry the gun to the carry spot by 45 % (GEAR hands it over at 50 %), then rest
            // there; draw: grab at the spot for 20 %, then up to the ready by 90 %.
            ap.hold_w = Some(match ph {
                1 => 1.0 - smooth(prog / 0.45),
                2 => smooth((prog - 0.2) / 0.7),
                _ => 1.0,
            });
        }
        if let Some((t, target, low)) = self.pickup {
            // Crouch-reach (0..reach), grab, rise + check in front of the chest, stow (hand back on the gun).
            let r1 = PICK_REACH;
            let g1 = r1 + PICK_GRAB;
            let c1 = g1 + PICK_CHECK;
            let floor = Tgt::World(target);
            let check = Tgt::Chest(Vec3::new(-0.02, -0.28, 0.32));
            let (from, to, w, squat, lean, look) = if t < r1 {
                let e = smooth(t / r1);
                (Tgt::Hold, floor, e, e, e, 0.5 * e)
            } else if t < g1 {
                (floor, floor, 1.0, 1.0, 1.0, 0.5)
            } else if t < c1 {
                let e = smooth((t - g1) / PICK_CHECK);
                (floor, check, e, 1.0 - e, 1.0 - e, 0.5 - 0.15 * e)
            } else {
                let e = smooth((t - c1) / PICK_STOW);
                (check, Tgt::Hold, e, 0.0, 0.0, 0.35 * (1.0 - e))
            };
            ap.left = Some((from, to, w));
            ap.squat = squat * low;
            ap.lean = lean * (0.35 + 0.65 * low);
            ap.look = look;
            ap.ads_cap = 0.0;
            ap.pitch = -0.25 * squat; // muzzle down while crouched
        }
        if let Some(t) = self.kick {
            let kp = if t < KICK_WINDUP {
                KickPose { chamber: smooth(t / KICK_WINDUP), extend: 0.0 }
            } else if t < KICK_WINDUP + KICK_STRIKE {
                KickPose { chamber: 1.0, extend: smooth((t - KICK_WINDUP) / (KICK_STRIKE * 0.66)) }
            } else {
                let u = (t - KICK_WINDUP - KICK_STRIKE) / KICK_RECOVER;
                KickPose { chamber: 1.0 - smooth((u - 0.3) / 0.7), extend: 1.0 - smooth(u / 0.55) }
            };
            ap.kick = Some(kp);
            ap.ads_cap = ap.ads_cap.min(1.0 - kp.chamber.max(kp.extend));
        }
        ap
    }
}

/// Prop state of a running reload at its clock.
pub fn reload_props(r: &ReloadRun) -> PropState {
    let p = &r.plan;
    let t = r.t;
    let mut s = PropState { mag_in: true, ..Default::default() };
    let at = |u: f32| u * p.total;
    match p.class {
        ReloadClass::PistolMag | ReloadClass::SmgMag | ReloadClass::RifleMag => {
            let (out, grab, inn, rack) = if p.class == ReloadClass::PistolMag { (0.10, 0.42, 0.76, 0.92) } else { (0.14, 0.46, 0.74, 0.92) };
            s.mag_in = t < at(out) || t >= at(inn);
            s.mag_in_hand = t >= at(grab) && t < at(inn);
            s.rack01 = 1.0 - ((t - at(rack)).abs() / (0.07 * p.total)).min(1.0);
        }
        ReloadClass::RevolverSpeedLoader => {
            s.open01 = if t < at(0.12) { smooth(t / at(0.12)) } else if t < at(0.88) { 1.0 } else { 1.0 - smooth((t - at(0.88)) / at(0.06)) };
            s.mag_in_hand = t >= at(0.49) && t < at(0.84);
        }
        ReloadClass::BreakAction => {
            s.open01 = if t < at(0.14) { smooth(t / at(0.14)) } else if t < at(0.88) { 1.0 } else { 0.0 };
            s.mag_in_hand = t >= at(0.46) && t < at(0.72);
        }
        ReloadClass::BoltAction | ReloadClass::ShotgunShells => {
            if p.class == ReloadClass::BoltAction {
                let close = r.post_at + 0.6 * p.post;
                s.open01 = if t < p.pre { smooth((t / p.pre.max(1e-3) - 0.5) / 0.5) } else if t < close { 1.0 } else { 0.0 };
            } else {
                let rack = r.post_at + 0.62 * p.post;
                s.rack01 = 1.0 - ((t - rack).abs() / (0.18 * p.post)).min(1.0);
            }
            if t >= p.pre && t < r.post_at {
                let u = ((t - p.pre) / p.shell_s.max(1e-3)).fract();
                s.mag_in_hand = (0.45..0.85).contains(&u);
            }
        }
    }
    s
}

/// The kick's ankle target relative to the right hip (character-local axes, facing -Z, +Y up), from the
/// planted ankle (`rest`), for a leg of length `leg`: chambered knee (thigh ~70 deg up, shin hanging),
/// then a push kick (heel forward at ~hip height minus a third of the leg).
pub fn kick_ankle(rest: Vec3, leg: f32, kp: KickPose) -> Vec3 {
    let chamber = Vec3::new(0.02 * leg, -0.48 * leg, -0.32 * leg);
    let strike = Vec3::new(0.03 * leg, -0.38 * leg, -0.88 * leg);
    let c = rest.lerp(chamber, kp.chamber);
    c.lerp(strike, kp.extend)
}
