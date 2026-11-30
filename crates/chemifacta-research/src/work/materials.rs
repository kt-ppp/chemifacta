//! RT1b-1: what a research job physically uses (reagents from the finite
//! stock bottles, raw materials of pilot runs, fuel for the heat it
//! delivers). Prices belong to the economy; this module only counts.
//!
//! Keys: `reagent:<formula>` in mol, `raw:<operating item>` in kg.
use std::collections::BTreeMap;

use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_lab::{Bench, RecordedStep, Warning, sulfuric_acid::SulfuricEvaluation};
use serde::{Deserialize, Serialize};

use super::{MaterialConfig, Result, error};

/// Quantities by material key (see the module documentation).
pub type Materials = BTreeMap<String, f64>;

/// Stock bottles the bench and the panels draw reagents from, metered as the
/// elemental equivalent of the bottle's reagent (as `execute_lab` does), never
/// from the hidden composition of an unknown sample.
const STOCKS: [(&str, &str, &str, f64); 19] = [
    ("water", "H2O", "H", 2.0),
    ("saturated-brine", "NaCl", "Na", 1.0),
    ("sodium-carbonate", "Na2CO3", "Na", 2.0),
    ("sodium-hydroxide", "NaOH", "Na", 1.0),
    ("barium-chloride", "BaCl2", "Ba", 1.0),
    ("silver-nitrate", "AgNO3", "Ag", 1.0),
    ("sulfuric-sulfur", "S", "S", 1.0),
    ("sulfuric-nitre", "NaNO3", "N", 1.0),
    ("sulfuric-water", "H2O", "H", 2.0),
    ("sulfuric-barium-chloride", "BaCl2", "Ba", 1.0),
    ("sulfuric-dilute-hcl", "HCl", "Cl", 1.0),
    ("sulfuric-titrant", "NaOH", "Na", 1.0),
    ("recovery-lime", "Ca(OH)2", "Ca", 1.0),
    ("recovery-boiler", "H2O", "H", 2.0),
    ("recovery-titrant", "NaOH", "Na", 1.0),
    ("recovery-barium", "Ba(OH)2", "Ba", 1.0),
    // MET1c metallurgy bench.
    ("met-hydrochloric-acid", "HCl", "Cl", 1.0),
    ("met-ammonia", "NH3", "N", 1.0),
    ("met-wash-water", "H2O", "H", 2.0),
];

/// One specimen's executed operations: the bench before the first, the
/// bench after each, and the recorded steps (for heat and pilot warnings).
pub(super) struct Run<'a> {
    pub before: &'a Bench,
    pub stages: &'a [Bench],
    pub steps: &'a [RecordedStep],
}

