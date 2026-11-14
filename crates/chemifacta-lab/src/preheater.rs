//! R3 (docs/design/r3-preheater.md, docs/core/R3a.md): free and fixed
//! ammonia of the mother liquor, measured on the bench; the still's
//! pre-heater on the pilot.
//!
//! * The sample 「母液（炭酸化塔から）」 is the works' carbonating-tower
//!   filtrate, computed with the same process units as the works (tower
//!   equilibrium and the PROC2 filter cake), 10 mL of it (the lab's volume
//!   rule: the solvent water's volume).
//! * 「石灰を入れずに蒸留する」/「石灰を加えて蒸留を続ける」 are one stage each
//!   of the shared core model (`strip_without_lime`, `strip`), repeatable.
//!   The NH3 goes to an acid bottle; the CO2 through the barium hydroxide
//!   bottle when it is connected (「気体を水酸化バリウム水溶液に通す」).
//! * The amount of ammonia in each acid bottle comes from the player's
//!   burette and pH readings only (R1's back titration), never inventory.
//! * R3c (docs/core/R3c.md): the pilot also measures its total recovery,
//!   from readings only, with R2's pilot formula: the feed liquor's and the
//!   absorber liquid's total ammonia (R2's [暫定] concentration meter) and
//!   the known water of both. Only pilots whose apparatus has the meter
//!   (every pilot run since R3c) carry these readings: earlier records
//!   replay unchanged.
use std::sync::OnceLock;

use chemifacta_core::{
    ammonia_recovery::{
        AmmoniaRecoveryModel, RecoveryConditions, ammonia_and_carbonate, lime_stoichiometric_mol,
    },
    mixture::Mixture,
    units::AmountOfSubstance,
};
use chemifacta_process::{ProcessModel, chemical_unit::ChemicalUnit, soda::FuelData};
use serde::{Deserialize, Serialize};

use crate::{
    ammonia_recovery::{
        BOILER, FLASK, LIME, PH_METER, PILOT_RECOVERED_CONCENTRATION, PILOT_TOTAL_RECOVERY,
        RecoveryEvaluation, TITRANT, TOWER_INLET_CONCENTRATION, VOLUME_METER,
    },
    chemistry::{REFERENCE_K, WATER_MOLAR_KG, core_error, from_mixture, nonnegative},
    test_tower::{CONCENTRATION_METER, derived_measurement},
    *,
};

/// Acid bottle for the ammonia driven off without lime (free ammonia).
pub const ABSORBER_FREE: &str = crate::ammonia_recovery::ABSORBER;
/// Acid bottle for the ammonia driven off after the lime (fixed ammonia).
pub const ABSORBER_FIXED: &str = "recovery-absorber-fixed";
/// 「水酸化バリウム水溶液」.
pub const BARIUM: &str = "recovery-barium";
pub const FILTER: &str = "recovery-filter";
pub const FILTRATE: &str = "recovery-filtrate";
pub const BALANCE: &str = "recovery-balance";
pub const AMMONIA_ANALYSIS: &str = "recovery-ammonia-back-titration";
/// The sample: 10 mL of mother liquor (lab volume rule).
pub const SAMPLE_VOLUME_M3: f64 = 1e-5;
pub const FREE_ACID_MOL: f64 = 0.02;
pub const FIXED_ACID_MOL: f64 = 0.1;
/// 1 mol/L sodium hydroxide, 200 mL.
pub const TITRANT_MOL_PER_M3: f64 = 1000.0;
pub const INITIAL_TITRANT_M3: f64 = 0.0002;
/// 0.2 mol/L barium hydroxide, 100 mL.
pub const BARIUM_HYDROXIDE_MOL: f64 = 0.02;
/// Conservative scenario method allowance (R1's), not certified accuracy.
pub const ENDPOINT_TOLERANCE_MOL: f64 = 0.00005;
/// A barium carbonate precipitate the eye sees (CH1a's threshold).
pub const VISIBLE_PRECIPITATE_MOL: f64 = 1e-6;
/// Pilot readings [暫定 scenario instruments].
pub const PILOT_PREHEATER_CO2: &str = "pilot-preheater-co2";
pub const PILOT_LIME_STAGE_CARBONATE: &str = "pilot-lime-stage-carbonate";
pub const PILOT_LIMESTONE: &str = "pilot-limestone-per-t";

const NH3_KG_PER_MOL: f64 = 0.017_031;
const CO2_KG_PER_MOL: f64 = 0.044_009;
const CACO3_KG_PER_MOL: f64 = 0.100_086;
const SODA_KG_PER_MOL: f64 = 0.105_988;

fn amount(formula: &str, phase: Phase, mol: f64) -> ChemicalAmount {
    ChemicalAmount {
        formula: formula.into(),
        phase,
        mol,
    }
}

/// The works' mother liquor per kg of its water: the carbonating tower
/// (6 mol NaCl, 5 mol NH3, 5 mol CO2 per kg brine water at 298.15 K, the
/// works' fixed makeup targets) and the PROC2 bicarbonate filter cake.
pub fn mother_liquor_per_kg_water() -> Result<Vec<ChemicalAmount>, LabError> {
    static CACHE: OnceLock<Result<Vec<ChemicalAmount>, String>> = OnceLock::new();
    CACHE
        .get_or_init(|| compute_mother_liquor().map_err(|e| e.to_string()))
        .clone()
        .map_err(LabError::Chemistry)
}

