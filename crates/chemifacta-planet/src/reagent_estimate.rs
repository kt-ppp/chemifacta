//! BUG2: the soda ash and quicklime the location comparisons cost, weighed as
//! the works weigh them: the soda ash by its Na2CO3 and the quicklime by its
//! free CaO.
//!
//! A source's quicklime is its region's warehouse quicklime (what a works
//! there would draw); without any, quicklime burnt by the lime kiln's model
//! from the region's best surveyed limestone; without either, pure CaO
//! [simplification]. The city's merchants sell the shown region's quicklime
//! by the same rule [simplification]. A soda factory's soda ash has the
//! Na2CO3 share of its warehouse; an empty one's and the merchants' are pure
//! [simplification].

use chemifacta_core::{
    kiln,
    metallurgy::{
        lot::{Component, Lot, species_molar_mass_formula},
        thermo::Species,
    },
    soap::QUICKLIME_RECORD,
};
use chemifacta_economy::regional::works;
use chemifacta_world::{Mineral, Substance};

use crate::{
    RegionNumber, Result, World,
    kiln_site::{elements, invalid, surveyed},
};

/// The quicklime of a source.
#[derive(Debug, Clone)]
pub(crate) struct EstimateQuicklime {
    /// 1 kg of it.
    per_kg: Lot,
    /// Its free CaO's share by mass.
    pub(crate) free_share: f64,
}

impl EstimateQuicklime {
    fn of(lot: &Lot) -> Result<Option<Self>> {
        let kg = lot.mass_kg(elements()?).map_err(invalid)?;
        let free_share = works::free_lime_share(lot)?;
        Ok((kg > 0.0 && free_share > 0.0).then(|| Self {
            per_kg: lot.scaled(1.0 / kg),
            free_share,
        }))
    }

    /// The quicklime holding `cao_kg` of free CaO, and its mass, kg.
    pub(crate) fn holding(&self, cao_kg: f64) -> (Lot, f64) {
        let kg = cao_kg / self.free_share;
        (self.per_kg.scaled(kg), kg)
    }
}

impl World {
    /// The quicklime a source of region `number` gives (see the module notes).
    pub(crate) fn estimate_quicklime(&self, number: RegionNumber) -> Result<EstimateQuicklime> {
        let state = self.region(number)?;
        if let Some(lot) = state.industry().works_store().get(works::QUICKLIME)
            && let Some(found) = EstimateQuicklime::of(lot)?
        {
            return Ok(found);
        }
        let region = state.region();
        let stone = region
            .truth()
            .deposits()
            .iter()
            .filter(|d| d.mineral == Mineral::Limestone)
            .filter_map(|d| surveyed(region, d.id, Substance::CaCO3).map(|(ppm, _)| (ppm, d.id)))
            .max_by_key(|&(ppm, id)| (ppm, std::cmp::Reverse(id)));
        if let Some((ppm, _)) = stone {
            let charge =
                works::surveyed_lot(works::LIMESTONE_MATERIAL, Species::Calcite, ppm, 1.0)?;
            // A stone outside the kiln model's range falls back to pure.
            if let Ok(burnt) = kiln::burnt_lime(&charge)
                && let Some(found) = EstimateQuicklime::of(&burnt)?
            {
                return Ok(found);
            }
        }
        let pure = Lot::new(
            QUICKLIME_RECORD,
            "estimate",
            vec![Component::Chemical {
                record: QUICKLIME_RECORD.into(),
                formula: "CaO".into(),
                phase: "s".into(),
                mol: 1.0 / species_molar_mass_formula("CaO", elements()?).map_err(invalid)?,
            }],
        );
        EstimateQuicklime::of(&pure)?.ok_or_else(|| invalid("pure quicklime"))
    }

    /// The Na2CO3 share of soda factory `id`'s soda ash in region `number`.
    pub(crate) fn estimate_soda_share(&self, number: RegionNumber, id: u64) -> Result<f64> {
        Ok(self
            .region(number)?
            .industry()
            .factory_na2co3_share(id)?
            .unwrap_or(1.0))
    }
}
