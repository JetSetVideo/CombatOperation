//! Row I4, the hand of the inker (LETTER-16, LETTER-17). The strokes themselves are drawn by `ink_post.wgsl` from `InkSettings.j.x`
//! (0 clean, 1 hand, 1.4 lavish); here: when a page is lavish, and the lines that run past the corner of a box.
//! QA: `CO_INK=clean|hand|lavish` = always so. `CO_FX_LAVISH=<s>` = ask for a rich page at that time.
//! Telemetry `ink_hand`, `lavish_count`, `lavish_moment` (1 first view, 2 boss, 3 drums, 4 bomb, 5 last objective), `overruns`.
use super::page::hash01;
use super::{FxInk, FxState};
use crate::plugins::render::InkPostSettings;
use crate::state::*;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use co_core::onoma::Voice;
use co_core::Aabb;
use std::collections::BTreeMap;

pub const LAVISH_S: f32 = 2.0;
const FADE_IN_S: f32 = 0.3;
const FADE_OUT_S: f32 = 0.7;
pub const LAVISH_EVERY_S: f32 = 45.0;
/// A moment that falls on a danger word waits this long for it to leave, then it is over.
const WAIT_S: f32 = 1.5;

/// When a page is rich. Pure: times in, share out.
#[derive(Default, Debug)]
pub struct Lavish {
    start: Option<f32>,
    /// (moment, when it happened)
    asked: Option<(u8, f32)>,
    seen: [bool; 5],
    pub count: u32,
    pub last: u8,
}

impl Lavish {
    /// Which of the five moments are true now. Each one counts the first time only.
    pub fn moments(&mut self, now: f32, m: [bool; 5]) {
        for (k, on) in m.into_iter().enumerate() {
            if on && !self.seen[k] {
                self.seen[k] = true;
                self.asked = Some((k as u8 + 1, now));
            }
        }
    }
    /// Share 0..1 of the rich page.
    pub fn step(&mut self, now: f32, danger: bool) -> f32 {
        if self.asked.is_some_and(|a| now - a.1 > WAIT_S) {
            self.asked = None;
        }
        if let (Some((m, _)), false) = (self.asked, danger) {
            if self.start.is_none_or(|s| now - s >= LAVISH_EVERY_S) {
                (self.start, self.last) = (Some(now), m);
                self.count += 1;
            }
            self.asked = None;
        }
        let Some(s) = self.start else { return 0.0 };
        let t = now - s;
        if danger && t < LAVISH_S {
            // a danger clears the page at once
            self.start = Some(now - LAVISH_S);
            return 0.0;
        }
        (t / FADE_IN_S).min((LAVISH_S - t) / FADE_OUT_S).clamp(0.0, 1.0)
    }
}

/// Runs after `update_post_settings`, which writes the other fields and leaves this seat at 0.
pub fn hand_ink(
    mut cam: Query<&mut InkPostSettings, With<MainCamera>>,
    mut st: ResMut<FxState>,
    mission: Option<Res<MissionStatus>>,
    mut l: Local<Lavish>,
    mut always: Local<Option<(f32, bool, f32)>>,
    mut tel: ResMut<Telemetry>,
) {
    let (k, row, test) = *always.get_or_insert_with(|| {
        let row = !w6_off("I4");
        let (k, live) = match std::env::var("CO_INK").as_deref() {
            Ok("clean") => (0.0, false),
            Ok("hand") => (1.0, false),
            Ok("lavish") => (1.4, false),
            _ => (row as u8 as f32, row),
        };
        (k, live, std::env::var("CO_FX_LAVISH").ok().and_then(|v| v.parse().ok()).unwrap_or(f32::MAX))
    });
    let mut share = 0.0;
    if row {
        let t = |k: &str| tel.counters.get(k).copied().unwrap_or(-1.0);
        let m = mission.as_deref();
        let done = m.is_some_and(|m| m.objectives.iter().any(|o| !o.3) && m.objectives.iter().all(|o| o.2 || o.3));
        let view = if test < f32::MAX { st.clock >= test } else { st.clock > 0.5 && m.is_none_or(|m| !m.briefing_open) };
        let now = st.clock;
        l.moments(now, [view, t("boss_phase") >= 1.0, t("drums_rope") >= 2.0, t("bomb_state") == 2.0, done]);
        let danger = st.words.iter().any(|w| w.active && w.g.voice == Voice::Danger);
        share = l.step(now, danger);
    }
    st.lavish = share;
    for mut s in &mut cam {
        s.j.x = k + 0.4 * share;
        s.g.z *= 1.0 + 0.25 * share;
    }
    tel.set("ink_hand", (k + 0.4 * share) as f64);
    tel.set("lavish_count", l.count as f64);
    tel.set("lavish_moment", l.last as f64);
}