fn compute_mother_liquor() -> Result<Vec<ChemicalAmount>, LabError> {
    use chemifacta_core::species::Phase as P;
    let model = ProcessModel::soda().map_err(core_error)?;
    let mut feed = model.empty_stream();
    for (f, p, n) in [
        ("Na+", P::Aqueous, 6.0),
        ("Cl-", P::Aqueous, 6.0),
        (
            "H2O",
            P::Liquid,
            1.0 / model.molar_mass("H2O").map_err(core_error)?,
        ),
        ("NH3", P::Aqueous, 5.0),
        ("CO2", P::Aqueous, 5.0),
    ] {
        let s = model.species(f, p).map_err(core_error)?;
        feed.rates
            .set_amount(s, AmountOfSubstance(n))
            .map_err(core_error)?;
    }
    let tower = ChemicalUnit::AqueousEquilibrium {
        temperature: chemifacta_core::units::Temperature(REFERENCE_K),
        enabled_solids: vec!["nahcolite".into(), "halite".into()],
    }
    .evaluate(&model, &[feed])
    .map_err(core_error)?;
    let fuel = FuelData::builtin().map_err(core_error)?;
    let filtered = ChemicalUnit::FilterCake {
        mixed_solids: false,
        solid: model.species("NaHCO3", P::Solid).map_err(core_error)?,
        water_kg_per_kg_solid: fuel.proc2.bicarbonate_cake_water_kg_per_kg,
    }
    .evaluate(&model, &tower.outputs)
    .map_err(core_error)?;
    let liquor = &filtered.outputs[1].rates;
    let water = liquor
        .amount(&model.species("H2O", P::Liquid).map_err(core_error)?)
        .0
        * WATER_MOLAR_KG;
    if !(water.is_finite() && water > 0.0) {
        return Err(LabError::Chemistry("mother liquor without water".into()));
    }
    let mut per_kg = Mixture::new();
    for (s, n) in liquor.amounts() {
        per_kg
            .set_amount(s.clone(), AmountOfSubstance(n.0 / water))
            .map_err(core_error)?;
    }
    Ok(from_mixture(&per_kg))
}

/// The bench: 10 mL of mother liquor, two acid bottles (free, fixed), the
/// barium hydroxide bottle, slaked lime, boiler water, 1 mol/L NaOH, a filter
/// and a balance. Initialization performs no reaction or measurement.
pub fn mother_liquor_lab(seed: u64) -> Result<Lab, LabError> {
    mother_liquor_bench(seed, 1.0).and_then(|b| Lab::new_brine(b, seed))
}

/// Control bench: the same apparatus with 10 mL of the ammonium chloride
/// standard (R1's 0.1 mol/kg), which holds no free ammonia or carbonate.
pub fn standard_sample_lab(seed: u64) -> Result<Lab, LabError> {
    let mut bench = mother_liquor_bench(seed, 1.0)?;
    let water_kg = SAMPLE_VOLUME_M3 * 1000.0;
    let flask = bench
        .vessels
        .get_mut(FLASK)
        .ok_or_else(|| LabError::MissingVessel(FLASK.into()))?;
    let ammonium = crate::ammonia_recovery::INITIAL_AMMONIUM_MOL / 0.1 * water_kg;
    flask.inventory = vec![
        amount("H2O", Phase::Liquid, water_kg / WATER_MOLAR_KG),
        amount("NH4+", Phase::Aqueous, ammonium),
        amount("Cl-", Phase::Aqueous, ammonium),
    ];
    Lab::new_brine(bench, seed)
}

