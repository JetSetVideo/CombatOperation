//! Wave 8, lane MIND. N1 N2 in the game: who searches where (`think`), how he walks there (`walk`, `go_round`), what makes him wonder
//! (dark room, moved door, dead siren, searchlight, missing friend), and the shared last known position (`Ghost`).
//!
//! `think` runs between `snapshot_bots` and `brain`. It has no query for the player on purpose: everything it knows about the agent
//! comes from the guards' `Mind`s and from `Switched`, `DoorC`, `BeamCaught`. Laws: `co_ai::hunt`.
use super::*;
use co_ai::hunt::{self as law, Areas, HuntLaw, HuntMap, Lkp, Part, Walk};
use co_ai::Cause;

/// Rays per frame for "is he there?", all guards together.
const LOOK_RAYS: usize = 8;
/// Next places chosen per frame, all guards together.
const PLANS: usize = 1;
const REGROUP_S: f32 = 0.5;
/// Microseconds per frame for the area map after something fell or was built.
const REBUILD_US: u128 = 50;
/// Maps begun per frame, all guards together: one alarm gives all of them a new place at once.
const SEEDS: usize = 2;
const FLANK_PAUSE_S: f32 = 20.0;
const FLANK_MAX_S: f32 = 30.0;
/// Seconds at the switch or the door.
const ERRAND_WORK_S: f32 = 0.8;
/// Suspicious / Searching (`MindParams::enter` 0.25 / 0.5).
const ODD_LEVEL: f32 = 0.4;
const ODD_HIGH: f32 = 0.55;
const DOOR_SEE_M: f32 = 12.0;
const DOOR_MOVED: f32 = 0.25;
const POST_SEE_M: f32 = 22.0;
/// A round or dart that lands within this time of being seen in the air is that one, s.
const FLIGHT_S: f32 = 1.0;
/// Rounds closer together than this are one shooter in one place, s.
const SAME_SHOT_S: f32 = 1.0;

/// Something to put right on the way: the light, the door.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Errand {
    pub id: u32,
    pub at: Vec3,
    pub work: f32,
}

#[derive(Clone, Debug, Default)]
pub struct ManRt {
    pub id: u32,
    pos: Vec3,
    yaw: f32,
    was: Alert,
    pub map: HuntMap,
    pub part: Part,
    /// Lead: where he looks next, the suspicion there when he chose it, seconds since.
    pub goal: Option<(usize, Vec3, f32)>,
    goal_t: f32,
    /// The plan changed: forget the old path.
    fresh: bool,
    arrived: bool,
    /// Anchor: the way out he holds.
    pub hold: Option<Vec3>,
    /// Flank: way round, last seen place, seconds, first leg done.
    pub round: Option<(Vec3, Vec3, f32, bool)>,
    /// Lead of two: he waits until the other is round.
    holds: bool,
    pub doubt: f32,
    clock: f32,
    checked: f32,
    pub errand: Option<Errand>,
    odd: Option<(f32, Vec3, Cause)>,
    word: Option<(Vec3, f32)>,
    /// Where he thinks the last round came from: (place, certainty, back along it, time).
    shot: Option<(Vec3, f32, Vec3, f32)>,
    shots: u32,
    /// His gun was shot out of his hands: the way that round flew.
    lost_gun: Option<Vec3>,
    /// (friend, seconds he has been missing from a post this man can see).
    away: Vec<(u32, f32)>,
}

#[derive(Resource)]
pub struct HuntRt {
    pub n1: bool,
    pub n2: bool,
    pub law: HuntLaw,
    pub areas: Areas,
    version: u32,
    pub men: Vec<ManRt>,
    walk: Walk,
    back: Walk,
    regroup: f32,
    tick: usize,
    flank_wait: f32,
    /// Switch -> how often a hand put it out.
    dark: Vec<(u32, u32)>,
    /// Doors somebody wonders about already, until they are as they were.
    doors: Vec<u32>,
    gone: Vec<u32>,
    push: Vec<Errand2>,
    test: Option<Vec<f32>>,
    /// The way each shooter's last round flew, and when.
    flights: Vec<(EntityId, Vec3, f32)>,
    /// GOLIATH, once his brain runs: his fire is a friend's.
    pub robot: Option<EntityId>,
    pub guesses: u32,
    // telemetry
    pub looks: u32,
    /// Places he could see from afar to be empty.
    pub cleared: u32,
    pub words: u32,
    pub flanks: u32,
    pub odds: [u32; 5],
    pub errands_done: u32,
    pub doubts: u32,
    pub us: f64,
    pub us_max: f64,
    /// The same without what other programs took: ours alone.
    pub cpu: f64,
    pub cpu_max: f64,
}

type Errand2 = (u32, u32, Vec3);

impl Default for HuntRt {
    fn default() -> Self {
        HuntRt { n1: !w8_off("N1"), n2: !w8_off("N2"), law: default(), areas: default(), version: 0, men: vec![], walk: default(), back: default(), regroup: 0.0, tick: 0, flank_wait: 0.0, dark: vec![], doors: vec![], gone: vec![], push: vec![], test: None, flights: vec![], robot: None, guesses: 0, looks: 0, cleared: 0, words: 0, flanks: 0, odds: [0; 5], errands_done: 0, doubts: 0, us: 0.0, us_max: 0.0, cpu: 0.0, cpu_max: 0.0 }
    }
}

impl HuntRt {
    pub fn man(&self, id: u32) -> Option<&ManRt> {
        self.men.iter().find(|m| m.id == id)
    }
    fn man_mut(&mut self, id: u32) -> Option<&mut ManRt> {
        self.men.iter_mut().find(|m| m.id == id)
    }

    /// What `think` found for him: (something odd, a friend's word).
    #[allow(clippy::type_complexity)]
    pub fn news(&mut self, id: u32) -> (Option<(f32, Vec3, Cause)>, Option<(Vec3, f32)>) {
        self.man_mut(id).map_or((None, None), |m| (m.odd.take(), m.word.take()))
    }

    /// A round or a dart of `by` is in the air.
    pub fn flies(&mut self, by: EntityId, dir: Vec3, now: f32) {
        self.flights.retain(|f| f.0 != by && now - f.2 < FLIGHT_S);
        self.flights.push((by, dir, now));
    }

    pub fn flight(&self, by: EntityId, now: f32) -> Option<Vec3> {
        self.flights.iter().find(|f| f.0 == by && now - f.2 < FLIGHT_S).map(|f| f.1)
    }

    /// Row N1: hit, nearly hit or cracked at by somebody he does not see. The place he turns to, and how sure he is if it is a
    /// guess. Hit, crack and near miss of one round give one answer. No position of the agent goes in here.
    #[allow(clippy::too_many_arguments)]
    pub fn shooter(&mut self, id: u32, feet: Vec3, dir: Option<Vec3>, heard: Option<Vec3>, m: &Mind, solids: &WorldSolids, now: f32) -> (Vec3, Option<f32>) {
        if let Some(p) = heard {
            return (p, None);
        }
        let k = self.law;
        let back = -dir.unwrap_or(Vec3::ZERO).with_y(0.0).normalize_or_zero();
        let Some(me) = self.man_mut(id) else { return (feet, Some(k.guess0)) };
        if let Some(s) = me.shot.as_mut().filter(|s| now - s.3 < SAME_SHOT_S && (back == Vec3::ZERO || s.2.dot(back) > 0.9)) {
            s.3 = now;
            return (s.0, Some(s.1));
        }
        me.shots += 1;
        let (mut p, mut sure) = law::guess_shooter(feet, -back, None, id.wrapping_mul(977) + me.shots, &k);
        // The round did not come out of a wall.
        let to = p - feet;
        if let Some(h) = solids.raycast(&Ray::new(feet + Vec3::Y * 1.2, to.normalize_or(Vec3::X)), to.length()) {
            p = feet + to.normalize_or_zero() * (h.1.t_enter - 0.6).max(0.0);
        }
        // He saw or heard him over there a moment ago: that is better than a guess.
        if let Some(l) = Lkp::of(m).filter(|l| l.certainty(&k) > sure && (l.pos - feet).with_y(0.0).normalize_or_zero().dot(back) > 0.87) {
            (p, sure) = (l.pos, l.certainty(&k));
        }
        me.shot = Some((p, sure, back, now));
        self.guesses += 1;
        (p, Some(sure))
    }

    /// His fresh idea where the last round came from (a hole in the wall beside him does not change it).
    pub fn shot_from(&self, id: u32, now: f32) -> Option<(Vec3, f32)> {
        self.man(id).and_then(|m| m.shot).filter(|s| now - s.3 < SAME_SHOT_S).map(|s| (s.0, s.1))
    }

    pub fn lost_gun(&mut self, id: u32) -> Option<Vec3> {
        self.man_mut(id).and_then(|m| m.lost_gun.take())
    }

    pub fn errand(&self, id: u32) -> bool {
        self.n2 && self.man(id).is_some_and(|m| m.errand.is_some())
    }

    pub fn goes_round(&self, id: u32) -> bool {
        self.n1 && self.man(id).is_some_and(|m| m.round.is_some())
    }

    /// Doubt: the extra turn of his head on his rounds.
    pub fn doubt_turn(&self, id: u32) -> f32 {
        self.man(id).filter(|m| m.doubt > 0.0).map_or(0.0, |m| law::doubt_turn(m.clock, &self.law))
    }

    /// His part in the search changes what `behaviour::choose` wanted. Fleeing, hiding, the alarm, the challenge stay above it.
    pub fn act(&self, id: u32, act: Activity, m: &Mind, reached: bool) -> Activity {
        let Some(p) = self.man(id).filter(|p| self.n1 && p.part != Part::None && !m.seeing) else { return act };
        match (m.state, act) {
            (Alert::Searching, Activity::Investigate) if p.part == Part::Lead && p.goal.is_none() => act,
            (Alert::Searching, Activity::Investigate | Activity::Search) => Activity::Search,
            (Alert::Alerted, Activity::TakeCover | Activity::Peek | Activity::Search) if m.unseen_time > self.law.after_s => match p.part {
                Part::Flank if p.round.is_some() => Activity::Flank,
                Part::Lead if p.holds => if act == Activity::Search { Activity::Stare } else { act },
                Part::Lead if !reached => Activity::Investigate,
                Part::Lead | Part::Follow(_) => Activity::Search,
                _ => act,
            },
            _ => act,
        }
    }
}

