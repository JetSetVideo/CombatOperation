//! co_law: the wave-7 laws. One file per lane, no Bevy, no I/O. This file belongs to PARENT; VERIFY adds to `audit_all`.
//! Style: small pure functions, `tunable!` for every number a designer may want, output range stated in the doc comment.
#![forbid(unsafe_code)]
pub mod param;
pub mod alert;
pub mod radar;
pub mod vitals;
pub mod ammo;
pub mod joints;
pub mod words;
pub mod ink;
pub mod fire;
pub mod ground;
pub mod mission;
pub mod hazard;
pub mod style;
