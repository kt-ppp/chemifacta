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

mod contactor;
pub use contactor::{ContactorDesign, ContactorPerformance};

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
    /// None preserves the R1 apparatus and its serialized representation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contactor: Option<ContactorDesign>,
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
            contactor: None,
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
    /// Physical internals, independent of research or knowledge state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contactor: Option<ContactorDesign>,
    /// Desired Ca(OH)2 / (initial NH4+ / 2); actual finite lime limits use.
    pub lime_stoichiometric_ratio: f64,
    pub temperature_k: f64,
    pub stages: u32,
    pub stage_efficiency: f64,
    /// Total fresh steam across all stripping stages / initial solvent water.
    pub steam_ratio_kg_per_kg_water: f64,
    /// Tray seconds per stage; packing seconds per metre (known imposed time).
    /// Legacy/trays: eta*(1-exp(-time/300)); packing: HETP=HOG/approach.
    pub contact_time_s: f64,
    pub absorber: AbsorberConditions,
}
impl Default for RecoveryConditions {
    fn default() -> Self {
        Self {
            contactor: None,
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
            contactor: None,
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
        )?;
        self.contactor_performance()?;
        self.absorber.contactor_performance()?;
        Ok(())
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
    /// All Ca(OH)2 that reacted, including that precipitated as calcite.
    pub lime_consumed_mol: f64,
    /// PROC3: dissolved carbonate precipitated as CaCO3 (0 in `Legacy`).
    pub carbonate_precipitated_mol: f64,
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

/// How the charged lime reacts with the still's feed (docs/core/PROC3.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LimeChemistry {
    /// **PROC3** (the default): every Ca(OH)2 in the feed reacts. It first
    /// precipitates the dissolved carbonate as calcite (CO2(aq), then HCO3-,
    /// then CO3^2-; HCO3- + Ca^2+ + NH3 -> CaCO3 + NH4+ has K ~ 10^7.4 from
    /// the pinned PHREEQC calcite Ksp and carbonate Ka2), the hydroxide this
    /// releases deprotonates NH4+, and the rest basifies NH4+. Surplus lime
    /// stays solid in the residue.
    #[default]
    CarbonateFirst,
    /// R1..PROC2 compatibility mode for older saves: lime use is
    /// min(ratio * NH4+/2, charged lime, NH4+/2); carbonate never reacts.
    /// Only keeps older, less faithful saves readable; not a game rule.
    Legacy,
}

#[derive(Debug, Clone)]
pub struct AmmoniaRecoveryModel {
    data: BrineDatabase,
    thermal: HighTemperatureDatabase,
    elements: ElementTable,
    lime: LimeChemistry,
}
impl AmmoniaRecoveryModel {
    pub fn builtin() -> Result<Self, RecoveryError> {
        Ok(Self {
            data: BrineDatabase::builtin().map_err(chemistry)?,
            thermal: HighTemperatureDatabase::builtin().map_err(chemistry)?,
            elements: ElementTable::builtin().map_err(chemistry)?,
            lime: LimeChemistry::default(),
        })
    }
    /// The same model with the given lime chemistry (old saves: `Legacy`).
    pub fn with_lime_chemistry(mut self, lime: LimeChemistry) -> Self {
        self.lime = lime;
        self
    }
    pub fn lime_chemistry(&self) -> LimeChemistry {
        self.lime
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
        self.calculate(input, conditions, true, None)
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
        self.calculate(input, conditions, false, None)
    }

