//! R1: finite stock operations and an analytical calculation from real readings.
use std::collections::BTreeSet;

pub use crate::test_tower::{
    PILOT_RECOVERED_CONCENTRATION, PILOT_TOTAL_RECOVERY, TOWER_EFFICIENCY, TOWER_HETP,
    TOWER_INLET_CONCENTRATION, TOWER_OUTLET_CONCENTRATION, TOWER_STRIPPING_RECOVERY,
    run_test_tower,
};
pub use chemifacta_core::ammonia_recovery::{
    AbsorberConditions, ContactorDesign, RecoveryConditions,
};
use chemifacta_core::{ammonia_recovery::AmmoniaRecoveryModel, units::AmountOfSubstance};
use serde::{Deserialize, Serialize};

use crate::{
    chemistry::{REFERENCE_K, WATER_MOLAR_KG, core_error, from_mixture, nonnegative},
    *,
};

pub const FLASK: &str = "recovery-flask";
pub const ABSORBER: &str = "recovery-absorber";
pub const LIME: &str = "recovery-lime";
pub const BOILER: &str = "recovery-boiler";
pub const TITRANT: &str = "recovery-titrant";
pub const VOLUME_METER: &str = "recovery-volume";
pub const PH_METER: &str = "recovery-ph";
pub const ANALYSIS: &str = "recovery-back-titration";
pub const INITIAL_AMMONIUM_MOL: f64 = 0.01;
pub const INITIAL_ACID_MOL: f64 = 0.015;
pub const TITRANT_MOL_PER_M3: f64 = 100.0;
pub const INITIAL_TITRANT_M3: f64 = 0.0002;
/// Conservative scenario method allowance, not certified analytical accuracy.
pub const ENDPOINT_TOLERANCE_MOL: f64 = 0.00005;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecoveryEvaluation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lime_model_quality: Option<chemifacta_core::ammonia_recovery::LimeModelQuality>,
    pub analytical_acid_trap: bool,
    pub stripping_fraction: f64,
    pub stripped_nh3_mol: f64,
    pub conditions: RecoveryConditions,
    pub recovery_fraction: f64,
    pub recovered_nh3_mol: f64,
    pub residual_ammonia_mol: f64,
    pub vent_nh3_mol: f64,
    pub steam_kg: f64,
    pub heat_required_j: f64,
    pub energy_residual_j: f64,
    pub warnings: Vec<String>,
    /// R3 (absent in older records): the pre-heater's NH3 and CO2, and the
    /// carbonate of the liquor where the lime goes in, mol.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub preheater_nh3_mol: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub preheater_co2_mol: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lime_stage_carbonate_mol: f64,
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

/// Backend artifact; importers must call validate, including after deserialization.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecoveryPilotRecord {
    record: ExperimentRecord,
}
impl RecoveryPilotRecord {
    pub fn from_lab(record: ExperimentRecord) -> Result<Self, LabError> {
        Lab::replay(&record)?;
        // R1's explicit pilot campaign is a >=10 kg-water batch. This is a
        // prototype apparatus requirement, not a chemical law or research flag.
        let initial = record
            .initial
            .vessels
            .get(FLASK)
            .ok_or_else(|| LabError::Invalid("pilot flask missing".into()))?;
        let chemistry = crate::chemistry::Chemistry::builtin()?;
        if chemistry.water_mol(&initial.inventory)? * WATER_MOLAR_KG < 10.0 - 1e-10 {
            return Err(LabError::Invalid(
                "pilot campaign requires at least 10 kg feed water".into(),
            ));
        }
        if record.steps.len() != 1
            || !matches!(
                record.steps[0].operation,
                Operation::RecoverAmmoniaPilot { .. }
            )
            || !record.final_state.elapsed_s.is_finite()
            || record.final_state.elapsed_s <= record.initial.elapsed_s
        {
            return Err(LabError::Invalid(
                "pilot requires exactly one actual recovery operation".into(),
            ));
        }
        let pilot = Self { record };
        pilot.evaluation()?;
        Ok(pilot)
    }
    pub fn record(&self) -> &ExperimentRecord {
        &self.record
    }
    pub fn feed_water_kg(&self) -> Result<f64, LabError> {
        let chemistry = crate::chemistry::Chemistry::builtin()?;
        let flask = self
            .record
            .initial
            .vessels
            .get(FLASK)
            .ok_or_else(|| LabError::MissingVessel(FLASK.into()))?;
        Ok(chemistry.water_mol(&flask.inventory)? * WATER_MOLAR_KG)
    }
    pub fn run_seconds(&self) -> f64 {
        self.record.final_state.elapsed_s - self.record.initial.elapsed_s
    }
    pub fn evaluation(&self) -> Result<&RecoveryEvaluation, LabError> {
        self.record
            .steps
            .iter()
            .flat_map(|s| &s.result.warnings)
            .find_map(|w| {
                if let Warning::AmmoniaRecovery(e) = w {
                    Some(e)
                } else {
                    None
                }
            })
            .ok_or_else(|| LabError::Invalid("pilot has no recovery model result".into()))
    }
    pub fn validate(&self) -> Result<(), LabError> {
        Self::from_lab(self.record.clone()).map(|_| ())
    }
}

