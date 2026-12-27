//! Wave 5 (CORE): app flow + persistent progress. No plugin imports another plugin, so the pieces the menu, the
//! debrief and the codex all need live here (like `state.rs`):
//!
//! * `relaunch` — the menu <-> mission switch RE-EXECUTES the binary (`current_exe --mission N` / `--range` /
//!   `--menu`) and the caller exits. Every gameplay plugin spawns its level at Startup, so a fresh process is the
//!   only switch that is guaranteed clean (see docs/wave5/CONTRACT.md "Why re-exec").
//! * `Progress` — versioned `progress.json` in `~/Library/Application Support/CombatOperation/` (env
//!   `CO_PROGRESS_DIR` overrides), atomic write (tmp + rename), a corrupt file is renamed to
//!   `progress.corrupt-<unix>.json` and reset (never a crash).
//!
//! Writer of `progress.json`: CORE/FRONT `plugins/progress.rs` (at the debrief). Readers: FRONT (`menu.rs` campaign
//! board, `codex.rs`), VERIFY3.
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const PROGRESS_VERSION: u32 = 1;
pub const PROGRESS_FILE: &str = "progress.json";

/// Re-execute this binary with `args` (+ `passthrough` window flags) and extra env vars. The caller then writes
/// `AppExit`. Returns the child's pid.
pub fn relaunch(args: &[String], passthrough: &[String], env: &[(&str, String)]) -> std::io::Result<u32> {
    let exe = std::env::current_exe()?;
    let mut cmd = std::process::Command::new(exe);
    cmd.args(passthrough).args(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let child = cmd.spawn()?;
    Ok(child.id())
}

/// Command-line args that launch a campaign mission or the range.
pub fn launch_args(level_id: u32) -> Vec<String> {
    if level_id == co_world::RANGE_LEVEL_ID {
        vec!["--range".into()]
    } else {
        vec!["--mission".into(), level_id.to_string()]
    }
}

/// Per-mission record (key = level id as a string: "1".."11", "12" = range, "0" = proving ground).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MissionProgress {
    /// Runs that reached the debrief (success, death or abort).
    pub attempts: u32,
    pub completions: u32,
    /// Best completed run time, seconds (None until a completion).
    pub best_time_s: Option<f32>,
    pub best_score: u32,
    /// Best accuracy (hits / shots, 0..1) over runs that fired.
    pub accuracy: f32,
    /// Most kills in one run.
    pub kills: u32,
    /// Most headshots in one run.
    pub headshots: u32,
    /// Best objectives done / total in one run.
    pub objectives_done: u32,
    pub objectives_total: u32,
    /// Total deaths over all runs.
    pub deaths: u32,
    /// Unix seconds of the last debrief.
    pub last_played: u64,
}

/// Board state of a mission card (A2 colour code).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CardState {
    NeverPlayed,
    Attempted,
    Completed,
    AllObjectives,
}

impl MissionProgress {
    pub fn state(&self) -> CardState {
        if self.completions > 0 && self.objectives_total > 0 && self.objectives_done >= self.objectives_total {
            CardState::AllObjectives
        } else if self.completions > 0 {
            CardState::Completed
        } else if self.attempts > 0 {
            CardState::Attempted
        } else {
            CardState::NeverPlayed
        }
    }
}

/// One debrief's numbers (from `MissionStatus`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunResult {
    pub level_id: u32,
    pub completed: bool,
    pub died: bool,
    pub time_s: f32,
    pub score: u32,
    pub shots: u32,
    pub hits: u32,
    pub kills: u32,
    pub headshots: u32,
    pub objectives_done: u32,
    pub objectives_total: u32,
    pub when_unix: u64,
}

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub version: u32,
    pub missions: BTreeMap<String, MissionProgress>,
}

impl Default for Progress {
    fn default() -> Self {
        Self { version: PROGRESS_VERSION, missions: BTreeMap::new() }
    }
}

/// What `load` found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadOutcome {
    Loaded,
    Missing,
    /// Corrupt / unreadable / newer-version file, moved to this backup path and reset.
    Reset(PathBuf),
}

impl Progress {
    pub fn get(&self, level_id: u32) -> MissionProgress {
        self.missions.get(&level_id.to_string()).cloned().unwrap_or_default()
    }

    /// Merge one run: counters add, bests keep the best.
    pub fn record(&mut self, r: &RunResult) {
        let m = self.missions.entry(r.level_id.to_string()).or_default();
        m.attempts += 1;
        if r.died {
            m.deaths += 1;
        }
        if r.completed {
            m.completions += 1;
            m.best_time_s = Some(m.best_time_s.map_or(r.time_s, |b| b.min(r.time_s)));
        }
        m.best_score = m.best_score.max(r.score);
        if r.shots > 0 {
            m.accuracy = m.accuracy.max(r.hits.min(r.shots) as f32 / r.shots as f32);
        }
        m.kills = m.kills.max(r.kills);
        m.headshots = m.headshots.max(r.headshots);
        // Best objective tally: more done wins; a run of the same mission with a different total refreshes it.
        if r.objectives_done > m.objectives_done || m.objectives_total == 0 {
            m.objectives_done = r.objectives_done;
            m.objectives_total = r.objectives_total;
        }
        m.last_played = m.last_played.max(r.when_unix);
    }

