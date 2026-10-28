//! Explicit conversion of aqueous electrolyte feed formula units into the ions
//! accepted by M2/M3a. These are not undissociated molecular solution species.
//! Scope: dilute reference feed bookkeeping; concentrated sulfuric acid and
//! dissolution heats/solubility constraints are not modeled by this conversion.

use thiserror::Error;

use crate::{
    element::ElementTable,
    formula::FormulaError,
    mixture::{Mixture, MixtureError},
    species::{Phase, Species},
    units::AmountOfSubstance,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AqueousElectrolyte {
    HydrogenChloride,
    CalciumChloride,
    AmmoniumChloride,
    /// Stoichiometric 2H+ + SO4^2- reference, matching NBS H2SO4(ai).
    /// Subsequent HSO4- association is solved by M2/M3a; the input reference
    /// does not assert complete second dissociation in the final solution.
    SulfuricAcid,
}

#[derive(Debug, Error)]
pub enum AlkaliFeedError {
    #[error(transparent)]
    Formula(#[from] FormulaError),
    #[error(transparent)]
    Mixture(#[from] MixtureError),
}

impl AqueousElectrolyte {
    pub fn formula(self) -> &'static str {
        match self {
            Self::HydrogenChloride => "HCl",
            Self::CalciumChloride => "CaCl2",
            Self::AmmoniumChloride => "NH4Cl",
            Self::SulfuricAcid => "H2SO4",
        }
    }

    /// Solvent water must be supplied separately; this does not add untracked
    /// water, dissolve an unlimited solid, or model the heat of acid dilution.
    pub fn components(
        self,
        formula_units: AmountOfSubstance,
        elements: &ElementTable,
    ) -> Result<Mixture, AlkaliFeedError> {
        // Validate even a zero feed through the same finite/nonnegative API.
        let mut result = Mixture::new();
        let terms = match self {
            Self::HydrogenChloride => [("H+", 1.0), ("Cl-", 1.0)],
            Self::CalciumChloride => [("Ca^2+", 1.0), ("Cl-", 2.0)],
            Self::AmmoniumChloride => [("NH4+", 1.0), ("Cl-", 1.0)],
            Self::SulfuricAcid => [("H+", 2.0), ("SO4^2-", 1.0)],
        };
        for (formula, coefficient) in terms {
            result.set_amount(
                Species::parse(formula, Phase::Aqueous, elements)?,
                AmountOfSubstance(formula_units.0 * coefficient),
            )?;
        }
        Ok(result)
    }
}