    /// Inversion kernel: candidate efficiency is supplied by the caller, not
    /// read from the apparatus correlation. Intended for measured-data fitting.
    pub fn strip_with_efficiency(
        &self,
        input: &Mixture,
        conditions: &RecoveryConditions,
        efficiency: f64,
    ) -> Result<RecoveryResult, RecoveryError> {
        require(
            efficiency.is_finite() && (0.0..=1.0).contains(&efficiency),
            "candidate efficiency must be 0..1",
        )?;
        require(
            !matches!(conditions.contactor, Some(ContactorDesign::Packed { .. })),
            "use candidate HETP for packing",
        )?;
        self.calculate(
            input,
            conditions,
            false,
            Some(ContactorPerformance {
                stage_efficiency: efficiency,
                equivalent_stages: f64::from(conditions.stages) * efficiency,
                hetp_m: None,
            }),
        )
    }
    /// Inversion kernel with candidate HETP, independent of the true HETP.
    pub fn strip_with_hetp(
        &self,
        input: &Mixture,
        conditions: &RecoveryConditions,
        hetp_m: f64,
    ) -> Result<RecoveryResult, RecoveryError> {
        let Some(ContactorDesign::Packed { height_m }) = conditions.contactor else {
            return Err(RecoveryError::Invalid("candidate HETP requires packing"));
        };
        require(
            hetp_m.is_finite() && hetp_m > 0.0 && height_m / hetp_m <= 4096.0,
            "candidate HETP outside numerical envelope",
        )?;
        self.calculate(
            input,
            conditions,
            false,
            Some(ContactorPerformance {
                stage_efficiency: 1.0,
                equivalent_stages: height_m / hetp_m,
                hetp_m: Some(hetp_m),
            }),
        )
    }