/// Known-preparation reference experiment. Initialization performs no reaction
/// or measurement. All later doses withdraw from these finite stocks.
pub fn recovery_lab(seed: u64) -> Result<Lab, LabError> {
    let mut bench = Bench::default();
    let mut vessel = |id: &str, kind, inventory| {
        let mut spec = VesselSpec::beaker(0.002);
        spec.kind = kind;
        spec.maximum_temperature_k = 373.15;
        let mut v = Vessel::empty(spec);
        v.inventory = inventory;
        v.bath_k = Some(REFERENCE_K);
        bench.vessels.insert(id.into(), v);
    };
    vessel(
        FLASK,
        VesselKind::DistillationFlask,
        vec![
            amount("H2O", Phase::Liquid, 0.1 / WATER_MOLAR_KG),
            amount("NH4+", Phase::Aqueous, INITIAL_AMMONIUM_MOL),
            amount("Cl-", Phase::Aqueous, INITIAL_AMMONIUM_MOL),
        ],
    );
    vessel(
        ABSORBER,
        VesselKind::AbsorptionBottle,
        vec![
            amount("H2O", Phase::Liquid, 0.1 / WATER_MOLAR_KG),
            amount("H+", Phase::Aqueous, INITIAL_ACID_MOL),
            amount("Cl-", Phase::Aqueous, INITIAL_ACID_MOL),
        ],
    );
    vessel(
        LIME,
        VesselKind::ReagentBottle,
        vec![amount("Ca(OH)2", Phase::Solid, 0.1)],
    );
    vessel(
        BOILER,
        VesselKind::ReagentBottle,
        vec![amount("H2O", Phase::Liquid, 1.0 / WATER_MOLAR_KG)],
    );
    vessel(
        TITRANT,
        VesselKind::GraduatedCylinder,
        vec![
            amount("H2O", Phase::Liquid, 0.2 / WATER_MOLAR_KG),
            amount("Na+", Phase::Aqueous, 0.02),
            amount("OH-", Phase::Aqueous, 0.02),
        ],
    );
    for (id, kind, resolution) in [
        (
            crate::test_tower::CONCENTRATION_METER,
            InstrumentKind::AmmoniaConcentration,
            0.0001,
        ),
        (VOLUME_METER, InstrumentKind::Volume, 1e-8),
        (PH_METER, InstrumentKind::PhMeter, 0.01),
    ] {
        bench.instruments.insert(
            id.into(),
            Instrument {
                kind,
                resolution,
                random_half_width: if kind == InstrumentKind::AmmoniaConcentration {
                    0.0001
                } else {
                    0.0
                },
                systematic_bias: 0.0,
                calibration: Calibration::Calibrated,
                uncalibrated_bias: 0.0,
            },
        );
    }
    Lab::new_brine(bench, seed)
}