struct Info {
    id: u32,
    eye: Vec3,
    pos: Vec3,
    gaze: f32,
    state: Alert,
    seeing: bool,
    /// Awake, free, on his feet, thinking for himself.
    ok: bool,
    armed: bool,
    radio: bool,
    recruit: bool,
    fixed: bool,
    lkp: Option<Lkp>,
    seen: Option<(Vec3, f32)>,
    light: f32,
    /// A man who stands at one post.
    post: Option<Vec3>,
}

/// `Occ` for several looks of one man that end within `r` metres of his eye: only what stands there is asked. Same answers.
enum Near<'a> {
    Few(co_ai::SolidList),
    /// A height patch (it has no box) is near: ask the level.
    All(Occ<'a>),
}

impl<'a> Near<'a> {
    fn new(solids: &'a WorldSolids, eye: Vec3, r: f32) -> Self {
        let hill = |p: &co_core::HeightPatch| {
            let q = Vec3::new(eye.x.clamp(p.min[0], p.max()[0]), eye.y, eye.z.clamp(p.min[1], p.max()[1]));
            q.distance(eye) <= r + 0.01
        };
        if solids.terrain.patches.iter().any(hill) {
            return Near::All(Occ(solids));
        }
        let r2 = (r + 0.01) * (r + 0.01);
        Near::Few(co_ai::SolidList(solids.solids.iter().filter(|s| s.alive && eye.distance_squared(eye.clamp(s.aabb.min, s.aabb.max)) < r2).map(|s| (s.aabb, s.material)).collect()))
    }
}

impl Occluder for Near<'_> {
    fn first_hit(&self, ray: &Ray, max_t: f32) -> Option<(MaterialId, RayHit)> {
        match self {
            Near::Few(l) => l.first_hit(ray, max_t),
            Near::All(o) => o.first_hit(ray, max_t),
        }
    }
}

pub(super) fn has_radio(role: Role, rank: Rank) -> bool {
    role == Role::Officer || rank == Rank::Elite
}

/// Can one tell the other WHERE? (place, has a radio) of both. A shout or a shot carries much further, but only says "here".
pub(super) fn can_talk(k: &HuntLaw, a: (Vec3, bool), b: (Vec3, bool)) -> bool {
    (a.0.distance(b.0) < k.voice_m && (a.0.y - b.0.y).abs() < 4.0) || (a.1 && b.1)
}

fn sees_point(occ: &Occ, i: &Info, p: Vec3, range: f32, half_deg: f32) -> bool {
    let to = p - i.eye;
    to.length() < range && to.with_y(0.0).normalize_or_zero().dot(sn::yaw_forward(i.gaze)) > half_deg.to_radians().cos() && co_ai::visual_transmission(occ, i.eye, p) > 0.5
}

/// Did one of the lamps on this wire light the place where he stands?
fn under_lamp(wl: &WorldLights, wire: &[u32], occ: &Occ, i: &Info) -> bool {
    wl.lights.iter().filter(|l| l.powered_by.is_some_and(|p| wire.contains(&p))).any(|l| l.pos.distance(i.eye) < l.range && (l.pos.y - i.pos.y).abs() < 6.0 && co_ai::visual_transmission(occ, i.eye, l.pos - Vec3::Y * 0.3) > 0.3)
}

/// QA `CO_HUNT8_TEST=4,20`: at these seconds the agent's hand puts out the first switch with a calm guard under its lamps.
fn test_dark(h: &mut HuntRt, now: f32, info: &[Info], occ: &Occ, wl: Option<&WorldLights>, things: &Query<(&InteractiveC, &GlobalTransform, Option<&DoorC>)>, push: &mut EventWriter<DoorPush>) {
    let due = h.test.get_or_insert_with(|| std::env::var("CO_HUNT8_TEST").map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect()).unwrap_or_default());
    if due.first().is_none_or(|t| now < *t) {
        return;
    }
    due.remove(0);
    let Some(wl) = wl else { return };
    for (ic, at, _) in things.iter().filter(|t| t.0.kind == co_world::InteractiveKind::LightSwitch && t.0.on) {
        if let Some(i) = info.iter().find(|i| i.ok && i.state <= Alert::Suspicious && under_lamp(wl, &ic.links, occ, i)) {
            eprintln!("[hunt] {now:.1} test: switch {} at {:?} goes out, guard {} stands under it at {:?}", ic.id, at.translation(), i.id, i.pos);
            push.write(DoorPush { id: ic.id, by: EntityId(1), from: at.translation(), force: 0.0 });
            return;
        }
    }
    eprintln!("[hunt] {now:.1} test: no switch with a guard under its lamps");
}

/// Processor time of this thread, us. Unlike a wall clock it stands still while other programs have the core.
fn cpu_us() -> f64 {
    #[cfg(unix)]
    {
        #[repr(C)]
        struct Timespec(i64, i64);
        unsafe extern "C" {
            fn clock_gettime(clock: i32, t: *mut Timespec) -> i32;
        }
        let mut t = Timespec(0, 0);
        let thread = if cfg!(target_os = "macos") { 16 } else { 3 };
        // SAFETY: writes one timespec into `t`; CLOCK_THREAD_CPUTIME_ID exists on both systems.
        if unsafe { clock_gettime(thread, &mut t) } == 0 {
            return t.0 as f64 * 1e6 + t.1 as f64 * 1e-3;
        }
    }
    0.0
}

/// One frame of believing. Never reads the agent.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn think(
    time: Res<Time>,
    solids: Res<WorldSolids>,
    nav: Res<NavRes>,
    lights: Option<Res<WorldLights>>,
    beams: Res<Beams>,
    mut ai: ResMut<AiWorld>,
    mut ghost: ResMut<Ghost>,
    (mut switched, mut caught, mut push, mut events): (EventReader<Switched>, EventReader<BeamCaught>, EventWriter<DoorPush>, EventWriter<SimEvent>),
    things: Query<(&InteractiveC, &GlobalTransform, Option<&DoorC>)>,
    men: Query<(&Actor, &Transform, &Kinematics, &Brain, &Health, &StealthSignature, Option<&ConditionC>, Has<Puppet>, Has<Entering>), With<Bot>>,
    (darts, mut disarmed): (Option<Res<crate::plugins::ballistics::darts::Darts>>, EventReader<Disarmed>),
    mut tel: ResMut<Telemetry>,
) {
    let alarm = ai.alarm_raised;
    let h = &mut ai.hunt;
    let (t0, c0) = (std::time::Instant::now(), cpu_us());
    if !h.n1 && !h.n2 {
        switched.clear();
        caught.clear();
        disarmed.clear();
        return;
    }
    let dt = guard_dt(time.delta_secs(), w6_off("I3"));
    let k = h.law;
    let occ = Occ(&solids);
    h.tick += 1;
    // --- The level in areas: once at load, later only what changed.
    if let Some(g) = nav.grid.as_ref().filter(|g| h.n1 && g.version != h.version) {
        if !h.areas.is_empty() && g.version == h.version + 1 {
            nav.changed.iter().for_each(|r| h.areas.rebuild(g, r.min, r.max));
        } else {
            h.areas = Areas::build(g);
        }
        h.version = g.version;
    }
    if let (true, Some(g)) = (h.n1, nav.grid.as_ref()) {
        let t = std::time::Instant::now();
        while h.areas.work(g) && t.elapsed().as_micros() < REBUILD_US {}
    }
    // --- Who is there.
    let info: Vec<Info> = men
        .iter()
        .map(|(a, tf, kin, b, hp, sig, cond, puppet, entering)| Info {
            id: a.id.0,
            eye: tf.translation + Vec3::Y * map_stance(kin.stance).eye_height(),
            pos: tf.translation,
            gaze: b.gaze_yaw,
            state: b.mind.state,
            seeing: b.mind.seeing,
            ok: hp.alive && !puppet && !entering && b.w6.groggy <= 0.0 && b.down <= 0.0 && cond.is_none_or(|c| c.kind == CondKind::Fine),
            armed: b.role.armed() && b.w6.dis.is_none(),
            radio: has_radio(b.role, b.w6.rank),
            recruit: b.w6.rank == Rank::Recruit,
            fixed: matches!(b.role, Role::Sniper | Role::Heavy),
            lkp: Lkp::of(&b.mind),
            seen: b.mind.seen_at.map(|p| (p, b.mind.seen_age)),
            light: sig.light_level,
            post: (b.patrol.len() < 2 && b.role != Role::Dog).then_some(b.home),
        })
        .collect();
    h.men.retain(|m| info.iter().any(|i| i.id == m.id));
    for i in &info {
        if !h.men.iter().any(|m| m.id == i.id) {
            let clock = (i.id % 7) as f32;
            h.men.push(ManRt { id: i.id, clock, ..default() });
        }
    }
    for d in darts.iter().flat_map(|d| &d.0) {
        h.flies(d.shooter, d.vel.normalize_or_zero(), time.elapsed_secs());
    }
    for e in disarmed.read() {
        if let Some(m) = h.man_mut(e.victim.0) {
            m.lost_gun = Some(e.dir);
        }
    }
    // Same order as `info`.
    h.men.sort_by_key(|m| info.iter().position(|i| i.id == m.id));
    for (m, i) in h.men.iter_mut().zip(&info) {
        (m.pos, m.yaw) = (i.pos, i.gaze);
        m.clock += dt;
        m.checked += dt;
        m.goal_t += dt;
        m.doubt = (m.doubt - dt).max(0.0);
        if m.was >= Alert::Searching && i.state <= Alert::Suspicious && h.n1 {
            m.doubt = k.doubt_s;
            m.clock = 0.0;
            h.doubts += 1;
        }
        m.was = i.state;
        if i.state < Alert::Searching || !i.ok || !h.n1 {
            if m.map.seeded {
                m.map.clear();
            }
            (m.part, m.goal, m.hold, m.round, m.holds) = (Part::None, None, None, None, false);
        }
        if i.state > Alert::Suspicious || !i.ok {
            m.errand = None;
        }
    }
    if let (true, Some(g)) = (h.n1 && !h.areas.is_empty(), nav.grid.as_ref()) {
        search(h, &info, g, &solids, dt);
    }
    test_dark(h, time.elapsed_secs(), &info, &occ, lights.as_deref(), &things, &mut push);
    if h.n2 {
        wonder(h, &info, &occ, lights.as_deref(), &beams, &mut switched, &mut caught, &mut events, &things, alarm);
        for (id, by, from) in h.push.drain(..) {
            push.write(DoorPush { id, by: EntityId(by), from, force: 0.0 });
        }
    } else {
        switched.clear();
        caught.clear();
    }
    // --- What they believe together: the surest of them; nothing to draw while one of them has him before his eyes.
    let hunters = info.iter().filter(|i| i.ok && i.state >= Alert::Searching && i.lkp.is_some()).count();
    let best = info.iter().filter(|i| i.ok && i.state >= Alert::Searching).filter_map(|i| i.lkp).max_by(|a, b| a.certainty(&k).total_cmp(&b.certainty(&k)));
    *ghost = match best.filter(|_| h.n1 && !info.iter().any(|i| i.ok && i.seeing)) {
        Some(l) => Ghost { pos: l.pos, yaw: if l.dir == Vec3::ZERO { ghost.yaw } else { sn::yaw_toward(l.dir) }, sure: l.certainty(&k), age_s: l.age, hunters: hunters as u8 },
        None => Ghost { yaw: ghost.yaw, ..default() },
    };
    h.us = t0.elapsed().as_secs_f64() * 1e6;
    h.cpu = cpu_us() - c0;
    // The first frames build the areas.
    if h.tick > 30 {
        h.us_max = h.us_max.max(h.us);
        h.cpu_max = h.cpu_max.max(h.cpu);
    }
    let n = |f: fn(&Part) -> bool| h.men.iter().filter(|m| f(&m.part)).count() as f64;
    for (key, v) in [
        ("hunt_us", h.us),
        ("hunt_us_max", h.us_max),
        ("hunt_cpu", h.cpu),
        ("hunt_cpu_max", h.cpu_max),
        ("hunt_lead", n(|p| *p == Part::Lead)),
        ("hunt_follow", n(|p| matches!(p, Part::Follow(_)))),
        ("hunt_anchor", n(|p| *p == Part::Anchor)),
        ("hunt_flank", n(|p| *p == Part::Flank)),
        ("hunt_flanks", h.flanks as f64),
        ("hunt_looks", h.looks as f64),
        ("hunt_cleared", h.cleared as f64),
        ("hunt_guesses", h.guesses as f64),
        ("hunt_words", h.words as f64),
        ("hunt_doubts", h.doubts as f64),
        ("hunt_doubt_n", h.men.iter().filter(|m| m.doubt > 0.0).count() as f64),
        ("hunt_errands", h.errands_done as f64),
        ("hunt_dark", h.odds[0] as f64),
        ("hunt_door", h.odds[1] as f64),
        ("hunt_siren", h.odds[2] as f64),
        ("hunt_missing", h.odds[3] as f64),
        ("hunt_beam", h.odds[4] as f64),
        ("ghost_sure", ghost.sure as f64),
        ("ghost_x", ghost.pos.x as f64),
        ("ghost_z", ghost.pos.z as f64),
        ("ghost_hunters", ghost.hunters as f64),
    ] {
        tset(&mut tel, key, v);
    }
}

