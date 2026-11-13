//! co_net — multiplayer layer: protocol, quantisation + delta snapshots, UDP with a
//! sequence/ack layer, a deterministic lossy link for tests, client prediction +
//! reconciliation, entity interpolation, lag-compensated hit validation and the
//! anti-cheat checks proved in `exploits`. Pure Rust + std. Owner: lane NET.
pub mod client;
pub mod lagcomp;
pub mod link;
pub mod msg;
pub mod server;
pub mod sim;
pub mod wire;

pub use client::{Client, RemoteView};
pub use link::{Link, LinkCfg, LossyLink, UdpLink};
pub use msg::{ActorState, InputCmd, NetEvent, ProjState, Snapshot};
pub use server::{Server, ServerCfg, ShotReq};

#[cfg(test)]
mod exploits;
#[cfg(test)]
mod testkit;
#[cfg(test)]
mod tests;