// ---------------------------------------------------------------- lines past the corner

/// Of all corners this share is overrun.
const CORNERS: f32 = 0.35;
const MOST: usize = 1500;
const SEEN_M: f32 = 30.0;
/// Side of a mesh block, m.
const BLOCK: f32 = 10.0;
/// Half width of a stroke where it leaves the corner, m.
const HALF_W: f32 = 0.006;

/// Strokes (from, to) that run on past the upper corners of `boxes`: the same corner has the same stroke tomorrow.
/// Only boxes that are `firm` and 0.4 m or larger, only corners that stand free, and never into another box.
pub fn overruns(boxes: &[(Aabb, bool)]) -> Vec<(Vec3, Vec3)> {
    let inside = |p: Vec3, grow: f32, not: usize| boxes.iter().enumerate().any(|(i, (b, _))| i != not && (b.min - grow).cmple(p).all() && (b.max + grow).cmpge(p).all());
    let mut out = vec![];
    for (i, (b, firm)) in boxes.iter().enumerate() {
        if !firm || (b.max - b.min).min_element() < 0.4 {
            continue;
        }
        for c in 0..4u32 {
            let s = Vec3::new(if c & 1 == 0 { -1.0 } else { 1.0 }, 1.0, if c & 2 == 0 { -1.0 } else { 1.0 });
            let p = Vec3::new(if s.x < 0.0 { b.min.x } else { b.max.x }, b.max.y, if s.z < 0.0 { b.min.z } else { b.max.z });
            let cm = (p * 100.0).round().as_ivec3().as_uvec3();
            let id = cm.x ^ cm.z.rotate_left(11) ^ cm.y.rotate_left(22);
            if hash01(id, 1) >= CORNERS || inside(p, 0.02, i) {
                continue;
            }
            // one line of the three, two on every third corner; the upright ones are rarer
            let first = [0, 2, 0, 2, 1][(hash01(id, 2) * 4.99) as usize];
            let second = (hash01(id, 3) < 0.33).then_some((first + 2) % 3);
            for (n, axis) in std::iter::once(first).chain(second).enumerate() {
                let mut d = Vec3::ZERO;
                d[axis] = s[axis];
                let q = p + d * (0.04 + 0.10 * hash01(id, 4 + n as u32));
                if !inside(q, 0.005, i) {
                    out.push((p, q));
                }
            }
        }
    }
    out.truncate(MOST);
    out
}