/// N1: maps, groups, parts, next places.
fn search(h: &mut HuntRt, info: &[Info], g: &NavGrid, solids: &WorldSolids, dt: f32) {
    let k = h.law;
    let HuntRt { areas: ar, men, walk, back, .. } = h;
    let mut seeds = SEEDS;
    for (m, i) in men.iter_mut().zip(info) {
        let Some(l) = i.lkp.filter(|_| i.ok && i.state >= Alert::Searching) else { continue };
        if l.age < 0.25 {
            // Fresh evidence every frame (he sees, he hears): the map starts when it stops.
            if m.map.seeded {
                m.map.clear();
                (m.goal, m.hold) = (None, None);
            }
            continue;
        }
        if !m.map.seeded || m.map.origin().pos.distance(l.pos) > 1.0 {
            // What he misses while he waits for his turn, `seed` catches up.
            if seeds == 0 {
                continue;
            }
            seeds -= 1;
            m.map.seed(ar, g, &l, &k, i.pos);
            m.map.stagger((i.id % 14) as f32 / 14.0 * ar.size / k.run_v.max(0.1));
            (m.goal, m.hold, m.fresh) = (None, None, true);
        } else {
            m.map.spread(ar, &k, dt);
        }
        if std::mem::take(&mut m.arrived) {
            if let Some((a, ..)) = m.goal.take() {
                m.map.visited(a);
                h.looks += 1;
            }
        }
        // From here he can see that nobody is there: no need to walk on (the last steps he does walk, or he looks undecided).
        if m.goal_t > 2.0 && m.goal.is_some_and(|(a, at, p0)| m.map.p(a) < 0.1 * p0 && at.distance(i.pos) > 4.0) {
            m.goal = None;
            h.cleared += 1;
        }
    }
    // Eyes: a few rays for one or two men a frame.
    let n = info.len().max(1);
    let mut rays = LOOK_RAYS;
    for j in 0..n {
        let i = (h.tick + j) % n;
        if rays == 0 || i >= info.len() {
            break;
        }
        if men[i].map.seeded && !info[i].seeing {
            let (eye, n) = (info[i].eye, rays.min(LOOK_RAYS / 2));
            let near = Near::new(solids, eye, k.look_m);
            rays -= men[i].map.look(ar, &k, eye, sn::yaw_forward(info[i].gaze), info[i].light, n, |p| co_ai::visual_transmission(&near, eye, p) > 0.5);
        }
    }
    h.flank_wait -= dt;
    for m in men.iter_mut() {
        if let Some(r) = m.round.as_mut() {
            r.2 += dt;
            if r.2 > FLANK_MAX_S {
                m.round = None;
                m.part = Part::None;
            }
        }
    }
    h.regroup -= dt;
    if h.regroup <= 0.0 {
        h.regroup = REGROUP_S;
        group(men, info, ar, g, walk, back, &k, &mut h.words, &mut h.flanks, &mut h.flank_wait, h.tick);
    }
    // Next places, `PLANS` a frame.
    let mut plans = PLANS;
    for j in 0..n {
        let i = (h.tick + j) % n;
        if plans == 0 || i >= info.len() {
            break;
        }
        let m = &men[i];
        let need = m.map.seeded && match m.part {
            Part::Lead => m.goal.is_none(),
            Part::Anchor => m.hold.is_none(),
            _ => false,
        };
        if !need {
            continue;
        }
        plans -= 1;
        let taken: Vec<Vec3> = men.iter().filter(|o| o.id != m.id).flat_map(|o| [o.goal.map(|g| g.1), o.hold, o.round.map(|r| r.0)]).flatten().collect();
        if m.part == Part::Lead {
            let next = m.map.next_look(ar, g, walk, &k, info[i].pos, &taken).map(|(a, p)| (a, p, m.map.p(a)));
            let m = &mut men[i];
            (m.goal, m.goal_t, m.fresh) = (next, 0.0, true);
        } else {
            let at = if info[i].fixed { Some(info[i].pos) } else { law::exit_near(ar, g, walk, back, &k, m.map.origin(), &taken) };
            let m = &mut men[i];
            (m.hold, m.fresh) = (at.or(Some(info[i].pos)), true);
        }
    }
}

/// Who can talk to whom, what they tell each other, who does what.
#[allow(clippy::too_many_arguments)]
fn group(men: &mut [ManRt], info: &[Info], ar: &Areas, g: &NavGrid, walk: &mut Walk, back: &mut Walk, k: &HuntLaw, words: &mut u32, flanks: &mut u32, flank_wait: &mut f32, tick: usize) {
    let hunts = |i: &Info| i.ok && i.armed && i.state >= Alert::Searching;
    let talk = |a: &Info, b: &Info| can_talk(k, (a.pos, a.radio), (b.pos, b.radio));
    let mut left: Vec<usize> = (0..info.len()).filter(|i| hunts(&info[*i])).collect();
    while let Some(first) = left.pop() {
        let mut team = vec![first];
        let mut at = 0;
        while at < team.len() {
            let a = team[at];
            left.retain(|b| {
                let near = talk(&info[a], &info[*b]);
                if near {
                    team.push(*b);
                }
                !near
            });
            at += 1;
        }
        team.sort_unstable();
        // One word is enough: the surest tells the others where.
        let sure = |i: usize| info[i].lkp.map_or(0.0, |l| l.certainty(k));
        let best = *team.iter().max_by(|a, b| sure(**a).total_cmp(&sure(**b))).unwrap();
        if let Some(l) = info[best].lkp {
            for &i in team.iter().filter(|i| **i != best && !info[**i].seeing) {
                let poorer = sure(i) < sure(best).min(k.word0);
                if poorer && info[i].lkp.is_none_or(|x| x.pos.distance(l.pos) > 3.0) {
                    men[i].word = Some((l.pos, l.age));
                    *words += 1;
                }
            }
        }
        // They compare notes: each with one other man per turn.
        for j in 0..team.len() {
            let (a, b) = (team[j], team[(j + 1 + (tick / 7) % team.len()) % team.len()]);
            if a != b && men[a].map.seeded && men[b].map.seeded && men[a].map.origin().pos.distance(men[b].map.origin().pos) < 3.0 {
                let other = std::mem::take(&mut men[b].map);
                men[a].map.compare(&other);
                men[b].map = other;
            }
        }
        // Parts for those who neither see him nor fight.
        let free: Vec<usize> = team.iter().copied().filter(|i| !info[*i].seeing && info[*i].state != Alert::Combat && men[*i].map.seeded).collect();
        for &i in team.iter().filter(|i| !free.contains(i)) {
            (men[i].part, men[i].goal, men[i].hold, men[i].round, men[i].holds) = (Part::None, None, None, None, false);
        }
        if free.is_empty() {
            continue;
        }
        let seen = team.iter().filter_map(|i| info[*i].seen).min_by(|a, b| a.1.total_cmp(&b.1)).map(|s| s.0);
        let busy = men.iter().any(|m| m.round.is_some() && !free.iter().any(|i| men[*i].id == m.id));
        let going = free.iter().any(|i| men[*i].round.is_some());
        let may = seen.is_some() && !busy && (going || *flank_wait <= 0.0);
        let cards: Vec<law::Man> = free
            .iter()
            .map(|&i| law::Man { id: info[i].id, pos: info[i].pos, recruit: info[i].recruit, fixed: info[i].fixed, sure: sure(i), hunts: info[i].state == Alert::Alerted && seen.is_some(), old: men[i].part })
            .collect();
        let parts = law::cast(&cards, may);
        let holder = parts.iter().find(|p| p.1 == Part::Lead).and_then(|p| info.iter().find(|i| i.id == p.0)).map(|i| i.pos);
        for (id, mut part) in parts.iter().copied() {
            let i = info.iter().position(|x| x.id == id).unwrap();
            if part == Part::Flank && men[i].round.is_none() {
                let way = holder.zip(seen).and_then(|(h, s)| law::flank_way(ar, g, walk, back, k, info[i].pos, s, h).map(|v| (v, s)));
                if let Some((v, s)) = way {
                    men[i].round = Some((v, s, 0.0, false));
                    men[i].fresh = true;
                    *flanks += 1;
                } else {
                    part = Part::Anchor;
                }
                *flank_wait = FLANK_PAUSE_S;
            }
            if men[i].part != part {
                (men[i].goal, men[i].hold, men[i].fresh) = (None, None, true);
                if part != Part::Flank {
                    men[i].round = None;
                }
                men[i].part = part;
            }
        }
        // Two men only: the one before the door waits for the one who goes round.
        let waits = parts.len() == 2 && free.iter().any(|i| men[*i].round.is_some_and(|r| !r.3));
        for &i in &free {
            men[i].holds = waits && men[i].part == Part::Lead;
        }
    }
}

