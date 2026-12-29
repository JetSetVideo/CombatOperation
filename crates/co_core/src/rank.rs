//! Rank of a guard (gate 6.0 contract, D3): a second axis beside the role. Role = the job, rank = how well he does it and
//! what he decides. `Regular` = the values every guard had up to wave 5, so an unranked level plays as before.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Rank {
    Recruit,
    #[default]
    Regular,
    Elite,
}

impl Rank {
    pub const ALL: [Rank; 3] = [Rank::Recruit, Rank::Regular, Rank::Elite];
}