    /// Load from `dir/progress.json`. Never fails: a corrupt file is backed up and replaced by a fresh state.
    pub fn load(dir: &Path) -> (Progress, LoadOutcome) {
        let path = dir.join(PROGRESS_FILE);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Progress::default(), LoadOutcome::Missing),
            Err(_) => return (Progress::default(), Self::backup(&path)),
        };
        match serde_json::from_slice::<Progress>(&bytes) {
            Ok(p) if p.version >= 1 && p.version <= PROGRESS_VERSION => (p, LoadOutcome::Loaded),
            _ => (Progress::default(), Self::backup(&path)),
        }
    }

    fn backup(path: &Path) -> LoadOutcome {
        let bak = path.with_file_name(format!("progress.corrupt-{}.json", unix_now()));
        let _ = std::fs::rename(path, &bak);
        LoadOutcome::Reset(bak)
    }

    /// Atomic save: write `progress.json.tmp`, fsync, rename over `progress.json`.
    pub fn save(&self, dir: &Path) -> std::io::Result<PathBuf> {
        use std::io::Write;
        std::fs::create_dir_all(dir)?;
        let path = dir.join(PROGRESS_FILE);
        let tmp = dir.join(format!("{PROGRESS_FILE}.tmp"));
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&json)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &path)?;
        Ok(path)
    }
}

/// `CO_PROGRESS_DIR` or `~/Library/Application Support/CombatOperation`.
pub fn progress_dir() -> PathBuf {
    if let Ok(d) = std::env::var("CO_PROGRESS_DIR") {
        if !d.is_empty() {
            return PathBuf::from(d);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join("Library/Application Support/CombatOperation")
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Progress as loaded at startup (menu mode) or after the debrief wrote it (mission mode).
/// Writer: `plugins/progress.rs`. Readers: FRONT (`menu.rs`, `codex.rs`).
#[derive(Resource, Clone, Debug, Default)]
pub struct ProgressRes {
    pub progress: Progress,
    pub dir: PathBuf,
    pub outcome: Option<LoadOutcome>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let base = std::env::var("TMPDIR").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
        let d = base.join(format!("co_progress_{tag}_{}_{}", std::process::id(), unix_now()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn run(id: u32, completed: bool, time: f32, score: u32, shots: u32, hits: u32, done: u32) -> RunResult {
        RunResult { level_id: id, completed, died: !completed, time_s: time, score, shots, hits, kills: hits / 2, headshots: hits / 4, objectives_done: done, objectives_total: 4, when_unix: 100 }
    }

    #[test]
    fn missing_file_loads_default_and_save_roundtrips() {
        let d = tmpdir("rt");
        let (p, o) = Progress::load(&d);
        assert_eq!((p.clone(), o), (Progress::default(), LoadOutcome::Missing));
        let mut p = p;
        p.record(&run(3, true, 200.0, 2500, 20, 10, 3));
        let path = p.save(&d).unwrap();
        assert!(path.exists() && !d.join("progress.json.tmp").exists(), "atomic rename leaves no tmp");
        let (back, o) = Progress::load(&d);
        assert_eq!(o, LoadOutcome::Loaded);
        assert_eq!(back, p);
        assert_eq!(back.version, PROGRESS_VERSION);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn corrupt_file_is_backed_up_and_reset() {
        let d = tmpdir("bad");
        std::fs::write(d.join(PROGRESS_FILE), b"{ not json").unwrap();
        let (p, o) = Progress::load(&d);
        assert_eq!(p, Progress::default());
        let LoadOutcome::Reset(bak) = o else { panic!("expected reset, got {o:?}") };
        assert!(bak.exists() && !d.join(PROGRESS_FILE).exists());
        assert_eq!(std::fs::read(&bak).unwrap(), b"{ not json");
        // newer schema than this build understands: also reset (never mis-read)
        std::fs::write(d.join(PROGRESS_FILE), br#"{"version": 99, "missions": {}}"#).unwrap();
        assert!(matches!(Progress::load(&d).1, LoadOutcome::Reset(_)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn record_merges_counters_and_keeps_bests() {
        let mut p = Progress::default();
        assert_eq!(p.get(1).state(), CardState::NeverPlayed);
        p.record(&run(1, false, 50.0, 300, 10, 2, 1));
        assert_eq!(p.get(1).state(), CardState::Attempted);
        assert_eq!(p.get(1).best_time_s, None, "a failed run sets no best time");
        p.record(&run(1, true, 240.0, 2000, 10, 8, 3));
        p.record(&run(1, true, 180.0, 1500, 20, 5, 2));
        let m = p.get(1);
        assert_eq!((m.attempts, m.completions, m.deaths), (3, 2, 1));
        assert_eq!(m.best_time_s, Some(180.0));
        assert_eq!(m.best_score, 2000);
        assert!((m.accuracy - 0.8).abs() < 1e-6);
        assert_eq!((m.kills, m.headshots), (4, 2));
        assert_eq!((m.objectives_done, m.objectives_total), (3, 4));
        assert_eq!(m.state(), CardState::Completed);
        p.record(&run(1, true, 300.0, 100, 0, 0, 4));
        assert_eq!(p.get(1).state(), CardState::AllObjectives);
        assert!((p.get(1).accuracy - 0.8).abs() < 1e-6, "a run without shots keeps the accuracy");
        assert_eq!(p.get(2), MissionProgress::default());
    }

    #[test]
    fn old_or_partial_json_fills_defaults() {
        let d = tmpdir("partial");
        std::fs::write(d.join(PROGRESS_FILE), br#"{"version":1,"missions":{"4":{"attempts":2}}}"#).unwrap();
        let (p, o) = Progress::load(&d);
        assert_eq!(o, LoadOutcome::Loaded);
        assert_eq!(p.get(4).attempts, 2);
        assert_eq!(p.get(4).best_time_s, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn launch_args_per_level() {
        assert_eq!(launch_args(4), ["--mission", "4"]);
        assert_eq!(launch_args(co_world::RANGE_LEVEL_ID), ["--range"]);
    }
}