/// Every stroke a needle of three sides.
fn needles(list: &[(Vec3, Vec3)]) -> Mesh {
    let (mut pos, mut idx): (Vec<[f32; 3]>, Vec<u32>) = (vec![], vec![]);
    for (a, b) in list {
        let y = (*b - *a).normalize_or(Vec3::Y);
        let x = y.any_orthonormal_vector();
        let z = x.cross(y);
        let k = pos.len() as u32;
        for i in 0..3 {
            let t = i as f32 / 3.0 * std::f32::consts::TAU;
            pos.push((*a + (x * t.cos() + z * t.sin()) * HALF_W).to_array());
        }
        pos.push(b.to_array());
        for i in 0..3 {
            idx.extend([k + i, k + 3, k + (i + 1) % 3]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; pos.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; pos.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_indices(Indices::U32(idx))
}

/// The strokes of one block of the level, and its middle.
#[derive(Component)]
pub struct Overrun(Vec3);

/// The first frame of a level: boxes that nothing can break get their strokes. Then only those within 30 m are drawn.
#[allow(clippy::too_many_arguments)]
pub fn overrun_corners(
    mut done: Local<bool>,
    mut commands: Commands,
    solids: Res<WorldSolids>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut shown: Query<(&Overrun, &mut Visibility)>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    mut tel: ResMut<Telemetry>,
) {
    if !*done {
        *done = true;
        if w6_off("I4") || std::env::var("CO_INK").is_ok_and(|v| v == "clean") {
            return;
        }
        let t0 = std::time::Instant::now();
        let firm = |s: &Solid| s.entity.is_some() && !matches!(s.material, co_core::MaterialId::Water | co_core::MaterialId::Glass) && !co_destruction::default_destructible(s.material);
        let boxes: Vec<(Aabb, bool)> = solids.solids.iter().filter(|s| s.alive).map(|s| (s.aabb, firm(s))).collect();
        let all = overruns(&boxes);
        tel.set("overruns", all.len() as f64);
        let mut blocks: BTreeMap<(i32, i32), Vec<(Vec3, Vec3)>> = BTreeMap::new();
        for l in all {
            blocks.entry(((l.0.x / BLOCK).floor() as i32, (l.0.z / BLOCK).floor() as i32)).or_default().push(l);
        }
        // see-through = not in the depth pre-pass, so the ink pass draws no contour round a stroke that is itself a line
        let ink = mats.add(StandardMaterial { base_color: super::ink_color(FxInk::Ink).with_alpha(0.98), alpha_mode: AlphaMode::Blend, unlit: true, fog_enabled: false, ..default() });
        for list in blocks.values() {
            let mid = list.iter().map(|l| l.0).sum::<Vec3>() / list.len() as f32;
            commands.spawn((Mesh3d(meshes.add(needles(list))), MeshMaterial3d(ink.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, Overrun(mid), Name::new("Overrun")));
        }
        tel.set("overruns_build_ms", t0.elapsed().as_secs_f64() * 1e3);
    }
    let Ok(c) = cam.single() else { return };
    for (o, mut v) in &mut shown {
        let near = o.0.distance_squared(c.translation()) < SEEN_M * SEEN_M;
        v.set_if_neq(if near { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rich_page_lasts_two_seconds_and_comes_once_in_forty_five() {
        let mut l = Lavish::default();
        let (mut rich, mut starts) = (0.0, vec![]);
        for i in 0..60 * 200 {
            let t = i as f32 / 60.0;
            // five moments, crowded together
            l.moments(t, [t > 1.0, t > 10.0, t > 50.0, t > 55.0, t > 120.0]);
            let n = l.count;
            if l.step(t, false) > 0.0 {
                rich += 1.0 / 60.0;
            }
            if l.count > n {
                starts.push(t);
            }
        }
        assert_eq!(starts.len(), 3, "{starts:?}");
        assert!(starts.windows(2).all(|w| w[1] - w[0] >= LAVISH_EVERY_S));
        assert!((rich / 3.0 - LAVISH_S).abs() < 0.1, "{rich}");
    }

    #[test]
    fn a_danger_word_keeps_the_page_plain() {
        let mut l = Lavish::default();
        l.moments(1.0, [true, false, false, false, false]);
        assert_eq!((l.step(1.0, true), l.count), (0.0, 0));
        // it leaves in time: the page may still come
        assert!(l.step(1.8, false) == 0.0 && l.count == 1 && l.step(2.4, false) == 1.0);
        assert_eq!(l.step(2.5, true), 0.0, "a danger clears it");
        assert_eq!(l.step(2.6, false), 0.0, "and it does not come back");
        // too long under a danger: the moment is gone
        l.moments(60.0, [true, true, false, false, false]);
        for i in 0..200 {
            l.step(60.0 + i as f32 * 0.01, true);
        }
        assert_eq!((l.step(62.1, false), l.count), (0.0, 1));
    }

    #[test]
    fn strokes_leave_free_corners_and_are_the_same_tomorrow() {
        let boxes: Vec<(Aabb, bool)> = (0..400).map(|i| (Aabb::from_center_half(Vec3::new((i % 20) as f32 * 3.1, 0.5, (i / 20) as f32 * 2.7), Vec3::splat(0.5)), true)).collect();
        let a = overruns(&boxes);
        assert_eq!(a, overruns(&boxes));
        let share = a.iter().map(|l| l.0.to_array().map(f32::to_bits)).collect::<std::collections::HashSet<_>>().len() as f32 / 1600.0;
        assert!((share - CORNERS).abs() < 0.05, "{share}");
        for (p, q) in &a {
            assert!((0.039..0.141).contains(&p.distance(*q)));
            assert!(!boxes.iter().any(|(b, _)| b.min.cmplt(*q).all() && b.max.cmpgt(*q).all()));
        }
        // a box under a roof has no free corner
        let roof = [boxes[0], (Aabb::from_center_half(Vec3::new(0.0, 1.5, 0.0), Vec3::new(3.0, 0.5, 3.0)), true)];
        assert!(overruns(&roof).iter().all(|l| l.0.y > 1.9));
    }
}
