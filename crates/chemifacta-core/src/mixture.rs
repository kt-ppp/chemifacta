//! Finite nonnegative inventories and transactional stoichiometric updates.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::{
    element::ElementTable,
    formula::MolarMassError,
    reaction::{Reaction, ReactionError},
    species::Species,
    units::{AmountOfSubstance, Charge, FARADAY_CONSTANT_C_PER_MOL, Mass, mass_from_amount},
};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Mixture {
    amounts: BTreeMap<Species, AmountOfSubstance>,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum MixtureError {
    #[error("amount must be finite and nonnegative, got {0} mol")]
    InvalidAmount(f64),
    #[error("extent must be finite and nonnegative, got {0} mol")]
    InvalidExtent(f64),
    #[error("requested extent {requested} mol exceeds maximum {maximum} mol")]
    ExtentExceeded { requested: f64, maximum: f64 },
    #[error(transparent)]
    Reaction(#[from] ReactionError),
    #[error(transparent)]
    MolarMass(#[from] MolarMassError),
    #[error("nonfinite result or unrepresentable stoichiometry while computing {0}")]
    NumericRange(&'static str),
}

impl Mixture {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets an inventory, replacing any previous amount; zero entries are omitted.
    pub fn set_amount(
        &mut self,
        species: Species,
        amount: AmountOfSubstance,
    ) -> Result<(), MixtureError> {
        if !amount.0.is_finite() || amount.0 < 0.0 {
            return Err(MixtureError::InvalidAmount(amount.0));
        }
        if amount.0 == 0.0 {
            self.amounts.remove(&species);
        } else {
            self.amounts.insert(species, amount);
        }
        Ok(())
    }

    pub fn amount(&self, species: &Species) -> AmountOfSubstance {
        self.amounts.get(species).copied().unwrap_or_default()
    }

    pub fn amounts(&self) -> &BTreeMap<Species, AmountOfSubstance> {
        &self.amounts
    }

    /// Inventory-only upper bound for the forward extent. `None` means no net
    /// consumption (identity reaction); not an assertion of physical feasibility.
    pub fn max_extent(
        &self,
        reaction: &Reaction,
    ) -> Result<Option<AmountOfSubstance>, MixtureError> {
        reaction.validate_balance()?;
        self.maximum_for_net(&reaction.net_stoichiometry()?)
    }

    fn maximum_for_net(
        &self,
        net: &BTreeMap<Species, i128>,
    ) -> Result<Option<AmountOfSubstance>, MixtureError> {
        let mut maximum: Option<f64> = None;
        for (species, coefficient) in net {
            let value = coefficient_as_f64(*coefficient)?;
            if value < 0.0 {
                let bound = self.amount(species).0 / -value;
                maximum = Some(maximum.map_or(bound, |old| old.min(bound)));
            }
        }
        Ok(maximum.map(AmountOfSubstance))
    }

    /// Apply n_i ← n_i + ν_i ξ atomically. Errors leave all inventories unchanged.
    /// Reverse operation uses a separately constructed reverse reaction.
    pub fn apply_extent(
        &mut self,
        reaction: &Reaction,
        extent: AmountOfSubstance,
    ) -> Result<(), MixtureError> {
        if !extent.0.is_finite() || extent.0 < 0.0 {
            return Err(MixtureError::InvalidExtent(extent.0));
        }
        reaction.validate_balance()?;
        let net = reaction.net_stoichiometry()?;
        if let Some(maximum) = self.maximum_for_net(&net)?
            && extent.0 > maximum.0
        {
            return Err(MixtureError::ExtentExceeded {
                requested: extent.0,
                maximum: maximum.0,
            });
        }
        let mut updates = Vec::with_capacity(net.len());
        for (species, coefficient) in net {
            let previous = self.amount(&species).0;
            let change = coefficient_as_f64(coefficient)? * extent.0;
            let mut next = previous + change;
            if !change.is_finite() || !next.is_finite() {
                return Err(MixtureError::NumericRange("reaction amount"));
            }
            // Division/multiplication at the exact computed bound can differ by
            // a few ulps. Only clamp that roundoff, after the strict bound check.
            if next < 0.0 {
                let tolerance = 8.0 * f64::EPSILON * previous.abs().max(change.abs());
                if next < -tolerance {
                    return Err(MixtureError::NumericRange("negative reaction amount"));
                }
                next = 0.0;
            }
            updates.push((species, AmountOfSubstance(next)));
        }
        for (species, amount) in updates {
            // All values have been validated above; commit cannot fail.
            if amount.0 == 0.0 {
                self.amounts.remove(&species);
            } else {
                self.amounts.insert(species, amount);
            }
        }
        Ok(())
    }

    /// Moles of atoms of each element, regardless of phase or ion charge.
    pub fn element_amounts(&self) -> Result<BTreeMap<String, AmountOfSubstance>, MixtureError> {
        let mut totals: BTreeMap<String, AmountOfSubstance> = BTreeMap::new();
        for (species, amount) in &self.amounts {
            for (symbol, count) in species.formula().composition() {
                let total = totals.entry(symbol.clone()).or_default();
                total.0 = finite(total.0 + amount.0 * f64::from(*count), "element amount")?;
            }
        }
        Ok(totals)
    }

    pub fn total_mass(&self, elements: &ElementTable) -> Result<Mass, MixtureError> {
        let mut total = Mass(0.0);
        for (species, amount) in &self.amounts {
            let mass = mass_from_amount(*amount, species.formula().molar_mass(elements)?);
            total.0 = finite(total.0 + mass.0, "total mass")?;
        }
        Ok(total)
    }

    pub fn total_charge(&self) -> Result<Charge, MixtureError> {
        let mut charge_moles = 0.0;
        for (species, amount) in &self.amounts {
            charge_moles = finite(
                charge_moles + amount.0 * f64::from(species.formula().charge_number()),
                "charge amount",
            )?;
        }
        Ok(Charge(finite(
            charge_moles * FARADAY_CONSTANT_C_PER_MOL,
            "total charge",
        )?))
    }
}

fn finite(value: f64, context: &'static str) -> Result<f64, MixtureError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(MixtureError::NumericRange(context))
    }
}

fn coefficient_as_f64(coefficient: i128) -> Result<f64, MixtureError> {
    // Beyond 2^53 not all integers are exactly representable in f64.
    if coefficient.unsigned_abs() > (1_u128 << 53) {
        Err(MixtureError::NumericRange("net coefficient"))
    } else {
        Ok(coefficient as f64)
    }
}
