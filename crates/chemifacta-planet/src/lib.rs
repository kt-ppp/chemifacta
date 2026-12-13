//! Planet layer (W1): region slots, planet knowledge, inter-region freight and
//! the multi-region `World`. Engine independent; see `docs/planet/W1.md`.
//! Holds no display text: screen wording is chosen by keys and error variants.
#![forbid(unsafe_code)]

mod adv1_site;
mod aluminium_site;
mod ammonia_site;
mod cellulose_site;
mod coal_ammonia_site;
mod coke_oven_ammonia_site;
mod config;
mod copper_refinery_site;
mod copper_site;
mod copper_smelter_site;
mod dyestuff_site;
mod elec_site;
mod ferm2_site;
mod ferm_site;
mod fertilizer_site;
mod great_work;
mod great_work_guidance;
mod great_work_lots;
mod iron_site;
mod kiln_site;
mod knowledge;
mod lead_site;
mod network;
mod nitric_site;
mod nuc_site;
mod petroleum;
mod petroleum_site;
mod reagent_estimate;
mod resin_site;
mod rubber_site;
mod silver_refinery_site;
mod soap_site;
mod standing_orders;
mod standing_shipments;
mod world;

pub use adv1_site::*;
pub use aluminium_site::*;
pub use ammonia_site::*;
pub use cellulose_site::*;
pub use coal_ammonia_site::*;
pub use coke_oven_ammonia_site::*;
pub use config::*;
pub use copper_refinery_site::*;
pub use copper_site::*;
pub use copper_smelter_site::*;
pub use dyestuff_site::*;
pub use elec_site::*;
pub use fertilizer_site::*;
pub use great_work::*;
pub use great_work_guidance::*;
pub use iron_site::*;
pub use kiln_site::*;
pub use knowledge::*;
pub use lead_site::*;
pub use network::*;
pub use nitric_site::*;
pub use nuc_site::*;
pub use petroleum_site::*;
pub use resin_site::*;
pub use rubber_site::*;
pub use silver_refinery_site::*;
pub use soap_site::*;
pub use standing_shipments::{StandingBlock, StandingDay, StandingRule, StandingShipment};
pub use world::*;

use chemifacta_logistics::Incompatibility;
use thiserror::Error;

pub type Result<T> = std::result::Result<T, PlanetError>;

/// Error variants double as message selectors for the W2 screens.
#[derive(Debug, Error)]
pub enum PlanetError {
    #[error("invalid planet data: {0}")]
    Invalid(String),
    #[error("unknown planet object: {0}")]
    Missing(&'static str),
    #[error("planet quantity overflow")]
    Overflow,
    /// 「この二つの地域の間に {手段} はありません。」
    #[error("no {kind:?} route between regions {from} and {to}")]
    NoRoute {
        from: RegionNumber,
        to: RegionNumber,
        kind: RouteKind,
    },
    /// 「{品目} は {手段} では運べません（{理由}）。」
    #[error("{cargo} cannot travel by {kind:?}: {reason:?}")]
    IncompatibleCargo {
        cargo: String,
        kind: RouteKind,
        reason: Incompatibility,
    },
    #[error("route daily capacity exceeded")]
    Capacity,
    /// 「資金が足りません（必要 {費用} 銀）。」
    #[error("insufficient funds: required {required}, available {available}")]
    InsufficientFunds { required: u64, available: u64 },
    #[error("region {region} is {stage:?} for this action")]
    Stage {
        region: RegionNumber,
        stage: KnowledgeStage,
    },
    #[error("region {0} is not reachable by any route from region 1")]
    Unreachable(RegionNumber),
    #[error("region generation not implemented: {0}")]
    Unsupported(&'static str),
    #[error("unsupported planet save version")]
    SaveVersion,
    /// PH1b: a great work command that was not carried out.
    #[error("great work refusal: {}", .0.key())]
    GreatWork(GreatWorkRefusal),
    #[error(transparent)]
    Regional(#[from] chemifacta_economy::regional::RegionalError),
    #[error(transparent)]
    Economy(chemifacta_economy::EconomyError),
    #[error(transparent)]
    World(chemifacta_world::WorldError),
    #[error(transparent)]
    Logistics(#[from] chemifacta_logistics::LogisticsError),
    #[error(transparent)]
    Environment(#[from] chemifacta_environment::Error),
}

impl From<chemifacta_economy::EconomyError> for PlanetError {
    fn from(e: chemifacta_economy::EconomyError) -> Self {
        match e {
            chemifacta_economy::EconomyError::InsufficientFunds {
                required,
                available,
            } => Self::InsufficientFunds {
                required,
                available,
            },
            e => Self::Economy(e),
        }
    }
}

impl From<chemifacta_world::WorldError> for PlanetError {
    fn from(e: chemifacta_world::WorldError) -> Self {
        match e {
            chemifacta_world::WorldError::Unsupported(kind) => Self::Unsupported(kind),
            e => Self::World(e),
        }
    }
}

pub(crate) fn ensure(ok: bool, message: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(PlanetError::Invalid(message.into()))
    }
}