fn mother_liquor_bench(_seed: u64, scale: f64) -> Result<Bench, LabError> {
    let mut bench = Bench::default();
    let mut vessel = |id: &str, kind, capacity_m3: f64, inventory: Vec<ChemicalAmount>| {
        let mut spec = VesselSpec::beaker(capacity_m3);
        spec.kind = kind;
        spec.maximum_temperature_k = 373.15;
        let mut v = Vessel::empty(spec);
        v.inventory = inventory;
        v.bath_k = Some(REFERENCE_K);
        bench.vessels.insert(id.into(), v);
    };
    // Sample water: the lab's volume is the solvent water's (M3c rule).
    let sample_water_kg = SAMPLE_VOLUME_M3 * 1000.0 * scale;
    vessel(
        FLASK,
        VesselKind::DistillationFlask,
        0.002 * scale.max(1.0),
        mother_liquor_per_kg_water()?
            .into_iter()
            .map(|a| ChemicalAmount {
                mol: a.mol * sample_water_kg,
                ..a
            })
            .collect(),
    );
    for (id, acid) in [
        (ABSORBER_FREE, FREE_ACID_MOL),
        (ABSORBER_FIXED, FIXED_ACID_MOL),
    ] {
        vessel(
            id,
            VesselKind::AbsorptionBottle,
            0.002,
            vec![
                amount("H2O", Phase::Liquid, 0.1 / WATER_MOLAR_KG),
                amount("H+", Phase::Aqueous, acid),
                amount("Cl-", Phase::Aqueous, acid),
            ],
        );
    }
    vessel(
        BARIUM,
        VesselKind::AbsorptionBottle,
        0.002,
        vec![
            amount("H2O", Phase::Liquid, 0.1 / WATER_MOLAR_KG),
            amount("Ba^2+", Phase::Aqueous, BARIUM_HYDROXIDE_MOL),
            amount("OH-", Phase::Aqueous, 2.0 * BARIUM_HYDROXIDE_MOL),
        ],
    );
    vessel(
        LIME,
        VesselKind::ReagentBottle,
        0.002 * scale.max(1.0),
        vec![amount("Ca(OH)2", Phase::Solid, 0.1 * scale)],
    );
    vessel(
        BOILER,
        VesselKind::ReagentBottle,
        0.002 * scale.max(1.0),
        vec![amount("H2O", Phase::Liquid, scale / WATER_MOLAR_KG)],
    );
    vessel(
        TITRANT,
        VesselKind::GraduatedCylinder,
        0.002,
        vec![
            amount(
                "H2O",
                Phase::Liquid,
                INITIAL_TITRANT_M3 * 1000.0 / WATER_MOLAR_KG,
            ),
            amount(
                "Na+",
                Phase::Aqueous,
                INITIAL_TITRANT_M3 * TITRANT_MOL_PER_M3,
            ),
            amount(
                "OH-",
                Phase::Aqueous,
                INITIAL_TITRANT_M3 * TITRANT_MOL_PER_M3,
            ),
        ],
    );
    vessel(FILTRATE, VesselKind::Beaker, 0.002, Vec::new());
    vessel(FILTER, VesselKind::FilterPaper, 0.002, Vec::new());
    let instrument = |kind, resolution, random_half_width| Instrument {
        kind,
        resolution,
        random_half_width,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    };
    for (id, i) in [
        (VOLUME_METER, instrument(InstrumentKind::Volume, 1e-8, 0.0)),
        (PH_METER, instrument(InstrumentKind::PhMeter, 0.01, 0.0)),
        (BALANCE, instrument(InstrumentKind::Balance, 1e-7, 0.0)),
        // Pilot readings [暫定]: scenario resolutions and random errors.
        (
            PILOT_PREHEATER_CO2,
            instrument(InstrumentKind::Volume, 0.001, 0.005),
        ),
        (
            PILOT_LIME_STAGE_CARBONATE,
            instrument(InstrumentKind::Volume, 0.01, 0.02),
        ),
        (
            PILOT_LIMESTONE,
            instrument(InstrumentKind::Balance, 0.1, 1.0),
        ),
    ] {
        bench.instruments.insert(id.into(), i);
    }
    Ok(bench)
}

/// The laboratory's fixed apparatus: one stage, R1's estimated efficiencies.
fn lab_conditions(conditions: &RecoveryConditions, preheater: bool) -> RecoveryConditions {
    let mut c = RecoveryConditions {
        contactor: None,
        stages: 1,
        stage_efficiency: 0.65,
        preheater_stages: u32::from(preheater),
        absorber: crate::ammonia_recovery::AbsorberConditions {
            stages: 1,
            stage_efficiency: 0.90,
            ..conditions.absorber
        },
        ..*conditions
    };
    c.lime_stage.flow = chemifacta_core::ammonia_recovery::LimeFlow::Batch;
    c
}

/// 「石灰を入れずに蒸留する」 (`gas_wash`: the gas also passes the barium
/// hydroxide bottle).
pub fn distill_without_lime(
    lab: &mut Lab,
    absorber: &str,
    gas_wash: bool,
    conditions: &RecoveryConditions,
) -> Result<StepResult, LabError> {
    lab.execute(Operation::DistillWithoutLime {
        vessel: FLASK.into(),
        steam_stock: BOILER.into(),
        absorber: absorber.into(),
        gas_wash: gas_wash.then(|| BARIUM.into()),
        conditions: lab_conditions(conditions, true),
    })
}

/// 「石灰を加えて蒸留を続ける」.
pub fn distill_with_lime(
    lab: &mut Lab,
    absorber: &str,
    gas_wash: bool,
    lime_kg: f64,
    conditions: &RecoveryConditions,
) -> Result<StepResult, LabError> {
    lab.execute(Operation::DistillWithLime {
        vessel: FLASK.into(),
        lime_stock: LIME.into(),
        steam_stock: BOILER.into(),
        absorber: absorber.into(),
        gas_wash: gas_wash.then(|| BARIUM.into()),
        lime_kg,
        conditions: lab_conditions(conditions, false),
    })
}

