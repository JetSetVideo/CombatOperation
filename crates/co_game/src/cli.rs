//! Command line. `combat_operation [--mission N] [--scenario NAME --shots DIR]
//! [--duration S] [--shot-every S] [--layout qwerty|azerty] [--vsync] [--seed N]
//! [--width W --height H] [--night] [--host PORT | --join IP:PORT] [--netsim LAT_MS,LOSS_PCT]`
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
        }
    }
}

impl Args {
    pub fn parse() -> Self {
        let mut a = Args::default();
        let v: Vec<String> = std::env::args().skip(1).collect();
        let mut i = 0;
        let next = |i: &mut usize| -> String {
            *i += 1;
            v.get(*i).cloned().unwrap_or_default()
        };
        while i < v.len() {
            match v[i].as_str() {
                "--mission" => a.mission = next(&mut i).parse().unwrap_or(0),
                "--scenario" => a.scenario = Some(next(&mut i)),
                "--shots" => a.shots = Some(next(&mut i)),
                "--duration" => {
                    a.duration = next(&mut i).parse().unwrap_or(12.0);
                    a.duration_override = Some(a.duration);
                }
                "--shot-every" => a.shot_every = next(&mut i).parse().unwrap_or(2.0),
                "--layout" => a.layout = next(&mut i),
                "--vsync" => a.vsync = true,
                "--seed" => a.seed = next(&mut i).parse().unwrap_or(1),
                "--width" => a.width = next(&mut i).parse().unwrap_or(1600),
                "--height" => a.height = next(&mut i).parse().unwrap_or(900),
                "--night" => a.night = true,
                "--no-hud" => a.no_hud = true,
                "--stress" => a.stress = next(&mut i).parse().unwrap_or(0),
                "--host" => a.host = next(&mut i).parse().ok(),
                "--join" => a.join = Some(next(&mut i)),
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
