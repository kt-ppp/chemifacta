//! Exact integer checks of elemental and charge balances, independent of kinetics.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::species::Species;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub species: Species,
    pub coefficient: u32,
}

impl Term {
    pub fn new(species: Species, coefficient: u32) -> Self {
        Self {
            species,
            coefficient,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reaction {
    reactants: Vec<Term>,
    products: Vec<Term>,
}

/// Positive deltas mean a surplus on the product side.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReactionError {
    #[error("reaction must have nonempty reactant and product sides")]
    EmptySide,
    #[error("reaction coefficient must be positive (side {side}, term {index})")]
    ZeroCoefficient { side: &'static str, index: usize },
    #[error("integer overflow while aggregating stoichiometry")]
    Overflow,
    #[error(
        "reaction is unbalanced: elemental product-minus-reactant deltas {elements:?}, charge delta {charge}"
    )]
    Unbalanced {
        elements: BTreeMap<String, i128>,
        charge: i128,
    },
}

impl Reaction {
    /// Creates structurally valid terms. Use `validate_balance` for chemical balance;
    /// mixture application always performs that check before changing any amounts.
    pub fn new(reactants: Vec<Term>, products: Vec<Term>) -> Result<Self, ReactionError> {
        if reactants.is_empty() || products.is_empty() {
            return Err(ReactionError::EmptySide);
        }
        for (side, terms) in [("reactants", &reactants), ("products", &products)] {
            for (index, term) in terms.iter().enumerate() {
                if term.coefficient == 0 {
                    return Err(ReactionError::ZeroCoefficient { side, index });
                }
            }
        }
        Ok(Self {
            reactants,
            products,
        })
    }

    pub fn reactants(&self) -> &[Term] {
        &self.reactants
    }

    pub fn products(&self) -> &[Term] {
        &self.products
    }

    /// Only checks accounting: it does not prove feasibility, direction, or rate.
    pub fn validate_balance(&self) -> Result<(), ReactionError> {
        let mut elements: BTreeMap<String, i128> = BTreeMap::new();
        let mut charge = 0_i128;
        for (sign, terms) in [(-1_i128, &self.reactants), (1, &self.products)] {
            for term in terms {
                let coefficient = sign * i128::from(term.coefficient);
                for (symbol, count) in term.species.formula().composition() {
                    let delta = coefficient * i128::from(*count);
                    let total = elements.entry(symbol.clone()).or_default();
                    *total = total.checked_add(delta).ok_or(ReactionError::Overflow)?;
                }
                let delta = coefficient * i128::from(term.species.formula().charge_number());
                charge = charge.checked_add(delta).ok_or(ReactionError::Overflow)?;
            }
        }
        elements.retain(|_, delta| *delta != 0);
        if elements.is_empty() && charge == 0 {
            Ok(())
        } else {
            Err(ReactionError::Unbalanced { elements, charge })
        }
    }

    /// Net integer coefficients, so repeated terms and catalysts are handled once.
    /// Coefficients are positive for products, negative for reactants.
    pub fn net_stoichiometry(&self) -> Result<BTreeMap<Species, i128>, ReactionError> {
        let mut net = BTreeMap::new();
        for (sign, terms) in [(-1_i128, &self.reactants), (1, &self.products)] {
            for term in terms {
                let value = net.entry(term.species.clone()).or_insert(0_i128);
                *value = value
                    .checked_add(sign * i128::from(term.coefficient))
                    .ok_or(ReactionError::Overflow)?;
            }
        }
        net.retain(|_, value| *value != 0);
        Ok(net)
    }
}