pub fn distill(lab: &mut Lab, conditions: &RecoveryConditions) -> Result<StepResult, LabError> {
    let mut conditions = *conditions;
    conditions.lime_stage.flow = chemifacta_core::ammonia_recovery::LimeFlow::Batch;
    conditions.stages = 1;
    conditions.stage_efficiency = 0.65;
    conditions.absorber.stages = 1;
    conditions.absorber.stage_efficiency = 0.90;
    let bottle = lab.vessel(lab.state(), ABSORBER)?;
    conditions.absorber.temperature_k = bottle.temperature_k;
    conditions.absorber.water_ratio_kg_per_kg_feed_water =
        lab.chemistry.water_mol(&bottle.inventory)? * WATER_MOLAR_KG / 0.1;
    lab.execute(Operation::DistillAmmonia {
        vessel: FLASK.into(),
        lime_stock: LIME.into(),
        steam_stock: BOILER.into(),
        absorber: ABSORBER.into(),
        conditions,
    })
}

/// Real reagent blank: same apparatus and acid, no NH4Cl in the initial flask.
pub fn recovery_lab_blank(seed: u64) -> Result<Lab, LabError> {
    let lab = recovery_lab(seed)?;
    let mut bench = lab.state().clone();
    let flask = bench
        .vessels
        .get_mut(FLASK)
        .ok_or_else(|| LabError::MissingVessel(FLASK.into()))?;
    flask.inventory = vec![amount("H2O", Phase::Liquid, 0.1 / WATER_MOLAR_KG)];
    Lab::new_brine(bench, seed)
}

/// Explicit initial preparation: the acid amount stays 0.015 mol, while added
/// solvent changes its dilution. No measurement/reaction is made at startup.
pub fn recovery_lab_with_trap(
    seed: u64,
    blank: bool,
    trap_temperature_k: f64,
    solution_ml: f64,
) -> Result<Lab, LabError> {
    if !(273.15..=373.15).contains(&trap_temperature_k)
        || !solution_ml.is_finite()
        || !(10.0..=1500.0).contains(&solution_ml)
    {
        return Err(LabError::Invalid(
            "trap temperature must be 273.15..373.15 K and solution 10..1500 mL".into(),
        ));
    }
    let reference = if blank {
        recovery_lab_blank(seed)
    } else {
        recovery_lab(seed)
    }?;
    let mut bench = reference.state().clone();
    let bottle = bench
        .vessels
        .get_mut(ABSORBER)
        .ok_or_else(|| LabError::MissingVessel(ABSORBER.into()))?;
    bottle.inventory = vec![
        amount("H2O", Phase::Liquid, solution_ml * 0.001 / WATER_MOLAR_KG),
        amount("H+", Phase::Aqueous, INITIAL_ACID_MOL),
        amount("Cl-", Phase::Aqueous, INITIAL_ACID_MOL),
    ];
    bottle.temperature_k = trap_temperature_k;
    bottle.bath_k = Some(trap_temperature_k);
    Lab::new_brine(bench, seed)
}

/// Execute a distinct finite pilot batch. Scale changes equipment/inventory,
/// never chemistry; the prototype campaign minimum is scale 100 (10 kg water).
pub fn run_pilot(
    conditions: &RecoveryConditions,
    scale: f64,
    seed: u64,
) -> Result<RecoveryPilotRecord, LabError> {
    if !scale.is_finite() || scale < 100.0 {
        return Err(LabError::Invalid(
            "pilot scale must be finite and at least 100".into(),
        ));
    }
    let reference = recovery_lab(seed)?;
    let mut bench = reference.state().clone();
    for vessel in bench.vessels.values_mut() {
        for a in &mut vessel.inventory {
            a.mol *= scale;
        }
        vessel.spec.capacity_m3 *= scale;
        vessel.spec.heat_capacity_j_per_k *= scale;
        vessel.spec.tare_kg *= scale;
    }
    let absorber = bench
        .vessels
        .get_mut(ABSORBER)
        .ok_or_else(|| LabError::MissingVessel(ABSORBER.into()))?;
    let milk_water = conditions
        .lime_stage
        .milk_water_kg(0.5 * INITIAL_AMMONIUM_MOL * scale * conditions.lime_stoichiometric_ratio);
    let absorber_water_kg =
        (0.1 * scale + milk_water) * conditions.absorber.water_ratio_kg_per_kg_feed_water;
    absorber.inventory = vec![amount(
        "H2O",
        Phase::Liquid,
        absorber_water_kg / WATER_MOLAR_KG,
    )];
    absorber.spec.capacity_m3 = absorber
        .spec
        .capacity_m3
        .max(absorber_water_kg / 1000.0 * 1.2);
    let mut lab = Lab::new_brine(bench, seed)?;
    lab.execute(Operation::RecoverAmmoniaPilot {
        vessel: FLASK.into(),
        lime_stock: LIME.into(),
        steam_stock: BOILER.into(),
        absorber: ABSORBER.into(),
        conditions: *conditions,
    })?;
    RecoveryPilotRecord::from_lab(lab.record())
}

