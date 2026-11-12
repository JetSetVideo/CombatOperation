//! MISSIONS lane. Score = objectives + speed + accuracy + style.
//!
//! Weights (documented, tested):
//! * **objectives** = sum of `score` of every objective done (required and optional).
//! * **speed** (only when the mission is completed) = `SPEED_MAX * par / (par + t)`:
//!   2000 at t = 0, 1000 at par, 667 at 2 x par. Strictly faster -> higher.
//! * **accuracy** (only when completed) = `ACCURACY_MAX * ratio`, `ratio = min(hits, shots) / shots`
//!   (no shot fired = ghost run = ratio 1.0). A failed run earns neither speed nor accuracy.
//! * **style** = sum of the lines below (each `count x points`):
//!   headshot 100, penetration kill 150, ricochet kill 250, long shot (>= 50 m) 120,
//!   multi-kill 200 per extra kill inside a 2 s burst, stealth kill 150,
//!   no alarm 500 and no damage taken 400 (both only when completed).
//! * **grade** from `percent = total / reference`, `reference` = all objective scores
//!   + speed at par (1000) + perfect accuracy (1500) + no alarm + no damage (900):
//!   S >= 1.00, A >= 0.85, B >= 0.70, C >= 0.55, D otherwise; F if not completed.
use serde::{Deserialize, Serialize};

pub const SPEED_MAX: f32 = 2000.0;
pub const ACCURACY_MAX: f32 = 1500.0;
pub const PTS_HEADSHOT: u32 = 100;
pub const PTS_PENETRATION_KILL: u32 = 150;
pub const PTS_RICOCHET_KILL: u32 = 250;
pub const PTS_LONG_SHOT: u32 = 120;
pub const PTS_MULTI_KILL_EXTRA: u32 = 200;
pub const PTS_STEALTH_KILL: u32 = 150;
pub const PTS_NO_ALARM: u32 = 500;
pub const PTS_NO_DAMAGE: u32 = 400;
/// Kill distance (m) that counts as a long shot.
pub const LONG_SHOT_M: f32 = 50.0;
/// Kills closer than this (s) chain into a multi-kill.
pub const MULTI_KILL_WINDOW_S: f32 = 2.0;
pub const GRADES: [(f32, char); 4] = [(1.00, 'S'), (0.85, 'A'), (0.70, 'B'), (0.55, 'C')];

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ObjectiveResult {
    pub id: u32,
    pub score: u32,
    pub optional: bool,
    pub done: bool,
}