/// N2: things that are not as they should be.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn wonder(h: &mut HuntRt, info: &[Info], occ: &Occ, lights: Option<&WorldLights>, beams: &Beams, switched: &mut EventReader<Switched>, caught: &mut EventReader<BeamCaught>, events: &mut EventWriter<SimEvent>, things: &Query<(&InteractiveC, &GlobalTransform, Option<&DoorC>)>, alarm: bool) {
    let calm = |i: &Info| i.ok && i.state <= Alert::Suspicious;
    let nearest = |p: Vec3, f: &dyn Fn(&Info) -> bool| info.iter().enumerate().filter(|(_, i)| f(i)).min_by(|a, b| a.1.pos.distance(p).total_cmp(&b.1.pos.distance(p))).map(|x| x.0);
    for s in switched.read() {
        let by_guard = info.iter().any(|i| i.id == s.by.0);
        if s.on {
            h.men.iter_mut().filter(|m| m.errand.is_some_and(|e| e.id == s.id)).for_each(|m| m.errand = None);
            continue;
        }
        if by_guard {
            continue;
        }
        // Everything on this wire.
        let mut wire = vec![s.id];
        let mut j = 0;
        while j < wire.len() && wire.len() < 64 {
            if let Some((ic, ..)) = things.iter().find(|t| t.0.id == wire[j]) {
                for l in &ic.links {
                    if !wire.contains(l) {
                        wire.push(*l);
                    }
                }
            }
            j += 1;
        }
        let siren = s.kind == co_world::InteractiveKind::Alarm || things.iter().any(|t| t.0.kind == co_world::InteractiveKind::Alarm && wire.contains(&t.0.id));
        if siren && alarm {
            // It stops in the middle of its word: whoever is nearest to the hand goes and looks.
            if let Some(i) = nearest(s.pos, &|i| i.ok && i.armed && !i.seeing && i.state < Alert::Combat && i.pos.distance(s.pos) < 60.0) {
                h.men[i].odd = Some((ODD_HIGH, s.pos, Cause::Siren));
                h.odds[2] += 1;
            }
        }
        let Some(wl) = lights else { continue };
        if let Some(i) = nearest(s.pos, &|i| calm(i) && under_lamp(wl, &wire, occ, i)) {
            let times = match h.dark.iter_mut().find(|d| d.0 == s.id) {
                Some(d) => {
                    d.1 += 1;
                    d.1
                }
                None => {
                    h.dark.push((s.id, 1));
                    1
                }
            };
            h.men[i].errand = Some(Errand { id: s.id, at: s.pos, work: 0.0 });
            h.odds[0] += 1;
            if times > 1 {
                // Once is a fuse, twice is a hand.
                h.men[i].odd = Some((ODD_LEVEL, s.pos, Cause::Dark));
            }
        }
    }
    for c in caught.read() {
        let op = beams.0.get(c.beam).and_then(|b| b.operator).map(|e| e.0);
        let mut told = 0;
        for (m, i) in h.men.iter_mut().zip(info) {
            if i.ok && i.state < Alert::Combat && (op == Some(i.id) || sees_point(occ, i, c.pos + Vec3::Y, 35.0, 90.0)) {
                m.odd = Some((ODD_HIGH, c.pos, Cause::Beam));
                told += 1;
            }
        }
        h.odds[4] += u32::from(told > 0);
        if let Some(i) = info.iter().find(|i| op == Some(i.id) && i.ok) {
            events.write(SimEvent(GameEvent::Noise { pos: i.eye, loudness: 0.55, kind: NoiseKind::Voice, source: EntityId(i.id) }));
        }
    }
    // One man a frame looks round: doors, posts.
    if info.is_empty() {
        return;
    }
    let n = h.tick % info.len();
    let (me, since) = (&info[n], std::mem::take(&mut h.men[n].checked));
    h.doors.retain(|d| things.iter().any(|(ic, _, d8)| ic.id == *d && d8.is_some_and(|x| (x.open01 - x.guards_left01).abs() > 0.05)));
    if !calm(me) || me.state != Alert::Unaware {
        return;
    }
    for (ic, at, door) in things {
        let Some(d) = door.filter(|d| (d.open01 - d.guards_left01).abs() > DOOR_MOVED && d.speed.abs() < 0.05) else { continue };
        let at = at.translation();
        if h.doors.contains(&ic.id) || !sees_point(occ, me, d.hinge.with_y(at.y) + d.along * 0.6 + (me.eye - at).with_y(0.0).normalize_or_zero() * 0.35, DOOR_SEE_M, 55.0) {
            continue;
        }
        h.doors.push(ic.id);
        h.men[n].odd = Some((ODD_LEVEL, at.with_y(me.pos.y), Cause::Door));
        h.men[n].errand = Some(Errand { id: ic.id, at, work: 0.0 });
        h.odds[1] += 1;
        break;
    }
    for f in info {
        let Some(post) = f.post.filter(|p| f.id != me.id && !h.gone.contains(&f.id) && p.distance(me.pos) < POST_SEE_M) else { continue };
        // Alive and free, he is somewhere on duty: they know. Otherwise the place stays empty.
        let there = f.ok || f.pos.distance(post) < 2.0;
        let away = &mut h.men[n].away;
        let j = away.iter().position(|a| a.0 == f.id).unwrap_or_else(|| {
            away.push((f.id, 0.0));
            away.len() - 1
        });
        if there {
            away[j].1 = 0.0;
        } else if sees_point(occ, me, post + Vec3::Y * 1.3, POST_SEE_M, 70.0) {
            away[j].1 += since;
            if away[j].1 >= h.law.missing_s {
                h.gone.push(f.id);
                h.men[n].odd = Some((ODD_LEVEL, post, Cause::Missing));
                h.odds[3] += 1;
                break;
            }
        }
    }
}

