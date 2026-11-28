//! What is seen of a soap-bench lot (no composition): oil left, soap, the
//! two layers of a grained batch, a lime or magnesia soap curd, a white
//! sediment.

use serde::{Deserialize, Serialize};

use crate::{element::ElementTable, metallurgy::lot::Lot};

use super::{
    Amounts, Error, Level, MATERIAL_SALTED, Solid, kettle::graining, params::params, total,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoapView {
    /// Fat not saponified: oil on the surface or a greasy soap.
    pub oil: Level,
    /// Soap present.
    pub soap: bool,
    /// A salted batch whose soap grained: a curd over a lye.
    pub two_layers: bool,
    /// A curd or scum of calcium or magnesium soap.
    pub curd: bool,
    /// Undissolved solids (lime, carbonate, salt, minerals).
    pub sediment: bool,
}

pub fn view(lot: &Lot, elements: &ElementTable) -> Result<SoapView, Error> {
    let p = &params()?.observe;
    let a = Amounts::of(lot, elements)?;
    let chains = a.chains();
    let oil_share = if chains > 0.0 {
        a.fat_chains() / chains
    } else {
        0.0
    };
    Ok(SoapView {
        oil: if a.fat_chains() <= 0.0 {
            Level::None
        } else {
            crate::lime::level(oil_share, p.oil_many_above, p.oil_none_below)
        },
        soap: total(&a.soap) > 0.0,
        two_layers: lot.material == MATERIAL_SALTED && graining(&a, elements)?.grained,
        curd: total(&a.calcium_soap) + total(&a.magnesium_soap) > 0.0,
        sediment: [
            Solid::SodaAsh,
            Solid::Salt,
            Solid::Portlandite,
            Solid::Calcite,
            Solid::Quicklime,
        ]
        .iter()
        .any(|s| a.solid(*s) > 0.0)
            || a.inert.iter().any(|c| {
                matches!(
                    c,
                    crate::metallurgy::lot::Component::Phase { mol, .. }
                        | crate::metallurgy::lot::Component::Chemical { mol, .. }
                        if *mol > 0.0
                )
            }),
    })
}

/// Time looking at a lot needs, s.
pub fn observe_seconds() -> Result<f64, Error> {
    Ok(params()?.observe.observe_s)
}
