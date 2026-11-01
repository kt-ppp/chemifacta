//! R1: finite lime basification and cross-current equilibrium-stage stripping.
//!
//! Henry data are inherited from M3a; stage efficiency and contact time are
//! uncalibrated equipment approximations, never research/knowledge bonuses.
//! All inventory boundaries are at 298.15 K except the steam vent. Recovered
//! NH3 is a gas delivery boundary to the downstream absorber: its absorption
//! heat and solvent inventory belong to that downstream operation.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    brine_data::BrineDatabase,
    element::ElementTable,
    high_temperature::HighTemperatureDatabase,
    mixture::Mixture,
    reaction::{Reaction, Term},
    species::{Phase, Species},
    units::{AmountOfSubstance, Temperature},
};

const REFERENCE_K: f64 = 298.15;
/// Fixed demonstration apparatus properties, shared across lab/pilot/factory.
/// They are uncalibrated estimates, not player sliders or research bonuses.
pub const STRIPPER_STAGE_EFFICIENCY: f64 = 0.65;
pub const ABSORBER_STAGE_EFFICIENCY: f64 = 0.9;
/// Uncalibrated equipment time scale, not a measured NH3 rate constant.
pub const CONTACT_TIME_SCALE_S: f64 = 300.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbsorberConditions {
    pub temperature_k: f64,
    pub stages: u32,
    pub stage_efficiency: f64,
    /// Existing downstream solvent capacity, relative to feed solvent water.
    /// This is an operating envelope, NOT water silently added to inventory.
    pub water_ratio_kg_per_kg_feed_water: f64,
}
impl Default for AbsorberConditions {
    fn default() -> Self {
        Self {
            temperature_k: 298.15,
            stages: 2,
            stage_efficiency: ABSORBER_STAGE_EFFICIENCY,
            water_ratio_kg_per_kg_feed_water: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryConditions {
    /// Desired Ca(OH)2 / (initial NH4+ / 2); actual finite lime limits use.
    pub lime_stoichiometric_ratio: f64,
    pub temperature_k: f64,
    pub stages: u32,
    pub stage_efficiency: f64,
    /// Total fresh steam across all stripping stages / initial solvent water.
    pub steam_ratio_kg_per_kg_water: f64,
    /// Per-stage contact time. Efficiency = eta * (1-exp(-time/300 s)).
    pub contact_time_s: f64,
    pub absorber: AbsorberConditions,
}
impl Default for RecoveryConditions {
    fn default() -> Self {
        Self {
            lime_stoichiometric_ratio: 1.0,
            temperature_k: 353.15,
            stages: 2,
            stage_efficiency: STRIPPER_STAGE_EFFICIENCY,
            steam_ratio_kg_per_kg_water: 0.08,
            contact_time_s: 300.0,
            absorber: AbsorberConditions::default(),
        }
    }
}
impl RecoveryConditions {
    /// Demonstration of more stages/stronger operation, not an unlocked recipe
    /// or a guaranteed/calibrated recovery percentage.
    pub fn improved() -> Self {
        Self {
            lime_stoichiometric_ratio: 1.1,
            temperature_k: 373.15,
            stages: 32,
            stage_efficiency: STRIPPER_STAGE_EFFICIENCY,
            steam_ratio_kg_per_kg_water: 0.3,
            contact_time_s: 1800.0,
            absorber: AbsorberConditions {
                stages: 32,
                stage_efficiency: ABSORBER_STAGE_EFFICIENCY,
                ..AbsorberConditions::default()
            },
        }
    }
    pub fn validate(&self) -> Result<(), RecoveryError> {
        let positive_range = |x: f64, lo: f64, hi: f64| x.is_finite() && (lo..=hi).contains(&x);
        require(
            positive_range(self.temperature_k, REFERENCE_K, 373.15)
                && positive_range(self.absorber.temperature_k, 273.15, 373.15),
            "stripper must be 298.15..373.15 K; absorber 273.15..373.15 K",
        )?;
        require(
            [self.stages, self.absorber.stages]
                .into_iter()
                .all(|n| n <= 128),
            "stage count exceeds software limit 128",
        )?;
        require(
            [self.stage_efficiency, self.absorber.stage_efficiency]
                .into_iter()
                .all(|x| positive_range(x, 0.0, 1.0)),
            "stage efficiency must be 0..1",
        )?;
        require(
            [
                self.lime_stoichiometric_ratio,
                self.steam_ratio_kg_per_kg_water,
                self.contact_time_s,
                self.absorber.water_ratio_kg_per_kg_feed_water,
            ]
            .into_iter()
            .all(|x| x.is_finite() && x >= 0.0),
            "lime, steam, time and absorber water must be finite and nonnegative",
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecoveryResult {
    pub recovery_fraction: f64,
    /// Stripped NH3 / initial NH4+ plus NH3(aq), before downstream losses.
    pub stripping_recovery_fraction: f64,
    pub recovered_nh3_mol: f64,
    /// NH4+ plus unstripped NH3(aq), as NH3-equivalent mol.
    pub residual_ammonia_mol: f64,
    pub vent_nh3_mol: f64,
    pub stripped_nh3_mol: f64,
    pub lime_required_mol: f64,
    pub lime_consumed_mol: f64,
    pub steam_kg: f64,
    pub heat_required_j: f64,
    pub rejected_heat_j: f64,
    pub inlet_enthalpy_j: f64,
    pub outlet_enthalpy_j: f64,
    pub energy_residual_j: f64,
    pub residual: Mixture,
    pub recovered: Mixture,
    pub vent: Mixture,
    /// Explicit fresh H2O(l) at 298.15 K, converted to vent H2O(g).
    pub steam_feed: Mixture,
    pub vent_temperature_k: f64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Error)]
pub enum RecoveryError {
    #[error("unsupported ammonia recovery condition: {0}")]
    Invalid(&'static str),
    #[error("ammonia recovery chemistry: {0}")]
    Chemistry(String),
}
fn chemistry(e: impl std::fmt::Display) -> RecoveryError {
    RecoveryError::Chemistry(e.to_string())
}
fn require(ok: bool, message: &'static str) -> Result<(), RecoveryError> {
    if ok {
        Ok(())
    } else {
        Err(RecoveryError::Invalid(message))
    }
}

#[derive(Debug, Clone)]
pub struct AmmoniaRecoveryModel {
    data: BrineDatabase,
    thermal: HighTemperatureDatabase,
    elements: ElementTable,
}
impl AmmoniaRecoveryModel {
    pub fn builtin() -> Result<Self, RecoveryError> {
        Ok(Self {
            data: BrineDatabase::builtin().map_err(chemistry)?,
            thermal: HighTemperatureDatabase::builtin().map_err(chemistry)?,
            elements: ElementTable::builtin().map_err(chemistry)?,
        })
    }

    /// Transactional finite-inventory operation at 1 atm. Feed must contain
    /// explicit liquid water, ionic NH4Cl and the actual Ca(OH)2(s) charge.
    /// Other species are carried through, provided reference enthalpy exists.
    /// No NH4+ acid/base re-equilibration or concentrated-brine gamma is inferred.
    pub fn recover(
        &self,
        input: &Mixture,
        conditions: &RecoveryConditions,
    ) -> Result<RecoveryResult, RecoveryError> {
        self.calculate(input, conditions, true)
    }

    /// Same stripping calculation, with all stripped NH3 delivered to a
    /// downstream quantitative analytical trap. The caller MUST provide and
    /// react finite acid; this method does not create an acid reservoir.
    /// Neutral-water absorber conditions do not affect this result.
    pub fn strip(
        &self,
        input: &Mixture,
        conditions: &RecoveryConditions,
    ) -> Result<RecoveryResult, RecoveryError> {
        self.calculate(input, conditions, false)
    }

    fn calculate(
        &self,
        input: &Mixture,
        conditions: &RecoveryConditions,
        include_absorber: bool,
    ) -> Result<RecoveryResult, RecoveryError> {
        conditions.validate()?;
        let species = |f, phase| Species::parse(f, phase, &self.elements).map_err(chemistry);
        let water = species("H2O", Phase::Liquid)?;
        let steam = species("H2O", Phase::Gas)?;
        let ammonium = species("NH4+", Phase::Aqueous)?;
        let ammonia = species("NH3", Phase::Aqueous)?;
        let gas = species("NH3", Phase::Gas)?;
        let lime = species("Ca(OH)2", Phase::Solid)?;
        let calcium = species("Ca^2+", Phase::Aqueous)?;
        let water_molar_mass = water
            .formula()
            .molar_mass(&self.elements)
            .map_err(chemistry)?
            .0;
        let water_kg = input.amount(&water).0 * water_molar_mass;
        require(
            water_kg.is_finite() && water_kg > 0.0,
            "finite liquid solvent water required",
        )?;
        require(
            input.amount(&gas).0 == 0.0,
            "feed gaseous NH3 must be separated first",
        )?;
        require(
            input.total_charge().map_err(chemistry)?.0.abs() < 1e-7,
            "feed must be charge neutral",
        )?;
        let total_ammonia = input.amount(&ammonium).0 + input.amount(&ammonia).0;
        let lime_required_mol =
            0.5 * input.amount(&ammonium).0 * conditions.lime_stoichiometric_ratio;
        let lime_consumed_mol = lime_required_mol
            .min(input.amount(&lime).0)
            .min(0.5 * input.amount(&ammonium).0);
        require(lime_required_mol.is_finite(), "lime demand overflow")?;
        let mut residual = input.clone();
        let basification = Reaction::new(
            vec![Term::new(ammonium.clone(), 2), Term::new(lime, 1)],
            vec![
                Term::new(ammonia.clone(), 2),
                Term::new(calcium, 1),
                Term::new(water.clone(), 2),
            ],
        )
        .map_err(chemistry)?;
        residual
            .apply_extent(&basification, AmountOfSubstance(lime_consumed_mol))
            .map_err(chemistry)?;
        let active = conditions.stages > 0
            && conditions.contact_time_s > 0.0
            && conditions.stage_efficiency > 0.0;
        let steam_kg = if active {
            water_kg * conditions.steam_ratio_kg_per_kg_water
        } else {
            0.0
        };
        let steam_mol = steam_kg / water_molar_mass;
        require(steam_mol.is_finite(), "steam overflow")?;
        let henry = self
            .data
            .henry_mol_kg_atm("nh3", Temperature(conditions.temperature_k))
            .map_err(chemistry)?;
        let liquid_kg = residual.amount(&water).0 * water_molar_mass;
        let mut remaining = residual.amount(&ammonia).0;
        let efficiency = conditions.stage_efficiency
            * -(-conditions.contact_time_s / CONTACT_TIME_SCALE_S).exp_m1();
        // Fresh carrier is split equally across cross-current stages. Henry:
        // (A-x)/W = H*x/(G+x), with ideal gas at 1 atm, gamma_NH3=1.
        if steam_mol > 0.0 {
            let carrier = steam_mol / f64::from(conditions.stages);
            for _ in 0..conditions.stages {
                let b = carrier + henry * liquid_kg - remaining;
                let root = b.hypot(2.0 * remaining.sqrt() * carrier.sqrt());
                let equilibrium_transfer = if b >= 0.0 {
                    remaining * (2.0 * carrier / (root + b))
                } else {
                    0.5 * (root - b)
                };
                remaining -= efficiency * equilibrium_transfer.min(remaining);
            }
        }
        let stripped = (residual.amount(&ammonia).0 - remaining).max(0.0);
        residual
            .set_amount(ammonia, AmountOfSubstance(remaining))
            .map_err(chemistry)?;
        let absorber_h = self
            .data
            .henry_mol_kg_atm("nh3", Temperature(conditions.absorber.temperature_k))
            .map_err(chemistry)?;
        let mut uncaptured = if include_absorber { stripped } else { 0.0 };
        if include_absorber && conditions.absorber.stages > 0 {
            // Each stage has fresh/equivalent unsaturated downstream solvent.
            let capacity =
                absorber_h * water_kg * conditions.absorber.water_ratio_kg_per_kg_feed_water
                    / f64::from(conditions.absorber.stages);
            require(capacity.is_finite(), "absorber capacity overflow")?;
            for _ in 0..conditions.absorber.stages {
                // Exact finite gas/liquid equilibrium for NH3 with fixed carrier.
                // u = gas NH3 remaining; u^2 + (G+C-A)u - A*G = 0.
                let b = steam_mol + capacity - uncaptured;
                let root = b.hypot(2.0 * uncaptured.sqrt() * steam_mol.sqrt());
                let gas_remaining = if b >= 0.0 {
                    if root + b == 0.0 {
                        0.0
                    } else {
                        uncaptured * (2.0 * steam_mol / (root + b))
                    }
                } else {
                    0.5 * (root - b)
                };
                uncaptured -=
                    conditions.absorber.stage_efficiency * (uncaptured - gas_remaining).max(0.0);
            }
        }
        let recovered_nh3_mol = stripped - uncaptured;
        let mut recovered = Mixture::new();
        recovered
            .set_amount(gas.clone(), AmountOfSubstance(recovered_nh3_mol))
            .map_err(chemistry)?;
        let mut vent = Mixture::new();
        vent.set_amount(gas, AmountOfSubstance(uncaptured))
            .map_err(chemistry)?;
        vent.set_amount(steam, AmountOfSubstance(steam_mol))
            .map_err(chemistry)?;
        let mut steam_feed = Mixture::new();
        steam_feed
            .set_amount(water.clone(), AmountOfSubstance(steam_mol))
            .map_err(chemistry)?;
        let inlet_enthalpy_j =
            self.enthalpy(input, REFERENCE_K)? + self.enthalpy(&steam_feed, REFERENCE_K)?;
        let outlet_enthalpy_j = self.enthalpy(&residual, REFERENCE_K)?
            + self.enthalpy(&recovered, REFERENCE_K)?
            + self.enthalpy(&vent, conditions.temperature_k)?;
        // Explicit partial sensible duty for solvent ONLY: missing aqueous
        // Cp is never replaced by water Cp. Equal rejection cools solvent back.
        let water_sensible_j = input.amount(&water).0
            * (self
                .thermal
                .state(&water, Temperature(conditions.temperature_k))
                .map_err(chemistry)?
                .h_j_per_mol
                - self
                    .thermal
                    .state(&water, Temperature(REFERENCE_K))
                    .map_err(chemistry)?
                    .h_j_per_mol);
        let net_heating = outlet_enthalpy_j - inlet_enthalpy_j + water_sensible_j;
        let heat_required_j = net_heating.max(0.0);
        let rejected_heat_j = water_sensible_j + (-net_heating).max(0.0);
        let energy_residual_j =
            inlet_enthalpy_j + heat_required_j - outlet_enthalpy_j - rejected_heat_j;
        require(
            [
                heat_required_j,
                rejected_heat_j,
                energy_residual_j,
                recovered_nh3_mol,
                remaining,
            ]
            .into_iter()
            .all(f64::is_finite),
            "nonfinite recovery result",
        )?;
        let mut warnings = vec![
            "Simplification: finite stoichiometric basification; no NH4+/NH3/OH- re-equilibration, competing acid/carbonate demand or lime dissolution kinetics".into(),
            "Simplification: cross-current equilibrium stages, ideal gas at 1 atm and gamma_NH3=1; no concentrated-brine salting effects or steam condensation/flash".into(),
            "Simplification: stage efficiency and 300 s contact-time scale are uncalibrated equipment parameters; not measured kinetic constants".into(),
            "Simplification: absorber conditions predict downstream capture loss; captured NH3 is delivered as gas, solvent inventory and absorption heat are accounted downstream".into(),
            "Estimated partial thermal duty: pure solvent sensible H plus standard reaction/desorption and steam vaporization H; missing solute Cp/excess H and heat integration are not supplied, so this is not a rigorous lower bound".into(),
            "M3a Henry source: pinned USGS PHREEQC phreeqc.dat NH3(g), lines 1248..1253; M12a H: existing NBS/NIST data; independent evaluations are not one consistent Gibbs dataset".into(),
        ];
        if !include_absorber {
            warnings.push("Analytical stripping mode: all stripped NH3 delivered to finite acid trap downstream; neutral-water absorber loss bypassed, no acid inventory or acid reaction heat supplied by core".into());
        }
        for w in self.data.warnings("henry_nh3").map_err(chemistry)? {
            warnings.push(format!("henry_nh3: {w:?}"));
        }
        Ok(RecoveryResult {
            recovery_fraction: if total_ammonia > 0.0 {
                recovered_nh3_mol / total_ammonia
            } else {
                0.0
            },
            stripping_recovery_fraction: if total_ammonia > 0.0 {
                stripped / total_ammonia
            } else {
                0.0
            },
            recovered_nh3_mol,
            residual_ammonia_mol: residual.amount(&ammonium).0 + remaining,
            vent_nh3_mol: uncaptured,
            stripped_nh3_mol: stripped,
            lime_required_mol,
            lime_consumed_mol,
            steam_kg,
            heat_required_j,
            rejected_heat_j,
            inlet_enthalpy_j,
            outlet_enthalpy_j,
            energy_residual_j,
            residual,
            recovered,
            vent,
            steam_feed,
            vent_temperature_k: conditions.temperature_k,
            warnings,
        })
    }
    fn enthalpy(&self, inventory: &Mixture, temperature_k: f64) -> Result<f64, RecoveryError> {
        inventory.amounts().iter().try_fold(0.0, |h, (s, n)| {
            Ok(h + n.0
                * self
                    .thermal
                    .state(s, Temperature(temperature_k))
                    .map_err(chemistry)?
                    .h_j_per_mol)
        })
    }
}
