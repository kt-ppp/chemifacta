//! Analyses of the refining cell: the bath (copper, free acid, arsenic,
//! nickel, iron, chloride, g/L) and a solid sample (mass fractions). These
//! return the true values; the bench adds the instrument's resolution and
//! random error (`[assay]` of `data/elec/copper-refining.toml`).

use serde::{Deserialize, Serialize};

use super::{
    cell::{BathConcentrations, RefiningCell, bath_concentrations_of},
    species::{Inv, Sp},
};
use crate::{electro::Error, element::ElementTable};

/// True bath composition, g/L at the given temperature.
pub type BathAssay = BathConcentrations;

/// Mass fractions of the elements of a solid sample (anode piece, cathode
/// piece or slime). Oxidised species are counted by their element, as a wet
/// analysis does.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SolidAssay {
    pub sample_kg: f64,
    pub copper: f64,
    pub silver: f64,
    pub gold: f64,
    pub arsenic: f64,
    pub antimony: f64,
    pub nickel: f64,
    pub iron: f64,
    pub lead: f64,
}

/// Elemental composition of a solid inventory.
pub fn solid_assay(inv: &Inv, elements: &ElementTable) -> Result<SolidAssay, Error> {
    let total = inv.mass_kg(elements)?;
    if total.is_nan() || total <= 0.0 {
        return Err(Error::Input("nothing to analyse"));
    }
    let atomic = |symbol: &str| -> Result<f64, Error> { crate::electro::fm(symbol, elements) };
    let frac = |terms: &[(Sp, f64)], symbol: &str| -> Result<f64, Error> {
        let m = atomic(symbol)?;
        Ok(terms.iter().map(|(s, n)| inv.get(*s) * n).sum::<f64>() * m / total)
    };
    Ok(SolidAssay {
        sample_kg: total,
        // Cu2O counts two coppers.
        copper: frac(&[(Sp::Cu, 1.0), (Sp::Cu2O, 2.0)], "Cu")?,
        silver: frac(&[(Sp::Ag, 1.0)], "Ag")?,
        gold: frac(&[(Sp::Au, 1.0)], "Au")?,
        arsenic: frac(&[(Sp::As, 1.0), (Sp::As2O3, 2.0)], "As")?,
        antimony: frac(&[(Sp::Sb, 1.0), (Sp::Sb2O3, 2.0)], "Sb")?,
        nickel: frac(&[(Sp::Ni, 1.0)], "Ni")?,
        iron: frac(&[(Sp::Fe, 1.0)], "Fe")?,
        lead: frac(&[(Sp::Pb, 1.0), (Sp::PbSO4, 1.0)], "Pb")?,
    })
}

/// Analyse a bath at `temperature_k` (the bench's room).
pub fn bath_assay(
    bath: &Inv,
    temperature_k: f64,
    elements: &ElementTable,
) -> Result<BathAssay, Error> {
    bath_concentrations_of(bath, temperature_k, elements)
}

impl RefiningCell {
    pub fn assay_bath(
        &self,
        temperature_k: f64,
        elements: &ElementTable,
    ) -> Result<BathAssay, Error> {
        self.bath_concentrations(temperature_k, elements)
    }
}