/// Cumulative use of the given runs (summed over specimens). Withdrawals
/// from a stock bottle count when they happen: pouring back into a bottle
/// later does not erase an earlier use.
pub(super) fn usage(runs: &[Run<'_>], config: &MaterialConfig) -> Result<Materials> {
    usage_with(runs, config, true)
}

/// `usage` leaving out the heat that depends on the specimen's true water
/// or liquid (evaporation, bath): what an estimate may show (RT1c).
pub(super) fn known_usage(runs: &[Run<'_>], config: &MaterialConfig) -> Result<(Materials, bool)> {
    let all = usage_with(runs, config, true)?;
    let known = usage_with(runs, config, false)?;
    let hidden =
        all.get("raw:fuel").copied().unwrap_or(0.0) > known.get("raw:fuel").copied().unwrap_or(0.0);
    Ok((known, hidden))
}

fn usage_with(runs: &[Run<'_>], config: &MaterialConfig, hidden_heat: bool) -> Result<Materials> {
    let elements = ElementTable::builtin().map_err(error)?;
    let mut used = Materials::new();
    let mut add = |key: String, n: f64| -> Result<()> {
        if !n.is_finite() || n < 0.0 {
            return Err(error("work material amount"));
        }
        if n > 0.0 {
            *used.entry(key).or_insert(0.0) += n;
        }
        Ok(())
    };
    let equivalent = |state: &Bench, bottle: &str, element: &str, c: f64| -> Result<f64> {
        let Some(v) = state.vessels.get(bottle) else {
            return Ok(0.0);
        };
        v.inventory.iter().try_fold(0.0, |sum, n| {
            let f = Formula::parse(&n.formula, &elements).map_err(error)?;
            Ok(sum + n.mol * f64::from(*f.composition().get(element).unwrap_or(&0)) / c)
        })
    };
    for run in runs {
        let mut previous = run.before;
        for next in run.stages {
            for (bottle, formula, element, c) in STOCKS {
                let drawn = equivalent(previous, bottle, element, c)?
                    - equivalent(next, bottle, element, c)?;
                add(format!("reagent:{formula}"), drawn.max(0.0))?;
            }
            previous = next;
        }
        let mut heat = 0.0;
        for step in run.steps {
            let h = &step.result.heat;
            let mut step_heat = h.heater_j.max(0.0);
            if hidden_heat {
                step_heat += h.external_evaporation_j.max(0.0) + h.bath_j.max(0.0);
            }
            for warning in &step.result.warnings {
                match warning {
                    // Another description of the same heat input, not a
                    // second fuel purchase.
                    Warning::AmmoniaRecovery(r) => {
                        step_heat = step_heat.max(r.heat_required_j.max(0.0))
                    }
                    // ORG1e: the burner's heat of a still run (the bench's
                    // heat ledger holds no organic lots).
                    Warning::Organic(e) => {
                        use chemifacta_lab::organic::OrganicEvaluation as O;
                        let heat_in = match e.as_ref() {
                            O::CoalTar { run, .. } | O::Spirit { run, .. } => run.energy.heat_in_j,
                            O::Reflux { run, .. } => run.energy.heat_in_j,
                            _ => 0.0,
                        };
                        step_heat = step_heat.max(heat_in.max(0.0))
                    }
                    // PET1c-2: the burner's heat of a petroleum still or
                    // retort run (the heat ledger holds no petroleum lots).
                    Warning::Petroleum(e) => step_heat = step_heat.max(e.burner_j().max(0.0)),
                    Warning::SulfuricAcid(evaluation) => match evaluation.as_ref() {
                        SulfuricEvaluation::Pilot {
                            conditions,
                            sulfur_feed_kg_per_day,
                            nitre_kg_per_day,
                            nitre_pot_acid_kg_per_day,
                            steam_water_kg_per_day,
                            ..
                        } => {
                            let (feed, ratio) = match conditions.source {
                                chemifacta_lab::sulfuric_acid::SulfurSource::Sulfur => {
                                    ("sulfur", 1.0)
                                }
                                // The feed is metered as sulfur: FeS2 per 2 S.
                                chemifacta_lab::sulfuric_acid::SulfurSource::Pyrite => (
                                    "pyrite",
                                    molar_mass("FeS2", &elements)?
                                        / (2.0 * molar_mass("S", &elements)?),
                                ),
                            };
                            add(format!("raw:{feed}"), sulfur_feed_kg_per_day * ratio)?;
                            add("raw:nitre".into(), *nitre_kg_per_day)?;
                            // The nitre pot's acid is 78% H2SO4 (CH1a).
                            add("raw:sulfuric_acid".into(), nitre_pot_acid_kg_per_day * 0.78)?;
                            add(
                                "raw:water".into(),
                                steam_water_kg_per_day + nitre_pot_acid_kg_per_day * 0.22,
                            )?;
                        }
                        // The absorber test's finite charge: 1 kg of 78% acid.
                        SulfuricEvaluation::Absorber { .. } => {
                            add("raw:sulfuric_acid".into(), 0.78)?;
                            add("raw:water".into(), 0.22)?;
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
            heat += step_heat;
        }
        add("raw:fuel".into(), heat / config.fuel_effective_j_per_kg)?;
    }
    Ok(used)
}

fn molar_mass(formula: &str, elements: &ElementTable) -> Result<f64> {
    Ok(Formula::parse(formula, elements)
        .map_err(error)?
        .molar_mass(elements)
        .map_err(error)?
        .0)
}

/// Per-job cumulative quantities already set aside (bought or drawn from the
/// laboratory's store). A later cumulative total charges only its increase,
/// so the same job is never charged twice for the same use, and a counter
/// that is reported again unchanged charges nothing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meter {
    totals: Materials,
}

impl Meter {
    pub fn totals(&self) -> &Materials {
        &self.totals
    }
    /// The increase of `cumulative` over what is already recorded. A key that
    /// disappears or decreases is a reset counter: it needs a new job.
    pub fn difference(&self, cumulative: &Materials) -> Result<Materials> {
        if self.totals.keys().any(|k| !cumulative.contains_key(k)) {
            return Err(error("cumulative usage reset requires a new job"));
        }
        let mut delta = Materials::new();
        for (key, &value) in cumulative {
            let previous = self.totals.get(key).copied().unwrap_or(0.0);
            if !value.is_finite() || value < 0.0 || value < previous {
                return Err(error("invalid cumulative usage"));
            }
            if value > previous {
                delta.insert(key.clone(), value - previous);
            }
        }
        Ok(delta)
    }
    /// Record `cumulative` as set aside (after its difference was settled).
    pub fn record(&mut self, cumulative: &Materials) -> Result<()> {
        self.difference(cumulative)?;
        self.totals = cumulative.clone();
        Ok(())
    }
    pub(super) fn validate(&self) -> Result<()> {
        valid_materials(&self.totals)
    }
}

pub(super) fn valid_materials(m: &Materials) -> Result<()> {
    super::require(
        m.len() <= 256
            && m.iter().all(|(k, v)| {
                (k.starts_with("reagent:") || k.starts_with("raw:"))
                    && k.len() <= 64
                    && v.is_finite()
                    && *v >= 0.0
                    && *v <= 1e12
            }),
        "work materials",
    )
}

/// `a - b`, clamped at zero (rounding of the same quantities).
pub(super) fn subtract(a: &Materials, b: &Materials) -> Materials {
    a.iter()
        .filter_map(|(k, &v)| {
            let rest = v - b.get(k).copied().unwrap_or(0.0);
            (rest > 0.0).then(|| (k.clone(), rest))
        })
        .collect()
}

pub(super) fn add_into(target: &mut Materials, source: &Materials) {
    for (k, &v) in source {
        if v > 0.0 {
            *target.entry(k.clone()).or_insert(0.0) += v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_core::petroleum_refining::Cut;
    use chemifacta_lab::{Operation, petroleum};

    /// PET1c-2: the petroleum still's burner heat is fuel.
    #[test]
    fn a_petroleum_run_burns_its_burners_heat() {
        let config = crate::work::WorkConfig::bundled().unwrap().materials;
        let mut lab = petroleum::petroleum_lab(1).unwrap();
        let before = lab.state().clone();
        lab.execute(Operation::DistillPetroleum {
            source: petroleum::CRUDE_PARAFFINIC.into(),
            charge_kg: 1.0,
            cuts: vec![Cut::Naphtha, Cut::Kerosene],
            receivers: vec!["petroleum-cut-1-1".into(), "petroleum-cut-1-2".into()],
            residue: "petroleum-residue-1-1".into(),
            slow: false,
        })
        .unwrap();
        let record = lab.record();
        let burner_j: f64 = record.steps[0]
            .result
            .warnings
            .iter()
            .filter_map(|w| match w {
                Warning::Petroleum(e) => Some(e.burner_j()),
                _ => None,
            })
            .sum();
        assert!(burner_j > 1e5, "{burner_j}");
        let run = Run {
            before: &before,
            stages: &[lab.state().clone()],
            steps: &record.steps,
        };
        let used = usage(&[run], &config).unwrap();
        let fuel = used["raw:fuel"];
        assert!(
            (fuel - burner_j / config.fuel_effective_j_per_kg).abs() < 1e-9,
            "{fuel}"
        );
    }
}
