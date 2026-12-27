//! Command line. `combat_operation [--mission N] [--scenario NAME --shots DIR]
//! [--duration S] [--shot-every S] [--layout qwerty|azerty] [--vsync] [--seed N]
//! [--width W --height H] [--night] [--host PORT | --join IP:PORT] [--netsim LAT_MS,LOSS_PCT]
//! [--menu] [--range]`
//!
//! Wave 5 (CORE) launch modes (`Args::mode`): no launch flag (or `--menu`) opens the MENU; `--mission N`, `--range`
//! (= level 12), `--host/--join`, `--night`, `--stress` launch a mission; `--scenario` is a harness run exactly as
//! before (never the menu). `CO_NO_MENU=1` restores the pre-wave-5 default (bare launch = mission 0).
use crate::state::AppMode;
use bevy::prelude::Resource;

#[derive(Resource, Clone, Debug)]
pub struct Args {
    pub mission: u32,
    /// Scripted autoplay scenario (see harness.rs). None = normal play.
    pub scenario: Option<String>,
    /// Directory for screenshots + metrics.jsonl (harness only).
    pub shots: Option<String>,
    pub duration: f32,
    /// Set when `--duration` was given explicitly: wins over the scenario file.
    pub duration_override: Option<f32>,
    pub shot_every: f32,
    pub layout: String,
    pub vsync: bool,
    pub seed: u64,
    pub width: u32,
    pub height: u32,
    pub night: bool,
    /// Hide HUD in captures (clean art shots).
    pub no_hud: bool,
    /// Extra stress: N extra bots / props for the slowest-case perf scenario.
    pub stress: u32,
    /// NET: run an authoritative server on this UDP port (local player = client 0).
    pub host: Option<u16>,
    /// NET: connect to a host as a remote player ("127.0.0.1:7777").
    pub join: Option<String>,
    /// NET: simulated (one-way latency ms per direction, loss %) on this process' link.
    pub netsim: Option<(f32, f32)>,
    /// `--menu`: open the front end (the debrief's "return to menu" relaunches with it).
    pub menu: bool,
    /// `--range`: the shooting range (sets `mission` = `co_world::RANGE_LEVEL_ID`).
    pub range: bool,
    /// A flag that implies a level was given (`--mission`, `--range`, `--host`, `--join`, `--night`, `--stress`).
    pub launch_flag: bool,
    /// Window / input flags forwarded when the menu relaunches the binary (`--width W --height H --vsync --layout L`).
    pub passthrough: Vec<String>,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            mission: 0,
            scenario: None,
            shots: None,
            duration: 12.0,
            duration_override: None,
            shot_every: 2.0,
            layout: "auto".into(),
            vsync: false,
            seed: 1,
            width: 1600,
            height: 900,
            night: false,
            no_hud: false,
            stress: 0,
            host: None,
            join: None,
            netsim: None,
            menu: false,
            range: false,
            launch_flag: false,
            passthrough: Vec::new(),
        }
    }
}

impl Args {
    pub fn parse() -> Self {
        Self::parse_from(std::env::args().skip(1).collect())
    }

    /// Which plugin set runs (see the module doc). Pure: env `CO_NO_MENU` is passed in.
    pub fn mode_with(&self, no_menu_env: bool) -> AppMode {
        if self.scenario.is_some() {
            AppMode::Scenario
        } else if self.menu {
            AppMode::Menu
        } else if self.launch_flag || no_menu_env {
            AppMode::Mission
        } else {
            AppMode::Menu
        }
    }

    pub fn mode(&self) -> AppMode {
        self.mode_with(std::env::var("CO_NO_MENU").map(|v| v == "1").unwrap_or(false))
    }

    pub fn parse_from(v: Vec<String>) -> Self {
        let mut a = Args::default();
        let mut i = 0;
        let next = |i: &mut usize| -> String {
            *i += 1;
            v.get(*i).cloned().unwrap_or_default()
        };
        while i < v.len() {
            match v[i].as_str() {
                "--mission" => {
                    a.mission = next(&mut i).parse().unwrap_or(0);
                    a.launch_flag = true;
                }
                "--range" => {
                    a.mission = co_world::RANGE_LEVEL_ID;
                    a.range = true;
                    a.launch_flag = true;
                }
                "--menu" => a.menu = true,
                "--scenario" => a.scenario = Some(next(&mut i)),
                "--shots" => a.shots = Some(next(&mut i)),
                "--duration" => {
                    a.duration = next(&mut i).parse().unwrap_or(12.0);
                    a.duration_override = Some(a.duration);
                }
                "--shot-every" => a.shot_every = next(&mut i).parse().unwrap_or(2.0),
                "--layout" => {
                    a.layout = next(&mut i);
                    a.passthrough.extend(["--layout".to_string(), a.layout.clone()]);
                }
                "--vsync" => {
                    a.vsync = true;
                    a.passthrough.push("--vsync".into());
                }
                "--seed" => a.seed = next(&mut i).parse().unwrap_or(1),
                "--width" => {
                    a.width = next(&mut i).parse().unwrap_or(1600);
                    a.passthrough.extend(["--width".to_string(), a.width.to_string()]);
                }
                "--height" => {
                    a.height = next(&mut i).parse().unwrap_or(900);
                    a.passthrough.extend(["--height".to_string(), a.height.to_string()]);
                }
                "--night" => {
                    a.night = true;
                    a.launch_flag = true;
                }
                "--no-hud" => a.no_hud = true,
                "--stress" => {
                    a.stress = next(&mut i).parse().unwrap_or(0);
                    a.launch_flag = true;
                }
                "--host" => {
                    a.host = next(&mut i).parse().ok();
                    a.launch_flag = true;
                }
                "--join" => {
                    a.join = Some(next(&mut i));
                    a.launch_flag = true;
                }
                "--netsim" => {
                    let v: Vec<f32> = next(&mut i).split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    a.netsim = Some((v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0)));
                }
                other => eprintln!("unknown arg {other}"),
            }
            i += 1;
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Args {
        Args::parse_from(s.split_whitespace().map(String::from).collect())
    }

    #[test]
    fn launch_modes() {
        assert_eq!(p("").mode_with(false), AppMode::Menu, "bare launch opens the menu");
        assert_eq!(p("").mode_with(true), AppMode::Mission, "CO_NO_MENU=1 = old behaviour");
        assert_eq!(p("--width 960 --height 540").mode_with(false), AppMode::Menu);
        assert_eq!(p("--menu").mode_with(false), AppMode::Menu);
        assert_eq!(p("--mission 3").mode_with(false), AppMode::Mission);
        assert_eq!(p("--mission 0").mode_with(false), AppMode::Mission);
        assert_eq!(p("--host 7777").mode_with(false), AppMode::Mission);
        assert_eq!(p("--scenario tour --duration 3").mode_with(false), AppMode::Scenario);
        assert_eq!(p("--scenario tour --menu").mode_with(false), AppMode::Scenario, "scenario never shows the menu");
        let r = p("--range");
        assert_eq!((r.mode_with(false), r.mission, r.range), (AppMode::Mission, co_world::RANGE_LEVEL_ID, true));
        assert_eq!(p("--width 960 --height 540 --vsync --mission 2").passthrough, ["--width", "960", "--height", "540", "--vsync"]);
    }
}
