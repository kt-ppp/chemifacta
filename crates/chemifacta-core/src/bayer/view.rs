//! What a lot of the Bayer process looks like (keys only; no screen text).

use serde::{Deserialize, Serialize};

use super::{BAUXITE, HYDRATE, LIQUOR, RED_MUD};
use crate::metallurgy::lot::Lot;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BayerAppearance {
    /// Red-brown earthy lumps.
    Bauxite,
    /// A clear soapy liquor.
    Liquor,
    /// Red sludge.
    RedMud,
    /// White crystalline hydrate.
    Hydrate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BayerLotView {
    pub appearance: BayerAppearance,
}

/// The look of a lot of this process; `None` for anything else (the alumina powder is the
/// aluminium bench's).
pub fn view_lot(lot: &Lot) -> Option<BayerLotView> {
    let appearance = match lot.material.as_str() {
        BAUXITE => BayerAppearance::Bauxite,
        LIQUOR => BayerAppearance::Liquor,
        RED_MUD => BayerAppearance::RedMud,
        HYDRATE => BayerAppearance::Hydrate,
        _ => return None,
    };
    Some(BayerLotView { appearance })
}
