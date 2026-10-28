//! Explicit upstream accounting at 298.15 K. No missing SO3 data are invented.
use crate::{IndustryError, require};
use chemifacta_core::species::Phase;
use chemifacta_process::{ProcessModel, soda::make_reaction};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcidSupply {
    NotRequired,
    Purchased,
    OnsiteSulfur,
}

/// S(s, rhombic) + 1.5 O2(g) + H2O(l) -> H2SO4(l).
/// Complete conversion is a game simplification, not a rate/equilibrium claim.
#[derive(Debug, Clone, PartialEq)]
pub struct AcidSynthesis {
    pub sulfur_kg_per_t: f64,
    pub oxygen_kg_per_t: f64,
    pub water_kg_per_t: f64,
    pub acid_kg_per_t: f64,
    /// Upper bound from the net standard reaction; no heat-recovery credit.
    pub rejected_heat_upper_bound_gj_per_t: f64,
    pub mass_residual_kg_per_t: f64,
    pub element_residual_mol_per_t: std::collections::BTreeMap<String, f64>,
    pub energy_residual_gj_per_t: f64,
}
impl AcidSynthesis {
    pub fn evaluate(model: &ProcessModel, acid_kg_per_t: f64) -> Result<Self, IndustryError> {
        require(
            acid_kg_per_t.is_finite() && acid_kg_per_t > 0.0,
            "acid production mass",
        )?;
        let moles = acid_kg_per_t / model.molar_mass("H2SO4")?;
        let sulfur = moles * model.molar_mass("S")?;
        let oxygen = 1.5 * moles * model.molar_mass("O2")?;
        let water = moles * model.molar_mass("H2O")?;
        let db = model
            .thermochemistry
            .as_ref()
            .ok_or_else(|| IndustryError::Invalid("acid requires standard enthalpy mode".into()))?;
        let h = |id: &str| -> Result<f64, IndustryError> {
            db.by_id(id)
                .and_then(|e| e.reference.enthalpy.as_ref())
                .map(|h| h.value)
                .ok_or_else(|| IndustryError::Invalid(format!("missing acid upstream H298: {id}")))
        };
        // Standard formation H of rhombic elemental S = 0 by definition.
        let input_h = moles * (h("H2O(l)")? + 1.5 * h("O2(g)")?);
        let output_h = moles * h("H2SO4(l)")?;
        let rejected = input_h - output_h;
        // Doubled integer stoichiometry lets the existing core validate atoms
        // and charge without ever evaluating a missing S/SO3 thermal profile.
        let reaction = make_reaction(
            model,
            &[
                ("S", Phase::Solid, 2),
                ("O2", Phase::Gas, 3),
                ("H2O", Phase::Liquid, 2),
            ],
            &[("H2SO4", Phase::Liquid, 2)],
        )?;
        let mut elements = std::collections::BTreeMap::new();
        for (species, coefficient) in reaction
            .net_stoichiometry()
            .map_err(|e| IndustryError::Invalid(e.to_string()))?
        {
            for (element, count) in species.formula().composition() {
                *elements.entry(element.clone()).or_insert(0.0) +=
                    coefficient as f64 * f64::from(*count);
            }
        }
        for residual in elements.values_mut() {
            *residual *= moles / 2.0;
        }
        let result = Self {
            sulfur_kg_per_t: sulfur,
            oxygen_kg_per_t: oxygen,
            water_kg_per_t: water,
            acid_kg_per_t,
            rejected_heat_upper_bound_gj_per_t: rejected / 1e9,
            mass_residual_kg_per_t: sulfur + oxygen + water - acid_kg_per_t,
            element_residual_mol_per_t: elements,
            energy_residual_gj_per_t: (input_h - output_h - rejected) / 1e9,
        };
        require(
            result.closes() && rejected > 0.0,
            "acid upstream conservation/heat",
        )?;
        Ok(result)
    }
    pub fn closes(&self) -> bool {
        self.mass_residual_kg_per_t.abs() <= 1e-8 * self.acid_kg_per_t.max(1.0)
            && self
                .element_residual_mol_per_t
                .values()
                .all(|r| r.abs() <= 1e-8)
            && self.energy_residual_gj_per_t.abs() <= 1e-10
    }
}