/// Ordinary dosing, indicator, pH and burette readings; the player selects doses.
pub fn titrate(lab: &mut Lab, dose_m3: f64) -> Result<StepResult, LabError> {
    if !dose_m3.is_finite() || dose_m3 <= 0.0 {
        return Err(LabError::Invalid("positive titration dose required".into()));
    }
    let available = lab
        .chemistry
        .volume(&lab.vessel(lab.state(), TITRANT)?.inventory)?;
    if dose_m3 > available {
        return Err(LabError::Invalid("titrant stock exhausted".into()));
    }
    let saved = lab.record();
    let run = |lab: &mut Lab| {
        if !lab.steps.iter().any(|s| {
            s.result
                .measurements
                .iter()
                .any(|m| m.vessel == TITRANT && m.unit == Unit::CubicMetre)
        }) {
            lab.execute(Operation::Measure {
                vessel: TITRANT.into(),
                instrument: VOLUME_METER.into(),
                tare_kg: 0.0,
            })?;
        }
        lab.execute(Operation::Transfer {
            from: TITRANT.into(),
            to: ABSORBER.into(),
            fraction: dose_m3 / available,
            selection: Selection::Liquid,
        })?;
        lab.execute(Operation::Indicate {
            vessel: ABSORBER.into(),
            indicator: Indicator::MethylOrange,
        })?;
        lab.execute(Operation::Measure {
            vessel: ABSORBER.into(),
            instrument: PH_METER.into(),
            tare_kg: 0.0,
        })?;
        lab.execute(Operation::Measure {
            vessel: TITRANT.into(),
            instrument: VOLUME_METER.into(),
            tare_kg: 0.0,
        })
    };
    match run(lab) {
        Ok(r) => Ok(r),
        Err(e) => {
            *lab = Lab::replay(&saved)?;
            Err(e)
        }
    }
}

pub fn calculate_recovery(lab: &mut Lab, endpoint_volume_m3: f64) -> Result<StepResult, LabError> {
    lab.execute(Operation::CalculateAmmoniaRecovery {
        absorber: ABSORBER.into(),
        titrant: TITRANT.into(),
        initial_ammonium_mol: INITIAL_AMMONIUM_MOL,
        initial_acid_mol: INITIAL_ACID_MOL,
        titrant_mol_per_m3: TITRANT_MOL_PER_M3,
        endpoint_tolerance_mol: ENDPOINT_TOLERANCE_MOL,
        endpoint_volume_m3,
    })
}

fn amount(formula: &str, phase: Phase, mol: f64) -> ChemicalAmount {
    ChemicalAmount {
        formula: formula.into(),
        phase,
        mol,
    }
}