    fn calculate(
        &self,
        input: &Mixture,
        conditions: &RecoveryConditions,
        include_absorber: bool,
        fitted: Option<ContactorPerformance>,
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
        require(lime_required_mol.is_finite(), "lime demand overflow")?;
        let mut residual = input.clone();
        let reaction = |reactants: Vec<Term>, products: Vec<Term>| {
            Reaction::new(reactants, products).map_err(chemistry)
        };
        let basification = reaction(
            vec![Term::new(ammonium.clone(), 2), Term::new(lime.clone(), 1)],
            vec![
                Term::new(ammonia.clone(), 2),
                Term::new(calcium, 1),
                Term::new(water.clone(), 2),
            ],
        )?;
        let mut carbonate_precipitated_mol = 0.0;
        let lime_consumed_mol = match self.lime {
            LimeChemistry::Legacy => {
                let used = lime_required_mol
                    .min(input.amount(&lime).0)
                    .min(0.5 * input.amount(&ammonium).0);
                residual
                    .apply_extent(&basification, AmountOfSubstance(used))
                    .map_err(chemistry)?;
                used
            }
            LimeChemistry::CarbonateFirst => {
                let calcite = species("CaCO3", Phase::Solid)?;
                let hydroxide = species("OH-", Phase::Aqueous)?;
                let ca_oh = || Term::new(lime.clone(), 1);
                // Strongest acid first; each step precipitates one CaCO3.
                let steps = [
                    reaction(
                        vec![Term::new(species("CO2", Phase::Aqueous)?, 1), ca_oh()],
                        vec![Term::new(calcite.clone(), 1), Term::new(water.clone(), 1)],
                    )?,
                    reaction(
                        vec![Term::new(species("HCO3-", Phase::Aqueous)?, 1), ca_oh()],
                        vec![
                            Term::new(calcite.clone(), 1),
                            Term::new(water.clone(), 1),
                            Term::new(hydroxide.clone(), 1),
                        ],
                    )?,
                    reaction(
                        vec![Term::new(species("CO3^2-", Phase::Aqueous)?, 1), ca_oh()],
                        vec![
                            Term::new(calcite.clone(), 1),
                            Term::new(hydroxide.clone(), 2),
                        ],
                    )?,
                    // Released hydroxide deprotonates NH4+ (pKa 9.25).
                    reaction(
                        vec![Term::new(ammonium.clone(), 1), Term::new(hydroxide, 1)],
                        vec![Term::new(ammonia.clone(), 1), Term::new(water.clone(), 1)],
                    )?,
                    basification.clone(),
                ];
                let charged = residual.amount(&lime).0;
                for (i, step) in steps.iter().enumerate() {
                    let extent = residual
                        .max_extent(step)
                        .map_err(chemistry)?
                        .map_or(0.0, |x| x.0);
                    residual
                        .apply_extent(step, AmountOfSubstance(extent))
                        .map_err(chemistry)?;
                    if i < 3 {
                        carbonate_precipitated_mol += extent;
                    }
                }
                charged - residual.amount(&lime).0
            }
        };
        let stripper = fitted.unwrap_or(conditions.contactor_performance()?);
        let absorber = conditions.absorber.contactor_performance()?;
        let active = (if stripper.hetp_m.is_some() {
            stripper.equivalent_stages > 0.0
        } else {
            conditions.stages > 0
        }) && conditions.contact_time_s > 0.0
            && stripper.stage_efficiency > 0.0;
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
        let efficiency = if stripper.hetp_m.is_some() {
            // Packing approach is included in effective HETP, including fitted
            // HETP; do not apply the finite-time correction a second time.
            stripper.stage_efficiency
        } else {
            stripper.stage_efficiency
                * -(-conditions.contact_time_s / CONTACT_TIME_SCALE_S).exp_m1()
        };
        // Fresh carrier is split equally across cross-current stages. Henry:
        // (A-x)/W = H*x/(G+x), with ideal gas at 1 atm, gamma_NH3=1.
        if steam_mol > 0.0 {
            remaining = contactor::fractional_stages(conditions.stages, &stripper, |stages| {
                if stages == 0 {
                    return remaining;
                }
                let carrier = steam_mol / f64::from(stages);
                let mut remaining = remaining;
                for _ in 0..stages {
                    let b = carrier + henry * liquid_kg - remaining;
                    let root = b.hypot(2.0 * remaining.sqrt() * carrier.sqrt());
                    let equilibrium_transfer = if b >= 0.0 {
                        remaining * (2.0 * carrier / (root + b))
                    } else {
                        0.5 * (root - b)
                    };
                    remaining -= efficiency * equilibrium_transfer.min(remaining);
                }
                remaining
            });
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
        if include_absorber {
            // Fixed TOTAL downstream solvent; fractional stage surrogate
            // interpolates adjacent full finite-inventory solutions.
            let capacity_total =
                absorber_h * water_kg * conditions.absorber.water_ratio_kg_per_kg_feed_water;
            require(capacity_total.is_finite(), "absorber capacity overflow")?;
            uncaptured =
                contactor::fractional_stages(conditions.absorber.stages, &absorber, |stages| {
                    if stages == 0 {
                        return uncaptured;
                    }
                    let capacity = capacity_total / f64::from(stages);
                    let mut uncaptured = uncaptured;
                    for _ in 0..stages {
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
                            absorber.stage_efficiency * (uncaptured - gas_remaining).max(0.0);
                    }
                    uncaptured
                });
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
            match self.lime {
                LimeChemistry::Legacy => "Simplification: finite stoichiometric basification; no NH4+/NH3/OH- re-equilibration, competing acid/carbonate demand or lime dissolution kinetics".into(),
                LimeChemistry::CarbonateFirst => "PROC3: lime first precipitates dissolved carbonate as calcite (complete; K~10^7.4 from PHREEQC calcite Ksp and Ka2, unit activities), then basifies NH4+; no NH4+/NH3/OH- re-equilibration, no lime dissolution kinetics, no slow CaCO3 + NH4Cl reaction on boiling (Schreib 1906 pp.308-313)".into(),
            },
            "Simplification: cross-current equilibrium stages, ideal gas at 1 atm and gamma_NH3=1; no concentrated-brine salting effects or steam condensation/flash".into(),
            "Simplification: stage efficiency and 300 s contact-time scale are uncalibrated equipment parameters; not measured kinetic constants".into(),
            "Simplification: absorber conditions predict downstream capture loss; captured NH3 is delivered as gas, solvent inventory and absorption heat are accounted downstream".into(),
            "Estimated partial thermal duty: pure solvent sensible H plus standard reaction/desorption and steam vaporization H; missing solute Cp/excess H and heat integration are not supplied, so this is not a rigorous lower bound".into(),
            "M3a Henry source: pinned USGS PHREEQC phreeqc.dat NH3(g), lines 1248..1253; M12a H: existing NBS/NIST data; independent evaluations are not one consistent Gibbs dataset".into(),
        ];
        if conditions.contactor.is_some() || conditions.absorber.contactor.is_some() {
            warnings.push("R2 engineering estimate: AIChE-1958 tray NTU / Onda-1968 packing correlations at nominal scaled loading; pure-water transport proxies, geometry and HTU-to-HETP conversion are estimates, not calibrated ammonia/brine equipment data; cross-current equivalent stages are not a countercurrent tower solver".into());
        }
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
            carbonate_precipitated_mol,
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