/// `CO_AI_DEBUG=1`: the surest guard's suspicion (discs as large as the probability), every goal (diamond), the ghost (cross).
pub fn debug_draw(nav: Res<NavRes>, ai: Res<AiWorld>, ghost: Res<Ghost>, mut z: Gizmos<AiGizmos>) {
    let h = &ai.hunt;
    if !nav.debug || !h.n1 {
        return;
    }
    let flat = |p: Vec3| Isometry3d::new(p + Vec3::Y * 0.2, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
    if let Some(m) = h.men.iter().find(|m| m.map.seeded && m.part == Part::Lead) {
        let top = m.map.active.iter().map(|i| m.map.p(*i as usize)).fold(1e-6, f32::max);
        for i in &m.map.active {
            let u = (m.map.p(*i as usize) / top).sqrt();
            if u > 0.12 {
                z.circle(flat(h.areas.get(*i as usize).pos), 0.95 * u, Color::srgb(1.0, 0.55, 0.0));
            }
        }
    }
    for m in &h.men {
        let c = match m.part {
            Part::Lead => Color::srgb(1.0, 0.0, 0.0),
            Part::Anchor => Color::srgb(0.0, 0.3, 1.0),
            _ => Color::srgb(0.8, 0.0, 0.8),
        };
        for p in [m.goal.map(|g| g.1), m.hold, m.round.map(|r| r.0)].into_iter().flatten() {
            z.line(p, p + Vec3::Y * 2.5, c);
            z.line(p + Vec3::Y * 2.5, m.pos + Vec3::Y * 1.9, c);
        }
    }
    if ghost.sure > 0.02 {
        z.sphere(Isometry3d::from_translation(ghost.pos + Vec3::Y), 0.3 + 0.7 * ghost.sure, Color::WHITE);
    }
}

fn face(from: Vec3, to: Vec3) -> f32 {
    sn::yaw_toward((to - from).with_y(0.0).normalize_or_zero())
}

/// `Activity::Search`: by his part. The gaze sweeps; `br.wait` is the stop at each place.
#[allow(clippy::too_many_arguments)]
pub(super) fn walk(h: &mut HuntRt, me: u32, tf: &mut Transform, k: &mut Kinematics, br: &mut Brain, mover: &mut Mover, threat: Vec3, now: f32, look_behind_p: f32) {
    let Some(i) = h.men.iter().position(|m| m.id == me) else { return };
    let boss = match h.men[i].part {
        Part::Follow(b) => h.man(b).map(|m| (m.pos, m.yaw)),
        _ => None,
    };
    let m = &mut h.men[i];
    if std::mem::take(&mut m.fresh) {
        br.nav.clear();
    }
    let sweep = 0.9 * (now * 1.3 + br.phase).sin();
    if br.wait > 0.0 && m.part != Part::Anchor {
        br.wait -= mover.dt;
        stop(k);
        if br.w6.look_back {
            k.body_yaw += std::f32::consts::PI / SEARCH_STOP_S * mover.dt;
        }
        br.gaze_yaw = k.body_yaw + sweep;
        return;
    }
    match (m.part, boss) {
        (Part::Follow(_), Some((p, yaw))) => {
            // Two steps behind him, eyes the other way.
            let spot = p - sn::yaw_forward(yaw) * 2.2;
            if tf.translation.distance(p) > 3.6 {
                mover.go(tf, k, &mut br.nav, spot, 2.4, Gait::Walk);
                br.gaze_yaw = k.body_yaw + sweep;
            } else {
                stop(k);
                k.body_yaw = turn(k.body_yaw, yaw + std::f32::consts::PI, 2.5 * mover.dt);
                br.gaze_yaw = k.body_yaw + sweep;
            }
        }
        (Part::Anchor, _) => {
            let hold = m.hold.unwrap_or(tf.translation);
            if hold.with_y(0.0).distance(tf.translation.with_y(0.0)) > 0.7 && br.nav.stuck < 2.5 {
                if mover.go(tf, k, &mut br.nav, hold, 2.4, Gait::Walk) {
                    // As near as he can get.
                    m.hold = Some(tf.translation);
                }
                br.gaze_yaw = k.body_yaw + sweep * 0.5;
            } else {
                stop(k);
                k.body_yaw = turn(k.body_yaw, face(tf.translation, threat), 3.0 * mover.dt);
                br.gaze_yaw = k.body_yaw + sweep;
            }
        }
        _ => {
            if let Some((_, at, _)) = m.goal {
                if mover.go(tf, k, &mut br.nav, at, 2.0, Gait::Walk) || br.nav.stuck > 2.5 {
                    m.arrived = true;
                    br.nav.clear();
                    br.wait = SEARCH_STOP_S;
                    br.w6.look_back = br.rng.f32() < look_behind_p;
                }
            } else {
                stop(k);
            }
            br.gaze_yaw = k.body_yaw + sweep;
        }
    }
}

/// `Activity::Flank` of a search: round at a run, then up to the place where the agent was last SEEN.
pub(super) fn go_round(h: &mut HuntRt, me: u32, tf: &mut Transform, k: &mut Kinematics, br: &mut Brain, mover: &mut Mover, now: f32) {
    let Some(m) = h.man_mut(me) else { return };
    let Some((via, seen, _, there)) = m.round.as_mut() else { return };
    if std::mem::take(&mut m.fresh) {
        br.nav.clear();
    }
    let stuck = br.nav.stuck > 2.5;
    if !*there {
        if mover.go(tf, k, &mut br.nav, *via, 3.4, Gait::Run) || stuck {
            *there = true;
            br.nav.clear();
        }
        br.gaze_yaw = k.body_yaw;
    } else {
        let done = mover.go(tf, k, &mut br.nav, *seen, 2.2, Gait::Walk) || stuck;
        br.gaze_yaw = face(tf.translation, *seen) + 0.4 * (now * 1.3 + br.phase).sin();
        if done {
            (m.round, m.part) = (None, Part::None);
        }
    }
}

/// `Activity::Patrol` with something to put right.
pub(super) fn run_errand(h: &mut HuntRt, me: u32, tf: &mut Transform, k: &mut Kinematics, br: &mut Brain, mover: &mut Mover) {
    let Some(m) = h.man_mut(me) else { return };
    let Some(e) = m.errand.as_mut() else { return };
    let far = e.at.with_y(0.0).distance(tf.translation.with_y(0.0));
    let mut done = false;
    if e.work <= 0.0 && far > 1.1 && br.nav.stuck < 2.5 {
        let floor = e.at - Vec3::Y * 1.1;
        let end = mover.go(tf, k, &mut br.nav, floor, 1.8, Gait::Walk);
        br.gaze_yaw = k.body_yaw;
        if end && far < 1.8 {
            e.work = 1e-3;
        } else if end {
            // No way there.
            m.errand = None;
            br.nav.clear();
        }
        return;
    }
    stop(k);
    k.body_yaw = turn(k.body_yaw, face(tf.translation, e.at), 5.0 * mover.dt);
    br.gaze_yaw = k.body_yaw;
    e.work += mover.dt;
    if e.work >= ERRAND_WORK_S {
        done = far < 2.0;
    }
    if e.work >= ERRAND_WORK_S {
        let id = e.id;
        m.errand = None;
        br.nav.clear();
        if done {
            h.push.push((id, me, tf.translation));
            h.errands_done += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const TICK: f32 = 1.0 / 60.0;
    const FAR: Vec3 = Vec3::new(0.0, 0.0, 200.0);

    struct Yard {
        w: World,
        sys: Schedule,
        t: f32,
        agent: Entity,
    }

    fn wall(x0: f32, z0: f32, x1: f32, z1: f32) -> Aabb {
        Aabb::new(Vec3::new(x0, 0.0, z0), Vec3::new(x1, 3.0, z1))
    }

    impl Yard {
        /// The real chain of systems on a 60 m yard. Nobody shoots.
        fn new(guards: &[(Vec3, f32, Rank)], solids: &[Aabb], n1: bool, n2: bool) -> Yard {
            let mut w = World::new();
            w.init_resource::<Time>();
            w.init_resource::<Telemetry>();
            w.init_resource::<SpawnPoints>();
            w.init_resource::<ShadowRt>();
            w.init_resource::<Beams>();
            w.init_resource::<Ghost>();
            w.init_resource::<Events<SimEvent>>();
            w.init_resource::<Events<SoundCue>>();
            w.init_resource::<Events<ConditionRequest>>();
            w.init_resource::<Events<Sedated>>();
            w.init_resource::<Events<Disarmed>>();
            w.init_resource::<Events<Switched>>();
            w.init_resource::<Events<BeamCaught>>();
            w.init_resource::<Events<DoorPush>>();
            let mut ws = WorldSolids::default();
            ws.solids.extend(solids.iter().map(|b| Solid { aabb: *b, material: MaterialId::Concrete, chunk: u32::MAX, alive: true, entity: None, surface: Surface::Stone }));
            w.insert_resource(ws);
            w.insert_resource(NavRes { bounds: Some((Vec3::new(-30.0, -1.0, -30.0), Vec3::new(30.0, 8.0, 30.0))), ..default() });
            w.insert_resource(WorldLights { lights: vec![], sky: 1.0, sun_dir: Vec3::new(-0.4, -1.0, -0.3).normalize() });
            let ctx = SpawnCtx { mission: 1, year: 1965, passive: true, pistol_level: false };
            let rows = Rows { d1: false, d2: true, d3: true, e1: true, e4: true, e5: true, e6: true, h1: false, h2: false, s3: false };
            w.insert_resource(AiWorld { rows, sky: 1.0, no_posts: true, spawn_ctx: Some(ctx), hunt: HuntRt { n1, n2, ..default() }, ..default() });
            {
                let mut c = w.commands();
                for (i, (p, yaw, r)) in guards.iter().enumerate() {
                    spawn_bot(&mut c, &ctx, i, 100 + i as u32, *p, *yaw, &[], Role::Guard, 1, *r);
                }
            }
            w.flush();
            w.query::<&mut StealthSignature>().iter_mut(&mut w).for_each(|mut s| s.light_level = 1.0);
            let agent = w.spawn((Player, Actor { id: EntityId(1), team: 0 }, Transform::from_translation(FAR), Kinematics { grounded: true, ..default() }, StealthSignature { visibility: 1.0, light_level: 1.0, ..default() }, Health::default(), AimState::default())).id();
            let mut sys = Schedule::default();
            sys.add_systems((nav_sync, six::incoming, six::floor_guns, snapshot_bots, think, brain, six::deliver, ai_telemetry).chain());
            Yard { w, sys, t: 0.0, agent }
        }

        fn tick(&mut self, feet: Vec3, v: Vec3) {
            self.t += TICK;
            self.w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(TICK));
            let mut e = self.w.entity_mut(self.agent);
            e.get_mut::<Transform>().unwrap().translation = feet;
            let mut k = e.get_mut::<Kinematics>().unwrap();
            (k.velocity, k.gait) = (v, Gait::Idle);
            self.sys.run(&mut self.w);
            self.w.resource_mut::<Events<SimEvent>>().update();
            self.w.resource_mut::<Events<Switched>>().update();
            self.w.resource_mut::<Events<BeamCaught>>().update();
        }
        fn wait(&mut self, s: f32) {
            (0..(s / TICK) as u32).for_each(|_| self.tick(FAR, Vec3::ZERO));
        }
        fn man(&mut self, i: u32) -> Entity {
            let mut q = self.w.query::<(Entity, &Actor)>();
            q.iter(&self.w).find(|(_, a)| a.id.0 == 100 + i).unwrap().0
        }
        fn at(&mut self, i: u32) -> Vec3 {
            let e = self.man(i);
            self.w.get::<Transform>(e).unwrap().translation
        }
        fn mind(&mut self, i: u32) -> Mind {
            let e = self.man(i);
            self.w.get::<Brain>(e).unwrap().mind
        }
        fn act(&mut self, i: u32) -> Activity {
            let e = self.man(i);
            self.w.get::<Brain>(e).unwrap().activity
        }
        fn h(&self) -> &HuntRt {
            &self.w.resource::<AiWorld>().hunt
        }
        fn ghost(&self) -> Ghost {
            *self.w.resource::<Ghost>()
        }
        fn pushes(&mut self) -> Vec<DoorPush> {
            self.w.resource_mut::<Events<DoorPush>>().drain().collect()
        }
        /// Everybody was hit by a shout: Alerted at `p`, and has seen him there.
        fn alert(&mut self, p: Vec3, state: Alert, level: f32) {
            let mut q = self.w.query::<&mut Brain>();
            for mut b in q.iter_mut(&mut self.w) {
                b.mind = Mind { level, state, last_known: Some(p), last_known_age: 0.3, known_by: Cause::Sight, seen_at: Some(p), seen_age: 0.3, provoked: true, unseen_time: 1.0, ..default() };
            }
        }
    }

    /// The short list gives the answer of the whole level, on every level with walls and panes.
    #[test]
    fn looking_at_the_near_things_only_changes_no_answer() {
        let mut r = Rng::new(82);
        for id in [1, 3, 5, 7, 8] {
            let l = co_world::maps::level(id).unwrap();
            let mut ws = WorldSolids { terrain: l.terrain(), ..default() };
            for p in &l.terrain().patches {
                ws.patch_solid.push(ws.solids.len());
                ws.solids.push(Solid { aabb: Aabb::from_center_half(Vec3::Y * -99.0, Vec3::splat(0.01)), material: p.material, chunk: u32::MAX, alive: false, entity: None, surface: Surface::Stone });
            }
            ws.solids.extend(l.solids.iter().map(|s| Solid { aabb: Aabb::from_center_half(s.center, s.size * 0.5), material: s.material, chunk: u32::MAX, alive: r.f32() > 0.1, entity: None, surface: Surface::Stone }));
            let (mut open, mut n, mut kept, mut few) = (0, 0, 0, 0);
            for _ in 0..400 {
                let eye = Vec3::new(r.range(l.bounds.min.x, l.bounds.max.x), r.range(0.3, 6.0), r.range(l.bounds.min.z, l.bounds.max.z));
                let near = Near::new(&ws, eye, 13.0);
                if let Near::Few(s) = &near {
                    (kept, few) = (kept + s.0.len(), few + 1);
                }
                for _ in 0..8 {
                    let p = eye + Vec3::new(r.range(-1.0, 1.0), r.range(-0.6, 0.3), r.range(-1.0, 1.0)).normalize_or(Vec3::X) * r.range(0.2, 13.0);
                    let (a, b) = (co_ai::visual_transmission(&near, eye, p), co_ai::visual_transmission(&Occ(&ws), eye, p));
                    assert_eq!(a, b, "M{id} {eye} {p}");
                    (open, n) = (open + (a > 0.5) as u32, n + 1);
                }
            }
            println!("NEAR M{id}: {n} looks, {open} open, short list for {few} of 400 eyes, {} of {} solids in it", kept / few.max(1), ws.solids.len());
            assert!(open > n / 10 && open < n && few > 200);
        }
    }

    fn hut() -> Vec<Aabb> {
        vec![wall(-6.0, -4.0, 6.0, -3.7), wall(-10.0, -20.0, -9.7, -8.0), wall(4.0, -16.0, 10.0, -15.7)]
    }

    /// THE RULE. Two worlds, equal until the agent is out of sight; then he goes, without a sound, to two different places. Every
    /// guard must do exactly the same in both: whoever reads the true position fails here at once.
    #[test]
    fn when_he_slips_away_in_silence_nobody_follows_him() {
        let guards = [(Vec3::new(0.0, 0.0, 12.0), 0.0, Rank::Regular), (Vec3::new(4.0, 0.0, 14.0), 0.0, Rank::Elite), (Vec3::new(-5.0, 0.0, 13.0), 0.0, Rank::Recruit)];
        let run = |hide: Vec3, step: bool, state: Alert| {
            let mut y = Yard::new(&guards, &hut(), true, true);
            y.tick(FAR, Vec3::ZERO);
            for n in 0..110 {
                y.tick(Vec3::new(n as f32 * 0.025, 0.0, 0.0), Vec3::X * 1.5);
            }
            if state == Alert::Alerted {
                y.alert(Vec3::new(2.5, 0.0, 0.0), state, 0.95);
            }
            if step {
                // The last thing they hear is one footstep.
                y.w.send_event(SimEvent(GameEvent::Noise { pos: Vec3::new(3.0, 0.1, 0.0), loudness: 0.6, kind: NoiseKind::Footstep, source: EntityId(1) }));
            }
            let mut log = vec![];
            for _ in 0..(30.0 / TICK) as u32 {
                y.tick(hide, Vec3::ZERO);
                log.push([0, 1, 2].map(|i| y.at(i).to_array().map(f32::to_bits)));
            }
            let m = y.mind(0);
            (log, y.h().looks + y.h().cleared, y.ghost(), m.last_known)
        };
        for (step, state) in [(false, Alert::Searching), (true, Alert::Searching), (false, Alert::Alerted)] {
            let (a, b) = (run(Vec3::new(150.0, 0.0, 150.0), step, state), run(Vec3::new(-150.0, 0.0, -150.0), step, state));
            let first = a.0.iter().zip(&b.0).position(|(x, y)| x != y);
            println!("step {step} {state:?}: {} places searched, ghost {:?}, first difference {first:?}", a.1, a.2);
            assert!(first.is_none() && a.3 == b.3, "somebody followed him after {first:?} frames");
            assert!(a.1 >= 2, "they do search");
        }
    }

    /// Seen in the game: M0's alarm hangs on the wall of the hut; for 40 s nobody searched anything.
    #[test]
    fn they_search_round_an_alarm_that_hangs_on_a_wall() {
        let l = co_world::maps::level(0).unwrap();
        let solids: Vec<Aabb> = l.solids.iter().map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).collect();
        let at = l.interactives.iter().find(|i| i.kind == co_world::InteractiveKind::Alarm).unwrap().center;
        let guards: Vec<_> = l.bots.iter().map(|b| (b.pos, b.yaw, Rank::Regular)).collect();
        let mut y = Yard::new(&guards, &solids, true, true);
        y.w.insert_resource(NavRes { bounds: Some((l.bounds.min, l.bounds.max)), ..default() });
        y.wait(0.2);
        y.alert(at, Alert::Searching, 0.75);
        y.wait(35.0);
        println!("WALL alarm at {at}: {} places reached, {} seen empty", y.h().looks, y.h().cleared);
        // 7 before gate 8.2 put a wall with a man's door into the 2 m gap of the hut, 5 since; the fault this test is for gave 0.
        assert!(y.h().looks + y.h().cleared >= 4);
    }

    /// RAIN's finding. He never saw the agent; a silenced round hits him, passes him, cracks past him, a dart stings him, his gun is
    /// shot away. Real events, real call sites; the only difference between the worlds is the agent's
    /// transform. All must believe the same, and never the truth.
    #[test]
    fn a_silenced_shot_does_not_tell_where_he_is() {
        let dir = Vec3::new(0.6, 0.0, 0.8);
        let feet = Vec3::ZERO;
        let run = |what: &str, agent: Vec3, n1: bool, heard: bool| {
            let mut y = Yard::new(&[(feet, PI, Rank::Regular)], &[], n1, n1);
            y.w.init_resource::<crate::plugins::ballistics::darts::Darts>();
            (0..10).for_each(|_| y.tick(agent, Vec3::ZERO));
            let (me, by) = (EntityId(100), EntityId(1));
            let head = Vec3::Y * 1.6;
            if heard {
                y.w.send_event(SimEvent(GameEvent::Noise { pos: Vec3::new(-9.0, 1.4, 4.0), loudness: 1.0, kind: NoiseKind::Gunshot, source: by }));
            }
            if what == "dart" {
                y.w.resource_mut::<crate::plugins::ballistics::darts::Darts>().0.push(co_ballistics::dart::Dart::new(by, -dir * 5.0, dir));
                y.tick(agent, Vec3::ZERO);
                y.w.resource_mut::<crate::plugins::ballistics::darts::Darts>().0.clear();
                y.w.send_event(Sedated { victim: me, by, part: co_core::BodyPart::Chest, seconds_to_sleep: 30.0 });
            } else {
                y.w.send_event(SimEvent(GameEvent::ShotFired { shooter: by, origin: -dir * 40.0 + head, dir, caliber: co_core::Caliber::Para9, suppressed: true }));
            }
            if matches!(what, "hit" | "all") {
                y.w.send_event(SimEvent(GameEvent::BodyHit { victim: me, shooter: by, part: co_core::BodyPart::Chest, pos: feet + Vec3::Y, dir, damage: 5.0, energy_j: 400.0, projectile: Some(7) }));
            }
            if matches!(what, "near" | "all") {
                y.w.send_event(SimEvent(GameEvent::NearMiss { victim: me, shooter: by, distance: 0.4, pos: feet + head }));
            }
            if matches!(what, "crack" | "hole" | "all") {
                y.w.send_event(SimEvent(GameEvent::Noise { pos: feet + head + Vec3::X * 0.5, loudness: 0.5, kind: NoiseKind::Crack, source: by }));
            }
            if matches!(what, "hole" | "all") {
                y.w.send_event(SimEvent(GameEvent::Noise { pos: feet + dir * 6.0, loudness: 0.4, kind: NoiseKind::Impact, source: by }));
            }
            if what == "gun" {
                y.w.send_event(Disarmed { victim: me, by, pos: feet + Vec3::Y, dir, weapon: String::new(), broken: true });
            }
            y.tick(agent, Vec3::ZERO);
            let m = y.mind(0);
            let (first, sure) = (m.last_known, Lkp::of(&m).map_or(0.0, |l| l.certainty(&HuntLaw::default())));
            let mut log = vec![];
            for _ in 0..(8.0 / TICK) as u32 {
                y.tick(agent, Vec3::ZERO);
                log.push((y.mind(0).last_known, y.at(0).to_array().map(f32::to_bits)));
            }
            (first, sure, log)
        };
        // Beyond his eyesight in all worlds: on the true line, and twice elsewhere.
        let agents = [-dir * 90.0, Vec3::new(120.0, 0.0, -80.0), Vec3::new(3.0, 0.0, 150.0)];
        for what in ["hit", "near", "crack", "hole", "all", "dart", "gun"] {
            let r = agents.map(|a| run(what, a, true, false));
            let p = r[0].0.expect("he believes something");
            println!("LEAK {what}: believes {p:.1}, sure {:.2}, {:.1} m from him", r[0].1, p.length());
            for (a, x) in agents.iter().zip(&r) {
                assert!(x.0 == Some(p) && x.2 == r[0].2, "{what}: what he believes or does follows the agent's transform: {:?} {p}", x.0);
                assert!(p.distance(*a) > 10.0);
            }
            assert!(r[0].1 > 0.0 && r[0].1 <= 0.35 && (5.0..25.0).contains(&p.length()) && p.normalize().dot(-dir) > 0.97);
            // He heard the shot: its place, as before.
            if matches!(what, "hit" | "near" | "crack" | "hole" | "all") {
                assert_eq!(run(what, agents[1], true, true).0, Some(Vec3::new(-9.0, 1.4, 4.0)), "{what}");
            }
        }
        // Row off: wave 6, he knows it to the centimetre. (This is what the test above would find.)
        for what in ["hit", "near", "crack"] {
            assert_eq!(run(what, agents[1], false, false).0, Some(agents[1]), "{what}");
        }
    }

    #[test]
    fn they_search_apart_and_the_ghost_stays_where_he_was_seen() {
        let guards: Vec<_> = (0..6).map(|i| (Vec3::new(i as f32 * 3.0 - 8.0, 0.0, 14.0), 0.0, Rank::Regular)).collect();
        let mut y = Yard::new(&guards, &hut(), true, true);
        y.wait(0.1);
        let place = Vec3::new(1.0, 0.0, 0.0);
        y.alert(place, Alert::Searching, 0.75);
        let (mut near, mut leads, mut follows, mut anchors) = (f32::MAX, 0, 0, 0);
        let mut areas = std::collections::BTreeSet::new();
        let mut sure = vec![];
        for n in 0..(24.0 / TICK) as u32 {
            y.tick(FAR, Vec3::ZERO);
            let c: Vec<Vec3> = y.h().men.iter().flat_map(|m| [m.goal.map(|g| g.1), m.hold]).flatten().collect();
            for (i, a) in c.iter().enumerate() {
                c[..i].iter().for_each(|b| near = near.min(a.distance(*b)));
            }
            y.h().men.iter().filter_map(|m| m.goal).for_each(|g| {
                areas.insert(g.0);
            });
            let count = |f: fn(&Part) -> bool| y.h().men.iter().filter(|m| f(&m.part)).count();
            (leads, follows, anchors) = (leads.max(count(|p| *p == Part::Lead)), follows.max(count(|p| matches!(p, Part::Follow(_)))), anchors.max(count(|p| *p == Part::Anchor)));
            for m in &y.h().men {
                assert!(!m.map.seeded || (m.map.sum() - 1.0).abs() < 1e-3);
            }
            if n % 120 == 0 {
                sure.push(y.ghost().sure);
                assert!(y.ghost().sure == 0.0 || y.ghost().pos == place, "{:?}", y.ghost());
            }
        }
        println!("SEARCH 6 men 24 s: {} places chosen, {} reached, {} seen empty, never nearer than {near:.1} m, leads {leads} follow {follows} anchors {anchors}, ghost {sure:.2?}", areas.len(), y.h().looks, y.h().cleared);
        assert!(near >= 4.0 && areas.len() >= 8 && leads >= 2 && follows >= 1 && anchors >= 1);
        assert!(sure[1] > 0.6 && sure.windows(2).skip(1).all(|w| w[1] <= w[0]));
    }

    #[test]
    fn one_goes_round_to_the_last_seen_place_and_it_is_no_recruit() {
        for (ranks, want) in [([Rank::Regular; 3], true), ([Rank::Recruit; 3], false)] {
            let guards: Vec<_> = (0..3).map(|i| (Vec3::new(i as f32 * 3.0 - 3.0, 0.0, 15.0), 0.0, ranks[i])).collect();
            let mut y = Yard::new(&guards, &hut(), true, true);
            y.wait(0.1);
            let place = Vec3::new(0.0, 0.0, 2.0);
            y.alert(place, Alert::Alerted, 0.95);
            let (mut most, mut angle, mut reach) = (0, None, f32::MAX);
            for _ in 0..(20.0 / TICK) as u32 {
                y.tick(FAR, Vec3::ZERO);
                let round: Vec<_> = y.h().men.iter().filter(|m| m.round.is_some()).map(|m| (m.id, m.round.unwrap())).collect();
                most = most.max(round.len());
                if let Some((id, (via, seen, ..))) = round.first() {
                    assert_eq!(*seen, place);
                    let lead = y.h().men.iter().find(|m| m.part == Part::Lead).map(|m| m.pos);
                    if let (None, Some(l)) = (angle, lead) {
                        angle = Some(law::aside_deg(place, *via, l));
                    }
                    let (id, via) = (*id, *via);
                    if y.act(id - 100) == Activity::Flank {
                        reach = reach.min(y.at(id - 100).distance(via));
                    }
                }
            }
            println!("FLANK {:?}: at once {most}, {angle:?} deg aside, came within {reach:.1} m of the way round", ranks[0]);
            assert_eq!(most, usize::from(want));
            assert!(!want || (angle.unwrap() >= 59.0 && reach < 1.0));
        }
    }

    /// Gate 8.2, traced in M5: a friend's shot 62 m away told a calm man the very place the shooter had in mind. A bang tells where
    /// it rang; the rest takes a voice he can understand or a radio.
    #[test]
    fn a_shot_or_a_shout_far_away_tells_only_where_it_came_from() {
        let place = Vec3::new(-20.0, 0.0, -14.0);
        let from = Vec3::new(-20.0, 0.0, 4.0);
        let run = |d: f32, rank: Rank, kind: NoiseKind, n1: bool| {
            let mut y = Yard::new(&[(from, 0.0, rank), (from + Vec3::X * d, 0.0, rank)], &[wall(-19.0, -29.0, -18.7, -6.0)], n1, true);
            y.w.resource_mut::<NavRes>().bounds = Some((Vec3::new(-30.0, -1.0, -30.0), Vec3::new(60.0, 8.0, 30.0)));
            y.wait(0.1);
            let e = y.man(0);
            y.w.get_mut::<Brain>(e).unwrap().mind = Mind { level: 0.6, state: Alert::Searching, last_known: Some(place), last_known_age: 1.0, known_by: Cause::Sight, seen_at: Some(place), seen_age: 1.0, ..default() };
            y.tick(FAR, Vec3::ZERO);
            y.w.send_event(SimEvent(GameEvent::Noise { pos: from + Vec3::Y * 1.5, loudness: if kind == NoiseKind::Voice { chal::HALT_LOUD } else { 1.0 }, kind, source: EntityId(100) }));
            y.tick(FAR, Vec3::ZERO);
            y.mind(1).last_known
        };
        for (d, rank, kind, want) in [
            (50.0, Rank::Regular, NoiseKind::Gunshot, from),
            (25.0, Rank::Regular, NoiseKind::Voice, from),
            (10.0, Rank::Regular, NoiseKind::Gunshot, place),
            (10.0, Rank::Regular, NoiseKind::Voice, place),
            (50.0, Rank::Elite, NoiseKind::Gunshot, place),
        ] {
            let p = run(d, rank, kind, true).expect("he heard it");
            println!("TOLD {kind:?} at {d} m, {rank:?}: thinks {p}");
            assert!(p.distance(want) < 0.5, "{kind:?} at {d} m told him {p}");
        }
        assert_eq!(run(50.0, Rank::Regular, NoiseKind::Gunshot, false), Some(place), "control: wave 6 knew");
    }

    /// GOLIATH is no `Bot`: his shots, rounds that pass and near misses must not send the guards after his muzzle as after an enemy.
    #[test]
    fn goliaths_fire_is_a_friends() {
        let run = |robot: Option<EntityId>| {
            let mut y = Yard::new(&[(Vec3::ZERO, 0.0, Rank::Regular)], &[], true, true);
            y.w.resource_mut::<AiWorld>().hunt.robot = robot;
            y.wait(0.1);
            let e = y.man(0);
            let id = y.w.get::<Actor>(e).unwrap().id;
            let (at, by) = (Vec3::new(0.0, 2.0, 14.0), EntityId(900));
            for (pos, loudness, kind) in [(at, 1.0, NoiseKind::Gunshot), (Vec3::new(0.5, 1.6, 0.0), 0.5, NoiseKind::Crack)] {
                y.w.send_event(SimEvent(GameEvent::Noise { pos, loudness, kind, source: by }));
            }
            y.w.send_event(SimEvent(GameEvent::NearMiss { victim: id, shooter: by, pos: Vec3::new(0.5, 1.6, 0.0), distance: 0.5 }));
            y.tick(FAR, Vec3::ZERO);
            let b = y.w.get::<Brain>(e).unwrap();
            (b.crack_supp, b.w6.shot_at.is_some())
        };
        let (friend, enemy) = (run(Some(EntityId(900))), run(None));
        println!("GOLIATH as a friend {friend:?}, as an enemy {enemy:?}");
        assert_eq!(friend, (0.0, false));
        assert!(enemy.0 > 0.0 && enemy.1, "control: an unknown gun is an enemy's");
    }

    fn lamp_room(y: &mut Yard) -> Vec3 {
        let at = Vec3::new(8.0, 1.2, -9.0);
        y.w.spawn((InteractiveC { id: 40, kind: co_world::InteractiveKind::LightSwitch, on: true, hp: 10.0, links: vec![41] }, GlobalTransform::from_translation(at)));
        y.w.spawn((InteractiveC { id: 41, kind: co_world::InteractiveKind::Lamp, on: true, hp: 10.0, links: vec![] }, GlobalTransform::from_xyz(5.0, 2.8, -9.0)));
        y.w.resource_mut::<WorldLights>().lights.push(WorldLight::new(Vec3::new(5.0, 2.8, -9.0), 1.0, 9.0, Some(41)));
        at
    }
    fn off(at: Vec3) -> Switched {
        Switched { id: 40, kind: co_world::InteractiveKind::LightSwitch, on: false, by: EntityId(1), pos: at }
    }

    #[test]
    fn a_dark_room_sends_its_nearest_guard_to_the_switch_and_twice_is_suspicious() {
        // Man 0 and 1 stand under the lamp, man 2 outside its light.
        let guards = [(Vec3::new(3.0, 0.0, -9.0), PI, Rank::Regular), (Vec3::new(1.0, 0.0, -9.0), PI, Rank::Regular), (Vec3::new(8.0, 0.0, 6.0), PI, Rank::Regular)];
        let mut y = Yard::new(&guards, &[], true, true);
        let at = lamp_room(&mut y);
        y.wait(0.2);
        y.w.send_event(off(at));
        y.wait(8.0);
        let p = y.pushes();
        println!("DARK first time: {p:?}, state {:?}", y.mind(0).state);
        assert!(p.len() == 1 && (p[0].id, p[0].by, p[0].force) == (40, EntityId(100), 0.0));
        assert_eq!((y.mind(0).state, y.mind(1).state, y.mind(2).state), (Alert::Unaware, Alert::Unaware, Alert::Unaware), "once is a fuse");
        assert!(y.at(1).distance(guards[1].0) < 0.5 && y.at(2).distance(guards[2].0) < 0.5);
        y.wait(8.0);
        y.w.send_event(off(at));
        y.wait(0.2);
        let m = y.mind(0);
        assert_eq!((m.state, m.cause, m.known_by), (Alert::Suspicious, Cause::Dark, Cause::Dark), "twice is a hand");
        y.wait(20.0);
        println!("DARK second time: {:?}, then {:?}", m.state, y.pushes());
        // Row off: nobody cares.
        let mut y = Yard::new(&guards, &[], true, false);
        let at = lamp_room(&mut y);
        y.wait(0.2);
        y.w.send_event(off(at));
        y.wait(6.0);
        assert!(y.pushes().is_empty() && y.at(0).distance(guards[0].0) < 0.1);
    }

    #[test]
    fn he_notices_the_door_he_had_shut_and_only_when_he_sees_it() {
        let door = |open01: f32| DoorC { open01, speed: 0.0, locked: false, swing: 1.0, hinge: Vec3::new(-0.6, 0.0, -7.0), along: Vec3::X, guards_left01: 0.0 };
        let run = |yaw: f32, open: f32| {
            let mut y = Yard::new(&[(Vec3::ZERO, yaw, Rank::Regular)], &[], true, true);
            y.w.spawn((InteractiveC { id: 50, kind: co_world::InteractiveKind::Door, on: true, hp: 10.0, links: vec![] }, GlobalTransform::from_xyz(0.0, 1.1, -7.0), door(open)));
            y.wait(0.5);
            let m = y.mind(0);
            let first = (m.state, m.cause);
            y.wait(25.0);
            (first, y.pushes().iter().map(|p| p.id).collect::<Vec<_>>(), y.h().odds[1])
        };
        let (seen, shut, behind) = (run(0.0, 0.9), run(0.0, 0.0), run(PI, 0.9));
        println!("DOOR open {seen:?} | shut {shut:?} | behind him {behind:?}");
        assert_eq!(seen.0, (Alert::Suspicious, Cause::Door));
        assert_eq!(seen.2, 1, "he wonders once");
        assert_eq!((shut.0 .0, shut.2, behind.0 .0), (Alert::Unaware, 0, Alert::Unaware));
    }

    #[test]
    fn a_siren_that_dies_draws_one_man_to_the_hand() {
        let guards = [(Vec3::new(0.0, 0.0, 10.0), 0.0, Rank::Regular), (Vec3::new(20.0, 0.0, 10.0), 0.0, Rank::Regular)];
        for ringing in [true, false] {
            let mut y = Yard::new(&guards, &[], true, true);
            y.wait(0.2);
            y.w.resource_mut::<AiWorld>().alarm_raised = ringing;
            let at = Vec3::new(-4.0, 1.2, 0.0);
            y.w.send_event(Switched { id: 60, kind: co_world::InteractiveKind::Alarm, on: false, by: EntityId(1), pos: at });
            y.wait(0.3);
            let (a, b) = (y.mind(0), y.mind(1));
            println!("SIREN ringing {ringing}: {:?} {:?}", (a.state, a.cause), b.state);
            assert_eq!(a.state, if ringing { Alert::Searching } else { Alert::Unaware });
            assert_eq!(b.state, Alert::Unaware);
            if ringing {
                y.wait(8.0);
                assert!(y.at(0).distance(at.with_y(0.0)) < 9.0, "{}", y.at(0));
            }
        }
    }

    #[test]
    fn a_friend_missing_from_his_post_for_forty_seconds() {
        let guards = [(Vec3::ZERO, 0.0, Rank::Regular), (Vec3::new(0.0, 0.0, -10.0), 0.0, Rank::Regular)];
        let run = |gone: bool| {
            let mut y = Yard::new(&guards, &[], true, true);
            y.wait(0.5);
            if gone {
                // Carried off: he lies where nobody looks.
                let e = y.man(1);
                y.w.get_mut::<Health>(e).unwrap().alive = false;
                y.w.get_mut::<Transform>(e).unwrap().translation = Vec3::new(100.0, 0.0, 100.0);
            }
            let mut when = None;
            while y.t < 60.0 && when.is_none() {
                y.tick(FAR, Vec3::ZERO);
                when = (y.mind(0).state > Alert::Unaware).then_some(y.t);
            }
            (when, y.mind(0).cause)
        };
        let (gone, there) = (run(true), run(false));
        println!("MISSING: {gone:?}; at his post: {there:?}");
        assert!(gone.0.is_some_and(|t| (39.0..46.0).contains(&t)) && gone.1 == Cause::Missing && there.0.is_none());
    }

    #[test]
    fn a_searchlight_tells_those_who_see_the_spot() {
        // 0 looks at the spot, 1 has a wall before him.
        let guards = [(Vec3::new(0.0, 0.0, 12.0), 0.0, Rank::Regular), (Vec3::new(24.0, 0.0, -20.0), PI, Rank::Regular)];
        let mut y = Yard::new(&guards, &[wall(10.0, -29.0, 10.3, 29.0)], true, true);
        y.wait(0.2);
        let spot = Vec3::new(2.0, 0.0, 0.0);
        y.w.send_event(BeamCaught { beam: 0, pos: spot });
        y.wait(0.2);
        let (a, b) = (y.mind(0), y.mind(1));
        assert_eq!((a.state, a.known_by, a.last_known), (Alert::Searching, Cause::Beam, Some(spot)));
        assert_eq!(b.state, Alert::Unaware);
        assert!((0.8..=0.9).contains(&y.ghost().sure), "{:?}", y.ghost());
    }

    #[test]
    fn after_a_search_he_looks_over_his_shoulder_for_a_minute() {
        let turns = |n1: bool| {
            let mut y = Yard::new(&[(Vec3::ZERO, 0.0, Rank::Regular)], &[], n1, true);
            y.wait(0.1);
            y.alert(Vec3::new(0.0, 0.0, -3.0), Alert::Searching, 0.55);
            while y.mind(0).state != Alert::Unaware {
                y.wait(0.1);
                assert!(y.t < 90.0);
            }
            y.wait(8.0);
            let (t0, mut last, mut back, mut n) = (y.t, None, false, 0);
            while y.t - t0 < 90.0 {
                y.tick(FAR, Vec3::ZERO);
                let e = y.man(0);
                let gaze = y.w.get::<Brain>(e).unwrap().gaze_yaw;
                let now = chal::off(y.w.get::<Kinematics>(e).unwrap().body_yaw, gaze).abs() > 1.2;
                if now && !back {
                    n += 1;
                    last = Some(y.t - t0);
                }
                back = now;
            }
            (n, last)
        };
        let (on, no) = (turns(true), turns(false));
        println!("DOUBT: {on:?} looks back (count, last at s); row off {no:?}");
        assert!(on.0 >= 7 && on.1.unwrap() < 62.0 && no.0 == 0);
    }

    /// 14 guards searching at once on M1. `cargo test -p co_game fourteen -- --nocapture`. Debug build: an upper bound.
    #[test]
    fn fourteen_searching_guards_stay_in_budget() {
        let l = co_world::maps::level(1).unwrap();
        let solids: Vec<Aabb> = l.solids.iter().map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).collect();
        let c = l.player_spawn;
        let guards: Vec<_> = (0..14).map(|i| (c + Vec3::new((i % 5) as f32 * 2.0 - 4.0, 0.0, -(i / 5) as f32 * 2.0), 0.0, Rank::Regular)).collect();
        let mut y = Yard::new(&guards, &solids, true, true);
        y.w.insert_resource(NavRes { bounds: Some((l.bounds.min, l.bounds.max)), ..default() });
        y.wait(0.6);
        y.alert(c + Vec3::new(0.0, 0.0, -6.0), Alert::Searching, 0.75);
        let mut us = vec![];
        for _ in 0..1200 {
            y.tick(FAR, Vec3::ZERO);
            us.push(y.h().us);
        }
        let worst: Vec<_> = us.iter().enumerate().filter(|(_, u)| **u > 150.0).map(|(i, u)| (i, *u as u32)).take(24).collect();
        println!("BUDGET frames over 150 us: {worst:?}");
        us.sort_by(f64::total_cmp);
        println!("BUDGET 14 men, {} solids: p50 {:.0} us, p95 {:.0} us, max {:.0} us, {} places reached", solids.len(), us[600], us[1140], us[1199], y.h().looks);
        assert!(us[600] < 400.0);
    }

    /// Gate 8.2: the worst the search meets at once. 14 men get a new place in one frame every 6.7 s, and now and then two solids
    /// far apart break. Processor time of this thread only, so a loaded machine does not change the verdict (much).
    #[test]
    fn no_frame_of_the_search_is_long() {
        for id in [1, 5, 3] {
            let l = co_world::maps::level(id).unwrap();
            let solids: Vec<Aabb> = l.solids.iter().map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).collect();
            let c = l.player_spawn;
            let guards: Vec<_> = (0..14).map(|i| (c + Vec3::new((i % 5) as f32 * 2.0 - 4.0, 0.0, -(i / 5) as f32 * 2.0), 0.0, Rank::Regular)).collect();
            let mut y = Yard::new(&guards, &solids, true, true);
            let mut nr = NavRes::default();
            nr.bounds = Some((l.bounds.min, l.bounds.max));
            y.w.insert_resource(nr);
            y.wait(0.6);
            let mut us: Vec<(f64, usize)> = vec![];
            for f in 0..2400usize {
                if f % 400 == 0 {
                    y.alert(c + Vec3::new((f / 400) as f32 * 3.0 - 6.0, 0.0, -6.0), if f % 800 == 0 { Alert::Searching } else { Alert::Alerted }, if f % 800 == 0 { 0.75 } else { 0.95 });
                }
                if f % 97 == 50 {
                    // Two things break in one frame, anywhere.
                    let mut ws = y.w.resource_mut::<WorldSolids>();
                    let n = ws.solids.len();
                    for i in [(f * 31) % n, (f * 57) % n] {
                        ws.solids[i].alive = false;
                    }
                }
                y.tick(FAR, Vec3::ZERO);
                us.push((y.h().cpu, f));
            }
            us.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("SPIKES M{id}: p50 {:.0} p95 {:.0} p99 {:.0} us, longest {:?} (us, frame)", us[1200].0, us[120].0, us[24].0, us[..4].iter().map(|x| (x.0 as u32, x.1)).collect::<Vec<_>>());
            assert!(us[1200].0 < 100.0 && us[120].0 < 250.0 && us[4].0 < 600.0);
        }
    }
}