/// R1's titration on one acid bottle: dose, methyl orange, pH and burette.
pub fn titrate_bottle(lab: &mut Lab, absorber: &str, dose_m3: f64) -> Result<StepResult, LabError> {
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
        // A burette reading before this bottle's first dose.
        let started = lab.steps.iter().any(|s| {
            matches!(&s.operation, Operation::Transfer { from, to, .. }
                if from == TITRANT && to == absorber)
        });
        if !started {
            lab.execute(Operation::Measure {
                vessel: TITRANT.into(),
                instrument: VOLUME_METER.into(),
                tare_kg: 0.0,
            })?;
        }
        lab.execute(Operation::Transfer {
            from: TITRANT.into(),
            to: absorber.into(),
            fraction: dose_m3 / available,
            selection: Selection::Liquid,
        })?;
        lab.execute(Operation::Indicate {
            vessel: absorber.into(),
            indicator: Indicator::MethylOrange,
        })?;
        lab.execute(Operation::Measure {
            vessel: absorber.into(),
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

/// Ammonia of one bottle per volume of the 10 mL sample, g/L.
pub fn calculate_ammonia(
    lab: &mut Lab,
    absorber: &str,
    endpoint_volume_m3: f64,
) -> Result<StepResult, LabError> {
    let acid = if absorber == ABSORBER_FIXED {
        FIXED_ACID_MOL
    } else {
        FREE_ACID_MOL
    };
    lab.execute(Operation::CalculateAmmoniaAmount {
        absorber: absorber.into(),
        titrant: TITRANT.into(),
        initial_acid_mol: acid,
        titrant_mol_per_m3: TITRANT_MOL_PER_M3,
        endpoint_tolerance_mol: ENDPOINT_TOLERANCE_MOL,
        endpoint_volume_m3,
        sample_volume_m3: SAMPLE_VOLUME_M3,
    })
}

/// Backend artifact of one pilot batch; importers must call validate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreheaterPilotRecord {
    record: ExperimentRecord,
}
impl PreheaterPilotRecord {
    pub fn from_lab(record: ExperimentRecord) -> Result<Self, LabError> {
        Lab::replay(&record)?;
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
                Operation::RunPreheaterPilot { .. }
            )
            || record.final_state.elapsed_s <= record.initial.elapsed_s
        {
            return Err(LabError::Invalid(
                "pilot requires exactly one actual pre-heater pilot operation".into(),
            ));
        }
        Ok(Self { record })
    }
    pub fn record(&self) -> &ExperimentRecord {
        &self.record
    }
    pub fn conditions(&self) -> Option<&RecoveryConditions> {
        match &self.record.steps.first()?.operation {
            Operation::RunPreheaterPilot { conditions, .. } => Some(conditions),
            _ => None,
        }
    }
    pub fn readings(&self) -> &[Measurement] {
        &self.record.steps[0].result.measurements
    }
    pub fn validate(&self) -> Result<(), LabError> {
        Self::from_lab(self.record.clone()).map(|_| ())
    }
}

/// One pilot batch of the mother liquor (`scale` x 0.1 kg water, at least
/// 100: 10 kg) through the still with its pre-heater.
pub fn run_preheater_pilot(
    conditions: &RecoveryConditions,
    scale: f64,
    seed: u64,
) -> Result<PreheaterPilotRecord, LabError> {
    if !scale.is_finite() || scale < 100.0 {
        return Err(LabError::Invalid(
            "pilot scale must be finite and at least 100".into(),
        ));
    }
    // 0.1 kg x scale of mother liquor water (the sample is 10 mL = 0.01 kg).
    let mut bench = mother_liquor_bench(seed, 10.0 * scale)?;
    let feed_water_kg = 0.1 * scale;
    let chemistry = crate::chemistry::Chemistry::builtin()?;
    let mixture = chemistry.mixture(&bench.vessels[FLASK].inventory)?;
    let model = AmmoniaRecoveryModel::builtin().map_err(core_error)?;
    let after_preheat = if conditions.preheater_stages > 0 {
        model
            .preheat(&mixture, conditions)
            .map_err(core_error)?
            .liquor
    } else {
        mixture
    };
    let lime = lime_stoichiometric_mol(&after_preheat, &chemistry.elements).map_err(core_error)?
        * conditions.lime_stoichiometric_ratio;
    let absorber_water_kg = (feed_water_kg + conditions.lime_stage.milk_water_kg(lime))
        * conditions.absorber.water_ratio_kg_per_kg_feed_water;
    let absorber = bench
        .vessels
        .get_mut(ABSORBER_FREE)
        .ok_or_else(|| LabError::MissingVessel(ABSORBER_FREE.into()))?;
    absorber.inventory = vec![amount(
        "H2O",
        Phase::Liquid,
        absorber_water_kg / WATER_MOLAR_KG,
    )];
    absorber.spec.capacity_m3 = absorber
        .spec
        .capacity_m3
        .max(absorber_water_kg / 1000.0 * 1.2);
    // R3c: the ammonia meter of R2's pilot (feed liquor and absorber liquid).
    bench.instruments.insert(
        CONCENTRATION_METER.into(),
        Instrument {
            kind: InstrumentKind::AmmoniaConcentration,
            resolution: 0.0001,
            random_half_width: 0.0001,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.0,
        },
    );
    let mut lab = Lab::new_brine(bench, seed)?;
    lab.execute(Operation::RunPreheaterPilot {
        vessel: FLASK.into(),
        lime_stock: LIME.into(),
        steam_stock: BOILER.into(),
        absorber: ABSORBER_FREE.into(),
        conditions: *conditions,
    })?;
    PreheaterPilotRecord::from_lab(lab.record())
}

impl Lab {
    /// Shared body of the two bench distillations.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn distill_sample(
        &self,
        b: &mut Bench,
        vessel: &str,
        lime: Option<(&str, f64)>,
        steam_stock: &str,
        absorber: &str,
        gas_wash: Option<&str>,
        conditions: &RecoveryConditions,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        if !self.brine_mode {
            return Err(LabError::Invalid(
                "distillation requires the opt-in brine laboratory".into(),
            ));
        }
        let mut ids = vec![vessel, steam_stock, absorber];
        ids.extend(lime.map(|l| l.0));
        ids.extend(gas_wash);
        let distinct: std::collections::BTreeSet<_> = ids.iter().collect();
        if distinct.len() != ids.len() {
            return Err(LabError::Invalid(
                "distillation apparatus vessels must differ".into(),
            ));
        }
        conditions.validate().map_err(core_error)?;
        if conditions.contactor.is_some()
            || conditions.stages != 1
            || conditions.stage_efficiency != 0.65
            || conditions.preheater_stages != u32::from(lime.is_none())
        {
            return Err(LabError::Invalid(
                "the bench still is one R1 stage (efficiency 0.65)".into(),
            ));
        }
        let before_h = self.chemistry.bench_enthalpy(b)?;
        let mut source = self.vessel(b, vessel)?.clone();
        let mut boiler = self.vessel(b, steam_stock)?.clone();
        let mut bottle = self.vessel(b, absorber)?.clone();
        if [source.temperature_k, boiler.temperature_k]
            .into_iter()
            .any(|t| t != REFERENCE_K)
        {
            return Err(LabError::Invalid(
                "distillation inlet/outlet boundary is 298.15 K".into(),
            ));
        }
        let mut feed = self.chemistry.mixture(&source.inventory)?;
        let lime_species = self.chemistry.species("Ca(OH)2", Phase::Solid)?;
        let water = self.chemistry.species("H2O", Phase::Liquid)?;
        let mut milk_water = 0.0;
        if let Some((stock, kg)) = lime {
            nonnegative(kg, "lime dose")?;
            let mol = kg / 0.074_093;
            let mut stock_vessel = self.vessel(b, stock)?.clone();
            let mut mix = self.chemistry.mixture(&stock_vessel.inventory)?;
            let available = mix.amount(&lime_species).0;
            if mol > available {
                return Err(LabError::InsufficientStock(Stock::Lime));
            }
            mix.set_amount(lime_species.clone(), AmountOfSubstance(available - mol))
                .map_err(core_error)?;
            feed.set_amount(
                lime_species.clone(),
                AmountOfSubstance(feed.amount(&lime_species).0 + mol),
            )
            .map_err(core_error)?;
            milk_water = conditions.lime_stage.milk_water_kg(mol);
            feed.set_amount(
                water.clone(),
                AmountOfSubstance(feed.amount(&water).0 + milk_water / WATER_MOLAR_KG),
            )
            .map_err(core_error)?;
            stock_vessel.inventory = from_mixture(&mix);
            b.vessels.insert(stock.into(), stock_vessel);
        }
        let model = AmmoniaRecoveryModel::builtin().map_err(core_error)?;
        let result = if lime.is_some() {
            model.strip(&feed, conditions)
        } else {
            model.strip_without_lime(&feed, conditions)
        }
        .map_err(core_error)?;
        let mut boiler_mix = self.chemistry.mixture(&boiler.inventory)?;
        let steam_mol = result.steam_feed.amount(&water).0 + milk_water / WATER_MOLAR_KG;
        let available_water = boiler_mix.amount(&water).0;
        if steam_mol > available_water {
            return Err(LabError::InsufficientStock(Stock::BoilerWater));
        }
        boiler_mix
            .set_amount(
                water.clone(),
                AmountOfSubstance(available_water - steam_mol),
            )
            .map_err(core_error)?;
        // Quantitative acid trap: the NH3 meets finite excess acid.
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
        bottle
            .inventory
            .push(amount("NH3", Phase::Aqueous, result.recovered_nh3_mol));
        bottle.inventory = self.chemistry.normalize(&bottle.inventory)?;
        bottle.equilibrium_ph = None;
        // CO2 passes the acid; the barium hydroxide holds it as BaCO3.
        let co2 = result.preheater_co2_mol;
        let mut escaped_co2 = co2;
        if let Some(wash) = gas_wash {
            let mut wash_vessel = self.vessel(b, wash)?.clone();
            let mut mix = self.chemistry.mixture(&wash_vessel.inventory)?;
            let barium = self.chemistry.species("Ba^2+", Phase::Aqueous)?;
            let hydroxide = self.chemistry.species("OH-", Phase::Aqueous)?;
            // CO2 + Ba^2+ + 2 OH- -> BaCO3(s) + H2O, while both remain
            // (complete, Ksp 10^-8.6: a simplification). Excess CO2 escapes.
            let caught = co2
                .min(mix.amount(&barium).0)
                .min(0.5 * mix.amount(&hydroxide).0);
            if caught > 0.0 {
                let carbonate = self.chemistry.species("BaCO3", Phase::Solid)?;
                for (s, d) in [
                    (&barium, -caught),
                    (&hydroxide, -2.0 * caught),
                    (&carbonate, caught),
                    (&water, caught),
                ] {
                    let n = (mix.amount(s).0 + d).max(0.0);
                    mix.set_amount(s.clone(), AmountOfSubstance(n))
                        .map_err(core_error)?;
                }
                wash_vessel.inventory = from_mixture(&mix);
                wash_vessel.equilibrium_ph = None;
                b.vessels.insert(wash.into(), wash_vessel);
            }
            escaped_co2 -= caught;
            r.observations.push(Observation {
                vessel: wash.into(),
                kind: if caught >= VISIBLE_PRECIPITATE_MOL {
                    ObservationKind::WhitePrecipitateFormed
                } else {
                    ObservationKind::NoPrecipitateFormed
                },
            });
        }
        source.inventory = from_mixture(&result.residual);
        source.equilibrium_ph = None;
        boiler.inventory = from_mixture(&boiler_mix);
        let mut vent = from_mixture(&result.vent);
        if escaped_co2 > 0.0 {
            vent.push(amount("CO2", Phase::Gas, escaped_co2));
        }
        b.escaped_enthalpy_j += self.chemistry.enthalpy(&vent, result.vent_temperature_k)?;
        b.escaped.extend(vent);
        b.escaped = self.chemistry.normalize(&b.escaped)?;
        for (id, v) in [(vessel, source), (steam_stock, boiler), (absorber, bottle)] {
            b.vessels.insert(id.into(), v);
        }
        // A lime-free analytical distillation retains its existing contact
        // clock. With solid lime, the physical batch hold-up must also elapse.
        b.elapsed_s += if lime.is_some() {
            conditions
                .contact_time_s
                .max(conditions.lime_stage.residence_time_s)
        } else {
            conditions.contact_time_s
        };
        r.heat.bath_j += self.chemistry.bench_enthalpy(b)? - before_h;
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        r.warnings.push(Warning::AmmoniaRecovery(evaluation(
            &result, conditions, true,
        )));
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

    /// Ammonia of one acid bottle per sample volume, from readings only.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn calculate_ammonia_amount(
        &self,
        b: &Bench,
        absorber: &str,
        titrant: &str,
        initial_acid_mol: f64,
        titrant_mol_per_m3: f64,
        endpoint_tolerance_mol: f64,
        endpoint_volume_m3: f64,
        sample_volume_m3: f64,
    ) -> Result<Measurement, LabError> {
        for (value, name) in [
            (initial_acid_mol, "initial acid"),
            (titrant_mol_per_m3, "standard titrant concentration"),
            (sample_volume_m3, "sample volume"),
        ] {
            if nonnegative(value, name)? == 0.0 {
                return Err(LabError::Invalid(format!("{name} must be positive")));
            }
        }
        nonnegative(endpoint_tolerance_mol, "endpoint allowance")?;
        nonnegative(endpoint_volume_m3, "entered endpoint volume")?;
        // This bottle's doses: the burette reading before the first and the
        // one after the last.
        let doses: Vec<usize> = self
            .steps
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                matches!(&s.operation, Operation::Transfer { from, to, .. }
                    if from == titrant && to == absorber)
            })
            .map(|(i, _)| i)
            .collect();
        let (first_dose, last_dose) = doses
            .first()
            .zip(doses.last())
            .ok_or_else(|| LabError::Invalid("titrate the bottle first".into()))?;
        let reading = |i: usize| {
            self.steps[i]
                .result
                .measurements
                .iter()
                .find(|m| m.vessel == titrant && m.unit == Unit::CubicMetre)
        };
        let first = (0..*first_dose)
            .rev()
            .find_map(reading)
            .ok_or_else(|| LabError::Invalid("burette reading before titration".into()))?;
        let last = (*last_dose + 1..self.steps.len())
            .rev()
            .find_map(reading)
            .ok_or_else(|| LabError::Invalid("burette reading after titration".into()))?;
        let (ph_step, ph) = self
            .steps
            .iter()
            .enumerate()
            .rev()
            .find_map(|(i, s)| {
                s.result
                    .measurements
                    .iter()
                    .find(|m| m.vessel == absorber && m.unit == Unit::Ph)
                    .map(|m| (i, m))
            })
            .ok_or_else(|| LabError::Invalid("measured endpoint pH required".into()))?;
        if ph_step < *last_dose
            || self.steps[ph_step + 1..]
                .iter()
                .any(|s| match &s.operation {
                    Operation::Measure { .. }
                    | Operation::Indicate { .. }
                    | Operation::Observe { .. }
                    | Operation::CalculateAmmoniaAmount { .. }
                    | Operation::CalculateAmmoniaRecovery { .. } => false,
                    Operation::Transfer { from, to, .. } => from == absorber || to == absorber,
                    _ => true,
                })
        {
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
        let scale = NH3_KG_PER_MOL / sample_volume_m3;
        let mol = initial_acid_mol - endpoint_volume_m3 * titrant_mol_per_m3;
        let value = mol * scale;
        let standard_uncertainty = first.standard_uncertainty.hypot(last.standard_uncertainty)
            * titrant_mol_per_m3
            * scale;
        let maximum_error = (volume_bound * titrant_mol_per_m3 + endpoint_tolerance_mol) * scale;
        if ![value, standard_uncertainty, maximum_error]
            .into_iter()
            .all(f64::is_finite)
            || value < -maximum_error
            || value > initial_acid_mol * scale + maximum_error
        {
            return Err(LabError::Invalid(
                "analytical ammonia outside the physical interval".into(),
            ));
        }
        Ok(Measurement {
            vessel: absorber.into(),
            instrument: AMMONIA_ANALYSIS.into(),
            time_s: b.elapsed_s,
            value,
            unit: Unit::KilogramPerCubicMetre,
            resolution: first.resolution.max(last.resolution) * titrant_mol_per_m3 * scale,
            standard_uncertainty,
            maximum_error,
            calibration: if [first, last, ph]
                .into_iter()
                .all(|m| m.calibration == Calibration::Calibrated)
            {
                Calibration::Calibrated
            } else {
                Calibration::Uncalibrated
            },
        })
    }

    /// One pilot batch: lime metered on the pre-heated liquor (the same core
    /// pre-heater, like the works' meter), then the shared still model.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_preheater_pilot(
        &self,
        b: &mut Bench,
        vessel: &str,
        lime_stock: &str,
        steam_stock: &str,
        absorber: &str,
        conditions: &RecoveryConditions,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.brine_mode {
            return Err(LabError::Invalid(
                "the pilot requires the opt-in brine laboratory".into(),
            ));
        }
        conditions.validate().map_err(core_error)?;
        if conditions.stage_efficiency != 0.65 || conditions.absorber.stage_efficiency != 0.90 {
            return Err(LabError::Invalid(
                "R1 hardware uses fixed estimated stage efficiencies 0.65/0.90".into(),
            ));
        }
        let before_h = self.chemistry.bench_enthalpy(b)?;
        let mut source = self.vessel(b, vessel)?.clone();
        let mut lime = self.vessel(b, lime_stock)?.clone();
        let mut boiler = self.vessel(b, steam_stock)?.clone();
        let mut bottle = self.vessel(b, absorber)?.clone();
        // R3c: what the ammonia meter sees before the batch (the feed
        // liquor) and the absorber's prepared water and ammonia.
        let feed_water_kg = self.chemistry.water_mol(&source.inventory)? * WATER_MOLAR_KG;
        let feed_ammonia_mol = self.total_ammonia_mol(&source.inventory)?;
        let absorber_water_kg = self.chemistry.water_mol(&bottle.inventory)? * WATER_MOLAR_KG;
        let absorber_ammonia_mol = self.total_ammonia_mol(&bottle.inventory)?;
        let mut feed = self.chemistry.mixture(&source.inventory)?;
        let model = AmmoniaRecoveryModel::builtin().map_err(core_error)?;
        let lime_species = self.chemistry.species("Ca(OH)2", Phase::Solid)?;
        let water = self.chemistry.species("H2O", Phase::Liquid)?;
        let elements = &self.chemistry.elements;
        let (_, feed_carbonate) = ammonia_and_carbonate(&feed, elements).map_err(core_error)?;
        // Metered lime: on the liquor that reaches the lime stage.
        let preheated = if conditions.preheater_stages > 0 {
            model.preheat(&feed, conditions).map_err(core_error)?.liquor
        } else {
            feed.clone()
        };
        let (_, lime_stage_carbonate) =
            ammonia_and_carbonate(&preheated, elements).map_err(core_error)?;
        // R3c.1: the ratio is over the stoichiometric lime of the liquor
        // that meets the lime (all ammonia freed, all carbonate calcite).
        let demand = lime_stoichiometric_mol(&preheated, elements).map_err(core_error)?
            * conditions.lime_stoichiometric_ratio;
        let mut lime_mix = self.chemistry.mixture(&lime.inventory)?;
        let available = lime_mix.amount(&lime_species).0;
        if !demand.is_finite() || demand > available {
            return Err(LabError::InsufficientStock(Stock::Lime));
        }
        lime_mix
            .set_amount(lime_species.clone(), AmountOfSubstance(available - demand))
            .map_err(core_error)?;
        let milk_water = conditions.lime_stage.milk_water_kg(demand);
        let mut milk = chemifacta_core::mixture::Mixture::new();
        milk.set_amount(lime_species.clone(), AmountOfSubstance(demand))
            .map_err(core_error)?;
        milk.set_amount(
            water.clone(),
            AmountOfSubstance(milk_water / WATER_MOLAR_KG),
        )
        .map_err(core_error)?;
        let result = if conditions.preheater_stages > 0 {
            model.recover_with_lime_milk(&feed, &milk, conditions)
        } else {
            for (sp, n) in milk.amounts() {
                feed.set_amount(sp.clone(), AmountOfSubstance(feed.amount(sp).0 + n.0))
                    .map_err(core_error)?;
            }
            model.recover(&feed, conditions)
        }
        .map_err(core_error)?;
        let mut boiler_mix = self.chemistry.mixture(&boiler.inventory)?;
        let steam_mol = result.steam_feed.amount(&water).0 + milk_water / WATER_MOLAR_KG;
        let available_water = boiler_mix.amount(&water).0;
        if steam_mol > available_water {
            return Err(LabError::InsufficientStock(Stock::BoilerWater));
        }
        boiler_mix
            .set_amount(
                water.clone(),
                AmountOfSubstance(available_water - steam_mol),
            )
            .map_err(core_error)?;
        // The absorber water takes the captured NH3 and the pre-heater CO2.
        bottle
            .inventory
            .push(amount("NH3", Phase::Aqueous, result.recovered_nh3_mol));
        if result.preheater_co2_mol > 0.0 {
            bottle
                .inventory
                .push(amount("CO2", Phase::Aqueous, result.preheater_co2_mol));
        }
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
        let seconds = conditions.residence_seconds().map_err(core_error)?;
        if seconds <= 0.0 {
            return Err(LabError::Invalid("pilot needs a positive residence".into()));
        }
        b.elapsed_s += seconds;
        r.heat.bath_j += self.chemistry.bench_enthalpy(b)? - before_h;
        r.warnings.push(Warning::ReactionHeatUnevaluated);
        r.warnings.push(Warning::AmmoniaRecovery(evaluation(
            &result, conditions, false,
        )));
        // Readings. Limestone per t product from the Ca and C balance of the
        // works (PROC2/PROC3): max(lime charge, CO2 shortfall)/decomposed,
        // per mol soda = half the fixed ammonium (the NaHCO3 made).
        let initial = self.chemistry.mixture(
            &self
                .initial
                .vessels
                .get(vessel)
                .ok_or_else(|| LabError::MissingVessel(vessel.into()))?
                .inventory,
        )?;
        let fixed = initial
            .amount(&self.chemistry.species("Cl-", Phase::Aqueous)?)
            .0
            - initial
                .amount(&self.chemistry.species("Na+", Phase::Aqueous)?)
                .0;
        let decomposed = FuelData::builtin()
            .map_err(core_error)?
            .proc2
            .lime_kiln_decomposed_fraction;
        let soda_mol = 0.5 * fixed;
        if !(soda_mol.is_finite() && soda_mol > 0.0) {
            return Err(LabError::Invalid("pilot feed has no fixed ammonium".into()));
        }
        let shortfall = 0.5 * fixed + lime_stage_carbonate;
        let limestone_kg_per_t = demand.max(shortfall) / decomposed * CACO3_KG_PER_MOL
            / (soda_mol * SODA_KG_PER_MOL)
            * 1000.0;
        let liquor_m3 = self.chemistry.volume(&from_mixture(&preheated))?;
        let readings = [
            (
                PILOT_PREHEATER_CO2,
                result.preheater_co2_mol * CO2_KG_PER_MOL / seconds * 86_400.0,
                Unit::KilogramPerDay,
            ),
            (
                PILOT_LIME_STAGE_CARBONATE,
                lime_stage_carbonate * CO2_KG_PER_MOL / liquor_m3,
                Unit::KilogramPerCubicMetre,
            ),
            (PILOT_LIMESTONE, limestone_kg_per_t, Unit::KilogramPerTonne),
        ];
        let _ = feed_carbonate;
        for (id, truth, unit) in readings {
            let meter = b
                .instruments
                .get(id)
                .ok_or_else(|| LabError::MissingEquipment(id.into()))?;
            r.measurements.push(crate::instruments::measure(
                truth,
                unit,
                vessel,
                id,
                b.elapsed_s,
                meter,
                rng,
            )?);
        }
        // R3c: the total recovery from readings (R2's pilot formula), when
        // the apparatus has the ammonia meter.
        let Some(meter) = b.instruments.get(CONCENTRATION_METER) else {
            return Ok(());
        };
        let captured_mol = (self.total_ammonia_mol(&self.vessel(b, absorber)?.inventory)?
            - absorber_ammonia_mol)
            .max(0.0);
        if feed_water_kg <= 0.0 || absorber_water_kg <= 0.0 {
            return Ok(());
        }
        let inlet = crate::instruments::measure(
            feed_ammonia_mol / feed_water_kg,
            Unit::MolPerKilogramWater,
            vessel,
            TOWER_INLET_CONCENTRATION,
            b.elapsed_s,
            meter,
            rng,
        )?;
        let capture = crate::instruments::measure(
            captured_mol / absorber_water_kg,
            Unit::MolPerKilogramWater,
            absorber,
            PILOT_RECOVERED_CONCENTRATION,
            b.elapsed_s,
            meter,
            rng,
        )?;
        r.measurements.extend([inlet.clone(), capture.clone()]);
        // Below detection the ratio is not identifiable.
        if inlet.value <= inlet.maximum_error {
            return Ok(());
        }
        let water_ratio = absorber_water_kg / feed_water_kg;
        let total = (water_ratio * capture.value / inlet.value).clamp(0.0, 1.0);
        let error = (water_ratio
            * (capture.maximum_error / inlet.value
                + capture.value.abs() * inlet.maximum_error
                    / (inlet.value * (inlet.value - inlet.maximum_error))))
            .max(1e-8);
        let calibrated = if inlet.calibration == Calibration::Calibrated
            && capture.calibration == Calibration::Calibrated
        {
            Calibration::Calibrated
        } else {
            Calibration::Uncalibrated
        };
        r.measurements.push(derived_measurement(
            absorber,
            PILOT_TOTAL_RECOVERY,
            b.elapsed_s,
            total,
            Unit::Fraction,
            error,
            calibrated,
        ));
        Ok(())
    }
}

fn evaluation(
    result: &chemifacta_core::ammonia_recovery::RecoveryResult,
    conditions: &RecoveryConditions,
    analytical: bool,
) -> RecoveryEvaluation {
    RecoveryEvaluation {
        lime_model_quality: result.lime_model_quality,
        analytical_acid_trap: analytical,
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
        warnings: result.warnings.clone(),
        preheater_nh3_mol: result.preheater_nh3_mol,
        preheater_co2_mol: result.preheater_co2_mol,
        lime_stage_carbonate_mol: result.lime_stage_carbonate_mol,
    }
}
