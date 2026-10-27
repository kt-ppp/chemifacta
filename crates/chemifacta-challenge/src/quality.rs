//! Qualitative merchant observations. Thresholds and dry-ion salt allocation are
//! explicit game simplifications, not sensory/relative-humidity predictions.
use std::collections::BTreeSet;

use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_lab::ChemicalAmount;
use serde::{Deserialize, Serialize};

use crate::{ChallengeError, require};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityFinding {
    Bitter,
    Hygroscopic,
    CloudyWhenDissolved,
}

impl QualityFinding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Bitter => "苦みがある",
            Self::Hygroscopic => "湿気を吸って固まりやすい",
            Self::CloudyWhenDissolved => "水に溶かすと濁る",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityClassification {
    GameSimplification,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualityRule {
    pub finding: QualityFinding,
    /// Sum of the listed salt masses divided by total dry submission mass.
    pub mass_fraction_threshold: f64,
    pub formulas: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualitySettings {
    pub classification: QualityClassification,
    pub note: String,
    pub rules: Vec<QualityRule>,
}

fn parse(text: &str, elements: &ElementTable) -> Result<Formula, ChallengeError> {
    Formula::parse(text, elements).map_err(|e| ChallengeError::Invalid(e.to_string()))
}

fn mass(formula: &Formula, elements: &ElementTable) -> Result<f64, ChallengeError> {
    Ok(formula
        .molar_mass(elements)
        .map_err(|e| ChallengeError::Invalid(e.to_string()))?
        .0)
}

impl QualitySettings {
    pub(crate) fn validate(&self, elements: &ElementTable) -> Result<(), ChallengeError> {
        require(!self.note.trim().is_empty(), "missing quality model note")?;
        require(!self.rules.is_empty(), "empty quality rules")?;
        for (index, rule) in self.rules.iter().enumerate() {
            require(
                !self.rules[..index]
                    .iter()
                    .any(|r| r.finding == rule.finding),
                "duplicate quality rule",
            )?;
            require(
                rule.mass_fraction_threshold.is_finite()
                    && (0.0..=1.0).contains(&rule.mass_fraction_threshold)
                    && !rule.formulas.is_empty(),
                "invalid quality threshold or formula list",
            )?;
            let mut seen = BTreeSet::new();
            for text in &rule.formulas {
                let f = parse(text, elements)?;
                require(f.charge_number() == 0, "quality salt must be neutral")?;
                mass(&f, elements)?;
                require(seen.insert(f), "duplicate quality salt identity")?;
            }
        }
        Ok(())
    }

    pub(crate) fn inspect(
        &self,
        inventory: &[ChemicalAmount],
        total_mass: f64,
    ) -> Result<Vec<QualityFinding>, ChallengeError> {
        let elements =
            ElementTable::builtin().map_err(|e| ChallengeError::Invalid(e.to_string()))?;
        let ion_formulas = ["Ca^2+", "Mg^2+", "SO4^2-", "Cl-"]
            .map(|s| parse(s, &elements))
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?;
        let mut ions = [0.0_f64; 4];
        let mut neutral = Vec::new();
        let mut amounts = inventory.iter().collect::<Vec<_>>();
        amounts.sort_by(|a, b| {
            a.formula
                .cmp(&b.formula)
                .then_with(|| a.mol.total_cmp(&b.mol))
        });
        for a in amounts {
            let formula = parse(&a.formula, &elements)?;
            if formula.charge_number() == 0 {
                neutral.push((formula, a.mol));
            } else if let Some(index) = ion_formulas.iter().position(|ion| ion == &formula) {
                ions[index] += a.mol;
            }
        }
        // Dry aqueous ions carry no salt identity. Allocate sulfate to Ca then
        // Mg, and remaining chloride to Ca then Mg, solely for this simplified
        // quality estimate. Do not change the material or infer its real phase.
        let [ca, mg, sulfate, chloride] = ions;
        let ca_so4 = ca.min(sulfate);
        let mg_so4 = mg.min((sulfate - ca_so4).max(0.0));
        let ca_cl2 = (ca - ca_so4).max(0.0).min(chloride / 2.0);
        let mg_cl2 = (mg - mg_so4)
            .max(0.0)
            .min((chloride / 2.0 - ca_cl2).max(0.0));
        for (formula, mol) in [
            ("CaSO4", ca_so4),
            ("MgSO4", mg_so4),
            ("CaCl2", ca_cl2),
            ("MgCl2", mg_cl2),
        ] {
            neutral.push((parse(formula, &elements)?, mol));
        }
        let mut findings = Vec::new();
        for rule in &self.rules {
            let formulas = rule
                .formulas
                .iter()
                .map(|f| parse(f, &elements))
                .collect::<Result<Vec<_>, _>>()?;
            let mut salt_mass = 0.0;
            for (formula, mol) in &neutral {
                if formulas.contains(formula) {
                    salt_mass += mol * mass(formula, &elements)?;
                }
            }
            require(salt_mass.is_finite(), "quality estimate overflow")?;
            if salt_mass / total_mass > rule.mass_fraction_threshold {
                findings.push(rule.finding);
            }
        }
        Ok(findings)
    }
}