/// Backend projection of the known recovery-solution preparation. Parsing
/// chemical identities avoids depending on a serializer's canonical spelling.
pub fn recovery_feed_basis(source: &ExperimentRecord) -> Result<(f64, f64), LabError> {
    let initial = source
        .initial
        .vessels
        .get(FLASK)
        .ok_or_else(|| LabError::MissingVessel(FLASK.into()))?;
    let chemistry = crate::chemistry::Chemistry::builtin()?;
    let mixture = chemistry.mixture(&initial.inventory)?;
    let water_kg = chemistry.water_mol(&initial.inventory)? * WATER_MOLAR_KG;
    let ammonia = mixture
        .amount(&chemistry.species("NH4+", Phase::Aqueous)?)
        .0
        + mixture.amount(&chemistry.species("NH3", Phase::Aqueous)?).0;
    if !water_kg.is_finite() || water_kg <= 0.0 {
        return Err(LabError::Invalid("recovery feed needs water".into()));
    }
    Ok((water_kg, ammonia / water_kg))
}

impl Lab {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn distill_ammonia(
        &self,
        b: &mut Bench,
        vessel: &str,
        lime_stock: &str,
        steam_stock: &str,
        absorber: &str,
        conditions: &RecoveryConditions,
        analytical_acid_trap: bool,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        if !self.brine_mode {
            return Err(LabError::Invalid(
                "recovery requires the opt-in brine laboratory".into(),
            ));
        }
        if [vessel, lime_stock, steam_stock, absorber]
            .into_iter()
            .collect::<BTreeSet<_>>()
            .len()
            != 4
        {
            return Err(LabError::Invalid(
                "recovery apparatus vessels must differ".into(),
            ));
        }
        conditions.validate().map_err(core_error)?;
        if conditions.stage_efficiency != 0.65
            || conditions.absorber.stage_efficiency != 0.90
            || (analytical_acid_trap && conditions.contactor.is_none() && conditions.stages != 1)
        {
            return Err(LabError::Invalid(
                "R1 hardware uses fixed estimated stage efficiencies 0.65/0.90 and one LAB stage"
                    .into(),
            ));
        }
        let before_h = self.chemistry.bench_enthalpy(b)?;
        let mut source = self.vessel(b, vessel)?.clone();
        let mut lime = self.vessel(b, lime_stock)?.clone();
        let mut boiler = self.vessel(b, steam_stock)?.clone();
        let mut bottle = self.vessel(b, absorber)?.clone();
        if [
            source.temperature_k,
            lime.temperature_k,
            boiler.temperature_k,
        ]
        .into_iter()
        .any(|t| t != REFERENCE_K)
        {
            return Err(LabError::Invalid(
                "recovery inlet/outlet boundary is 298.15 K; heater/condensers are internal".into(),
            ));
        }
        let mut feed = self.chemistry.mixture(&source.inventory)?;
        let lime_species = self.chemistry.species("Ca(OH)2", Phase::Solid)?;
        let water = self.chemistry.species("H2O", Phase::Liquid)?;
        // R3c.1: over the stoichiometric lime (NH4+/2 for the NH4Cl
        // standard: the same bits as before).
        let demand = chemifacta_core::ammonia_recovery::lime_stoichiometric_mol(
            &feed,
            &self.chemistry.elements,
        )
        .map_err(core_error)?
            * conditions.lime_stoichiometric_ratio;
        let mut lime_mix = self.chemistry.mixture(&lime.inventory)?;
        let available_lime = lime_mix.amount(&lime_species).0;
        if !demand.is_finite() || demand > available_lime {
            return Err(LabError::Invalid("finite lime stock insufficient".into()));
        }
        lime_mix
            .set_amount(
                lime_species.clone(),
                AmountOfSubstance(available_lime - demand),
            )
            .map_err(core_error)?;
        feed.set_amount(
            lime_species.clone(),
            AmountOfSubstance(feed.amount(&lime_species).0 + demand),
        )
        .map_err(core_error)?;
        let model = AmmoniaRecoveryModel::builtin().map_err(core_error)?;
        // The milk water is a finite withdrawal from the boiler's water
        // stock, in addition to (not in place of) the stripping steam.
        let milk_water = conditions.lime_stage.milk_water_kg(demand);
        feed.set_amount(
            water.clone(),
            AmountOfSubstance(feed.amount(&water).0 + milk_water / WATER_MOLAR_KG),
        )
        .map_err(core_error)?;
        let result = if analytical_acid_trap {
            model.strip(&feed, conditions)
        } else {
            model.recover(&feed, conditions)
        }
        .map_err(core_error)?;
        let mut boiler_mix = self.chemistry.mixture(&boiler.inventory)?;
        let steam_mol = result.steam_feed.amount(&water).0 + milk_water / WATER_MOLAR_KG;
        let available_water = boiler_mix.amount(&water).0;
        if steam_mol > available_water {
            return Err(LabError::Invalid(
                "finite boiler water stock insufficient".into(),
            ));
        }
        boiler_mix
            .set_amount(
                water.clone(),
                AmountOfSubstance(available_water - steam_mol),
            )
            .map_err(core_error)?;
        let source_water = feed.amount(&water).0 * WATER_MOLAR_KG;
        if !analytical_acid_trap
            && self.chemistry.water_mol(&bottle.inventory)? * WATER_MOLAR_KG + 1e-12
                < source_water * conditions.absorber.water_ratio_kg_per_kg_feed_water
        {
            return Err(LabError::Invalid(
                "finite absorber solvent below selected operating capacity".into(),
            ));
        }
        if analytical_acid_trap {
            let hydrogen = self.chemistry.species("H+", Phase::Aqueous)?;
            if self
                .chemistry
                .mixture(&bottle.inventory)?
                .amount(&hydrogen)
                .0
                < result.recovered_nh3_mol
            {
                return Err(LabError::Invalid(
                    "quantitative acid trap requires finite excess acid".into(),
                ));
            }
            r.warnings
                .push(Warning::QuantitativeAcidTrapStrippingRecovery);
        }
        bottle
            .inventory
            .push(amount("NH3", Phase::Aqueous, result.recovered_nh3_mol));
        bottle.inventory = self.chemistry.normalize(&bottle.inventory)?;
        bottle.equilibrium_ph = None;
        source.inventory = from_mixture(&result.residual);
        source.equilibrium_ph = None;
        lime.inventory = from_mixture(&lime_mix);
        boiler.inventory = from_mixture(&boiler_mix);
        let vent = from_mixture(&result.vent);
        b.escaped_enthalpy_j += self.chemistry.enthalpy(&vent, result.vent_temperature_k)?;
        b.escaped.extend(vent);
        b.escaped = self.chemistry.normalize(&b.escaped)?;
        for (id, v) in [
            (vessel, source),
            (lime_stock, lime),
            (steam_stock, boiler),
            (absorber, bottle),
        ] {
            b.vessels.insert(id.into(), v);
        }
        b.elapsed_s += conditions.residence_seconds().map_err(core_error)?;
        // M3c's existing relative caloric proxy closes under explicit isothermal
        // service. Physical core duty is retained separately, never substituted.
        r.heat.bath_j += self.chemistry.bench_enthalpy(b)? - before_h;
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        r.warnings
            .push(Warning::AmmoniaRecovery(RecoveryEvaluation {
                lime_model_quality: result.lime_model_quality,
                analytical_acid_trap,
                stripping_fraction: result.stripping_recovery_fraction,
                stripped_nh3_mol: result.stripped_nh3_mol,
                conditions: *conditions,
                recovery_fraction: result.recovery_fraction,
                recovered_nh3_mol: result.recovered_nh3_mol,
                residual_ammonia_mol: result.residual_ammonia_mol,
                vent_nh3_mol: result.vent_nh3_mol,
                steam_kg: result.steam_kg,
                heat_required_j: result.heat_required_j,
                energy_residual_j: result.energy_residual_j,
                warnings: result.warnings,
                preheater_nh3_mol: result.preheater_nh3_mol,
                preheater_co2_mol: result.preheater_co2_mol,
                lime_stage_carbonate_mol: result.lime_stage_carbonate_mol,
            }));
        if result.stripped_nh3_mol > 0.0 {
            r.observations.push(Observation {
                vessel: vessel.into(),
                kind: ObservationKind::PungentGasEvolving,
            });
        }
        r.observations.push(Observation {
            vessel: vessel.into(),
            kind: ObservationKind::GasEvolutionStopped,
        });
        self.equilibrium(b, absorber, r)?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn calculate_ammonia_recovery(
        &self,
        b: &Bench,
        absorber: &str,
        titrant: &str,
        initial_ammonium_mol: f64,
        initial_acid_mol: f64,
        titrant_mol_per_m3: f64,
        endpoint_tolerance_mol: f64,
        endpoint_volume_m3: f64,
    ) -> Result<Measurement, LabError> {
        for (value, name) in [
            (initial_ammonium_mol, "initial ammonium"),
            (initial_acid_mol, "initial acid"),
            (titrant_mol_per_m3, "standard titrant concentration"),
        ] {
            if nonnegative(value, name)? == 0.0 {
                return Err(LabError::Invalid(format!("{name} must be positive")));
            }
        }
        nonnegative(endpoint_tolerance_mol, "endpoint allowance")?;
        nonnegative(endpoint_volume_m3, "entered endpoint volume")?;
        let readings: Vec<_> = self
            .steps
            .iter()
            .flat_map(|s| &s.result.measurements)
            .filter(|m| m.vessel == titrant && m.unit == Unit::CubicMetre)
            .collect();
        let (first, last) = readings
            .first()
            .zip(readings.last())
            .filter(|_| readings.len() >= 2)
            .ok_or_else(|| LabError::Invalid("two actual burette readings required".into()))?;
        let (ph_step, ph) = self
            .steps
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, s)| {
                s.result
                    .measurements
                    .iter()
                    .find(|m| m.vessel == absorber && m.unit == Unit::Ph)
                    .map(|m| (index, m))
            })
            .ok_or_else(|| LabError::Invalid("measured endpoint pH required".into()))?;
        if self.steps[ph_step + 1..].iter().any(|s| {
            !matches!(
                s.operation,
                Operation::Measure { .. }
                    | Operation::Indicate { .. }
                    | Operation::Observe { .. }
                    | Operation::CalculateAmmoniaRecovery { .. }
            )
        }) {
            return Err(LabError::Invalid(
                "physical operation after endpoint reading; measure pH again".into(),
            ));
        }
        if !(3.8..=5.5).contains(&ph.value) {
            return Err(LabError::Invalid(
                "observed titration is outside the acidic endpoint interval".into(),
            ));
        }
        if self.vessel(b, absorber)?.equilibrium_ph.is_none() {
            return Err(LabError::Invalid("endpoint measurement is stale".into()));
        }
        let volume_bound = first.maximum_error + last.maximum_error;
        if ((first.value - last.value) - endpoint_volume_m3).abs() > volume_bound + 1e-12 {
            return Err(LabError::Invalid(
                "entered endpoint disagrees with actual burette readings".into(),
            ));
        }
        let scale = titrant_mol_per_m3 / initial_ammonium_mol;
        let value =
            (initial_acid_mol - endpoint_volume_m3 * titrant_mol_per_m3) / initial_ammonium_mol;
        let standard_uncertainty =
            first.standard_uncertainty.hypot(last.standard_uncertainty) * scale;
        let maximum_error = volume_bound * scale + endpoint_tolerance_mol / initial_ammonium_mol;
        if ![scale, standard_uncertainty, maximum_error]
            .into_iter()
            .all(f64::is_finite)
            || maximum_error < standard_uncertainty
        {
            return Err(LabError::Invalid("analytical uncertainty overflow".into()));
        }
        if !value.is_finite() || value < -maximum_error || value > 1.0 + maximum_error {
            return Err(LabError::Invalid(
                "analytical recovery outside physical interval within method uncertainty".into(),
            ));
        }
        Ok(Measurement {
            vessel: absorber.into(),
            instrument: ANALYSIS.into(),
            time_s: b.elapsed_s,
            value,
            unit: Unit::Fraction,
            resolution: first.resolution.max(last.resolution) * scale,
            standard_uncertainty,
            maximum_error,
            calibration: if [*first, *last, ph]
                .into_iter()
                .all(|m| m.calibration == Calibration::Calibrated)
            {
                Calibration::Calibrated
            } else {
                Calibration::Uncalibrated
            },
        })
    }
}