/// Everything the client counted during one run.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RunStats {
    pub completed: bool,
    pub elapsed_s: f32,
    pub par_time_s: f32,
    pub objectives: Vec<ObjectiveResult>,
    pub shots_fired: u32,
    pub shots_hit: u32,
    pub headshots: u32,
    pub kills: u32,
    pub penetration_kills: u32,
    pub ricochet_kills: u32,
    pub long_shots: u32,
    /// Extra kills chained inside `MULTI_KILL_WINDOW_S` (use `multi_kill_extras`).
    pub multi_kill_extras: u32,
    pub stealth_kills: u32,
    pub alarm_raised: bool,
    pub damage_taken: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StyleLine {
    pub label: String,
    pub count: u32,
    pub points: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScoreCard {
    pub objectives: u32,
    pub speed: u32,
    pub accuracy: u32,
    /// hits / shots (0..1).
    pub accuracy_ratio: f32,
    pub style: u32,
    pub style_lines: Vec<StyleLine>,
    pub total: u32,
    /// total / reference (see module doc).
    pub percent: f32,
    pub grade: char,
}

/// Number of extra kills that happen within `window` of the previous kill
/// (a double = 1, a triple = 2). `times` in seconds, any order.
pub fn multi_kill_extras(times: &[f32], window: f32) -> u32 {
    let mut t: Vec<f32> = times.to_vec();
    t.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    t.windows(2).filter(|w| w[1] - w[0] <= window).count() as u32
}

pub fn speed_points(elapsed_s: f32, par_s: f32) -> u32 {
    let par = par_s.max(1.0);
    let t = elapsed_s.max(0.0);
    (SPEED_MAX * par / (par + t)).round() as u32
}

pub fn accuracy_ratio(shots: u32, hits: u32) -> f32 {
    if shots == 0 {
        1.0
    } else {
        hits.min(shots) as f32 / shots as f32
    }
}

pub fn grade_for(percent: f32, completed: bool) -> char {
    if !completed {
        return 'F';
    }
    GRADES.iter().find(|(th, _)| percent >= *th).map(|(_, g)| *g).unwrap_or('D')
}

pub fn score(s: &RunStats) -> ScoreCard {
    let objectives: u32 = s.objectives.iter().filter(|o| o.done).map(|o| o.score).sum();
    let speed = if s.completed { speed_points(s.elapsed_s, s.par_time_s) } else { 0 };
    let ratio = accuracy_ratio(s.shots_fired, s.shots_hit);
    let accuracy = if s.completed { (ACCURACY_MAX * ratio).round() as u32 } else { 0 };
    let mut lines = Vec::new();
    let mut add = |label: &str, count: u32, pts: u32| {
        if count > 0 {
            lines.push(StyleLine { label: label.to_string(), count, points: count * pts });
        }
    };
    add("HEADSHOT", s.headshots, PTS_HEADSHOT);
    add("THROUGH THE WALL", s.penetration_kills, PTS_PENETRATION_KILL);
    add("RICOCHET", s.ricochet_kills, PTS_RICOCHET_KILL);
    add("LONG SHOT", s.long_shots, PTS_LONG_SHOT);
    add("MULTI-KILL", s.multi_kill_extras, PTS_MULTI_KILL_EXTRA);
    add("SILENT TAKEDOWN", s.stealth_kills, PTS_STEALTH_KILL);
    if s.completed {
        add("GHOST: NO ALARM", u32::from(!s.alarm_raised), PTS_NO_ALARM);
        add("UNTOUCHED", u32::from(s.damage_taken <= 0.0), PTS_NO_DAMAGE);
    }
    let style: u32 = lines.iter().map(|l| l.points).sum();
    let total = objectives + speed + accuracy + style;
    let reference = s.objectives.iter().map(|o| o.score).sum::<u32>() as f32 + SPEED_MAX * 0.5 + ACCURACY_MAX + (PTS_NO_ALARM + PTS_NO_DAMAGE) as f32;
    let percent = total as f32 / reference.max(1.0);
    ScoreCard { objectives, speed, accuracy, accuracy_ratio: ratio, style, style_lines: lines, total, percent, grade: grade_for(percent, s.completed) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> RunStats {
        RunStats {
            completed: true,
            elapsed_s: 300.0,
            par_time_s: 300.0,
            objectives: vec![
                ObjectiveResult { id: 1, score: 500, optional: false, done: true },
                ObjectiveResult { id: 2, score: 1000, optional: false, done: true },
                ObjectiveResult { id: 3, score: 600, optional: true, done: false },
            ],
            shots_fired: 10,
            shots_hit: 5,
            alarm_raised: true,
            damage_taken: 30.0,
            ..Default::default()
        }
    }

    #[test]
    fn faster_scores_higher_speed() {
        let mut prev = u32::MAX;
        for t in [0.0, 60.0, 150.0, 300.0, 600.0, 1200.0] {
            let p = speed_points(t, 300.0);
            assert!(p < prev, "t={t} p={p} prev={prev}");
            prev = p;
        }
        assert_eq!(speed_points(0.0, 300.0), 2000);
        assert_eq!(speed_points(300.0, 300.0), 1000);
        assert_eq!(speed_points(600.0, 300.0), 667);
        let mut a = base();
        let mut b = base();
        a.elapsed_s = 120.0;
        b.elapsed_s = 400.0;
        assert!(score(&a).speed > score(&b).speed);
        assert!(score(&a).total > score(&b).total);
    }

    #[test]
    fn no_speed_when_not_completed() {
        let mut s = base();
        s.completed = false;
        let c = score(&s);
        assert_eq!(c.speed, 0);
        assert_eq!(c.accuracy, 0, "a dead pacifist earns no accuracy");
        assert_eq!(c.grade, 'F');
    }

    #[test]
    fn accuracy_is_hits_over_shots() {
        let c = score(&base());
        assert!((c.accuracy_ratio - 0.5).abs() < 1e-6);
        assert_eq!(c.accuracy, 750);
        assert_eq!(accuracy_ratio(0, 0), 1.0);
        assert_eq!(accuracy_ratio(4, 9), 1.0, "pellet hits are clamped to shots");
        assert!((accuracy_ratio(3, 1) - 1.0 / 3.0).abs() < 1e-6);
    }

    #[test]
    fn optional_objectives_add() {
        let a = score(&base());
        let mut s = base();
        s.objectives[2].done = true;
        let b = score(&s);
        assert_eq!(a.objectives, 1500);
        assert_eq!(b.objectives, 2100);
        assert_eq!(b.total - a.total, 600);
    }

    #[test]
    fn style_counts_each_line() {
        let mut s = base();
        s.alarm_raised = false;
        s.damage_taken = 0.0;
        s.headshots = 3;
        s.penetration_kills = 1;
        s.ricochet_kills = 1;
        s.long_shots = 2;
        s.multi_kill_extras = 2;
        s.stealth_kills = 1;
        let c = score(&s);
        assert_eq!(c.style, 300 + 150 + 250 + 240 + 400 + 150 + 500 + 400);
        assert_eq!(c.style_lines.len(), 8);
        // alarm + damage erase their bonus lines
        let c2 = score(&base());
        assert_eq!(c2.style, 0);
        assert!(c2.style_lines.is_empty());
    }

    #[test]
    fn multi_kill_window_is_2s() {
        assert_eq!(multi_kill_extras(&[], 2.0), 0);
        assert_eq!(multi_kill_extras(&[1.0], 2.0), 0);
        assert_eq!(multi_kill_extras(&[1.0, 2.5], 2.0), 1);
        assert_eq!(multi_kill_extras(&[5.0, 1.0, 2.5, 3.9], 2.0), 3, "chain 1.0-2.5-3.9-5.0 = quad");
        assert_eq!(multi_kill_extras(&[1.0, 2.0, 9.0, 10.5], 2.0), 2, "two separate doubles");
        assert_eq!(multi_kill_extras(&[1.0, 3.5, 6.0], 2.0), 0);
    }

    #[test]
    fn grade_thresholds() {
        assert_eq!(grade_for(1.2, true), 'S');
        assert_eq!(grade_for(1.0, true), 'S');
        assert_eq!(grade_for(0.99, true), 'A');
        assert_eq!(grade_for(0.85, true), 'A');
        assert_eq!(grade_for(0.70, true), 'B');
        assert_eq!(grade_for(0.55, true), 'C');
        assert_eq!(grade_for(0.20, true), 'D');
        assert_eq!(grade_for(2.0, false), 'F');
        // a perfect-at-par run: all objectives, 100% accuracy, ghost, untouched -> exactly 1.0 -> S
        let mut s = base();
        for o in &mut s.objectives {
            o.done = true;
        }
        s.shots_hit = 10;
        s.alarm_raised = false;
        s.damage_taken = 0.0;
        let c = score(&s);
        assert!((c.percent - 1.0).abs() < 1e-6, "{}", c.percent);
        assert_eq!(c.grade, 'S');
        // the sloppy base run grades lower
        // the sloppy base run: 1500 + 1000 + 750 + 0 = 3250 / 5500 = 0.59 -> C
        assert_eq!(score(&base()).total, 3250);
        assert_eq!(score(&base()).grade, 'C');
    }

    #[test]
    fn total_is_sum_of_parts() {
        let c = score(&base());
        assert_eq!(c.total, c.objectives + c.speed + c.accuracy + c.style);
    }
}
