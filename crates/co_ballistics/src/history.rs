//! `HitboxHistory`: ring buffer of per-tick hit-box frames, for the ballistics
//! body raycasts (latest frame) and NET's lag compensation (`trace_at(tick, ..)`).
//! Slots are reused: recording a frame does not allocate once warm.
use crate::body::Armour;
use crate::world::{point_segment, BodyCandidate, NearCandidate};
use co_core::{BodyPart, Capsule, EntityId, Ray, Sphere, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorBoxes {
    pub id: EntityId,
    /// Bounding sphere of every capsule (broad phase).
    pub bound: Sphere,
    /// Head centre (near-miss reference point).
    pub head: Vec3,
    /// Range into `HitboxFrame::parts`.
    pub start: u32,
    pub end: u32,
    pub vest: Option<Armour>,
    pub helmet: Option<Armour>,
}

#[derive(Clone, Debug, Default)]
pub struct HitboxFrame {
    pub tick: u32,
    pub actors: Vec<ActorBoxes>,
    pub parts: Vec<(BodyPart, Capsule)>,
}

impl HitboxFrame {
    pub fn clear(&mut self, tick: u32) {
        self.tick = tick;
        self.actors.clear();
        self.parts.clear();
    }

    /// Appends one actor's hit boxes (empty sets are ignored).
    pub fn push_actor<'a>(&mut self, id: EntityId, parts: impl IntoIterator<Item = &'a (BodyPart, Capsule)>, vest: Option<Armour>, helmet: Option<Armour>) {
        let start = self.parts.len();
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        let mut head = None;
        let mut max_r: f32 = 0.0;
        for &(bp, cap) in parts {
            lo = lo.min(cap.a.min(cap.b));
            hi = hi.max(cap.a.max(cap.b));
            max_r = max_r.max(cap.radius);
            if bp == BodyPart::Head {
                head = Some((cap.a + cap.b) * 0.5);
            }
            self.parts.push((bp, cap));
        }
        if self.parts.len() == start {
            return;
        }
        let c = (lo + hi) * 0.5;
        let bound = Sphere { center: c, radius: (hi - lo).length() * 0.5 + max_r };
        self.actors.push(ActorBoxes { id, bound, head: head.unwrap_or(c), start: start as u32, end: self.parts.len() as u32, vest, helmet });
    }

    fn armour_for(a: &ActorBoxes, part: BodyPart) -> Option<Armour> {
        if Armour::vest_covers(part) {
            a.vest
        } else if Armour::helmet_covers(part) {
            a.helmet
        } else {
            None
        }
    }

    /// Every part pierced by `ray` within `[0, max_t]` (actor `exclude` skipped).
    pub fn raycast_into(&self, ray: &Ray, max_t: f32, exclude: EntityId, out: &mut Vec<BodyCandidate>) {
        for a in &self.actors {
            if a.id == exclude || a.bound.ray(ray, max_t).is_none() {
                continue;
            }
            for &(part, capsule) in &self.parts[a.start as usize..a.end as usize] {
                if let Some(hit) = capsule.ray(ray, max_t) {
                    if hit.t_exit >= 0.0 && hit.t_enter <= max_t {
                        out.push(BodyCandidate { actor: a.id, part, capsule, hit, armour: Self::armour_for(a, part) });
                    }
                }
            }
        }
    }

    pub fn near_into(&self, a: Vec3, b: Vec3, radius: f32, exclude: EntityId, out: &mut Vec<NearCandidate>) {
        for ac in &self.actors {
            if ac.id == exclude {
                continue;
            }
            let (d, pos) = point_segment(ac.head, a, b);
            if d < radius {
                out.push(NearCandidate { actor: ac.id, distance: d, pos });
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct HitboxHistory {
    frames: Vec<HitboxFrame>,
    /// Index of the most recent frame.
    head: usize,
    len: usize,
}

impl Default for HitboxHistory {
    fn default() -> Self {
        Self::new(64)
    }
}

impl HitboxHistory {
    /// `capacity` ticks of history (64 ticks ~ 1 s at 60 Hz).
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self { frames: vec![HitboxFrame::default(); cap], head: cap - 1, len: 0 }
    }
    pub fn capacity(&self) -> usize {
        self.frames.len()
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Starts recording `tick` (overwrites the oldest slot) and returns it to fill.
    /// Re-recording the latest tick reuses its slot.
    pub fn begin(&mut self, tick: u32) -> &mut HitboxFrame {
        if !(self.len > 0 && self.frames[self.head].tick == tick) {
            self.head = (self.head + 1) % self.frames.len();
            self.len = (self.len + 1).min(self.frames.len());
        }
        let f = &mut self.frames[self.head];
        f.clear(tick);
        f
    }

    pub fn latest(&self) -> Option<&HitboxFrame> {
        (self.len > 0).then(|| &self.frames[self.head])
    }

    /// Frame for `tick`: exact match, else the newest frame older than `tick`
    /// (None when `tick` predates the whole history).
    pub fn frame_at(&self, tick: u32) -> Option<&HitboxFrame> {
        let cap = self.frames.len();
        for k in 0..self.len {
            let f = &self.frames[(self.head + cap - k) % cap];
            if f.tick <= tick {
                return Some(f);
            }
        }
        None
    }

    /// Lag-compensated trace: parts pierced by `ray` using the boxes recorded at `tick`.
    pub fn trace_at(&self, tick: u32, ray: &Ray, max_t: f32, exclude: EntityId) -> Vec<BodyCandidate> {
        let mut out = Vec::new();
        if let Some(f) = self.frame_at(tick) {
            f.raycast_into(ray, max_t, exclude, &mut out);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes_at(x: f32) -> Vec<(BodyPart, Capsule)> {
        vec![
            (BodyPart::Head, Capsule::new(Vec3::new(x, 1.7, 0.0), Vec3::new(x, 1.75, 0.0), 0.11)),
            (BodyPart::Chest, Capsule::new(Vec3::new(x - 0.1, 1.35, 0.0), Vec3::new(x + 0.1, 1.35, 0.0), 0.16)),
        ]
    }

    #[test]
    fn trace_at_rewinds() {
        let mut h = HitboxHistory::new(8);
        for tick in 0..20u32 {
            let parts = boxes_at(tick as f32); // actor walks +X one metre per tick
            h.begin(tick).push_actor(EntityId(3), &parts, None, None);
        }
        assert_eq!(h.len(), 8);
        let ray = Ray::new(Vec3::new(15.0, 1.35, 5.0), -Vec3::Z);
        assert!(!h.trace_at(15, &ray, 10.0, EntityId(0)).is_empty(), "actor was at x=15 on tick 15");
        assert!(h.trace_at(19, &ray, 10.0, EntityId(0)).is_empty(), "moved away by tick 19");
        assert!(h.trace_at(5, &ray, 10.0, EntityId(0)).is_empty(), "tick 5 evicted");
        assert!(h.frame_at(5).is_none());
        assert!(h.trace_at(15, &ray, 10.0, EntityId(3)).is_empty(), "exclude works");
    }

    #[test]
    fn slots_reused_without_growth() {
        let mut h = HitboxHistory::new(4);
        let parts = boxes_at(0.0);
        for tick in 0..10 {
            h.begin(tick).push_actor(EntityId(1), &parts, None, None);
        }
        let cap_before = h.latest().unwrap().parts.capacity();
        for tick in 10..50 {
            h.begin(tick).push_actor(EntityId(1), &parts, None, None);
        }
        assert_eq!(h.latest().unwrap().parts.capacity(), cap_before);
        assert_eq!(h.latest().unwrap().tick, 49);
    }

    #[test]
    fn near_uses_head() {
        let mut f = HitboxFrame::default();
        f.push_actor(EntityId(2), &boxes_at(0.0), None, None);
        let mut out = Vec::new();
        f.near_into(Vec3::new(-5.0, 1.725, 0.6), Vec3::new(5.0, 1.725, 0.6), 1.5, EntityId(0), &mut out);
        assert_eq!(out.len(), 1);
        assert!((out[0].distance - 0.6).abs() < 1e-4);
    }
}
